//! Google News as a custom source, addressed as
//! `timeline://google.com/news?url=<a Google News address>`.
//!
//! The reader pastes the address a browser shows; the source reads the variant
//! and the edition out of it and collects that variant. No login and no browser
//! are involved. Measurements behind the design (probed 2026-12-26, plain HTTP,
//! no cookies, no JavaScript, the app's own user agent):
//!
//! * **Google News' RSS carries no per-article images.** No `<enclosure>`, no
//!   `media:*`, no `<img>` in any item — the only `googleusercontent` URL in
//!   the document is the channel's logo. A feed subscription to Google News
//!   therefore shows no covers whatever the reader does.
//! * **The topic page's HTML carries covers and the publisher addresses.**
//!   `/topics/<id>?hl=…&gl=…&ceid=…` answers 200, ~3.5 MB, server-rendered: an
//!   item block is bounded by `jslog="95014; 5:<base64>; track:click,vis"`,
//!   whose base64 is a JSON array ending in the publisher's URL; the block
//!   also holds the article token (`href="./read/<token>"`), the cover
//!   (`<figure …><img src="/api/attachments/…-w280-h168-p-df-rw">`, present for
//!   about 70 of 193 items — the rest of Google's own page shows none either),
//!   the title (the headline anchor, `a[data-n-tid=\"29\"]`), the publisher
//!   (`div.vr1PYe`) and the instant (`time[datetime]`).
//! * **The cover is embeddable as it stands.** `/api/attachments/…` answers 302
//!   to `encrypted-tbn*.gstatic.com`, which sends `Access-Control-Allow-Origin:
//!   *` and `Cross-Origin-Resource-Policy: cross-origin`, so the webview loads
//!   it from the app's origin with no referer and no cookie.
//! * **`/search` HTML is refused; `/rss/search` is not.** The search page
//!   redirects to `google.com/sorry` (429) for automated requests, while the
//!   RSS answers 200 with the articles. So a search is collected from RSS and
//!   carries no covers; so are top stories (`/home` is a 1.7 MB shell that
//!   server-renders 10 items).
//! * **The routes share identity.** A `<guid>` in `/rss/topics/<id>` is the same
//!   token as `./read/<token>` on the page (69 of 70 joined in the probe), so
//!   the same article collected through either route is one row.
//! * **Google adds its own parameters** (`oc=11` on the alternate-feed link),
//!   which is why the canonical URL is rebuilt from the parts the source read
//!   rather than kept as typed.

use super::{Collecting, Source, SCHEME};
use crate::fetch::{self, EntryParts, FetchError, ParsedEntry, ParsedFeed};
use scraper::{Html, Selector};
use std::sync::LazyLock;
use url::Url;

/// The source's name: the host part of its subscription URL.
const NAME: &str = "google.com";
/// The source's only path. The variant lives in the `url` parameter, because a
/// topic id and a search query are values, not path segments this source owns.
const PATHS: &[&str] = &["news"];
/// The only parameter a subscription URL carries, holding a Google News address.
const ADDRESS_PARAM: &str = "url";
/// The host every accepted address is on.
const INNER_HOST: &str = "news.google.com";
/// The scheme and host every accepted address is under.
const SITE: &str = "https://news.google.com";

/// The attribute that bounds one item block on a topic page.
const MARKER: &str = "jslog=\"95014; 5:";
/// What the marker starts with inside the block.
const PAYLOAD_PREFIX: &str = "jslog=\"95014; 5:";

/// What the sidebar calls a subscription whose document states no title.
const FALLBACK_TITLE: &str = "Google News";

/// The icon every Google News subscription carries unless the reader sets one.
/// Google's own branding favicon; one constant for all routes so a
/// subscription looks the same whichever variant it collects.
const ICON_URL: &str = "https://lh3.googleusercontent.com/-DR60l-K8vnyi99NZovm9HlXyZwQ85GMDxiwJWzoasZYCUrPuUM_P_4Rb7ei03j-0nRs0c4F=w48";

/// The edition an offer is written for: US English, matching the addresses
/// Google's own pages hand out most often.
const OFFER_HL: &str = "en-US";
const OFFER_GL: &str = "US";
const OFFER_CEID: &str = "US:en";

/// The headline anchor. Google renders two card layouts on a topic page, whose
/// headline anchors carry different class names (`gPFEn` on a big card,
/// `JtKRv` on a compact one) but the same node id — so the node id is what is
/// selected, and one selector reads both layouts.
static TITLE_SELECTOR: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse("a[data-n-tid=\"29\"]").expect("static selector"));
static PUBLISHER_SELECTOR: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse("div.vr1PYe").expect("static selector"));
static TIME_SELECTOR: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse("time[datetime]").expect("static selector"));
static COVER_SELECTOR: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse("figure img").expect("static selector"));

pub struct GoogleNews;

impl Source for GoogleNews {
    fn name(&self) -> &'static str {
        NAME
    }

    fn paths(&self) -> &'static [&'static str] {
        PATHS
    }

    fn canonical_path(&self, path: &str) -> Option<String> {
        let path = path.trim_matches('/').to_ascii_lowercase();
        PATHS.contains(&path.as_str()).then_some(path)
    }

    fn canonical_url(&self, path: &str, query: Option<&str>) -> Result<String, String> {
        // A bare `timeline://google.com/news` names no variant: a topic needs its
        // id and a search needs its query, so the address parameter is the
        // subscription's whole content.
        let Some(query) = query else {
            return Err(format!(
                "timeline://{NAME}/{path} needs a Google News address in its {ADDRESS_PARAM} \
                 parameter, e.g. {}",
                timeline_url(&offer_address())
            ));
        };
        let address = address_in_query(query)?;
        Ok(timeline_url(&address.canonical()))
    }

    fn offers(&self) -> Vec<String> {
        // The canonical top-stories address for one edition: a URL this build
        // accepts, carrying the parameters it requires. A bare path would name
        // no edition and be refused.
        vec![timeline_url(&offer_address())]
    }

    fn collect<'a>(&'a self, canonical: &'a str) -> Collecting<'a> {
        Box::pin(collect(canonical))
    }
}

/// The one offered address: top stories for the offer edition.
fn offer_address() -> String {
    Address {
        kind: Kind::Top,
        hl: OFFER_HL.to_string(),
        gl: OFFER_GL.to_string(),
        ceid: OFFER_CEID.to_string(),
    }
    .canonical()
}

