//! 丁香医生's science-health article list, as a custom source.
//!
//! One page, one request, ten items, and the shape of this file follows from two
//! measurements:
//!
//! * **The list is server-rendered state, not markup.** Every card on
//!   `https://dxy.com/articles` is drawn by the site's own client from
//!   `window.$$data={…}` embedded in a `<script>`, so that payload is a contract
//!   the publisher has to keep for its own page to work, while the card classes
//!   are styling that changes without notice.
//! * **The publisher limits requests per address.** Forty back-to-back requests
//!   answered eight `200` and thirty-two `429` (a 564-byte nginx page); three
//!   rapid ones after that answered `200`, `200`, `429`; the same URL answered
//!   `200` again twenty seconds later. So a collection is one request, deeper
//!   pages (`?page_index=2` is server-rendered and works) are not collected, and
//!   article bodies are never fetched: ten article pages per collection would be
//!   refused by the same limit.
//!
//! The source this replaces was a Next.js route on a Vercel deployment, and it
//! reported every temporary refusal as a bad gateway because it turned "no
//! items" into that status — the reader could not tell a throttled upstream from
//! an outage. Nothing here answers a status: a page that carries no list is a
//! named failure, and a list that carries no items is a collection with no
//! entries.

use super::{Collecting, Source};
use crate::fetch::{self, EntryParts, FetchError, ParsedEntry, ParsedFeed};
use serde::Deserialize;
use url::Url;

/// The list this source offers, named after the site's own path.
const PATHS: &[&str] = &["articles"];

/// Where the list lives. Page one, which is what the publisher renders by
/// default and what one collection reads.
const LIST: &str = "https://dxy.com/articles";

/// Where an article's own page lives. Both this and `ask.dxy.com/article/<id>`
/// answer `200` with the same article; this one is the address the source owns,
/// so a change to the host the list happens to link does not re-key every entry.
const ARTICLE: &str = "https://dxy.com/article/";

/// The marker the list's payload is embedded under.
const MARKER: &str = "window.$$data=";

/// What the channel calls itself. The string the replaced feed already carried,
/// so the sidebar does not rename itself for no reason.
const TITLE: &str = "丁香医生 - 科普文章";

pub struct Dxy;

impl Source for Dxy {
    fn name(&self) -> &'static str {
        "dxy"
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

/// One article as the list carries it.
///
/// Everything but the id is optional: the payload is the site's own state, and a
/// card without a cover is a card the site renders, not a collection to fail.
#[derive(Debug, Deserialize)]
struct Article {
    /// The id the publisher assigns once and keeps. A number in the payload, and
    /// the part of the article's address that never changes.
    id: u64,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    cover: Option<String>,
    /// The same image at another size, in case a card carries only this one.
    #[serde(default)]
    cover_small: Option<String>,
    /// A truncated snippet of the article. It is what the list publishes, and it
    /// is the only text this source ever holds.
    #[serde(default)]
    content_brief: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Payload {
    #[serde(default)]
    list: Option<List>,
}

#[derive(Debug, Deserialize)]
struct List {
    #[serde(default)]
    items: Vec<Article>,
}

/// The page one collection reads.
///
/// Split out from the collection because it is the part that can be wrong
/// without the network saying so: a wrong URL answers `404` for every
/// subscription, which looks exactly like a source that stopped working.
fn upstream_url() -> &'static str {
    LIST
}

/// The list a canonical URL names, when it names one.
fn collection(canonical: &str) -> Option<String> {
    let path = Url::parse(canonical).ok()?.path().trim_matches('/').to_string();
    Dxy.canonical_path(&path)
}

/// The JSON text of `window.$$data={…}`.
///
/// The scan tracks string state and backslash escapes, not only brace depth. The
/// payload is arbitrary Chinese prose and a brief containing an unbalanced brace
/// would otherwise end the slice early — measured on today's page the two agree
/// byte for byte, which is luck, not a contract.
fn payload(html: &str) -> Result<&str, String> {
    let start = html
        .find(MARKER)
        .ok_or_else(|| "dxy answered a page with no article list".to_string())?;
    let rest = &html[start + MARKER.len()..];
    let mut depth = 0usize;
    let mut opened = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    for (offset, ch) in rest.char_indices() {
        if in_string {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }
        match ch {
            '"' => in_string = true,
            '{' => {
                if depth == 0 {
                    opened = offset;
                }
                depth += 1;
            }
            '}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Ok(&rest[opened..=offset]);
                }
            }
            _ => {}
        }
    }
    Err("dxy's article list ended before its closing brace".to_string())
}

