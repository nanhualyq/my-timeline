//! 财新网's news and photo lists, as a custom source.
//!
//! The subscription this replaces was collected by a Next.js route on a Vercel
//! deployment, and its dates were wrong in a way that broke read-state sync
//! here: the route parsed the homepage's year-less `12月02日 18:08` with
//! `new Date(y, m, d, h, mi)` (server-local — Vercel is UTC) and then subtracted
//! a year whenever the result looked like the future. Replayed at the reader's
//! own collection time (`2026-12-02T11:43Z`), `11:56` became 2025-12-02T11:56Z
//! and `11:02` stayed 2026-12-02T11:02Z — 25 of the 123 stored entries came out a
//! year early. Read marks are shared for entries inside a seven-day window
//! measured by the entry's day, so a 2025 date puts an entry permanently outside
//! it: reading the article on one installation left no ledger row and the other
//! installation kept it unread.
//!
//! So this source asks 财新 for the list its own homepage "load more" button
//! asks for. Two facts decide the shape of this file:
//!
//! * **The payload, not the markup.** `gateway.caixin.com/api/extapi/…`
//!   returns `{ count, maxes, start, version, datas: […] }`, with each item
//!   carrying `nid`, `desc` (title), `summ` (abstract), `link`, `pict.imgs[]`
//!   and `time`. That is what the site's own front end consumes, so it is a
//!   contract 财新 has to keep for its homepage to work; the `.news_list > dl`
//!   classes the replaced route scraped are styling that changes without notice.
//! * **Time is wall clock, and a wall clock is never compared with the clock
//!   reading.** `time` is Beijing time to the second with no zone
//!   (`2026-12-02 18:08:52`), so it is converted once, as Beijing time, to an
//!   absolute instant. Nothing here asks what time it is except to decide
//!   nothing at all: an item without a readable `time` carries none, and the
//!   store dates it by arrival rather than by an invented collection time.
//!
//! Two lists, two requests, one subscription: the news list is the subscription
//! and the photo galleries are folded in because the subscription being replaced
//! carried both. Both requests have to succeed — a collection that reports
//! success for a list it never read is the failure this app spent a change
//! removing from a sibling source.
//!
//! **The author blogs are a second path, not a second source.** `blog/<slug>`
//! collects one author at `https://<slug>.blog.caixin.com/`, and it is the only
//! part of this file that reads markup: the id the post list is filtered by is
//! `window.authorId`, declared by the page the reader would open anyway,
//! because no endpoint here takes a slug — measured 2026-12-09,
//! `blog-api/post/authors` searches by *display name* and answers nothing for
//! a slug, and the post list ignores every slug-shaped parameter it is given.
//! What makes that safe is that its absence is detectable: asked with no
//! author id at all, the same post list answers the **site-wide index** rather
//! than an error, so a page carrying no author id fails this collection instead
//! of quietly handing the reader somebody else's posts.
//!
//! Three more measurements decide the rest of that path:
//!
//! * **A JSON body is ignored.** The endpoint reads form fields or query
//!   parameters, so a `Content-Type: application/json` POST is answered with
//!   the site-wide index — a *successful* response carrying other authors'
//!   posts. The list is therefore read with query parameters on a GET, which
//!   also needs no fetch primitive this build does not already have.
//! * **The pagination fields describe the platform.** `totalElements`,
//!   `totalPages` and `lastPage` stay at 5233 posts / 262 pages of twenty for
//!   an author with a few hundred, whatever the author filter says, while
//!   `data` itself is filtered. So one collection is one request of twenty and
//!   reads `data` and nothing else.
//! * **`publishTime` is epoch milliseconds.** An absolute instant, unlike the
//!   wall clock `news` reads, so this path dates posts without consulting the
//!   clock at all.
//!
//! The decisions behind all of this are in
//! `openspec/changes/add-caixin-blog-source/design.md`.

use super::{Collecting, Source};
use crate::fetch::{self, EntryParts, FetchError, ParsedEntry, ParsedFeed};
use chrono::{FixedOffset, NaiveDateTime, TimeZone};
use serde::Deserialize;
use std::collections::HashSet;
use url::Url;

/// The list this source offers, named after the site's own section.
const PATHS: &[&str] = &["news"];

/// The other path this source offers: `blog/<author-slug>`.
///
/// Deliberately not in [`PATHS`], because every path in `paths()` is offered
/// to the reader as a subscription that resolves unchanged, and `blog` on its
/// own is not one — an author's posts need the author. What it *is* is stated
/// by [`Caixin::path_help`], which is what the refusal error shows.
const BLOG: &str = "blog";

/// The same path with the separator a subscription carries after it, so the
/// dispatch and the canonicaliser cannot drift apart on a string literal.
const BLOG_PATH: &str = "blog/";

/// The `news` path, as [`PATHS`] states it.
const NEWS_PATH: &str = "news";

/// Where both lists live. The subject decides which list; both ids are
/// hardcoded in the homepage's own `getMoreNewsForIndex` script.
const ENDPOINT: &str = "https://gateway.caixin.com/api/extapi/homeInterface.jsp";
/// 要闻: the text list the homepage's main column is built from.
const NEWS_SUBJECT: &str = "100589266";
/// 图片: the galleries the homepage interleaves with it.
const PHOTO_SUBJECT: &str = "101117089";

/// How many items one collection asks for.
///
/// News is published at about 25 items a day and 50 reaches back roughly two
/// days, so a collection never has to be more than one request. Galleries are
/// published every few days — ten of them span weeks — so ten is a month of
/// that list.
const NEWS_ITEMS: u32 = 50;
const PHOTO_ITEMS: u32 = 10;

/// Beijing is UTC+8 all year: the publisher states local time and never
/// observes daylight saving.
const BEIJING_OFFSET_SECONDS: i32 = 8 * 60 * 60;

/// What the channel calls itself. The string the subscription being replaced
/// already carries, so the sidebar does not rename itself for no reason.
const TITLE: &str = "财新网 - 首页新闻";

/// Where the list lives, for the feed's own site URL.
const SITE: &str = "https://www.caixin.com/";

pub struct Caixin;

