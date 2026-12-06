//! Gold spot price as a custom source: every collection records one reading,
//! and the reading's own timestamp from the price API identifies it.
//!
//! Measurements behind the design (probed 2026-12-06):
//!
//! * **The source is `api.gold-api.com`, keyless.** Google's "gold price"
//!   result panel holds the number a reader would look for, but it is
//!   JS-rendered and refuses plain HTTP. This API answers a bare `GET` with
//!   JSON, states a limit of six requests per second, and quotes the same spot
//!   price in any currency (`/price/XAU`, `/price/XAU/CNY`).
//! * **`updatedAt` ticks while the price is static.** Probes a minute apart
//!   returned the same `price` with `updatedAt` advancing, so the field is the
//!   provider's clock on the reading rather than a price-change event: stable
//!   enough to identify a reading, and it never claims the price moved. It is
//!   also why changing a subscription's refresh interval re-keys nothing — the
//!   guid follows the upstream stamp, never the collector's calendar or clock.
//! * **Two requests, both required.** The USD quote is the headline number and
//!   the CNY quote is what the gram price is computed from; a half answer is a
//!   failure, not a half entry — the same rule caixin's two lists follow.
//!
//! A refusal, an unparseable body, a missing `price` or `updatedAt`, a
//! currency that is not the one the endpoint promises, or a stamp that is not
//! an instant are each a named failure. None of them is recorded as a
//! collection that found nothing.

use super::{Collecting, Source};
use crate::fetch::{self, EntryParts, FetchError, ParsedEntry, ParsedFeed};
use serde::Deserialize;
use url::Url;

/// The path this source offers. The reading is "now", however often the
/// subscription is collected; a variant of it would be a second path.
const PATHS: &[&str] = &["new"];

/// The two quotes one collection reads, one per currency.
const USD_QUOTE: &str = "https://api.gold-api.com/price/XAU";
const CNY_QUOTE: &str = "https://api.gold-api.com/price/XAU/CNY";

/// Where an entry's link goes: a public quote page a reader can act on. The
/// data comes from the API above; this is the page that shows the same number
/// in market context, in the reader's language.
const QUOTE_PAGE: &str = "https://finance.sina.com.cn/futures/quotes/GC.shtml";

/// What the channel calls itself in the sidebar.
const TITLE: &str = "金价 - 现货黄金";

/// Grams in one troy ounce. The only conversion between the two quotes: the
/// CNY endpoint answers per ounce, and a CNY reader thinks in grams.
const GRAMS_PER_TROY_OUNCE: f64 = 31.1034768;

/// The prefix of every entry's identity. What follows it is the API's
/// `updatedAt` and nothing else — see the module docs.
const GUID_PREFIX: &str = "timeline://gold-price/new/";

pub struct Gold;

impl Source for Gold {
    fn name(&self) -> &'static str {
        "gold-price"
    }

    fn paths(&self) -> &'static [&'static str] {
        PATHS
    }

    fn canonical_path(&self, path: &str) -> Option<String> {
        let path = path.trim_matches('/').to_ascii_lowercase();
        PATHS.contains(&path.as_str()).then_some(path)
    }

    fn collect<'a>(&'a self, canonical: &'a str) -> Collecting<'a> {
        Box::pin(collect(canonical))
    }
}

/// One quote as the API answers it. Every field optional so that a body
/// missing one is a message naming the field, not serde's generic complaint.
#[derive(Debug, Deserialize)]
struct RawQuote {
    #[serde(default)]
    price: Option<f64>,
    #[serde(default, rename = "updatedAt")]
    updated_at: Option<String>,
    #[serde(default)]
    currency: Option<String>,
}

/// One quote once it has said what a collection needs: a number and the
/// instant the provider stamped it with.
#[derive(Debug)]
struct Quote {
    price: f64,
    updated_at: String,
}

