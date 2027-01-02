use crate::db;
use crate::rowdetail;
use crate::sanitize;
use chrono::Utc;
use feed_rs::parser as feed_parser;
use rusqlite::Connection;
use std::fmt;
use std::time::Duration;

pub const FETCH_TIMEOUT: Duration = Duration::from_secs(20);

/// Largest article page `fetch_page` will read, in bytes. One manual full-text
/// fetch must not be able to pull an arbitrarily large response into memory.
pub const MAX_PAGE_BYTES: usize = 5 * 1024 * 1024;

/// A fetch failure, carrying the response status whenever the server answered.
///
/// The message is the prose stored on the feed and shown to the reader; the
/// status is what lets the caller tell a rate-limit refusal apart from a broken
/// feed, which is why an error cannot be a bare string.
#[derive(Debug, Clone)]
pub struct FetchError {
    pub message: String,
    pub status: Option<u16>,
}

impl FetchError {
    /// A failure that never reached a response: DNS, TLS, timeout, storage.
    pub fn plain(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            status: None,
        }
    }
}

impl fmt::Display for FetchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl From<String> for FetchError {
    fn from(message: String) -> Self {
        Self::plain(message)
    }
}

/// What one store wrote.
pub struct StoredFeed {
    pub feed_id: i64,
    /// Entries this store inserted that the feed did not hold before.
    pub new_entries: u32,
}

/// A parsed feed ready to be stored.
pub struct ParsedFeed {
    pub title: String,
    pub site_url: Option<String>,
    /// Discovered icon URL (absolute), when the feed declares one.
    pub icon_url: Option<String>,
    pub entries: Vec<ParsedEntry>,
}

pub struct ParsedEntry {
    pub guid: String,
    pub title: String,
    pub link: Option<String>,
    pub content_html: String,
    /// Plain-text snippet for the entry list, derived at parse time.
    pub excerpt: String,
    /// Absolute cover image URL, when the entry declares or contains an image.
    pub image_url: Option<String>,
    pub published_at: Option<String>,
    /// The publisher's own `<category>` terms for this entry, in the order the
    /// feed declares them, trimmed and with empty terms dropped. A source may
    /// decide on them — FitGirl's digest posts are *filed* as `Updates Digest`,
    /// not worded as such — while a source that reads no feed carries none and
    /// behaves exactly as before the field existed.
    pub categories: Vec<String>,
    /// The entry's author display name, when its source declared one.
    pub author: Option<String>,
    /// An absolute avatar URL for the entry's author, when known.
    pub author_avatar_url: Option<String>,
}

/// Render an error and everything it was caused by, outermost first.
///
/// `reqwest::Error`'s own `Display` says only "error sending request for url
/// (…)", which is the same sentence for a DNS failure, a refused connection,
/// a TLS rejection, and a timeout. The causes beneath it are the part that
/// says which of those happened, and they are what gets stored on the feed and
/// shown to the reader, so they are kept.
fn describe(error: &dyn std::error::Error) -> String {
    let mut parts = vec![error.to_string()];
    let mut source = error.source();
    while let Some(cause) = source {
        let text = cause.to_string();
        // Skip a cause that only repeats its parent.
        if parts.last().map(|last| last != &text).unwrap_or(true) {
            parts.push(text);
        }
        source = cause.source();
    }
    parts.join(": ")
}

/// Fetch a URL and return its bytes plus the final URL after redirects.
pub async fn fetch_bytes(url: &str) -> Result<(Vec<u8>, String), FetchError> {
    fetch_bytes_with(url, &[]).await
}

/// POST a JSON body to `url` with the caller's headers, returning the bytes.
///
/// The same client, timeout, user agent and non-2xx rule as
/// [`fetch_bytes_with`], because a collector that posts must fail the way every
/// other ingest path fails. A refusal carries the response body after the
/// status. A JSON endpoint answers a refusal with a body saying *why* — an
/// unknown query id, an expired credential — and that sentence is both the
/// diagnosis the reader is shown and what tells the caller which kind of
/// refusal it is looking at.
pub async fn post_json(
    url: &str,
    headers: &[(&str, &str)],
    body: &str,
) -> Result<Vec<u8>, FetchError> {
    let client = reqwest::Client::builder()
        .timeout(FETCH_TIMEOUT)
        .user_agent("my-timeline-rss/0.1")
        .build()
        .map_err(|e| FetchError::plain(e.to_string()))?;
    let mut request = client
        .post(url)
        .header(reqwest::header::CONTENT_TYPE, "application/json")
        .body(body.to_string());
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let resp = request
        .send()
        .await
        .map_err(|e| FetchError::plain(format!("request failed: {}", describe(&e))))?;
    let status = resp.status();
    if !status.is_success() {
        let detail = resp.text().await.unwrap_or_default();
        let detail = detail.split_whitespace().collect::<Vec<_>>().join(" ");
        let detail: String = detail.chars().take(200).collect();
        return Err(FetchError {
            message: if detail.is_empty() {
                format!("HTTP {status}")
            } else {
                format!("HTTP {status}: {detail}")
            },
            status: Some(status.as_u16()),
        });
    }
    let bytes = resp
        .bytes()
        .await
        .map_err(|e| FetchError::plain(format!("read body failed: {}", describe(&e))))?
        .to_vec();
    Ok(bytes)
}

/// The same, with request headers of the caller's choosing.
///
/// A collector that reads an API rather than a feed sometimes has to send one:
/// Douban's mobile API answers `400` unless the request names its own site as
/// `Referer`. The timeout, the user agent and the rule that a refusal arrives as
/// a [`FetchError`] carrying its status stay here rather than being copied into
/// the source, because every ingest path has to fail the same way. A refusal
/// carries the endpoint's own body after the status as well: gold-price's API
/// answers `404` with `Symbol not found`, and a reader shown only the status
/// cannot tell a broken provider from a URL this build got wrong.
pub async fn fetch_bytes_with(
    url: &str,
    headers: &[(&str, &str)],
) -> Result<(Vec<u8>, String), FetchError> {
    let client = reqwest::Client::builder()
        .timeout(FETCH_TIMEOUT)
        .user_agent("my-timeline-rss/0.1")
        .build()
        .map_err(|e| FetchError::plain(e.to_string()))?;
    let mut request = client.get(url);
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let resp = request
        .send()
        .await
        .map_err(|e| FetchError::plain(format!("request failed: {}", describe(&e))))?;
    let status = resp.status();
    if !status.is_success() {
        // The status travels separately so the caller can recognize a refusal
        // without parsing this message. The body follows it: an endpoint that
        // answers a refusal with a sentence saying *why* is answering the part
        // a reader acts on, and the status alone cannot say it.
        let detail = resp.text().await.unwrap_or_default();
        let detail = detail.split_whitespace().collect::<Vec<_>>().join(" ");
        let detail: String = detail.chars().take(200).collect();
        return Err(FetchError {
            message: if detail.is_empty() {
                format!("HTTP {status}")
            } else {
                format!("HTTP {status}: {detail}")
            },
            status: Some(status.as_u16()),
        });
    }
    let final_url = resp.url().to_string();
    let bytes = resp
        .bytes()
        .await
        .map_err(|e| FetchError::plain(format!("read body failed: {}", describe(&e))))?
        .to_vec();
    Ok((bytes, final_url))
}

/// One article page fetched for full-text extraction.
#[derive(Debug)]
pub struct FetchedPage {
    pub bytes: Vec<u8>,
    /// The address after redirects, which is what relative references resolve
    /// against.
    pub final_url: String,
    pub content_type: Option<String>,
}

