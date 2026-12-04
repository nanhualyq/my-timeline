//! FitGirl Repacks' feed as a custom source.
//!
//! The feed itself needs no collector: it is a WordPress RSS feed with stable
//! GUIDs (`https://fitgirl-repacks.site/?p=68049`), it answers `200` to this
//! app's own user agent without a redirect, and its `<description>` is empty,
//! so the shared path already derives identity, excerpt and cover correctly.
//!
//! What needs code is presentation. Measured on the live feed (2026-12): every
//! game post is the same ladder of `h3` sections — post heading, info block
//! with the featured image, `Download Mirrors (Direct Links)`, `Download Mirrors
//! (Torrent)`, `Screenshots (Click to enlarge)`, `Repack Features`, … — so the
//! screenshots a reader opens the post for sit below two long link lists, and
//! every open starts with a scroll past them. [`relocate_screenshots`] moves
//! that one section directly after the post's opening section; nothing else
//! about the collection is this source's business.
//!
//! The relocation runs after `parse_feed`, so the excerpt and the cover are
//! already derived from the content as published: the row's snippet and
//! thumbnail are what the post leads with, not a screenshot. The body handed to
//! the move has also already been through ammonia, so the move reorders
//! sanitised nodes and introduces nothing.

use super::{Collecting, Source};
use crate::fetch::{self, FetchError, ParsedFeed};
use scraper::{ElementRef, Html};

/// The path this source offers, named after the site's own path
/// (`fitgirl-repacks.site/feed/`), following the `dxy` convention.
const PATHS: &[&str] = &["feed"];

/// The publisher's feed. `timeline://fitgirl/feed` is the subscription's
/// identity — what is stored, synced and exported — and is not itself
/// fetchable, so the source owns this address the way `dxy` owns its list URL.
const FEED: &str = "https://fitgirl-repacks.site/feed/";

/// The heading that introduces the section to relocate, as the publisher writes
/// it (`Screenshots (Click to enlarge)`). Matched against the heading's text,
/// not its position: if the publisher renames the section, the rule stops
/// applying and the body is stored as published — the status quo, not a
/// failure.
const SECTION_HEADING: &str = "Screenshots";

pub struct FitGirl;

