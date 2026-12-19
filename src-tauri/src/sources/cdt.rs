//! CDT (中国数字时代) feed as a custom source.
//!
//! The feed is a WordPress RSS feed at `https://chinadigitaltimes.net/chinese/feed`.
//! Measured on the 2026-12-18 capture: 5 of 7 items open with a `CDT 档案卡`
//! block wrapped in a Shortcodes-Ultimate spoiler inside a floated `div`. The
//! card duplicates the entry's title, states CDT's copyright note, and sits
//! above the article in the reading pane. The two items that carry no card are
//! one-image and one-quote posts.
//!
//! This source removes the archive card from the stored body so the snippet
//! opens with the article rather than with `标题：…`. The rule runs before the
//! shared ingest rules derive the snippet and cover, using
//! `fetch::parse_feed_with` with a rewrite that strips the card from both the
//! content and the summary.

use super::{Collecting, Source};
use crate::fetch::{self, FetchError, ParsedFeed};
use scraper::{ElementRef, Html};

/// The path this source offers.
const PATHS: &[&str] = &["news"];

/// The publisher's feed address. `timeline://cdt/news` is the subscription's
/// identity — what is stored, synced and exported — and is not itself
/// fetchable, so the source owns this address.
const FEED: &str = "https://chinadigitaltimes.net/chinese/feed";

/// The exact title text that identifies the archive card, as the publisher
/// writes it. Matched against an element's own trimmed text so a reworded
/// title stops matching and the body is stored as published — the status quo,
/// not a failure.
const CARD_TITLE: &str = "CDT 档案卡";

pub struct Cdt;

impl Source for Cdt {
    fn name(&self) -> &'static str {
        "cdt"
    }

    fn paths(&self) -> &'static [&'static str] {
        PATHS
    }

    fn canonical_path(&self, path: &str) -> Option<String> {
        let path = path.trim_matches('/').to_ascii_lowercase();
        PATHS.contains(&path.as_str()).then_some(path)
    }

    fn collect<'a>(&'a self, _canonical: &'a str) -> Collecting<'a> {
        Box::pin(collect())
    }
}

async fn collect() -> Result<ParsedFeed, FetchError> {
    let (bytes, _final_url) = fetch::fetch_bytes(FEED).await?;
    from_bytes(&bytes)
}

/// Parse the publisher's feed bytes into the entries this source stores.
///
/// Split from [`collect`] so every test here runs without the network:
/// identity, excerpt and cover are the shared `parse_feed_with` rules, and the
/// only thing this source adds is the archive-card removal rewrite. A payload
/// that is not a feed fails with a message that says so, on the same terms as
/// every other ingest path: the status travels with the error when the server
/// sent one.
fn from_bytes(bytes: &[u8]) -> Result<ParsedFeed, FetchError> {
    fetch::parse_feed_with(bytes, |body, summary| strip_archive_card(body, summary))
        .map_err(|error| FetchError::plain(format!("not a CDT feed: {error}")))
}

/// Remove the `CDT 档案卡` block from the publisher's markup.
///
/// 1. Fast path — `html` does not contain `CDT 档案卡` → return it unchanged,
///    byte for byte. This is the card-free items, and it is what makes "a body
///    with no card is stored unchanged" true without qualification.
/// 2. Parse a fragment, find the element whose **own trimmed text equals**
///    `CDT 档案卡` (the title div; every ancestor also contains the field lines,
///    so an exact match cannot land above the title).
/// 3. Let the block be that element's parent (the spoiler), and climb while
///    the next ancestor's trimmed text equals the block's text — the wrapper
///    holds the card and nothing else, so its text is the block's text, and the
///    first ancestor whose text differs is where the article begins. Never
///    climb past the fragment's own container (the node `fitgirl.rs` already
///    treats as the body's wrapper), otherwise a body that is *only* the card
///    would detach the container it is about to serialise from.
/// 4. Detach the topmost such node and return the container's inner HTML.
fn strip_archive_card(body: &str, summary: &str) -> (String, String) {
    let stripped_body = strip_one(body);
    let stripped_summary = strip_one(summary);
    (stripped_body, stripped_summary)
}