/// Fetch an article page with the same client rules as [`fetch_bytes`] — the
/// timeout, user agent, redirect following, and non-2xx refusal — but keep the
/// response's content type and stop reading once [`MAX_PAGE_BYTES`] is
/// exceeded. Used only by the manual full-text fetch.
pub async fn fetch_page(url: &str) -> Result<FetchedPage, FetchError> {
    let client = reqwest::Client::builder()
        .timeout(FETCH_TIMEOUT)
        .user_agent("my-timeline-rss/0.1")
        .build()
        .map_err(|e| FetchError::plain(e.to_string()))?;
    let mut resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| FetchError::plain(format!("request failed: {}", describe(&e))))?;
    let status = resp.status();
    if !status.is_success() {
        let detail = resp.text().await.unwrap_or_default();
        let detail = detail.split_whitespace().collect::<Vec<_>>().join(" ");
        let detail: String = detail.chars().take(200).collect();
        return Err(FetchError {
            message: if detail.is_empty() {
                format!("HTTP {status}")
            } else {
                format!("HTTP {status}: {detail}")
            },
            status: Some(status.as_u16()),
        });
    }
    let final_url = resp.url().to_string();
    let content_type = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .map(str::to_string);
    let mut bytes = Vec::new();
    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| FetchError::plain(format!("read body failed: {}", describe(&e))))?
    {
        if bytes.len() + chunk.len() > MAX_PAGE_BYTES {
            return Err(FetchError::plain(format!(
                "page is larger than {} MB",
                MAX_PAGE_BYTES / (1024 * 1024)
            )));
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(FetchedPage {
        bytes,
        final_url,
        content_type,
    })
}

/// What either ingestion path knows about one entry before the shared rules run.
///
/// A feed supplies these from `feed-rs`; a collector supplies them from whatever
/// it collected. Everything that decides how an entry looks and what it is worth
/// — the sanitising policy, the list snippet, the cover — happens in
/// [`finish_entry`], so a second ingestion path cannot produce a row that renders
/// differently for no visible reason.
pub struct EntryParts<'a> {
    /// The entry's identity. For a feed it is the publisher's GUID (or its link);
    /// for a collector, whatever that source decided it should be. It has to stay
    /// stable across collections, or the same article is stored twice.
    pub guid: &'a str,
    /// The publisher's title, when it gave one worth showing.
    pub title: Option<&'a str>,
    pub link: Option<&'a str>,
    /// The publisher's own abstract, before any tag stripping. Preferred as the
    /// list snippet, because an abstract is exactly what a snippet is for.
    pub summary_html: &'a str,
    /// The body. Used when it carries anything, with the summary standing in
    /// when it does not.
    pub body_html: &'a str,
    /// Last resort for the body, used only when neither the body nor the summary
    /// carries text. For a feed it is Media RSS's `media:description` — the text
    /// a media feed writes where a news feed writes a `description`, and the only
    /// body such an entry has. A collector writes its own body, so it passes
    /// nothing.
    pub fallback_html: &'a str,
    pub published_at: Option<String>,
    /// A cover found in structured metadata. The body is searched when this is
    /// `None`.
    pub declared_cover: Option<String>,
    /// Where relative references in the body resolve against, most specific first.
    pub bases: &'a [&'a str],
    /// The entry's author display name, when the ingestion path knows one.
    /// Empty is treated as absent.
    pub author: Option<&'a str>,
    /// An absolute avatar URL for the entry's author, when known. Empty is
    /// treated as absent. Feeds have no standard avatar field, so this is
    /// normally only set by custom sources that read one.
    pub author_avatar_url: Option<&'a str>,
}

/// Apply the shared ingest rules to one entry.
pub fn finish_entry(parts: EntryParts<'_>) -> ParsedEntry {
    // Prefer full content, fall back to summary, and to a media description when
    // the feed offers neither. Exactly one of the three is stored: appending the
    // last would duplicate a description that repeats the summary, and would
    // change rows that already render.
    let raw = [parts.body_html, parts.summary_html, parts.fallback_html]
        .into_iter()
        .find(|html| !html.trim().is_empty())
        .unwrap_or("");
    // One policy for every ingest path: media allowlist, `srcset`, and the
    // `http`→`https` upgrade a release Android build needs.
    let content_html = sanitize::entry_html(raw);
    // A summary is literally an abstract, so it makes the better snippet;
    // content is only the fallback when the source offers none.
    let excerpt = {
        let from_summary = rowdetail::excerpt_from_html(parts.summary_html);
        if from_summary.is_empty() {
            rowdetail::excerpt_from_html(&content_html)
        } else {
            from_summary
        }
    };
    let image_url = parts
        .declared_cover
        .or_else(|| rowdetail::cover_from_html(&content_html, parts.bases));
    let title = match parts.title {
        Some(title) if !title.trim().is_empty() => title.to_string(),
        _ => "(no title)".to_string(),
    };
    ParsedEntry {
        guid: parts.guid.to_string(),
        title,
        link: parts.link.map(str::to_string),
        content_html,
        excerpt,
        image_url,
        published_at: parts.published_at,
        author: parts
            .author
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .map(str::to_string),
        author_avatar_url: parts
            .author_avatar_url
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .map(str::to_string),
        // Categories are publisher metadata rather than an ingest rule, so
        // `parse_feed` — the one path that reads a feed's own markup — fills
        // them in; every other source constructs an entry with none.
        categories: Vec::new(),
    }
}

/// What either ingestion path knows about one entry before the shared rules run.
///
/// A feed supplies these from `feed-rs`; a collector supplies them from whatever
/// it collected. Everything that decides how an entry looks and what it is worth
/// — the sanitising policy, the list snippet, the cover — happens in
/// [`finish_entry`], so a second ingestion path cannot produce a row that renders
/// differently for no visible reason.
/// Media RSS's `media:description` is the fallback body for an entry whose feed
/// gives it no `description` and no `content:encoded`; a feed may carry several
/// `media` objects (one per `media:group`), so the first non-empty wins, the same
/// way [`rowdetail::declared_cover`] resolves its own conflicts.
fn media_description(entry: &feed_rs::model::Entry) -> &str {
    entry
        .media
        .iter()
        .filter_map(|m| m.description.as_ref())
        .map(|text| text.content.as_str())
        .find(|text| !text.trim().is_empty())
        .unwrap_or("")
}

/// Turn a feed-rs `Person` into a usable author display name.
///
/// feed-rs reads RSS 2.0's `<author>` as `Person { name: "author", email: <value> }`
/// — the literal value in `name` is a placeholder, so a bare email is never an
/// author name. RSS 2.0 values are often `editor@example.com (Jane Doe)`, where
/// the parenthesised part is the person's name; that is what survives here.
fn person_to_author(person: &feed_rs::model::Person) -> Option<String> {
    // RSS 2.0 specifies `<author>` as an email address, but feeds in practice
    // write `editor@example.com (Jane Doe)` or even a plain name there.
    // feed-rs puts the raw value in `email` and a placeholder in `name`.
    if let Some(email) = &person.email {
        if let Some(start) = email.find('(') {
            if let Some(end) = email[start..].find(')') {
                let name = email[start + 1..start + end].trim();
                if !name.is_empty() {
                    return Some(name.to_string());
                }
            }
        }
        // No parenthesised name. A value without `@` is a plain name, not an
        // email — take it as the author. A bare email carries no usable name.
        if !email.contains('@') {
            return Some(email.trim().to_string());
        }
        return None;
    }
    let name = person.name.trim();
    if name.is_empty() || name == "author" || name == "unknown" {
        return None;
    }
    Some(name.to_string())
}