impl Source for Caixin {
    fn name(&self) -> &'static str {
        "caixin"
    }

    fn paths(&self) -> &'static [&'static str] {
        PATHS
    }

    fn canonical_path(&self, path: &str) -> Option<String> {
        let path = path.trim_matches('/').to_ascii_lowercase();
        if PATHS.contains(&path.as_str()) {
            return Some(path);
        }
        let (head, slug) = path.split_once('/')?;
        (head == BLOG && is_author_slug(slug)).then(|| format!("{BLOG}/{slug}"))
    }

    /// The plain list, plus the shape of the path that continues with a value.
    ///
    /// `paths` is finite and this source's path space is not, so the error
    /// states the shape rather than every path it would accept — the same
    /// judgement `douban` makes for `movie_hot[/<min>]`. The difference is that
    /// douban's plain form *is* a subscription and this one is not, which is
    /// why `blog` appears in neither `paths` nor the offers.
    fn path_help(&self) -> String {
        format!("{}, {BLOG}/<author-slug>", PATHS.join(", "))
    }

    fn collect<'a>(&'a self, canonical: &'a str) -> Collecting<'a> {
        Box::pin(collect(canonical))
    }
}

/// An author slug as a domain label may be written: letters, digits and
/// hyphens, neither starting nor ending with one, at most sixty-three of them.
///
/// Checked character by character for the reason `douban::minimum` is: parsing
/// alone would also accept things a reader did not type on purpose, and every
/// one of those would become a subscription of its own. Case is already folded
/// by the caller — a slug is a DNS label, so `Wuxiaobo` and `wuxiaobo` are one
/// hostname, which is the opposite of the caution in `mod.rs` against folding
/// a free-text path such as a search term.
fn is_author_slug(slug: &str) -> bool {
    if slug.is_empty() || slug.len() > 63 {
        return false;
    }
    let bytes = slug.as_bytes();
    bytes[0].is_ascii_alphanumeric()
        && bytes[bytes.len() - 1].is_ascii_alphanumeric()
        && bytes.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'-')
}

/// One item as the list carries it.
///
/// Every field is optional by construction: `datas` is the site's own state, and
/// one item missing a title is an item the publisher lists, not a collection to
/// fail. `link` is the exception in effect — an item without one has no identity
/// and is dropped by [`entry`].
#[derive(Debug, Deserialize)]
struct Item {
    /// The publisher's numeric article id. Not the identity (the address is),
    /// but the handle every item carries, kept for messages and tests.
    // Only the tests read it today; messages name the address, which is what an
    // item is identified by anyway.
    #[allow(dead_code)]
    #[serde(default)]
    nid: u64,
    /// The title. `desc` is the publisher's own name for it, not an abstract.
    #[serde(default)]
    desc: Option<String>,
    /// The abstract — a real one, which the replaced subscription never had.
    #[serde(default)]
    summ: Option<String>,
    /// The article's address, which is also its identity.
    #[serde(default)]
    link: String,
    /// Beijing wall clock, `%Y-%m-%d %H:%M:%S`, with no zone in it.
    #[serde(default)]
    time: Option<String>,
    /// The images the list attaches: the gallery's frames, or the article's
    /// cover as the only one.
    #[serde(default)]
    pict: Option<Pict>,
}

#[derive(Debug, Deserialize)]
struct Pict {
    #[serde(default)]
    imgs: Vec<Img>,
}

#[derive(Debug, Deserialize)]
struct Img {
    #[serde(default)]
    url: String,
}

#[derive(Debug, Deserialize)]
struct Payload {
    /// `None` means "not a list": a refusal, a rewrite, an error object. An
    /// empty array means a list with nothing in it. The two must not be
    /// confused, because the first is a failure and the second is not.
    #[serde(default)]
    datas: Option<Vec<Item>>,
}

impl Item {
    /// The item's cover: the first image the list attaches.
    fn cover(&self) -> Option<&str> {
        self.pict
            .as_ref()?
            .imgs
            .first()?
            .url
            .split_whitespace()
            .next()
            .filter(|url| !url.is_empty())
    }
}

/// The news list's address. A separate function so a wrong URL is catchable
/// without the network, as `bbc.rs` keeps its publisher feed.
fn text_list_url() -> String {
    list_url(NEWS_SUBJECT, NEWS_ITEMS)
}

/// The photo list's address, its own subject and its own count.
fn photo_list_url() -> String {
    list_url(PHOTO_SUBJECT, PHOTO_ITEMS)
}

fn list_url(subject: &str, items: u32) -> String {
    format!("{ENDPOINT}?subject={subject}&start=1&count={items}&type=2")
}

/// The list a canonical URL names, when it names one.
fn collection(canonical: &str) -> Option<String> {
    let path = Url::parse(canonical).ok()?.path().trim_matches('/').to_string();
    Caixin.canonical_path(&path)
}

/// The items a response carries.
///
/// Three outcomes, deliberately not interchangeable: a body that is not text, a
/// body that is not the list, and a list — which may be empty.
fn parse_list(bytes: &[u8], which: &str) -> Result<Vec<Item>, String> {
    let text = std::str::from_utf8(bytes)
        .map_err(|e| format!("caixin's {which} answered something that is not text: {e}"))?;
    let payload: Payload = serde_json::from_str(text)
        .map_err(|e| format!("caixin's {which} did not parse: {e}"))?;
    payload
        .datas
        .ok_or_else(|| format!("caixin's {which} answered a payload with no item list"))
}

/// When an item was published, as an absolute instant.
///
/// `time` is Beijing wall clock with no zone (`2026-12-02 18:08:52`), so it is
/// read as Beijing time and stored as UTC — the representation `feed-rs`
/// produces for every other publisher, which is what keeps one library from
/// holding two formats for the same fact.
///
/// Nothing here consults the current time, and that is the point: the replaced
/// route compared this wall clock with its own clock, and on a UTC server every
/// item published later in the Beijing day than the collection ran came out a
/// year early. A time that cannot be read is `None`, so the store dates the
/// entry by arrival instead of recording an invented date.
fn published_at(time: &str) -> Option<String> {
    let naive = NaiveDateTime::parse_from_str(time.trim(), "%Y-%m-%d %H:%M:%S").ok()?;
    let beijing = FixedOffset::east_opt(BEIJING_OFFSET_SECONDS)?
        .from_local_datetime(&naive)
        .single()?;
    Some(beijing.with_timezone(&chrono::Utc).to_rfc3339())
}

/// Text escaped for the HTML a collector builds.
///
/// `finish_entry` sanitises what comes out of here, but ammonia parses it first:
/// an unescaped `<` in an abstract would be read as markup rather than as the
/// abstract's own character. The same helper as `douban.rs` and `dxy.rs` write.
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

/// The body an entry carries: its cover, then the abstract.
///
/// No `style` on the image — the sanitizer drops it at ingest, so a collector
/// that wrote one would describe a layout that never reaches the reading pane.
fn body_html(item: &Item, cover: Option<&str>) -> String {
    let mut html = String::new();
    if let Some(cover) = cover {
        html.push_str(&format!(
            r#"<img src="{}" alt="{}">"#,
            escape(cover),
            escape(item.desc.as_deref().unwrap_or(""))
        ));
    }
    if let Some(summ) = item.summ.as_deref().filter(|s| !s.trim().is_empty()) {
        html.push_str(&format!("<p>{}</p>", escape(summ)));
    }
    html
}

