//! The translation queue: which entries are eligible, what is asked of the
//! provider, and how results come back into the library.
//!
//! Selection is a query over row state (`db::translation_candidates`), not an
//! event: a repeated fetch leaves an already-translated row unchanged, so it
//! costs nothing. What may be sent is bounded by the rows the list has loaded —
//! the caller passes their ids — so the queue translates what the reader can
//! see and never drains the library behind them. Language eligibility is
//! decided here because SQLite cannot count characters. What the batch writes is
//! always a pair — title and excerpt — together with the source text it was
//! translated from, so a publisher's later edit is visible as an inequality on
//! the next selection.

use crate::db::{self, TranslationCandidate};
use crate::fetch::{self, FetchError};
use crate::reader::SharedConn;
use rusqlite::Connection;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::{Mutex, MutexGuard};

/// Entries one request may carry.
///
/// Five rather than twenty — measured, not guessed. What a batch costs is its
/// *output*, and translation answers run long: a reasoning model spent about
/// 3,000 of a 4,096-token budget thinking about five entries and blew the
/// whole budget at twenty (`finish: length`, no content — a silent nothing),
/// an 8B model answered twenty in seconds but dropped `excerpt_zh` from
/// seventeen of them, and a 24B model wrote `title` where the schema says
/// `title_zh`. At five, every model tried returned a complete pair per entry
/// in 1–4 s, which is also what keeps the call inside the 20 s
/// [`crate::fetch::FETCH_TIMEOUT`] it shares with feed fetching. The price is
/// more requests — four for twenty entries — each small enough to finish, and
/// a partial failure costs one fifth of the work.
pub const BATCH_SIZE: usize = 5;

/// The share of *letters* that must be Han characters for a text to count as
/// already Chinese. Low because Chinese prose carries Latin names inside it —
/// products, repositories, people — while English prose that quotes a Chinese
/// phrase carries far fewer Han characters than it has letters.
const CHINESE_RATIO_PERCENT: u32 = 30;

/// A Han ideograph, in the blocks RSS text draws on: the unified ideographs,
/// extension A, the compatibility ideographs and the supplementary-plane
/// extensions with the compatibility supplement.
fn is_han(ch: char) -> bool {
    matches!(
        ch as u32,
        0x4E00..=0x9FFF | 0x3400..=0x4DBF | 0xF900..=0xFAFF | 0x20000..=0x2FA1F
    )
}

/// Whether a text is already Chinese and therefore needs no translation.
///
/// The ratio is over the characters that carry a language — Han against Han
/// plus other letters — so figures, currency and math symbols and emoji count
/// for neither side. That matters: a Chinese price quote (`金价 $3636.99/盎司
/// (782.3 元/克)`) is mostly digits and punctuation, and a Chinese article
/// naming `Birch and Swinnerton-Dyer` and `openai/math` carries a lot of Latin
/// letters; counting those as evidence of English sent both to a provider whose
/// prompt copies Chinese through unchanged, which stored a "translation"
/// identical to the original.
///
/// Kana or hangul anywhere in the text means Japanese or Korean however many
/// Han characters it shares with Chinese, so those scripts veto the Han count
/// outright. An empty or letterless text is not Chinese: it gets sent, and
/// the worst case is a call whose result changes nothing.
pub fn is_chinese(text: &str) -> bool {
    let (mut han, mut kana, mut hangul, mut other) = (0u32, 0u32, 0u32, 0u32);
    for ch in text.chars() {
        match ch as u32 {
            0x3040..=0x30FF => kana += 1,
            0xAC00..=0xD7AF => hangul += 1,
            _ if is_han(ch) => han += 1,
            _ if ch.is_alphabetic() => other += 1,
            // Digits, punctuation, currency and math symbols, emoji: no
            // language evidence, so neither side of the ratio counts them.
            _ => {}
        }
    }
    if kana > 0 || hangul > 0 {
        return false;
    }
    let total = han + other;
    total > 0 && han * 100 > total * CHINESE_RATIO_PERCENT
}

/// Ids awaiting a provider response, so a second batch started while the
/// first is still on the wire does not send the same entries again.
///
/// One instance per library — managed by the application, constructed fresh
/// by each test — because the set is keyed by entry id and two databases in
/// one process (a test beside another, or a second installation) would
/// otherwise see each other's claims. In memory on purpose: after a crash
/// the entries are still `NULL`, so the next selection re-derives everything
/// and loses nothing but one duplicate call.
pub struct Flight(Mutex<HashSet<i64>>);

impl Default for Flight {
    fn default() -> Self {
        Self(Mutex::new(HashSet::new()))
    }
}

impl Flight {
    fn lock(&self) -> MutexGuard<'_, HashSet<i64>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn claim(&self, ids: &[i64]) -> InFlight<'_> {
        let mut set = self.lock();
        set.extend(ids.iter().copied());
        InFlight {
            flight: self,
            ids: ids.to_vec(),
        }
    }
}

/// Removes its ids from the in-flight set however the batch ends — success,
/// provider failure, or a cancelled future — so a dropped call cannot wedge
/// an entry out of the queue for the rest of the session.
struct InFlight<'a> {
    flight: &'a Flight,
    ids: Vec<i64>,
}

impl Drop for InFlight<'_> {
    fn drop(&mut self) {
        let mut set = self.flight.lock();
        for id in &self.ids {
            set.remove(id);
        }
    }
}

/// One row the batch changed, in the shape the frontend needs to show it
/// without reading the list again: the translation now stored, or two `None`s
/// for a row whose stale translation was cleared because its source turned
/// out to be Chinese already. Reporting the clear matters as much as the
/// write — a row left showing a translation of text the publisher replaced
/// would be wrong until the next unrelated reload.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct WrittenTranslation {
    pub id: i64,
    pub title_zh: Option<String>,
    pub excerpt_zh: Option<String>,
}

/// What one round of the queue did, and whether anything is still waiting.
///
/// `pending` is what an empty `written` could not say on its own: "the queue
/// is clean" and "this round produced nothing" both used to arrive as an
/// empty list, so one failed round — a 429, a timeout, a model that answered
/// with the wrong keys — ended the cycle and stranded the rest of a freshly
/// fetched feed until the reader happened to reload. The caller can now tell
/// a finished queue from a failed round and retry only the latter.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BatchOutcome {
    pub written: Vec<WrittenTranslation>,
    pub pending: bool,
}

impl BatchOutcome {
    fn nothing_pending() -> Self {
        Self {
            written: Vec::new(),
            pending: false,
        }
    }
}