/// Parse feed bytes with feed-rs, apply a rewrite to each entry's content and summary,
/// then sanitize and derive excerpt/cover via `finish_entry`.
///
/// The rewrite receives the raw content HTML and summary HTML for an entry, and returns
/// the rewritten pair. This runs *before* `finish_entry` so the snippet and cover are
/// derived from the rewritten content. `parse_feed` is the identity rewrite.
pub fn parse_feed_with<F>(
    bytes: &[u8],
    mut rewrite: F,
) -> Result<ParsedFeed, String>
where
    F: FnMut(&str, &str) -> (String, String),
{
    // Custom id generator: when a feed entry has no GUID, fall back to its link
    // (empty link -> empty id -> entry filtered out below, never stored without identity).
    let parser = feed_parser::Builder::default()
        .id_generator(|links, _title, _uri| {
            links.first().map(|l| l.href.clone()).unwrap_or_default()
        })
        .build();
    let feed = parser.parse(bytes).map_err(|e| format!("parse failed: {e}"))?;
    let title = feed
        .title
        .map(|t| t.content)
        .filter(|t| !t.trim().is_empty())
        .unwrap_or_else(|| "Untitled feed".to_string());
    let site_url = feed.links.first().map(|l| l.href.clone());
    let icon_url = feed
        .icon
        .or(feed.logo)
        .and_then(|image| {
            let bases: Vec<&str> = site_url.as_deref().into_iter().collect();
            rowdetail::resolve_url(&image.uri, bases.as_slice())
        });

    let entries = feed
        .entries
        .into_iter()
        .map(|e| {
            let link = e.links.first().map(|l| l.href.clone());
            // GUID falls back to link; both missing is filtered out below.
            let guid = if !e.id.trim().is_empty() {
                e.id.trim().to_string()
            } else {
                link.clone().unwrap_or_default()
            };
            let bodies = e.content.as_ref().and_then(|c| c.body.as_deref());
            let raw_body = bodies.unwrap_or("");
            let raw_summary = e.summary.as_ref().map(|s| s.content.as_str()).unwrap_or("");

            // Apply the rewrite to content and summary before finish_entry derives
            // the snippet, cover, and sanitized body.
            let (rewritten_body, rewritten_summary) = rewrite(raw_body, raw_summary);

            let bases = rowdetail::bases_for(&e, site_url.as_deref());
            let mut entry = finish_entry(EntryParts {
                guid: &guid,
                title: e.title.as_ref().map(|t| t.content.as_str()),
                link: link.as_deref(),
                summary_html: &rewritten_summary,
                body_html: &rewritten_body,
                fallback_html: media_description(&e),
                published_at: e.published.or(e.updated).map(|dt| dt.to_rfc3339()),
                declared_cover: rowdetail::declared_cover(&e, site_url.as_deref()),
                bases: &bases,
                author: None,
                author_avatar_url: None,
            });
            // The entry's own author, when the feed declares one. A feed-level
            // author is deliberately not applied to its entries.
            entry.author = e.authors.iter().find_map(person_to_author);
            // The taxonomy the publisher files the item under, as feed-rs read
            // it (`<category>` terms, CDATA included). Empty terms carry no
            // grouping, so they are dropped rather than matched against.
            entry.categories = e
                .categories
                .iter()
                .map(|category| category.term.trim().to_string())
                .filter(|term| !term.is_empty())
                .collect();
            entry
        })
        .filter(|e| !e.guid.is_empty())
        .collect();

    Ok(ParsedFeed {
        title,
        site_url,
        icon_url,
        entries,
    })
}

/// Parse feed bytes with feed-rs and sanitize entry HTML with ammonia (ingest-time).
///
/// Media RSS's `media:description` is the fallback body for an entry whose feed
/// gives it no `description` and no `content:encoded`; a feed may carry several
/// `media` objects (one per `media:group`), so the first non-empty wins, the same
/// way [`rowdetail::declared_cover`] resolves its own conflicts.
pub fn parse_feed(bytes: &[u8]) -> Result<ParsedFeed, String> {
    parse_feed_with(bytes, |body, summary| (body.to_string(), summary.to_string()))
}

/// Store a parsed feed and its entries; returns what the store wrote.
///
/// One transaction covers the feed row, its entries, and the mark application:
/// a feed is never observable half-stored, and the before/after count of its
/// entries is exact.
pub fn store_feed(conn: &Connection, url: &str, parsed: &ParsedFeed) -> Result<StoredFeed, String> {
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    let feed_id = db::insert_or_update_feed(&tx, url, &parsed.title, parsed.site_url.as_deref(), parsed.icon_url.as_deref())
        .map_err(|e| e.to_string())?;
    let before = db::count_feed_entries(&tx, feed_id).map_err(|e| e.to_string())?;
    let window = db::load_retention(&tx)?.window_days();
    // A noisy feed can offer hundreds of items in one fetch. The configured
    // cap takes the first N entries the feed lists (its own order, newest
    // first in practice) and drops the rest before anything is written; rows
    // already stored are not removed by the cap, so narrowing it never
    // deletes the reader's library.
    let cap = db::feed_max_entries(&tx, feed_id).map_err(|e| e.to_string())?;
    let considered = match cap {
        Some(n) => &parsed.entries[..(n as usize).min(parsed.entries.len())],
        None => &parsed.entries[..],
    };
    for e in considered {
        // The write side of the retention window: an over-age item is left
        // out here rather than pruned later, so a feed whose payload still
        // carries old items cannot reintroduce rows a cleanup removed. With
        // retention off, nothing is refused.
        if window.is_some_and(|days| db::entry_over_window(e.published_at.as_deref(), days)) {
            continue;
        }
        db::upsert_entry(
            &tx,
            feed_id,
            &e.guid,
            &e.title,
            e.link.as_deref(),
            &e.content_html,
            &e.excerpt,
            e.image_url.as_deref(),
            e.published_at.as_deref(),
            e.author.as_deref(),
            e.author_avatar_url.as_deref(),
        )
        .map_err(|e| e.to_string())?;
    }
    let after = db::count_feed_entries(&tx, feed_id).map_err(|e| e.to_string())?;
    // A star or read mark can be recorded before its entry arrives. This is the
    // moment the entry does arrive, so the stored intent is applied now.
    db::apply_marks_to_entries(&tx, Some(feed_id)).map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(StoredFeed {
        feed_id,
        new_entries: after.saturating_sub(before) as u32,
    })
}

/// The parsed entries for `url`: collected by a source this build provides, or
/// fetched and parsed as a feed.
///
/// This is the only place the two ingestion paths meet, and both end in the same
/// `ParsedFeed`, so everything below — sanitising, snippets, covers, storage,
/// identity pairing — is written once.
async fn parsed_from(url: &str) -> Result<ParsedFeed, FetchError> {
    match crate::sources::resolve(url) {
        Ok(resolved) => resolved.source.collect(&resolved.url).await,
        Err(crate::sources::ResolveError::NotCustom) => {
            let (bytes, _final_url) = fetch_bytes(url).await?;
            parse_feed(&bytes).map_err(FetchError::plain)
        }
        // A subscription whose source this build does not provide: permanent, and
        // not a network problem, so it says what it is.
        Err(crate::sources::ResolveError::Rejected(message)) => Err(FetchError::plain(message)),
    }
}