/// The articles a page carries.
///
/// Three outcomes, and they are deliberately not interchangeable: a page with no
/// list is an error naming what came back, a list with no items is an empty
/// collection, and a list with items is the collection.
fn parse_list(bytes: &[u8]) -> Result<Vec<Article>, String> {
    let html = std::str::from_utf8(bytes)
        .map_err(|e| format!("dxy answered something that is not text: {e}"))?;
    let payload = payload(html)?;
    let parsed: Payload = serde_json::from_str(payload)
        .map_err(|e| format!("dxy's article list did not parse: {e}"))?;
    match parsed.list {
        Some(list) => Ok(list.items),
        // The script was there and the JSON parsed, but it was not a list page —
        // a login wall or a rewritten script, not an empty list.
        None => Err("dxy answered a page with no article list".to_string()),
    }
}

/// An article's cover, whichever field the card used.
fn cover_of(article: &Article) -> Option<&str> {
    article
        .cover
        .as_deref()
        .or(article.cover_small.as_deref())
        .filter(|cover| !cover.is_empty())
}

/// An entry's HTML: the cover, then the brief.
///
/// No `style` on the image — the sanitizer drops it at ingest, so a collector
/// that wrote one would describe a layout that never reaches the reading pane.
fn body_html(article: &Article) -> String {
    let mut html = String::new();
    if let Some(cover) = cover_of(article) {
        html.push_str(&format!(
            r#"<img src="{}" alt="{}">"#,
            escape(cover),
            escape(article.title.as_deref().unwrap_or(""))
        ));
    }
    if let Some(brief) = article
        .content_brief
        .as_deref()
        .filter(|brief| !brief.trim().is_empty())
    {
        html.push_str(&format!("<p>{}</p>", escape(brief)));
    }
    html
}

/// Text escaped for the HTML a collector builds.
///
/// `finish_entry` sanitises what comes out of here, but ammonia parses it first:
/// an unescaped `<` in a title would be read as markup rather than as the title's
/// own character. The same helper as `douban.rs` writes; a source file is meant
/// to be readable on its own.
fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            _ => escaped.push(ch),
        }
    }
    escaped
}

/// One article as a stored entry, through the shared ingest rules.
fn entry(article: &Article) -> ParsedEntry {
    let address = format!("{ARTICLE}{}", article.id);
    let html = body_html(article);
    fetch::finish_entry(EntryParts {
        guid: &address,
        title: article.title.as_deref(),
        link: Some(&address),
        // No abstract of its own: the brief is the body, and the snippet comes
        // from it.
        summary_html: "",
        body_html: &html,
        // A collector writes the body itself, so there is no media text to fall back to.
        fallback_html: "",
        // The list carries no publication time. The date in a cover's path is the
        // asset's, not the article's — the list is not ordered by it and older
        // articles reuse newer-looking covers — so a date built from it would be
        // invented, and around New Year it would sort the newer article first.
        // The store dates an entry by when it was first collected instead.
        published_at: None,
        declared_cover: cover_of(article).map(str::to_string),
        bases: &[],
        author: None,
        author_avatar_url: None,
    })
}

fn feed(articles: &[Article]) -> ParsedFeed {
    ParsedFeed {
        title: TITLE.to_string(),
        site_url: Some(LIST.to_string()),
        icon_url: None,
        entries: articles.iter().map(entry).collect(),
    }
}

