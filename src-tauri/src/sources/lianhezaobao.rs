//! 联合早报's china article list, as a custom source.
//!
//! The subscription this replaces was a Next.js route on a Vercel deployment,
//! and it reads its publisher's own framework payload: `$('[id="S:0"] script')`,
//! then `enqueue("…")`, then an index map into `articles`. The publisher is
//! migrating to Astro, and the migration is served as two complete pages — to
//! different egresses. Two captures of the same URL, saved from two access IPs
//! on the same day, are the two shapes this source reads: one declares `<meta
//! name="generator" content="Astro v7.4.0">` and carries the list as markup
//! (27 cards), the other declares nothing and carries its 24 articles only as
//! the framework's streamed payload (`S:0`, `enqueue(`, zero article markup).
//! The shapes are exclusive in both captures, and the articles are the same
//! articles — all 24 payload hrefs occur among the 27 cards — so which one
//! arrives is a property of where the fetch lands. The replaced route reads
//! only the payload and answers `502` on the other shape; this source reads
//! whichever came.
//!
//! Three facts decide the shape of this file:
//!
//! * **Each shape offers only what it offers, and neither can be read out of
//!   the other's evidence.** The Astro shape answers `GET
//!   https://www.zaobao.com/news/china` (~156 KB) with every card under one
//!   hook, `data-testid="article-list"`. The list's
//!   own load-more posts to `zbapi.zbstatic5.com/more/sitemap/8`, which answers
//!   `204` to every unsigned request tried on that host, because the client
//!   signs each call with a key derived from the site's own bundle. So markup is
//!   the strongest thing available there, and `data-testid` is a hook the
//!   publisher added to be selected by rather than a class name that restyles
//!   with the design — the judgement `caixin` and `dxy` make in the opposite
//!   direction, because there a payload was available. The legacy shape carries
//!   no article markup at all: its articles exist only as the argument of one
//!   `enqueue("…")` call inside `[id="S:0"]`, an index map the replaced route
//!   walked in production. A collection reads the list when the page has one
//!   and the payload when it does not.
//! * **The address states the day; the label states at most a clock time.** Each
//!   card links `/news/china/storyYYYYMMDD-<id>` and labels itself `18:11`,
//!   `28分钟前`, or `12月4日` — the only three forms in a survey of 108 cards
//!   across the four nav sections (74 clock, 11 age, 23 day). The address date
//!   agrees with the label every time it can be checked (23 of 23 day labels,
//!   74 of 74 clock labels), and the article page's own `datePublished`
//!   (`2026-12-07T18:11:37+08:00`) confirms the clock is UTC+8. So the date is
//!   never reconstructed from a wall clock and never compared with the
//!   collection's clock — the guard that dated `caixin`'s entries a year early
//!   has nothing to guard against here.
//! * **What an entry can carry is whatever the shape stated.** The Astro card
//!   is a title, a time, and an optional image; the payload states a summary
//!   for every captured article, a timestamp to the second, and a thumbnail.
//!   Reading more would cost one request per article — 27 partly paywalled
//!   pages, ~5.8 MB — for what the page already says, so a collection reads
//!   the page and nothing else, and a body is never fetched: with no summary
//!   stated, the row shows title and cover and the reading pane leads with the
//!   cover.

use super::{Collecting, Source};
use crate::fetch::{self, EntryParts, FetchError, ParsedEntry, ParsedFeed};
use chrono::{FixedOffset, NaiveDate, NaiveTime, TimeZone};
use scraper::{ElementRef, Html, Selector};
use url::Url;

/// The list this source offers, named after the site's own section path.
const PATHS: &[&str] = &["china"];

/// Where the list is fetched from. `www.zaobao.com.sg` is the address both
/// captured shapes came from: it answers the legacy payload directly, with no
/// redirect, and 302s to the canonical host for the Astro list — a redirect
/// `fetch::fetch_bytes` follows — so one request reaches whichever shape this
/// egress is given. The legacy shape has never been observed on the canonical
/// host alone, which is why the fetch does not start there.
const LIST: &str = "https://www.zaobao.com.sg/news/china";

/// The list's address as the publisher declares it canonical: the host every
/// article page's `<link rel="canonical">` names and the Astro list's own
/// declaration. This, not [`LIST`], is what `site_url` states, so changing the
/// fetch address changed no stored identity.
const SITE: &str = "https://www.zaobao.com/news/china";

/// The host a card's relative `href` resolves against, which is the host the
/// publisher declares canonical — not the `.com.sg` one the replaced feed
/// stored, which redirects here.
const ORIGIN: &str = "https://www.zaobao.com";

/// What the channel calls itself. The string the subscription being replaced
/// already carries, so the sidebar does not rename itself for no reason.
const TITLE: &str = "联合早报 - 中国新闻";

/// The offset the publisher states its own times in: every article page's
/// `datePublished` carries `+08:00`, and Singapore does not observe daylight
/// saving, so this never moves.
const PUBLISHER_OFFSET_SECONDS: i32 = 8 * 60 * 60;

/// The hook the list sits under. A `data-testid`, which exists to be selected
/// by; a redesign that drops it fails the collection visibly rather than
/// silently collecting nothing.
const LIST_HOOK: &str = "[data-testid=\"article-list\"]";