/// One item as a stored entry, through the shared ingest rules.
///
/// The identity and the link are the same string — the article's own address as
/// the publisher lists it — which is what `douban` does with a subject's page
/// and what makes a second collection of the same article update one row. An
/// item with no address has no identity and is dropped rather than stored as an
/// article nobody can open.
fn entry(item: &Item) -> Option<ParsedEntry> {
    let link = item.link.trim();
    if link.is_empty() {
        return None;
    }
    let cover = item.cover();
    let html = body_html(item, cover);
    let title = item.desc.as_deref().filter(|title| !title.trim().is_empty());
    Some(fetch::finish_entry(EntryParts {
        guid: link,
        title,
        link: Some(link),
        // The abstract is a real abstract, so it makes the better list snippet
        // and the body stands in only when the list carries none.
        summary_html: item.summ.as_deref().unwrap_or(""),
        body_html: &html,
        // A collector writes the body itself, so there is no media text to fall back to.
        fallback_html: "",
        published_at: item.time.as_deref().and_then(published_at),
        declared_cover: cover.map(str::to_string),
        bases: &[],
        author: None,
        author_avatar_url: None,
    }))
}

/// The entries of both lists, one per identity.
///
/// The two lists are disjoint in practice — a gallery is not also a news item —
/// but a payload that listed an article twice would otherwise store it twice and
/// split its read state, so identity decides. Order is the publisher's and is
/// not load-bearing: the store orders by publication time.
fn entries(news: &[Item], photos: &[Item]) -> Vec<ParsedEntry> {
    let mut seen = HashSet::new();
    let mut collected = Vec::with_capacity(news.len() + photos.len());
    for item in news.iter().chain(photos.iter()) {
        let Some(entry) = entry(item) else { continue };
        if seen.insert(entry.guid.clone()) {
            collected.push(entry);
        }
    }
    collected
}

fn feed(news: &[Item], photos: &[Item]) -> ParsedFeed {
    ParsedFeed {
        title: TITLE.to_string(),
        site_url: Some(SITE.to_string()),
        icon_url: None,
        entries: entries(news, photos),
    }
}

/// Both responses into a feed.
///
/// Split out of [`collect`] so the two outcomes that are not a network failure —
/// "no list" and "empty list" — are testable without reaching the network.
fn parse_collection(news: &[u8], photos: &[u8]) -> Result<ParsedFeed, FetchError> {
    let news = parse_list(news, "news list").map_err(FetchError::plain)?;
    let photos = parse_list(photos, "photo list").map_err(FetchError::plain)?;
    Ok(feed(&news, &photos))
}

/// One list's bytes, with a failure that says which list it was.
async fn fetch_list(which: &str, url: &str) -> Result<Vec<u8>, FetchError> {
    fetch::fetch_bytes(url)
        .await
        .map(|(bytes, _final_url)| bytes)
        .map_err(|e| FetchError {
            // The status travels separately, as everywhere else: the reader can
            // recognize a refusal without parsing this sentence.
            message: format!("caixin's {which}: {}", e.message),
            status: e.status,
        })
}

/// Which of the two collections a canonical URL names.
///
/// `news` and `blog/<slug>` are the only two answers `canonical_path` has, and
/// a URL naming neither fails before any request is made.
async fn collect(canonical: &str) -> Result<ParsedFeed, FetchError> {
    match collection(canonical) {
        Some(path) if path == NEWS_PATH => collect_news().await,
        Some(path) => match path.strip_prefix(BLOG_PATH) {
            Some(slug) => collect_blog(slug).await,
            None => Err(FetchError::plain(format!("not a caixin list: {canonical}"))),
        },
        None => Err(FetchError::plain(format!("not a caixin list: {canonical}"))),
    }
}

async fn collect_news() -> Result<ParsedFeed, FetchError> {
    let news = fetch_list("news list", &text_list_url()).await?;
    let photos = fetch_list("photo list", &photo_list_url()).await?;
    parse_collection(&news, &photos)
}

/// Where an author's own blog is served.
fn author_page(slug: &str) -> String {
    format!("https://{slug}.blog.caixin.com/")
}

/// The post list the publisher's own front end reads for an author.
///
/// Query parameters on a GET, not a body: measured 2026-12-09, a JSON body to
/// this endpoint is ignored outright and the answer is the site-wide index — a
/// successful response carrying other authors' posts. Form fields and query
/// parameters are both read, and the GET needs no fetch primitive this build
/// does not already have.
const POSTS: &str = "https://blog.caixin.com/blog-api/post/posts";

/// One request's worth of an author's posts: the first page of twenty, the
/// count the replaced route asked for. The answer's pagination fields describe
/// the whole platform whatever the author filter says (measured: 5233 posts and
/// 262 pages of twenty for an author with a few hundred), so there is no page
/// two to ask for — `data` is read, and nothing else in the payload is.
const POSTS_PAGE: u32 = 1;
const POSTS_SIZE: u32 = 20;

fn posts_url(author_id: &str) -> String {
    format!(
        "{POSTS}?page={POSTS_PAGE}&size={POSTS_SIZE}&authorId={author_id}\
         &sort=publishTime&direction=DESC"
    )
}

/// The author an author's own page declares.
struct Author {
    /// The id the post list is filtered by: assigned by the publisher, never
    /// reused for another author, and the only thing the list is asked with.
    id: String,
    /// The display name, for the feed's title. The page states it; when it
    /// does not, the name the posts carry stands in.
    name: Option<String>,
}

/// The author an author's page declares, or `None` when it declares none.
///
/// This is the one place in this file that reads markup, and what it reads is
/// a script variable the site's own front end needs in order to render that
/// page — the only slug-shaped handle anywhere in the publisher's interfaces.
/// What makes it safe is the failure: a page without an author id fails here,
/// while the post list asked with no author id answers the site-wide index
/// rather than an error, so "no id" must never become "no filter".
fn author_identity(page: &str) -> Option<Author> {
    let id = assigned_number(page, "window.authorId")?;
    Some(Author {
        id: id.to_string(),
        name: assigned_string(page, "window.authorName").map(str::to_string),
    })
}

/// What follows `key =` on the page, with the spacing around it removed.
fn assigned<'a>(page: &'a str, key: &str) -> Option<&'a str> {
    let after = page.split(key).nth(1)?;
    Some(after.trim_start().strip_prefix('=')?.trim_start())
}