/// Fetch + parse + store for one feed, recording the attempt on the feed row
/// and in the refresh log. Returns how many entries the store added.
pub async fn fetch_and_store(
    conn: &std::sync::Mutex<Connection>,
    feed_id: i64,
    url: &str,
) -> Result<u32, FetchError> {
    let result = async {
        let parsed = parsed_from(url).await?;
        let guard = conn
            .lock()
            .map_err(|e| FetchError::plain(e.to_string()))?;
        store_feed(&guard, url, &parsed)
            .map(|stored| stored.new_entries)
            .map_err(FetchError::plain)
    }
    .await;

    let now = Utc::now().to_rfc3339();
    if let Ok(guard) = conn.lock() {
        let (new_entries, status, error) = match &result {
            Ok(added) => (*added, None, None),
            Err(e) => (0, e.status, Some(e.message.as_str())),
        };
        let _ = db::record_refresh_attempt(&guard, feed_id, &now, new_entries, status, error);
    }
    result
}

/// Whether the bytes look like a feed we can parse.
#[cfg(test)]
pub fn looks_like_feed(bytes: &[u8]) -> bool {
    parse_feed(bytes).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{open_memory, list_all_entries, EntryScope};

    const FIXTURE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0">
  <channel>
    <title>Fixture Feed</title>
    <link>https://fixture.example/</link>
    <item>
      <title>First post</title>
      <link>https://fixture.example/1</link>
      <guid isPermaLink="false">post-1</guid>
      <description>&lt;p&gt;Hello &lt;script&gt;alert(1)&lt;/script&gt;world&lt;/p&gt;</description>
      <pubDate>Mon, 01 Jan 2026 00:00:00 +0000</pubDate>
    </item>
    <item>
      <title>Second post</title>
      <link>https://fixture.example/2</link>
      <description>summary only</description>
    </item>
  </channel>
</rss>"#;

    #[test]
    fn parses_fixture_and_sanitizes_script_tags() {
        let parsed = parse_feed(FIXTURE.as_bytes()).unwrap();
        assert_eq!(parsed.title, "Fixture Feed");
        assert_eq!(parsed.entries.len(), 2);

        let first = &parsed.entries[0];
        assert_eq!(first.guid, "post-1");
        assert!(!first.content_html.contains("<script"), "script must be stripped");
        assert!(first.content_html.contains("Hello"));
        assert_eq!(first.published_at.as_deref(), Some("2026-01-01T00:00:00+00:00"));

        let second = &parsed.entries[1];
        assert_eq!(second.guid, "https://fixture.example/2", "guid falls back to link");
        assert!(second.published_at.is_none());
    }

    /// The publisher's taxonomy is carried through, so a source can decide on
    /// the grouping the site itself maintains. CDATA and surrounding space are
    /// folded into the declared term, an empty term carries no grouping and is
    /// dropped, and an item that declares no category carries none.
    #[test]
    fn categories_are_the_publishers_terms_in_order() {
        let feed = concat!(
            r#"<?xml version="1.0" encoding="UTF-8"?>"#,
            r#"<rss version="2.0"><channel><title>C</title><link>https://c.example/</link>"#,
            r#"<item><title>Digest</title><link>https://c.example/d</link>"#,
            r#"<guid isPermaLink="false">d-1</guid>"#,
            r#"<category><![CDATA[Updates Digest]]></category>"#,
            r#"<category> Lossless Repack </category>"#,
            r#"<category></category></item></channel></rss>"#,
        );
        let parsed = parse_feed(feed.as_bytes()).unwrap();
        assert_eq!(
            parsed.entries[0].categories,
            vec!["Updates Digest", "Lossless Repack"],
            "CDATA and whitespace resolve to the declared terms, in order"
        );

        let fixture = parse_feed(FIXTURE.as_bytes()).unwrap();
        assert!(
            fixture.entries.iter().all(|entry| entry.categories.is_empty()),
            "an item that declares no category carries none"
        );
    }

    const MEDIA_FIXTURE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0">
  <channel>
    <title>Media Feed</title>
    <link>https://media.example/</link>
    <item>
      <title>Clip</title>
      <link>https://media.example/1</link>
      <guid isPermaLink="false">m-1</guid>
      <description>&lt;p&gt;&lt;img src="http://img.example/shot.jpg"&gt;&lt;video autoplay&gt;&lt;source src="https://cdn.example/t.webm" type="video/webm"&gt;&lt;/video&gt;&lt;/p&gt;</description>
    </item>
  </channel>
</rss>"#;

    #[test]
    fn ingest_keeps_a_feeds_media_and_upgrades_its_http_resources() {
        let parsed = parse_feed(MEDIA_FIXTURE.as_bytes()).unwrap();
        let entry = &parsed.entries[0];
        let html = &entry.content_html;
        assert!(html.contains("<video"), "{html}");
        assert!(
            html.contains(r#"<source src="https://cdn.example/t.webm" type="video/webm">"#),
            "{html}"
        );
        assert!(html.contains(r#"src="https://img.example/shot.jpg"#), "{html}");
        assert!(!html.contains("autoplay"), "{html}");
        // The row cover is derived through the same rule, so a feed that still
        // points at `http` does not leave a cleartext cover in the list either.
        assert_eq!(
            entry.image_url.as_deref(),
            Some("https://img.example/shot.jpg")
        );
    }

    /// A Media RSS shape: the item's only prose is `media:description`, which a
    /// news feed would have written into `description`. The second item carries
    /// both, to state which one wins.
    const MEDIA_DESCRIPTION_FIXTURE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0" xmlns:media="http://search.yahoo.com/mrss/">
  <channel>
    <title>Media Description Feed</title>
    <link>https://mrss.example/</link>
    <item>
      <title>Photo of the day</title>
      <link>https://mrss.example/1</link>
      <guid isPermaLink="false">md-1</guid>
      <media:group>
        <media:content url="https://img.example/one.jpg" type="image/jpeg"/>
        <media:description>Sunset over the harbour, taken from the north pier.</media:description>
      </media:group>
    </item>
    <item>
      <title>Both</title>
      <link>https://mrss.example/2</link>
      <guid isPermaLink="false">md-2</guid>
      <description>The publisher's own abstract.</description>
      <media:description>A media caption that must not be stored.</media:description>
    </item>
    <item>
      <title>Nothing at all</title>
      <link>https://mrss.example/3</link>
      <guid isPermaLink="false">md-3</guid>
    </item>
    <item>
      <title>Markup in the description</title>
      <link>https://mrss.example/4</link>
      <guid isPermaLink="false">md-4</guid>
      <media:description>&lt;p&gt;A &lt;b&gt;paragraph&lt;/b&gt; &amp; a tail.&lt;/p&gt;&lt;script&gt;alert(1)&lt;/script&gt;
</media:description>
    </item>
  </channel>
</rss>"#;

    #[test]
    fn media_description_is_the_body_when_the_feed_gives_none() {
        let parsed = parse_feed(MEDIA_DESCRIPTION_FIXTURE.as_bytes()).unwrap();
        let entry = &parsed.entries[0];
        assert!(
            entry.content_html.contains("Sunset over the harbour"),
            "{}",
            entry.content_html
        );
        assert_eq!(
            entry.excerpt, "Sunset over the harbour, taken from the north pier.",
            "the snippet follows from the body without a rule of its own"
        );
    }

    #[test]
    fn a_media_description_never_displaces_a_summary() {
        let parsed = parse_feed(MEDIA_DESCRIPTION_FIXTURE.as_bytes()).unwrap();
        let entry = &parsed.entries[1];
        assert!(
            !entry.content_html.contains("must not be stored"),
            "{}",
            entry.content_html
        );
        assert_eq!(entry.excerpt, "The publisher's own abstract.");
    }

    #[test]
    fn an_entry_with_no_text_at_all_is_still_stored() {
        let parsed = parse_feed(MEDIA_DESCRIPTION_FIXTURE.as_bytes()).unwrap();
        let entry = &parsed.entries[2];
        assert_eq!(entry.title, "Nothing at all");
        assert_eq!(entry.content_html, "");
        assert_eq!(entry.excerpt, "");
    }

    #[test]
    fn a_media_description_with_markup_is_sanitized() {
        let parsed = parse_feed(MEDIA_DESCRIPTION_FIXTURE.as_bytes()).unwrap();
        let html = &parsed.entries[3].content_html;
        assert!(html.contains("<p>A <b>paragraph</b> &amp; a tail.</p>"), "{html}");
        assert!(!html.contains("<script"), "{html}");
        assert!(!html.contains("&lt;p&gt;"), "markup must render, not be escaped: {html}");
    }

    const DETAIL_FIXTURE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0" xmlns:content="http://purl.org/rss/1.0/modules/content/"
     xmlns:media="http://search.yahoo.com/mrss/">
  <channel>
    <title>Detail Feed</title>
    <link>https://detail.example/</link>
    <item>
      <title>Both summary and content</title>
      <link>https://detail.example/1</link>
      <guid>d-1</guid>
      <description>&lt;p&gt;The publisher's own &lt;b&gt;abstract&lt;/b&gt;.&lt;/p&gt;</description>
      <content:encoded><![CDATA[<p>Full body text that should not become the excerpt.</p>]]></content:encoded>
      <media:thumbnail url="https://img.example/thumb.jpg"/>
    </item>
    <item>
      <title>Content only</title>
      <link>https://detail.example/2</link>
      <guid>d-2</guid>
      <content:encoded><![CDATA[<p>Body &amp; nothing else</p>]]></content:encoded>
    </item>
    <item>
      <title>No picture</title>
      <link>https://detail.example/3</link>
      <guid>d-3</guid>
      <description>Plain description, no images.</description>
    </item>
  </channel>
</rss>"#;

    #[test]
    fn excerpt_prefers_the_feed_summary() {
        let parsed = parse_feed(DETAIL_FIXTURE.as_bytes()).unwrap();
        assert_eq!(
            parsed.entries[0].excerpt,
            "The publisher's own abstract.",
            "the summary is the better snippet"
        );
    }

    #[test]
    fn excerpt_falls_back_to_content() {
        let parsed = parse_feed(DETAIL_FIXTURE.as_bytes()).unwrap();
        assert_eq!(parsed.entries[1].excerpt, "Body & nothing else");
    }

    #[test]
    fn cover_is_parsed_when_the_entry_has_one() {
        let parsed = parse_feed(DETAIL_FIXTURE.as_bytes()).unwrap();
        assert_eq!(
            parsed.entries[0].image_url.as_deref(),
            Some("https://img.example/thumb.jpg")
        );
    }

    #[test]
    fn entry_without_images_has_no_cover() {
        let parsed = parse_feed(DETAIL_FIXTURE.as_bytes()).unwrap();
        assert_eq!(parsed.entries[2].image_url, None);
        assert_eq!(parsed.entries[2].excerpt, "Plain description, no images.");
    }

    /// The rules a collector relies on, exercised without a feed: no title, no
    /// published time, and a cover that only the body knows about.
    #[test]
    fn entry_parts_without_title_or_date_still_produce_a_row() {
        let bases = ["https://site.example/posts/1"];
        let entry = finish_entry(EntryParts {
            guid: "https://site.example/posts/1",
            title: None,
            link: Some("https://site.example/posts/1"),
            summary_html: "",
            body_html: r#"<p>Body text</p><img src="/cover.jpg">"#,
            fallback_html: "",
            published_at: None,
            declared_cover: None,
            bases: &bases,
            author: None,
            author_avatar_url: None,
        });

        assert_eq!(entry.title, "(no title)");
        assert_eq!(entry.published_at, None);
        assert_eq!(entry.excerpt, "Body text");
        assert_eq!(
            entry.image_url.as_deref(),
            Some("https://site.example/cover.jpg"),
            "a relative body image resolves against the entry's own address"
        );
    }

    #[test]
    fn a_declared_cover_beats_the_body_image() {
        let bases = ["https://site.example/posts/1"];
        let entry = finish_entry(EntryParts {
            guid: "g",
            title: Some("T"),
            link: Some("https://site.example/posts/1"),
            summary_html: "",
            body_html: r#"<img src="https://img.example/inline.jpg">"#,
            fallback_html: "",
            published_at: None,
            declared_cover: Some("https://img.example/declared.jpg".into()),
            bases: &bases,
            author: None,
            author_avatar_url: None,
        });
        assert_eq!(
            entry.image_url.as_deref(),
            Some("https://img.example/declared.jpg")
        );
    }

    #[test]
    fn rejects_non_feed_bytes() {
        assert!(parse_feed(b"<html><body>not a feed</body></html>").is_err());
        assert!(!looks_like_feed(b"<html><body>not a feed</body></html>"));
    }

    /// A local server that answers with the request head it received, so a test
    /// can assert what actually went over the wire. The one in `reader.rs`
    /// answers by path instead, which cannot show a header at all.
    fn echo_server() -> String {
        use std::io::{Read, Write};
        use std::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let mut buf = [0u8; 4096];
                let n = stream.read(&mut buf).unwrap_or(0);
                let body = String::from_utf8_lossy(&buf[..n]).to_string();
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(resp.as_bytes());
            }
        });
        format!("http://{addr}")
    }

    #[tokio::test]
    async fn extra_headers_reach_the_wire() {
        let base = echo_server();
        let (bytes, _) = fetch_bytes_with(&base, &[("Referer", "https://m.douban.com/movie/")])
            .await
            .unwrap();
        let head = String::from_utf8_lossy(&bytes).to_ascii_lowercase();
        assert!(
            head.contains("referer: https://m.douban.com/movie/"),
            "the referer is what Douban refuses a request for: {head}"
        );
    }

    #[tokio::test]
    async fn no_headers_are_sent_that_nobody_asked_for() {
        let base = echo_server();
        let (bytes, _) = fetch_bytes(&base).await.unwrap();
        let head = String::from_utf8_lossy(&bytes).to_ascii_lowercase();
        assert!(!head.contains("referer:"), "{head}");
    }

    /// A local server that answers every request with `status` and `body`.
    fn status_server(status: u16, body: &str) -> String {
        use std::io::{Read, Write};
        use std::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let body = body.to_string();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let mut buf = [0u8; 4096];
                let _ = stream.read(&mut buf);
                let resp = format!(
                    "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(resp.as_bytes());
            }
        });
        format!("http://{addr}")
    }

    #[tokio::test]
    async fn post_json_sends_its_body_and_headers() {
        let base = echo_server();
        let bytes = post_json(
            &base,
            &[("x-csrf-token", "tok-1"), ("authorization", "Bearer public")],
            r#"{"variables":{"count":20}}"#,
        )
        .await
        .unwrap();
        let echoed = String::from_utf8_lossy(&bytes).to_ascii_lowercase();

        assert!(echoed.starts_with("post /"), "{echoed}");
        assert!(
            echoed.contains("content-type: application/json"),
            "{echoed}"
        );
        assert!(echoed.contains("x-csrf-token: tok-1"), "{echoed}");
        assert!(echoed.contains("authorization: bearer public"), "{echoed}");
        assert!(
            echoed.contains(r#"{"variables":{"count":20}}"#),
            "the body is what the endpoint reads: {echoed}"
        );
    }

    #[tokio::test]
    async fn a_post_refusal_carries_its_status_and_what_the_endpoint_said() {
        let base = status_server(
            404,
            r#"{"errors":[{"message":"No query found by id: old-id"}]}"#,
        );

        let error = post_json(&base, &[], "{}").await.unwrap_err();

        assert_eq!(error.status, Some(404));
        assert!(error.message.starts_with("HTTP 404"), "{}", error.message);
        assert!(
            error.message.contains("No query found by id"),
            "the reason is the part a caller acts on: {}",
            error.message
        );
    }

    #[tokio::test]
    async fn a_post_refusal_without_a_body_says_only_the_status() {
        let base = status_server(403, "");

        let error = post_json(&base, &[], "{}").await.unwrap_err();

        assert_eq!(error.status, Some(403));
        // `StatusCode`'s Display carries the reason phrase, exactly as the plain
        // fetch's refusal does.
        assert_eq!(error.message, "HTTP 403 Forbidden");
    }

    #[tokio::test]
    async fn a_get_refusal_carries_its_status_and_what_the_endpoint_said() {
        let base = status_server(404, r#"{"error": "Symbol not found"}"#);

        let error = fetch_bytes(&base).await.unwrap_err();

        assert_eq!(error.status, Some(404));
        assert!(error.message.starts_with("HTTP 404"), "{}", error.message);
        assert!(
            error.message.contains("Symbol not found"),
            "the sentence the endpoint answered with is the diagnosis: {}",
            error.message
        );
    }

    /// A refusal with no body says only the status: there is no sentence to
    /// append, and inventing one would read as a diagnosis the endpoint never
    /// gave.
    #[tokio::test]
    async fn a_get_refusal_without_a_body_says_only_the_status() {
        let base = status_server(403, "");

        let error = fetch_bytes(&base).await.unwrap_err();

        assert_eq!(error.status, Some(403));
        assert_eq!(error.message, "HTTP 403 Forbidden");
    }

    /// A page server for `fetch_page`: redirects `/old` to `/new`, serves an
    /// HTML page there, and answers `/big` with a body over the cap.
    fn page_server() -> String {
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
                match path.as_str() {
                    "/old" => {
                        let _ = stream.write_all(
                            b"HTTP/1.1 302 Found\r\nLocation: /new\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                        );
                    }
                    "/big" => {
                        let body = vec![b'a'; MAX_PAGE_BYTES + 1];
                        let head = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            body.len()
                        );
                        let _ = stream.write_all(head.as_bytes());
                        let _ = stream.write_all(&body);
                    }
                    _ => {
                        let body = "<html><body>new page</body></html>";
                        let resp = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                            body.len()
                        );
                        let _ = stream.write_all(resp.as_bytes());
                    }
                }
            }
        });
        format!("http://{addr}")
    }

    #[tokio::test]
    async fn fetch_page_reports_the_final_url_and_content_type() {
        let base = page_server();
        let page = fetch_page(&format!("{base}/old")).await.unwrap();

        assert!(page.final_url.ends_with("/new"), "{}", page.final_url);
        assert_eq!(page.content_type.as_deref(), Some("text/html; charset=utf-8"));
        assert!(String::from_utf8_lossy(&page.bytes).contains("new page"));
    }

    #[tokio::test]
    async fn fetch_page_refusal_carries_its_status() {
        let base = status_server(404, "missing");
        let error = fetch_page(&base).await.unwrap_err();

        assert_eq!(error.status, Some(404));
        assert!(error.message.starts_with("HTTP 404"), "{}", error.message);
    }

    #[tokio::test]
    async fn fetch_page_rejects_a_body_over_the_cap() {
        let base = page_server();
        let error = fetch_page(&format!("{base}/big")).await.unwrap_err();

        assert!(error.message.contains("larger than"), "{}", error.message);
        assert_eq!(error.status, None, "nothing about the server's answer failed");
    }

    /// The refresh path does not know what a source is: a subscription whose URL
    /// names one is collected and stored through exactly the same door as a feed.
    #[tokio::test]
    async fn a_custom_source_is_collected_through_the_same_store() {
        let conn = std::sync::Mutex::new(open_memory().unwrap());
        let url = crate::sources::fixture::URL;
        let feed_id = {
            let guard = conn.lock().unwrap();
            db::insert_or_update_feed(&guard, url, "Fixture Source", None, None).unwrap()
        };

        let added = fetch_and_store(&conn, feed_id, url).await.unwrap();

        assert_eq!(added, 2, "both collected entries are new");
        let guard = conn.lock().unwrap();
        assert_eq!(db::count_feed_entries(&guard, feed_id).unwrap(), 2);
        let feed = db::get_feed(&guard, feed_id).unwrap().unwrap();
        assert!(feed.last_fetched_at.is_some(), "a collection counts as a fetch");
        let log = db::list_refresh_log(&guard, Some(feed_id), false, None, 10).unwrap();
        assert_eq!(log.len(), 1);
        assert!(log[0].ok);
        assert_eq!(log[0].new_entries, 2, "the attempt records what it added");
        assert_eq!(log[0].http_status, None);
        assert_eq!(log[0].error, None);
    }

    #[tokio::test]
    async fn a_failed_collection_is_recorded_in_the_refresh_log() {
        let conn = std::sync::Mutex::new(open_memory().unwrap());
        let url = crate::sources::fixture::BROKEN_URL;
        let feed_id = {
            let guard = conn.lock().unwrap();
            db::insert_or_update_feed(&guard, url, "Fixture Source", None, None).unwrap()
        };

        let error = fetch_and_store(&conn, feed_id, url).await.unwrap_err();

        assert!(error.message.contains("fixture source is broken"), "{}", error.message);
        assert_eq!(error.status, None, "no response was involved");
        let guard = conn.lock().unwrap();
        let log = db::list_refresh_log(&guard, Some(feed_id), false, None, 10).unwrap();
        assert_eq!(log.len(), 1);
        assert!(!log[0].ok);
        assert_eq!(log[0].new_entries, 0);
        assert_eq!(log[0].error.as_deref(), Some("fixture source is broken"));
        assert_eq!(log[0].http_status, None, "nothing answered, so no status");
        assert_eq!(db::count_feed_entries(&guard, feed_id).unwrap(), 0);
    }

    #[test]
    fn store_then_refetch_updates_without_duplicates() {
        let conn = open_memory().unwrap();
        // The fixture's fixed 2026 date ages out under the default one-year
        // retention window; this case is about de-duplication, not retention.
        db::save_retention(&conn, db::RetentionSetting::Never).unwrap();
        let parsed = parse_feed(FIXTURE.as_bytes()).unwrap();

        let first = store_feed(&conn, "https://fixture.example/rss", &parsed).unwrap();
        let second = store_feed(&conn, "https://fixture.example/rss", &parsed).unwrap();

        let entries = list_all_entries(&conn, "all", EntryScope::All).unwrap();
        assert_eq!(entries.len(), 2, "re-storing the same feed must not duplicate");
        let feeds = db::list_feeds(&conn).unwrap();
        assert_eq!(feeds.len(), 1);
        assert_eq!(feeds[0].id, first.feed_id);
        assert_eq!(feeds[0].title, "Fixture Feed");
        // What the summary in the refresh panel reports.
        assert_eq!(first.new_entries, 2, "a first store adds every entry");
        assert_eq!(second.new_entries, 0, "an unchanged re-store adds nothing");
    }

    /// A feed that lists far more than the reader wants to keep is capped at
    /// the front of its own list: the first N entries are considered and the
    /// rest dropped before anything is stored. Widening the cap later brings
    /// the previously dropped entries in; narrowing it never deletes rows the
    /// library already holds.
    #[test]
    fn a_configured_cap_stores_only_the_first_n_entries_of_each_fetch() {
        let items: String = (1..=5)
            .map(|i| {
                format!(
                    r#"<item><title>Entry {i}</title><link>https://many.example/{i}</link><guid>m-{i}</guid><description>Body {i}</description></item>"#
                )
            })
            .collect();
        let xml = format!(
            r#"<?xml version="1.0"?><rss version="2.0"><channel><title>Many</title><link>https://many.example/</link>{items}</channel></rss>"#
        );
        let parsed = parse_feed(xml.as_bytes()).unwrap();
        assert_eq!(parsed.entries.len(), 5);
        let conn = open_memory().unwrap();
        let feed = db::insert_or_update_feed(&conn, "https://many.example/rss", "Many", None, None)
            .unwrap();
        db::set_feed_max_entries(&conn, feed, Some(2)).unwrap();

        let first = store_feed(&conn, "https://many.example/rss", &parsed).unwrap();
        assert_eq!(first.new_entries, 2, "only the first two entries are taken");
        assert_eq!(db::count_feed_entries(&conn, feed).unwrap(), 2);
        let stored: Vec<String> = {
            let mut stmt = conn
                .prepare("SELECT guid FROM entries ORDER BY guid")
                .unwrap();
            let rows = stmt.query_map([], |r| r.get(0)).unwrap();
            rows.collect::<Result<_, _>>().unwrap()
        };
        assert_eq!(stored, vec!["m-1", "m-2"]);

        // Re-fetching the same unchanged feed adds nothing beyond the cap.
        let second = store_feed(&conn, "https://many.example/rss", &parsed).unwrap();
        assert_eq!(second.new_entries, 0);
        assert_eq!(db::count_feed_entries(&conn, feed).unwrap(), 2);

        // A wider cap admits the next entries, still from the front.
        db::set_feed_max_entries(&conn, feed, Some(4)).unwrap();
        let widened = store_feed(&conn, "https://many.example/rss", &parsed).unwrap();
        assert_eq!(widened.new_entries, 2);
        assert_eq!(db::count_feed_entries(&conn, feed).unwrap(), 4);

        // Clearing the cap takes every entry the feed offers.
        db::set_feed_max_entries(&conn, feed, None).unwrap();
        let uncapped = store_feed(&conn, "https://many.example/rss", &parsed).unwrap();
        assert_eq!(uncapped.new_entries, 1);
        assert_eq!(db::count_feed_entries(&conn, feed).unwrap(), 5);

        // Narrowing the cap does not remove rows already stored.
        db::set_feed_max_entries(&conn, feed, Some(1)).unwrap();
        store_feed(&conn, "https://many.example/rss", &parsed).unwrap();
        assert_eq!(db::count_feed_entries(&conn, feed).unwrap(), 5);
    }

    #[test]
    fn store_reports_only_the_entries_it_added() {
        let conn = open_memory().unwrap();
        // The fixture's fixed 2026 date ages out under the default one-year
        // retention window; this case is about counting arrivals.
        db::save_retention(&conn, db::RetentionSetting::Never).unwrap();
        let first = parse_feed(FIXTURE.as_bytes()).unwrap();
        store_feed(&conn, "https://fixture.example/rss", &first).unwrap();

        // A later fetch that carries one already-stored entry and one new one.
        let mut grown = parse_feed(FIXTURE.as_bytes()).unwrap();
        grown.entries.push(ParsedEntry {
            guid: "post-3".into(),
            title: "Third post".into(),
            link: Some("https://fixture.example/3".into()),
            content_html: "<p>Third</p>".into(),
            excerpt: "Third".into(),
            image_url: None,
            published_at: None,
            categories: Vec::new(),
            author: None,
            author_avatar_url: None,
        });
        let stored = store_feed(&conn, "https://fixture.example/rss", &grown).unwrap();

        assert_eq!(stored.new_entries, 1, "only the unfamiliar entry counts");
        assert_eq!(db::count_feed_entries(&conn, stored.feed_id).unwrap(), 3);
    }

    /// The whole store is one transaction: a failure part-way leaves neither a
    /// feed row nor the entries that were written before it.
    #[test]
    fn a_failed_store_leaves_nothing_behind() {
        let conn = open_memory().unwrap();
        conn.execute_batch(
            "CREATE TRIGGER reject_second BEFORE INSERT ON entries
             WHEN NEW.guid = 'https://fixture.example/2'
             BEGIN SELECT RAISE(ABORT, 'injected failure'); END;",
        )
        .unwrap();
        let parsed = parse_feed(FIXTURE.as_bytes()).unwrap();

        let result = store_feed(&conn, "https://fixture.example/rss", &parsed);

        assert!(result.is_err(), "the injected failure must surface");
        assert_eq!(db::list_feeds(&conn).unwrap().len(), 0, "no feed row survives");
        assert_eq!(
            conn.query_row("SELECT COUNT(*) FROM entries", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            0,
            "the first entry is rolled back too"
        );
    }

    /// `describe` exists because reqwest's top-level message is the same for
    /// every transport failure; the causes are what identify the failure.
    #[test]
    fn describe_keeps_the_cause_chain() {
        #[derive(Debug)]
        struct Cause(&'static str, Option<Box<Cause>>);
        impl std::fmt::Display for Cause {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                write!(f, "{}", self.0)
            }
        }
        impl std::error::Error for Cause {
            fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
                self.1.as_deref().map(|c| c as &dyn std::error::Error)
            }
        }

        let error = Cause(
            "request failed",
            Some(Box::new(Cause(
                "error sending request for url (https://example.test/feed)",
                Some(Box::new(Cause("dns error", Some(Box::new(Cause("failed to lookup address information: Name or service not known", None)))))),
            ))),
        );

        let described = describe(&error);
        assert!(described.starts_with("request failed: "));
        assert!(described.contains("dns error"), "got: {described}");
        assert!(
            described.contains("failed to lookup address information"),
            "got: {described}"
        );
    }

    /// A cause that only repeats its parent is not printed twice.
    #[test]
    fn describe_does_not_repeat_itself() {
        #[derive(Debug)]
        struct Same;
        impl std::fmt::Display for Same {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                write!(f, "same text")
            }
        }
        impl std::error::Error for Same {}

        let error = Same;
        assert_eq!(describe(&error), "same text");
    }

    /// One item far outside any window and one just inside — the shape an
    /// archive-carrying feed presents on every fetch.
    fn retention_fixture(now: chrono::DateTime<Utc>) -> String {
        let old = chrono::DateTime::parse_from_rfc3339("2021-01-01T00:00:00+00:00").unwrap();
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0">
  <channel>
    <title>Retention Feed</title>
    <link>https://fixture.example/</link>
    <item>
      <title>Old post</title>
      <link>https://fixture.example/old</link>
      <guid isPermaLink="false">old-1</guid>
      <pubDate>{}</pubDate>
      <description>old body</description>
    </item>
    <item>
      <title>Fresh post</title>
      <link>https://fixture.example/fresh</link>
      <guid isPermaLink="false">fresh-1</guid>
      <pubDate>{}</pubDate>
      <description>fresh body</description>
    </item>
  </channel>
</rss>"#,
            old.format("%a, %d %b %Y %H:%M:%S +00:00"),
            now.format("%a, %d %b %Y %H:%M:%S +00:00")
        )
    }

    #[test]
    fn the_floor_refuses_over_age_items_and_stores_the_rest() {
        let conn = open_memory().unwrap();
        db::save_retention(&conn, db::RetentionSetting::Days90).unwrap();
        let parsed = parse_feed(retention_fixture(Utc::now()).as_bytes()).unwrap();

        let stored = store_feed(&conn, "https://fixture.example/rss", &parsed).unwrap();

        assert_eq!(stored.new_entries, 1, "only the in-window item is stored");
        let guids: Vec<String> = {
            let mut stmt = conn.prepare("SELECT guid FROM entries ORDER BY guid").unwrap();
            let rows = stmt.query_map([], |row| row.get::<_, String>(0)).unwrap();
            rows.collect::<Result<_, _>>().unwrap()
        };
        assert_eq!(
            guids,
            vec!["fresh-1"],
            "the over-age item is left out at write time"
        );
    }

    #[test]
    fn retention_off_stores_everything_the_feed_carries() {
        let conn = open_memory().unwrap();
        db::save_retention(&conn, db::RetentionSetting::Never).unwrap();
        let parsed = parse_feed(retention_fixture(Utc::now()).as_bytes()).unwrap();

        let stored = store_feed(&conn, "https://fixture.example/rss", &parsed).unwrap();

        assert_eq!(stored.new_entries, 2, "with retention off nothing is refused");
    }

    /// The churn the floor exists to stop: a row a cleanup removed, from a
    /// payload the feed still carries, must not come back on the next fetch.
    #[test]
    fn a_pruned_item_does_not_come_back_on_the_next_refresh() {
        let conn = open_memory().unwrap();
        db::save_retention(&conn, db::RetentionSetting::Days90).unwrap();
        let feed =
            db::insert_or_update_feed(&conn, "https://fixture.example/rss", "R", None, None).unwrap();
        // Stored before this build existed — no floor stood in its way then.
        conn.execute(
            "INSERT INTO entries (feed_id, guid, title, content_html, published_at, created_at)
             VALUES (?1, 'old-1', 'Old', '<p>x</p>', '2021-01-01T00:00:00+00:00', datetime('now'))",
            rusqlite::params![feed],
        )
        .unwrap();

        assert_eq!(
            db::prune_next_batch(&conn).unwrap(),
            1,
            "the cleanup removes it"
        );

        let parsed = parse_feed(retention_fixture(Utc::now()).as_bytes()).unwrap();
        let stored = store_feed(&conn, "https://fixture.example/rss", &parsed).unwrap();

        assert_eq!(stored.new_entries, 1, "only the fresh item is stored");
        let old: i64 = conn
            .query_row("SELECT count(*) FROM entries WHERE guid = 'old-1'", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(old, 0, "the old item stays gone");
    }

    /// Test for `parse_feed_with`: a rewrite changing the stored snippet.
    #[test]
    fn parse_feed_with_rewrite_changes_snippet() {
        // An entry whose content carries a marker that should be removed by the rewrite.
        const REWRITE_FIXTURE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0">
  <channel>
    <title>Rewrite Feed</title>
    <link>https://rewrite.example/</link>
    <item>
      <title>With marker</title>
      <link>https://rewrite.example/1</link>
      <guid isPermaLink="false">rw-1</guid>
      <description>&lt;p&gt;Summary with MARKER&lt;/p&gt;</description>
      <content:encoded><![CDATA[<p>Body with MARKER to remove</p>]]></content:encoded>
      <pubDate>Mon, 01 Jan 2026 00:00:00 +0000</pubDate>
    </item>
    <item>
      <title>Empty description with marker</title>
      <link>https://rewrite.example/2</link>
      <guid isPermaLink="false">rw-2</guid>
      <description></description>
      <content:encoded><![CDATA[<p>Body with MARKER and no summary</p>]]></content:encoded>
    </item>
    <item>
      <title>No marker</title>
      <link>https://rewrite.example/3</link>
      <guid isPermaLink="false">rw-3</guid>
      <description>&lt;p&gt;Clean summary&lt;/p&gt;</description>
      <content:encoded><![CDATA[<p>Clean body</p>]]></content:encoded>
    </item>
  </channel>
</rss>"#;

        let parsed = parse_feed_with(REWRITE_FIXTURE.as_bytes(), |body, summary| {
            // Remove "MARKER" from both body and summary
            let clean_body = body.replace("MARKER", "").replace("  ", " ").trim().to_string();
            let clean_summary = summary.replace("MARKER", "").replace("  ", " ").trim().to_string();
            (clean_body, clean_summary)
        })
        .unwrap();

        assert_eq!(parsed.entries.len(), 3);

        // First entry: had description with MARKER, snippet should come from rewritten summary
        let first = &parsed.entries[0];
        assert!(!first.excerpt.contains("MARKER"), "snippet from summary: {}", first.excerpt);
        assert!(!first.content_html.contains("MARKER"), "body: {}", first.content_html);

        // Second entry: empty description, snippet should come from rewritten content
        let second = &parsed.entries[1];
        assert!(!second.excerpt.contains("MARKER"), "snippet from content: {}", second.excerpt);
        assert!(!second.content_html.contains("MARKER"), "body: {}", second.content_html);

        // Third entry: no marker, should be unchanged
        let third = &parsed.entries[2];
        assert_eq!(third.excerpt, "Clean summary");
        assert!(third.content_html.contains("Clean"), "body: {}", third.content_html);
    }

    /// A feed entry's author comes from its own author metadata — Atom name,
    /// Dublin Core creator, or a parenthesised name inside an RSS 2.0 author —
    /// never from a bare email, and never from a feed-level author.
    #[test]
    fn feed_entry_author_is_extracted_from_entry_metadata() {
        const FIXTURE: &str = r#"<?xml version="1.0"?>
<feed xmlns="http://www.w3.org/2005/Atom">
  <title>Atom feed</title>
  <entry>
    <title>Atom entry</title>
    <id>atom-1</id>
    <author><name>Atom Author</name></author>
  </entry>
  <entry>
    <title>No author entry</title>
    <id>atom-2</id>
  </entry>
</feed>"#;

        let parsed = parse_feed(FIXTURE.as_bytes()).unwrap();
        assert_eq!(parsed.entries[0].author.as_deref(), Some("Atom Author"));
        assert_eq!(parsed.entries[0].author_avatar_url, None);
        assert_eq!(parsed.entries[1].author, None);
    }

    #[test]
    fn feed_author_from_rss2_parses_parenthesised_name_and_discards_bare_email() {
        const FIXTURE: &str = r#"<?xml version="1.0"?>
<rss version="2.0">
  <channel>
    <title>RSS feed</title>
    <item>
      <title>RSS entry</title>
      <link>https://a.example/1</link>
      <guid isPermaLink="false">rss-1</guid>
      <author>editor@example.com (Jane Doe)</author>
    </item>
    <item>
      <title>Bare email entry</title>
      <link>https://a.example/2</link>
      <guid isPermaLink="false">rss-2</guid>
      <author>bare@example.com</author>
    </item>
    <item>
      <title>Plain name entry</title>
      <link>https://a.example/3</link>
      <guid isPermaLink="false">rss-3</guid>
      <author>Plain Name</author>
    </item>
  </channel>
</rss>"#;

        let parsed = parse_feed(FIXTURE.as_bytes()).unwrap();
        assert_eq!(parsed.entries[0].author.as_deref(), Some("Jane Doe"));
        assert_eq!(parsed.entries[1].author, None);
        assert_eq!(parsed.entries[2].author.as_deref(), Some("Plain Name"));
        for entry in &parsed.entries {
            assert_eq!(entry.author_avatar_url, None, "feeds supply no avatar");
        }
    }

    #[test]
    fn feed_level_author_is_not_copied_to_entries() {
        const FIXTURE: &str = r#"<?xml version="1.0"?>
<feed xmlns="http://www.w3.org/2005/Atom">
  <title>Feed with feed-level author</title>
  <author><name>Feed Editor</name></author>
  <entry>
    <title>Entry without own author</title>
    <id>atom-1</id>
  </entry>
</feed>"#;

        let parsed = parse_feed(FIXTURE.as_bytes()).unwrap();
        assert_eq!(parsed.entries[0].author, None);
        assert_eq!(parsed.entries[0].author_avatar_url, None);
    }

}