pub struct Lianhezaobao;

impl Source for Lianhezaobao {
    fn name(&self) -> &'static str {
        "lianhezaobao"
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

/// One card as the list carries it.
///
/// Every field is optional because the card is markup: a card without an image
/// is a card the publisher renders (9 of 27 on the captured page), and a card
/// without a label is a card whose time did not fit the form. Only the address
/// is load-bearing — an entry without one has no identity and is dropped.
#[derive(Debug, Default, Clone)]
struct Card {
    /// The card's own address as written, relative to the site.
    href: Option<String>,
    title: Option<String>,
    /// The card's cover, when the card has one.
    image: Option<String>,
    /// The card's time label, in whichever of the three forms it states.
    label: Option<String>,
}

/// The list one collection reads.
///
/// Split out from the collection so a wrong address is catchable without the
/// network: a URL that answers `404` for every subscription looks exactly like
/// a source that stopped working.
fn list_url() -> &'static str {
    LIST
}

async fn collect() -> Result<ParsedFeed, FetchError> {
    let (bytes, _final_url) = fetch::fetch_bytes(list_url()).await?;
    from_bytes(&bytes)
}

/// The collection these bytes describe.
///
/// Split from [`collect`] so every test here runs without the network. The
/// outcomes stay distinct all the way out: bytes that are not a page; a page
/// carrying neither of the publisher's two shapes, which fails naming both;
/// and a shape carrying no items, which is a collection that found nothing.
fn from_bytes(bytes: &[u8]) -> Result<ParsedFeed, FetchError> {
    let html = std::str::from_utf8(bytes).map_err(|error| {
        FetchError::plain(format!(
            "lianhezaobao answered bytes that are not a page: {error}"
        ))
    })?;
    // The list first: it is one selector, and in both captures the two shapes
    // are exclusive, so the order is only a tiebreaker that cannot fire. A page
    // with neither shape — a refusal, a redesign, a challenge page — fails
    // naming both, because with two shapes "what came back" has two answers.
    if let Ok(cards) = parse_list(html) {
        return Ok(feed(cards));
    }
    match parse_payload(html) {
        Ok(articles) => Ok(payload_feed(&articles)),
        Err(why) => Err(FetchError::plain(format!(
            "lianhezaobao answered a page with no article list and no S:0/enqueue payload: {why}"
        ))),
    }
}

/// The cards the page's list holds.
///
/// A page without the hook is not this shape — the caller then tries the
/// payload — and a hook with no cards in it is an empty collection, which is
/// a different thing the reader has to be able to tell apart.
fn parse_list(html: &str) -> Result<Vec<Card>, String> {
    let document = Html::parse_document(html);
    let list = Selector::parse(LIST_HOOK).expect("a static selector");
    let Some(container) = document.select(&list).next() else {
        return Err("lianhezaobao answered a page with no article list".to_string());
    };
    let article = Selector::parse("article").expect("static selector");
    Ok(container.select(&article).map(card).collect())
}

/// What one `<article>` of the list holds.
///
/// The picture and the headline are two anchors carrying the same `href` and
/// the same `title` when the card has an image, and one anchor when it does not
/// (measured: 19 of 27 cards have two, 8 have one), so the first anchor found
/// gives both the address and the title, and the headline's own text is the
/// fallback for a publisher that drops the attribute.
fn card(element: ElementRef<'_>) -> Card {
    let anchor = Selector::parse("a[href]").expect("static selector");
    let picture = Selector::parse("img").expect("static selector");
    let span = Selector::parse("span").expect("static selector");

    let anchors: Vec<_> = element.select(&anchor).collect();
    let href = anchors
        .first()
        .and_then(|anchor| anchor.value().attr("href"))
        .map(str::to_string);
    let title = anchors
        .iter()
        .find_map(|anchor| anchor.value().attr("title"))
        .map(str::to_string)
        .filter(|title| !title.trim().is_empty())
        .or_else(|| {
            anchors
                .iter()
                .map(|anchor| anchor.text().collect::<String>())
                .find(|text| !text.trim().is_empty())
        })
        .map(|title| title.trim().to_string());
    let image = element
        .select(&picture)
        .next()
        .and_then(|picture| picture.value().attr("src"))
        .map(str::to_string);
    // Exactly one span per card on every page measured: the time label. A card
    // that grows a second span would be read for its first, which is what the
    // publisher puts where the label is.
    let label = element
        .select(&span)
        .next()
        .map(|span| span.text().collect::<String>())
        .map(|label| label.trim().to_string())
        .filter(|label| !label.is_empty());

    Card {
        href,
        title,
        image,
        label,
    }
}

/// The entries these cards describe, in the order the list gives them.
///
/// The store orders by publication time regardless, so the list's own order is
/// not load-bearing; a card with no address contributes no entry, because an
/// entry without an identity cannot be marked read, starred, or de-duplicated
/// against its next appearance.
fn feed(cards: Vec<Card>) -> ParsedFeed {
    ParsedFeed {
        title: TITLE.to_string(),
        site_url: Some(SITE.to_string()),
        icon_url: None,
        entries: cards.iter().filter_map(entry).collect(),
    }
}