/// The digits `key =` assigns, as the page writes them.
fn assigned_number<'a>(page: &'a str, key: &str) -> Option<&'a str> {
    let after = assigned(page, key)?;
    let end = after
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(after.len());
    (end > 0).then_some(&after[..end])
}

/// The quoted string `key =` assigns.
fn assigned_string<'a>(page: &'a str, key: &str) -> Option<&'a str> {
    let after = assigned(page, key)?;
    let rest = after.strip_prefix('"')?;
    Some(&rest[..rest.find('"')?])
}

/// The publisher's answer, as its own shape.
///
/// Three outcomes, deliberately not interchangeable: a body that is not JSON, a
/// body that is not a list — the publisher's error object carries `code` and
/// `msg` and no `data` at all — and a list, which may be empty.
#[derive(Debug, Deserialize)]
struct Posts {
    #[serde(default)]
    data: Option<Vec<Post>>,
}

/// One post as the list carries it.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Post {
    /// The title.
    #[serde(default)]
    title: Option<String>,
    /// The abstract, always two hundred characters of it: the publisher's own
    /// truncation, not a slice this source takes.
    #[serde(default)]
    brief: Option<String>,
    /// The post's address, which is also its identity — the same string the
    /// replaced route stored, so the entries already in the library are the
    /// entries this path collects.
    #[serde(default)]
    guid: String,
    /// The post's illustration when it carries one: a URL, or `null`.
    #[serde(default)]
    thumbnail: Option<String>,
    /// When it was published, in epoch milliseconds — an absolute instant,
    /// which is why this path has none of the wall-clock trouble `news` records.
    #[serde(default)]
    publish_time: Option<i64>,
    /// The author's display name, the second choice for the feed's title.
    #[serde(default)]
    display_name: Option<String>,
}

/// The post list's bytes, with a failure that says they were not a list.
fn parse_posts(bytes: &[u8]) -> Result<Vec<Post>, String> {
    let text = std::str::from_utf8(bytes)
        .map_err(|e| format!("caixin's blog post list answered something that is not text: {e}"))?;
    let payload: Posts = serde_json::from_str(text)
        .map_err(|e| format!("caixin's blog post list did not parse: {e}"))?;
    payload
        .data
        .ok_or_else(|| "caixin's blog post list answered a payload with no item list".to_string())
}

/// When a post was published, as an absolute instant.
///
/// Epoch milliseconds, which is what the publisher states: an instant rather
/// than a wall clock, so nothing here consults the current time and no
/// collection can date a post to its own day or its own year. One that cannot
/// be read is `None`, so the store dates the entry by arrival instead of
/// recording an invented date.
fn published_at_millis(millis: i64) -> Option<String> {
    chrono::DateTime::from_timestamp_millis(millis).map(|at| at.to_rfc3339())
}

/// A post's illustration, when it carries one.
fn cover(post: &Post) -> Option<&str> {
    let url = post.thumbnail.as_deref()?.trim();
    (!url.is_empty()).then_some(url)
}

/// The body an entry carries: its illustration, then the brief.
///
/// The same shape `news` builds, for the same reason: no `style` on the image,
/// because the sanitizer drops it at ingest.
fn post_body(post: &Post, cover: Option<&str>) -> String {
    let mut html = String::new();
    if let Some(cover) = cover {
        html.push_str(&format!(
            r#"<img src="{}" alt="{}">"#,
            escape(cover),
            escape(post.title.as_deref().unwrap_or(""))
        ));
    }
    if let Some(brief) = post.brief.as_deref().filter(|brief| !brief.trim().is_empty()) {
        html.push_str(&format!("<p>{}</p>", escape(brief)));
    }
    html
}

/// One post as a stored entry, through the shared ingest rules.
///
/// Identity and link are both the post's own address, exactly as `news` treats
/// the article's — which is what makes a second collection of the same post
/// update one row, and what keeps the entries the replaced route stored as the
/// same entries.
fn post_entry(post: &Post) -> Option<ParsedEntry> {
    let link = post.guid.trim();
    if link.is_empty() {
        return None;
    }
    let cover = cover(post);
    let html = post_body(post, cover);
    let title = post.title.as_deref().filter(|title| !title.trim().is_empty());
    Some(fetch::finish_entry(EntryParts {
        guid: link,
        title,
        link: Some(link),
        // The brief is a real abstract, so it makes the better list snippet.
        summary_html: post.brief.as_deref().unwrap_or(""),
        body_html: &html,
        // A collector writes the body itself, so there is no media text to fall
        // back to.
        fallback_html: "",
        published_at: post.publish_time.and_then(published_at_millis),
        declared_cover: cover.map(str::to_string),
        bases: &[],
        author: None,
        author_avatar_url: None,
    }))
}

/// One author's posts, one per identity.
///
/// The list is the publisher's own and should not repeat a post, but a payload
/// that did would otherwise store it twice and split its read state, so
/// identity decides — the same rule `news` applies to its two lists.
fn blog_entries(posts: &[Post]) -> Vec<ParsedEntry> {
    let mut seen = HashSet::new();
    let mut collected = Vec::with_capacity(posts.len());
    for post in posts {
        let Some(entry) = post_entry(post) else { continue };
        if seen.insert(entry.guid.clone()) {
            collected.push(entry);
        }
    }
    collected
}

/// One author's blog as a feed.
///
/// The title is the name the page declares, then the name the posts carry, then
/// the slug — in that order, because a publisher renaming an author must not
/// leave the sidebar naming a slug, and a page stating no name must not leave
/// it empty. The store rewrites the title on every collection, so a rename
/// follows without a migration.
fn feed_for_author(slug: &str, author: &Author, posts: &[Post]) -> ParsedFeed {
    let name = author
        .name
        .clone()
        .or_else(|| posts.first().and_then(|post| post.display_name.clone()))
        .unwrap_or_else(|| slug.to_string());
    ParsedFeed {
        title: format!("{name}的财新博客"),
        site_url: Some(author_page(slug)),
        icon_url: None,
        entries: blog_entries(posts),
    }
}

/// One of the blog's two reads, with a failure naming the author and which
/// read it was. The status travels separately, as everywhere else.
async fn fetch_blog_bytes(which: &str, slug: &str, url: &str) -> Result<Vec<u8>, FetchError> {
    fetch::fetch_bytes(url)
        .await
        .map(|(bytes, _final_url)| bytes)
        .map_err(|e| FetchError {
            message: format!("caixin blog {slug}'s {which}: {}", e.message),
            status: e.status,
        })
}