async fn collect(canonical: &str) -> Result<ParsedFeed, FetchError> {
    if collection(canonical).is_none() {
        return Err(FetchError::plain(format!("not a dxy list: {canonical}")));
    }
    // The bytes, not a status: a refusal has already become a `FetchError`
    // carrying its status, so `429` reaches the reader as `429`.
    let (bytes, _final_url) = fetch::fetch_bytes(upstream_url()).await?;
    let articles = parse_list(&bytes).map_err(FetchError::plain)?;
    Ok(feed(&articles))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{self, open_memory};

    /// A page as dxy.com served it, trimmed to the one `<script>` that carries the
    /// list: the collection reads that payload and nothing else, so the markup
    /// around it is weight without meaning. Captured on 2026-12-01; trimming it
    /// again means deleting everything outside the script, and nothing inside it.
    const PAGE: &str = include_str!("../../testdata/dxy-articles.html");

    /// nginx's own refusal, captured verbatim from a burst that exceeded the
    /// site's per-IP limit. 564 bytes, and not one of them an article list.
    const REFUSED: &str = "<html>
<head><title>429 Too Many Requests</title></head>
<body>
<center><h1>429 Too Many Requests</h1></center>
<hr><center>nginx</center>
</body>
</html>
<!-- a padding to disable MSIE and Chrome friendly error page -->
<!-- a padding to disable MSIE and Chrome friendly error page -->
<!-- a padding to disable MSIE and Chrome friendly error page -->
<!-- a padding to disable MSIE and Chrome friendly error page -->
<!-- a padding to disable MSIE and Chrome friendly error page -->
<!-- a padding to disable MSIE and Chrome friendly error page -->";

    /// The captured page's briefs carry no brace, so this is the page it would be
    /// if one did: braces and an escaped quote inside `content_brief`. Without
    /// the scan's string state, the payload ends at the first `}` in prose.
    const BRACES: &str = r#"<script>window.$$data={"tdk":{"title":"科普文章列表"},"list":{"items_per_page":1,"page_index":1,"items":[
      {"id":1,"title":"含 } 的标题","cover":"https://img1.dxycdn.com/a.jpg","content_brief":"用 {花括号} 和 \"引号\" 写的摘要"}
    ]}}</script>"#;

    /// Brace depth only: what the replaced deployment's extraction did, kept here
    /// so the test above can show what it would have sliced.
    fn depth_only(html: &str) -> &str {
        let start = html.find(MARKER).unwrap();
        let rest = &html[start + MARKER.len()..];
        let mut depth = 0usize;
        let mut opened = 0usize;
        for (offset, ch) in rest.char_indices() {
            match ch {
                '{' => {
                    if depth == 0 {
                        opened = offset;
                    }
                    depth += 1;
                }
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return &rest[opened..=offset];
                    }
                }
                _ => {}
            }
        }
        rest
    }

    #[test]
    fn the_articles_list_and_nothing_else_is_offered() {
        assert_eq!(Dxy.canonical_path("articles").as_deref(), Some("articles"));
        assert_eq!(Dxy.canonical_path("/Articles/").as_deref(), Some("articles"));
        for written in ["health", "articles/hot", "article", ""] {
            assert_eq!(Dxy.canonical_path(written), None, "{written}");
        }
    }

    #[test]
    fn only_a_canonical_articles_url_is_collected() {
        assert_eq!(
            collection("timeline://dxy/articles").as_deref(),
            Some("articles")
        );
        assert_eq!(collection("timeline://dxy/health"), None);
        assert_eq!(collection("not a url"), None);
    }

    #[test]
    fn the_payload_ends_where_the_json_ends_not_where_a_brace_appears() {
        let extracted = payload(BRACES).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(extracted).unwrap();
        assert_eq!(parsed["list"]["items"][0]["title"], "含 } 的标题");

        let naive = depth_only(BRACES);
        assert_ne!(
            naive, extracted,
            "a depth-only scan has to stop at the wrong byte here, or this fixture proves nothing"
        );
        assert!(
            serde_json::from_str::<serde_json::Value>(naive).is_err(),
            "the depth-only slice has to be unparseable for this test to be worth having: {naive}"
        );
    }

    #[test]
    fn a_captured_page_yields_the_list_it_carries() {
        let articles = parse_list(PAGE.as_bytes()).unwrap();
        assert_eq!(articles.len(), 10);
        assert_eq!(articles[0].id, 211431);
        assert_eq!(
            articles[0].title.as_deref(),
            Some("长脑子最快的 1 个小妙招！零成本、超简单，强烈建议你试试")
        );
        assert_eq!(
            cover_of(&articles[0]),
            Some("https://img1.dxycdn.com/p/s22/2026/1112/017/0276670225788170212.jpg!w720")
        );
    }

    #[test]
    fn a_refusal_is_not_an_empty_collection() {
        let error = parse_list(REFUSED.as_bytes()).unwrap_err();
        assert!(error.contains("no article list"), "{error}");
    }

    #[test]
    fn a_list_with_no_items_is_a_collection_with_no_entries() {
        let page = r#"<script>window.$$data={"list":{"items":[]}}</script>"#;
        assert!(parse_list(page.as_bytes()).unwrap().is_empty());
        assert!(feed(&parse_list(page.as_bytes()).unwrap()).entries.is_empty());
    }

    #[test]
    fn a_script_that_is_not_a_list_page_is_a_failure_of_its_own() {
        let page = r#"<script>window.$$data={"tdk":{"title":"科普文章列表"}}</script>"#;
        let error = parse_list(page.as_bytes()).unwrap_err();
        assert!(error.contains("no article list"), "{error}");
    }

    #[test]
    fn an_entry_carries_the_articles_address_its_cover_and_its_brief() {
        let articles = parse_list(PAGE.as_bytes()).unwrap();
        let entry = entry(&articles[0]);
        assert_eq!(entry.guid, "https://dxy.com/article/211431");
        assert_eq!(
            entry.link.as_deref(),
            Some("https://dxy.com/article/211431")
        );
        assert_eq!(entry.published_at, None, "the list carries no date");
        assert_eq!(
            entry.image_url.as_deref(),
            Some("https://img1.dxycdn.com/p/s22/2026/1112/017/0276670225788170212.jpg!w720")
        );
        assert!(entry.content_html.contains("<img"), "{}", entry.content_html);
        assert!(
            entry.content_html.contains("长脑子最快"),
            "{}",
            entry.content_html
        );
        assert!(!entry.excerpt.is_empty(), "the brief is the list snippet");
    }

    #[test]
    fn the_channel_says_what_it_collects() {
        let feed = feed(&parse_list(PAGE.as_bytes()).unwrap());
        assert_eq!(feed.title, "丁香医生 - 科普文章");
        assert_eq!(feed.site_url.as_deref(), Some("https://dxy.com/articles"));
    }

    #[test]
    fn the_address_does_not_come_from_the_link_the_page_wrote() {
        // The list renders `https://ask.dxy.com/article/<id>`; the source builds
        // its own address from the id, so the host the publisher links is not
        // part of any stored entry.
        let page = r#"<a href="https://ask.dxy.com/article/211431">阅读</a>
<script>window.$$data={"list":{"items":[{"id":211431,"title":"T"}]}}</script>"#;
        let feed = feed(&parse_list(page.as_bytes()).unwrap());
        assert_eq!(feed.entries[0].guid, "https://dxy.com/article/211431");
        assert_eq!(
            feed.entries[0].link.as_deref(),
            Some("https://dxy.com/article/211431")
        );
    }

    #[test]
    fn a_position_on_the_list_is_not_part_of_the_identity() {
        let mut articles = parse_list(PAGE.as_bytes()).unwrap();
        let at_rest: Vec<String> = feed(&articles).entries.into_iter().map(|e| e.guid).collect();
        // The same ten articles, one of them moved to the other end.
        let last = articles.pop().unwrap();
        articles.insert(0, last);
        let moved: Vec<String> = feed(&articles).entries.into_iter().map(|e| e.guid).collect();
        assert_eq!(at_rest.len(), moved.len());
        for guid in &at_rest {
            assert!(moved.contains(guid), "{guid} did not survive the move");
        }
    }

    #[test]
    fn one_collection_stores_one_row_per_article() {
        // The same article listed twice in one collection, as the site does when
        // a card is rendered in two sections.
        let page = r#"<script>window.$$data={"list":{"items":[
          {"id":7,"title":"一","content_brief":"摘要一"},
          {"id":8,"title":"二","content_brief":"摘要二"},
          {"id":7,"title":"一（又是它）","content_brief":"摘要一"}
        ]}}</script>"#;
        let parsed = feed(&parse_list(page.as_bytes()).unwrap());
        let conn = open_memory().unwrap();
        let stored = fetch::store_feed(&conn, "timeline://dxy/articles", &parsed).unwrap();
        assert_eq!(stored.new_entries, 2, "two articles, however often listed");
        assert_eq!(db::count_feed_entries(&conn, stored.feed_id).unwrap(), 2);
    }

    #[test]
    fn a_later_collection_adds_nothing_and_keeps_read_state() {
        let conn = open_memory().unwrap();
        let url = "timeline://dxy/articles";
        let first = fetch::store_feed(&conn, url, &feed(&parse_list(PAGE.as_bytes()).unwrap())).unwrap();
        let read_id = db::list_all_entries(&conn, "all", db::EntryScope::All)
            .unwrap()
            .into_iter()
            .find(|e| e.title.starts_with("长脑子最快"))
            .unwrap()
            .id;
        db::set_read(&conn, read_id, true).unwrap();

        let second =
            fetch::store_feed(&conn, url, &feed(&parse_list(PAGE.as_bytes()).unwrap())).unwrap();

        assert_eq!(second.feed_id, first.feed_id, "the same subscription");
        assert_eq!(second.new_entries, 0, "the same articles");
        let entries = db::list_all_entries(&conn, "all", db::EntryScope::All).unwrap();
        assert_eq!(entries.len(), 10);
        assert!(
            entries
                .iter()
                .any(|e| e.title.starts_with("长脑子最快") && e.is_read),
            "read state survives a collection of the same list"
        );
    }

    #[test]
    fn each_collection_reads_the_articles_list() {
        assert_eq!(upstream_url(), "https://dxy.com/articles");
    }
}