/// Read one answer, or say exactly what was wrong with it.
///
/// `want` is the currency this endpoint promises (`USD` for `XAU`, `CNY` for
/// `XAU/CNY`). The currency check is what stops a provider that answers the
/// wrong endpoint — or changes its defaults — from putting a wrong gram price
/// in front of the reader as fact.
fn parse_quote(bytes: &[u8], want: &str) -> Result<Quote, String> {
    let raw: RawQuote = serde_json::from_slice(bytes)
        .map_err(|e| format!("gold-price's {want} answer did not parse: {e}"))?;
    let price = raw
        .price
        .ok_or_else(|| format!("gold-price's {want} answer carried no price"))?;
    let updated_at = raw
        .updated_at
        .filter(|stamp| !stamp.trim().is_empty())
        .ok_or_else(|| format!("gold-price's {want} answer carried no updatedAt"))?;
    if let Some(currency) = raw.currency {
        if currency != want {
            return Err(format!(
                "gold-price's {want} answer came back quoted in {currency}"
            ));
        }
    }
    // A stamp the store cannot date by would order the entry by nothing and
    // read as a day that never happened, so it fails here instead.
    chrono::DateTime::parse_from_rfc3339(&updated_at).map_err(|_| {
        format!("gold-price's {want} answer carried a timestamp it cannot read: {updated_at}")
    })?;
    Ok(Quote {
        price,
        updated_at,
    })
}

/// One reading as a stored entry.
///
/// The identity is the USD quote's `updatedAt`: that quote is the headline
/// number, and its stamp is what the source publishes as *the* reading. The
/// two answers can straddle a tick, so their stamps need not match — requiring
/// equality would fail a collection over a race the reader cannot see.
fn entry(usd: &Quote, cny: &Quote) -> ParsedEntry {
    let guid = format!("{GUID_PREFIX}{}", usd.updated_at);
    let gram = cny.price / GRAMS_PER_TROY_OUNCE;
    let title = format!("金价 ${:.2}/盎司 ({:.1} 元/克)", usd.price, gram);
    // Every value here is a formatted number: no text from the provider reaches
    // the HTML, so there is nothing to escape. The body is the snippet, so it
    // carries all three figures the title abbreviates.
    let body = format!(
        "<p>现货黄金 ${:.2}/盎司，{:.2} 元/盎司，{:.1} 元/克。</p>",
        usd.price, cny.price, gram
    );
    fetch::finish_entry(EntryParts {
        guid: &guid,
        title: Some(&title),
        link: Some(QUOTE_PAGE),
        summary_html: "",
        body_html: &body,
        fallback_html: "",
        published_at: Some(usd.updated_at.clone()),
        declared_cover: None,
        bases: &[],
    })
}

fn feed(usd: &Quote, cny: &Quote) -> ParsedFeed {
    ParsedFeed {
        title: TITLE.to_string(),
        site_url: Some(USD_QUOTE.to_string()),
        entries: vec![entry(usd, cny)],
    }
}

/// The list a canonical URL names, when it names one.
fn collection(canonical: &str) -> Option<String> {
    let path = Url::parse(canonical).ok()?.path().trim_matches('/').to_string();
    Gold.canonical_path(&path)
}

async fn collect(canonical: &str) -> Result<ParsedFeed, FetchError> {
    collect_from(canonical, USD_QUOTE, CNY_QUOTE).await
}