/// The failure for a page that declares no author, naming the slug.
///
/// A separate function because the absence of an author id is the one outcome
/// of this path that must never be confused with an empty list: the post list,
/// asked with no id, answers the site-wide index, so "no id" has to be this
/// sentence rather than a collection of somebody else's posts.
fn no_author(slug: &str) -> FetchError {
    FetchError::plain(format!(
        "caixin blog: {slug} carries no author id on its page, so this is not an author's blog"
    ))
}

/// One author's blog: the page for the id, the list for the posts.
///
/// Two reads and nothing else — the posts themselves are not fetched, no
/// credential is sent, and no host outside the publisher's own is contacted.
async fn collect_blog(slug: &str) -> Result<ParsedFeed, FetchError> {
    let page = fetch_blog_bytes("page", slug, &author_page(slug)).await?;
    let page = std::str::from_utf8(&page).map_err(|e| {
        FetchError::plain(format!("caixin blog {slug}'s page answered something that is not text: {e}"))
    })?;
    let author = author_identity(page).ok_or_else(|| no_author(slug))?;
    let posts = fetch_blog_bytes("post list", slug, &posts_url(&author.id)).await?;
    let posts = parse_posts(&posts).map_err(FetchError::plain)?;
    Ok(feed_for_author(slug, &author, &posts))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{self, open_memory};

    /// Today's news response, trimmed to the items the tests assert on: the
    /// reader's own reported entry (`102511037`, published at 18:08:52 Beijing —
    /// later in the day than any plausible collection clock, which is the shape
    /// the replaced route dated as last year), a second late item, and one with
    /// no image at all. Captured 2026-12-02; trimming means dropping whole items
    /// from `datas`, never editing one.
    const NEWS: &str = include_str!("../../testdata/caixin-news.json");

    /// Today's photo response, trimmed the same way: two galleries, the first
    /// carrying four frames.
    const PHOTOS: &str = include_str!("../../testdata/caixin-photos.json");

    /// A refusal as a payload: valid JSON, no list in it.
    const REFUSED: &str = r#"{"code":400,"message":"invalid subject"}"#;

    /// A list with nothing in it, which is a collection and not a failure.
    const EMPTY: &str = r#"{"count":0,"datas":[],"maxes":1000,"start":1}"#;

    fn news() -> Vec<Item> {
        parse_list(NEWS.as_bytes(), "news list").unwrap()
    }

    fn photos() -> Vec<Item> {
        parse_list(PHOTOS.as_bytes(), "photo list").unwrap()
    }

    #[test]
    fn the_news_list_and_nothing_else_is_offered() {
        assert_eq!(Caixin.canonical_path("news").as_deref(), Some("news"));
        assert_eq!(Caixin.canonical_path("/News/").as_deref(), Some("news"));
        for written in ["photos", "news/hot", ""] {
            assert_eq!(Caixin.canonical_path(written), None, "{written}");
        }
    }

    #[test]
    fn only_a_canonical_news_url_is_collected() {
        assert_eq!(collection("timeline://caixin/news").as_deref(), Some("news"));
        assert_eq!(collection("timeline://caixin/photos"), None);
        assert_eq!(collection("not a url"), None);
    }

    #[test]
    fn the_two_lists_are_the_urls_the_site_itself_calls() {
        assert_eq!(
            text_list_url(),
            "https://gateway.caixin.com/api/extapi/homeInterface.jsp\
             ?subject=100589266&start=1&count=50&type=2"
        );
        assert_eq!(
            photo_list_url(),
            "https://gateway.caixin.com/api/extapi/homeInterface.jsp\
             ?subject=101117089&start=1&count=10&type=2"
        );
    }

    #[test]
    fn a_captured_response_yields_the_items_it_carries() {
        let items = news();
        assert_eq!(items.len(), 3);
        assert_eq!(items[0].nid, 102511037);
        assert_eq!(
            items[0].desc.as_deref(),
            Some("14年敛财1.44亿元 蒙古族女高官王莉霞一审被判无期")
        );
        assert_eq!(
            items[0].link,
            "https://china.caixin.com/2026-12-02/102511037.html"
        );
        assert!(items[2].cover().is_none(), "the third item carries no image");
    }

    #[test]
    fn a_payload_with_no_list_is_not_an_empty_collection() {
        let error = parse_list(REFUSED.as_bytes(), "news list").unwrap_err();
        assert!(error.contains("news list"), "{error}");
        assert!(error.contains("no item list"), "{error}");
    }

    #[test]
    fn a_body_that_is_not_json_names_the_list_too() {
        let error = parse_list(b"<html>429 Too Many Requests</html>", "photo list").unwrap_err();
        assert!(error.contains("photo list"), "{error}");
    }

    #[test]
    fn an_empty_list_is_a_collection_with_no_entries() {
        assert!(parse_list(EMPTY.as_bytes(), "news list").unwrap().is_empty());
        let feed = parse_collection(EMPTY.as_bytes(), EMPTY.as_bytes()).unwrap();
        assert!(feed.entries.is_empty());
        assert_eq!(feed.title, TITLE);
    }

    #[test]
    fn either_list_failing_fails_the_collection_and_names_it() {
        for (news, photos, named) in [
            (REFUSED.as_bytes(), PHOTOS.as_bytes(), "news list"),
            (NEWS.as_bytes(), REFUSED.as_bytes(), "photo list"),
        ] {
            let error = parse_collection(news, photos)
                .err()
                .expect("a payload without a list must fail the collection");
            assert!(error.message.contains(named), "{}", error.message);
        }
    }

    #[test]
    fn a_stated_time_is_beijing_time_stored_as_an_instant() {
        assert_eq!(
            published_at("2026-12-02 18:08:52").as_deref(),
            Some("2026-12-02T10:08:52+00:00"),
            "18:08:52 in Beijing is 10:08:52 UTC"
        );
        // The reported failure in one line: a time later in the Beijing day than
        // the collection ran keeps its year. The replaced route answered
        // `2025-12-02T18:08:00+00:00` for this same string.
        assert_eq!(
            published_at("2026-12-02 18:08:52").as_deref().map(|ts| &ts[..4]),
            Some("2026")
        );
        // Late evening is the other side of midnight in UTC, not a day earlier
        // and not a year earlier.
        assert_eq!(
            published_at("2026-12-02 23:59:59").as_deref(),
            Some("2026-12-02T15:59:59+00:00")
        );
        // Around New Year the year the publisher wrote is the year that sticks.
        assert_eq!(
            published_at("2027-01-01 00:30:00").as_deref(),
            Some("2026-12-31T16:30:00+00:00")
        );
    }

    #[test]
    fn no_argument_makes_the_time_depend_on_the_clock() {
        // The function takes one argument and reads nothing else, so the same
        // string answers the same value whenever it is asked. The property that
        // matters is the one the replaced route violated: a collection made
        // before an item's clock time still dates the item to its own day.
        for time in ["2026-12-02 18:08:52", "2026-12-02 23:59:59"] {
            let first = published_at(time);
            assert_eq!(first, published_at(time));
            assert!(first.unwrap().starts_with("2026-12-02"), "{time}");
        }
    }

    #[test]
    fn an_unreadable_time_leaves_the_entry_undated() {
        for written in ["", "   ", "昨天 18:08", "2026-12-02", "2026-12-02T18:08:52Z"] {
            assert_eq!(published_at(written), None, "{written}");
        }
        let item = Item {
            nid: 1,
            desc: Some("T".into()),
            summ: None,
            link: "https://www.caixin.com/2026-12-02/1.html".into(),
            time: Some("昨天 18:08".into()),
            pict: None,
        };
        let stored = entry(&item).unwrap();
        assert_eq!(
            stored.published_at, None,
            "no stated time must not become the collection time"
        );
    }

    #[test]
    fn an_item_carries_its_abstract_and_its_cover() {
        let item = &news()[0];
        let stored = entry(item).unwrap();
        assert_eq!(stored.guid, item.link);
        assert_eq!(stored.link.as_deref(), Some(item.link.as_str()));
        assert!(
            stored.excerpt.starts_with("王莉霞"),
            "the snippet is the publisher's abstract: {}",
            stored.excerpt
        );
        assert_ne!(
            Some(stored.excerpt.as_str()),
            item.desc.as_deref(),
            "the snippet comes from the abstract, not from the title"
        );
        let cover = item.cover().unwrap();
        assert_eq!(stored.image_url.as_deref(), Some(cover));
        assert!(stored.content_html.contains(cover), "{}", stored.content_html);
        assert!(
            stored.content_html.contains(&escape(item.summ.as_deref().unwrap())),
            "the body carries the abstract"
        );
        assert_eq!(
            stored.published_at.as_deref(),
            Some("2026-12-02T10:08:52+00:00")
        );
    }

    #[test]
    fn an_item_without_an_image_still_makes_an_entry() {
        let stored = entry(&news()[2]).unwrap();
        assert_eq!(stored.image_url, None);
        assert!(!stored.excerpt.is_empty());
        assert!(!stored.content_html.contains("<img"));
    }

    #[test]
    fn an_item_without_an_address_is_dropped() {
        let document = r#"{"datas":[
            {"nid":1,"desc":"no address","summ":"","link":""},
            {"nid":2,"desc":"has one","summ":"","link":"https://www.caixin.com/a/2.html"}
        ]}"#;
        let items = parse_list(document.as_bytes(), "news list").unwrap();
        let stored = entries(&items, &[]);
        assert_eq!(stored.len(), 1);
        assert_eq!(stored[0].guid, "https://www.caixin.com/a/2.html");
    }

    #[test]
    fn an_article_listed_in_both_lists_is_one_entry() {
        let news = news();
        let photos = photos();
        let union = news.len() + photos.len();
        assert_eq!(entries(&news, &photos).len(), union);
        // The same three items offered twice are still three entries, so a
        // payload that repeats an article cannot split its read state.
        let doubled = entries(&news, &news);
        assert_eq!(doubled.len(), news.len());
        assert_eq!(
            doubled.iter().map(|e| e.guid.as_str()).collect::<Vec<_>>(),
            news.iter().map(|i| i.link.as_str()).collect::<Vec<_>>()
        );
    }

    #[test]
    fn the_channel_is_the_name_the_replaced_subscription_carried() {
        let feed = parse_collection(NEWS.as_bytes(), PHOTOS.as_bytes()).unwrap();
        assert_eq!(feed.title, "财新网 - 首页新闻");
        assert_eq!(feed.site_url.as_deref(), Some("https://www.caixin.com/"));
        assert_eq!(feed.entries.len(), news().len() + photos().len());
    }

    #[test]
    fn one_collection_stores_one_row_per_article() {
        // The same three items offered as both lists, which is what a payload
        // repeating an article across sections looks like.
        let parsed = parse_collection(NEWS.as_bytes(), NEWS.as_bytes()).unwrap();
        let conn = open_memory().unwrap();
        let stored = fetch::store_feed(&conn, "timeline://caixin/news", &parsed).unwrap();
        assert_eq!(stored.new_entries, 3, "three articles, however often listed");
        assert_eq!(db::count_feed_entries(&conn, stored.feed_id).unwrap(), 3);
    }

    #[test]
    fn a_later_collection_adds_nothing_and_keeps_read_state() {
        let conn = open_memory().unwrap();
        let url = "timeline://caixin/news";
        let parsed = || parse_collection(NEWS.as_bytes(), PHOTOS.as_bytes()).unwrap();
        let first = fetch::store_feed(&conn, url, &parsed()).unwrap();
        let reported = db::list_all_entries(&conn, "all", db::EntryScope::All)
            .unwrap()
            .into_iter()
            .find(|e| e.title.contains("王莉霞"))
            .unwrap();
        // The whole point of this source: the stored instant is the publisher's
        // own time, and the day it is ordered by is the day it was published.
        assert_eq!(
            reported.published_at.as_deref(),
            Some("2026-12-02T10:08:52+00:00")
        );
        assert_eq!(&reported.sort_key[..10], "2026-12-02");
        db::set_read(&conn, reported.id, true).unwrap();

        let second = fetch::store_feed(&conn, url, &parsed()).unwrap();

        assert_eq!(second.feed_id, first.feed_id, "the same subscription");
        assert_eq!(second.new_entries, 0, "the same articles");
        let entries = db::list_all_entries(&conn, "all", db::EntryScope::All).unwrap();
        assert_eq!(entries.len(), news().len() + photos().len());
        assert!(
            entries
                .iter()
                .any(|e| e.title.contains("王莉霞") && e.is_read),
            "read state survives a collection of the same lists"
        );
        // And the mark it recorded is inside the seven-day window the sync
        // document shares, which is what the replaced feed's 2025 dates broke.
        // The window is measured against the clock, so a fixture captured long
        // enough ago carries no mark at all — which is the rule working, not a
        // regression. The assertion is therefore the half that does not expire:
        // whenever a mark exists it carries the publisher's own day, and when
        // one does not, the entry's day is provably outside the window.
        use rusqlite::OptionalExtension;
        let day: Option<String> = conn
            .query_row(
                "SELECT day FROM sync_marks WHERE guid LIKE '%102511037.html'",
                [],
                |r| r.get(0),
            )
            .optional()
            .unwrap();
        match day {
            Some(day) => assert_eq!(day, "2026-12-02"),
            None => {
                let horizon = db::advance_read_horizon(&conn, None).unwrap();
                assert!(
                    &reported.sort_key[..10] < horizon.as_str(),
                    "a mark is missing for an entry inside the window: {} vs {}",
                    &reported.sort_key[..10],
                    horizon
                );
            }
        }
    }

    // The author blogs: timeline://caixin/blog/<slug>.

    /// The author's own blog page, captured 2026-12-10 with this build's own
    /// user agent. It declares the id twice and the display name twice, which
    /// is what the site's own front end reads.
    const AUTHOR_PAGE: &str = include_str!("../../testdata/caixin-blog-author.html");

    /// An address that is not an author's blog, captured the same day: the
    /// publisher answers 200 with a script redirect to its 404 and declares no
    /// author at all — the shape that has to fail rather than collect.
    const NOT_AUTHOR_PAGE: &str = include_str!("../../testdata/caixin-blog-not-author.html");

    /// The author's post list, trimmed to three items — two carrying a
    /// thumbnail, one carrying none — captured 2026-12-10. Trimming drops whole
    /// items from `data` and leaves the envelope, including the platform-wide
    /// pagination fields this source does not read, as the publisher sent it.
    const POSTS: &str = include_str!("../../testdata/caixin-blog-posts.json");

    /// The publisher's own error object: valid JSON, no item list in it.
    const REFUSED_POSTS: &str = include_str!("../../testdata/caixin-blog-refused.json");

    fn posts() -> Vec<Post> {
        parse_posts(POSTS.as_bytes()).unwrap()
    }

    fn author() -> Author {
        author_identity(AUTHOR_PAGE).unwrap()
    }

    #[test]
    fn the_blog_path_carries_a_slug_and_the_list_path_does_not() {
        assert_eq!(
            Caixin.canonical_path("blog/wuxiaobo").as_deref(),
            Some("blog/wuxiaobo")
        );
        assert_eq!(
            Caixin.canonical_path("/Blog/Wuxiaobo/").as_deref(),
            Some("blog/wuxiaobo"),
            "a slug is a DNS label, so its case is folded"
        );
        assert_eq!(Caixin.canonical_path("news").as_deref(), Some("news"));
        for written in [
            "blog",
            "blog/",
            "blog/wuxiaobo/extra",
            "blog/wu xiaobo",
            "blog/wu_xiaobo",
            "blog/-wuxiaobo",
            "blog/wuxiaobo-",
            "blog/.",
            "blog/wuxiaobo.blog.caixin.com",
            "news/extra",
        ] {
            assert_eq!(Caixin.canonical_path(written), None, "{written}");
        }
        // A domain label is at most sixty-three characters.
        let too_long = format!("blog/{}", "a".repeat(64));
        assert_eq!(Caixin.canonical_path(&too_long), None);
        let longest = format!("blog/{}", "a".repeat(63));
        assert_eq!(Caixin.canonical_path(&longest).as_deref(), Some(longest.as_str()));
    }

    #[test]
    fn the_blog_path_is_stated_as_a_shape_rather_than_a_list() {
        // `paths()` cannot list it — `blog` alone is not a subscription — so the
        // refusal is what tells a reader how the path is written.
        assert_eq!(Caixin.path_help(), "news, blog/<author-slug>");
    }

    #[test]
    fn a_blog_url_resolves_to_its_canonical_form() {
        assert_eq!(
            collection("timeline://caixin/blog/wuxiaobo").as_deref(),
            Some("blog/wuxiaobo")
        );
        assert_eq!(
            collection("timeline://caixin/BLOG/Wuxiaobo").as_deref(),
            Some("blog/wuxiaobo")
        );
        assert_eq!(collection("timeline://caixin/blog"), None);
        assert_eq!(collection("timeline://caixin/news").as_deref(), Some("news"));
    }

    #[test]
    fn the_blog_reads_are_the_endpoints_the_site_itself_calls() {
        assert_eq!(author_page("wuxiaobo"), "https://wuxiaobo.blog.caixin.com/");
        // Query parameters on a GET: a JSON body to this endpoint is ignored,
        // which is why nothing here posts one.
        assert_eq!(
            posts_url("2538"),
            "https://blog.caixin.com/blog-api/post/posts?page=1&size=20&authorId=2538\
             &sort=publishTime&direction=DESC"
        );
    }

    #[test]
    fn the_author_page_declares_the_author_the_list_is_asked_for() {
        let author = author();
        assert_eq!(author.id, "2538");
        assert_eq!(author.name.as_deref(), Some("吴晓波"));
        // An address that is not an author's blog declares nothing, and that is
        // the answer the collection fails on — never an unfiltered list.
        assert!(author_identity(NOT_AUTHOR_PAGE).is_none());
        assert!(author_identity("").is_none());
        let error = no_author("thisauthordoesnotexist123");
        assert!(error.message.contains("thisauthordoesnotexist123"), "{}", error.message);
        assert!(error.status.is_none());
    }

    #[test]
    fn a_captured_post_list_yields_the_posts_it_carries() {
        let posts = posts();
        assert_eq!(posts.len(), 3);
        assert_eq!(posts[0].title.as_deref(), Some("“一次性App”越来越多了"));
        assert_eq!(
            posts[0].guid,
            "https://wuxiaobo.blog.caixin.com/archives/289345"
        );
        assert!(posts[0].brief.as_deref().unwrap().starts_with("“截至11月17日"));
        assert!(posts[0].thumbnail.is_some());
        assert!(posts[2].thumbnail.is_none(), "the third post carries no image");
    }

    #[test]
    fn a_payload_with_no_item_list_is_not_an_empty_collection() {
        let error = parse_posts(REFUSED_POSTS.as_bytes()).unwrap_err();
        assert!(error.contains("post list"), "{error}");
        assert!(error.contains("no item list"), "{error}");
    }

    #[test]
    fn a_body_that_is_not_json_names_the_blog_list() {
        // The same two failures `news` distinguishes: bytes that are not text,
        // and text that is not the payload.
        let not_text = parse_posts(&[0xff, 0xfe, 0x3c]).unwrap_err();
        assert!(not_text.contains("post list"), "{not_text}");
        assert!(not_text.contains("not text"), "{not_text}");

        let error = parse_posts(b"<html>429 Too Many Requests</html>").unwrap_err();
        assert!(error.contains("post list"), "{error}");
        assert!(error.contains("did not parse"), "{error}");
    }

    #[test]
    fn an_empty_blog_list_is_a_collection_with_no_entries() {
        let empty = parse_posts(br#"{"code":0,"msg":null,"data":[]}"#).unwrap();
        assert!(empty.is_empty());
        let feed = feed_for_author("wuxiaobo", &author(), &empty);
        assert!(feed.entries.is_empty());
        assert_eq!(feed.title, "吴晓波的财新博客");
    }

    #[test]
    fn a_post_is_dated_by_its_own_publish_time() {
        // The value the spec's scenario names, to the instant it names.
        assert_eq!(
            published_at_millis(1796797272000).as_deref(),
            Some("2026-12-09T06:21:12+00:00")
        );
        assert_eq!(
            published_at_millis(1796869974000).as_deref(),
            Some("2026-12-10T02:32:54+00:00")
        );
        assert_eq!(
            published_at_millis(1795059468000).as_deref(),
            Some("2026-11-19T03:37:48+00:00")
        );
        // The only argument is the publisher's own number, so the same instant
        // is answered whenever it is asked: nothing here can date a post to the
        // collection's day, let alone its year.
        for millis in [1796869974000, 1795059468000] {
            assert_eq!(published_at_millis(millis), published_at_millis(millis));
        }
        // A number that is not a time is no time, not the collection's.
        assert_eq!(published_at_millis(i64::MAX), None);
        assert_eq!(published_at_millis(i64::MIN), None);
    }

    #[test]
    fn a_post_carries_its_brief_and_its_thumbnail() {
        let posts = posts();
        let stored = post_entry(&posts[0]).unwrap();
        assert_eq!(stored.guid, posts[0].guid);
        assert_eq!(stored.link.as_deref(), Some(posts[0].guid.as_str()));
        assert!(
            stored.excerpt.starts_with("“截至11月17日"),
            "the snippet is the publisher's brief: {}",
            stored.excerpt
        );
        assert_ne!(
            Some(stored.excerpt.as_str()),
            posts[0].title.as_deref(),
            "the snippet comes from the brief, not the title"
        );
        let thumbnail = posts[0].thumbnail.as_deref().unwrap();
        assert_eq!(stored.image_url.as_deref(), Some(thumbnail));
        assert!(stored.content_html.contains(thumbnail), "{}", stored.content_html);
        assert!(
            stored.content_html.contains(&escape(posts[0].brief.as_deref().unwrap())),
            "the body carries the brief"
        );
        assert_eq!(stored.published_at.as_deref(), Some("2026-12-10T02:32:54+00:00"));

        // A post without an illustration is still collected, without one.
        let plain = post_entry(&posts[2]).unwrap();
        assert_eq!(plain.image_url, None);
        assert!(!plain.content_html.contains("<img"));
        assert!(!plain.excerpt.is_empty());
    }

    #[test]
    fn a_post_without_an_address_is_dropped() {
        let document = r#"{"data":[
            {"title":"no address","guid":"   ","brief":"a"},
            {"title":"has one","guid":"https://wuxiaobo.blog.caixin.com/archives/1","brief":"b"}
        ]}"#;
        let posts = parse_posts(document.as_bytes()).unwrap();
        let entries = blog_entries(&posts);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].guid, "https://wuxiaobo.blog.caixin.com/archives/1");
    }

    #[test]
    fn a_post_listed_twice_is_one_entry() {
        let listed = posts();
        let once = blog_entries(&listed);
        let twice: Vec<Post> = posts().into_iter().chain(posts()).collect();
        let both = blog_entries(&twice);
        assert_eq!(both.len(), once.len());
        assert_eq!(
            both.iter().map(|entry| entry.guid.as_str()).collect::<Vec<_>>(),
            once.iter().map(|entry| entry.guid.as_str()).collect::<Vec<_>>()
        );
    }

    #[test]
    fn the_channel_names_the_author() {
        let feed = feed_for_author("wuxiaobo", &author(), &posts());
        assert_eq!(feed.title, "吴晓波的财新博客");
        assert_eq!(feed.site_url.as_deref(), Some("https://wuxiaobo.blog.caixin.com/"));
        assert_eq!(feed.entries.len(), 3);

        // The page states no name, so the posts' own name stands in.
        let nameless = Author {
            id: author().id,
            name: None,
        };
        assert_eq!(
            feed_for_author("wuxiaobo", &nameless, &posts()).title,
            "吴晓波的财新博客"
        );

        // Neither states one: the slug, which is at least the address.
        let silent = feed_for_author("wuxiaobo", &nameless, &[]);
        assert_eq!(silent.title, "wuxiaobo的财新博客");
        assert!(silent.entries.is_empty());
    }

    #[test]
    fn one_collection_stores_one_row_per_post() {
        let parsed = feed_for_author("wuxiaobo", &author(), &posts());
        let conn = open_memory().unwrap();
        let stored = fetch::store_feed(&conn, "timeline://caixin/blog/wuxiaobo", &parsed).unwrap();
        assert_eq!(stored.new_entries, 3, "three posts, however often listed");
        assert_eq!(db::count_feed_entries(&conn, stored.feed_id).unwrap(), 3);
    }

    #[test]
    fn a_later_blog_collection_adds_nothing_and_keeps_read_state() {
        let conn = open_memory().unwrap();
        let url = "timeline://caixin/blog/wuxiaobo";
        let parsed = || feed_for_author("wuxiaobo", &author(), &posts());
        let first = fetch::store_feed(&conn, url, &parsed()).unwrap();
        let reported = db::list_all_entries(&conn, "all", db::EntryScope::All)
            .unwrap()
            .into_iter()
            .find(|entry| entry.title.contains("一次性App"))
            .unwrap();
        // The whole point of a timestamp in milliseconds: the day an entry is
        // ordered by is the day the publisher posted it.
        assert_eq!(reported.published_at.as_deref(), Some("2026-12-10T02:32:54+00:00"));
        assert_eq!(&reported.sort_key[..10], "2026-12-10");
        db::set_read(&conn, reported.id, true).unwrap();

        let second = fetch::store_feed(&conn, url, &parsed()).unwrap();

        assert_eq!(second.feed_id, first.feed_id, "the same subscription");
        assert_eq!(second.new_entries, 0, "the same posts");
        let entries = db::list_all_entries(&conn, "all", db::EntryScope::All).unwrap();
        assert_eq!(entries.len(), 3);
        assert!(
            entries
                .iter()
                .any(|entry| entry.title.contains("一次性App") && entry.is_read),
            "read state survives a collection of the same list"
        );
    }

    #[tokio::test]
    async fn a_canonical_url_naming_neither_collection_is_refused() {
        // Refused before any request: a path this source does not offer is not
        // a collection that found nothing.
        let error = collect("timeline://caixin/photos")
            .await
            .err()
            .expect("a path this source does not offer must fail the collection");
        assert!(error.message.contains("not a caixin list"), "{}", error.message);
        assert!(error.status.is_none());
    }
}
