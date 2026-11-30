//! BBC Chinese, as a custom source.
//!
//! The publisher's feed is correct in everything but one field. Each entry's
//! `<guid>` is the article's address plus a positional marker —
//! `https://www.bbc.com/zhongwen/articles/<id>/trad#2` — and the marker is nine
//! values (`#0`–`#8`) reused across dozens of genuinely different articles in a
//! single fetch. Stored as identity it turns one article into several rows, and
//! because read and star marks pair on `(feed_url, guid)`, the same article read
//! on one installation arrives unread on another. Measured in this repository's
//! databases before this source existed: 120 rows for 60 articles in one and 129
//! rows for 81 in the other.
//!
//! So this source keeps the publisher's feed — its titles, links, dates, and
//! bodies are all fine — and replaces only the identity. That is the whole job,
//! and it is also why the source has no scraping to rot.
//!
//! Freezing the identity rule is the contract: changing it re-stores every
//! article as new and drops its read state on every device.

use super::{Collecting, Source};
use crate::fetch::{self, FetchError, ParsedFeed};
use url::Url;

/// The editions this source collects. They are separate subscriptions, not
/// parameters of one: each carries its own interval and unread count.
const PATHS: &[&str] = &["zhongwen/simp", "zhongwen/trad"];

pub struct Bbc;