/// One entry, or `None` for a card with no address to be identified by.
fn entry(card: &Card) -> Option<ParsedEntry> {
    let href = card.href.as_deref().map(str::trim).filter(|href| !href.is_empty())?;
    let address = absolute(href)?;
    let published = published_at(card.label.as_deref().unwrap_or(""), &address);
    Some(fetch::finish_entry(EntryParts {
        guid: &address,
        title: card.title.as_deref(),
        link: Some(&address),
        // The list states no abstract, and the articles are not fetched, so
        // there is nothing to put here: the row shows title and cover, and the
        // reading pane leads with the cover.
        summary_html: "",
        body_html: "",
        fallback_html: "",
        published_at: published,
        declared_cover: card.image.clone(),
        bases: &[],
        author: None,
        author_avatar_url: None,
    }))
}

/// The card's address in the publisher's canonical form.
///
/// The href is relative (`/news/china/story…`) and the origin is the host the
/// article pages declare canonical, so the stored identity is the address the
/// publisher itself publishes rather than the host the list happened to be
/// served from.
fn absolute(href: &str) -> Option<String> {
    let origin = Url::parse(ORIGIN).ok()?;
    origin.join(href).ok().map(|url| url.to_string())
}

// ---------------------------------------------------------------------------
// The legacy shape: the framework's payload instead of the list.
//
// Everything below reads the page the replaced `my-rsshub` route reads — the
// argument of one `enqueue("…")` call inside `[id="S:0"]`, an index map into a
// flat array — ported from the route that demonstrably works in production
// against the very capture the tests use.

/// One article as the legacy payload carries it.
///
/// Only what a stored entry can use is read: the address (identity, link, and
/// the day), the title, the exact publication time, the summary, and the
/// cover. An object counts as an article only when it states both an `id` and
/// a `title`, the same test the replaced route applied; `id` itself is read
/// for that test and then dropped, and `category_label`, `item_type`,
/// `altText` and `thumbnail_caption` are publisher metadata no entry stores —
/// `item_type` among them because a video is still a china-channel article
/// with an address, and filtering on it would drop what the replaced feed
/// carried.
#[derive(Debug, Default, Clone)]
struct PayloadArticle {
    title: Option<String>,
    /// The article's address as the payload states it, relative to the site.
    href: Option<String>,
    /// The publication instant as epoch seconds, when the payload states one.
    timestamp: Option<i64>,
    summary: Option<String>,
    thumbnail: Option<String>,
}

/// The articles the legacy shape's page describes.
///
/// Split from [`from_bytes`] the way [`parse_list`] is: every step can be
/// tested against the capture without the network, and every failure names
/// which step could not read the page.
fn parse_payload(html: &str) -> Result<Vec<PayloadArticle>, String> {
    let data = enqueue_array(html)?;
    walk_articles(&data)
}

/// The array the legacy shape's `enqueue("…")` argument decodes to.
///
/// Three decodings, in the order the page applies them: the script element
/// under `[id="S:0"]` (the element the replaced route selected with
/// `$('[id="S:0"] script')`), the JavaScript string literal that follows
/// `enqueue("` (scanned here rather than regexed, because it holds escaped
/// quotes), and the JSON text that literal decodes to — which is itself an
/// array and is parsed as one.
fn enqueue_array(html: &str) -> Result<Vec<serde_json::Value>, String> {
    let document = Html::parse_document(html);
    let script = Selector::parse("[id=\"S:0\"] script").expect("a static selector");
    let text = document
        .select(&script)
        .next()
        .map(|script| script.text().collect::<String>())
        .ok_or_else(|| "no script under [id=\"S:0\"]".to_string())?;
    let literal =
        enqueue_literal(&text).ok_or_else(|| "no enqueue(\" in the S:0 script".to_string())?;
    let inner: String = serde_json::from_str(&literal)
        .map_err(|error| format!("the enqueue argument is not a JSON string: {error}"))?;
    let value: serde_json::Value = serde_json::from_str(&inner)
        .map_err(|error| format!("the enqueue argument is not JSON: {error}"))?;
    match value {
        serde_json::Value::Array(data) => Ok(data),
        other => {
            let kind = match other {
                serde_json::Value::Null => "null",
                serde_json::Value::Bool(_) => "a boolean",
                serde_json::Value::Number(_) => "a number",
                serde_json::Value::String(_) => "a string",
                serde_json::Value::Object(_) => "an object",
                _ => "a value",
            };
            Err(format!("the payload is {kind} rather than an array"))
        }
    }
}

/// The JSON string literal that follows `enqueue("`, escapes intact.
///
/// Scanned the way the replaced route scanned it: a backslash consumes itself
/// and whatever follows, so `\"` cannot end the literal and `\\` leaves the
/// quote after it to end it. The literal is returned with its quotes so
/// `serde_json` can decode it exactly as the route's `JSON.parse` did.
fn enqueue_literal(script: &str) -> Option<String> {
    const PREFIX: &str = "enqueue(\"";
    let rest = &script[script.find(PREFIX)? + PREFIX.len()..];
    let mut literal = String::from('"');
    let mut chars = rest.chars();
    while let Some(character) = chars.next() {
        match character {
            '\\' => {
                literal.push(character);
                literal.push(chars.next()?);
            }
            '"' => {
                literal.push(character);
                return Some(literal);
            }
            _ => literal.push(character),
        }
    }
    None
}