/// The entries this batch sends: eligible, not already in flight, at most
/// `BATCH_SIZE`, in the list's own order — plus the rows it cleared without
/// sending, and whether an eligible entry is left over.
///
/// `ids` is the loaded list (plus the open entry); nothing outside it is ever
/// selected, so `more` and every count derived from it describe that set alone.
///
/// A stored translation over text that is already Chinese is cleared here
/// rather than sent: the text itself says it needs no translation, and
/// clearing keeps the eligibility predicate — which reads the text, not a flag
/// — the single source of truth.
///
/// That pass reads every loaded row that holds a translation, not just the
/// candidates, because the row it exists for is invisible to the candidate
/// query: a model that answered a Chinese entry by copying it through stored a
/// pair whose fingerprint matches the source, which is exactly what the
/// candidate predicate treats as finished. Without this pass such a pair lives
/// on for good, and the reading pane keeps drawing the translated excerpt and
/// the grey original one on top of each other.
fn select(
    conn: &Connection,
    flight: &Flight,
    ids: &[i64],
) -> Result<(Vec<TranslationCandidate>, Vec<WrittenTranslation>, bool), rusqlite::Error> {
    let mut cleared = Vec::new();
    for held in db::translated_entries(conn, ids)? {
        if is_chinese(&format!("{} {}", held.title, held.excerpt)) {
            db::clear_translation(conn, held.id)?;
            cleared.push(WrittenTranslation {
                id: held.id,
                title_zh: None,
                excerpt_zh: None,
            });
        }
    }
    let retired: HashSet<i64> = cleared.iter().map(|w| w.id).collect();

    let candidates = db::translation_candidates(conn, ids)?;
    let claimed = flight.lock();
    let mut selected = Vec::new();
    let mut more = false;
    for candidate in candidates {
        if claimed.contains(&candidate.id) || retired.contains(&candidate.id) {
            continue;
        }
        if is_chinese(&format!("{} {}", candidate.title, candidate.excerpt)) {
            continue;
        }
        if selected.len() >= BATCH_SIZE {
            // Checked before pushing, so this one is the proof that an
            // eligible entry was left over — `pending` is built from it.
            more = true;
            break;
        }
        selected.push(candidate);
    }
    Ok((selected, cleared, more))
}

/// What the reader is asked for, in one sentence the model cannot misread
/// as a summary request: a JSON array in, a JSON array out, ids preserved,
/// Chinese copied through unchanged.
const SYSTEM_PROMPT: &str = "You translate RSS entry titles and excerpts into \
Simplified Chinese. You receive a JSON array of objects with id, title and \
excerpt. Reply with ONLY a JSON array of objects carrying the same id plus \
title_zh and excerpt_zh — no prose, no markdown, no code fences. If an item \
is already in Simplified Chinese, copy its text unchanged. Preserve the \
meaning and register of the original; keep proper nouns, product names, \
code and URLs recognizable.";

fn endpoint(base_url: &str) -> String {
    format!("{}/chat/completions", base_url.trim_end_matches('/'))
}

fn request_body(model: &str, items: &[TranslationCandidate]) -> String {
    let payload: Vec<Value> = items
        .iter()
        .map(|c| json!({ "id": c.id, "title": c.title, "excerpt": c.excerpt }))
        .collect();
    json!({
        "model": model,
        "temperature": 0,
        "max_tokens": 4096,
        "messages": [
            { "role": "system", "content": SYSTEM_PROMPT },
            { "role": "user", "content": serde_json::to_string(&payload).unwrap_or_default() },
        ],
    })
    .to_string()
}

/// One translated pair as the provider returned it.
struct Translated {
    id: i64,
    title_zh: String,
    excerpt_zh: String,
}

/// A model that wraps JSON in a fence is common enough to forgive; a
/// response that is not a JSON array of complete pairs is not, and every
/// item failing it is left untranslated — still `NULL`, still a candidate.
fn strip_fences(text: &str) -> &str {
    let trimmed = text.trim();
    let unfenced = trimmed
        .strip_prefix("```json")
        .or_else(|| trimmed.strip_prefix("```"))
        .unwrap_or(trimmed);
    unfenced.strip_suffix("```").unwrap_or(unfenced).trim()
}

fn parse_id(value: &Value) -> Option<i64> {
    match value {
        Value::Number(n) => n.as_i64(),
        Value::String(s) => s.parse().ok(),
        _ => None,
    }
}

fn parse_translations(bytes: &[u8]) -> Vec<Translated> {
    let text = String::from_utf8_lossy(bytes);
    let Ok(velope) = serde_json::from_str::<Value>(&text) else {
        return Vec::new();
    };
    let Some(content) = velope["choices"][0]["message"]["content"].as_str() else {
        return Vec::new();
    };
    let Ok(Value::Array(items)) = serde_json::from_str::<Value>(strip_fences(content)) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            Some(Translated {
                id: parse_id(&item["id"])?,
                title_zh: item["title_zh"].as_str()?.to_string(),
                excerpt_zh: item["excerpt_zh"].as_str()?.to_string(),
            })
        })
        .collect()
}

/// A failure the queue should wait out (`Ok`) from one it should show
/// (`Err`).
///
/// Rate limits, exhausted credit, upstream outages and plain network
/// failures all leave the entries exactly as they were — still candidates,
/// picked up by the next batch. The rest of the 4xx family means the
/// configuration itself is wrong: the same request would fail the same way
/// forever, so it is reported instead of retried.
fn classify(error: FetchError) -> Result<(), String> {
    match error.status {
        None => Ok(()),
        Some(429) | Some(402) | Some(424) => Ok(()),
        Some(status) if (400..500).contains(&status) => Err(format!(
            "Translation request refused (HTTP {status}): {}",
            error.message
        )),
        Some(_) => Ok(()),
    }
}

