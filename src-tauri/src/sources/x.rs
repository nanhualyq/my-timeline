//! X's home timeline as a custom source, addressed as `timeline://x.com/home`.
//!
//! Three things shape this file, and none of them is decorative:
//!
//! * **It collects the reader's own timeline, so it cannot read anything
//!   without a cookie.** `Source::collect` is handed the subscription's URL and
//!   nothing else — no database, no application handle — so the cookie reaches
//!   this module as a process-wide snapshot that the startup path fills and the
//!   save path refreshes. With none stored, no request is sent: a refusal from
//!   X would say "unauthorized" where the truth is "you have not stored one".
//! * **The endpoint is routed by an id X rotates** when it ships front-end
//!   code. The id is compiled in and used first; a refusal that says X no
//!   longer knows it sends the source to X's own JavaScript to find the current
//!   one, once, and retries. When that finds nothing, the failure is the
//!   hard-coded attempt's, status and all.
//! * **Body order is a list-design decision.** The row's cover is the first
//!   image in the body, so pictures come first and the author row — which holds
//!   the avatar — comes after: a tweet with a picture is covered by the picture
//!   and one without is covered by the avatar, and neither case leaves a row
//!   without a thumbnail.

use super::{Collecting, Source};
use crate::fetch::{self, EntryParts, FetchError, ParsedEntry, ParsedFeed};
use serde_json::{json, Value};
use std::sync::RwLock;
use url::Url;

/// The path this source offers. There is one home timeline per account, so
/// there is one path and no continuation after it.
const PATHS: &[&str] = &["home"];

/// What the sidebar calls the subscription, and where its entries point.
const TITLE: &str = "X 首页时间线";
const SITE_URL: &str = "https://x.com/home";

/// What one collection asks X for. X answers with what it judges a home
/// timeline to be, which is commonly more than this and is its own to choose:
/// the collection stores every item of the answer that carries a tweet.
const COUNT: u64 = 20;

/// The operation, and the id X's front end currently routes it by. The id
/// rotates with X's releases — see [`derive_query_id`].
const OPERATION: &str = "HomeLatestTimeline";
const QUERY_ID: &str = "iCyHMXVutL66dZyvMtyChA";

/// The bearer token of X's own web client. It is published by every unofficial
/// client and is not a secret of the reader's: what identifies the reader is
/// the cookie, and the only credential stored is that one.
const BEARER: &str = "AAAAAAAAAAAAAAAAAAAAANRILgAAAAAAnNwIzUejRCOuH5E6I8xnZz4puTs%3D1Zv7ttfk8LF81IUq16cHjhLTvJu4FA33AGWWjCpTnA";

/// A browser's user agent, as the route this was migrated from sent. X's edge
/// is in front of the same WAF the route worked behind; sending this app's own
/// `my-timeline-rss/0.1` there is unmeasured, and parity with the working
/// request is the side to be on.
const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/125.0.0.0 Safari/537.36";

/// Where X is. Tests point the same code at a local server; a build never
/// does, which is why this is a constant rather than a setting.
const X_HOST: &str = "https://x.com";

/// How many of the page's scripts are searched before the derivation gives up.
/// The operation sits in a chunk reached from the entry bundle, not in every
/// script the page lists, so this is a bound on cost rather than a claim about
/// which one it is.
const SCRIPT_CAP: usize = 12;

/// The message a collection fails with when nothing is stored. It names the
/// credential and where it is stored, because "unauthorized" would send the
/// reader to the wrong place.
const NO_COOKIE: &str = "X timeline collects with a cookie, and none is stored: paste one in Settings under \"X timeline\"";

/// The CSRF token X checks is `ct0`, which is a cookie the reader already has
/// rather than a second secret. A cookie without it cannot be used.
const NO_CSRF: &str = "the stored X cookie carries no ct0, the CSRF token X checks";

/// The feature flags the endpoint's answer depends on, as X's web client sends
/// them. Unknown keys are harmless to X and a missing one is not, so the whole
/// set travels with every request.
fn features() -> Value {
    json!({
        "rweb_video_screen_enabled": false,
        "rweb_cashtags_enabled": true,
        "profile_label_improvements_pcf_label_in_post_enabled": true,
        "responsive_web_profile_redirect_enabled": false,
        "rweb_tipjar_consumption_enabled": false,
        "verified_phone_label_enabled": false,
        "creator_subscriptions_tweet_preview_api_enabled": true,
        "responsive_web_graphql_timeline_navigation_enabled": true,
        "responsive_web_graphql_skip_user_profile_image_extensions_enabled": false,
        "premium_content_api_read_enabled": false,
        "communities_web_enable_tweet_community_results_fetch": true,
        "c9s_tweet_anatomy_moderator_badge_enabled": true,
        "responsive_web_grok_analyze_button_fetch_trends_enabled": false,
        "responsive_web_grok_analyze_post_followups_enabled": true,
        "responsive_web_jetfuel_frame": true,
        "responsive_web_grok_share_attachment_enabled": true,
        "responsive_web_grok_annotations_enabled": true,
        "articles_preview_enabled": true,
        "responsive_web_edit_tweet_api_enabled": true,
        "graphql_is_translatable_rweb_tweet_is_translatable_enabled": true,
        "view_counts_everywhere_api_enabled": true,
        "longform_notetweets_consumption_enabled": true,
        "responsive_web_twitter_article_tweet_consumption_enabled": true,
        "content_disclosure_indicator_enabled": true,
        "content_disclosure_ai_generated_indicator_enabled": true,
        "responsive_web_grok_show_grok_translated_post": true,
        "responsive_web_grok_analysis_button_from_backend": true,
        "post_ctas_fetch_enabled": true,
        "freedom_of_speech_not_reach_fetch_enabled": true,
        "standardized_nudges_misinfo": true,
        "tweet_with_visibility_results_prefer_gql_limited_actions_policy_enabled": true,
        "longform_notetweets_rich_text_read_enabled": true,
        "longform_notetweets_inline_media_enabled": false,
        "responsive_web_grok_image_annotation_enabled": true,
        "responsive_web_grok_imagine_annotation_enabled": true,
        "responsive_web_grok_community_note_auto_translation_is_enabled": true,
        "responsive_web_enhance_cards_enabled": false
    })
}

pub struct X;

impl Source for X {
    fn name(&self) -> &'static str {
        "x.com"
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

// --- Credentials ------------------------------------------------------------

/// The cookie the running build collects with, held where a collector can read
/// it without a connection.
///
/// The startup path fills it from the stored value and the save path refreshes
/// it, which is why there is exactly one writer per save and none per refresh:
/// a collection reads it once, before any await, and never holds the lock
/// across one.
static COOKIE: RwLock<Option<String>> = RwLock::new(None);

/// Replace the cookie the next collection will use. Called with `None` when the
/// reader clears the field.
pub fn set_cookie(cookie: Option<String>) {
    let mut guard = COOKIE.write().unwrap_or_else(|poisoned| poisoned.into_inner());
    *guard = cookie;
}

/// The cookie the next collection will use, or `None` when none is stored.
///
/// A poisoned lock is not a reason to fail every later collection: the value is
/// only ever replaced as a whole, so the state a poisoned guard leaves behind
/// is still a coherent one.
pub fn cookie() -> Option<String> {
    COOKIE
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone()
}

/// The value of `name` in a `Cookie:` header, as X reads it back.
///
/// The CSRF token X checks is the `ct0` cookie, so a reader pasting a cookie
/// without it gets told so rather than a 403 they cannot interpret.
fn cookie_value<'a>(cookie: &'a str, name: &str) -> Option<&'a str> {
    cookie.split(';').find_map(|pair| {
        let (key, value) = pair.split_once('=')?;
        (key.trim() == name && !value.trim().is_empty()).then(|| value.trim())
    })
}

// --- The request ------------------------------------------------------------

fn api_url(query_id: &str, host: &str) -> String {
    format!("{host}/i/api/graphql/{query_id}/{OPERATION}")
}

async fn post(
    query_id: &str,
    cookie: &str,
    csrf: &str,
    host: &str,
) -> Result<Vec<u8>, FetchError> {
    let body = json!({
        "variables": {
            "count": COUNT,
            "enableRanking": false,
            "includePromotedContent": true,
            "requestContext": "launch"
        },
        "features": features(),
        "queryId": query_id
    })
    .to_string();
    let authorization = format!("Bearer {BEARER}");
    fetch::post_json(
        &api_url(query_id, host),
        &[
            ("authorization", authorization.as_str()),
            ("x-csrf-token", csrf),
            ("cookie", cookie),
            ("user-agent", USER_AGENT),
        ],
        &body,
    )
    .await
}