/// The articles the payload's index map points at.
///
/// The payload is one flat array of strings, numbers, objects and lists: a
/// string at `"articles"` is followed by the list of indices of that string's
/// article objects, and each such object maps key names — written `_N`, so its
/// key's *name* is the string at index `N` — to indices of that name's value.
/// An object that yields both an `id` and a `title` is an article; anything
/// that breaks the map is a named failure rather than a silently shorter
/// collection, because a walk that quietly stopped would look like a page
/// with fewer articles.
fn walk_articles(data: &[serde_json::Value]) -> Result<Vec<PayloadArticle>, String> {
    use serde_json::Value;

    let references = data
        .iter()
        .position(|value| value == &Value::String("articles".to_string()))
        .and_then(|position| data.get(position + 1))
        .and_then(Value::as_array)
        .ok_or_else(|| "the payload names no articles".to_string())?;

    let mut articles = Vec::new();
    for reference in references {
        let index = reference
            .as_u64()
            .ok_or_else(|| "an article reference is not an index".to_string())? as usize;
        let Value::Object(fields) = data
            .get(index)
            .ok_or_else(|| "an article reference is out of range".to_string())?
        else {
            continue;
        };
        let (mut article, mut id) = (PayloadArticle::default(), false);
        for (key, value) in fields {
            let Some(name) = key
                .strip_prefix('_')
                .and_then(|index| index.parse::<usize>().ok())
                .and_then(|index| data.get(index))
                .and_then(Value::as_str)
            else {
                continue;
            };
            let Some(stated) = value
                .as_u64()
                .and_then(|index| data.get(index as usize))
            else {
                continue;
            };
            match name {
                "id" => id = stated.as_str().is_some_and(|id| !id.is_empty()),
                "title" => article.title = stated.as_str().map(str::to_string),
                "href" => article.href = stated.as_str().map(str::to_string),
                "timestamp" => article.timestamp = stated.as_i64(),
                "summary" => article.summary = stated.as_str().map(str::to_string),
                "thumbnail" => article.thumbnail = stated.as_str().map(str::to_string),
                _ => {}
            }
        }
        if id && article.title.is_some() {
            articles.push(article);
        }
    }
    Ok(articles)
}

/// The entries these payload articles describe.
fn payload_feed(articles: &[PayloadArticle]) -> ParsedFeed {
    ParsedFeed {
        title: TITLE.to_string(),
        site_url: Some(SITE.to_string()),
        icon_url: None,
        entries: articles.iter().filter_map(payload_entry).collect(),
    }
}

/// One entry, or `None` for an article with no address or no title to show.
///
/// The address goes through the same [`absolute`] rule as a card's href, which
/// is what makes the same article the same stored entry across the two shapes:
/// both shapes state the address relative to the site, and both resolve to the
/// publisher's canonical host. The timestamp is stored as the instant it
/// states — to the second, where a card's clock label states only the minute —
/// and the summary and thumbnail are stored when stated and absent when not.
fn payload_entry(article: &PayloadArticle) -> Option<ParsedEntry> {
    let title = article
        .title
        .as_deref()
        .map(str::trim)
        .filter(|title| !title.is_empty())?;
    let href = article
        .href
        .as_deref()
        .map(str::trim)
        .filter(|href| !href.is_empty())?;
    let address = absolute(href)?;
    let published = article
        .timestamp
        .and_then(|timestamp| chrono::DateTime::from_timestamp(timestamp, 0))
        .map(|instant| instant.to_rfc3339());
    Some(fetch::finish_entry(EntryParts {
        guid: &address,
        title: Some(title),
        link: Some(&address),
        summary_html: article.summary.as_deref().unwrap_or(""),
        body_html: "",
        fallback_html: "",
        published_at: published,
        declared_cover: article.thumbnail.clone(),
        bases: &[],
        author: None,
        author_avatar_url: None,
    }))
}

/// The publication time these two statements describe, when they describe one.
///
/// The label never states a date and the address never states a clock time, so
/// each supplies what only it can:
///
/// * `18:11` → the address's day at that clock time, as `+08:00`;
/// * `12月4日` → the address's day at `00:00`, so an article days old cannot be
///   ordered above today's;
/// * an age (`28分钟前`), an absent label, or anything unrecognised → no time at
///   all, and the store dates the entry by when it was first collected. An
///   age-labelled card is by construction the newest card on the page, so
///   arrival is within one refresh interval of the truth.
///
/// The address's day is the day in every branch, which is why nothing here asks
/// what time it is: there is no constructed date to compare with the
/// collection's clock, and so no guard that could subtract a year.
fn published_at(label: &str, address: &str) -> Option<String> {
    let day = address_date(address)?;
    let offset = FixedOffset::east_opt(PUBLISHER_OFFSET_SECONDS)?;
    let clock = match clock(label) {
        Some(clock) => clock,
        // A day-labelled card states no clock time, and the store must not
        // date it by arrival: it is days old, and arrival would order it
        // above everything published today.
        None if day_label(label) => NaiveTime::from_hms_opt(0, 0, 0)?,
        None => return None,
    };
    let instant = offset.from_local_datetime(&day.and_time(clock)).single()?;
    Some(instant.with_timezone(&chrono::Utc).to_rfc3339())
}