/// Translate one batch of the given entries' titles and excerpts.
///
/// `ids` are the rows the list has loaded, plus the entry open in the reading
/// pane — the whole universe of this call: an entry outside the set is never
/// sent, however eligible it looks in the library. An empty set is the reader
/// looking at nothing, and sends nothing.
///
/// Returns the rows it changed and whether an eligible entry *in that set* is
/// still waiting: the caller shows the changes where they already are, and uses
/// `pending` to tell a finished queue from a round that produced nothing.
/// Every retryable failure comes back as `pending: true` — the entries stay
/// candidates, so a later round picks them up. `Err` is configuration-class:
/// worth showing the reader once, not worth retrying until something changes.
pub async fn translate_batch(
    conn: SharedConn,
    flight: &Flight,
    ids: &[i64],
) -> Result<BatchOutcome, String> {
    let settings = {
        let guard = conn.lock().map_err(|e| e.to_string())?;
        db::load_translation_settings(&guard)?
    };
    if !settings.enabled || settings.missing_field().is_some() || ids.is_empty() {
        return Ok(BatchOutcome::nothing_pending());
    }

    let (selected, mut written, more) = {
        let guard = conn.lock().map_err(|e| e.to_string())?;
        select(&guard, flight, ids).map_err(|e| e.to_string())?
    };
    if selected.is_empty() {
        // Nothing to send: every remaining candidate was Chinese (and has
        // just been cleared), in flight elsewhere, or already translated.
        return Ok(BatchOutcome {
            written,
            pending: more,
        });
    }

    let ids: Vec<i64> = selected.iter().map(|c| c.id).collect();
    let _claim = flight.claim(&ids);

    let body = request_body(&settings.model, &selected);
    let auth = format!("Bearer {}", settings.api_key);
    let headers = [("Authorization", auth.as_str())];
    let bytes = match fetch::post_json(&endpoint(&settings.base_url), &headers, &body).await {
        Ok(bytes) => bytes,
        Err(e) => {
            classify(e)?;
            // Nothing was written, but the rows `select` cleared still have to
            // be reported: their stored translation is gone and the screen
            // must follow it back to the original. Everything else stays a
            // candidate, so the round is worth repeating.
            return report(&conn, written, true);
        }
    };

    let translated = parse_translations(&bytes);
    {
        let guard = conn.lock().map_err(|e| e.to_string())?;
        for item in &selected {
            let Some(hit) = translated.iter().find(|t| t.id == item.id) else {
                continue;
            };
            // Fingerprinted with what was sent: if a re-fetch changed the
            // source while this request was on the wire, the mismatch makes
            // this row a candidate again instead of pinning a stale pairing.
            db::store_translation(
                &guard,
                item.id,
                &hit.title_zh,
                &hit.excerpt_zh,
                &item.title,
                &item.excerpt,
            )
            .map_err(|e| e.to_string())?;
            written.push(WrittenTranslation {
                id: item.id,
                title_zh: Some(hit.title_zh.clone()),
                excerpt_zh: Some(hit.excerpt_zh.clone()),
            });
        }
    }
    // The reader may have turned translation off while this request was in
    // flight. The list response hides stored translations while the feature is
    // off, so reporting the rows now would put them back on screen until the
    // next reload — report nothing and let the settings save's own reload be
    // the last word.
    //
    // `pending` counts what this round did not write: an eligible entry the
    // batch was too small to reach, or one the provider skipped or answered
    // malformed. Both are still candidates, and neither is Chinese — those
    // were cleared in `select` and are never selected again.
    let written_ids: HashSet<i64> = written.iter().map(|w| w.id).collect();
    let pending = more || selected.iter().any(|c| !written_ids.contains(&c.id));
    report(&conn, written, pending)
}