impl Source for Bbc {
    fn name(&self) -> &'static str {
        "bbc"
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

async fn collect(canonical: &str) -> Result<ParsedFeed, FetchError> {
    let feed_url = publisher_feed_url(canonical).ok_or_else(|| {
        FetchError::plain(format!("not a BBC Chinese source: {canonical}"))
    })?;
    let (bytes, _final_url) = fetch::fetch_bytes(&feed_url).await?;
    let mut parsed = fetch::parse_feed(&bytes).map_err(FetchError::plain)?;
    replace_identities(&mut parsed);
    Ok(parsed)
}

/// The publisher's own feed for one of this source's paths.
///
/// Split out from [`collect`] because it is the part that can be wrong without
/// the network saying so: a URL built from the wrong segment answers 404 for
/// every path, which looks exactly like a source that stopped working.
fn publisher_feed_url(canonical: &str) -> Option<String> {
    let path = Url::parse(canonical).ok()?.path().trim_matches('/').to_string();
    let offered = PATHS.iter().any(|offered| *offered == path);
    offered.then(|| format!("https://feeds.bbci.co.uk/{path}/rss.xml"))
}

/// Give every entry the address of its article instead of the publisher's
/// positional marker.
///
/// The address is the origin and the path: the marker is the fragment, tracking
/// parameters are the query, and neither distinguishes two articles from each
/// other. An entry whose address cannot be recovered keeps an empty identity and
/// is dropped — `upsert_entry` has no row without one.
fn replace_identities(parsed: &mut ParsedFeed) {
    for entry in &mut parsed.entries {
        entry.guid = article_address(&entry.guid, entry.link.as_deref());
    }
    parsed.entries.retain(|entry| !entry.guid.is_empty());
}

fn article_address(guid: &str, link: Option<&str>) -> String {
    if let Some(address) = address_of(guid) {
        return address;
    }
    link.and_then(address_of).unwrap_or_default()
}

/// `candidate` without its query and fragment, when it is a URL at all.
fn address_of(candidate: &str) -> Option<String> {
    let mut url = Url::parse(candidate.trim()).ok()?;
    url.set_query(None);
    url.set_fragment(None);
    Some(url.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{self, open_memory};

    /// Shape copied from the rows measured in this repository's databases: the
    /// guid carries the positional marker, the link carries tracking parameters.
    const FEED: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0"><channel>
  <title>BBC News 中文</title>
  <link>https://www.bbc.com/zhongwen/trad</link>
  <item>
    <title>文章一</title>
    <link>https://www.bbc.com/zhongwen/articles/c6rmgvkp322xo/trad?at_medium=RSS&amp;at_campaign=rss</link>
    <guid>https://www.bbc.com/zhongwen/articles/c6rmgvkp322xo/trad#0</guid>
    <description>&lt;p&gt;摘要一&lt;/p&gt;</description>
    <pubDate>Wed, 25 Nov 2026 11:53:06 +0000</pubDate>
  </item>
  <item>
    <title>文章二</title>
    <link>https://www.bbc.com/zhongwen/articles/c933grlrzr26o/trad?at_medium=RSS&amp;at_campaign=rss</link>
    <guid>https://www.bbc.com/zhongwen/articles/c933grlrzr26o/trad#2</guid>
    <description>&lt;p&gt;摘要二&lt;/p&gt;</description>
    <pubDate>Wed, 25 Nov 2026 10:39:13 +0000</pubDate>
  </item>
</channel></rss>"#;

    /// The same two articles collected later: the publisher's markers have moved.
    const FEED_LATER: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0"><channel>
  <title>BBC News 中文</title>
  <link>https://www.bbc.com/zhongwen/trad</link>
  <item>
    <title>文章一</title>
    <link>https://www.bbc.com/zhongwen/articles/c6rmgvkp322xo/trad?at_medium=RSS&amp;at_campaign=rss</link>
    <guid>https://www.bbc.com/zhongwen/articles/c6rmgvkp322xo/trad#7</guid>
    <description>&lt;p&gt;摘要一&lt;/p&gt;</description>
    <pubDate>Wed, 25 Nov 2026 11:53:06 +0000</pubDate>
  </item>
  <item>
    <title>文章二</title>
    <link>https://www.bbc.com/zhongwen/articles/c933grlrzr26o/trad?at_medium=RSS&amp;at_campaign=rss</link>
    <guid>https://www.bbc.com/zhongwen/articles/c933grlrzr26o/trad#5</guid>
    <description>&lt;p&gt;摘要二&lt;/p&gt;</description>
    <pubDate>Wed, 25 Nov 2026 10:39:13 +0000</pubDate>
  </item>
</channel></rss>"#;

    fn collected(xml: &str) -> ParsedFeed {
        let mut parsed = fetch::parse_feed(xml.as_bytes()).unwrap();
        assert!(
            parsed.entries.iter().any(|e| e.guid.contains('#')),
            "the fixture has to carry the publisher's marker for this test to mean anything"
        );
        replace_identities(&mut parsed);
        parsed
    }

    #[test]
    fn the_positional_marker_is_not_part_of_the_identity() {
        let parsed = collected(FEED);
        let guids: Vec<&str> = parsed.entries.iter().map(|e| e.guid.as_str()).collect();
        assert_eq!(
            guids,
            vec![
                "https://www.bbc.com/zhongwen/articles/c6rmgvkp322xo/trad",
                "https://www.bbc.com/zhongwen/articles/c933grlrzr26o/trad",
            ]
        );
    }

    #[test]
    fn tracking_parameters_are_not_part_of_the_identity_either() {
        // An entry whose guid is missing falls back to its link, which for this
        // publisher carries `?at_medium=RSS&at_campaign=rss`.
        let xml = r#"<?xml version="1.0"?><rss version="2.0"><channel>
          <title>BBC News 中文</title>
          <item>
            <title>无 guid</title>
            <link>https://www.bbc.com/zhongwen/articles/c6rmgvkp322xo/trad?at_medium=RSS</link>
          </item>
        </channel></rss>"#;
        let mut parsed = fetch::parse_feed(xml.as_bytes()).unwrap();
        replace_identities(&mut parsed);
        assert_eq!(
            parsed.entries[0].guid,
            "https://www.bbc.com/zhongwen/articles/c6rmgvkp322xo/trad"
        );
    }

    #[test]
    fn one_collection_stores_one_row_per_article() {
        // The same article listed twice in one collection, under two markers.
        let xml = FEED.replace(
            "</channel>",
            r#"<item>
                 <title>文章一 (again)</title>
                 <link>https://www.bbc.com/zhongwen/articles/c6rmgvkp322xo/trad?at_campaign=rss</link>
                 <guid>https://www.bbc.com/zhongwen/articles/c6rmgvkp322xo/trad#4</guid>
                 <description>&lt;p&gt;摘要一&lt;/p&gt;</description>
               </item></channel>"#,
        );
        let conn = open_memory().unwrap();
        let stored = fetch::store_feed(&conn, "timeline://bbc/zhongwen/trad", &collected(&xml)).unwrap();

        assert_eq!(stored.new_entries, 2, "two articles, however often listed");
        assert_eq!(db::count_feed_entries(&conn, stored.feed_id).unwrap(), 2);
    }

    #[test]
    fn a_later_collection_adds_nothing_and_keeps_read_state() {
        let conn = open_memory().unwrap();
        let url = "timeline://bbc/zhongwen/trad";
        let first = fetch::store_feed(&conn, url, &collected(FEED)).unwrap();
        let read_id = db::list_all_entries(&conn, "all", db::EntryScope::All)
            .unwrap()
            .into_iter()
            .find(|e| e.title == "文章一")
            .unwrap()
            .id;
        db::set_read(&conn, read_id, true).unwrap();

        let second = fetch::store_feed(&conn, url, &collected(FEED_LATER)).unwrap();

        assert_eq!(second.feed_id, first.feed_id, "the same subscription");
        assert_eq!(second.new_entries, 0, "the markers moved, the articles did not");
        let entries = db::list_all_entries(&conn, "all", db::EntryScope::All).unwrap();
        assert_eq!(entries.len(), 2);
        assert!(
            entries.iter().any(|e| e.title == "文章一" && e.is_read),
            "read state survives a collection that re-derives identity"
        );
    }

    #[test]
    fn only_the_two_editions_are_offered() {
        assert_eq!(Bbc.canonical_path("/zhongwen/Trad").as_deref(), Some("zhongwen/trad"));
        assert_eq!(Bbc.canonical_path("zhongwen/simp").as_deref(), Some("zhongwen/simp"));
        assert_eq!(Bbc.canonical_path("english/news"), None);
    }

    #[test]
    fn each_edition_collects_the_publishers_feed_for_its_own_path() {
        assert_eq!(
            publisher_feed_url("timeline://bbc/zhongwen/trad").as_deref(),
            Some("https://feeds.bbci.co.uk/zhongwen/trad/rss.xml")
        );
        assert_eq!(
            publisher_feed_url("timeline://bbc/zhongwen/simp").as_deref(),
            Some("https://feeds.bbci.co.uk/zhongwen/simp/rss.xml")
        );
        assert_eq!(publisher_feed_url("timeline://bbc/english"), None);
    }
}