/// The day the address states: `story20261207-10118391` → `2026-12-07`.
///
/// The publisher's own article pages carry that date as their `datePublished`,
/// and it agrees with the card's label on every card where the label states a
/// day (23 of 23 measured), so this is the one place a date comes from. An
/// address without one yields no time rather than a date invented from the
/// label — a `12月4日` with no year is not a date.
fn address_date(address: &str) -> Option<NaiveDate> {
    let digits: String = address.split("story").nth(1)?.chars().take(8).collect();
    if digits.len() != 8 || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    NaiveDate::parse_from_str(&digits, "%Y%m%d").ok()
}

/// The clock time an `HH:MM` (or `HH:MM:SS`) label states, when it states one.
///
/// Anything else — an age, a day, a label in a form never seen — is not a clock
/// time, and is answered with `None` rather than guessed at.
fn clock(label: &str) -> Option<NaiveTime> {
    let parts: Vec<_> = label.trim().split(':').map(str::trim).collect();
    if !(2..=3).contains(&parts.len()) {
        return None;
    }
    if parts[0].is_empty() || parts[0].len() > 2 || parts[1].len() != 2 {
        return None;
    }
    if parts.len() == 3 && parts[2].is_empty() {
        return None;
    }
    if !parts.iter().all(|part| part.bytes().all(|byte| byte.is_ascii_digit())) {
        return None;
    }
    let hour = parts[0].parse().ok()?;
    let minute = parts[1].parse().ok()?;
    let second = match parts.len() {
        3 => parts[2].parse().ok()?,
        _ => 0,
    };
    NaiveTime::from_hms_opt(hour, minute, second)
}