/// What the caller is allowed to show: the rows the batch changed, and
/// whether anything may still be attempted — which is never, while
/// translation is off.
fn report(
    conn: &SharedConn,
    written: Vec<WrittenTranslation>,
    pending: bool,
) -> Result<BatchOutcome, String> {
    let guard = conn.lock().map_err(|e| e.to_string())?;
    if db::translation_enabled(&guard).map_err(|e| e.to_string())? {
        Ok(BatchOutcome { written, pending })
    } else {
        Ok(BatchOutcome::nothing_pending())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{insert_or_update_feed, open_memory, upsert_entry};
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    use std::time::Duration;

    /// Whether a request's headers and Content-Length-declared body have
    /// both arrived — a body whose size is promised by its headers, not one
    /// guessed from its text.
    fn complete_request(request: &[u8]) -> bool {
        let text = String::from_utf8_lossy(request);
        let Some(head_end) = text.find("\r\n\r\n") else {
            return false;
        };
        let head = &text[..head_end];
        let Some(length) = head.lines().find_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.eq_ignore_ascii_case("content-length")
                .then(|| value.trim().parse::<usize>().ok())
                .flatten()
        }) else {
            return false;
        };
        request.len() >= head_end + 4 + length
    }

    /// A local stand-in for a provider: answers each request with the next
    /// status/body pair it was given (repeating the last once exhausted) and
    /// records every request body, so a test can assert both what was sent
    /// and how often.
    fn provider(responses: Vec<(u16, String)>) -> (String, Arc<AtomicUsize>, Arc<Mutex<Vec<String>>>) {
        provider_hook(responses, || {})
    }

    /// The same stand-in, with something to do while the request is on the
    /// wire — before the reply is written — which is the only way a test can
    /// exercise what a batch does when the reader changes the settings in
    /// flight.
    fn provider_hook(
        responses: Vec<(u16, String)>,
        before_reply: impl Fn() + Send + 'static,
    ) -> (String, Arc<AtomicUsize>, Arc<Mutex<Vec<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let queue = Arc::new(Mutex::new(responses));
        let count = Arc::new(AtomicUsize::new(0));
        let bodies = Arc::new(Mutex::new(Vec::new()));
        let (q, c, b) = (queue.clone(), count.clone(), bodies.clone());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let mut buf = [0u8; 65536];
                let mut request = Vec::new();
                // Read until headers plus the body their Content-Length
                // promises have both arrived — the loop's whole job, since a
                // client that is never answered blocks here until it gives
                // up.
                loop {
                    let Ok(n) = stream.read(&mut buf) else { break };
                    if n == 0 {
                        break;
                    }
                    request.extend_from_slice(&buf[..n]);
                    if complete_request(&request) {
                        break;
                    }
                }
                let text = String::from_utf8_lossy(&request).to_string();
                let body = text.split("\r\n\r\n").nth(1).unwrap_or("").to_string();
                b.lock().unwrap().push(body);
                c.fetch_add(1, Ordering::SeqCst);

                let mut queue = q.lock().unwrap();
                let (status, payload) = match queue.len() {
                    0 => (500u16, String::new()),
                    1 => queue[0].clone(),
                    _ => queue.remove(0),
                };
                let reason = match status {
                    200 => "OK",
                    401 => "Unauthorized",
                    402 => "Payment Required",
                    429 => "Too Many Requests",
                    _ => "Error",
                };
                before_reply();
                let response = format!(
                    "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{payload}",
                    payload.len()
                );
                let _ = stream.write_all(response.as_bytes());
            }
        });
        (format!("http://{addr}"), count, bodies)
    }

    /// A chat-completions success carrying the given (id, title_zh,
    /// excerpt_zh) triples.
    fn chat_ok(items: &[(i64, &str, &str)]) -> String {
        let array: Vec<Value> = items
            .iter()
            .map(|(id, t, e)| json!({ "id": id, "title_zh": t, "excerpt_zh": e }))
            .collect();
        json!({
            "choices": [{ "message": { "content": serde_json::to_string(&array).unwrap() } }]
        })
        .to_string()
    }

    fn library() -> (SharedConn, i64) {
        let conn = Arc::new(Mutex::new(open_memory().unwrap()));
        let feed = {
            let guard = conn.lock().unwrap();
            insert_or_update_feed(&guard, "https://a.example/feed", "A", None, None).unwrap()
        };
        (conn, feed)
    }

    fn add_entry(conn: &SharedConn, feed: i64, guid: &str, title: &str, excerpt: &str) -> i64 {
        let guard = conn.lock().unwrap();
        upsert_entry(&guard, feed, guid, title, None, "<p>x</p>", excerpt, None, None, None, None).unwrap();
        guard
            .query_row(
                "SELECT id FROM entries WHERE feed_id = ?1 AND guid = ?2",
                rusqlite::params![feed, guid],
                |r| r.get(0),
            )
            .unwrap()
    }

    fn enable_at(conn: &SharedConn, base_url: &str) {
        let guard = conn.lock().unwrap();
        db::save_translation_settings(
            &guard,
            &db::TranslationSettings {
                enabled: true,
                base_url: base_url.to_string(),
                api_key: "sk-test".to_string(),
                model: "test/model".to_string(),
            },
        )
        .unwrap();
    }

    fn translation_of(conn: &SharedConn, id: i64) -> (Option<String>, Option<String>) {
        let guard = conn.lock().unwrap();
        guard
            .query_row(
                "SELECT title_zh, excerpt_zh FROM entries WHERE id = ?1",
                rusqlite::params![id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap()
    }

    /// The ids a list would hold: every entry, newest id first. Most tests
    /// care about the queue's rules, not about the window, and pass this;
    /// the ones that care about the window pass their own ids.
    fn loaded_ids(conn: &SharedConn) -> Vec<i64> {
        let guard = conn.lock().unwrap();
        let mut stmt = guard
            .prepare("SELECT id FROM entries ORDER BY id DESC")
            .unwrap();
        let ids: Vec<i64> = stmt
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        ids
    }

    /// Let the server thread accept and answer before asserting.
    fn settle(count: &AtomicUsize, want: usize) {
        for _ in 0..100 {
            if count.load(Ordering::SeqCst) >= want {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("the provider saw {want} request(s) in time");
    }

    #[tokio::test]
    async fn chinese_detection_counts_han_and_vetoes_on_other_scripts() {
        // The three spec cases: sent, skipped, and the ambiguous middle
        // erring toward "send".
        assert!(is_chinese("RSS技术周刊"));
        assert!(!is_chinese("Weekly Digest: Top Stories"));
        assert!(
            !is_chinese("abcdefg中文中"),
            "exactly 30% Han is not 'above' the threshold, so it is sent"
        );

        assert!(is_chinese("这是一个 about the test 的文本"), "majority Han skips");
        assert!(!is_chinese("日本語のテキスト"), "kana vetoes the Han count");
        assert!(!is_chinese("한국어 제목"), "hangul vetoes too");
        assert!(!is_chinese("12345 !@#"), "symbol-only text is sent");
        assert!(!is_chinese(""), "empty is sent, not skipped");
    }

    #[tokio::test]
    async fn chinese_text_dense_in_numerals_or_latin_names_still_reads_as_chinese() {
        // Both shapes the reader's library actually produced, taken from the
        // rows a provider was asked to translate and answered with the text
        // itself. The denominator is letters alone, so the figures, currency
        // symbols and punctuation no longer outvote the Han characters.
        assert!(
            is_chinese(
                "金价 $3636.99/盎司 (782.3 元/克) \
                 现货黄金 $3636.99/盎司，24332.55 元/盎司，782.3 元/克。"
            ),
            "a price quote in Chinese is Chinese however many digits it prints"
        );
        assert!(
            is_chinese(
                "Greg Brockman 转引 OpenAI math 仓库更新：给出完整 Birch and \
                 Swinnerton-Dyer 猜想的证明 Greg Brockman 转引 @danintheory 的消息，\
                 称 math 仓库于 2026 年 12 月 25 日做了更新，内容包括完整 Birch and \
                 Swinnerton-Dyer 猜想的证明以及一些相关理论发展。详情见 GitHub \
                 仓库 openai/math 的 history.md。 🔗 阅读原文 via AIHOT ·…"
            ),
            "Latin product names inside a Chinese entry do not make it English"
        );
        assert!(
            !is_chinese(
                "Gold jumped today as traders weighed 金价 3636.99 against a \
                 stronger dollar and a hawkish Federal Reserve."
            ),
            "English prose quoting a Chinese phrase is still English"
        );
    }

    #[tokio::test]
    async fn a_stored_translation_over_chinese_text_is_retired_without_a_request() {
        let flight = Flight::default();
        let (conn, feed) = library();
        let title = "金价 $3636.99/盎司 (782.3 元/克)";
        let excerpt = "现货黄金 $3636.99/盎司，24332.55 元/盎司，782.3 元/克。";
        let id = add_entry(&conn, feed, "g1", title, excerpt);
        // What the old language test produced: the entry was sent, the model
        // copied the Chinese through unchanged, and the pair was stored
        // fingerprinted with the very text it duplicates.
        {
            let guard = conn.lock().unwrap();
            db::store_translation(&guard, id, title, excerpt, title, excerpt).unwrap();
        }
        let (base, count, _) = provider(vec![(200, "[]".to_string())]);
        enable_at(&conn, &base);

        let outcome = translate_batch(conn.clone(), &flight, &loaded_ids(&conn)).await.unwrap();
        std::thread::sleep(Duration::from_millis(150));

        assert_eq!(
            outcome.written,
            vec![WrittenTranslation {
                id,
                title_zh: None,
                excerpt_zh: None,
            }],
            "the retirement is reported so the display follows it back to the original"
        );
        assert_eq!(count.load(Ordering::SeqCst), 0, "retired, not re-sent");
        assert_eq!(translation_of(&conn, id), (None, None));
        assert!(!outcome.pending, "nothing is left waiting");
    }

    #[tokio::test]
    async fn a_numerals_heavy_chinese_entry_is_never_sent() {
        let flight = Flight::default();
        let (conn, feed) = library();
        add_entry(
            &conn,
            feed,
            "g1",
            "金价 $3636.99/盎司 (782.3 元/克)",
            "现货黄金 $3636.99/盎司，24332.55 元/盎司，782.3 元/克。",
        );
        let (base, count, _) = provider(vec![(200, "[]".to_string())]);
        enable_at(&conn, &base);

        let written = translate_batch(conn.clone(), &flight, &loaded_ids(&conn)).await.unwrap();
        std::thread::sleep(Duration::from_millis(150));
        assert_eq!(written.written.len(), 0);
        assert_eq!(count.load(Ordering::SeqCst), 0, "not one request");
    }

    #[tokio::test]
    async fn a_batch_translates_candidates_and_writes_the_pair() {
        let flight = Flight::default();
        let (conn, feed) = library();
        let id = add_entry(&conn, feed, "g1", "Hello world", "Some excerpt");
        let (base, count, bodies) = provider(vec![(200, chat_ok(&[(id, "你好世界", "一些摘录")]))]);
        enable_at(&conn, &base);

        let written = translate_batch(conn.clone(), &flight, &loaded_ids(&conn)).await.unwrap();
        settle(&count, 1);

        assert_eq!(written.written.len(), 1);
        assert_eq!(
            written.written,
            vec![WrittenTranslation {
                id,
                title_zh: Some("你好世界".into()),
                excerpt_zh: Some("一些摘录".into()),
            }],
            "the caller is told exactly which row changed and to what, so it can
             show the change without reading the list again"
        );
        assert_eq!(
            translation_of(&conn, id),
            (Some("你好世界".into()), Some("一些摘录".into()))
        );
        let guard = conn.lock().unwrap();
        let (src_title, src_excerpt): (String, String) = guard
            .query_row(
                "SELECT zh_src_title, zh_src_excerpt FROM entries WHERE id = ?1",
                rusqlite::params![id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(src_title, "Hello world");
        assert_eq!(src_excerpt, "Some excerpt");
        drop(guard);

        // The request carried the entry as JSON, which is what the prompt
        // promises the model: id, title and excerpt in the user message.
        let sent = bodies.lock().unwrap();
        let body: Value = serde_json::from_str(&sent[0]).unwrap();
        let user = body["messages"][1]["content"].as_str().unwrap();
        let items: Value = serde_json::from_str(user).unwrap();
        assert_eq!(items[0]["id"], json!(id));
        assert_eq!(items[0]["title"], json!("Hello world"));
        assert_eq!(items[0]["excerpt"], json!("Some excerpt"));
    }

    /// The bound that keeps one request inside the provider's patience and
    /// inside the fetch timeout: no more than `BATCH_SIZE` entries go out at
    /// once, the rest wait for the next batch, and none of them is dropped.
    ///
    /// The entries are published in the *opposite* order to the one they were
    /// stored in, so "the batch size worth at the top of the list" and "the
    /// batch size worth at the tail of the insert order" are different five —
    /// which is exactly the mistake this pins down.
    #[tokio::test]
    async fn a_batch_carries_at_most_the_batch_size_and_the_rest_wait() {
        let flight = Flight::default();
        let (conn, feed) = library();
        let mut ids = Vec::new();
        for i in 0..(BATCH_SIZE + 2) {
            // Stored first = published newest: g0 is the list's top row.
            let title = format!("Title {i}");
            let published = format!("2026-06-{:02}T00:00:00+00:00", 30 - i);
            {
                let guard = conn.lock().unwrap();
                upsert_entry(
                    &guard,
                    feed,
                    &format!("g{i}"),
                    &title,
                    None,
                    "<p>x</p>",
                    &format!("Excerpt {i}"),
                    None,
                    Some(published.as_str()),
                    None,
                    None,
                )
                .unwrap();
            }
            ids.push(
                conn.lock()
                    .unwrap()
                    .query_row(
                        "SELECT id FROM entries WHERE feed_id = ?1 AND guid = ?2",
                        rusqlite::params![feed, format!("g{i}")],
                        |r| r.get(0),
                    )
                    .unwrap(),
            );
        }
        // The provider answers any request with a translation for every id it
        // is given, so the second round can only be carrying what the first
        // one left behind.
        let reply = chat_ok(&ids.iter().map(|id| (*id, "译", "译")).collect::<Vec<_>>());
        let (base, count, bodies) = provider(vec![(200, reply.clone()), (200, reply)]);
        enable_at(&conn, &base);

        fn sent_ids(bodies: &Arc<Mutex<Vec<String>>>, index: usize) -> Vec<i64> {
            let all = bodies.lock().unwrap();
            let body: Value = serde_json::from_str(&all[index]).unwrap();
            let items: Value =
                serde_json::from_str(body["messages"][1]["content"].as_str().unwrap()).unwrap();
            items
                .as_array()
                .unwrap()
                .iter()
                .map(|item| item["id"].as_i64().unwrap())
                .collect()
        }

        let first = translate_batch(conn.clone(), &flight, &loaded_ids(&conn)).await.unwrap();
        settle(&count, 1);
        assert_eq!(
            first.written.len(),
            BATCH_SIZE,
            "one request carries at most the batch size"
        );
        let first_sent = sent_ids(&bodies, 0);
        assert_eq!(
            first_sent,
            ids[..BATCH_SIZE],
            "the batch is the top of the list — newest publication first — not\n             the tail of the insert order"
        );
        assert!(
            first.pending,
            "five went out, two are still waiting"
        );

        let second = translate_batch(conn.clone(), &flight, &loaded_ids(&conn)).await.unwrap();
        settle(&count, 2);
        assert_eq!(
            second.written.len(),
            2,
            "the entries the first batch left behind are exactly the next ones"
        );
        let second_sent = sent_ids(&bodies, 1);
        assert_eq!(second_sent, ids[BATCH_SIZE..], "and they come next");
        assert!(
            !second.pending,
            "both were written, so the queue is empty rather than merely quiet"
        );
        for id in &second_sent {
            assert!(ids.contains(id), "only candidates go out");
            assert!(!first_sent.contains(id), "nothing is sent twice");
        }

        // Everything is translated now, so a third run asks for nothing at all.
        let third = translate_batch(conn.clone(), &flight, &loaded_ids(&conn)).await.unwrap();
        assert!(third.written.is_empty());
        assert!(
            !third.pending,
            "the queue is genuinely empty, not merely quiet"
        );
        assert_eq!(
            count.load(Ordering::SeqCst),
            2,
            "no third request is made"
        );
    }

    #[tokio::test]
    async fn a_repeated_batch_sends_nothing_when_nothing_is_pending() {
        let flight = Flight::default();
        let (conn, feed) = library();
        let id = add_entry(&conn, feed, "g1", "Hello world", "Some excerpt");
        let (base, count, _) = provider(vec![(200, chat_ok(&[(id, "你好世界", "一些摘录")]))]);
        enable_at(&conn, &base);

        let first = translate_batch(conn.clone(), &flight, &loaded_ids(&conn)).await.unwrap();
        settle(&count, 1);
        assert_eq!(first.written.len(), 1);
        assert!(
            !first.pending,
            "the only candidate was written, so nothing is left waiting"
        );

        // Re-fetching the row (an upsert with the same text) changes nothing
        // the predicate reads, so the next batch is a no-op on the wire too.
        {
            let guard = conn.lock().unwrap();
            upsert_entry(
                &guard,
                feed,
                "g1",
                "Hello world",
                None,
                "<p>x</p>",
                "Some excerpt",
                None,
                None,
                None,
                None,
            )
            .unwrap();
        }
        let second = translate_batch(conn.clone(), &flight, &loaded_ids(&conn)).await.unwrap();
        std::thread::sleep(Duration::from_millis(150));
        assert_eq!(second.written.len(), 0);
        assert_eq!(count.load(Ordering::SeqCst), 1, "one request, ever");
        assert_eq!(
            translation_of(&conn, id),
            (Some("你好世界".into()), Some("一些摘录".into()))
        );
    }

    #[tokio::test]
    async fn a_read_entry_waits_until_it_is_relevant_again() {
        let flight = Flight::default();
        let (conn, feed) = library();
        let id = add_entry(&conn, feed, "g1", "Hello world", "Some excerpt");
        {
            let guard = conn.lock().unwrap();
            // Read, and listed under an earlier day than today: only an older
            // read row is skipped, a read row from today is still translated.
            guard
                .execute(
                    "UPDATE entries SET is_read = 1, created_at = datetime('now', '-2 days')
                     WHERE id = ?1",
                    rusqlite::params![id],
                )
                .unwrap();
        }
        let (base, count, _) = provider(vec![(200, chat_ok(&[(id, "你好世界", "一些摘录")]))]);
        enable_at(&conn, &base);

        let while_read = translate_batch(conn.clone(), &flight, &loaded_ids(&conn)).await.unwrap();
        std::thread::sleep(Duration::from_millis(150));
        assert_eq!(while_read.written.len(), 0);
        assert_eq!(count.load(Ordering::SeqCst), 0, "an older read row is not sent");
        assert_eq!(translation_of(&conn, id), (None, None));

        {
            let guard = conn.lock().unwrap();
            guard
                .execute(
                    "UPDATE entries SET is_read = 0 WHERE id = ?1",
                    rusqlite::params![id],
                )
                .unwrap();
        }
        let unread = translate_batch(conn.clone(), &flight, &loaded_ids(&conn)).await.unwrap();
        settle(&count, 1);
        assert_eq!(unread.written.len(), 1, "marked unread, it qualifies again");
        assert_eq!(translation_of(&conn, id).0, Some("你好世界".into()));
    }

    #[tokio::test]
    async fn a_read_entry_from_today_is_still_translated() {
        let flight = Flight::default();
        let (conn, feed) = library();
        let id = add_entry(&conn, feed, "g1", "Hello world", "Some excerpt");
        {
            let guard = conn.lock().unwrap();
            // Read, not starred, listed under today: a refreshed list is
            // mostly rows like this one, and it has to read in Chinese too.
            guard
                .execute(
                    "UPDATE entries SET is_read = 1 WHERE id = ?1",
                    rusqlite::params![id],
                )
                .unwrap();
        }
        let (base, count, _) = provider(vec![(200, chat_ok(&[(id, "你好世界", "一些摘录")]))]);
        enable_at(&conn, &base);

        let written = translate_batch(conn.clone(), &flight, &loaded_ids(&conn)).await.unwrap();
        settle(&count, 1);
        assert_eq!(written.written.len(), 1, "today's read row is translated");
        assert!(!written.pending);
        assert_eq!(translation_of(&conn, id).0, Some("你好世界".into()));
    }

    #[tokio::test]
    async fn a_starred_read_entry_is_still_translated() {
        let flight = Flight::default();
        let (conn, feed) = library();
        let id = add_entry(&conn, feed, "g1", "Hello world", "Some excerpt");
        {
            let guard = conn.lock().unwrap();
            // An earlier day, so today's rule cannot be what lets it through:
            // the star is.
            guard
                .execute(
                    "UPDATE entries SET is_read = 1, is_starred = 1,
                            created_at = datetime('now', '-2 days')
                     WHERE id = ?1",
                    rusqlite::params![id],
                )
                .unwrap();
        }
        let (base, count, _) = provider(vec![(200, chat_ok(&[(id, "你好世界", "一些摘录")]))]);
        enable_at(&conn, &base);

        let written = translate_batch(conn.clone(), &flight, &loaded_ids(&conn)).await.unwrap();
        settle(&count, 1);
        assert_eq!(written.written.len(), 1);
    }

    #[tokio::test]
    async fn a_chinese_entry_is_never_sent() {
        let flight = Flight::default();
        let (conn, feed) = library();
        add_entry(&conn, feed, "g1", "中文标题", "这是中文摘要");
        let (base, count, _) = provider(vec![(200, "[]".to_string())]);
        enable_at(&conn, &base);

        let written = translate_batch(conn.clone(), &flight, &loaded_ids(&conn)).await.unwrap();
        std::thread::sleep(Duration::from_millis(150));
        assert_eq!(written.written.len(), 0);
        assert_eq!(count.load(Ordering::SeqCst), 0, "not one request");
    }

    #[tokio::test]
    async fn an_edited_source_is_retranslated() {
        let flight = Flight::default();
        let (conn, feed) = library();
        let id = add_entry(&conn, feed, "g1", "Original title", "Original excerpt");
        let (base, count, _) = provider(vec![
            (200, chat_ok(&[(id, "原标题", "原摘录")])),
            (200, chat_ok(&[(id, "新标题", "新摘录")])),
        ]);
        enable_at(&conn, &base);

        let first = translate_batch(conn.clone(), &flight, &loaded_ids(&conn)).await.unwrap();
        settle(&count, 1);
        assert_eq!(first.written.len(), 1);

        // The publisher corrects the title; a later fetch upserts the row.
        {
            let guard = conn.lock().unwrap();
            upsert_entry(
                &guard,
                feed,
                "g1",
                "Original title (corrected)",
                None,
                "<p>x</p>",
                "Original excerpt",
                None,
                None,
                None,
                None,
            )
            .unwrap();
        }
        let second = translate_batch(conn.clone(), &flight, &loaded_ids(&conn)).await.unwrap();
        settle(&count, 2);
        assert_eq!(second.written.len(), 1, "the fingerprint mismatch sends it again");
        assert_eq!(translation_of(&conn, id).0, Some("新标题".into()));
        let guard = conn.lock().unwrap();
        let src: String = guard
            .query_row(
                "SELECT zh_src_title FROM entries WHERE id = ?1",
                rusqlite::params![id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(src, "Original title (corrected)", "refingerprinted");
    }

    #[tokio::test]
    async fn a_response_missing_an_item_leaves_it_a_candidate() {
        let flight = Flight::default();
        let (conn, feed) = library();
        let done = add_entry(&conn, feed, "g1", "First title", "First excerpt");
        let pending = add_entry(&conn, feed, "g2", "Second title", "Second excerpt");
        let (base, count, bodies) = provider(vec![
            // The model answers for the first entry only.
            (200, chat_ok(&[(done, "第一", "第一摘录")])),
            (200, chat_ok(&[(pending, "第二", "第二摘录")])),
        ]);
        enable_at(&conn, &base);

        let first = translate_batch(conn.clone(), &flight, &loaded_ids(&conn)).await.unwrap();
        settle(&count, 1);
        assert_eq!(first.written.len(), 1);
        assert!(
            first.pending,
            "the item the provider skipped is still a candidate"
        );
        assert_eq!(translation_of(&conn, done).0, Some("第一".into()));
        assert_eq!(
            translation_of(&conn, pending),
            (None, None),
            "the missing item stays untranslated, not half-written"
        );

        let second = translate_batch(conn.clone(), &flight, &loaded_ids(&conn)).await.unwrap();
        settle(&count, 2);
        assert_eq!(second.written.len(), 1, "still a candidate on the next batch");
        assert_eq!(translation_of(&conn, pending).0, Some("第二".into()));
        // The second request carried only the entry that was still pending.
        let sent = bodies.lock().unwrap();
        assert!(!sent[1].contains("First title"), "{}", sent[1]);
        assert!(sent[1].contains("Second title"), "{}", sent[1]);
    }

    #[tokio::test]
    async fn a_rate_limited_batch_keeps_earlier_writes_and_stays_pending() {
        let flight = Flight::default();
        let (conn, feed) = library();
        let done = add_entry(&conn, feed, "g1", "First title", "First excerpt");
        let pending = add_entry(&conn, feed, "g2", "Second title", "Second excerpt");
        let (base, count, _) = provider(vec![
            // First batch: translated. Second batch: the free tier says no.
            (200, chat_ok(&[(done, "第一", "第一摘录")])),
            (429, r#"{"error":{"message":"rate limited"}}"#.to_string()),
            (200, chat_ok(&[(pending, "第二", "第二摘录")])),
        ]);
        enable_at(&conn, &base);

        let first = translate_batch(conn.clone(), &flight, &loaded_ids(&conn)).await.unwrap();
        settle(&count, 1);
        assert_eq!(first.written.len(), 1);

        let limited = translate_batch(conn.clone(), &flight, &loaded_ids(&conn)).await.unwrap();
        settle(&count, 2);
        assert_eq!(limited.written.len(), 0, "a rate limit is waited out, not reported");
        assert!(
            limited.pending,
            "a round that produced nothing still has work waiting — this is the\n             difference between a finished queue and a failed one"
        );
        assert_eq!(
            translation_of(&conn, done).0,
            Some("第一".into()),
            "what was written stays written"
        );
        assert_eq!(translation_of(&conn, pending), (None, None));

        let retry = translate_batch(conn.clone(), &flight, &loaded_ids(&conn)).await.unwrap();
        settle(&count, 3);
        assert_eq!(retry.written.len(), 1, "the entry was a candidate all along");
        assert_eq!(translation_of(&conn, pending).0, Some("第二".into()));
    }

    #[tokio::test]
    async fn a_configuration_refusal_is_reported_once_and_stays_pending() {
        let flight = Flight::default();
        let (conn, feed) = library();
        let id = add_entry(&conn, feed, "g1", "Hello world", "Some excerpt");
        let (base, count, _) = provider(vec![(401, r#"{"error":"bad key"}"#.to_string())]);
        enable_at(&conn, &base);

        let error = translate_batch(conn.clone(), &flight, &loaded_ids(&conn)).await.unwrap_err();
        assert!(error.contains("401"), "{error}");
        assert_eq!(
            translation_of(&conn, id),
            (None, None),
            "nothing written, still a candidate for whenever the reader fixes it"
        );
        assert_eq!(count.load(Ordering::SeqCst), 1, "one call, no inner retry");
    }

    #[tokio::test]
    async fn an_already_chinese_source_clears_a_stale_translation() {
        let flight = Flight::default();
        let (conn, feed) = library();
        let id = add_entry(&conn, feed, "g1", "Hello world", "Some excerpt");
        let (base, count, _) = provider(vec![(200, chat_ok(&[(id, "你好", "摘录")]))]);
        enable_at(&conn, &base);
        let first = translate_batch(conn.clone(), &flight, &loaded_ids(&conn)).await.unwrap();
        settle(&count, 1);
        assert_eq!(first.written.len(), 1);

        // The entry is rewritten in Chinese; the old translation no longer
        // describes it and the text now says it needs none.
        {
            let guard = conn.lock().unwrap();
            upsert_entry(
                &guard,
                feed,
                "g1",
                "中文标题",
                None,
                "<p>x</p>",
                "中文摘要",
                None,
                None,
                None,
                None,
            )
            .unwrap();
        }
        let second = translate_batch(conn.clone(), &flight, &loaded_ids(&conn)).await.unwrap();
        std::thread::sleep(Duration::from_millis(150));
        assert_eq!(
            second.written,
            vec![WrittenTranslation {
                id,
                title_zh: None,
                excerpt_zh: None,
            }],
            "the clear is reported too: the display has to follow it back to the original"
        );
        assert_eq!(count.load(Ordering::SeqCst), 1, "cleared, not re-sent");
        assert_eq!(translation_of(&conn, id), (None, None));
    }

    #[tokio::test]
    async fn turning_translation_off_mid_flight_reports_nothing() {
        let flight = Flight::default();
        let (conn, feed) = library();
        let id = add_entry(&conn, feed, "g1", "Hello world", "Some excerpt");
        let during = conn.clone();
        let (base, count, _) = provider_hook(
            vec![(200, chat_ok(&[(id, "你好", "摘录")]))],
            move || {
                // The reader saves a settings dialog that turns the feature off
                // while this request is unanswered.
                let guard = during.lock().unwrap();
                db::save_translation_settings(
                    &guard,
                    &db::TranslationSettings {
                        enabled: false,
                        ..db::TranslationSettings::default()
                    },
                )
                .unwrap();
            },
        );
        enable_at(&conn, &base);

        let written = translate_batch(conn.clone(), &flight, &loaded_ids(&conn)).await.unwrap();
        settle(&count, 1);

        assert!(
            written.written.is_empty(),
            "nothing to show: the list response hides translations while the feature is off"
        );
        assert!(
            !written.pending,
            "and nothing is left waiting for a feature that is off"
        );
        assert_eq!(
            translation_of(&conn, id).0,
            Some("你好".into()),
            "the work itself is kept — it reappears if translation is switched back on"
        );
    }

    #[tokio::test]
    async fn an_in_flight_entry_is_not_sent_twice() {
        let flight = Flight::default();
        let (conn, feed) = library();
        let id = add_entry(&conn, feed, "g1", "Hello world", "Some excerpt");
        let (base, count, _) = provider(vec![(200, chat_ok(&[(id, "你好世界", "一些摘录")]))]);
        enable_at(&conn, &base);

        let held = flight.claim(&[id]);
        let concurrent = translate_batch(conn.clone(), &flight, &loaded_ids(&conn)).await.unwrap();
        std::thread::sleep(Duration::from_millis(150));
        assert_eq!(concurrent.written.len(), 0, "claimed elsewhere, so not sent");
        assert_eq!(count.load(Ordering::SeqCst), 0);

        drop(held);
        let after_release = translate_batch(conn.clone(), &flight, &loaded_ids(&conn)).await.unwrap();
        settle(&count, 1);
        assert_eq!(after_release.written.len(), 1);
    }

    #[tokio::test]
    async fn translation_off_sends_nothing() {
        let flight = Flight::default();
        let (conn, feed) = library();
        add_entry(&conn, feed, "g1", "Hello world", "Some excerpt");
        let (base, count, _) = provider(vec![(200, "[]".to_string())]);
        // Pointed at a provider but never enabled.
        {
            let guard = conn.lock().unwrap();
            db::save_translation_settings(
                &guard,
                &db::TranslationSettings {
                    enabled: false,
                    base_url: base.clone(),
                    api_key: "sk-test".to_string(),
                    model: "test/model".to_string(),
                },
            )
            .unwrap();
        }

        let written = translate_batch(conn.clone(), &flight, &loaded_ids(&conn)).await.unwrap();
        std::thread::sleep(Duration::from_millis(150));
        assert_eq!(written.written.len(), 0);
        assert_eq!(count.load(Ordering::SeqCst), 0);
    }

    /// The list has loaded one feed's window; the library holds more. Only the
    /// loaded rows may be sent — the untranslated entry behind them is not on
    /// screen, so it is not this round's work and not a reason to keep going.
    #[tokio::test]
    async fn an_entry_outside_the_loaded_window_is_never_sent() {
        let flight = Flight::default();
        let (conn, feed) = library();
        let listed = add_entry(&conn, feed, "g1", "Hello world", "Some excerpt");
        let hidden = add_entry(&conn, feed, "g2", "Hidden title", "Hidden excerpt");
        let (base, count, bodies) = provider(vec![(200, chat_ok(&[(listed, "你好世界", "一些摘录")]))]);
        enable_at(&conn, &base);

        let outcome = translate_batch(conn.clone(), &flight, &[listed]).await.unwrap();
        settle(&count, 1);
        std::thread::sleep(Duration::from_millis(150));
        assert_eq!(outcome.written.len(), 1);
        assert!(
            !outcome.pending,
            "nothing left among the loaded rows, even though the library has an
             untranslated entry"
        );
        assert_eq!(
            translation_of(&conn, hidden),
            (None, None),
            "the entry the list has not loaded stays untranslated"
        );
        let sent = bodies.lock().unwrap();
        assert!(!sent[0].contains("Hidden title"), "{}", sent[0]);
        assert_eq!(count.load(Ordering::SeqCst), 1, "one request, for one row");
    }

    #[tokio::test]
    async fn nothing_loaded_sends_nothing() {
        let flight = Flight::default();
        let (conn, feed) = library();
        add_entry(&conn, feed, "g1", "Hello world", "Some excerpt");
        let (base, count, _) = provider(vec![(200, "[]".to_string())]);
        enable_at(&conn, &base);

        let outcome = translate_batch(conn.clone(), &flight, &[]).await.unwrap();
        std::thread::sleep(Duration::from_millis(150));
        assert!(outcome.written.is_empty());
        assert!(!outcome.pending);
        assert_eq!(count.load(Ordering::SeqCst), 0, "no loaded rows, no request");
    }

    /// `pending` describes the set that was asked about: two loaded rows with
    /// one batch's worth of room means nothing is left over, even though the
    /// library holds another eligible entry outside the set.
    #[tokio::test]
    async fn pending_counts_only_the_given_set() {
        let flight = Flight::default();
        let (conn, feed) = library();
        let loaded = add_entry(&conn, feed, "g1", "Loaded title", "Loaded excerpt");
        add_entry(&conn, feed, "g2", "Other title", "Other excerpt");
        let (base, count, _) = provider(vec![(200, chat_ok(&[(loaded, "已加载", "已加载摘录")]))]);
        enable_at(&conn, &base);

        let outcome = translate_batch(conn.clone(), &flight, &[loaded]).await.unwrap();
        settle(&count, 1);
        assert_eq!(outcome.written.len(), 1);
        assert!(
            !outcome.pending,
            "the round finished the set it was given, so the cycle can stop"
        );
    }
}
