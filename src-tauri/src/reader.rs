use crate::db::{self, FeedDto};
use crate::fetch::{self, fetch_and_store};
use crate::sources;
use rusqlite::Connection;
use std::sync::{Arc, Mutex};

pub type SharedConn = Arc<Mutex<Connection>>;

/// What one feed's refresh produced.
///
/// A failed fetch is a normal outcome, not a command error: the run reports it,
/// the feed row records it, and the other feeds carry on. The status is carried
/// separately from the message so the run can recognize a rate-limit refusal.
#[derive(serde::Serialize)]
pub struct FeedRefresh {
    pub feed_id: i64,
    pub error: Option<String>,
    /// Entries this refresh added that the library did not hold before.
    pub new_entries: u32,
    pub http_status: Option<u16>,
}

/// Refresh a single feed. Errors only when the feed is unknown; a fetch or
/// parse failure comes back as `error` with the reason already recorded on the
/// feed row.
pub async fn refresh_feed(conn: SharedConn, feed_id: i64) -> Result<FeedRefresh, String> {
    let url = {
        let guard = conn.lock().map_err(|e| e.to_string())?;
        db::feed_url_by_id(&guard, feed_id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| format!("feed {feed_id} not found"))?
    };
    Ok(match fetch_and_store(&conn, feed_id, &url).await {
        Ok(new_entries) => FeedRefresh {
            feed_id,
            error: None,
            new_entries,
            http_status: None,
        },
        Err(e) => FeedRefresh {
            feed_id,
            error: Some(e.message),
            new_entries: 0,
            http_status: e.status,
        },
    })
}

/// The outcome of an add-feed attempt.
pub enum AddFeedResult {
    /// A feed already stored under this URL; refreshed just now.
    Existing(FeedDto),
    /// A new subscription.
    Added(FeedDto),
}

/// Add a subscription from a user-supplied URL.
/// Tries the URL as a feed first; if it is an HTML page, discovers a linked feed.
/// On failure nothing is created or modified.
pub async fn add_feed(conn: SharedConn, url: &str) -> Result<AddFeedResult, String> {
    let url = url.trim();
    if url.is_empty() {
        return Err("URL is empty".into());
    }
    // A custom source is addressed by a URL that is not an address to fetch, so
    // it is settled before the feed checks below get to see it.
    match sources::resolve(url) {
        Ok(resolved) => return add_source(conn, resolved).await,
        Err(sources::ResolveError::Rejected(message)) => return Err(message),
        Err(sources::ResolveError::NotCustom) => {}
    }
    // Light validation up front so a bare string fails fast.
    let parsed_url = url::Url::parse(url).map_err(|e| format!("invalid URL: {e}"))?;
    if parsed_url.scheme() != "http" && parsed_url.scheme() != "https" {
        return Err("only http(s) URLs are supported".into());
    }

    // Is it already subscribed?
    let existing_id = {
        let guard = conn.lock().map_err(|e| e.to_string())?;
        db::feed_id_by_url(&guard, url).map_err(|e| e.to_string())?
    };

    // Attempt 1: the URL itself is a feed.
    match fetch::fetch_bytes(url).await {
        Ok((bytes, final_url)) => {
            if let Ok(parsed) = fetch::parse_feed(&bytes) {
                return finish_add(&conn, url, parsed, existing_id).await;
            }
            // Attempt 2: HTML page -> discover <link rel="alternate">.
            let discovered = discover_feed_link(&bytes, &final_url)?;
            match fetch::fetch_bytes(&discovered).await {
                Ok((feed_bytes, _)) => {
                    let parsed = fetch::parse_feed(&feed_bytes)
                        .map_err(|e| format!("discovered link is not a feed: {e}"))?;
                    finish_add(&conn, &discovered, parsed, existing_id).await
                }
                Err(e) => Err(format!("failed to fetch discovered feed: {e}")),
            }
        }
        Err(e) => Err(format!("failed to fetch URL: {e}")),
    }
}

/// Add a subscription collected by a source this build provides.
///
/// The source's canonical URL is what gets stored, so a reader who writes the
/// same source two different ways refreshes one subscription rather than gaining
/// a second that holds half its read state.
async fn add_source(
    conn: SharedConn,
    resolved: sources::Resolved,
) -> Result<AddFeedResult, String> {
    let existing_id = {
        let guard = conn.lock().map_err(|e| e.to_string())?;
        db::feed_id_by_url(&guard, &resolved.url).map_err(|e| e.to_string())?
    };
    let parsed = resolved
        .source
        .collect(&resolved.url)
        .await
        .map_err(|e| format!("failed to collect {}: {e}", resolved.url))?;
    finish_add(&conn, &resolved.url, parsed, existing_id).await
}