/// The collection proper, with its two endpoints as parameters so the tests
/// can point it at a local server and exercise the refusal paths without the
/// internet.
async fn collect_from(
    canonical: &str,
    usd_url: &str,
    cny_url: &str,
) -> Result<ParsedFeed, FetchError> {
    if collection(canonical).is_none() {
        return Err(FetchError::plain(format!(
            "not a gold-price subscription: {canonical}"
        )));
    }
    // The bytes, not a status: a refusal has already become a `FetchError`
    // carrying its status, so `403` reaches the reader as `403`.
    let (usd_bytes, _) = fetch::fetch_bytes(usd_url).await?;
    let (cny_bytes, _) = fetch::fetch_bytes(cny_url).await?;
    let usd = parse_quote(&usd_bytes, "USD").map_err(FetchError::plain)?;
    let cny = parse_quote(&cny_bytes, "CNY").map_err(FetchError::plain)?;
    Ok(feed(&usd, &cny))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{self, open_memory};
    use rusqlite::Connection;

    /// Both answers as the API served them on 2026-12-06, field for field.
    /// The prices are the real ones; the stamps are what a collection would
    /// key its entry by.
    const USD_OK: &str = r#"{"currency":"USD","currencySymbol":"$","exchangeRate":1.0,"name":"Gold","price":3795.149902,"symbol":"XAU","updatedAt":"2026-12-06T08:41:48Z","updatedAtReadable":"a few seconds ago"}"#;
    const CNY_OK: &str = r#"{"currency":"CNY","currencySymbol":"¥","exchangeRate":6.6859,"name":"Gold","price":25373.992729781803,"symbol":"XAU","updatedAt":"2026-12-06T08:41:48Z","updatedAtReadable":"a few seconds ago"}"#;

    /// One collection's feed for a given reading: both quotes stamped alike,
    /// as they are when one collection reads them back to back.
    fn reading(stamp: &str, usd_price: f64, cny_price: f64) -> ParsedFeed {
        let usd = parse_quote(
            format!(r#"{{"currency":"USD","price":{usd_price},"updatedAt":"{stamp}"}}"#).as_bytes(),
            "USD",
        )
        .unwrap();
        let cny = parse_quote(
            format!(r#"{{"currency":"CNY","price":{cny_price},"updatedAt":"{stamp}"}}"#).as_bytes(),
            "CNY",
        )
        .unwrap();
        feed(&usd, &cny)
    }

    /// Every guid the database holds, for comparing two installations.
    fn stored_guids(conn: &Connection) -> Vec<String> {
        conn.prepare("SELECT guid FROM entries ORDER BY guid")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect()
    }

    /// A local server answering each route with the status and body it names —
    /// the refusal paths a collection has to recognise, without the internet.
    fn serve(routes: Vec<(&'static str, &'static str, String)>) -> String {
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
                    "HTTP/1.1 {status}\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(resp.as_bytes());
            }
        });
        format!("http://{addr}")
    }

    /// The failure a collection ended with, or a panic: these tests exist to
    /// show the failure, so an `Ok` here is the test's own bug. (`ParsedFeed`
    /// has no `Debug`, which is what `unwrap_err` would want.)
    fn failure(result: Result<ParsedFeed, FetchError>) -> FetchError {
        match result {
            Ok(_) => panic!("the collection was expected to fail"),
            Err(error) => error,
        }
    }

    #[test]
    fn the_only_path_is_new() {
        assert_eq!(Gold.canonical_path("new").as_deref(), Some("new"));
        assert_eq!(Gold.canonical_path("/New/").as_deref(), Some("new"));
        for written in ["today", "spot", "gold", "new/8", ""] {
            assert_eq!(Gold.canonical_path(written), None, "{written}");
        }
    }

    #[test]
    fn only_a_canonical_new_url_is_collected() {
        assert_eq!(
            collection("timeline://gold-price/new").as_deref(),
            Some("new")
        );
        assert_eq!(collection("timeline://gold-price/today"), None);
        assert_eq!(collection("not a url"), None);
    }

    #[test]
    fn an_answer_missing_price_or_stamp_is_a_named_failure() {
        let no_price = parse_quote(
            br#"{"currency":"USD","updatedAt":"2026-12-06T08:41:48Z"}"#,
            "USD",
        )
        .unwrap_err();
        assert!(no_price.contains("no price"), "{no_price}");

        let no_stamp = parse_quote(br#"{"currency":"USD","price":3795.15}"#, "USD").unwrap_err();
        assert!(no_stamp.contains("no updatedAt"), "{no_stamp}");

        let blank_stamp = parse_quote(
            br#"{"currency":"USD","price":3795.15,"updatedAt":"  "}"#,
            "USD",
        )
        .unwrap_err();
        assert!(blank_stamp.contains("no updatedAt"), "{blank_stamp}");
    }

    #[test]
    fn a_body_that_is_not_an_answer_is_a_failure_of_its_own() {
        let error = parse_quote(b"<html>gateway</html>", "USD").unwrap_err();
        assert!(error.contains("did not parse"), "{error}");
    }

    #[test]
    fn a_quote_in_the_wrong_currency_is_refused() {
        let error = parse_quote(
            br#"{"currency":"CNY","price":25373.99,"updatedAt":"2026-12-06T08:41:48Z"}"#,
            "USD",
        )
        .unwrap_err();
        assert!(error.contains("quoted in CNY"), "{error}");
    }

    #[test]
    fn a_stamp_that_is_not_an_instant_is_refused() {
        let error = parse_quote(
            br#"{"currency":"USD","price":3795.15,"updatedAt":"yesterday"}"#,
            "USD",
        )
        .unwrap_err();
        assert!(error.contains("cannot read"), "{error}");
        assert!(error.contains("yesterday"), "{error}");
    }

    #[test]
    fn the_entry_carries_the_reading_stamp_as_its_identity_and_time() {
        let feed = reading("2026-12-06T08:41:48Z", 3795.15, 25373.99);
        let entry = &feed.entries[0];
        assert_eq!(
            entry.guid,
            "timeline://gold-price/new/2026-12-06T08:41:48Z"
        );
        assert_eq!(entry.published_at.as_deref(), Some("2026-12-06T08:41:48Z"));
        assert_eq!(entry.link.as_deref(), Some(QUOTE_PAGE));
        assert_eq!(entry.image_url, None, "a price has no cover art");
    }

    #[test]
    fn the_title_states_both_quotes_in_units_a_reader_thinks_in() {
        // The spec's scenario numbers, exactly.
        let feed = reading("2026-12-06T08:41:48Z", 3795.15, 25373.99);
        let title = &feed.entries[0].title;
        assert!(title.contains("3795.15"), "{title}");
        // 25373.99 / 31.1034768 = 815.79... -> 815.8
        assert!(title.contains("815.8"), "{title}");
        // Both units in the title: the dollar figure is per troy ounce, the
        // yuan figure per gram — the spec requires the title to say so, not
        // only the body.
        assert!(title.contains('$'), "{title}");
        assert!(title.contains("盎司"), "{title}");
        assert!(title.contains("元/克"), "{title}");
    }

    #[test]
    fn the_body_carries_all_three_figures_as_the_snippet() {
        let feed = reading("2026-12-06T08:41:48Z", 3795.15, 25373.99);
        let entry = &feed.entries[0];
        assert!(entry.content_html.contains("3795.15"), "{}", entry.content_html);
        assert!(entry.content_html.contains("25373.99"), "{}", entry.content_html);
        assert!(entry.content_html.contains("815.8"), "{}", entry.content_html);
        assert!(!entry.excerpt.is_empty(), "the body is the snippet");
    }

    #[test]
    fn the_channel_says_what_it_collects() {
        let feed = reading("2026-12-06T08:41:48Z", 3795.15, 25373.99);
        assert_eq!(feed.title, "金价 - 现货黄金");
        assert_eq!(feed.site_url.as_deref(), Some(USD_QUOTE));
        assert_eq!(feed.entries.len(), 1, "one reading, one entry");
    }

    #[tokio::test]
    async fn a_complete_answer_is_collected_into_one_entry() {
        let base = serve(vec![
            ("/price/XAU", "200 OK", USD_OK.to_string()),
            ("/price/XAU/CNY", "200 OK", CNY_OK.to_string()),
        ]);
        let feed = collect_from(
            "timeline://gold-price/new",
            &format!("{base}/price/XAU"),
            &format!("{base}/price/XAU/CNY"),
        )
        .await
        .unwrap();
        assert_eq!(feed.entries.len(), 1);
        assert_eq!(
            feed.entries[0].guid,
            "timeline://gold-price/new/2026-12-06T08:41:48Z"
        );
        assert!(feed.entries[0].title.contains("815.8"), "{}", feed.entries[0].title);
    }

    #[tokio::test]
    async fn a_refusal_from_either_quote_fails_the_collection_with_its_status() {
        // The USD quote refused.
        let base = serve(vec![
            ("/price/XAU", "403 Forbidden", "denied".to_string()),
            ("/price/XAU/CNY", "200 OK", CNY_OK.to_string()),
        ]);
        let error = failure(
            collect_from(
                "timeline://gold-price/new",
                &format!("{base}/price/XAU"),
                &format!("{base}/price/XAU/CNY"),
            )
            .await,
        );
        assert_eq!(error.status, Some(403));
        assert!(error.message.contains("403"), "{}", error.message);

        // The CNY quote refused: a half answer is not a half entry.
        let base = serve(vec![
            ("/price/XAU", "200 OK", USD_OK.to_string()),
            ("/price/XAU/CNY", "429 Too Many Requests", "slow down".to_string()),
        ]);
        let error = failure(
            collect_from(
                "timeline://gold-price/new",
                &format!("{base}/price/XAU"),
                &format!("{base}/price/XAU/CNY"),
            )
            .await,
        );
        assert_eq!(error.status, Some(429));
        assert!(error.message.contains("429"), "{}", error.message);
    }

    #[tokio::test]
    async fn a_url_this_source_does_not_offer_is_refused_before_any_request() {
        // No routes at all: had a request gone out, this would be a connection
        // error rather than the message about the subscription.
        let error = failure(
            collect_from(
                "timeline://gold-price/today",
                "http://127.0.0.1:1/price/XAU",
                "http://127.0.0.1:1/price/XAU/CNY",
            )
            .await,
        );
        assert!(error.message.contains("not a gold-price subscription"), "{}", error.message);
    }

    #[test]
    fn the_same_reading_stored_twice_adds_one_row_and_keeps_read_state() {
        let conn = open_memory().unwrap();
        let url = "timeline://gold-price/new";
        let feed = reading("2026-12-06T08:41:48Z", 3795.15, 25373.99);

        let first = fetch::store_feed(&conn, url, &feed).unwrap();
        assert_eq!(first.new_entries, 1);

        let read_id = db::list_all_entries(&conn, "all", db::EntryScope::All)
            .unwrap()
            .into_iter()
            .find(|e| e.title.contains("3795.15"))
            .unwrap()
            .id;
        db::set_read(&conn, read_id, true).unwrap();

        // The API still reports the same stamp: same reading, no new row, and
        // the newer price is refreshed in place on the row that holds it.
        let second = fetch::store_feed(
            &conn,
            url,
            &reading("2026-12-06T08:41:48Z", 3800.0, 25400.0),
        )
        .unwrap();

        assert_eq!(second.feed_id, first.feed_id, "the same subscription");
        assert_eq!(second.new_entries, 0, "the same reading");
        let entries = db::list_all_entries(&conn, "all", db::EntryScope::All).unwrap();
        assert_eq!(entries.len(), 1);
        assert!(
            entries.iter().any(|e| e.title.contains("3800.00") && e.is_read),
            "the price refreshes in place and read state survives it: {entries:?}"
        );
    }

    #[test]
    fn a_later_reading_is_a_new_row_and_leaves_the_earlier_price() {
        let conn = open_memory().unwrap();
        let url = "timeline://gold-price/new";

        let first = fetch::store_feed(
            &conn,
            url,
            &reading("2026-12-06T08:41:48Z", 3795.15, 25373.99),
        )
        .unwrap();
        assert_eq!(first.new_entries, 1);

        let second = fetch::store_feed(
            &conn,
            url,
            &reading("2026-12-06T09:00:00Z", 3800.0, 25400.0),
        )
        .unwrap();
        assert_eq!(second.new_entries, 1, "a later stamp is a new reading");

        let entries = db::list_all_entries(&conn, "all", db::EntryScope::All).unwrap();
        assert_eq!(entries.len(), 2);
        // The earlier row still carries the price it was collected with: a new
        // reading never rewrites an old one.
        assert!(
            entries.iter().any(|e| e.title.contains("3795.15")),
            "the earlier reading keeps its price: {entries:?}"
        );
        assert!(entries.iter().any(|e| e.title.contains("3800.00")), "{entries:?}");
    }

    #[test]
    fn an_unchanged_price_at_a_later_stamp_is_a_new_row() {
        let conn = open_memory().unwrap();
        let url = "timeline://gold-price/new";

        fetch::store_feed(&conn, url, &reading("2026-12-06T08:41:48Z", 3795.15, 25373.99))
            .unwrap();
        let second =
            fetch::store_feed(&conn, url, &reading("2026-12-06T08:42:48Z", 3795.15, 25373.99))
                .unwrap();

        // The timeline records readings, not price changes: the price did not
        // move, the stamp did, and the stamp is the identity.
        assert_eq!(second.new_entries, 1);
        assert_eq!(db::count_feed_entries(&conn, second.feed_id).unwrap(), 2);
    }

    #[test]
    fn two_installations_key_the_same_reading_the_same_way() {
        let feed = reading("2026-12-06T08:41:48Z", 3795.15, 25373.99);
        let a = open_memory().unwrap();
        let b = open_memory().unwrap();

        fetch::store_feed(&a, "timeline://gold-price/new", &feed).unwrap();
        // The other installation collects the same reading at a different
        // moment — its own clock says something else entirely — and the
        // identity still comes from the API's stamp alone.
        fetch::store_feed(&b, "timeline://gold-price/new", &feed).unwrap();

        let guids_a = stored_guids(&a);
        let guids_b = stored_guids(&b);
        assert_eq!(
            guids_a,
            vec!["timeline://gold-price/new/2026-12-06T08:41:48Z".to_string()]
        );
        assert_eq!(guids_a, guids_b, "read and star marks pair by this string");
    }

    #[test]
    fn the_guid_is_the_api_stamp_with_no_local_component() {
        // Identity fully determined by the upstream stamp: no date rounded
        // from the collector's clock, no collection time, nothing that changes
        // when the refresh interval does.
        let feed = reading("2026-12-06T08:41:48Z", 3795.15, 25373.99);
        assert_eq!(
            feed.entries[0].guid,
            "timeline://gold-price/new/2026-12-06T08:41:48Z"
        );

        // Collected a day later, the same reading keeps the same identity.
        let next_day = reading("2026-12-06T08:41:48Z", 3795.15, 25373.99);
        assert_eq!(feed.entries[0].guid, next_day.entries[0].guid);
    }

    /// The live API, for an explicit run only: the default suite must not
    /// depend on someone else's server. This is also the only place the real
    /// numbers are checked against the title format — fixtures prove the
    /// parsing, this proves the contract with the provider still holds.
    #[tokio::test]
    #[ignore = "reaches the live price API; run with --ignored"]
    async fn gold_live() {
        let feed = collect("timeline://gold-price/new")
            .await
            .expect("the live API answers both quotes");
        assert_eq!(feed.entries.len(), 1, "one reading, one entry");
        let entry = &feed.entries[0];
        assert!(
            entry.guid.starts_with("timeline://gold-price/new/"),
            "{}",
            entry.guid
        );
        let stamp = entry.guid.trim_start_matches("timeline://gold-price/new/");
        chrono::DateTime::parse_from_rfc3339(stamp)
            .unwrap_or_else(|e| panic!("the guid's stamp is an instant: {e}"));
        assert_eq!(entry.published_at.as_deref(), Some(stamp));
        // The title states both figures with their units: a dollar price per
        // troy ounce, a gram price in yuan.
        assert!(
            entry.title.contains('$') && entry.title.contains("元/克"),
            "{}",
            entry.title
        );
        assert!(entry.title.contains("盎司"), "{}", entry.title);
        let after_dollar = entry.title.split('$').nth(1).unwrap_or("");
        assert!(
            after_dollar.starts_with(|c: char| c.is_ascii_digit()),
            "the dollar figure follows the sign: {}",
            entry.title
        );
        let before_gram = entry.title.split(" 元/克").next().unwrap_or("");
        assert!(
            before_gram.ends_with(|c: char| c.is_ascii_digit() || c == '.'),
            "the gram figure precedes its unit: {}",
            entry.title
        );
        assert!(entry.link.is_some(), "the entry links to the quote page");
    }
}