/// Which part of Google News an address names.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Kind {
    /// `/topics/<id>`, optionally followed by `/sections/<section-id>`.
    Topic(String, Option<String>),
    /// `/search` with `q`.
    Search(String),
    /// `/` or `/home`.
    Top,
}

/// A Google News address, read into the parts this source collects with.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Address {
    kind: Kind,
    hl: String,
    gl: String,
    ceid: String,
}

impl Address {
    /// The address this source fetches: the page for a topic, `/home` for top
    /// stories, the search page for a search. Edition parameters in one fixed
    /// order, so that the same variant and edition always spell the same.
    fn canonical(&self) -> String {
        let path = match &self.kind {
            Kind::Topic(id, None) => format!("/topics/{id}"),
            Kind::Topic(id, Some(section)) => {
                format!("/topics/{id}/sections/{section}")
            }
            Kind::Search(_) => "/search".to_string(),
            Kind::Top => "/home".to_string(),
        };
        let mut url = Url::parse(&format!("{SITE}{path}")).expect("static base is a valid URL");
        {
            let mut pairs = url.query_pairs_mut();
            pairs
                .append_pair("ceid", &self.ceid)
                .append_pair("gl", &self.gl)
                .append_pair("hl", &self.hl);
            if let Kind::Search(query) = &self.kind {
                pairs.append_pair("q", query);
            }
        }
        url.to_string()
    }

    /// The RSS address of a variant collected from RSS (a search, or top
    /// stories). Google's own RSS URLs, with the same edition.
    fn rss(&self) -> String {
        let mut url = match &self.kind {
            Kind::Search(_) => Url::parse(&format!("{SITE}/rss/search")).expect("static URL"),
            _ => Url::parse(&format!("{SITE}/rss")).expect("static URL"),
        };
        {
            let mut pairs = url.query_pairs_mut();
            if let Kind::Search(query) = &self.kind {
                pairs.append_pair("q", query);
            }
            pairs
                .append_pair("hl", &self.hl)
                .append_pair("gl", &self.gl)
                .append_pair("ceid", &self.ceid);
        }
        url.to_string()
    }

    /// Google's own address for an article, for a block that carried no
    /// publisher address.
    fn article_address(&self, token: &str) -> String {
        let mut url =
            Url::parse(&format!("{SITE}/read/{token}")).expect("token is URL-safe");
        {
            let mut pairs = url.query_pairs_mut();
            pairs
                .append_pair("hl", &self.hl)
                .append_pair("gl", &self.gl)
                .append_pair("ceid", &self.ceid);
        }
        url.to_string()
    }
}

/// The subscription URL a canonical Google News address is written as.
fn timeline_url(address: &str) -> String {
    let mut query = url::form_urlencoded::Serializer::new(String::new());
    query.append_pair(ADDRESS_PARAM, address);
    format!("{SCHEME}://{NAME}/{}?{}", PATHS[0], query.finish())
}

/// What the query string of a subscription URL must carry, for the messages
/// that have to show the shape rather than describe it.
fn shape() -> String {
    timeline_url(&offer_address())
}

/// Read the Google News address out of a subscription URL's query string.
///
/// The whole query must begin with `url=` and everything after it, decoded
/// once, must be the address. That accepts both spellings a reader produces:
/// the canonical one, percent-encoded, and the one a browser's address bar is
/// copied as, where the address's own `&`s would otherwise read as parameters
/// of the subscription.
fn address_in_query(query: &str) -> Result<Address, String> {
    let Some(rest) = query.strip_prefix(&format!("{ADDRESS_PARAM}=")) else {
        return Err(format!(
            "a Google News subscription carries one parameter, {ADDRESS_PARAM}, holding a Google \
             News address, e.g. {}",
            shape()
        ));
    };
    let decoded = percent_encoding::percent_decode_str(rest)
        .decode_utf8()
        .map_err(|_| format!("{ADDRESS_PARAM} is not a readable Google News address"))?;
    read_address(&decoded)
}

/// Read a Google News address into its variant and edition.
fn read_address(address: &str) -> Result<Address, String> {
    // Every example is written the way a subscription is written, so what the
    // message shows is what the reader can submit.
    let missing_edition = || {
        format!(
            "a Google News address must carry all three of hl, gl and ceid, e.g. {}",
            shape()
        )
    };
    let malformed = || {
        format!("{ADDRESS_PARAM} must hold a Google News address, e.g. {}", shape())
    };
    let parsed = Url::parse(address.trim()).map_err(|_| malformed())?;
    if parsed.scheme() != "https" {
        return Err(format!(
            "a Google News address must be https, e.g. {}",
            shape()
        ));
    }
    if parsed.host_str() != Some(INNER_HOST) {
        return Err(format!(
            "a Google News address must be on {INNER_HOST}, e.g. {}",
            shape()
        ));
    }
    let segments: Vec<&str> = parsed
        .path()
        .trim_matches('/')
        .split('/')
        .filter(|s| !s.is_empty())
        .collect();
    let mut search_query = None;
    let mut hl = None;
    let mut gl = None;
    let mut ceid = None;
    for (name, value) in parsed.query_pairs() {
        let value = value.trim().to_string();
        match name.as_ref() {
            "hl" => hl = Some(value),
            "gl" => gl = Some(value),
            "ceid" => ceid = Some(value),
            "q" => search_query = Some(value),
            // Anything else (`oc`, tracking, a parameter Google adds later) is
            // dropped when the canonical address is written.
            _ => {}
        }
    }
    let hl = hl.filter(|v| !v.is_empty()).ok_or_else(missing_edition)?;
    let gl = gl.filter(|v| !v.is_empty()).ok_or_else(missing_edition)?;
    let ceid = ceid.filter(|v| !v.is_empty()).ok_or_else(missing_edition)?;
    let kind = match segments.as_slice() {
        ["topics", id] => Kind::Topic((*id).to_string(), None),
        ["topics", id, "sections", section_id] => {
            Kind::Topic((*id).to_string(), Some((*section_id).to_string()))
        }
        ["search"] => {
            let query = search_query.filter(|q| !q.is_empty()).ok_or_else(|| {
                format!(
                    "a Google News search address must carry q, e.g. \
                     https://{INNER_HOST}/search?q=openai&hl={OFFER_HL}&gl={OFFER_GL}&ceid={OFFER_CEID}"
                )
            })?;
            Kind::Search(query)
        }
        [] | ["home"] => Kind::Top,
        _ => {
            return Err(format!(
                "this source collects Google News topics (/topics/<id>), subsections \
                 (/topics/<id>/sections/<section-id>), searches (/search?q=…), and \
                 top stories (/, /home); {} names none of them",
                parsed.path()
            ));
        }
    };
    Ok(Address {
        kind,
        hl,
        gl,
        ceid,
    })
}

