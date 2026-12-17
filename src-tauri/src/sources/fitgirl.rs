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
//!
//! Two kinds of post are not stored at all: the site's update roundups,
//! which the publisher files under its own `Updates Digest` category, and the
//! repack-update notices whose title ends with `Repack Updated` — link
//! roundups and duplicate announcements with no value to this reader, which
//! arrive often, so a collection drops them before anything is derived or
//! written.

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

/// The publisher's own category for its update roundups — the grouping the
/// site's archive URL (`category/updates-digest/`) is built from — matched as
/// an exact term against the categories the feed declares for an item. The
/// grouping is what decides, not the title: the publisher can reword a digest
/// without the rule noticing, and can rename the category without it firing on
/// anything else. If the category disappears, digests are stored again — the
/// status quo, not a failure, the same degradation [`SECTION_HEADING`] accepts.
const DIGEST_CATEGORY: &str = "Updates Digest";

/// The ending the publisher gives its repack-update notices — `Wartales
/// Repack Updated`, `Persona 4 Golden Repack Updated` — matched as an exact
/// suffix of an item's title.
///
/// Measured on the live site (2026-07 → 2026-12): every notice sampled from
/// 2016 to 2026 ends with it, and the alternatives do not decide. The
/// notices are filed under `Uncategorized`, which the `Upcoming Repacks` post
/// and the site's donation/news posts share, so the category cannot tell them
/// apart; their slugs are usually `<game>-repack-updated`, but `World of
/// Final Fantasy Repack Updated` keeps the slug `woff-woff-woff`, so the slug
/// misses real notices; and the body's opening sentence (`This is just a
/// notice for my subscribers …`) is absent from two of the five notices this
/// rule was written for. A title containing `Updated` without ending this way
/// is collected as any other title. If the publisher rewords the ending,
/// notices are stored again — the status quo, not a failure, the same
/// degradation [`SECTION_HEADING`] accepts.
const NOTICE_TITLE_SUFFIX: &str = "Repack Updated";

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
/// things this source adds are the two collection-time skips (the digest
/// roundups and the `Repack Updated` notices) and the section relocation. A
/// payload that is not a
/// feed fails with a message that says so, on the same terms as every other
/// ingest path: the status travels with the error when the server sent one.
fn from_bytes(bytes: &[u8]) -> Result<ParsedFeed, FetchError> {
    let mut feed = fetch::parse_feed(bytes)
        .map_err(|error| FetchError::plain(format!("not a FitGirl feed: {error}")))?;
    // Drop the roundups and the notices first: a skipped item pays no
    // relocation work, and everything downstream — the move, the store, the
    // counts — sees only the items that become entries.
    feed.entries.retain(|entry| {
        !entry
            .categories
            .iter()
            .any(|category| category == DIGEST_CATEGORY)
            && !entry.title.ends_with(NOTICE_TITLE_SUFFIX)
    });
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

    /// A digest post: headings, no Screenshots section, filed under the
    /// publisher's own `Updates Digest` category.
    const DIGEST_BODY: &str = r#"<h3>Updates Digest for December 1, 2026</h3><ul><li>One fix</li><li>Two fixes</li></ul>"#;

    /// The upcoming-list post: headings, no Screenshots section, filed under
    /// `Uncategorized` — a list post that is *not* a digest and must therefore
    /// survive the digest skip.
    const UPCOMING_BODY: &str = r#"<h3>Upcoming Repacks</h3><ul><li>Example Game 2</li><li>Example Game 3</li></ul>"#;

    /// The repack-update notice: the publisher's own opening sentence, filed
    /// under `Uncategorized` exactly like the upcoming list, and titled to
    /// end with `Repack Updated`.
    const NOTICE_BODY: &str = r#"<p>This is just a notice for my subscribers about freshly updated <strong><a href="https://fitgirl-repacks.site/wartales/">Wartales repack</a></strong>. Now it’s updated to The Mercenaries Edition v1.0.49836 and includes 10 DLCs/Bonuses.</p>"#;

    /// The fixture feed: the game post, the digest post, the upcoming-list
    /// post, and the repack-update notice above, as the publisher would serve
    /// them — categories included.
    fn fixture() -> String {
        format!(
            "<?xml version=\"1.0\"?><rss version=\"2.0\"              xmlns:content=\"http://purl.org/rss/1.0/modules/content/\"><channel>             <title>FitGirl Fixture</title><link>https://fitgirl-repacks.site/</link>             <item><title>Example Game</title><link>https://fitgirl-repacks.site/?p=68049</link>             <guid>https://fitgirl-repacks.site/?p=68049</guid>             <pubDate>Thu, 03 Dec 2026 08:00:00 +0000</pubDate>             <category><![CDATA[Lossless Repack]]></category>             <content:encoded><![CDATA[{}]]></content:encoded></item>             <item><title>Updates Digest</title><link>https://fitgirl-repacks.site/?p=68050</link>             <guid>https://fitgirl-repacks.site/?p=68050</guid>             <category><![CDATA[Updates Digest]]></category>             <content:encoded><![CDATA[{}]]></content:encoded></item>             <item><title>Upcoming Repacks</title><link>https://fitgirl-repacks.site/upcoming-repacks-10/</link>             <guid>https://fitgirl-repacks.site/?p=68051</guid>             <pubDate>Fri, 11 Dec 2026 01:23:01 +0000</pubDate>             <category><![CDATA[Uncategorized]]></category>             <content:encoded><![CDATA[{}]]></content:encoded></item>             <item><title>Wartales Repack Updated</title><link>https://fitgirl-repacks.site/wartales-repack-updated-7/</link>             <guid>https://fitgirl-repacks.site/?p=84620</guid>             <pubDate>Sat, 13 Dec 2026 19:18:37 +0000</pubDate>             <category><![CDATA[Uncategorized]]></category>             <content:encoded><![CDATA[{}]]></content:encoded></item></channel></rss>",
            POST_BODY, DIGEST_BODY, UPCOMING_BODY, NOTICE_BODY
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
        // The fixture mirrors what the publisher serves — game, digest,
        // upcoming-list and notice posts — and the digest item and the notice
        // are skipped, so the two stored entries are the game and the upcoming
        // list.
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
        let upcoming = feed
            .entries
            .iter()
            .find(|entry| entry.title == "Upcoming Repacks")
            .expect("the fixture carries the upcoming-list post");
        assert_eq!(
            upcoming.content_html,
            sanitize::entry_html(UPCOMING_BODY),
            "stored byte-for-byte as sanitised, not re-serialised",
        );
    }

    /// One feed carrying one item of the publisher's shape, filed under
    /// `category` as the feed declares it.
    fn feed_of(title: &str, guid: &str, category: &str) -> String {
        format!(
            "<?xml version=\"1.0\"?><rss version=\"2.0\"              xmlns:content=\"http://purl.org/rss/1.0/modules/content/\"><channel>             <title>FitGirl Fixture</title><link>https://fitgirl-repacks.site/</link>             <item><title>{title}</title><link>https://fitgirl-repacks.site/{guid}</link>             <guid>https://fitgirl-repacks.site/{guid}</guid>             <category><![CDATA[{category}]]></category>             <content:encoded><![CDATA[<h3>Body</h3><p>Text</p>]]></content:encoded></item></channel></rss>"
        )
    }

    #[test]
    fn a_digest_post_is_not_stored_and_the_others_are() {
        let feed = from_bytes(fixture().as_bytes()).unwrap();
        let titles: Vec<&str> = feed.entries.iter().map(|entry| entry.title.as_str()).collect();
        assert_eq!(
            titles,
            vec!["Example Game", "Upcoming Repacks"],
            "the digest item occupies no row; the game and the upcoming list do",
        );
        assert!(
            feed.entries
                .iter()
                .all(|entry| entry.guid != "https://fitgirl-repacks.site/?p=68050"),
            "the digest item carries no identity into the store",
        );
    }

    #[test]
    fn a_feed_of_only_digest_posts_is_an_empty_collection_not_a_failure() {
        let feed = from_bytes(
            feed_of(
                "Updates Digest for December 12, 2026",
                "?p=68099",
                DIGEST_CATEGORY,
            )
            .as_bytes(),
        )
        .unwrap();
        assert!(
            feed.entries.is_empty(),
            "every item skipped reads as a collection carrying no entries",
        );
    }

    #[test]
    fn a_notice_is_skipped_for_its_title_ending_not_for_its_category() {
        // The notice and the upcoming list are both filed under
        // `Uncategorized`: the title's ending is what separates them, so the
        // list post stays and the notice does not.
        let feed = from_bytes(fixture().as_bytes()).unwrap();
        assert_eq!(
            feed.entries
                .iter()
                .map(|entry| entry.title.as_str())
                .collect::<Vec<_>>(),
            vec!["Example Game", "Upcoming Repacks"],
            "the notice occupies no row; the game and the upcoming list do",
        );
        assert!(
            feed.entries
                .iter()
                .all(|entry| entry.guid != "https://fitgirl-repacks.site/?p=84620"),
            "the notice carries no identity into the store",
        );
    }

    #[test]
    fn a_feed_of_only_repack_update_notices_is_an_empty_collection_not_a_failure() {
        let feed = from_bytes(
            feed_of(
                "Wartales Repack Updated",
                "wartales-repack-updated-7/",
                "Uncategorized",
            )
            .as_bytes(),
        )
        .unwrap();
        assert!(
            feed.entries.is_empty(),
            "every item skipped reads as a collection carrying no entries",
        );
    }

    #[test]
    fn the_title_s_ending_decides_not_the_words_it_contains() {
        // A game post whose title carries `Updated` inside but does not end
        // with the notice's ending is stored …
        let stored = from_bytes(
            feed_of(
                "Wartales: The Mercenaries Edition – Updated v1.0.49836 + 10 DLCs/Bonuses",
                "wartales/",
                "Lossless Repack",
            )
            .as_bytes(),
        )
        .unwrap();
        assert_eq!(stored.entries.len(), 1);

        // … and the notice's own ending skips the item whatever category it
        // is filed under.
        let skipped = from_bytes(
            feed_of(
                "Wartales Repack Updated",
                "wartales-repack-updated-7/",
                "Lossless Repack",
            )
            .as_bytes(),
        )
        .unwrap();
        assert!(
            skipped.entries.is_empty(),
            "the ending decides, not the category",
        );
    }

    #[test]
    fn the_category_decides_whether_an_item_is_stored_not_its_title() {
        // An ordinary title filed under the digest category is skipped …
        let filed = from_bytes(feed_of("Example Game", "?p=68100", DIGEST_CATEGORY).as_bytes())
            .unwrap();
        assert!(filed.entries.is_empty(), "the grouping decides");

        // … and an item worded like a digest but filed under a genre category
        // is stored: the title alone decides nothing.
        let worded = from_bytes(
            feed_of(
                "Updates Digest for December 12, 2026",
                "?p=68101",
                "Lossless Repack",
            )
            .as_bytes(),
        )
        .unwrap();
        assert_eq!(worded.entries.len(), 1);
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
        // The category assertion holds by construction — `from_bytes` drops
        // exactly those items — so the tripwire that actually sees taxonomy
        // drift is the title: if the publisher renames the category while the
        // roundups keep their `Updates Digest for …` wording, they are stored
        // again and this fires on demand.
        assert!(
            feed.entries
                .iter()
                .all(|entry| !entry.categories.iter().any(|category| category == DIGEST_CATEGORY)),
            "no stored entry carries the digest category",
        );
        assert!(
            feed.entries
                .iter()
                .all(|entry| !entry.title.starts_with("Updates Digest")),
            "no update roundup reaches the list; if one does, the publisher \
             has renamed its category and the skip no longer matches",
        );
        // Same shape for the repack-update notices, whose rule keys on the
        // title's ending because their category (`Uncategorized`) is shared
        // with posts that must be kept. This sees a reworded notice only when
        // one is in the feed: the publisher removed the notices this rule was
        // written for days after publishing them, so a run may well carry
        // none — the fixture tests above are what prove the rule itself.
        assert!(
            feed.entries
                .iter()
                .all(|entry| !entry.title.ends_with(NOTICE_TITLE_SUFFIX)),
            "no repack-update notice reaches the list; if one does, the \
             publisher has reworded its notices and the skip no longer matches",
        );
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