/// One collection's answer, re-deriving the query id if X has stopped knowing
/// the one compiled in.
///
/// The derivation runs only after a refusal that points at the id, never after
/// a credential refusal: downloading X's front end to reach the same 403 would
/// be cost without information. When it finds nothing, the original attempt's
/// error is what the reader sees — the behaviour of a hard-coded id, status
/// included.
async fn answer(cookie: &str, csrf: &str) -> Result<Vec<u8>, FetchError> {
    answer_at(cookie, csrf, X_HOST).await
}

/// [`answer`] against `host`: X itself in a build, a fixture server in a test.
///
/// Everything the flow does — the first attempt, the refusal that points at the
/// query id, the derivation, the retry, the remembering — is the same code in
/// both, which is the only way a test of it means anything.
async fn answer_at(cookie: &str, csrf: &str, host: &str) -> Result<Vec<u8>, FetchError> {
    let query_id = current_query_id();
    let first = post(&query_id, cookie, csrf, host).await;
    let error = match first {
        Ok(bytes) => return Ok(bytes),
        Err(error) => error,
    };
    if !points_at_a_rotated_query_id(&error) {
        return Err(error);
    }
    let Some(query_id) = derive_query_id(cookie, host).await else {
        return Err(error);
    };
    match post(&query_id, cookie, csrf, host).await {
        Ok(bytes) => {
            remember_query_id(query_id);
            Ok(bytes)
        }
        Err(retry) => Err(retry),
    }
}

/// Whether a refusal says the endpoint no longer knows the query id rather than
/// that the credentials were refused.
///
/// An unknown id answers `404`; the body says so in words when the status alone
/// would be a guess, and `post_json` keeps that sentence on the error.
fn points_at_a_rotated_query_id(error: &FetchError) -> bool {
    if error.status == Some(404) {
        return true;
    }
    let message = error.message.to_ascii_lowercase();
    message.contains("no query found") || message.contains("query id")
}

// --- Re-derivation ----------------------------------------------------------

/// The query id in force for this run: the derived one once a derivation has
/// succeeded, otherwise the compiled-in one.
static DERIVED_QUERY_ID: RwLock<Option<String>> = RwLock::new(None);

fn current_query_id() -> String {
    DERIVED_QUERY_ID
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone()
        .unwrap_or_else(|| QUERY_ID.to_string())
}

fn remember_query_id(query_id: String) {
    let mut guard = DERIVED_QUERY_ID
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    *guard = Some(query_id);
}

/// X's current query id for [`OPERATION`], read from X's own front end, or
/// `None` when it cannot be found.
///
/// The page is fetched with the reader's cookie: the chunk list is behind the
/// logged-in shell, and the logged-out page's single entry script carries no
/// timeline operations at all. Each script the page lists is then fetched and
/// searched, stopping at the first one that names the operation.
async fn derive_query_id(cookie: &str, host: &str) -> Option<String> {
    let page = format!("{host}/home");
    let (bytes, _) = fetch::fetch_bytes_with(&page, &[("cookie", cookie), ("user-agent", USER_AGENT)])
        .await
        .ok()?;
    let html = String::from_utf8_lossy(&bytes).to_string();
    for url in script_urls(&html, host) {
        let Ok((bytes, _)) = fetch::fetch_bytes(&url).await else {
            continue;
        };
        if let Some(query_id) = query_id_in(&String::from_utf8_lossy(&bytes)) {
            return Some(query_id);
        }
    }
    None
}

/// The script addresses a page loads, resolved against the host that served it.
fn script_urls(html: &str, host: &str) -> Vec<String> {
    let document = scraper::Html::parse_fragment(html);
    let selector = scraper::Selector::parse("script[src]").expect("static selector");
    let base = Url::parse(host).expect("a static url");
    document
        .select(&selector)
        .filter_map(|script| script.value().attr("src"))
        .filter(|src| src.contains(".js"))
        .filter_map(|src| base.join(src).ok())
        .map(|url| url.to_string())
        .take(SCRIPT_CAP)
        .collect()
}