fn strip_one(html: &str) -> String {
    // Fast path: no card marker, return unchanged (byte-for-byte for the fast
    // path, as required by the "body with no card is stored unchanged" rule).
    if !html.contains(CARD_TITLE) {
        return html.to_string();
    }

    let mut document = Html::parse_fragment(html);

    // A fragment's content sits inside the root element the parser creates
    // for the fragment. That wrapper is not part of the body: the body's
    // top-level nodes are its children, and it must not be serialised back
    // around them.
    let Some(container) = document
        .tree
        .root()
        .children()
        .find(|node| node.value().is_element())
        .map(|node| node.id())
    else {
        return html.to_string();
    };

    // Find the element whose own trimmed text equals the card title.
    let mut card_title_element_id = None;
    for node in document.tree.root().descendants() {
        if let Some(element) = ElementRef::wrap(node) {
            let text = element.text().collect::<String>();
            if text.trim() == CARD_TITLE {
                card_title_element_id = Some(node.id());
                break;
            }
        }
    }

    let Some(title_id) = card_title_element_id else {
        // Publisher reworded the title: store as published (degradation).
        return html.to_string();
    };

    // The block is the title element's parent (the spoiler div).
    let Some(block_id) = document
        .tree
        .get(title_id)
        .and_then(|n| n.parent())
        .map(|n| n.id())
    else {
        return html.to_string();
    };

    // Get the block's trimmed text to climb while ancestors have the same text.
    let block_text = {
        let element = ElementRef::wrap(document.tree.get(block_id).unwrap()).unwrap();
        element.text().collect::<String>().trim().to_string()
    };

    // Climb while the next ancestor's trimmed text equals the block's text.
    let mut current_id = block_id;
    loop {
        let Some(parent) = document.tree.get(current_id).and_then(|n| n.parent()) else {
            break;
        };
        // Never climb past the fragment container.
        if parent.id() == container {
            break;
        }
        let parent_element = ElementRef::wrap(parent).unwrap();
        let parent_text = parent_element.text().collect::<String>().trim().to_string();
        if parent_text == block_text {
            current_id = parent.id();
        } else {
            break;
        }
    }

    // Detach the topmost node we climbed to.
    if let Some(mut node) = document.tree.get_mut(current_id) {
        node.detach();
    }

    ElementRef::wrap(
        document
            .tree
            .get(container)
            .expect("the container is a node of this tree"),
    )
    .expect("the container is an element")
    .inner_html()
}

/// Unit tests for the archive card strip logic.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::sanitize;

    /// A card-bearing body as the publisher writes it: wrapper div with
    /// inline style, Shortcodes-Ultimate spoiler, title div with "CDT 档案卡",
    /// content div with the seven metadata lines.
    const CARD_BODY: &str = r#"<div style="width:42%;float:right;padding-left:20px;">
  <div class="su-spoiler su-spoiler-style-default su-spoiler-icon-chevron-circle su-spoiler-anchor-false su-spoiler-close su-spoiler-loaded">
    <div class="su-spoiler-title" style="cursor:pointer;" tabindex="0"><span class="su-spoiler-icon" style="display:inline-block;vertical-align:middle;"></span>CDT 档案卡</div>
    <div class="su-spoiler-content" style="display:none;">
      <strong>标题：</strong>这是一个带卡片的条目<br>
      <strong>作者：</strong>CDT<br>
      <strong>发表日期：</strong>2026-12-18<br>
      <strong>来源：</strong>中国数字时代<br>
      <strong>主题归类：</strong>档案<br>
      <strong>CDS收藏：</strong>价值<br>
      <strong>版权说明：</strong>该作品版权归原作者所有。中国数字时代仅对原作进行存档…
    </div>
  </div>
</div>
<p>这是文章的正文内容，应该保留下来成为存储的 body。</p>
<p>第二段正文内容，继续阅读。</p>"#;

    /// A card-free body (the `每日一语` shape): no `CDT 档案卡` anywhere.
    const NO_CARD_BODY: &str = r#"<p>这是一个完全正常的文章，没有任何存档卡片。</p>
<p>第二段正文内容，正常阅读。</p>"#;

    /// A body where the card title has been reworded — should be stored as
    /// published.
    const REWORDED_CARD_BODY: &str = r#"<div style="width:42%;float:right;padding-left:20px;">
  <div class="su-spoiler">
    <div class="su-spoiler-title">CDT Archive Card</div>
    <div class="su-spoiler-content">
      <strong>Title:</strong>Reworded<br>
    </div>
  </div>
</div>
<p>Article text.</p>"#;

    /// A body that is *only* the card — should become empty after stripping.
    const ONLY_CARD_BODY: &str = r#"<div style="width:42%;float:right;padding-left:20px;">
  <div class="su-spoiler">
    <div class="su-spoiler-title">CDT 档案卡</div>
    <div class="su-spoiler-content">
      <strong>标题：</strong>Test<br>
    </div>
  </div>