/// Whether the label states a calendar day (`12月4日`) rather than a clock time
/// or an age.
///
/// The label's own month and day are read only to recognise the form: the date
/// itself comes from the address, so a label disagreeing with it cannot move an
/// entry to a day the publisher did not publish it on.
fn day_label(label: &str) -> bool {
    let Some(rest) = label.trim().strip_suffix('日') else {
        return false;
    };
    let Some((month, day)) = rest.split_once('月') else {
        return false;
    };
    !month.is_empty() && month.bytes().all(|byte| byte.is_ascii_digit())
        && !day.is_empty()
        && day.bytes().all(|byte| byte.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The captured page, trimmed to the list: 27 cards, 19 with an image and 8
    /// without, one labelled with an age and the rest with a clock time.
    const PAGE: &str = include_str!("../../testdata/lianhezaobao-china.html");

    /// The legacy shape's capture: the payload div and its script, trimmed from
    /// the page saved on the other access IP.
    const LEGACY: &str = include_str!("../../testdata/lianhezaobao-china-legacy.html");

    /// A card in the publisher's own shape whose label states a day. The china
    /// list reaches back only as far as the previous night, so a capture of it
    /// never holds this form; the markup is the captured card's, with the
    /// address and label of a card measured on a lower-volume section.
    const DAY_CARD: &str = r#"<article class="px-5 w-full 2xl:w-[324px] group xl:w-[305px] lg:w-[211px] relative"><div class="py-4 h-full lg:border-none border-b border-grey-150 group-last:border-none flex lg:flex-col gap-2 lg:gap-4"><a class="relative block article-link article-graphic-image order-2 lg:order-1 lg:w-full" title="三天前的报道" href="/news/china/story20261204-10106095" data-rd=""><div class="relative aspect-picture overflow-hidden rounded"><img src="https://dss0.zbstatic5.com/image/zaobao/deadbeef" alt="" loading="lazy"/></div></a><div class="flex flex-col order-1 lg:order-2 flex-1 gap-1"><a class="group article-link" title="三天前的报道" href="/news/china/story20261204-10106095" data-rd=""><div class="flex-1">三天前的报道</div></a><div class="text-xs text-grey-400"><span>12月4日</span></div></div></div></article>"#;

    /// A card with a title and a label but no address.
    const ADDRESSLESS_CARD: &str = r#"<article><div><a class="group article-link" title="没有地址的报道"><div>没有地址的报道</div></a><div><span>18:11</span></div></div></article>"#;

    /// The list around one card, so a single card can be parsed on its own.
    fn list_of(cards: &str) -> String {
        format!("<div data-testid=\"article-list\">{cards}</div>")
    }

    fn first_page_card() -> Card {
        parse_list(PAGE).expect("the captured page carries the list")[0].clone()
    }

    #[test]
    fn a_claimed_url_resolves_to_its_source_and_canonical_form() {
        let resolved = crate::sources::resolve("timeline://lianhezaobao/china").unwrap();
        assert_eq!(resolved.source.name(), "lianhezaobao");
        assert_eq!(resolved.url, "timeline://lianhezaobao/china");
    }

    #[test]
    fn two_spellings_canonicalise_to_one_url() {
        let shouting = crate::sources::resolve("timeline://LIANHEZAOBAO/China").unwrap();
        let plain = crate::sources::resolve("timeline://lianhezaobao/china").unwrap();
        assert_eq!(shouting.url, plain.url);
    }

    #[test]
    fn an_unknown_path_names_the_path_it_offers() {
        let error = match crate::sources::resolve("timeline://lianhezaobao/world") {
            Ok(resolved) => panic!("world resolved to {}", resolved.url),
            Err(crate::sources::ResolveError::Rejected(message)) => message,
            Err(crate::sources::ResolveError::NotCustom) => panic!("not seen as a source"),
        };
        assert!(error.contains("no path"), "{error}");
        assert!(error.contains("china"), "{error}");
    }

    #[test]
    fn the_fetch_address_is_the_one_that_serves_both_shapes() {
        // The fetch address is the one both captured shapes came from: it
        // answers the payload directly and 302s to the canonical host for the
        // list. The published address — what site_url and entry identity use —
        // stays canonical, so the fetch address changed no stored identity.
        assert_eq!(list_url(), "https://www.zaobao.com.sg/news/china");
        assert_eq!(SITE, "https://www.zaobao.com/news/china");
    }

    #[test]
    fn the_list_yields_the_cards_it_holds() {
        let cards = parse_list(PAGE).expect("the captured page carries the list");
        assert_eq!(cards.len(), 27, "every card the capture held");
        let first = &cards[0];
        assert_eq!(
            first.href.as_deref(),
            Some("/news/china/story20261207-10119289"),
            "the newest article, first"
        );
        assert!(first.title.as_deref().is_some_and(|t| !t.is_empty()));
        assert_eq!(first.label.as_deref(), Some("19分钟前"));
        // The newest card is one of the 8 the publisher lists without a
        // picture; the cards that carry one are read for it.
        assert!(cards.iter().any(|card| card.image.is_some()));
    }

    #[test]
    fn a_card_without_an_image_maps_with_no_image() {
        let cards = parse_list(PAGE).expect("the captured page carries the list");
        let bare = cards
            .iter()
            .find(|card| card.image.is_none())
            .expect("the capture holds cards without an image");
        assert!(bare.href.is_some(), "and they are still articles");
        assert!(bare.label.is_some());
    }

    #[test]
    fn a_page_without_the_list_fails_naming_what_came_back() {
        let error = parse_list("<html><body><h1>404 Not Found</h1></body></html>")
            .err()
            .expect("a page with no list is not a collection");
        assert!(error.contains("no article list"), "{error}");
    }

    #[test]
    fn a_list_with_no_cards_is_an_empty_collection_not_a_failure() {
        let cards = parse_list("<div data-testid=\"article-list\"></div>")
            .expect("a list that carries no cards still read");
        assert!(cards.is_empty());
    }

    #[test]
    fn a_clock_label_is_publisher_local_time_on_the_address_day() {
        let stored = published_at("18:11", "https://www.zaobao.com/news/china/story20261207-10118391");
        assert_eq!(stored.as_deref(), Some("2026-12-07T10:11:00+00:00"));
    }

    #[test]
    fn a_day_label_dates_the_entry_to_the_start_of_the_publishers_day() {
        // Midnight in the publisher's own zone, which is the earliest instant
        // of 12月4日 there: `2026-12-04T00:00:00+08:00` written as the UTC
        // instant every other entry in the library is written as.
        let stored = published_at("12月4日", "https://www.zaobao.com/news/china/story20261204-10106095");
        assert_eq!(stored.as_deref(), Some("2026-12-03T16:00:00+00:00"));
    }

    #[test]
    fn an_age_label_carries_no_time() {
        for label in ["28分钟前", "1小时前", "19分钟前", "", "昨天"] {
            assert_eq!(
                published_at(label, "https://www.zaobao.com/news/china/story20261207-10118391"),
                None,
                "{label} states no clock time"
            );
        }
    }

    #[test]
    fn the_day_comes_from_the_address_and_never_from_a_clock_reading() {
        // An address three days before this test runs, with a clock label: a
        // function that consulted the current date would answer with today.
        let stored = published_at("18:11", "https://www.zaobao.com/news/china/story20261204-10106095");
        assert_eq!(stored.as_deref(), Some("2026-12-04T10:11:00+00:00"));
        // And the same inputs give one answer however often they are asked.
        assert_eq!(
            stored,
            published_at("18:11", "https://www.zaobao.com/news/china/story20261204-10106095")
        );
    }

    #[test]
    fn an_address_without_a_date_carries_no_time() {
        assert_eq!(
            published_at("18:11", "https://www.zaobao.com/news/china/latest"),
            None,
            "no date is invented from a clock time alone"
        );
        assert_eq!(
            published_at("12月4日", "https://www.zaobao.com/news/china/latest"),
            None,
            "and a day with no year is not a date"
        );
    }

    #[test]
    fn an_entry_carries_the_address_the_title_and_the_cover() {
        let cards = parse_list(PAGE).expect("the captured page carries the list");
        // The first card the publisher lists with a picture.
        let picture = cards
            .iter()
            .find(|card| card.image.is_some())
            .expect("the capture holds cards with an image");
        let entry = entry(picture).expect("the card has an address");
        assert_eq!(
            entry.guid,
            "https://www.zaobao.com/news/china/story20261207-10118391"
        );
        assert_eq!(entry.link.as_deref(), Some(entry.guid.as_str()));
        assert!(!entry.title.is_empty());
        assert_eq!(
            entry.image_url.as_deref(),
            Some("https://dss0.zbstatic5.com/image/zaobao/cbf18a42ac9d0c62a91b3afd1b7f42e7794a431e998d33bc7f018ce7982d095b"),
        );
        assert_eq!(entry.published_at.as_deref(), Some("2026-12-07T10:11:00+00:00"));
        assert!(entry.excerpt.is_empty(), "the list states no abstract");
        assert!(entry.content_html.is_empty(), "and no body");
    }

    #[test]
    fn a_card_without_an_image_is_collected_without_one() {
        let cards = parse_list(PAGE).expect("the captured page carries the list");
        let bare = cards
            .iter()
            .find(|card| card.image.is_none())
            .expect("the capture holds cards without an image");
        let entry = entry(bare).expect("and they are still collected");
        assert!(entry.image_url.is_none());
        assert!(entry.guid.contains("/news/china/story"));
    }

    #[test]
    fn a_card_whose_label_states_an_age_has_no_time_end_to_end() {
        let age = first_page_card();
        assert_eq!(age.label.as_deref(), Some("19分钟前"));
        let entry = entry(&age).expect("the card has an address");
        assert!(
            entry.published_at.is_none(),
            "an age is not read as a clock time"
        );
    }

    #[test]
    fn a_card_whose_label_states_a_day_is_dated_to_that_day_not_the_collection_day() {
        let cards = parse_list(&list_of(DAY_CARD)).expect("the list reads");
        let entry = entry(&cards[0]).expect("the card has an address");
        assert_eq!(entry.published_at.as_deref(), Some("2026-12-03T16:00:00+00:00"));
        assert_eq!(
            entry.guid,
            "https://www.zaobao.com/news/china/story20261204-10106095"
        );
    }

    #[test]
    fn a_card_without_an_address_is_dropped() {
        let list = list_of(&format!("{ADDRESSLESS_CARD}{}", first_card_markup()));
        let feed = feed(parse_list(&list).expect("the list reads"));
        assert_eq!(feed.entries.len(), 1, "only the card with an address");
        assert!(feed.entries[0].guid.contains("story"));
    }

    /// The captured page's first card, as markup, for a list built by hand.
    fn first_card_markup() -> String {
        let page = PAGE;
        let start = page.find("<article").expect("the capture holds cards");
        let end = page[start..].find("</article>").expect("…and closes them") + start;
        page[start..end + "</article>".len()].to_string()
    }

    #[test]
    fn the_channel_is_named_as_the_replaced_subscription_named_it() {
        let cards = parse_list(PAGE).expect("the captured page carries the list");
        let feed = feed(cards);
        assert_eq!(feed.title, "联合早报 - 中国新闻");
        assert_eq!(feed.site_url.as_deref(), Some("https://www.zaobao.com/news/china"));
    }

    #[test]
    fn a_page_without_the_list_fails_the_collection() {
        let error = from_bytes(b"<html><body><h1>404 Not Found</h1></body></html>")
            .err()
            .expect("a page with no list is not a collection");
        assert!(error.message.contains("no article list"), "{}", error.message);
        assert!(error.status.is_none(), "a page that arrived is not a refusal");
    }

    #[test]
    fn a_list_with_no_cards_is_a_successful_collection() {
        let feed = from_bytes(b"<div data-testid=\"article-list\"></div>")
            .expect("a list that carries no cards still reads");
        assert!(feed.entries.is_empty());
        assert_eq!(feed.title, "联合早报 - 中国新闻");
    }

    #[test]
    fn bytes_that_are_not_a_page_fail_naming_that() {
        let error = from_bytes(&[0xff, 0xfe, 0x00]).err().expect("not a page");
        assert!(error.message.contains("not a page"), "{}", error.message);
    }

    /// The payload's own article objects, read independently of the source's
    /// walk — `(href, item_type)` per article, as a cross-check that the walk
    /// keeps everything the payload lists.
    fn raw_payload_articles() -> Vec<(String, String)> {
        let data = enqueue_array(LEGACY).expect("the captured payload decodes");
        let position = data
            .iter()
            .position(|value| value == &serde_json::Value::String("articles".to_string()))
            .expect("the payload names its articles");
        let references = data[position + 1]
            .as_array()
            .expect("the payload lists its articles by index");
        references
            .iter()
            .map(|reference| {
                let fields = data[reference.as_u64().expect("an index") as usize]
                    .as_object()
                    .expect("an article object");
                let read = |name: &str| {
                    fields
                        .iter()
                        .find(|(key, _)| {
                            key.strip_prefix('_')
                                .and_then(|index| index.parse::<usize>().ok())
                                .and_then(|index| data.get(index))
                                .and_then(serde_json::Value::as_str)
                                == Some(name)
                        })
                        .and_then(|(_, value)| value.as_u64())
                        .and_then(|index| data.get(index as usize))
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or_default()
                        .to_string()
                };
                (read("href"), read("item_type"))
            })
            .collect()
    }

    #[test]
    fn the_legacy_payload_decodes_to_its_array() {
        let data = enqueue_array(LEGACY).expect("the captured payload decodes");
        assert_eq!(data.len(), 214, "every element the capture carried");
        let articles = walk_articles(&data).expect("the payload names its articles");
        assert_eq!(articles.len(), 24, "every article the payload lists");
        assert_eq!(
            articles[0].href.as_deref(),
            Some("/news/china/story20261212-10144278"),
            "the newest article, first"
        );
    }

    #[test]
    fn the_walk_keeps_every_article_the_payload_lists_including_videos() {
        let raw = raw_payload_articles();
        assert_eq!(raw.len(), 24);
        assert!(
            raw.iter().any(|(_, kind)| kind == "video"),
            "the capture carries video articles"
        );
        let walked = walk_articles(&enqueue_array(LEGACY).expect("decodes"))
            .expect("the payload names its articles");
        for (href, _) in &raw {
            assert!(
                walked
                    .iter()
                    .any(|article| article.href.as_deref() == Some(href.as_str())),
                "{href} was listed by the payload but not walked"
            );
        }
    }

    #[test]
    fn the_legacy_shape_is_collected_like_the_list() {
        let feed = from_bytes(LEGACY.as_bytes()).expect("the captured payload answers");
        assert_eq!(feed.entries.len(), 24);
        assert_eq!(feed.title, "联合早报 - 中国新闻");
        assert_eq!(
            feed.site_url.as_deref(),
            Some("https://www.zaobao.com/news/china"),
            "site_url is the published address, not the fetched one"
        );
    }

    #[test]
    fn the_captured_list_is_still_collected_as_the_list() {
        let feed = from_bytes(PAGE.as_bytes()).expect("the captured list answers");
        assert_eq!(feed.entries.len(), 27, "every card the capture held");
    }

    #[test]
    fn the_legacy_shape_yields_what_it_states() {
        let articles = walk_articles(&enqueue_array(LEGACY).expect("decodes"))
            .expect("the payload names its articles");
        let entry = payload_entry(&articles[0]).expect("the first article has an address");
        assert_eq!(
            entry.guid,
            "https://www.zaobao.com/news/china/story20261212-10144278"
        );
        assert_eq!(entry.link.as_deref(), Some(entry.guid.as_str()));
        assert_eq!(
            entry.published_at.as_deref(),
            Some("2026-12-12T07:04:37+00:00"),
            "the timestamp as the instant it states"
        );
        assert!(!entry.excerpt.is_empty(), "the payload states a summary");
        assert!(
            entry
                .image_url
                .as_deref()
                .is_some_and(|url| url.contains("cassette.sphdigital.com.sg")),
            "the payload's thumbnail host, which serves any Referer"
        );
    }

    #[test]
    fn the_same_article_from_either_shape_is_one_entry() {
        // The legacy payload's first article…
        let articles = walk_articles(&enqueue_array(LEGACY).expect("decodes"))
            .expect("the payload names its articles");
        let legacy = payload_entry(&articles[0]).expect("it has an address");
        // …and an Astro card for that same address, built from the captured
        // card's own markup with only the address changed.
        let markup =
            first_card_markup().replace("story20261207-10119289", "story20261212-10144278");
        let cards = parse_list(&list_of(&markup)).expect("the list reads");
        let card = entry(&cards[0]).expect("the card has an address");
        assert_eq!(
            legacy.guid, card.guid,
            "one address, one identity, whichever shape stated it"
        );
        assert_eq!(legacy.guid, "https://www.zaobao.com/news/china/story20261212-10144278");
    }

    #[test]
    fn a_page_of_neither_shape_fails_naming_both() {
        let error = from_bytes(b"<html><body><h1>404 Not Found</h1></body></html>")
            .err()
            .expect("a page of neither shape is not a collection");
        assert!(error.message.contains("no article list"), "{}", error.message);
        assert!(error.message.contains("S:0/enqueue"), "{}", error.message);
        assert!(error.status.is_none(), "a page that arrived is not a refusal");
    }

    #[test]
    fn a_payload_that_cannot_be_read_is_a_named_failure() {
        // The marker is there, but its argument is not JSON text.
        let not_json =
            r#"<div hidden id="S:0"><script>window.x.enqueue("not json at all")</script></div>"#;
        let error = from_bytes(not_json.as_bytes()).err().expect("unreadable");
        assert!(error.message.contains("S:0/enqueue"), "{}", error.message);
        assert!(error.message.contains("not JSON"), "{}", error.message);
        // A readable array that names no articles: a failure, not an empty
        // collection — the distinction the replaced route collapsed into 502.
        let no_articles =
            r#"<div hidden id="S:0"><script>window.x.enqueue("[1,2,3]")</script></div>"#;
        let error = from_bytes(no_articles.as_bytes()).err().expect("unreadable");
        assert!(error.message.contains("names no articles"), "{}", error.message);
        assert!(error.status.is_none());
    }

    /// The live publisher, for an explicit run only: the default suite must not
    /// depend on someone else's server.
    #[tokio::test]
    #[ignore = "reaches the live publisher; run with --ignored"]
    async fn lianhezaobao_live() {
        let feed = collect().await.expect("the live list answers");
        assert!(!feed.entries.is_empty(), "the list carries items");
        assert_eq!(feed.title, "联合早报 - 中国新闻");
        assert!(
            feed.entries.iter().all(|entry| entry.guid.starts_with("https://www.zaobao.com/news/")),
            "every identity is an address on the canonical host"
        );
    }
}