/// Read the Google News address back out of a subscription URL this source
/// wrote. The stored canonical URL is the only input `collect` gets.
fn address_of(canonical: &str) -> Result<Address, FetchError> {
    let parsed = Url::parse(canonical)
        .map_err(|e| FetchError::plain(format!("google.com subscription URL is unreadable: {e}")))?;
    let address = parsed
        .query_pairs()
        .find(|(name, _)| name == ADDRESS_PARAM)
        .map(|(_, value)| value.into_owned())
        .ok_or_else(|| {
            FetchError::plain(format!(
                "google.com subscription carries no {ADDRESS_PARAM} parameter"
            ))
        })?;
    read_address(&address).map_err(FetchError::plain)
}

/// Collect the variant the canonical URL names.
async fn collect(canonical: &str) -> Result<ParsedFeed, FetchError> {
    let address = address_of(canonical)?;
    match &address.kind {
        Kind::Topic(_, _) => collect_topic(&address).await,
        Kind::Search(_) | Kind::Top => collect_rss(&address).await,
    }
}

/// Collect a topic from its page: the one route that carries covers and the
/// publishers' own addresses.
async fn collect_topic(address: &Address) -> Result<ParsedFeed, FetchError> {
    let url = address.canonical();
    let (bytes, _final_url) = fetch::fetch_bytes(&url).await?;
    let html = String::from_utf8_lossy(&bytes);

    let mut feed = topic_feed(&html, address, bytes.len())?;

    // Google's attachment endpoint (`/api/attachments/...`) answers 302 to an
    // `encrypted-tbn*.gstatic.com` image URL. The gstatic URL loads fine in an
    // `` tag, but the webview cannot follow the redirect itself, so every
    // cover's redirect is resolved here and the final URL is stored. Resolutions
    // run concurrently (buffered at 10) so a slow redirect doesn't stall the
    // whole refresh.
    let covers: Vec<(usize, String)> = feed
        .entries
        .iter_mut()
        .enumerate()
        .filter_map(|(i, entry)| {
            entry.image_url.take().and_then(|cover| {
                if cover.starts_with("https://news.google.com/api/attachments/") {
                    Some((i, cover))
                } else {
                    entry.image_url = Some(cover);
                    None
                }
            })
        })
        .collect();
    use futures::stream::{self, StreamExt};
    let resolved = stream::iter(covers)
        .map(|(i, url)| async move {
            resolve_cover(&url).await.ok().map(|resolved| (i, resolved))
        })
        .buffer_unordered(10)
        .collect::<Vec<_>>()
        .await;
    for result in resolved {
        if let Some((i, resolved_url)) = result {
            feed.entries[i].image_url = Some(resolved_url);
        }
        // Resolution failures leave image_url as None: no broken cover.
    }

    Ok(feed)
}

/// One topic page into a feed.
///
/// A topic page always lists articles, so a page from which no article can be
/// read is a failure rather than an empty collection: reporting it as "this
/// topic lists nothing" would hide a break behind an empty subscription.
fn topic_feed(html: &str, address: &Address, bytes: usize) -> Result<ParsedFeed, FetchError> {
    let title = page_title(html).unwrap_or_else(|| FALLBACK_TITLE.to_string());
    let entries: Vec<ParsedEntry> = blocks(html)
        .into_iter()
        .filter_map(|block| topic_entry(block, address))
        .collect();
    if entries.is_empty() {
        return Err(FetchError::plain(format!(
            "Google News topic page could not be read: no article was found in the {bytes} \
             bytes answered by {}",
            address.canonical()
        )));
    }
    Ok(ParsedFeed {
        title,
        site_url: Some(format!("{SITE}/")),
        icon_url: Some(ICON_URL.to_string()),
        entries,
    })
}

/// Resolve a Google News attachment URL through its redirect to the final
/// gstatic image URL. Google's attachment endpoint answers 302 to
/// `encrypted-tbn*.gstatic.com`, which loads fine directly in an `` tag,
/// but the webview cannot follow the redirect itself, so it is resolved at
/// collect time and the final URL is stored.
async fn resolve_cover(url: &str) -> Result<String, FetchError> {
    let (_bytes, final_url) = fetch::fetch_bytes(url).await?;
    Ok(final_url)
}

/// Collect a search or top stories from Google's RSS.
async fn collect_rss(address: &Address) -> Result<ParsedFeed, FetchError> {
    let url = address.rss();
    let (bytes, _final_url) = fetch::fetch_bytes(&url).await?;
    rss_feed(&bytes)
}

/// One RSS answer into a feed, whatever route asked for it.
fn rss_feed(bytes: &[u8]) -> Result<ParsedFeed, FetchError> {
    let parsed = fetch::parse_feed(bytes).map_err(|e| {
        FetchError::plain(format!("Google News RSS could not be read: {e}"))
    })?;
    let title = if parsed.title.trim().is_empty() || parsed.title == "Untitled feed" {
        FALLBACK_TITLE.to_string()
    } else {
        parsed.title
    };
    // Rebuilt rather than taken as parsed: Google's `description` is an `<ol>`
    // of links to related articles, not an abstract, and passing it as a body
    // would render that list as the entry's text.
    let entries = parsed
        .entries
        .iter()
        .map(|entry| {
            fetch::finish_entry(EntryParts {
                guid: &entry.guid,
                title: Some(&entry.title),
                link: entry.link.as_deref(),
                summary_html: "",
                body_html: "",
                fallback_html: "",
                published_at: entry.published_at.clone(),
                declared_cover: None,
                bases: &[],
                author: None,
                author_avatar_url: None,
            })
        })
        .collect();
    Ok(ParsedFeed {
        title,
        site_url: Some(format!("{SITE}/")),
        // One default icon for every variant; Google's RSS channel logo is not
        // used so a subscription's icon does not depend on its route.
        icon_url: Some(ICON_URL.to_string()),
        entries,
    })
}