</div>"#;

    #[test]
    fn card_bearing_body_is_stripped() {
        let (stripped_body, stripped_summary) = strip_archive_card(CARD_BODY, CARD_BODY);

        // The card title must not appear in the stripped body.
        assert!(!stripped_body.contains("CDT 档案卡"), "{}", stripped_body);
        // The copyright line must not appear.
        assert!(!stripped_body.contains("版权说明"), "{}", stripped_body);
        // No empty wrapper left behind (the floated div should be gone).
        assert!(!stripped_body.contains("width:42%"), "{}", stripped_body);
        // The article text must remain.
        assert!(stripped_body.contains("文章的正文内容"), "{}", stripped_body);
        assert!(stripped_body.contains("第二段正文内容"), "{}", stripped_body);
        // Summary gets the same treatment.
        assert!(!stripped_summary.contains("CDT 档案卡"), "{}", stripped_summary);
        assert!(!stripped_summary.contains("版权说明"), "{}", stripped_summary);
    }

    #[test]
    fn card_free_body_is_returned_byte_for_byte() {
        let (stripped_body, stripped_summary) = strip_archive_card(NO_CARD_BODY, NO_CARD_BODY);

        // Fast path: returned exactly as given.
        assert_eq!(stripped_body, NO_CARD_BODY);
        assert_eq!(stripped_summary, NO_CARD_BODY);
    }

    #[test]
    fn reworded_title_leaves_body_as_published() {
        let (stripped_body, stripped_summary) = strip_archive_card(REWORDED_CARD_BODY, REWORDED_CARD_BODY);

        // No match → body returned unchanged (degradation).
        assert_eq!(stripped_body, REWORDED_CARD_BODY);
        assert_eq!(stripped_summary, REWORDED_CARD_BODY);
    }

    #[test]
    fn body_that_is_only_card_becomes_empty() {
        let (stripped_body, stripped_summary) = strip_archive_card(ONLY_CARD_BODY, ONLY_CARD_BODY);

        // The entire body was the card, so nothing remains.
        assert_eq!(stripped_body.trim(), "");
        assert_eq!(stripped_summary.trim(), "");
    }

    /// The fixture feed: three items matching the testdata fixture —
    /// one with card and description, one with card and empty description,
    /// one without card.
    fn fixture() -> String {
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<rss version=\"2.0\"\n     xmlns:content=\"http://purl.org/rss/1.0/modules/content/\">\n  <channel>\n    <title>CDT Fixture</title>\n    <link>https://chinadigitaltimes.net/chinese</link>\n    <item>\n      <title>【CDT 档案】这是一个带卡片且有 description 的条目</title>\n      <link>https://chinadigitaltimes.net/chinese/735147.html</link>\n      <pubDate>Fri, 18 Dec 2026 12:00:00 +0000</pubDate>\n      <guid isPermaLink=\"false\">https://chinadigitaltimes.net/chinese/?p=735147</guid>\n      <description>&lt;p&gt;这是发布者提供的摘要，应该成为 snippet 的来源&lt;/p&gt;</description>\n      <content:encoded><![CDATA[{}]]></content:encoded>\n    </item>\n    <item>\n      <title>每日一语 2026.12.17</title>\n      <link>https://chinadigitaltimes.net/chinese/735148.html</link>\n      <pubDate>Thu, 17 Dec 2026 08:00:00 +0000</pubDate>\n      <guid isPermaLink=\"false\">https://chinadigitaltimes.net/chinese/?p=735148</guid>\n      <description></description>\n      <content:encoded><![CDATA[{}]]></content:encoded>\n    </item>\n    <item>\n      <title>这是一个没有卡片的条目</title>\n      <link>https://chinadigitaltimes.net/chinese/735149.html</link>\n      <pubDate>Wed, 16 Dec 2026 10:00:00 +0000</pubDate>\n      <guid isPermaLink=\"false\">https://chinadigitaltimes.net/chinese/?p=735149</guid>\n      <description>&lt;p&gt;这是一个没有卡片的条目，body 应该原样存储（经过 sanitize）&lt;/p&gt;</description>\n      <content:encoded><![CDATA[{}]]></content:encoded>\n    </item>\n  </channel>\n</rss>",
            CARD_BODY, CARD_BODY, NO_CARD_BODY
        )
    }

    #[test]
    fn entries_carry_the_publishers_identity_and_time() {
        let feed = from_bytes(fixture().as_bytes()).unwrap();
        assert_eq!(feed.entries.len(), 3);

        let first = &feed.entries[0];
        assert_eq!(first.guid, "https://chinadigitaltimes.net/chinese/?p=735147");
        assert_eq!(
            first.link.as_deref(),
            Some("https://chinadigitaltimes.net/chinese/735147.html")
        );
        assert_eq!(first.title, "【CDT 档案】这是一个带卡片且有 description 的条目");
        assert_eq!(
            first.published_at.as_deref(),
            Some("2026-12-18T12:00:00+00:00")
        );

        let second = &feed.entries[1];
        assert_eq!(second.guid, "https://chinadigitaltimes.net/chinese/?p=735148");
        assert_eq!(
            second.published_at.as_deref(),
            Some("2026-12-17T08:00:00+00:00")
        );

        let third = &feed.entries[2];
        assert_eq!(third.guid, "https://chinadigitaltimes.net/chinese/?p=735149");
        assert_eq!(
            third.published_at.as_deref(),
            Some("2026-12-16T10:00:00+00:00")
        );
    }

    #[test]
    fn card_bearing_body_carries_no_card_marker_and_no_empty_wrapper() {
        let feed = from_bytes(fixture().as_bytes()).unwrap();

        // First entry: card + description
        let first = &feed.entries[0];
        assert!(!first.content_html.contains("CDT 档案卡"), "{}", first.content_html);
        assert!(!first.content_html.contains("版权说明"), "{}", first.content_html);
        assert!(!first.content_html.contains("width:42%"), "{}", first.content_html);
        // Snippet comes from the description (which also had the card stripped).
        assert!(!first.excerpt.contains("标题："), "{}", first.excerpt);
        assert!(first.excerpt.contains("发布者提供的摘要"), "{}", first.excerpt);

        // Second entry: card + empty description → snippet from stripped content
        let second = &feed.entries[1];
        assert!(!second.content_html.contains("CDT 档案卡"), "{}", second.content_html);
        assert!(!second.content_html.contains("版权说明"), "{}", second.content_html);
        assert!(!second.content_html.contains("width:42%"), "{}", second.content_html);
        assert!(!second.excerpt.contains("标题："), "{}", second.excerpt);
        assert!(second.excerpt.contains("文章的正文内容"), "{}", second.excerpt);

        // Third entry: no card → body equals sanitize of fixture content byte for byte
        let third = &feed.entries[2];
        let expected = sanitize::entry_html(NO_CARD_BODY);
        assert_eq!(third.content_html, expected, "{}", third.content_html);
        assert!(!third.content_html.contains("CDT 档案卡"));
        assert!(!third.content_html.contains("版权说明"));
    }

    #[test]
    fn non_feed_bytes_fail_with_a_message_naming_it() {
        let error = from_bytes(b"<html><body>hello</body></html>")
            .err()
            .expect("an HTML page is not a feed");
        assert!(
            error.message.contains("not a CDT feed"),
            "{}",
            error.message
        );
    }

    #[test]
    fn a_feed_with_no_items_is_an_empty_collection_not_a_failure() {
        let empty = concat!(
            r#"<?xml version="1.0" encoding="UTF-8"?>"#,
            r#"<rss version="2.0"><channel><title>CDT Fixture</title>"#,
            r#"<link>https://chinadigitaltimes.net/chinese</link></channel></rss>"#,
        );
        let feed = from_bytes(empty.as_bytes()).unwrap();
        assert!(feed.entries.is_empty());
    }

    #[test]
    fn store_round_trip_keeps_read_marks() {
        use crate::db::{open_memory, list_all_entries, EntryScope};
        
        let conn = open_memory().unwrap();
        let feed = from_bytes(fixture().as_bytes()).unwrap();
        
        // First store
        let first = fetch::store_feed(&conn, "timeline://cdt/news", &feed).unwrap();
        assert_eq!(first.new_entries, 3);
        
        // Get the entry id for the first entry (by title)
        let entries = list_all_entries(&conn, "all", EntryScope::All).unwrap();
        let first_entry = entries
            .iter()
            .find(|e| e.title == "【CDT 档案】这是一个带卡片且有 description 的条目")
            .unwrap();
        
        // Mark the first entry as read
        crate::db::set_read(&conn, first_entry.id, true).unwrap();
        
        // Second store (same feed)
        let second = fetch::store_feed(&conn, "timeline://cdt/news", &feed).unwrap();
        assert_eq!(second.new_entries, 0, "re-store adds nothing");
        
        // Verify the read mark survives
        let entries_after = list_all_entries(&conn, "all", EntryScope::All).unwrap();
        let first_after = entries_after
            .iter()
            .find(|e| e.title == "【CDT 档案】这是一个带卡片且有 description 的条目")
            .unwrap();
        assert!(first_after.is_read, "read mark survives re-store");
    }

    /// The live publisher, for an explicit run only: the default suite must
    /// not depend on someone else's server.
    #[tokio::test]
    #[ignore = "reaches the live publisher; run with --ignored"]
    async fn cdt_live() {
        let feed = collect().await.expect("the live feed answers");
        assert!(!feed.entries.is_empty(), "the feed carries items");
        // Every stored body is free of the marker.
        assert!(
            feed.entries
                .iter()
                .all(|entry| !entry.content_html.contains("CDT 档案卡")),
            "a stored body carries the archive card marker"
        );
        // No entry's snippet opens with the card's 标题 line.
        assert!(
            feed.entries
                .iter()
                .all(|entry| !entry.excerpt.trim_start().starts_with("标题：")),
            "an entry's snippet opens with the card's 标题 line"
        );
    }
}