impl Source for FitGirl {
    fn name(&self) -> &'static str {
        "fitgirl"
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
/// identity, excerpt and cover are the shared `parse_feed` rules, and the only
/// thing this source adds is the section relocation. A payload that is not a
/// feed fails with a message that says so, on the same terms as every other
/// ingest path: the status travels with the error when the server sent one.
fn from_bytes(bytes: &[u8]) -> Result<ParsedFeed, FetchError> {
    let mut feed = fetch::parse_feed(bytes)
        .map_err(|error| FetchError::plain(format!("not a FitGirl feed: {error}")))?;
    for entry in &mut feed.entries {
        entry.content_html = relocate_screenshots(&entry.content_html);
    }
    Ok(feed)
}

/// Move the Screenshots section of one stored body directly after the body's
/// opening section, and return the body.
///
/// The body's opening section is its first heading together with the content
/// up to the next heading of the same or higher level; the section to move is
/// the first heading whose text starts with [`SECTION_HEADING`] with the
/// content up to the next heading of the same or higher level. A body with no
/// such heading — and a body whose section already sits in place, or nested
/// inside the opening section — is returned exactly as given, without a
/// round-trip through the parser. Anything else is reordered in the parsed
/// tree and serialised back, which is what keeps `Repack Features` and
/// everything after it in their published order.
fn relocate_screenshots(html: &str) -> String {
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

    // One immutable pass over the body's top-level nodes: the id the tree needs
    // to move one, the heading level when the node is a heading, and the text
    // of a heading (empty for anything else). Plain data, so the mutation below
    // borrows nothing.
    let kids: Vec<_> = document
        .tree
        .get(container)
        .expect("the container is a node of this tree")
        .children()
        .map(|node| {
            let element = ElementRef::wrap(node);
            let level = element.as_ref().and_then(heading_level);
            let text = element
                .map(|el| el.text().collect::<String>())
                .unwrap_or_default();
            (node.id(), level, text)
        })
        .collect();

    // The section to move, and its end: the next heading of the same or
    // higher level ends it.
    let Some(start) = kids.iter().position(|(_, level, text)| {
        level.is_some() && text.trim_start().starts_with(SECTION_HEADING)
    }) else {
        return html.to_string();
    };
    let section_level = kids[start].1.expect("found through its heading level");
    let end = kids[start + 1..]
        .iter()
        .map(|kid| kid.1)
        .position(|level| level.is_some_and(|level| level <= section_level))
        .map(|offset| start + 1 + offset)
        .unwrap_or(kids.len());

    // The opening section, which exists because the Screenshots heading is
    // itself a heading, and the node the section moves in behind.
    let opening = kids
        .iter()
        .position(|(_, level, _)| level.is_some())
        .expect("the Screenshots heading is a heading");
    let opening_level = kids[opening].1.expect("found through its heading level");
    let open_end = kids[opening + 1..]
        .iter()
        .map(|kid| kid.1)
        .position(|level| level.is_some_and(|level| level <= opening_level))
        .map(|offset| opening + 1 + offset)
        .unwrap_or(kids.len());

    // Already in place (the section starts where the opening section ends), or
    // degenerate (the section starts before or inside it): leave the body
    // exactly as it is rather than rotate it into nonsense.
    if start <= open_end {
        return html.to_string();
    }

    let section: Vec<_> = kids[start..end].iter().map(|kid| kid.0).collect();
    let anchor = kids[open_end - 1].0;
    for id in &section {
        if let Some(mut node) = document.tree.get_mut(*id) {
            node.detach();
        }
    }
    let mut after = document
        .tree
        .get_mut(anchor)
        .expect("the anchor is a child of this tree");
    for id in &section {
        after.append_id(*id);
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

/// The level of an `h1`–`h6` element, or `None` for anything else.
fn heading_level(element: &ElementRef<'_>) -> Option<u8> {
    let digit = element.value().name().strip_prefix('h')?.as_bytes().first()?;
    digit.is_ascii_digit().then_some(digit - b'0')
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{rowdetail, sanitize};

    /// A game post in the publisher's own shape: heading, info block with the
    /// featured image, the two mirror lists, Screenshots, Repack Features.
    const POST_BODY: &str = r#"<h3><span style="color: #339966;">#7381</span> <strong>Example Game</strong></h3><p><a href="https://fitgirl-repacks.site/tag/action/"><img src="https://example.com/featured.jpg" width="150" alt=""></a><br>Genres/Tags: Action<br>Repack Size: 1 GB</p><h3>Download Mirrors (Direct Links)</h3><ul><li><a href="https://mirror.example/1">Mirror 1</a></li></ul><h3>Download Mirrors (Torrent)</h3><ul><li><a href="https://tracker.example/1">Tracker</a></li></ul><h3>Screenshots (Click to enlarge)</h3><p><a href="https://shot.example/1"><img src="https://example.com/shot1.jpg" alt=""></a></p><h3>Repack Features</h3><ul><li>Based on nothing</li></ul>"#;

    /// A digest post: headings, no Screenshots section.
    const DIGEST_BODY: &str = r#"<h3>Updates Digest for December 1, 2026</h3><ul><li>One fix</li><li>Two fixes</li></ul>"#;

    /// The fixture feed: the game post and the digest post above, as the
    /// publisher would serve them.
    fn fixture() -> String {
        format!(
            "<?xml version=\"1.0\"?><rss version=\"2.0\"              xmlns:content=\"http://purl.org/rss/1.0/modules/content/\"><channel>             <title>FitGirl Fixture</title><link>https://fitgirl-repacks.site/</link>             <item><title>Example Game</title><link>https://fitgirl-repacks.site/?p=68049</link>             <guid>https://fitgirl-repacks.site/?p=68049</guid>             <pubDate>Thu, 03 Dec 2026 08:00:00 +0000</pubDate>             <content:encoded><![CDATA[{}]]></content:encoded></item>             <item><title>Updates Digest</title><link>https://fitgirl-repacks.site/?p=68050</link>             <guid>https://fitgirl-repacks.site/?p=68050</guid>             <content:encoded><![CDATA[{}]]></content:encoded></item></channel></rss>",
            POST_BODY, DIGEST_BODY
        )
    }

    /// The top-level headings of a body, in order.
    fn headings(html: &str) -> Vec<String> {
        let document = Html::parse_fragment(html);
        let Some(container) = document
            .tree
            .root()
            .children()
            .find(|node| node.value().is_element())
        else {
            return Vec::new();
        };
        container
            .children()
            .filter_map(|node| {
                let element = ElementRef::wrap(node)?;
                heading_level(&element)?;
                Some(element.text().collect::<String>())
            })
            .collect()
    }

    #[test]
    fn entries_carry_the_publishers_identity_and_time() {
        let feed = from_bytes(fixture().as_bytes()).unwrap();
        assert_eq!(feed.entries.len(), 2);
        let post = &feed.entries[0];
        assert_eq!(post.guid, "https://fitgirl-repacks.site/?p=68049");
        assert_eq!(post.link.as_deref(), Some("https://fitgirl-repacks.site/?p=68049"));
        assert_eq!(post.title, "Example Game");
        assert!(post.published_at.is_some(), "the publisher states a time");
    }

    #[test]
    fn non_feed_bytes_fail_with_a_message_naming_it() {
        let error = from_bytes(b"<html><body>hello</body></html>")
            .err()
            .expect("an HTML page is not a feed");
        assert!(
            error.message.contains("not a FitGirl feed"),
            "{}",
            error.message
        );
    }

    #[test]
    fn a_feed_with_no_items_is_an_empty_collection_not_a_failure() {
        let empty = concat!(
            r#"<?xml version="1.0"?>"#,
            r#"<rss version="2.0"><channel><title>FitGirl Fixture</title>"#,
            r#"<link>https://fitgirl-repacks.site/</link></channel></rss>"#,
        );
        let feed = from_bytes(empty.as_bytes()).unwrap();
        assert!(feed.entries.is_empty());
    }

    #[test]
    fn the_screenshots_section_moves_below_the_opening_section() {
        let feed = from_bytes(fixture().as_bytes()).unwrap();
        assert_eq!(
            headings(&feed.entries[0].content_html),
            vec![
                "#7381 Example Game",
                "Screenshots (Click to enlarge)",
                "Download Mirrors (Direct Links)",
                "Download Mirrors (Torrent)",
                "Repack Features",
            ],
        );
    }

    #[test]
    fn a_body_without_a_screenshots_section_is_unchanged() {
        let feed = from_bytes(fixture().as_bytes()).unwrap();
        assert_eq!(
            feed.entries[1].content_html,
            sanitize::entry_html(DIGEST_BODY),
            "stored byte-for-byte as sanitised, not re-serialised",
        );
    }

    #[test]
    fn the_relocation_leaves_excerpt_and_cover_as_the_body_leads_with() {
        let unreordered = sanitize::entry_html(POST_BODY);
        let feed = from_bytes(fixture().as_bytes()).unwrap();
        let post = &feed.entries[0];
        assert_eq!(post.excerpt, rowdetail::excerpt_from_html(&unreordered));
        assert_eq!(
            post.image_url.as_deref(),
            rowdetail::cover_from_html(&unreordered, &[]).as_deref(),
            "the featured image, not a screenshot",
        );
        assert_eq!(post.image_url.as_deref(), Some("https://example.com/featured.jpg"));
    }

    #[test]
    fn a_body_already_ordered_is_untouched() {
        let ordered = concat!(
            r#"<h3>#7381 Example Game</h3><p>Info</p>"#,
            r#"<h3>Screenshots (Click to enlarge)</h3><p>Shot</p>"#,
            r#"<h3>Repack Features</h3><ul><li>One</li></ul>"#,
        );
        assert_eq!(relocate_screenshots(ordered), ordered);
    }

    /// The live publisher, for an explicit run only: the default suite must
    /// not depend on someone else's server.
    #[tokio::test]
    #[ignore = "reaches the live publisher; run with --ignored"]
    async fn fitgirl_live() {
        let feed = collect().await.expect("the live feed answers");
        assert!(!feed.entries.is_empty(), "the feed carries items");
        let post = feed
            .entries
            .iter()
            .find(|entry| entry.content_html.contains("Screenshots (Click to enlarge)"))
            .expect("a post with a Screenshots section");
        let screenshots = post
            .content_html
            .find("Screenshots (Click to enlarge)")
            .unwrap();
        let mirrors = post.content_html.find("Download Mirrors").unwrap();
        assert!(screenshots < mirrors, "screenshots above the mirrors");
        let opening_close = post.content_html.find("</h3>").unwrap();
        assert!(opening_close < screenshots, "the opening section stays first");
    }
}