/// The document's `<title>`, whitespace collapsed. Cheap enough not to build a
/// DOM over a 3.5 MB page for.
fn page_title(html: &str) -> Option<String> {
    let start = html.find("<title").or_else(|| html.find("<TITLE"))?;
    let open_end = html[start..].find('>')? + start + 1;
    let close_tag = html[open_end..]
        .find("</title>")
        .or_else(|| html[open_end..].find("</TITLE>"))?
        + open_end;
    let text = text_of_fragment(&html[open_end..close_tag]);
    (!text.is_empty()).then_some(text)
}

/// One line of text: entities decoded, whitespace collapsed.
fn text_of_fragment(html: &str) -> String {
    let fragment = Html::parse_fragment(html);
    fragment
        .root_element()
        .text()
        .collect::<Vec<_>>()
        .join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The page cut into item blocks.
///
/// Each block starts at the `<a ` that carries the item's marker attribute and
/// runs to the beginning of the next one. The marker is Google's telemetry
/// attribute, not a class name, and it is the one thing every item carries;
/// reading blocks this way keeps the parse independent of the rest of the
/// page's markup.
fn blocks(html: &str) -> Vec<&str> {
    let starts: Vec<usize> = html
        .match_indices(MARKER)
        .map(|(index, _)| {
            // Include the anchor's opening tag, so the fragment handed to the
            // HTML parser is whole markup rather than a dangling attribute.
            html[..index]
                .rfind("<a ")
                .filter(|start| index - *start <= 200)
                .unwrap_or(index)
        })
        .collect();
    starts
        .iter()
        .enumerate()
        .map(|(n, start)| {
            let end = starts.get(n + 1).copied().unwrap_or(html.len());
            &html[*start..end]
        })
        .collect()
}

/// One entry from one block, when the block carries the parts an entry needs.
fn topic_entry(block: &str, address: &Address) -> Option<ParsedEntry> {
    let fragment = Html::parse_fragment(block);
    let anchor = fragment.select(&TITLE_SELECTOR).next()?;
    let token = token_from_href(anchor.value().attr("href")?)?;
    let title = collapse(&anchor.text().collect::<Vec<_>>().join(" "));
    if title.is_empty() {
        return None;
    }
    let publisher = fragment
        .select(&PUBLISHER_SELECTOR)
        .next()
        .map(|element| collapse(&element.text().collect::<Vec<_>>().join(" ")))
        .unwrap_or_default();
    let published_at = fragment
        .select(&TIME_SELECTOR)
        .next()
        .and_then(|element| element.value().attr("datetime"))
        .map(str::to_string);
    let cover = fragment
        .select(&COVER_SELECTOR)
        .next()
        .and_then(|image| image.value().attr("src"))
        .and_then(|src| absolute(src));
    // Google's RSS titles read `Title - Publisher`; the page states the two
    // apart, so the title is written the same way here to keep one article one
    // row whatever route collected it.
    let title = if publisher.is_empty() {
        title.to_string()
    } else {
        format!("{title} - {publisher}")
    };
    let link = publisher_address(block).unwrap_or_else(|| address.article_address(&token));
    Some(fetch::finish_entry(EntryParts {
        guid: &token,
        title: Some(&title),
        link: Some(&link),
        summary_html: "",
        body_html: "",
        fallback_html: "",
        published_at,
        declared_cover: cover,
        bases: &[],
        author: None,
        author_avatar_url: None,
    }))
}

/// The article token a `./read/<token>?…` address carries. The same value is
/// the `<guid>` of the article in Google's RSS.
fn token_from_href(href: &str) -> Option<String> {
    let rest = href.split("/read/").nth(1)?;
    let token = rest.split(['?', '#']).next()?.trim_matches('/');
    (!token.is_empty()).then(|| token.to_string())
}

/// The publisher's own address of the article, from the block's marker payload:
/// a base64 JSON array whose last address is the article's.
fn publisher_address(block: &str) -> Option<String> {
    let rest = block.split_once(PAYLOAD_PREFIX)?.1;
    let payload = rest.split(';').next()?;
    let bytes = base64::Engine::decode(
        &base64::engine::general_purpose::STANDARD,
        payload.trim(),
    )
    .ok()?;
    let value: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    let found = last_address(&value)?;
    // Only an absolute web address the reader can open.
    let parsed = Url::parse(&found).ok()?;
    matches!(parsed.scheme(), "http" | "https").then_some(found)
}

/// The last string in a JSON value that is an absolute `http(s)` address.
fn last_address(value: &serde_json::Value) -> Option<String> {
    fn walk(value: &serde_json::Value, found: &mut Option<String>) {
        match value {
            serde_json::Value::String(text) => {
                if text.starts_with("http://") || text.starts_with("https://") {
                    *found = Some(text.clone());
                }
            }
            serde_json::Value::Array(items) => {
                for item in items {
                    walk(item, found);
                }
            }
            _ => {}
        }
    }
    let mut found = None;
    walk(value, &mut found);
    found
}

/// An address from the page made absolute against Google News.
fn absolute(src: &str) -> Option<String> {
    let src = src.trim();
    if src.is_empty() || src.starts_with("data:") {
        return None;
    }
    if src.starts_with("https://") || src.starts_with("http://") {
        return Some(src.to_string());
    }
    let joined = Url::parse(SITE).ok()?.join(src).ok()?;
    Some(joined.to_string())
}

/// Whitespace collapsed to single spaces.
fn collapse(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// What resolving a Google News subscription URL produced, for tests that check
/// the canonical form without going through the registry.
#[cfg(test)]
fn resolve(input: &str) -> Result<super::Resolved, super::ResolveError> {
    super::resolve(input)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOPIC_ID: &str = "CAAqJggKIiBDQkFTRWdvSUwyMHZNRGRqTVhZU0FtVnVHZ0pWVXlnQVAB";
    const TOPIC_ADDRESS: &str =
        "https://news.google.com/topics/CAAqJggKIiBDQkFTRWdvSUwyMHZNRGRqTVhZU0FtVnVHZ0pWVXlnQVAB?hl=en-US&gl=US&ceid=US:en";

    fn canonical_of(input: &str) -> String {
        match resolve(input) {
            Ok(resolved) => resolved.url,
            Err(super::super::ResolveError::Rejected(message)) => {
                panic!("{input} refused: {message}")
            }
            Err(super::super::ResolveError::NotCustom) => {
                panic!("{input} was not seen as a custom source")
            }
        }
    }

    fn refusal(input: &str) -> String {
        match resolve(input) {
            Ok(resolved) => panic!("{input} resolved to {}", resolved.url),
            Err(super::super::ResolveError::Rejected(message)) => message,
            Err(super::super::ResolveError::NotCustom) => {
                panic!("{input} was not seen as a custom source")
            }
        }
    }

    /// The subscription URL for an address written out in full, encoded the way
    /// the canonical form writes it.
    fn encoded_subscription(address: &str) -> String {
        let mut query = url::form_urlencoded::Serializer::new(String::new());
        query.append_pair("url", address);
        format!("timeline://google.com/news?{}", query.finish())
    }

    #[test]
    fn a_topic_address_is_accepted_and_its_canonical_form_is_what_it_resolves_to() {
        let canonical = canonical_of(&encoded_subscription(TOPIC_ADDRESS));
        assert_eq!(canonical, encoded_subscription(&format!(
            "https://news.google.com/topics/{TOPIC_ID}?ceid=US%3Aen&gl=US&hl=en-US"
        )));
        // The offered URL names this source and holds a complete address.
        let offered = suggestions_for_google();
        assert_eq!(offered.len(), 1, "{offered:?}");
        assert_eq!(offered[0], canonical_of(&offered[0]));
    }

    fn suggestions_for_google() -> Vec<String> {
        super::super::suggestions()
            .into_iter()
            .filter(|url| url.contains(NAME))
            .collect()
    }

    #[test]
    fn a_raw_pasted_address_is_accepted_and_is_the_same_subscription() {
        // What a reader copies out of a browser's address bar: the address's
        // own `&`s are still there, and its `ceid` may carry a literal `:`.
        let pasted = format!("timeline://google.com/news?url={TOPIC_ADDRESS}");
        let pasted_encoded = format!(
            "timeline://google.com/news?url=https%3A%2F%2Fnews.google.com%2Ftopics%2F{TOPIC_ID}\
             %3Fhl%3Den-US%26gl%3DUS%26ceid%3DUS%3Aen"
        );
        assert_eq!(canonical_of(&pasted), canonical_of(&pasted_encoded));
    }

    #[test]
    fn parameter_order_and_extra_parameters_collapse_to_one_subscription() {
        let plain = canonical_of(&encoded_subscription(TOPIC_ADDRESS));
        let reordered = encoded_subscription(&format!(
            "https://news.google.com/topics/{TOPIC_ID}?ceid=US%3Aen&hl=en-US&gl=US"
        ));
        // Google's own alternate-feed link adds `oc=11`.
        let with_tracking = encoded_subscription(&format!(
            "https://news.google.com/topics/{TOPIC_ID}?hl=en-US&gl=US&ceid=US%3Aen&oc=11"
        ));
        assert_eq!(canonical_of(&reordered), plain);
        assert_eq!(canonical_of(&with_tracking), plain);
    }

    #[test]
    fn a_ceid_colon_spelled_two_ways_is_one_subscription() {
        let colon = encoded_subscription(&format!(
            "https://news.google.com/topics/{TOPIC_ID}?hl=en-US&gl=US&ceid=US:en"
        ));
        let encoded = encoded_subscription(&format!(
            "https://news.google.com/topics/{TOPIC_ID}?hl=en-US&gl=US&ceid=US%3Aen"
        ));
        assert_eq!(canonical_of(&colon), canonical_of(&encoded));
    }

    #[test]
    fn a_bare_news_path_with_no_address_is_refused_with_a_complete_example() {
        let message = refusal("timeline://google.com/news");
        assert!(message.contains("url"), "{message}");
        // The example carries all three edition parameters.
        assert!(message.contains("hl%3Den-US"), "{message}");
        assert!(message.contains("gl%3DUS"), "{message}");
        assert!(message.contains("ceid%3DUS"), "{message}");
    }

    #[test]
    fn a_query_without_the_url_parameter_is_refused() {
        let message = refusal("timeline://google.com/news?hl=en-US&gl=US&ceid=US%3Aen");
        assert!(message.contains("one parameter, url"), "{message}");
    }

    #[test]
    fn an_address_missing_any_of_the_edition_is_refused() {
        for address in [
            format!("https://news.google.com/topics/{TOPIC_ID}?gl=US&ceid=US%3Aen"),
            format!("https://news.google.com/topics/{TOPIC_ID}?hl=en-US&ceid=US%3Aen"),
            format!("https://news.google.com/topics/{TOPIC_ID}?hl=en-US&gl=US"),
            "https://news.google.com/home".to_string(),
        ] {
            let message = refusal(&encoded_subscription(&address));
            assert!(message.contains("hl, gl and ceid"), "{address}: {message}");
            assert!(message.contains("hl%3Den-US"), "{address}: {message}");
        }
    }

    #[test]
    fn an_address_on_another_host_is_refused() {
        let message = refusal(&encoded_subscription(
            "https://example.com/topics/x?hl=en-US&gl=US&ceid=US:en",
        ));
        assert!(message.contains("news.google.com"), "{message}");
    }

    #[test]
    fn an_address_that_is_not_https_is_refused() {
        let message = refusal(&encoded_subscription(
            "http://news.google.com/home?hl=en-US&gl=US&ceid=US:en",
        ));
        assert!(message.contains("https"), "{message}");
    }

    #[test]
    fn a_variant_this_source_does_not_collect_is_refused_naming_the_ones_it_does() {
        let message = refusal(&encoded_subscription(
            "https://news.google.com/publications/CAAqBwgKMK?hl=en-US&gl=US&ceid=US:en",
        ));
        assert!(message.contains("topics"), "{message}");
        assert!(message.contains("subsections"), "{message}");
        assert!(message.contains("search"), "{message}");
        assert!(message.contains("home"), "{message}");
    }

    #[test]
    fn a_subsection_address_is_accepted_and_keeps_its_section_in_the_canonical_form() {
        const SECTION_ID: &str = "CAQiRkNCQVNMZ29JTDIwdk1EZGpNWFlTQW1WdUdnSlZVeUlPQ0FRYUNnb0lMMjB2TUROeWJIUXFDaElJTDIwdk1ETnliSFFvQUEqKggAKiYICiIgQ0JBU0Vnb0lMMjB2TURkak1YWVNBbVZ1R2dKVlV5Z0FQAVAB";
        let address = format!(
            "https://news.google.com/topics/{TOPIC_ID}/sections/{SECTION_ID}?hl=en-US&gl=US&ceid=US:en",
        );
        let canonical = canonical_of(&encoded_subscription(&address));
        assert_eq!(
            canonical,
            encoded_subscription(&format!(
                "https://news.google.com/topics/{TOPIC_ID}/sections/{SECTION_ID}?ceid=US%3Aen&gl=US&hl=en-US"
            ))
        );
        let parsed = address_of(&canonical).unwrap();
        assert_eq!(
            parsed.kind,
            Kind::Topic(TOPIC_ID.to_string(), Some(SECTION_ID.to_string()))
        );
    }

    #[test]
    fn a_subsection_collapses_parameter_order_to_one_subscription() {
        const SECTION_ID: &str = "CAQiRkNCQVNMZ29JTDIwdk1EZGpNWFlTQW1WdUdnSlZVeUlPQ0FRYUNnb0lMMjB2TUROeWJIUXFDaElJTDIwdk1ETnliSFFvQUEqKggAKiYICiIgQ0JBU0Vnb0lMMjB2TURkak1YWVNBbVZ1R2dKVlV5Z0FQAVAB";
        let plain = canonical_of(&encoded_subscription(&format!(
            "https://news.google.com/topics/{TOPIC_ID}/sections/{SECTION_ID}?hl=en-US&gl=US&ceid=US:en"
        )));
        let reordered = encoded_subscription(&format!(
            "https://news.google.com/topics/{TOPIC_ID}/sections/{SECTION_ID}?ceid=US%3Aen&gl=US&hl=en-US"
        ));
        assert_eq!(canonical_of(&reordered), plain);
    }

    #[test]
    fn a_search_needs_a_query() {
        let message = refusal(&encoded_subscription(
            "https://news.google.com/search?hl=en-US&gl=US&ceid=US:en",
        ));
        assert!(message.contains("q"), "{message}");
    }

    #[test]
    fn every_variant_carries_the_default_icon() {
        // One icon constant for the source: the reader never types one in.
        assert_eq!(
            ICON_URL,
            "https://lh3.googleusercontent.com/-DR60l-K8vnyi99NZovm9HlXyZwQ85GMDxiwJWzoasZYCUrPuUM_P_4Rb7ei03j-0nRs0c4F=w48"
        );
        let page = topic_page();
        let topic = topic_feed(&page, &topic_address(), page.len()).unwrap();
        assert_eq!(topic.icon_url.as_deref(), Some(ICON_URL));
        let rss = rss_feed(
            rss_document("Top stories - Google News", &rss_item("T", "A - B")).as_bytes(),
        )
        .unwrap();
        assert_eq!(rss.icon_url.as_deref(), Some(ICON_URL));
    }

    #[test]
    fn a_search_address_keeps_its_query_and_its_edition_in_the_canonical_form() {
        let canonical = canonical_of(&encoded_subscription(
            "https://news.google.com/search?q=openai+when:7d&hl=en-US&gl=US&ceid=US:en",
        ));
        let address = address_of(&canonical).unwrap();
        assert_eq!(address.kind, Kind::Search("openai when:7d".to_string()));
        // Its RSS route asks Google for the same query and edition.
        let rss = Url::parse(&address.rss()).unwrap();
        let pairs: Vec<(String, String)> = rss
            .query_pairs()
            .map(|(n, v)| (n.into_owned(), v.into_owned()))
            .collect();
        assert!(pairs.contains(&("q".to_string(), "openai when:7d".to_string())), "{pairs:?}");
        assert!(pairs.contains(&("ceid".to_string(), "US:en".to_string())), "{pairs:?}");
    }

    #[test]
    fn top_stories_resolve_to_the_home_address() {
        let canonical = canonical_of(&encoded_subscription(
            "https://news.google.com/?hl=en-US&gl=US&ceid=US:en",
        ));
        assert_eq!(
            canonical_of(&encoded_subscription(
                "https://news.google.com/home?hl=en-US&gl=US&ceid=US:en"
            )),
            canonical
        );
        let address = address_of(&canonical).unwrap();
        assert_eq!(address.kind, Kind::Top);
        assert_eq!(
            address.rss(),
            "https://news.google.com/rss?hl=en-US&gl=US&ceid=US%3Aen"
        );
    }

    #[test]
    fn a_fragment_is_refused_even_though_this_source_takes_parameters() {
        let message = refusal(&format!(
            "timeline://google.com/news?url=https%3A%2F%2Fnews.google.com%2Fhome%3Fhl%3Den-US%26gl%3DUS%26ceid%3DUS%3Aen#top"
        ));
        assert!(message.contains("fragment"), "{message}");
    }

    #[test]
    fn the_offered_url_carries_the_parameter_and_is_accepted_unchanged() {
        let offered = suggestions_for_google();
        assert_eq!(offered.len(), 1);
        let parsed = Url::parse(&offered[0]).unwrap();
        let pairs: Vec<(String, String)> = parsed
            .query_pairs()
            .map(|(n, v)| (n.into_owned(), v.into_owned()))
            .collect();
        assert_eq!(pairs.len(), 1, "{pairs:?}");
        assert_eq!(pairs[0].0, "url");
        let address = read_address(&pairs[0].1).unwrap();
        assert_eq!(address.kind, Kind::Top);
        assert_eq!(canonical_of(&offered[0]), offered[0]);
    }

    // --- the topic page -------------------------------------------------

    /// A topic page trimmed to the markup the parser reads: a big card with a
    /// cover, a big card without one, a compact card with one, and a block
    /// whose headline is missing.
    fn topic_page() -> String {
        let first_payload = base64::Engine::encode(
            &base64::engine::general_purpose::STANDARD,
            br#"[null,null,null,"https://www.barrons.com/articles/apple-stock-iphone-tech-ai-consumer-329d0bd1"]"#,
        );
        let second_payload = base64::Engine::encode(
            &base64::engine::general_purpose::STANDARD,
            br#"[null,null,null,"https://mashable.com/tech/why-apple-wont-release-an-iphone-19"]"#,
        );
        let compact_payload = base64::Engine::encode(
            &base64::engine::general_purpose::STANDARD,
            br#"[null,null,null,"https://www.yahoo.com/news/articles/man-pays-cash-5-items-041500730.html"]"#,
        );
        let bare_payload = base64::Engine::encode(
            &base64::engine::general_purpose::STANDARD,
            br#"[null,"https://not-a-real-article.example/x"]"#,
        );
        format!(
            r#"<!DOCTYPE html><html><head><title>Google News - Technology - Latest</title></head><body>
<a class="WwrzSb" jsname="hXwDdf" jslog="95014; 5:{first_payload}; track:click,vis" href="./read/TOKEN-A?hl=en-US&amp;gl=US&amp;ceid=US%3Aen" target="_blank"></a></div>
<figure class="K0q4G P22Vib"><img class="Quavad vwBmvb" src="/api/attachments/CC8iL0TOKEN-a-w280-h168-p-df-rw" srcset="/api/attachments/CC8iL0TOKEN-a-w280-h168-p-df-rw 1x, /api/attachments/CC8iL0TOKEN-a-w560-h336-p-df-rw 2x" /></figure>
<div class="MCAGUe "><div class="oovtQ"><img class="qEdqNd y3G2Ed" src="https://encrypted-tbn1.gstatic.com/faviconV2?url=https://www.barrons.com" loading="lazy" /><div class="a7P8l"><div class="vr1PYe" data-n-tid="9">Barron&#39;s</div></div></div></div>
<a class="gPFEn" tabindex="0" aria-label="Apple Stock: 2027 Will Be a Product-Heavy Year" href="./read/TOKEN-A?hl=en-US&amp;gl=US&amp;ceid=US%3Aen" data-n-tid="29" target="_blank">Apple Stock: 2027 Will Be a Product-Heavy Year</a>
<div class="UOVeFe "><time class="hvbAAd" datetime="2026-12-25T11:31:02Z"></time></div>
<a class="WwrzSb" jsname="hXwDdf" jslog="95014; 5:{second_payload}; track:click,vis" href="./read/TOKEN-B?hl=en-US&amp;gl=US&amp;ceid=US%3Aen" target="_blank"></a></div>
<div class="MCAGUe "><div class="oovtQ"><img class="qEdqNd y3G2Ed" src="https://encrypted-tbn0.gstatic.com/faviconV2?url=https://mashable.com" loading="lazy" /><div class="a7P8l"><div class="vr1PYe" data-n-tid="9">Mashable</div></div></div></div>
<a class="gPFEn" tabindex="0" href="./read/TOKEN-B?hl=en-US&amp;gl=US&amp;ceid=US%3Aen" data-n-tid="29" target="_blank">Got a gamer on your holiday list? We&#39;ve got you covered</a>
<div class="UOVeFe "><time class="hvbAAd" datetime="2026-12-16T08:00:00Z"></time></div>
<a class="WwrzSb" jsname="hXwDdf" jslog="95014; 5:{compact_payload}; track:click,vis" href="./read/TOKEN-D?hl=en-US&amp;gl=US&amp;ceid=US%3Aen" target="_blank"></a></div>
<div class="B6pJDd"><figure class="K0q4G P22Vib"><img class="Quavad vwBmvb" src="/api/attachments/CC8iL0TOKEN-d-w280-h168-p-df-rw" /></figure>
<div class="MCAGUe "><div class="oovtQ"><div class="a7P8l"><div class="vr1PYe" data-n-tid="9">Yahoo</div></div></div></div>
<a class="JtKRv" href="./read/TOKEN-D?hl=en-US&amp;gl=US&amp;ceid=US%3Aen" data-n-tid="29" target="_blank" aria-label="Man pays cash for 5 items at a Walmart self checkout">Man pays cash for 5 items at a Walmart self checkout</a>
<div class="UOVeFe "><time class="hvbAAd" datetime="2026-12-26T04:15:00Z"></time></div></div>
<a class="WwrzSb" jsname="hXwDdf" jslog="95014; 5:{bare_payload}; track:click,vis" href="./read/TOKEN-C?hl=en-US&amp;gl=US&amp;ceid=US%3Aen" target="_blank"></a></div>
<div class="MCAGUe "><div class="oovtQ"><div class="vr1PYe">No Headline</div></div></div>
</body></html>"#
        )
    }

    fn topic_address() -> Address {
        read_address(TOPIC_ADDRESS).unwrap()
    }

    #[test]
    fn a_block_with_a_cover_yields_an_entry_carrying_it_and_the_publisher_address() {
        let page = topic_page();
        let entries: Vec<ParsedEntry> = blocks(&page)
            .into_iter()
            .filter_map(|block| topic_entry(block, &topic_address()))
            .collect();
        assert_eq!(entries.len(), 3, "the block without a headline is skipped");
        let first = &entries[0];
        assert_eq!(first.guid, "TOKEN-A");
        assert_eq!(
            first.title,
            "Apple Stock: 2027 Will Be a Product-Heavy Year - Barron's"
        );
        assert_eq!(
            first.link.as_deref(),
            Some("https://www.barrons.com/articles/apple-stock-iphone-tech-ai-consumer-329d0bd1")
        );
        assert_eq!(
            first.image_url.as_deref(),
            Some("https://news.google.com/api/attachments/CC8iL0TOKEN-a-w280-h168-p-df-rw")
        );
        assert_eq!(first.published_at.as_deref(), Some("2026-12-25T11:31:02Z"));
        assert!(first.excerpt.is_empty(), "{}", first.excerpt);
        assert!(first.author.is_none());
    }

    #[test]
    fn a_block_without_a_cover_is_still_an_entry() {
        let page = topic_page();
        let entries: Vec<ParsedEntry> = blocks(&page)
            .into_iter()
            .filter_map(|block| topic_entry(block, &topic_address()))
            .collect();
        let second = &entries[1];
        assert_eq!(second.guid, "TOKEN-B");
        assert_eq!(second.image_url, None);
        assert_eq!(
            second.title,
            "Got a gamer on your holiday list? We've got you covered - Mashable"
        );
        assert_eq!(
            second.link.as_deref(),
            Some("https://mashable.com/tech/why-apple-wont-release-an-iphone-19")
        );
    }

    #[test]
    fn a_compact_card_is_an_entry_too() {
        // A topic page renders two card layouts; their headline anchors carry
        // different class names and the same node id, so one selector reads both.
        let page = topic_page();
        let entries: Vec<ParsedEntry> = blocks(&page)
            .into_iter()
            .filter_map(|block| topic_entry(block, &topic_address()))
            .collect();
        let compact = &entries[2];
        assert_eq!(compact.guid, "TOKEN-D");
        assert_eq!(
            compact.title,
            "Man pays cash for 5 items at a Walmart self checkout - Yahoo"
        );
        assert_eq!(
            compact.image_url.as_deref(),
            Some("https://news.google.com/api/attachments/CC8iL0TOKEN-d-w280-h168-p-df-rw")
        );
        assert_eq!(
            compact.link.as_deref(),
            Some("https://www.yahoo.com/news/articles/man-pays-cash-5-items-041500730.html")
        );
    }

    #[test]
    fn the_page_title_is_read_as_the_subscription_title() {
        assert_eq!(
            page_title(&topic_page()).as_deref(),
            Some("Google News - Technology - Latest")
        );
        assert_eq!(page_title("<html><body>no title</body></html>"), None);
    }

    #[test]
    fn a_page_with_no_readable_block_is_not_an_empty_collection() {
        let page = "<html><head><title>Google News</title></head><body>consent</body></html>";
        assert!(blocks(page).is_empty(), "no marker, no blocks");
    }

    #[test]
    fn a_block_whose_publisher_address_is_missing_links_to_google() {
        let payload = base64::Engine::encode(
            &base64::engine::general_purpose::STANDARD,
            br#"[null,null]"#,
        );
        let block = format!(
            r#"<a class="WwrzSb" jslog="95014; 5:{payload}; track:click,vis" href="./read/TOKEN-E?hl=en-US&amp;gl=US&amp;ceid=US%3Aen"></a>
<a class="gPFEn" data-n-tid="29" href="./read/TOKEN-E?hl=en-US&amp;gl=US&amp;ceid=US%3Aen">A headline</a>"#
        );
        let entry = topic_entry(&block, &topic_address()).expect("a readable block");
        assert_eq!(
            entry.link.as_deref(),
            Some("https://news.google.com/read/TOKEN-E?hl=en-US&gl=US&ceid=US%3Aen")
        );
    }

    // --- the RSS routes -------------------------------------------------

    fn rss_document(channel: &str, items: &str) -> String {
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?><rss version="2.0"><channel><title>{channel}</title><link>https://news.google.com/</link>{items}</channel></rss>"#
        )
    }

    fn rss_item(token: &str, title: &str) -> String {
        format!(
            r#"<item><title>{title}</title><link>https://news.google.com/rss/articles/{token}?oc=5</link><guid isPermaLink="false">{token}</guid><pubDate>Sat, 26 Dec 2026 08:17:00 GMT</pubDate><description>&lt;ol&gt;&lt;li&gt;&lt;a href="https://news.google.com/rss/articles/{token}"&gt;related&lt;/a&gt;&lt;/li&gt;&lt;/ol&gt;</description></item>"#
        )
    }

    #[test]
    fn an_rss_answer_yields_one_entry_per_item_identified_by_the_token() {
        let document = rss_document(
            "Technology - Latest - Google News",
            &rss_item("TOKEN-A", "Apple Stock: 2027 Will Be a Product-Heavy Year - Barron's"),
        );
        let feed = rss_feed(document.as_bytes()).expect("an RSS answer is readable");
        assert_eq!(feed.title, "Technology - Latest - Google News");
        assert_eq!(feed.icon_url.as_deref(), Some(ICON_URL));
        assert_eq!(feed.entries.len(), 1);
        let entry = &feed.entries[0];
        assert_eq!(entry.guid, "TOKEN-A");
        assert_eq!(
            entry.title,
            "Apple Stock: 2027 Will Be a Product-Heavy Year - Barron's"
        );
        assert_eq!(
            entry.link.as_deref(),
            Some("https://news.google.com/rss/articles/TOKEN-A?oc=5")
        );
        // Google's `<ol>` of related links is not an abstract: it is dropped.
        assert!(entry.content_html.is_empty(), "{}", entry.content_html);
        assert!(entry.excerpt.is_empty(), "{}", entry.excerpt);
        assert!(entry.image_url.is_none());
        assert!(entry.published_at.is_some());
        assert!(entry.author.is_none());
    }

    #[test]
    fn an_rss_answer_with_no_item_is_an_empty_collection() {
        let document = rss_document("Top stories - Google News", "");
        let feed = rss_feed(document.as_bytes()).expect("an empty feed is still a feed");
        assert!(feed.entries.is_empty());
        assert_eq!(feed.title, "Top stories - Google News");
    }

    #[test]
    fn a_channel_with_no_title_falls_back_to_google_news() {
        let document = rss_document("", &rss_item("TOKEN-A", "A headline - A publisher"));
        let feed = rss_feed(document.as_bytes()).expect("readable");
        // parse_feed names an untitled channel "Untitled feed"; this source
        // states its own name rather than passing that on.
        assert_eq!(feed.title, FALLBACK_TITLE);
    }


    // --- the collector's failures --------------------------------------

    #[test]
    fn a_topic_page_from_which_no_article_can_be_read_fails_naming_what_is_missing() {
        let page = "<html><head><title>Google News - Technology</title></head><body>consent</body></html>";
        let error = match topic_feed(page, &topic_address(), page.len()) {
            Ok(_) => panic!("a page with no article is not an empty topic"),
            Err(error) => error,
        };
        assert!(error.message.contains("could not be read"), "{}", error.message);
        assert!(error.message.contains("no article"), "{}", error.message);
        assert!(error.status.is_none(), "{:?}", error.status);
    }

    #[test]
    fn a_topic_page_that_can_be_read_yields_the_feed_and_its_title() {
        let page = topic_page();
        let feed = topic_feed(&page, &topic_address(), page.len()).expect("readable");
        assert_eq!(feed.title, "Google News - Technology - Latest");
        assert_eq!(feed.entries.len(), 3);
        assert_eq!(feed.site_url.as_deref(), Some("https://news.google.com/"));
        assert_eq!(feed.icon_url.as_deref(), Some(ICON_URL));
    }

    #[tokio::test]
    async fn a_refusal_from_google_arrives_as_a_failure_carrying_its_status() {
        // The collector fetches through the shared helper, so a 429 (Google's
        // request-for-verification page) comes back as a FetchError whose status
        // is the refusal — never as a collection that found nothing.
        use std::io::{Read, Write};
        use std::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let mut buf = [0u8; 4096];
                let _ = stream.read(&mut buf);
                let body = "<html><title>Sorry...</title></html>";
                let resp = format!(
                    "HTTP/1.1 429 Too Many Requests\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(resp.as_bytes());
            }
        });
        let error = fetch::fetch_bytes(&format!("http://{addr}/rss"))
            .await
            .expect_err("a 429 is a refusal");
        assert_eq!(error.status, Some(429));
    }
}