async fn finish_add(
    conn: &SharedConn,
    url: &str,
    parsed: fetch::ParsedFeed,
    existing_id: Option<i64>,
) -> Result<AddFeedResult, String> {
    let dto = {
        let guard = conn.lock().map_err(|e| e.to_string())?;
        let stored = fetch::store_feed(&guard, url, &parsed)?;
        db::get_feed(&guard, stored.feed_id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "feed vanished after insert".to_string())?
    };
    Ok(if existing_id.is_none() {
        AddFeedResult::Added(dto)
    } else {
        AddFeedResult::Existing(dto)
    })
}

/// Find `<link rel="alternate" type="application/rss+xml|atom+xml">` in HTML
/// and resolve it against the page URL.
fn discover_feed_link(html: &[u8], page_url: &str) -> Result<String, String> {
    // Lossy decode is fine: we only need tag attributes.
    let text = String::from_utf8_lossy(html);
    let document = scraper::Html::parse_document(&text);
    let selector = scraper::Selector::parse("link[rel='alternate']").unwrap();
    let base = url::Url::parse(page_url).map_err(|e| e.to_string())?;

    for link in document.select(&selector) {
        let rel_type = link
            .attr("type")
            .unwrap_or("")
            .to_ascii_lowercase();
        let is_feed = rel_type.contains("rss") || rel_type.contains("atom");
        let href = link.attr("href").unwrap_or("");
        if is_feed && !href.is_empty() {
            let abs = base
                .join(href)
                .map_err(|e| format!("bad feed href: {e}"))?;
            return Ok(abs.to_string());
        }
    }
    Err("page does not link to a feed".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_memory;

    const FEED_A: &str = r#"<?xml version="1.0"?>
<rss version="2.0"><channel><title>Feed A</title><link>https://a.example/</link>
<item><title>A1</title><link>https://a.example/1</link><guid>a-1</guid></item>
</channel></rss>"#;

    const FEED_B: &str = r#"<?xml version="1.0"?>
<rss version="2.0"><channel><title>Feed B</title><link>https://b.example/</link>
<item><title>B1</title><link>https://b.example/1</link><guid>b-1</guid></item>
</channel></rss>"#;

    /// Minimal local HTTP server serving fixed responses by path.
    fn serve(routes: Vec<(&'static str, String)>) -> String {
        let with_ok: Vec<(&'static str, &'static str, String)> = routes
            .into_iter()
            .map(|(path, body)| (path, "200 OK", body))
            .collect();
        serve_with_status(with_ok)
    }

    /// Like `serve`, but each route answers with the status it names — for the
    /// refusals a feed run has to recognize.
    fn serve_with_status(routes: Vec<(&'static str, &'static str, String)>) -> String {
        use std::io::{Read, Write};
        use std::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let mut buf = [0u8; 4096];
                let n = stream.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let path = req
                    .lines()
                    .next()
                    .and_then(|l| l.split_whitespace().nth(1))
                    .unwrap_or("/")
                    .to_string();
                let (status, body) = routes
                    .iter()
                    .find(|(p, _, _)| *p == path)
                    .map(|(_, status, b)| (*status, b.clone()))
                    .unwrap_or(("404 Not Found", "not found".to_string()));
                let resp = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(resp.as_bytes());
            }
        });
        format!("http://{addr}")
    }

    fn shared() -> SharedConn {
        Arc::new(Mutex::new(open_memory().unwrap()))
    }

    /// The message of a failed add. `AddFeedResult` carries no `Debug` (it holds a
    /// `FeedDto`, which is serialized rather than formatted), so `unwrap_err`
    /// is not available here.
    fn add_error(result: Result<AddFeedResult, String>) -> String {
        match result {
            Ok(_) => panic!("expected the add to be refused"),
            Err(message) => message,
        }
    }

    #[tokio::test]
    async fn add_direct_feed_url_creates_subscription() {
        let base = serve(vec![("/feed.xml", FEED_A.to_string())]);
        let conn = shared();
        let result = add_feed(conn.clone(), &format!("{base}/feed.xml")).await;
        match result {
            Ok(AddFeedResult::Added(f)) => {
                assert_eq!(f.title, "Feed A");
                assert_eq!(f.unread_count, 1);
            }
            other => panic!("expected Added, got {:?}", err_str(&other)),
        }
    }

    #[tokio::test]
    async fn add_page_url_discovers_linked_feed() {
        let page = r#"<html><head>
            <link rel="alternate" type="application/rss+xml" href="/rss.xml">
            </head><body>hi</body></html>"#;
        let base = serve(vec![
            ("/", page.to_string()),
            ("/rss.xml", FEED_B.to_string()),
        ]);
        let conn = shared();
        let result = add_feed(conn.clone(), &format!("{base}/")).await;
        match result {
            Ok(AddFeedResult::Added(f)) => {
                assert_eq!(f.title, "Feed B");
                assert_eq!(f.unread_count, 1);
            }
            other => panic!("expected Added, got {:?}", err_str(&other)),
        }
    }

    #[tokio::test]
    async fn add_invalid_url_creates_nothing() {
        let base = serve(vec![]); // every path 404s
        let conn = shared();

        let r1 = add_feed(conn.clone(), &format!("{base}/nothing")).await;
        assert!(r1.is_err(), "404 page must be rejected");

        let r2 = add_feed(conn.clone(), "not a url at all").await;
        assert!(r2.is_err());

        let guard = conn.lock().unwrap();
        assert_eq!(db::list_feeds(&guard).unwrap().len(), 0, "no feed rows created");
        assert_eq!(
            db::list_all_entries(&guard, "all", db::EntryScope::All).unwrap().len(),
            0,
            "no entries created"
        );
    }

    #[tokio::test]
    async fn add_custom_source_creates_a_subscription_without_fetching_it_as_a_feed() {
        let conn = shared();
        let result = add_feed(conn.clone(), sources::fixture::URL).await.unwrap();

        match result {
            AddFeedResult::Added(feed) => {
                assert_eq!(feed.url, sources::fixture::URL);
                assert_eq!(feed.unread_count, 2, "the first collection is stored");
            }
            AddFeedResult::Existing(_) => panic!("expected a new subscription"),
        }
    }

    #[tokio::test]
    async fn a_second_spelling_of_a_source_refreshes_rather_than_duplicating() {
        let conn = shared();
        add_feed(conn.clone(), sources::fixture::URL).await.unwrap();

        // Different case in the host and in the path: the source owns both.
        let second = add_feed(conn.clone(), "timeline://FIXTURE/Feed").await.unwrap();

        assert!(matches!(second, AddFeedResult::Existing(_)), "one subscription, refreshed");
        let guard = conn.lock().unwrap();
        assert_eq!(db::list_feeds(&guard).unwrap().len(), 1);
        assert_eq!(
            db::list_all_entries(&guard, "all", db::EntryScope::All).unwrap().len(),
            2,
            "re-collecting added nothing"
        );
    }

    #[tokio::test]
    async fn an_unknown_source_is_refused_and_names_what_this_build_provides() {
        let conn = shared();
        let error = add_error(add_feed(conn.clone(), "timeline://example/news").await);
        assert!(error.contains("unknown source"), "{error}");
        assert!(error.contains("bbc"), "{error}");
        let guard = conn.lock().unwrap();
        assert_eq!(db::list_feeds(&guard).unwrap().len(), 0, "nothing was created");
    }

    #[tokio::test]
    async fn a_parameter_on_a_source_url_is_refused() {
        let conn = shared();
        let error = add_error(add_feed(conn.clone(), "timeline://fixture/feed?limit=10").await);
        assert!(error.contains("takes no parameters"), "{error}");
        let guard = conn.lock().unwrap();
        assert_eq!(db::list_feeds(&guard).unwrap().len(), 0);
    }

    #[tokio::test]
    async fn a_failing_collection_creates_nothing() {
        let conn = shared();
        let error = add_error(add_feed(conn.clone(), sources::fixture::BROKEN_URL).await);
        assert!(error.contains("failed to collect"), "{error}");
        assert!(error.contains("fixture source is broken"), "{error}");
        let guard = conn.lock().unwrap();
        assert_eq!(db::list_feeds(&guard).unwrap().len(), 0, "nothing to subscribe to");
    }

    /// A subscription created by a newer build arrives through sync naming a
    /// source this build does not provide. It is not a network failure, it is not
    /// removed, and it does not stop the feeds beside it.
    #[tokio::test]
    async fn a_subscription_this_build_cannot_collect_fails_alone() {
        let base = serve(vec![("/feed.xml", FEED_A.to_string())]);
        let conn = shared();
        let (unknown_id, good_id) = {
            let guard = conn.lock().unwrap();
            let unknown = db::insert_or_update_feed(&guard, "timeline://newer/news", "Newer", None, None)
                .unwrap();
            let good = db::insert_or_update_feed(&guard, &format!("{base}/feed.xml"), "Feed A", None, None)
                .unwrap();
            (unknown, good)
        };

        let failed = refresh_feed(conn.clone(), unknown_id).await.unwrap();
        let error = failed.error.unwrap_or_default();
        assert!(error.contains("unknown source"), "{error}");
        assert!(error.contains("bbc"), "names what this build provides: {error}");
        assert_eq!(failed.http_status, None, "nothing was requested");

        let worked = refresh_feed(conn.clone(), good_id).await.unwrap();
        assert!(worked.error.is_none(), "{:?}", worked.error);
        assert_eq!(worked.new_entries, 1);

        let guard = conn.lock().unwrap();
        let log = db::list_refresh_log(&guard, Some(unknown_id), false, None, 10).unwrap();
        assert_eq!(log.len(), 1);
        assert!(
            log[0].error.as_deref().unwrap_or_default().contains("unknown source"),
            "the reason is in the log the reader can open"
        );
    }

    #[tokio::test]
    async fn add_same_url_twice_does_not_duplicate() {
        let base = serve(vec![("/feed.xml", FEED_A.to_string())]);
        let conn = shared();
        let url = format!("{base}/feed.xml");
        add_feed(conn.clone(), &url).await.unwrap();
        let second = add_feed(conn.clone(), &url).await.unwrap();
        assert!(matches!(second, AddFeedResult::Existing(_)));
        let guard = conn.lock().unwrap();
        assert_eq!(db::list_feeds(&guard).unwrap().len(), 1);
        assert_eq!(db::list_all_entries(&guard, "all", db::EntryScope::All).unwrap().len(), 1);
    }

    #[tokio::test]
    async fn adding_a_feed_records_no_attempt_until_it_is_refreshed() {
        let base = serve(vec![("/feed.xml", FEED_A.to_string())]);
        let conn = shared();
        let url = format!("{base}/feed.xml");
        let id = match add_feed(conn.clone(), &url).await.unwrap() {
            AddFeedResult::Added(feed) => feed.id,
            AddFeedResult::Existing(_) => panic!("expected a new subscription"),
        };
        {
            let guard = conn.lock().unwrap();
            assert!(
                db::list_refresh_log(&guard, Some(id), false, None, 10)
                    .unwrap()
                    .is_empty(),
                "adding records no attempt"
            );
        }

        refresh_feed(conn.clone(), id).await.unwrap();

        let guard = conn.lock().unwrap();
        let log = db::list_refresh_log(&guard, Some(id), false, None, 10).unwrap();
        assert_eq!(log.len(), 1, "the first refresh records the first attempt");
        assert!(log[0].ok);
    }

    #[tokio::test]
    async fn refresh_reports_what_a_successful_feed_added() {
        let base = serve(vec![("/good.xml", FEED_A.to_string())]);
        let conn = shared();
        let good_id = {
            let guard = conn.lock().unwrap();
            db::insert_or_update_feed(&guard, &format!("{base}/good.xml"), "Good", None, None).unwrap()
        };

        let first = refresh_feed(conn.clone(), good_id).await.unwrap();
        assert!(first.error.is_none(), "a good feed reports no error");
        assert_eq!(first.feed_id, good_id);
        assert_eq!(first.new_entries, 1, "the feed's one entry is new");
        assert_eq!(first.http_status, None);

        // The same feed, unchanged: nothing new, still no error.
        let second = refresh_feed(conn.clone(), good_id).await.unwrap();
        assert_eq!(second.new_entries, 0, "an unchanged feed adds nothing");

        let guard = conn.lock().unwrap();
        let good = db::get_feed(&guard, good_id).unwrap().unwrap();
        assert_eq!(good.unread_count, 1);
        let log = db::list_refresh_log(&guard, Some(good_id), false, None, 10).unwrap();
        assert_eq!(log.len(), 2, "both attempts are recorded");
        assert!(log[0].ok, "newest first");
        assert_eq!(log[0].new_entries, 0, "the unchanged feed added nothing");
        assert!(log[1].ok);
        assert_eq!(log[1].new_entries, 1, "the first fetch added its one entry");
    }

    #[tokio::test]
    async fn refresh_single_feed_touches_only_that_feed() {
        let base = serve(vec![("/good.xml", FEED_A.to_string())]);
        let conn = shared();
        let good_id = {
            let guard = conn.lock().unwrap();
            db::insert_or_update_feed(&guard, &format!("{base}/good.xml"), "Good", None, None).unwrap()
        };
        let other_id = {
            let guard = conn.lock().unwrap();
            let id =
                db::insert_or_update_feed(&guard, "http://127.0.0.1:9/other.xml", "Other", None, None)
                    .unwrap();
            db::record_refresh_attempt(
                &guard,
                id,
                "2026-01-01T00:00:00+00:00",
                0,
                Some(500),
                Some("old error"),
            )
            .unwrap();
            id
        };

        refresh_feed(conn.clone(), good_id).await.unwrap();

        let guard = conn.lock().unwrap();
        let good = db::get_feed(&guard, good_id).unwrap().unwrap();
        assert_eq!(good.unread_count, 1);
        assert_eq!(
            db::list_refresh_log(&guard, Some(good_id), false, None, 10)
                .unwrap()
                .len(),
            1,
            "the fetched feed records its own attempt"
        );
        let other = db::get_feed(&guard, other_id).unwrap().unwrap();
        assert_eq!(
            other.last_fetched_at.as_deref(),
            Some("2026-01-01T00:00:00+00:00"),
            "untouched feed keeps its previous state"
        );
        let other_log = db::list_refresh_log(&guard, Some(other_id), false, None, 10).unwrap();
        assert_eq!(
            other_log.len(),
            1,
            "the untouched feed's own attempts are unchanged"
        );
        assert_eq!(other_log[0].error.as_deref(), Some("old error"));
    }

    #[tokio::test]
    async fn refresh_reports_a_failure_without_failing_the_call() {
        let conn = shared();
        // An unroutable port fails fast with no response at all.
        let bad_id = {
            let guard = conn.lock().unwrap();
            db::insert_or_update_feed(&guard, "http://127.0.0.1:9/bad.xml", "Bad", None, None).unwrap()
        };

        let outcome = refresh_feed(conn.clone(), bad_id).await.unwrap();

        assert_eq!(outcome.feed_id, bad_id);
        assert!(outcome.error.is_some(), "the reason travels with the result");
        assert_eq!(outcome.new_entries, 0);
        assert_eq!(outcome.http_status, None, "no response, so no status");

        let guard = conn.lock().unwrap();
        let log = db::list_refresh_log(&guard, Some(bad_id), false, None, 10).unwrap();
        assert_eq!(log.len(), 1);
        assert!(!log[0].ok, "the failure is recorded in the refresh log");
        assert_eq!(log[0].new_entries, 0);
        assert_eq!(log[0].http_status, None, "nothing answered, so no status");
        assert!(log[0].error.is_some(), "the reason is recorded too");
    }

    /// A refusal has to be distinguishable from a broken feed, because the run
    /// backs the host off instead of reporting each of its feeds as failed.
    #[tokio::test]
    async fn refresh_reports_the_response_status_of_a_refusal() {
        let base = serve_with_status(vec![(
            "/limited.xml",
            "429 Too Many Requests",
            "slow down".to_string(),
        )]);
        let conn = shared();
        let id = {
            let guard = conn.lock().unwrap();
            db::insert_or_update_feed(&guard, &format!("{base}/limited.xml"), "Limited", None, None)
                .unwrap()
        };

        let outcome = refresh_feed(conn.clone(), id).await.unwrap();

        assert_eq!(outcome.http_status, Some(429));
        assert!(outcome.error.is_some(), "the reader still sees why");

        let guard = conn.lock().unwrap();
        let log = db::list_refresh_log(&guard, Some(id), false, None, 10).unwrap();
        assert_eq!(log.len(), 1);
        assert!(!log[0].ok);
        assert_eq!(log[0].http_status, Some(429), "the refusal's status is recorded");
        let reason = log[0].error.clone().unwrap_or_default();
        assert!(reason.contains("slow down"), "the response's reason is recorded: {reason}");
    }

    #[tokio::test]
    async fn refreshing_an_unknown_feed_is_an_error() {
        let conn = shared();
        assert!(refresh_feed(conn, 999).await.is_err());
    }

    fn err_str<T>(r: &Result<T, String>) -> String {
        match r {
            Ok(_) => "ok".into(),
            Err(e) => e.clone(),
        }
    }
}