/// The query id X's front end routes [`OPERATION`] by, read out of a bundle.
///
/// The id and the operation name are written next to each other, but the bundle
/// is minified JavaScript and is not this program's to interpret, so the search
/// is positional: for every place the operation is named, the query id nearest
/// to it wins, and of those the nearest pair wins overall.
///
/// Both halves of that rule were needed by measurements against the fixtures:
///
/// * **The nearest id, not the first in a window.** A bundle carries both
///   orders — `{queryId:"…",operationName:"…"}` and
///   `{operationName:"…",queryId:"…"}` — so the first id in a window belongs
///   to whichever operation happened to be written first.
/// * **Every mention, not the first one.** The name also occurs in places that
///   are not an operation at all (a comment, a string), and anchoring on the
///   first occurrence pairs the name with an unrelated id.
///
/// An id further than [`MAX_ID_DISTANCE`] bytes from a mention is not written
/// beside one, and guessing from it would be worse than failing.
fn query_id_in(bundle: &str) -> Option<String> {
    const MAX_ID_DISTANCE: usize = 512;

    let bytes = bundle.as_bytes();
    let mut best: Option<(usize, String)> = None;
    let mut from = 0;
    while let Some(found) = find(&bytes[from..], OPERATION.as_bytes()) {
        let at = from + found;
        let start = at.saturating_sub(2_000);
        let end = (at + 4_000).min(bytes.len());
        let window = String::from_utf8_lossy(&bytes[start..end]);
        let operation_at = at - start;

        let mut closest: Option<(usize, String)> = None;
        for quote in ['"', '\''] {
            let pattern = format!("queryId:{quote}");
            let mut scan = 0;
            while let Some(found) = window[scan..].find(&pattern) {
                let value_at = scan + found + pattern.len();
                let Some(value_len) = window[value_at..].find(quote) else {
                    break;
                };
                if value_len == 0 {
                    break;
                }
                let distance = (scan + found).abs_diff(operation_at);
                let nearer = closest.as_ref().is_none_or(|(best, _)| distance < *best);
                if distance <= MAX_ID_DISTANCE && nearer {
                    closest = Some((distance, window[value_at..value_at + value_len].to_string()));
                }
                scan = value_at + value_len;
            }
        }
        if let Some((distance, query_id)) = closest {
            let better = best.as_ref().is_none_or(|(best, _)| distance < *best);
            if better {
                best = Some((distance, query_id));
            }
        }
        from = at + OPERATION.len();
    }
    best.map(|(_, query_id)| query_id)
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

// --- Reading the answer -----------------------------------------------------

/// One collection's answer as a feed, or the reason it is not one.
///
/// An answer that carries no item this build can read is a failure rather than
/// a successful empty refresh: a home timeline that parses to nothing means the
/// shape changed, and "no new entries" would hide that.
fn feed_from(answer: &Value) -> Result<ParsedFeed, FetchError> {
    let mut entries = Vec::new();
    if let Some(instructions) = answer
        .pointer("/data/home/home_timeline_urt/instructions")
        .and_then(Value::as_array)
    {
        for instruction in instructions {
            let Some(items) = instruction.get("entries").and_then(Value::as_array) else {
                continue;
            };
            for item in items {
                if let Some(entry) = entry_from(item) {
                    entries.push(entry);
                }
            }
        }
    }
    if entries.is_empty() {
        return Err(FetchError::plain(no_item_message(answer)));
    }
    Ok(ParsedFeed {
        title: TITLE.to_string(),
        site_url: Some(SITE_URL.to_string()),
        icon_url: None,
        entries,
    })
}

fn no_item_message(answer: &Value) -> String {
    let mut message = "X answered, but no timeline item was read from the answer".to_string();
    if let Some(reason) = answer.pointer("/errors/0/message").and_then(Value::as_str) {
        message.push_str(&format!(": {reason}"));
    }
    message
}

/// The tweet a `tweet_results`-style object stands for, or `None` when it
/// carries no tweet.
///
/// X delivers a tweet bare, wrapped in a wrapper whose payload sits under
/// `tweet` — its own statement that the media is sensitive — or replaced by a
/// placeholder (`TweetTombstone`, `TweetUnavailable`). Whether something is a
/// tweet is the presence of an object `legacy`, never the `__typename`: the
/// payload inside the wrapper has none of its own, so a typename check there
/// would keep dropping every wrapped tweet. An unknown wrapper whose payload
/// sits under another member yields no tweet rather than a wrong one.
fn tweet_of(result: &Value) -> Option<&Value> {
    if result.get("legacy").is_some_and(Value::is_object) {
        return Some(result);
    }
    let payload = result.get("tweet")?;
    payload
        .get("legacy")
        .is_some_and(Value::is_object)
        .then_some(payload)
}

/// One timeline item as an entry, or `None` when it is not a tweet.
///
/// The filter is the entry's own id: promoted slots, conversation modules and
/// cursors are items of the answer that carry no tweet, and a promoted slot
/// does carry a tweet-shaped object, which is why the id — not the payload —
/// decides.
fn entry_from(item: &Value) -> Option<ParsedEntry> {
    let entry_id = item.get("entryId")?.as_str()?;
    if !entry_id.starts_with("tweet-") {
        return None;
    }
    let delivered = item.pointer("/content/itemContent/tweet_results/result")?;
    let result = tweet_of(delivered)?;

    // A retweet stands for the tweet it retweets: that tweet's address is the
    // entry's identity, so a tweet and a retweet of it are one stored entry
    // rather than two rows carrying the same text.
    //
    // The warning travels with whatever X wrapped, which is not always the same
    // tweet as the one delivered: a retweet of a wrapped tweet must carry the
    // warning around the tweet it stands for, and the wrapper around the
    // retweet itself is the one that would be wrong.
    let retweeted = result.pointer("/legacy/retweeted_status_result/result");
    let (tweet, warning, retweeter) = match retweeted.and_then(tweet_of) {
        Some(inner) => (
            inner,
            retweeted.and_then(content_warning),
            user_of(result).and_then(screen_name),
        ),
        None => (result, content_warning(delivered), None),
    };

    let user = user_of(tweet)?;
    let handle = screen_name(&user)?;
    let id = tweet_id(tweet)?;
    let link = format!("https://x.com/{handle}/status/{id}");

    let text = tweet_text(tweet);
    let title = truncate(&text, 80);
    let body = body_html(tweet, retweeter.as_deref(), warning.as_deref());

    let author_name = {
        let name = display_name(user);
        if !name.is_empty() {
            name
        } else {
            format!("@{handle}")
        }
    };
    let avatar_url = user
        .pointer("/avatar/image_url")
        .or_else(|| user.pointer("/legacy/profile_image_url_https"))
        .and_then(Value::as_str)
        .map(str::to_string)
        .filter(|s| !s.is_empty());

    Some(fetch::finish_entry(EntryParts {
        guid: &link,
        title: Some(&title),
        link: Some(&link),
        // The snippet is the opening of the tweet's own text, so it matches
        // the title; the body still opens with pictures and the retweeter line
        // for the reading pane.
        summary_html: &text,
        body_html: &body,
        fallback_html: "",
        published_at: published_at(tweet),
        // Cover rule: the tweet's own picture when it has one, otherwise the
        // author's avatar.
        declared_cover: first_picture(tweet).or(avatar_url.clone()),
        bases: &[SITE_URL],
        author: Some(&author_name),
        author_avatar_url: avatar_url.as_deref(),
    }))
}

fn tweet_id(tweet: &Value) -> Option<String> {
    tweet
        .get("rest_id")
        .or_else(|| tweet.pointer("/legacy/id_str"))
        .and_then(Value::as_str)
        .map(str::to_string)
}

fn user_of(tweet: &Value) -> Option<&Value> {
    tweet
        .pointer("/core/user_results/result")
        .filter(|value| value.is_object())
}

fn screen_name(user: &Value) -> Option<String> {
    user.pointer("/core/screen_name")
        .or_else(|| user.pointer("/legacy/screen_name"))
        .and_then(Value::as_str)
        .map(str::to_string)
}

fn display_name(user: &Value) -> String {
    user.pointer("/core/name")
        .or_else(|| user.pointer("/legacy/name"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

/// The author as the list shows it: who, then the handle that names them.
/// The tweet's own text: an article's title, else a long-form note, else the
/// text with anything past the display range cut off — the same three-step read
/// the route this was migrated from made, in the same order.
fn tweet_text(tweet: &Value) -> String {
    if let Some(article) = article(tweet) {
        if !article.title.is_empty() {
            return article.title;
        }
    }
    if let Some(note) = tweet
        .pointer("/note_tweet/note_tweet_results/result/text")
        .and_then(Value::as_str)
    {
        if !note.is_empty() {
            return note.to_string();
        }
    }
    let full = tweet
        .pointer("/legacy/full_text")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let Some(end) = tweet
        .pointer("/legacy/display_text_range")
        .and_then(Value::as_array)
        .and_then(|range| range.get(1))
        .and_then(Value::as_u64)
    else {
        return full.to_string();
    };
    let end = end as usize;
    if end >= full.encode_utf16().count() {
        return full.to_string();
    }
    // X's range is an offset in UTF-16 units, which is what the browser's own
    // slice counted; slicing characters instead would cut a different place for
    // anything outside the basic plane.
    let units: Vec<u16> = full.encode_utf16().take(end).collect();
    String::from_utf16(&units).unwrap_or_else(|_| full.to_string())
}

/// An article tweet's own parts, when the item carries one.
struct Article {
    title: String,
    preview: String,
    cover: String,
}

fn article(tweet: &Value) -> Option<Article> {
    let article = tweet.pointer("/article/article_results/result")?;
    Some(Article {
        title: article
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        preview: article
            .get("preview_text")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        cover: article
            .pointer("/cover_media/media_info/original_img_url")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
    })
}

fn published_at(tweet: &Value) -> Option<String> {
    let raw = tweet.pointer("/legacy/created_at").and_then(Value::as_str)?;
    chrono::DateTime::parse_from_str(raw, "%a %b %d %H:%M:%S %z %Y")
        .ok()
        .map(|stamp| stamp.with_timezone(&chrono::Utc).to_rfc3339())
}

// --- The body ---------------------------------------------------------------

/// How wide a quoted post's pictures are drawn: narrower than the quoting
/// tweet's own, which take the body's full width, so a reader can tell the
/// quoted post's media from the quoting post's. The attribute is the only
/// lever — the sanitizer strips `style`.
const QUOTED_MEDIA_WIDTH: u32 = 320;

/// The entry's body, in the order that makes its cover well defined:
/// pictures, then the author row, then the text, then a quoted tweet.
///
/// A retweet is shown as what it retweets, with a line naming who retweeted it.
/// That line carries no image, so it does not move the cover.
///
/// `warning` is what X said about the media this entry shows — the wrapper it
/// put around the tweet the entry stands for — stated before that media rather
/// than letting a picture X blurs appear with no explanation.
fn body_html(tweet: &Value, retweeter: Option<&str>, warning: Option<&str>) -> String {
    let mut html = String::new();
    if let Some(who) = retweeter {
        html.push_str(&format!(
            "<p style=\"color:#666;font-size:0.9em\">转推自 @{}</p>",
            escape(who)
        ));
    }
    if let Some(warning) = warning {
        html.push_str(&format!("<p>{}</p>", escape(warning)));
    }
    html.push_str(&pictures(tweet, None));
    if let Some(article) = article(tweet) {
        if !article.title.is_empty() {
            html.push_str(&format!("<p><strong>{}</strong></p>", escape(&article.title)));
        }
        if !article.preview.is_empty() {
            html.push_str(&format!("<p>{}</p>", escape(&article.preview)));
        }
    } else {
        html.push_str(&format!("<p>{}</p>", escape(&tweet_text(tweet))));
    }
    html.push_str(&quote_html(tweet));
    html
}

/// Every picture the tweet carries, first, so the first of them is the row's
/// cover: the tweet's own picture when there is one.
///
/// `width` is the width to draw at: `None` leaves the picture at the body's
/// full width, a number pins it there. The quoting tweet's own media is drawn
/// full size and a quoted post's at [`QUOTED_MEDIA_WIDTH`], which is what makes
/// the two tellable apart inside one body.
fn pictures(tweet: &Value, width: Option<u32>) -> String {
    let width = width
        .map(|width| format!(" width=\"{width}\""))
        .unwrap_or_default();
    let mut html = String::new();
    if let Some(article) = article(tweet) {
        if !article.cover.is_empty() {
            html.push_str(&format!(
                "<p><img src=\"{}\"{width} alt=\"\" /></p>",
                escape(&article.cover)
            ));
        }
    }
    let media = tweet
        .pointer("/legacy/extended_entities/media")
        .or_else(|| tweet.pointer("/legacy/entities/media"))
        .and_then(Value::as_array);
    for media in media.into_iter().flatten() {
        let kind = media.get("type").and_then(Value::as_str).unwrap_or("photo");
        let src = media.get("media_url_https").and_then(Value::as_str).unwrap_or("");
        if src.is_empty() {
            continue;
        }
        if kind == "photo" {
            html.push_str(&format!(
                "<br/><img src=\"{}\"{width} alt=\"\" />",
                escape(src)
            ));
            continue;
        }
        // A video is linked rather than embedded: the poster is the picture,
        // and the largest mp4 is what the link opens.
        let href = best_mp4(media)
            .or_else(|| {
                media
                    .get("expanded_url")
                    .and_then(Value::as_str)
                    .map(str::to_string)
            })
            .unwrap_or_default();
        let label = if kind == "animated_gif" { "GIF" } else { "Video" };
        html.push_str(&format!(
            "<br/><a href=\"{}\"><img src=\"{}\"{width} alt=\"\" /><br/><span style=\"font-size:0.9em;color:#666\">▶ {label}</span></a>",
            escape(&href),
            escape(src)
        ));
    }
    html
}

/// The tweet's first picture, when it has one: the article cover, else the
/// first photo or video poster URL X attaches to the tweet. Used for the
/// entry's cover, which falls back to the author's avatar when there is none.
fn first_picture(tweet: &Value) -> Option<String> {
    if let Some(article) = article(tweet) {
        if !article.cover.is_empty() {
            return Some(article.cover.clone());
        }
    }
    tweet
        .pointer("/legacy/extended_entities/media")
        .or_else(|| tweet.pointer("/legacy/entities/media"))
        .and_then(Value::as_array)?
        .iter()
        .find_map(|media| media.get("media_url_https").and_then(Value::as_str))
        .filter(|src| !src.is_empty())
        .map(str::to_string)
}

/// The highest-bitrate mp4 of a video, which is the one worth opening.
fn best_mp4(media: &Value) -> Option<String> {
    let variants = media.pointer("/video_info/variants")?.as_array()?;
    variants
        .iter()
        .filter(|variant| variant.get("content_type").and_then(Value::as_str) == Some("video/mp4"))
        .filter_map(|variant| {
            let url = variant.get("url")?.as_str()?.to_string();
            let bitrate = variant.get("bitrate").and_then(Value::as_u64).unwrap_or(0);
            Some((bitrate, url))
        })
        .max_by_key(|(bitrate, _)| *bitrate)
        .map(|(_, url)| url)
}

/// The author row: avatar, name, handle. It sits after the pictures so that a
/// tweet with a picture is covered by the picture, and is the first image —
/// and therefore the cover — when there is none.
fn author_row(user: &Value) -> String {
    let avatar = user
        .pointer("/avatar/image_url")
        .or_else(|| user.pointer("/legacy/profile_image_url_https"))
        .and_then(Value::as_str)
        .unwrap_or_default();
    let name = display_name(user);
    let handle = screen_name(user).unwrap_or_default();

    let mut html = String::from("<table><tr>");
    if !avatar.is_empty() {
        html.push_str(&format!(
            "<td valign=\"top\"><img src=\"{}\" width=\"48\" height=\"48\" alt=\"\" /></td>",
            escape(avatar)
        ));
    }
    html.push_str(&format!(
        "<td style=\"padding-left:10px\"><strong>{}</strong><br/><span style=\"color:#666\">@{}</span></td></tr></table>",
        escape(&name),
        escape(&handle)
    ));
    html
}

/// The tweet's quote slot in the body: the quoted post when the answer hands
/// it over — its own author, text, warning and pictures at
/// [`QUOTED_MEDIA_WIDTH`] — and the address X built for it when it does not,
/// so a quote is never silently absent. Nothing when the tweet quotes nothing.
fn quote_html(tweet: &Value) -> String {
    let Some(quote) = tweet.pointer("/quoted_status_result/result") else {
        return quote_link(tweet);
    };
    let Some(quoted) = tweet_of(quote) else {
        return quote_link(tweet);
    };
    let Some(user) = user_of(quoted) else {
        return quote_link(tweet);
    };
    let name = display_name(user);
    let handle = screen_name(user).unwrap_or_default();
    let mut html = format!(
        "<blockquote style=\"border-left:4px solid #ccc;padding-left:10px;margin:10px 0;color:#555\"><strong>{}</strong> <span style=\"color:#666\">@{}</span><br/>{}",
        escape(&name),
        escape(&handle),
        escape(&tweet_text(quoted))
    );
    if let Some(warning) = content_warning(quote) {
        html.push_str(&format!("<p>{}</p>", escape(&warning)));
    }
    html.push_str(&pictures(quoted, Some(QUOTED_MEDIA_WIDTH)));
    html.push_str("</blockquote>");
    html
}

/// The quote slot when the quoted tweet cannot be read: a link to the address
/// X built for it (`TweetTombstone`, `TweetUnavailable`, a wrapper with no
/// payload), because a quote that cannot be read is still a quote the row must
/// show. Nothing when the answer carries no address either — that is a tweet
/// that quotes nothing, with no slot to fill.
fn quote_link(tweet: &Value) -> String {
    let Some(url) = tweet
        .pointer("/legacy/quoted_status_permalink/expanded")
        .and_then(Value::as_str)
    else {
        return String::new();
    };
    format!("<p><a href=\"{}\">引用的帖子</a></p>", escape(url))
}

/// X's own content warning for the media of a tweet X wrapped, when X states
/// one.
///
/// The warning lives on the wrapper, beside the payload it marks — its title,
/// else its text — so it is read from the wrapper node and not from the tweet,
/// which never carries it. It is written as words rather than reproduced as X's
/// blur: the reader is in their own timeline, and what they are shown is the
/// same media X only blurs in a teaser.
fn content_warning(wrapped: &Value) -> Option<String> {
    let interstitial = wrapped.pointer("/mediaVisibilityResults/blurred_image_interstitial")?;
    let text = interstitial
        .pointer("/title/text")
        .or_else(|| interstitial.pointer("/text/text"))
        .and_then(Value::as_str)
        .filter(|text| !text.is_empty())?;
    Some(text.to_string())
}

/// Text escaped for the HTML this module builds.
///
/// `finish_entry` sanitises what comes out of here, but ammonia parses it
/// first: an unescaped `<` in a tweet would be read as markup rather than as
/// the tweet's own character.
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

/// The title, cut at `limit` characters.
fn truncate(text: &str, limit: usize) -> String {
    if text.chars().count() <= limit {
        return text.to_string();
    }
    let mut cut: String = text.chars().take(limit).collect();
    cut.push('…');
    cut
}

// --- One collection ---------------------------------------------------------

async fn collect(_canonical: &str) -> Result<ParsedFeed, FetchError> {
    // Before any request: with no cookie, X could only answer "unauthorized",
    // which would send the reader looking for a credential they have not been
    // asked for yet.
    let cookie = cookie().ok_or_else(|| FetchError::plain(NO_COOKIE))?;
    let csrf = cookie_value(&cookie, "ct0").ok_or_else(|| FetchError::plain(NO_CSRF))?;
    let bytes = answer(&cookie, csrf).await?;
    let value: Value = serde_json::from_slice(&bytes)
        .map_err(|e| FetchError::plain(format!("X's timeline answer did not parse: {e}")))?;
    feed_from(&value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    /// The credential snapshot is process-wide, so every test that touches it
    /// takes this: without it, a test asserting "no cookie is stored" would
    /// race one that had just stored one.
    fn credentials() -> std::sync::MutexGuard<'static, ()> {
        static LOCK: Mutex<()> = Mutex::new(());
        LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    const FIXTURE: &str = include_str!("../../testdata/x-home.json");
    const PAGE: &str = include_str!("../../testdata/x-page.html");
    const BUNDLE: &str = include_str!("../../testdata/x-bundle.js");

    /// The id the synthetic bundle carries beside the operation.
    const DERIVED_ID: &str = "f0RMer3333CCCC";

    /// The derivation is process-wide once a run has succeeded, so every test
    /// that exercises it takes this and starts from the compiled-in id.
    fn derivation() -> std::sync::MutexGuard<'static, ()> {
        static LOCK: Mutex<()> = Mutex::new(());
        LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn forget_the_derived_id() {
        *DERIVED_QUERY_ID
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
    }

    /// A local server that answers by path with a status and a body, and
    /// records the path of every request it was asked for.
    fn server(routes: Vec<(String, u16, String)>) -> (String, std::sync::Arc<Mutex<Vec<String>>>) {
        use std::io::{Read, Write};
        use std::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let seen = std::sync::Arc::new(Mutex::new(Vec::new()));
        let log = seen.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let mut request = Vec::new();
                let mut chunk = [0u8; 4096];
                // Read the whole request: a POST's body can arrive after its
                // head, and answering on the head alone would lose it.
                loop {
                    let read = stream.read(&mut chunk).unwrap_or(0);
                    if read == 0 {
                        break;
                    }
                    request.extend_from_slice(&chunk[..read]);
                    let Some(head_end) = find(&request, b"\r\n\r\n") else {
                        continue;
                    };
                    let head = String::from_utf8_lossy(&request[..head_end]).to_ascii_lowercase();
                    let body = head
                        .lines()
                        .find(|line| line.starts_with("content-length:"))
                        .and_then(|line| line.split(':').nth(1))
                        .and_then(|value| value.trim().parse::<usize>().ok())
                        .unwrap_or(0);
                    if request.len() >= head_end + 4 + body {
                        break;
                    }
                }
                let text = String::from_utf8_lossy(&request).to_string();
                let path = text.split_whitespace().nth(1).unwrap_or("/").to_string();
                log.lock().unwrap().push(path.clone());
                let (status, body) = routes
                    .iter()
                    .find(|(route, _, _)| *route == path)
                    .map(|(_, status, body)| (*status, body.clone()))
                    .unwrap_or((404, r#"{"errors":[{"message":"not found"}]}"#.to_string()));
                let reason = match status {
                    200 => "OK",
                    403 => "Forbidden",
                    404 => "Not Found",
                    _ => "",
                };
                let response = format!(
                    "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(response.as_bytes());
            }
        });
        (format!("http://{addr}"), seen)
    }

    /// The path the compiled-in id answers on, which a rotation makes a 404.
    fn compiled_route() -> String {
        format!("/i/api/graphql/{QUERY_ID}/{OPERATION}")
    }

    fn derived_route() -> String {
        format!("/i/api/graphql/{DERIVED_ID}/{OPERATION}")
    }

    /// A one-entry timeline, as a body the reader would recognise.
    fn timeline_body() -> String {
        answer_with(&[tweet_item("111", tweet("111", "author", "hello"))]).to_string()
    }

    /// The failure a result carries, without needing the feed half to be
    /// printable: `unwrap_err` would ask for `Debug` on a `ParsedFeed`.
    fn failure(result: Result<ParsedFeed, FetchError>) -> FetchError {
        match result {
            Ok(_) => panic!("expected a failure, got a feed"),
            Err(error) => error,
        }
    }

    fn answer() -> Value {
        serde_json::from_str(FIXTURE).expect("the captured answer parses")
    }

    fn feed() -> ParsedFeed {
        feed_from(&answer()).expect("the captured answer is a feed")
    }

    /// A minimal answer carrying one item, for the cases the capture does not
    /// hold — built here rather than in the fixture, because it is a shape to
    /// be asserted and not a capture of anything.
    fn answer_with(items: &[Value]) -> Value {
        json!({"data": {"home": {"home_timeline_urt": {"instructions": [
            {"type": "TimelineAddEntries", "entries": items}
        ]}}}})
    }

    fn tweet_item(id: &str, tweet: Value) -> Value {
        json!({
            "entryId": format!("tweet-{id}"),
            "content": {"itemContent": {"tweet_results": {"result": tweet}}}
        })
    }

    /// A bare tweet: an id, an author, a time, and text.
    fn tweet(id: &str, handle: &str, text: &str) -> Value {
        json!({
            "__typename": "Tweet",
            "rest_id": id,
            "legacy": {
                "id_str": id,
                "full_text": text,
                "created_at": "Wed Oct 05 20:19:24 +0000 2022",
                "display_text_range": [0, text.chars().count()]
            },
            "core": {"user_results": {"result": {
                "core": {"name": "Some One", "screen_name": handle},
                "avatar": {"image_url": "https://pbs.twimg.com/profile_images/1/a_normal.jpg"}
            }}}
        })
    }

    // --- Reading a tweet through whatever X wrapped it in ------------------

    #[test]
    fn the_accessor_reads_a_tweet_out_of_every_shape_x_delivers() {
        // Bare `Tweet`: the shape the whole module was written against.
        let bare = tweet("111", "author", "hello");
        assert_eq!(tweet_of(&bare), Some(&bare));

        // `TweetWithVisibilityResults`, as measured on the live answer: the
        // payload sits under `tweet` and has no `__typename` of its own.
        let payload = json!({
            "rest_id": "222",
            "legacy": {"id_str": "222", "full_text": "wrapped"}
        });
        let wrapper = json!({
            "__typename": "TweetWithVisibilityResults",
            "mediaVisibilityResults": {
                "blurred_image_interstitial": {"title": {"text": "Content Warning: Graphic Content"}}
            },
            "tweet": payload
        });
        assert_eq!(tweet_of(&wrapper), Some(&payload));

        // The placeholders: no tweet to read, and no failure for lacking one.
        let tombstone = json!({
            "__typename": "TweetTombstone",
            "tombstone": {"tombstone": {
                "type": "TimelineTweetTombstone",
                "tombstoneInfo": {"text": "Log in to view"}
            }}
        });
        assert_eq!(tweet_of(&tombstone), None);
        assert_eq!(tweet_of(&json!({"__typename": "TweetUnavailable"})), None);
    }

    #[test]
    fn a_wrapped_timeline_item_is_an_entry_with_the_wrapped_tweets_address() {
        // The payload has no `__typename` of its own: the measured shape of a
        // tweet X wraps because its media is marked sensitive.
        let mut payload = tweet("333", "wrapped_author", "read through the wrapper");
        payload.as_object_mut().unwrap().remove("__typename");
        let wrapped = json!({
            "__typename": "TweetWithVisibilityResults",
            "mediaVisibilityResults": {},
            "tweet": payload
        });

        let feed = feed_from(&answer_with(&[
            tweet_item("333", wrapped),
            tweet_item("444", tweet("444", "other", "unaffected")),
        ]))
        .unwrap();

        assert_eq!(
            feed.entries.len(),
            2,
            "the wrapped item is collected exactly as an unwrapped one"
        );
        let entry = feed
            .entries
            .iter()
            .find(|entry| entry.guid.ends_with("/333"))
            .expect("the wrapped tweet is an entry");
        assert_eq!(
            entry.guid,
            "https://x.com/wrapped_author/status/333",
            "identity is the wrapped tweet's own address, not the wrapper's"
        );
        assert_eq!(entry.title, "read through the wrapper");
    }

    #[test]
    fn a_retweet_of_a_wrapped_tweet_is_the_original_with_the_retweeter_named() {
        let mut original = tweet("111", "author", "the original");
        original.as_object_mut().unwrap().remove("__typename");
        let wrapped = json!({"__typename": "TweetWithVisibilityResults", "tweet": original});
        let mut retweet = tweet("222", "reader", "reading this");
        retweet["legacy"]["retweeted_status_result"] = json!({"result": wrapped});

        let feed = feed_from(&answer_with(&[tweet_item("222", retweet)])).unwrap();

        assert_eq!(feed.entries.len(), 1);
        let entry = &feed.entries[0];
        assert_eq!(
            entry.guid,
            "https://x.com/author/status/111",
            "the entry is the wrapped tweet, identified by its own address"
        );
        assert!(
            entry.content_html.contains("转推自 @reader"),
            "the retweeter is named: {}",
            entry.content_html
        );
        assert!(
            entry.content_html.contains("the original"),
            "the wrapped tweet's own text is what is shown"
        );
    }

    #[test]
    fn an_item_x_will_not_hand_over_yields_no_entry_and_the_collection_stands() {
        // A placeholder, and a wrapper carrying no payload: neither is a tweet,
        // and neither is allowed to fail the collection around them.
        let placeholder = json!({
            "__typename": "TweetTombstone",
            "tombstone": {"tombstone": {
                "type": "TimelineTweetTombstone",
                "tombstoneInfo": {"text": "Log in to view"}
            }}
        });
        let empty_wrapper = json!({"__typename": "TweetWithVisibilityResults"});
        let feed = feed_from(&answer_with(&[
            tweet_item("111", placeholder),
            tweet_item("222", empty_wrapper),
            tweet_item("333", tweet("333", "author", "still here")),
        ]))
        .unwrap();

        assert_eq!(
            feed.entries.len(),
            1,
            "one item's loss, not the timeline's"
        );
        assert!(feed.entries[0].guid.ends_with("/333"));
    }

    #[test]
    fn the_captured_answer_is_read_into_one_entry_per_tweet() {
        let feed = feed();
        assert_eq!(feed.title, "X 首页时间线");
        assert_eq!(feed.site_url.as_deref(), Some("https://x.com/home"));
        assert_eq!(
            feed.entries.len(),
            24,
            "the capture holds 24 tweets among promoted slots, a conversation \
             module and a cursor"
        );
    }

    #[test]
    fn items_that_carry_no_tweet_are_not_entries() {
        let mut ids: Vec<String> = answer()["data"]["home"]["home_timeline_urt"]["instructions"][0]
            ["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item["entryId"].as_str().unwrap().to_string())
            .collect();
        assert!(ids.iter().any(|id| id.starts_with("promoted-")));
        assert!(ids.iter().any(|id| id.starts_with("home-")));
        assert!(ids.iter().any(|id| id.starts_with("cursor-")));
        ids.retain(|id| id.starts_with("tweet-"));
        assert_eq!(feed().entries.len(), ids.len());

        let feed = feed();
        for entry in &feed.entries {
            assert!(
                entry.link.as_deref().is_some_and(|link| link.starts_with("https://x.com/")),
                "{} has no status address",
                entry.title
            );
        }
    }

    #[test]
    fn an_entry_is_identified_by_the_status_address_it_stands_for() {
        // The capture's one retweet: identified by the tweet it retweets, so a
        // tweet and a retweet of it are the same stored entry.
        let feed = feed();
        let retweet = feed
            .entries
            .iter()
            .find(|entry| entry.guid.contains("2130597433419903261"))
            .expect("the retweeted tweet is an entry");
        assert_eq!(
            retweet.guid,
            retweet.link.as_deref().unwrap(),
            "identity and link are one address"
        );
        assert!(
            retweet.content_html.contains("转推自 @"),
            "a retweet names who retweeted it: {}",
            retweet.content_html
        );
    }

    #[test]
    fn a_tweet_and_a_retweet_of_it_are_one_entry() {
        // Not in the capture, so it is built: the two items of one answer that
        // stand for the same tweet.
        let original = tweet("111", "author", "the original");
        let mut retweet = tweet("222", "reader", "reading this");
        retweet["legacy"]["retweeted_status_result"] = json!({"result": original});
        let feed = feed_from(&answer_with(&[
            tweet_item("222", retweet),
            tweet_item("111", tweet("111", "author", "the original")),
        ]))
        .unwrap();

        let ids: std::collections::HashSet<&str> =
            feed.entries.iter().map(|entry| entry.guid.as_str()).collect();
        assert_eq!(
            ids.len(),
            1,
            "the retweet and the tweet it retweets are one row: {ids:?}"
        );
        assert!(ids.contains("https://x.com/author/status/111"));
    }

    #[test]
    fn two_different_tweets_are_two_entries() {
        let feed = feed_from(&answer_with(&[
            tweet_item("111", tweet("111", "a", "one")),
            tweet_item("222", tweet("222", "b", "two")),
        ]))
        .unwrap();
        assert_eq!(feed.entries.len(), 2);
        assert_ne!(feed.entries[0].guid, feed.entries[1].guid);
    }

    #[test]
    fn an_entry_is_dated_by_when_the_tweet_was_posted() {
        // The first tweet of the capture, and the entry it became: the stored
        // time is the tweet's own `created_at`, read as the instant it states.
        let captured = answer();
        let items = captured["data"]["home"]["home_timeline_urt"]["instructions"][0]["entries"]
            .as_array()
            .unwrap();
        let item = items
            .iter()
            .find(|item| item["entryId"].as_str().is_some_and(|id| id.starts_with("tweet-")))
            .unwrap();
        let tweet = &item["content"]["itemContent"]["tweet_results"]["result"];
        let posted = published_at(tweet).expect("a publication time");

        let expected = chrono::DateTime::parse_from_str(
            tweet["legacy"]["created_at"].as_str().unwrap(),
            "%a %b %d %H:%M:%S %z %Y",
        )
        .unwrap()
        .with_timezone(&chrono::Utc)
        .to_rfc3339();
        assert_eq!(posted, expected);

        let id = tweet["rest_id"].as_str().unwrap();
        let captured_feed = feed();
        let entry = captured_feed
            .entries
            .iter()
            .find(|entry| entry.guid.ends_with(&format!("/{id}")))
            .expect("the tweet is an entry");
        assert_eq!(entry.published_at.as_deref(), Some(posted.as_str()));
    }

    #[test]
    fn the_title_is_the_text_cut_at_eighty_characters() {
        let feed = feed();
        let long = feed
            .entries
            .iter()
            .max_by_key(|entry| entry.title.chars().count())
            .unwrap();
        assert!(
            long.title.chars().count() <= 81,
            "eighty characters and the ellipsis: {}",
            long.title.chars().count()
        );
        for entry in &feed.entries {
            assert!(
                entry.title.chars().count() <= 81,
                "{} is longer than the title allows",
                entry.title.chars().count()
            );
        }
    }

    #[test]
    fn the_snippet_is_the_tweet_text() {
        let feed = feed();
        for entry in &feed.entries {
            // The snippet is the opening of the tweet's own text now, not the
            // author line, so it shares its text with the title.
            // Whitespace-insensitive: title is the first eighty characters,
            // the snippet is the text cut at a word boundary, so one is a
            // prefix of the other once spaces and newlines are ignored.
            let norm = |s: &str| s.chars().filter(|c| !c.is_whitespace()).collect::<String>();
            // Title is the first eighty characters plus an ellipsis; the
            // snippet is the same text cut at a word boundary, so one is a
            // prefix of the other once whitespace and the ellipsis go.
            let title_text = entry.title.trim_end_matches('…');
            assert!(
                norm(title_text).starts_with(&norm(&entry.excerpt))
                    || norm(&entry.excerpt).starts_with(&norm(title_text)),
                "snippet and title are both drawn from the tweet text: {:?} vs {:?}",
                entry.excerpt,
                entry.title
            );
        }
    }

    #[test]
    fn a_tweet_with_a_picture_is_covered_by_the_picture() {
        let feed = feed();
        let picture = feed
            .entries
            .iter()
            .find(|entry| {
                entry
                    .image_url
                    .as_deref()
                    .is_some_and(|url| url.contains("pbs.twimg.com/media"))
            })
            .expect("the capture holds a tweet with a photograph");
        assert!(
            picture.content_html.contains("pbs.twimg.com/media"),
            "the cover is the picture the body opens with"
        );
    }

    #[test]
    fn a_tweet_without_a_picture_is_covered_by_the_avatar() {
        let feed = feed();
        let plain = feed
            .entries
            .iter()
            .find(|entry| {
                entry
                    .image_url
                    .as_deref()
                    .is_some_and(|url| url.contains("profile_images"))
            })
            .expect("the capture holds a text-only tweet");
        // The cover is the author's avatar even though the body carries no
        // image of its own.
        assert!(
            plain.content_html.find("<table").is_none(),
            "no author row in the body: {}",
            plain.title
        );
    }

    #[test]
    fn a_quoted_picture_never_becomes_the_rows_cover() {
        // The quoted picture is in the body — last, inside the quote — so the
        // cover rule is unmoved: the quoting tweet's own picture when it has
        // one, its author's avatar when it does not.
        let mut quoting = tweet("111", "author", "mine and theirs");
        quoting["legacy"]["extended_entities"]["media"] = json!([
            {"type": "photo", "media_url_https": "https://pbs.twimg.com/media/own-picture.jpg"}
        ]);
        let mut quoted = tweet("333", "quoted_author", "theirs");
        quoted["legacy"]["extended_entities"]["media"] = json!([
            {"type": "photo", "media_url_https": "https://pbs.twimg.com/media/quoted-picture.jpg"}
        ]);
        quoting["quoted_status_result"]["result"] = json!({
            "__typename": "TweetWithVisibilityResults",
            "tweet": quoted
        });

        let feed = feed_from(&answer_with(&[tweet_item("111", quoting)])).unwrap();
        let entry = &feed.entries[0];
        assert_eq!(
            entry.image_url.as_deref(),
            Some("https://pbs.twimg.com/media/own-picture.jpg"),
            "the quoting tweet's own picture is the cover"
        );
        assert_eq!(
            entry.title, "mine and theirs",
            "quoting a picture does not change the title"
        );
        assert!(
            entry.content_html.contains("quoted-picture.jpg"),
            "the quoted picture is still in the body: {}",
            entry.content_html
        );

        // Nothing of its own to cover with: the avatar, not what it quotes.
        let mut bare = tweet("222", "author", "theirs only");
        let mut quoted = tweet("444", "quoted_author", "theirs");
        quoted["legacy"]["extended_entities"]["media"] = json!([
            {"type": "photo", "media_url_https": "https://pbs.twimg.com/media/quoted-picture.jpg"}
        ]);
        bare["quoted_status_result"]["result"] = quoted;

        let feed = feed_from(&answer_with(&[tweet_item("222", bare)])).unwrap();
        let entry = &feed.entries[0];
        let cover = entry.image_url.as_deref().expect("the avatar stands in");
        assert!(
            cover.contains("profile_images"),
            "the cover is the avatar, not the quoted picture: {cover}"
        );
    }

    #[test]
    fn the_body_carries_no_author_row() {
        let feed = feed();
        for entry in &feed.entries {
            // The author row is no longer embedded in the body: the author is
            // a field of the entry and shown by the list and the pane instead.
            assert!(
                !entry.content_html.contains("<table"),
                "the first image decides the cover, so it comes first: {}",
                entry.title
            );
        }
    }

    // --- Give the quoted post its content ---------------------------------

    #[test]
    fn a_quoted_picture_is_drawn_narrower_than_the_quoting_tweets_own() {
        let mut quoting = tweet("111", "author", "look at this");
        quoting["legacy"]["extended_entities"]["media"] = json!([
            {"type": "photo", "media_url_https": "https://pbs.twimg.com/media/own-picture.jpg"}
        ]);
        let mut quoted = tweet("333", "quoted_author", "the quoted post");
        quoted["legacy"]["extended_entities"]["media"] = json!([
            {"type": "photo", "media_url_https": "https://pbs.twimg.com/media/quoted-picture.jpg"}
        ]);
        quoting["quoted_status_result"]["result"] = json!({
            "__typename": "TweetWithVisibilityResults",
            "tweet": quoted
        });

        let feed = feed_from(&answer_with(&[tweet_item("111", quoting)])).unwrap();
        let body = &feed.entries[0].content_html;

        let images: Vec<&str> = body.split("<img").skip(1).collect();
        assert_eq!(
            images.len(),
            2,
            "the quoting tweet's picture and the quoted one, no avatar in the body: {body}"
        );
        assert!(
            !images[0].contains("width="),
            "the quoting tweet's own picture keeps the body's full width: {}",
            images[0]
        );
        assert!(
            images[1].contains(&format!("width=\"{QUOTED_MEDIA_WIDTH}\"")),
            "the quoted picture is drawn narrower: {}",
            images[1]
        );
        assert!(
            body.find("<strong>").unwrap() < body.rfind("<img").unwrap(),
            "the quoted picture comes after its author line: {body}"
        );
    }

    #[test]
    fn a_quoted_video_shows_its_poster_and_a_link_to_the_best_mp4() {
        let mut quoting = tweet("111", "author", "watch this");
        let mut quoted = tweet("333", "videographer", "the quoted video");
        quoted["legacy"]["extended_entities"]["media"] = json!([
            {
                "type": "video",
                "media_url_https": "https://pbs.twimg.com/media/quoted-poster.jpg",
                "video_info": {"variants": [
                    {"content_type": "application/x-mpegURL", "url": "https://video.twimg.com/playlist.m3u8"},
                    {"content_type": "video/mp4", "url": "https://video.twimg.com/low.mp4", "bitrate": 832000},
                    {"content_type": "video/mp4", "url": "https://video.twimg.com/high.mp4", "bitrate": 2176000}
                ]}
            }
        ]);
        quoting["quoted_status_result"]["result"] = json!({
            "__typename": "TweetWithVisibilityResults",
            "tweet": quoted
        });

        let feed = feed_from(&answer_with(&[tweet_item("111", quoting)])).unwrap();
        let body = &feed.entries[0].content_html;

        let quote = body
            .split("<blockquote")
            .nth(1)
            .expect("the quote block is in the body");
        assert!(
            quote.contains("https://pbs.twimg.com/media/quoted-poster.jpg"),
            "the poster is the picture: {quote}"
        );
        assert!(
            quote.contains("href=\"https://video.twimg.com/high.mp4\""),
            "the link opens the highest-bitrate mp4: {quote}"
        );
        assert!(
            !quote.contains("low.mp4") && !quote.contains("m3u8"),
            "one link, the best one: {quote}"
        );
        assert!(
            !body.contains("<video"),
            "poster plus a link, never an embedded player: {body}"
        );
    }

    #[test]
    fn a_quote_x_warns_about_carries_its_warning_next_to_the_media() {
        // The measured wrapper: home-timeline item
        // `tweet-2130668085447369179` quoting @tokyo_feng, whose video X
        // labels "Graphic Content" — delivered as TweetWithVisibilityResults
        // with the warning on the wrapper and the payload tweet carrying no
        // `__typename` of its own.
        let mut quoting = tweet(
            "2130668085447369179",
            "wangju_zhi_an",
            "王局志安: a quoting post",
        );
        let mut quoted = tweet("2130668128567615478", "tokyo_feng", "the quoted post");
        quoted["legacy"]["extended_entities"]["media"] = json!([
            {
                "type": "video",
                "media_url_https": "https://pbs.twimg.com/media/graphic-poster.jpg",
                "video_info": {"variants": [
                    {"content_type": "video/mp4", "url": "https://video.twimg.com/graphic.mp4", "bitrate": 832000}
                ]}
            }
        ]);
        quoted.as_object_mut().unwrap().remove("__typename");
        quoting["quoted_status_result"]["result"] = json!({
            "__typename": "TweetWithVisibilityResults",
            "mediaVisibilityResults": {
                "blurred_image_interstitial": {"title": {"text": "Content Warning: Graphic Content"}}
            },
            "tweet": quoted
        });

        let feed = feed_from(&answer_with(&[tweet_item("2130668085447369179", quoting)])).unwrap();
        let body = &feed.entries[0].content_html;

        let warning_at = body
            .find("Content Warning: Graphic Content")
            .expect("the warning is in the body");
        let poster_at = body
            .find("https://pbs.twimg.com/media/graphic-poster.jpg")
            .expect("the quoted poster is in the body");
        assert!(
            body[..warning_at].contains("<blockquote"),
            "the warning travels inside the quote: {body}"
        );
        assert!(
            warning_at < poster_at,
            "the warning is stated before the media it warns about: {body}"
        );
    }

    #[test]
    fn the_warning_falls_back_to_the_interstitials_own_text() {
        let mut quoting = tweet("111", "author", "quoting something marked");
        let quoted = tweet("333", "quoted_author", "the quoted post");
        quoting["quoted_status_result"]["result"] = json!({
            "__typename": "TweetWithVisibilityResults",
            "mediaVisibilityResults": {
                "blurred_image_interstitial": {"text": {"text": "Sensitive content"}}
            },
            "tweet": quoted
        });

        let feed = feed_from(&answer_with(&[tweet_item("111", quoting)])).unwrap();
        assert!(
            feed.entries[0].content_html.contains("Sensitive content"),
            "{}",
            feed.entries[0].content_html
        );
    }

    #[test]
    fn a_quote_that_cannot_be_read_is_a_link_to_the_address_the_answer_carries() {
        // Signed out, an age-restricted quoted post: X answers the quote as a
        // tombstone carrying only "log in to view", and leaves the address it
        // built for it on the quoting tweet.
        let mut quoting = tweet("111", "author", "quoting something age-restricted");
        quoting["quoted_status_result"]["result"] = json!({
            "__typename": "TweetTombstone",
            "tombstone": {"tombstone": {
                "type": "TimelineTweetTombstone",
                "tombstoneInfo": {"text": "Log in to view"}
            }}
        });
        quoting["legacy"]["quoted_status_permalink"] = json!({
            "url": "https://t.co/abc",
            "expanded": "https://twitter.com/tokyo_feng/status/999",
            "display": "twitter.com/tokyo_feng/status/999"
        });

        let feed = feed_from(&answer_with(&[tweet_item("111", quoting)])).unwrap();
        let body = &feed.entries[0].content_html;

        assert!(
            body.contains("href=\"https://twitter.com/tokyo_feng/status/999\""),
            "the link is the address the answer carried: {body}"
        );
        assert!(body.contains("引用的帖子"), "labelled as a quote: {body}");
        assert!(
            !body.contains("<blockquote"),
            "no quoted text to show, so no quote block: {body}"
        );
        assert!(
            !body.contains("Log in to view"),
            "the tombstone's own words are not the quote: {body}"
        );
    }

    #[test]
    fn a_retweet_of_a_wrapped_tweet_states_the_warning_the_wrapper_carries() {
        // The wrapper sits around the tweet the entry stands for, not around the
        // retweet: the warning belongs to the retweeted media, and reading it
        // off the retweet itself would find nothing.
        let mut original = tweet("111", "author", "the retweeted post");
        original["legacy"]["extended_entities"]["media"] = json!([
            {"type": "photo", "media_url_https": "https://pbs.twimg.com/media/graphic.jpg"}
        ]);
        original.as_object_mut().unwrap().remove("__typename");
        let wrapped = json!({
            "__typename": "TweetWithVisibilityResults",
            "mediaVisibilityResults": {
                "blurred_image_interstitial": {"title": {"text": "Content Warning: Graphic Content"}}
            },
            "tweet": original
        });
        let mut retweet = tweet("222", "reader", "reading this");
        retweet["legacy"]["retweeted_status_result"] = json!({"result": wrapped});

        let feed = feed_from(&answer_with(&[tweet_item("222", retweet)])).unwrap();
        let body = &feed.entries[0].content_html;

        let warning_at = body
            .find("Content Warning: Graphic Content")
            .expect("the wrapper's warning reaches the entry");
        let poster_at = body
            .find("https://pbs.twimg.com/media/graphic.jpg")
            .expect("the wrapped tweet's picture is shown");
        assert!(
            warning_at < poster_at,
            "the warning is stated before the media it warns about: {body}"
        );
        assert!(
            body[..warning_at].contains("转推自 @reader"),
            "the retweeter is named before the warning: {body}"
        );
        assert!(
            !body.contains("<blockquote"),
            "a retweet is not a quote: {body}"
        );
    }

    #[test]
    fn a_tweet_that_quotes_nothing_has_no_quote_block() {
        let feed = feed_from(&answer_with(&[
            tweet_item("111", tweet("111", "author", "just a tweet")),
        ]))
        .unwrap();
        let body = &feed.entries[0].content_html;

        assert!(!body.contains("<blockquote"), "{body}");
        assert!(!body.contains("引用的帖子"), "{body}");
    }

    // --- Pin the shapes and confirm nothing else moved ----------------------

    #[tokio::test]
    async fn a_collection_with_no_cookie_fails_before_it_sends_anything() {
        let _guard = credentials();
        set_cookie(None);

        let error = failure(collect("timeline://x.com/home").await);

        assert!(
            error.message.contains("none is stored"),
            "{}",
            error.message
        );
        assert!(
            error.message.contains("X timeline"),
            "the message names where the cookie is stored: {}",
            error.message
        );
        assert_eq!(error.status, None, "nothing was requested");
    }

    #[tokio::test]
    async fn a_cookie_without_ct0_is_refused_by_name() {
        let _guard = credentials();
        set_cookie(Some("auth_token=abc".to_string()));

        let error = failure(collect("timeline://x.com/home").await);

        assert!(error.message.contains("ct0"), "{}", error.message);
        assert_eq!(error.status, None, "nothing was requested");
    }

    #[test]
    fn an_answer_with_no_item_is_a_failure_that_says_so() {
        let empty = answer_with(&[]);
        let error = failure(feed_from(&empty));
        assert!(
            error.message.contains("no timeline item"),
            "{}",
            error.message
        );
        assert_eq!(error.status, None, "not an upstream refusal");
    }

    #[test]
    fn an_answer_that_cannot_be_read_names_what_x_said() {
        let refused = json!({"errors": [{"message": "Unauthorized"}]});
        let error = failure(feed_from(&refused));
        assert!(error.message.contains("Unauthorized"), "{}", error.message);
    }

    #[test]
    fn the_cookie_is_read_as_a_header_value() {
        assert_eq!(
            cookie_value("auth_token=abc; ct0=the-token", "ct0"),
            Some("the-token")
        );
        assert_eq!(cookie_value("auth_token=abc", "ct0"), None);
        assert_eq!(cookie_value("ct0=", "ct0"), None, "empty is not a token");
    }

    #[test]
    fn the_title_never_splits_a_character() {
        assert_eq!(truncate("short", 80), "short");
        assert_eq!(truncate("一二三四五", 3), "一二三…");
    }

    /// Task 1.2's test: the snapshot is what the save path sets and the next
    /// read sees. It lives here because the snapshot does.
    #[test]
    fn a_snapshot_set_by_one_call_is_what_a_later_read_sees() {
        let _guard = credentials();
        set_cookie(None);
        assert_eq!(cookie(), None, "nothing has stored a cookie yet");

        set_cookie(Some("auth_token=abc; ct0=xyz".to_string()));
        assert_eq!(
            cookie().as_deref(),
            Some("auth_token=abc; ct0=xyz"),
            "a collection must read what the save path set"
        );

        set_cookie(None);
        assert_eq!(cookie(), None, "a cleared field must not be sent");
    }

    // --- Re-derivation ------------------------------------------------------

    #[test]
    fn the_page_fixture_lists_the_scripts_that_load() {
        let urls = script_urls(PAGE, "http://fixture.example");
        assert_eq!(
            urls,
            vec![
                // In load order: the root-relative address and the relative
                // one are resolved against the host that served the page, the
                // absolute one is kept as written. The inline script and the
                // URL that is not JavaScript are not script addresses at all.
                "http://fixture.example/x-web/entry-client.js".to_string(),
                "https://abs.twimg.com/x-web/x-web/vendor.js".to_string(),
                "http://fixture.example/x-web/manifest.js".to_string(),
            ],
            "{urls:?}"
        );
    }

    #[test]
    fn the_query_id_is_the_one_beside_the_operation() {
        let found = query_id_in(BUNDLE).expect("the operation is in the bundle");
        assert_eq!(
            found, DERIVED_ID,
            "not the id belonging to whichever operation was written first"
        );
    }

    #[test]
    fn the_query_id_is_found_when_the_name_comes_first() {
        // The other order X writes an operation in: the id follows the name,
        // so the nearest id *before* it belongs to the previous operation.
        let bundle = r#"
var a={queryId:"previous000001",operationName:"SomethingElse"};
var b={operationName:"HomeLatestTimeline",variables:{count:20},queryId:"thisOne000002"};
"#;
        assert_eq!(query_id_in(bundle).as_deref(), Some("thisOne000002"));
    }

    #[test]
    fn a_query_id_far_from_the_operation_is_not_guessed() {
        let filler = "x".repeat(900);
        let bundle = format!(
            "var a={{queryId:\"nowhere000001\",operationName:\"Other\"}};{filler}var b={{operationName:\"{OPERATION}\"}};"
        );
        assert_eq!(
            query_id_in(&bundle),
            None,
            "an id written a page away is not this operation's"
        );
    }

    #[tokio::test]
    async fn a_rotated_query_id_is_re_derived_once_and_then_remembered() {
        let _guard = derivation();
        forget_the_derived_id();

        let (host, seen) = server(vec![
            ("/home".to_string(), 200, PAGE.to_string()),
            (
                "/x-web/entry-client.js".to_string(),
                200,
                BUNDLE.to_string(),
            ),
            (
                compiled_route(),
                404,
                format!(r#"{{"errors":[{{"message":"No query found by id: {QUERY_ID}"}}]}}"#),
            ),
            (derived_route(), 200, timeline_body()),
        ]);

        let first = answer_at("auth_token=a; ct0=b", "b", &host)
            .await
            .expect("the derived id answers");
        assert!(serde_json::from_slice::<Value>(&first).is_ok());
        assert_eq!(
            *seen.lock().unwrap(),
            vec![
                compiled_route(),
                "/home".to_string(),
                "/x-web/entry-client.js".to_string(),
                derived_route(),
            ],
            "one refusal, one derivation, one retry"
        );

        answer_at("auth_token=a; ct0=b", "b", &host)
            .await
            .expect("the remembered id answers");
        assert_eq!(
            seen.lock().unwrap().len(),
            5,
            "the derived id is used from memory: no second page or bundle fetch"
        );
    }

    #[tokio::test]
    async fn a_refused_cookie_does_not_send_the_source_to_xs_front_end() {
        let _guard = derivation();
        forget_the_derived_id();

        let (host, seen) = server(vec![(
            compiled_route(),
            403,
            r#"{"errors":[{"message":"Unauthorized"}]}"#.to_string(),
        )]);

        let error = answer_at("auth_token=a; ct0=b", "b", &host)
            .await
            .unwrap_err();

        assert_eq!(error.status, Some(403));
        assert_eq!(
            seen.lock().unwrap().len(),
            1,
            "a credential refusal is not a rotation: no bundle was fetched"
        );
    }

    #[tokio::test]
    async fn a_derivation_that_finds_nothing_fails_with_the_original_status() {
        let _guard = derivation();
        forget_the_derived_id();

        // A page whose bundle does not name the operation: the compiled-in id
        // stays in force and its own failure is what the reader sees.
        let page = r#"<html><body><script src="/bundle.js"></script></body></html>"#;
        let bundle = r#"var a={queryId:\"someOtherId\",operationName:\"SomethingElse\"};"#;
        let (host, seen) = server(vec![
            ("/home".to_string(), 200, page.to_string()),
            ("/bundle.js".to_string(), 200, bundle.to_string()),
            (
                compiled_route(),
                404,
                format!(r#"{{"errors":[{{"message":"No query found by id: {QUERY_ID}"}}]}}"#),
            ),
        ]);

        let error = answer_at("auth_token=a; ct0=b", "b", &host)
            .await
            .unwrap_err();

        assert_eq!(error.status, Some(404), "{}", error.message);
        assert!(error.message.contains("No query found"), "{}", error.message);
        assert_eq!(seen.lock().unwrap().len(), 3);
        assert_eq!(current_query_id(), QUERY_ID, "nothing was remembered");
    }
}
