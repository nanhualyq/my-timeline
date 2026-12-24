//! SakuraFrp (natfrp) account status as a custom source: each collection is
//! one snapshot of remaining account time, remaining traffic, and running
//! tunnels, addressed as `timeline://natfrp/status`.
//!
//! Measurements behind the design (probed 2026-12-23):
//!
//! * **Base and auth.** Server `https://api.natfrp.com/v4`. Auth is a personal
//!   access key (访问密钥, `UserToken`) sent as `Authorization: Bearer <key>`.
//! * **Refusals carry their own code in the body.** `GET /v4/user/info` with no
//!   key answered **HTTP 500** with `{"code":401,"msg":"访问密钥无效"}`. So the
//!   HTTP status alone does not say the key was rejected: the API's `code` and
//!   `msg` in the body are the diagnosis the reader needs.
//! * **`GET /user/info`** is a `oneOf`:
//!   - normal account: `name`, `group{name, expires}`, `traffic[2]` = `[todayUsed,
//!     totalRemaining]` in bytes, plus `speed`, `tunnels` (cap), `sign`, …;
//!   - frozen account: `id`, `name`, `avatar`, `ban{title, reason, expires_text,
//!     expires}` — and no `group` and no `traffic` at all.
//! * **`GET /user/data_plans`** defaults to `status=valid`; items carry `id`,
//!   `name?` (optional in the schema), `total`, `remaining`, `start_time`,
//!   `end_time` (Unix seconds).
//! * **`GET /tunnels`** returns an array of `Tunnel{id, name, type, node, online,
//!   status, status_reason, remote, local_ip, local_port, …}`.
//!   `online` is the running flag; `status` (`0` normal, `2` banned) describes
//!   the tunnel's standing, not its liveness.
//! * **`https://www.natfrp.com/tunnel`** answers `200` — the panel's tunnel page.
//! * **No upstream stamp.** The API carries no timestamp for the account state,
//!   so the collection instant (UTC, to the second) is the entry's identity and
//!   publication time. Two installations collecting the same state at different
//!   moments derive different guids and do not pair that snapshot's read/star
//!   marks through sync; only same-second collections pair.
//! * **Credentials in this codebase.** The access key reaches `Source::collect`
//!   through a process-global snapshot (`set_token`/`token`), filled at startup
//!   from the local database and refreshed by the Settings save command, exactly
//!   like the X cookie.

use super::{Collecting, Source};
use crate::fetch::{self, EntryParts, FetchError, ParsedEntry, ParsedFeed};
use chrono::{DateTime, FixedOffset, Utc};
use serde::Deserialize;
use serde_json::Value;
use std::sync::RwLock;
use url::Url;

/// The path this source offers. One status snapshot per account.
const PATHS: &[&str] = &["status"];

/// What the sidebar calls the subscription, and where its entries point.
const TITLE: &str = "SakuraFrp 账户状态";
const SITE_URL: &str = "https://api.natfrp.com/v4";
const ENTRY_LINK: &str = "https://www.natfrp.com/tunnel";

/// API endpoints relative to the base.
const USER_INFO: &str = "/user/info";
const DATA_PLANS: &str = "/user/data_plans?status=valid";
const TUNNELS: &str = "/tunnels";

/// The message a collection fails with when no key is stored.
const NO_TOKEN: &str =
    "SakuraFrp status collects with an access key, and none is stored: paste one in Settings under \"SakuraFrp\"";

/// Beijing time offset (UTC+8).
const BEIJING_OFFSET: i32 = 8 * 3600;

/// The token the running build collects with.
static TOKEN: RwLock<Option<String>> = RwLock::new(None);

/// Replace the token the next collection will use. Called with `None` when the
/// reader clears the field.
pub fn set_token(token: Option<String>) {
    let mut guard = TOKEN.write().unwrap_or_else(|poisoned| poisoned.into_inner());
    *guard = token;
}

/// The token the next collection will use, or `None` when none is stored.
pub fn token() -> Option<String> {
    TOKEN
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone()
}

pub struct Natfrp;

impl Source for Natfrp {
    fn name(&self) -> &'static str {
        "natfrp"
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

/// One traffic plan as the API answers it.
#[derive(Debug, Deserialize)]
struct RawDataPlan {
    id: i64,
    name: Option<String>,
    remaining: i64,
    end_time: i64,
}

/// A tunnel as the API answers it.
#[derive(Debug, Deserialize)]
struct RawTunnel {
    name: String,
    #[serde(rename = "type")]
    type_: String,
    online: bool,
    remote: String,
    local_ip: String,
    local_port: i32,
}

/// User info — normal shape.
#[derive(Debug, Deserialize)]
struct UserInfoNormal {
    #[allow(dead_code)]
    name: String,
    group: UserGroup,
    traffic: [i64; 2], // [today_used, total_remaining]
}

/// User group info.
#[derive(Debug, Deserialize)]
struct UserGroup {
    name: String,
    expires: i64,
}

/// User info — frozen shape (ban present, group/traffic absent).
#[derive(Debug, Deserialize)]
struct UserInfoFrozen {
    #[allow(dead_code)]
    name: String,
    ban: BanInfo,
}

/// Ban info for frozen accounts.
#[derive(Debug, Deserialize)]
struct BanInfo {
    title: String,
    reason: String,
    expires_text: String,
    expires: i64,
}

/// The parsed user info after deciding which shape it is.
#[derive(Debug)]
enum UserInfo {
    Normal(UserInfoNormal),
    Frozen(UserInfoFrozen),
}

/// Parse the user info answer, or say exactly what was wrong with it.
fn parse_user_info(bytes: &[u8]) -> Result<UserInfo, String> {
    let v: Value = serde_json::from_slice(bytes)
        .map_err(|e| format!("natfrp's /user/info answer did not parse: {e}"))?;

    // Check for the refusal shape first.
    if let Some(code) = v.get("code").and_then(|c| c.as_i64())
        && let Some(msg) = v.get("msg").and_then(|m| m.as_str())
    {
        return Err(format!("natfrp's /user/info refused: {code} {msg}"));
    }

    // Check for frozen shape (has ban, no group/traffic).
    if v.get("ban").is_some() {
        let frozen: UserInfoFrozen = serde_json::from_value(v)
            .map_err(|e| format!("natfrp's /user/info frozen shape did not parse: {e}"))?;
        return Ok(UserInfo::Frozen(frozen));
    }

    // Normal shape: must have group and traffic.
    let normal: UserInfoNormal = serde_json::from_value(v.clone())
        .map_err(|e| format!("natfrp's /user/info normal shape did not parse: {e}"))?;

    // Validate required fields.
    if normal.group.name.is_empty() {
        return Err("natfrp's /user/info normal shape carried empty group name".into());
    }
    if normal.group.expires <= 0 {
        return Err("natfrp's /user/info normal shape carried invalid group expires".into());
    }
    if normal.traffic.len() != 2 {
        return Err("natfrp's /user/info normal shape carried malformed traffic array".into());
    }

    Ok(UserInfo::Normal(normal))
}

/// Parse traffic plans.
fn parse_data_plans(bytes: &[u8]) -> Result<Vec<RawDataPlan>, String> {
    let v: Value = serde_json::from_slice(bytes)
        .map_err(|e| format!("natfrp's /user/data_plans answer did not parse: {e}"))?;

    if let Some(code) = v.get("code").and_then(|c| c.as_i64())
        && let Some(msg) = v.get("msg").and_then(|m| m.as_str())
    {
        return Err(format!("natfrp's /user/data_plans refused: {code} {msg}"));
    }

    let plans: Vec<RawDataPlan> = serde_json::from_value(v)
        .map_err(|e| format!("natfrp's /user/data_plans array did not parse: {e}"))?;

    // Validate each plan.
    for p in &plans {
        if p.end_time <= 0 {
            return Err("natfrp's /user/data_plans carried a plan with invalid end_time".into());
        }
        if p.remaining < 0 {
            return Err("natfrp's /user/data_plans carried a plan with negative remaining".into());
        }
    }

    Ok(plans)
}

/// Parse tunnels.
fn parse_tunnels(bytes: &[u8]) -> Result<Vec<RawTunnel>, String> {
    let v: Value = serde_json::from_slice(bytes)
        .map_err(|e| format!("natfrp's /tunnels answer did not parse: {e}"))?;

    if let Some(code) = v.get("code").and_then(|c| c.as_i64())
        && let Some(msg) = v.get("msg").and_then(|m| m.as_str())
    {
        return Err(format!("natfrp's /tunnels refused: {code} {msg}"));
    }

    let tunnels: Vec<RawTunnel> = serde_json::from_value(v)
        .map_err(|e| format!("natfrp's /tunnels array did not parse: {e}"))?;

    Ok(tunnels)
}

/// Perform one authenticated GET, or return a FetchError naming the endpoint.
async fn api_get(base: &str, path: &str, token: &str) -> Result<Vec<u8>, FetchError> {
    let url = format!("{base}{path}");
    // A refusal arrives as a `FetchError` whose message already carries the
    // HTTP status and the body the endpoint answered with (the API's own
    // `code`/`msg` live there). Prefixing the endpoint is what makes a
    // failure from one of the three reads name which read it was.
    let (bytes, _) = fetch::fetch_bytes_with(&url, &[("Authorization", &format!("Bearer {token}"))])
        .await
        .map_err(|error| FetchError {
            message: format!("natfrp {path}: {}", error.message),
            status: error.status,
        })?;
    Ok(bytes)
}

/// Format bytes as human-readable with one decimal place (1024-base).
fn fmt_bytes(bytes: i64) -> String {
    const UNITS: &[&str] = &["B", "KB", "MB", "GB", "TB"];
    let mut val = bytes as f64;
    let mut unit_idx = 0;
    while val >= 1024.0 && unit_idx < UNITS.len() - 1 {
        val /= 1024.0;
        unit_idx += 1;
    }
    format!("{:.1} {}", val, UNITS[unit_idx])
}

/// Format a Unix timestamp as Beijing time "YYYY-MM-DD HH:MM".
fn fmt_beijing(ts: i64) -> String {
    let dt = DateTime::from_timestamp(ts, 0).expect("valid timestamp");
    let beijing = dt.with_timezone(&FixedOffset::east_opt(BEIJING_OFFSET).unwrap());
    beijing.format("%Y-%m-%d %H:%M").to_string()
}

/// Compute whole days remaining from `now_utc` to `expiry_ts` (both Unix seconds).
/// Returns `None` if expiry is at or before now (expired).
fn days_remaining(now_utc: i64, expiry_ts: i64) -> Option<i64> {
    if expiry_ts <= now_utc {
        None
    } else {
        Some((expiry_ts - now_utc) / 86400)
    }
}

/// Escape text for safe HTML inclusion.
fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

/// Build the snapshot entry for a normal account.
fn build_normal_entry(
    now_utc: i64,
    normal: &UserInfoNormal,
    plans: &[RawDataPlan],
    tunnels: &[RawTunnel],
) -> ParsedEntry {
    let group_days = days_remaining(now_utc, normal.group.expires);
    let remaining_traffic = normal.traffic[1];
    let today_used = normal.traffic[0];

    let online_tunnels: Vec<_> = tunnels.iter().filter(|t| t.online).collect();
    let online_count = online_tunnels.len();

    // Title: "SakuraFrp · 剩余 N 天 · 流量 X GB · M 条隧道在线" or "已过期"
    let title = match group_days {
        Some(d) => format!(
            "SakuraFrp · 剩余 {} 天 · 流量 {} · {} 条隧道在线",
            d,
            fmt_bytes(remaining_traffic),
            online_count
        ),
        None => format!(
            "SakuraFrp · 已过期 · 流量 {} · {} 条隧道在线",
            fmt_bytes(remaining_traffic),
            online_count
        ),
    };

    // Body: <ul> with group line, plan lines, traffic line, online tunnel lines.
    let mut body = String::from("<ul>");

    // User group line.
    let group_line = match group_days {
        Some(d) => format!(
            "用户组：{}，到期 {}（还剩 {} 天）",
            escape_html(&normal.group.name),
            fmt_beijing(normal.group.expires),
            d
        ),
        None => format!(
            "用户组：{}，到期 {}（已过期）",
            escape_html(&normal.group.name),
            fmt_beijing(normal.group.expires)
        ),
    };
    body.push_str(&format!("<li>{}</li>", group_line));

    // Traffic plan lines.
    if plans.is_empty() {
        body.push_str("<li>流量包：无</li>");
    } else {
        for p in plans {
            let id_str = p.id.to_string();
            let name = p.name.as_deref().unwrap_or(&id_str);
            let plan_line = format!(
                "流量包：{}，{} 到期，剩余 {}",
                escape_html(name),
                fmt_beijing(p.end_time),
                fmt_bytes(p.remaining)
            );
            body.push_str(&format!("<li>{}</li>", plan_line));
        }
    }

    // Total remaining / today used line.
    body.push_str(&format!(
        "<li>剩余流量：{}（今日已用 {}）</li>",
        fmt_bytes(remaining_traffic),
        fmt_bytes(today_used)
    ));

    // Online tunnels.
    if online_tunnels.is_empty() {
        body.push_str(&format!(
            "<li>运行中的隧道：0 / {}（无在线隧道）</li>",
            tunnels.len()
        ));
    } else {
        body.push_str(&format!(
            "<li>运行中的隧道：{} / {}：</li>",
            online_count,
            tunnels.len()
        ));
        body.push_str("<ul>");
        for t in online_tunnels {
            let tunnel_line = format!(
                "· {}  {}  {} → {}:{}",
                escape_html(&t.name),
                escape_html(&t.type_),
                escape_html(&t.remote),
                escape_html(&t.local_ip),
                t.local_port
            );
            body.push_str(&format!("<li>{}</li>", tunnel_line));
        }
        body.push_str("</ul>");
    }

    body.push_str("</ul>");

    let stamp = chrono::DateTime::from_timestamp(now_utc, 0)
        .expect("valid timestamp")
        .to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let guid = format!("timeline://natfrp/status/{stamp}");

    fetch::finish_entry(EntryParts {
        guid: &guid,
        title: Some(&title),
        link: Some(ENTRY_LINK),
        summary_html: "",
        body_html: &body,
        fallback_html: "",
        published_at: Some(stamp),
        declared_cover: None,
        bases: &[],
        author: None,
        author_avatar_url: None,
    })
}

/// Build the snapshot entry for a frozen account.
fn build_frozen_entry(now_utc: i64, frozen: &UserInfoFrozen) -> ParsedEntry {
    let unfreeze_days = days_remaining(now_utc, frozen.ban.expires);

    let title = match unfreeze_days {
        Some(d) => format!(
            "SakuraFrp · 账户已冻结 · {} 天后解冻",
            d
        ),
        None => "SakuraFrp · 账户已冻结 · 已到期".to_string(),
    };

    let mut body = String::from("<ul>");
    body.push_str(&format!(
        "<li>冻结原因：{} - {}</li>",
        escape_html(&frozen.ban.title),
        escape_html(&frozen.ban.reason)
    ));
    body.push_str(&format!(
        "<li>{}：{}（{}）</li>",
        escape_html(&frozen.ban.expires_text),
        fmt_beijing(frozen.ban.expires),
        match unfreeze_days {
            Some(d) => format!("还剩 {} 天", d),
            None => "已到期".to_string(),
        }
    ));
    body.push_str("</ul>");

    let stamp = chrono::DateTime::from_timestamp(now_utc, 0)
        .expect("valid timestamp")
        .to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let guid = format!("timeline://natfrp/status/{stamp}");

    fetch::finish_entry(EntryParts {
        guid: &guid,
        title: Some(&title),
        link: Some(ENTRY_LINK),
        summary_html: "",
        body_html: &body,
        fallback_html: "",
        published_at: Some(stamp),
        declared_cover: None,
        bases: &[],
        author: None,
        author_avatar_url: None,
    })
}

/// The list a canonical URL names, when it names one.
fn collection(canonical: &str) -> Option<String> {
    let path = Url::parse(canonical).ok()?.path().trim_matches('/').to_string();
    Natfrp.canonical_path(&path)
}

/// One collection against `base` with `now_utc` as the collection instant —
/// parameterised so tests can point the three endpoints at a local fixture
/// server and pin the instant that becomes the entry's identity.
async fn collect_from(
    canonical: &str,
    base: &str,
    now_utc: i64,
) -> Result<ParsedFeed, FetchError> {
    let _ = collection(canonical).ok_or_else(|| {
        FetchError::plain(format!("not a natfrp subscription: {canonical}"))
    })?;

    let token = token().ok_or_else(|| FetchError::plain(NO_TOKEN))?;

    // 1. /user/info
    let user_bytes = api_get(base, USER_INFO, &token).await?;
    let user_info = parse_user_info(&user_bytes).map_err(FetchError::plain)?;

    match user_info {
        UserInfo::Frozen(frozen) => {
            // Frozen: short-circuit, no data_plans or tunnels requests.
            let entry = build_frozen_entry(now_utc, &frozen);
            Ok(ParsedFeed {
                title: TITLE.to_string(),
                site_url: Some(base.to_string()),
                icon_url: None,
                entries: vec![entry],
            })
        }
        UserInfo::Normal(normal) => {
            // Normal: continue to data_plans and tunnels.
            let plans_bytes = api_get(base, DATA_PLANS, &token).await?;
            let plans = parse_data_plans(&plans_bytes).map_err(FetchError::plain)?;

            let tunnels_bytes = api_get(base, TUNNELS, &token).await?;
            let tunnels = parse_tunnels(&tunnels_bytes).map_err(FetchError::plain)?;

            let entry = build_normal_entry(now_utc, &normal, &plans, &tunnels);
            Ok(ParsedFeed {
                title: TITLE.to_string(),
                site_url: Some(base.to_string()),
                icon_url: None,
                entries: vec![entry],
            })
        }
    }
}

/// One collection attempt against the live API.
async fn collect(canonical: &str) -> Result<ParsedFeed, FetchError> {
    collect_from(canonical, SITE_URL, Utc::now().timestamp()).await
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{self, open_memory};
    use crate::fetch::{self, FetchError, ParsedFeed};
    use std::sync::{Arc, Mutex};

    /// The token snapshot is process-wide, so every test that touches it takes
    /// this: without it, a test asserting "no key is stored" would race one
    /// that had just stored one. (Same guard as `x.rs`.)
    fn credentials() -> std::sync::MutexGuard<'static, ()> {
        static LOCK: Mutex<()> = Mutex::new(());
        LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    const TOKEN: &str = "test-token-123";
    const URL: &str = "timeline://natfrp/status";

    // Fixtures modelled on the OpenAPI schema's fields and examples.
    const NORMAL: &str = r#"{"name":"testuser","group":{"name":"专业版","level":2,"expires":1797580800},"traffic":[1288490189,872307857818]}"#;
    const PLANS: &str = r#"[{"id":1,"name":"100GB包","total":107374182400,"remaining":45395312640,"start_time":1700000000,"end_time":1730000000},{"id":2,"name":null,"total":5368709120,"remaining":5368709120,"start_time":1730000000,"end_time":1760000000}]"#;
    const TUNNELS_JSON: &str = r#"[{"id":1,"name":"ssh-home","type":"tcp","node":5,"online":true,"status":0,"status_reason":null,"remote":"12345","local_ip":"127.0.0.1","local_port":22},{"id":2,"name":"web","type":"http","node":3,"online":true,"status":0,"status_reason":null,"remote":"example.tld","local_ip":"127.0.0.1","local_port":8080},{"id":3,"name":"offline","type":"tcp","node":2,"online":false,"status":2,"status_reason":"banned","remote":"23456","local_ip":"127.0.0.1","local_port":3389}]"#;
    const FROZEN: &str = r#"{"name":"testuser","ban":{"title":"账户冻结","reason":"违反服务条款","expires_text":"解冻时间","expires":0}}"#;

    /// A local server answering by path with the status and body it names,
    /// recording the head of every request it was asked for. The tuple is
    /// `(path, status, body)`; a path not listed answers 404.
    fn server(routes: Vec<(&'static str, u16, String)>) -> (String, Arc<Mutex<Vec<String>>>) {
        use std::io::{Read, Write};
        use std::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = seen.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let mut buf = [0u8; 8192];
                let n = stream.read(&mut buf).unwrap_or(0);
                let request = String::from_utf8_lossy(&buf[..n]).to_string();
                let path = request
                    .lines()
                    .next()
                    .and_then(|l| l.split_whitespace().nth(1))
                    .unwrap_or("/")
                    .to_string();
                log.lock().unwrap().push(request);
                let (status, body) = routes
                    .iter()
                    .find(|(route, _, _)| *route == path)
                    .map(|(_, status, body)| (*status, body.clone()))
                    .unwrap_or((404, "not found".to_string()));
                let reason = match status {
                    200 => "OK",
                    403 => "Forbidden",
                    500 => "Internal Server Error",
                    _ => "Error",
                };
                let resp = format!(
                    "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(resp.as_bytes());
            }
        });
        (format!("http://{addr}"), seen)
    }

    /// Three-route fixture server around the normal-account fixtures, with the
    /// `expires` placeholder filled from `now`.
    fn normal_routes(now: i64) -> Vec<(&'static str, u16, String)> {
        let normal = NORMAL.replace("\"expires\":1797580800", &format!("\"expires\":{}", now + 213 * 86400));
        let plans = PLANS.replace("\"end_time\":1730000000", &format!("\"end_time\":{}", now + 30 * 86400));
        let plans = plans.replace("\"end_time\":1760000000", &format!("\"end_time\":{}", now + 90 * 86400));
        vec![
            (USER_INFO, 200, normal),
            (DATA_PLANS, 200, plans),
            (TUNNELS, 200, TUNNELS_JSON.to_string()),
        ]
    }

    fn failure<T>(result: Result<T, FetchError>) -> FetchError {
        match result {
            Ok(_) => panic!("the collection was expected to fail"),
            Err(error) => error,
        }
    }

    /// The stored rows' guid, content and read state, straight from the table.
    fn stored_rows(conn: &rusqlite::Connection) -> Vec<(String, String, bool)> {
        conn.prepare("SELECT guid, content_html, is_read FROM entries ORDER BY published_at")
            .unwrap()
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect()
    }

    fn stored_guids(conn: &rusqlite::Connection) -> Vec<String> {
        conn.prepare("SELECT guid FROM entries ORDER BY guid")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect()
    }

    // --- 1.1 path ---
    #[test]
    fn canonical_path_accepts_status_variants() {
        let src = Natfrp;
        assert_eq!(src.canonical_path("status"), Some("status".into()));
        assert_eq!(src.canonical_path("/Status/"), Some("status".into()));
        assert_eq!(src.canonical_path("STATUS"), Some("status".into()));
    }

    #[test]
    fn canonical_path_rejects_unknown() {
        let src = Natfrp;
        assert_eq!(src.canonical_path(""), None);
        assert_eq!(src.canonical_path("tunnels"), None);
        assert_eq!(src.canonical_path("status/1"), None);
    }

    #[test]
    fn only_a_canonical_status_url_is_collected() {
        assert_eq!(collection(URL).as_deref(), Some("status"));
        assert_eq!(collection("timeline://natfrp/tunnels"), None);
        assert_eq!(collection("not a url"), None);
    }

    // --- 1.2 token ---
    #[test]
    fn token_global_set_and_get() {
        let _guard = credentials();
        set_token(None);
        assert_eq!(token(), None);

        set_token(Some("abc".into()));
        assert_eq!(token(), Some("abc".into()));

        set_token(None);
        assert_eq!(token(), None);
    }

    #[test]
    fn collect_without_token_fails_before_request() {
        let _guard = credentials();
        set_token(None);
        let (base, log) = server(normal_routes(Utc::now().timestamp()));
        let error = failure(
            tokio::runtime::Runtime::new()
                .unwrap()
                .block_on(collect_from(URL, &base, Utc::now().timestamp())),
        );
        assert!(error.message.contains(NO_TOKEN), "{}", error.message);
        assert!(error.message.contains("SakuraFrp"), "{}", error.message);
        assert!(error.status.is_none(), "no request should be made");
        assert!(log.lock().unwrap().is_empty(), "no request reached the server");
    }

    // --- 1.3 api_get ---
    #[test]
    fn api_get_sends_authorization_header() {
        let (base, log) = server(vec![(USER_INFO, 200, NORMAL.to_string())]);
        let bytes = tokio::runtime::Runtime::new()
            .unwrap()
            .block_on(api_get(&base, USER_INFO, TOKEN))
            .unwrap();
        assert!(!bytes.is_empty());
        let requests = log.lock().unwrap();
        assert_eq!(requests.len(), 1);
        let head = requests[0].to_ascii_lowercase();
        assert!(
            head.contains(&format!("authorization: bearer {}", TOKEN.to_ascii_lowercase())),
            "the bearer credential must be sent: {head}"
        );
    }

    #[test]
    fn api_get_refusal_carries_status_code_and_msg() {
        // The measured refusal shape: HTTP 500 with {"code":401,"msg":"访问密钥无效"}
        let (base, _) = server(vec![(
            USER_INFO,
            500,
            r#"{"code":401,"msg":"访问密钥无效"}"#.to_string(),
        )]);
        let error = failure(
            tokio::runtime::Runtime::new()
                .unwrap()
                .block_on(api_get(&base, USER_INFO, "bad-token")),
        );
        assert!(error.message.contains("/user/info"), "{}", error.message);
        assert!(error.message.contains("500"), "{}", error.message);
        assert!(error.message.contains("401"), "{}", error.message);
        assert!(error.message.contains("访问密钥无效"), "{}", error.message);
        assert_eq!(error.status, Some(500));
        // The token must not appear in the error.
        assert!(!error.message.contains("bad-token"), "{}", error.message);
    }

    // --- 1.4 parsing ---
    #[test]
    fn parse_normal_user_info() {
        let info = parse_user_info(NORMAL.as_bytes()).unwrap();
        match info {
            UserInfo::Normal(n) => {
                assert_eq!(n.name, "testuser");
                assert_eq!(n.group.name, "专业版");
                assert_eq!(n.traffic, [1288490189, 872307857818]);
            }
            UserInfo::Frozen(_) => panic!("expected normal"),
        }
    }

    #[test]
    fn parse_frozen_user_info() {
        let info = parse_user_info(FROZEN.as_bytes()).unwrap();
        match info {
            UserInfo::Frozen(f) => {
                assert_eq!(f.ban.title, "账户冻结");
                assert_eq!(f.ban.reason, "违反服务条款");
            }
            UserInfo::Normal(_) => panic!("expected frozen"),
        }
    }

    #[test]
    fn parse_user_info_missing_group_name_fails() {
        let json = r#"{"name": "u", "group": {"name": "", "level": 1, "expires": 123}, "traffic": [0, 1]}"#;
        let err = parse_user_info(json.as_bytes()).unwrap_err();
        assert!(err.contains("/user/info"), "{err}");
        assert!(err.contains("empty group name"), "{err}");
    }

    #[test]
    fn parse_user_info_missing_field_names_endpoint_and_field() {
        let json = r#"{"name": "u", "group": {"name": "g", "level": 1}, "traffic": [0, 1]}"#;
        let err = parse_user_info(json.as_bytes()).unwrap_err();
        assert!(err.contains("/user/info"), "{err}");
        assert!(err.contains("expires"), "{err}");
    }

    #[test]
    fn parse_user_info_malformed_traffic_fails() {
        // A fixed-size array `[i64; 2]` is enforced by serde before our
        // validation runs, so a wrong-length array fails at parse time.
        let json = r#"{"name": "u", "group": {"name": "g", "level": 1, "expires": 123}, "traffic": [1]}"#;
        let err = parse_user_info(json.as_bytes()).unwrap_err();
        assert!(err.contains("/user/info"), "{err}");
    }

    #[test]
    fn parse_data_plans_answer() {
        let plans = parse_data_plans(PLANS.as_bytes()).unwrap();
        assert_eq!(plans.len(), 2);
        assert_eq!(plans[0].name, Some("100GB包".into()));
        assert_eq!(plans[1].name, None);
        assert_eq!(plans[0].remaining, 45395312640);
    }

    #[test]
    fn parse_data_plans_refusal_body() {
        let err = parse_data_plans(r#"{"code":403,"msg":"权限不足"}"#.as_bytes()).unwrap_err();
        assert!(err.contains("/user/data_plans"), "{err}");
        assert!(err.contains("403"), "{err}");
        assert!(err.contains("权限不足"), "{err}");
    }

    #[test]
    fn parse_tunnels_answer() {
        let tunnels = parse_tunnels(TUNNELS_JSON.as_bytes()).unwrap();
        assert_eq!(tunnels.len(), 3);
        assert!(tunnels[0].online);
        assert!(!tunnels[2].online);
    }

    #[test]
    fn parse_tunnels_missing_field_names_endpoint_and_field() {
        let json = r#"[{"id": 1, "name": "t", "type": "tcp", "node": 5, "status": 0, "remote": "1", "local_ip": "127.0.0.1", "local_port": 22}]"#;
        let err = parse_tunnels(json.as_bytes()).unwrap_err();
        assert!(err.contains("/tunnels"), "{err}");
        assert!(err.contains("online"), "{err}");
    }

    // --- 1.5 formatters ---
    #[test]
    fn fmt_bytes_scales_correctly() {
        assert_eq!(fmt_bytes(500), "500.0 B");
        assert_eq!(fmt_bytes(1024), "1.0 KB");
        assert_eq!(fmt_bytes(1024 * 1024), "1.0 MB");
        assert_eq!(fmt_bytes(1024 * 1024 * 1024), "1.0 GB");
        assert_eq!(fmt_bytes(872307857818), "812.4 GB");
    }

    #[test]
    fn fmt_beijing_renders_correctly() {
        // 1797580800 = 2026-12-18 08:00:00 UTC -> 2026-12-18 16:00 Beijing
        assert_eq!(fmt_beijing(1797580800), "2026-12-18 16:00");
    }

    #[test]
    fn days_remaining_rounds_down() {
        let now = 1000000000;
        assert_eq!(days_remaining(now, now + 23 * 3600), Some(0));
        assert_eq!(days_remaining(now, now + 5 * 86400 + 23 * 3600), Some(5));
        assert_eq!(days_remaining(now, now + 86400), Some(1));
        assert_eq!(days_remaining(now, now), None);
        assert_eq!(days_remaining(now, now - 1), None);
    }

    // --- 1.6 entry shape ---
    fn sample_normal(expires: i64) -> UserInfoNormal {
        UserInfoNormal {
            name: "testuser".into(),
            group: UserGroup { name: "专业版".into(), expires },
            traffic: [1288490189, 872307857818],
        }
    }

    fn sample_plans(now: i64) -> Vec<RawDataPlan> {
        vec![
            RawDataPlan { id: 1, name: Some("100GB包".into()), remaining: 45395312640, end_time: now + 30 * 86400 },
            RawDataPlan { id: 2, name: None, remaining: 5368709120, end_time: now + 90 * 86400 },
        ]
    }

    fn sample_tunnels() -> Vec<RawTunnel> {
        vec![
            RawTunnel { name: "ssh-home".into(), type_: "tcp".into(), online: true, remote: "12345".into(), local_ip: "127.0.0.1".into(), local_port: 22 },
            RawTunnel { name: "web".into(), type_: "http".into(), online: true, remote: "example.tld".into(), local_ip: "127.0.0.1".into(), local_port: 8080 },
            RawTunnel { name: "offline".into(), type_: "tcp".into(), online: false, remote: "23456".into(), local_ip: "127.0.0.1".into(), local_port: 3389 },
        ]
    }

    #[test]
    fn the_title_states_days_traffic_and_online_tunnels() {
        let now = 1797580800 - 213 * 86400;
        let entry = build_normal_entry(now, &sample_normal(1797580800), &sample_plans(now), &sample_tunnels());
        assert!(entry.title.contains("剩余 213 天"), "{}", entry.title);
        assert!(entry.title.contains("812.4 GB"), "{}", entry.title);
        assert!(entry.title.contains("2 条隧道在线"), "{}", entry.title);
    }

    #[test]
    fn the_body_carries_group_plans_traffic_and_online_tunnels() {
        let now = 1797580800 - 213 * 86400;
        let entry = build_normal_entry(now, &sample_normal(1797580800), &sample_plans(now), &sample_tunnels());
        // Group line: name, Beijing expiry, days remaining.
        assert!(entry.content_html.contains("专业版"), "{}", entry.content_html);
        assert!(entry.content_html.contains("2026-12-18 16:00"), "{}", entry.content_html);
        assert!(entry.content_html.contains("213 天"), "{}", entry.content_html);
        // Plans: named by name when stated, by id when not; each with remaining and expiry.
        assert!(entry.content_html.contains("100GB包"), "{}", entry.content_html);
        assert!(entry.content_html.contains("42.3 GB"), "{}", entry.content_html);
        assert!(entry.content_html.contains("流量包：2"), "{}", entry.content_html);
        // Traffic figures.
        assert!(entry.content_html.contains("剩余流量：812.4 GB"), "{}", entry.content_html);
        assert!(entry.content_html.contains("今日已用 1.2 GB"), "{}", entry.content_html);
        // Tunnels: online only, with type, remote, local target.
        assert!(entry.content_html.contains("2 / 3"), "{}", entry.content_html);
        assert!(entry.content_html.contains("ssh-home"), "{}", entry.content_html);
        assert!(entry.content_html.contains("example.tld"), "{}", entry.content_html);
        assert!(entry.content_html.contains("127.0.0.1:22"), "{}", entry.content_html);
        assert!(!entry.content_html.contains("offline"), "{}", entry.content_html);
        assert!(!entry.content_html.contains("banned"), "{}", entry.content_html);
        // Link and metadata.
        assert_eq!(entry.link.as_deref(), Some(ENTRY_LINK));
        assert_eq!(entry.image_url, None);
        assert_eq!(entry.author, None);
    }

    #[test]
    fn the_body_escapes_what_the_api_states() {
        let now = 1797580800 - 213 * 86400;
        let mut tunnels = sample_tunnels();
        tunnels[0].name = "<script>alert(1)</script>".into();
        let mut plans = sample_plans(now);
        plans[0].name = Some("a & b \"c\"".into());
        let entry = build_normal_entry(now, &sample_normal(1797580800), &plans, &tunnels);
        assert!(!entry.content_html.contains("<script>"), "{}", entry.content_html);
        assert!(entry.content_html.contains("&lt;script&gt;"), "{}", entry.content_html);
        assert!(entry.content_html.contains("a &amp; b"), "{}", entry.content_html);
        assert!(entry.content_html.contains("c"), "{}", entry.content_html);
    }

    #[test]
    fn an_expired_group_is_stated_as_expired() {
        let now = 1797580800;
        let entry = build_normal_entry(now, &sample_normal(now), &[], &[]);
        assert!(entry.title.contains("已过期"), "{}", entry.title);
        assert!(!entry.title.contains("剩余"), "{}", entry.title);
        assert!(entry.content_html.contains("已过期"), "{}", entry.content_html);
    }

    #[test]
    fn no_plans_and_no_tunnels_is_not_a_failure() {
        let now = 1797580800 - 213 * 86400;
        let entry = build_normal_entry(now, &sample_normal(1797580800), &[], &[]);
        assert!(entry.content_html.contains("流量包：无"), "{}", entry.content_html);
        assert!(entry.content_html.contains("0 / 0"), "{}", entry.content_html);
        assert!(entry.title.contains("0 条隧道在线"), "{}", entry.title);
    }

    #[test]
    fn a_frozen_entry_states_the_freeze_and_no_traffic() {
        let now = 1734000000;
        let frozen = UserInfoFrozen {
            name: "testuser".into(),
            ban: BanInfo {
                title: "账户冻结".into(),
                reason: "违反服务条款".into(),
                expires_text: "解冻时间".into(),
                expires: now + 3 * 86400,
            },
        };
        let entry = build_frozen_entry(now, &frozen);
        assert!(entry.title.contains("账户已冻结"), "{}", entry.title);
        assert!(entry.title.contains("3 天后解冻"), "{}", entry.title);
        assert!(entry.content_html.contains("账户冻结"), "{}", entry.content_html);
        assert!(entry.content_html.contains("违反服务条款"), "{}", entry.content_html);
        assert!(entry.content_html.contains("解冻时间"), "{}", entry.content_html);
        assert!(!entry.content_html.contains("流量"), "{}", entry.content_html);
        assert!(!entry.content_html.contains("隧道"), "{}", entry.content_html);
    }

    #[test]
    fn a_frozen_entry_past_its_unfreeze_time_says_so() {
        let now = 1734000000;
        let frozen = UserInfoFrozen {
            name: "testuser".into(),
            ban: BanInfo {
                title: "账户冻结".into(),
                reason: "违反服务条款".into(),
                expires_text: "解冻时间".into(),
                expires: now - 1,
            },
        };
        let entry = build_frozen_entry(now, &frozen);
        assert!(entry.title.contains("已到期"), "{}", entry.title);
        assert!(entry.content_html.contains("已到期"), "{}", entry.content_html);
    }

    // --- 1.7 frozen short-circuit ---
    #[test]
    fn a_frozen_answer_reads_only_user_info() {
        let _guard = credentials();
        set_token(Some(TOKEN.into()));
        let now = Utc::now().timestamp();
        let frozen = FROZEN.replace("\"expires\":0", &format!("\"expires\":{}", now + 3 * 86400));
        // Only /user/info is served: a request to either other endpoint would
        // answer 404 and fail the collection.
        let (base, log) = server(vec![(USER_INFO, 200, frozen)]);
        let feed = tokio::runtime::Runtime::new()
            .unwrap()
            .block_on(collect_from(URL, &base, now))
            .unwrap();
        let entry = &feed.entries[0];
        assert!(entry.title.contains("账户已冻结"), "{}", entry.title);
        assert!(entry.content_html.contains("违反服务条款"), "{}", entry.content_html);
        let requests = log.lock().unwrap();
        assert_eq!(requests.len(), 1, "only /user/info may be read for a frozen account");
    }

    // --- 1.8 collection ---
    #[test]
    fn a_complete_answer_is_collected_into_one_entry() {
        let _guard = credentials();
        set_token(Some(TOKEN.into()));
        let now = Utc::now().timestamp();
        let (base, log) = server(normal_routes(now));
        let feed = tokio::runtime::Runtime::new()
            .unwrap()
            .block_on(collect_from(URL, &base, now))
            .unwrap();
        assert_eq!(feed.title, TITLE);
        assert_eq!(feed.entries.len(), 1);
        let entry = &feed.entries[0];
        assert!(entry.title.contains("剩余 213 天"), "{}", entry.title);
        assert_eq!(entry.link.as_deref(), Some(ENTRY_LINK));
        let paths: Vec<String> = log
            .lock()
            .unwrap()
            .iter()
            .map(|r| r.lines().next().unwrap_or("").split_whitespace().nth(1).unwrap_or("/").to_string())
            .collect();
        assert_eq!(paths, vec![USER_INFO, DATA_PLANS, TUNNELS]);
    }

    #[test]
    fn each_refused_endpoint_fails_naming_itself() {
        let _guard = credentials();
        set_token(Some(TOKEN.into()));
        let now = Utc::now().timestamp();
        let refusal = r#"{"code":401,"msg":"访问密钥无效"}"#.to_string();
        for refused in [USER_INFO, DATA_PLANS, TUNNELS] {
            let mut routes = normal_routes(now);
            for route in routes.iter_mut() {
                if route.0 == refused {
                    route.1 = 500;
                    route.2 = refusal.clone();
                }
            }
            let (base, _) = server(routes);
            let error = failure(
                tokio::runtime::Runtime::new()
                    .unwrap()
                    .block_on(collect_from(URL, &base, now)),
            );
            assert!(error.message.contains(refused), "{refused}: {}", error.message);
            assert!(error.message.contains("500"), "{refused}: {}", error.message);
            assert!(error.message.contains("401"), "{refused}: {}", error.message);
            assert!(error.message.contains("访问密钥无效"), "{refused}: {}", error.message);
            assert_eq!(error.status, Some(500), "{refused}");
        }
    }

    #[test]
    fn a_body_that_is_not_the_promised_shape_fails_naming_the_endpoint() {
        let _guard = credentials();
        set_token(Some(TOKEN.into()));
        let now = Utc::now().timestamp();
        for broken in [USER_INFO, DATA_PLANS, TUNNELS] {
            let mut routes = normal_routes(now);
            for route in routes.iter_mut() {
                if route.0 == broken {
                    route.2 = r#"{"unexpected":"shape"}"#.to_string();
                }
            }
            let (base, _) = server(routes);
            let error = failure(
                tokio::runtime::Runtime::new()
                    .unwrap()
                    .block_on(collect_from(URL, &base, now)),
            );
            let named = broken.split('?').next().unwrap();
            assert!(error.message.contains(named), "{broken}: {}", error.message);
        }
    }

    #[test]
    fn empty_plan_and_tunnel_lists_are_a_successful_collection() {
        let _guard = credentials();
        set_token(Some(TOKEN.into()));
        let now = Utc::now().timestamp();
        let normal = NORMAL.replace("\"expires\":1797580800", &format!("\"expires\":{}", now + 213 * 86400));
        let (base, _) = server(vec![
            (USER_INFO, 200, normal),
            (DATA_PLANS, 200, "[]".to_string()),
            (TUNNELS, 200, "[]".to_string()),
        ]);
        let feed = tokio::runtime::Runtime::new()
            .unwrap()
            .block_on(collect_from(URL, &base, now))
            .unwrap();
        let entry = &feed.entries[0];
        assert!(entry.content_html.contains("流量包：无"), "{}", entry.content_html);
        assert!(entry.content_html.contains("0 / 0"), "{}", entry.content_html);
    }

    // --- 4.1 one collection is one entry ---
    #[test]
    fn one_collection_is_one_entry_identified_and_dated_by_the_instant() {
        let _guard = credentials();
        set_token(Some(TOKEN.into()));
        let now = Utc::now().timestamp();
        let (base, _) = server(normal_routes(now));
        let feed = tokio::runtime::Runtime::new()
            .unwrap()
            .block_on(collect_from(URL, &base, now))
            .unwrap();

        let stamp = chrono::DateTime::from_timestamp(now, 0)
            .unwrap()
            .to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        assert_eq!(feed.entries.len(), 1);
        assert_eq!(feed.entries[0].guid, format!("timeline://natfrp/status/{stamp}"));
        assert_eq!(feed.entries[0].published_at.as_deref(), Some(stamp.as_str()));

        let conn = open_memory().unwrap();
        let stored = fetch::store_feed(&conn, URL, &feed).unwrap();
        assert_eq!(stored.new_entries, 1);
        assert_eq!(stored_guids(&conn), vec![format!("timeline://natfrp/status/{stamp}")]);
    }

    // --- 4.2 later collection is a new entry even when nothing changed ---
    #[test]
    fn a_later_collection_is_a_new_entry_and_leaves_the_earlier_one_alone() {
        let _guard = credentials();
        set_token(Some(TOKEN.into()));
        let now = Utc::now().timestamp();
        let conn = open_memory().unwrap();

        // First collection.
        let (base, _) = server(normal_routes(now));
        let first = tokio::runtime::Runtime::new()
            .unwrap()
            .block_on(collect_from(URL, &base, now))
            .unwrap();
        let stored = fetch::store_feed(&conn, URL, &first).unwrap();
        assert_eq!(stored.new_entries, 1);

        let read_id = db::list_all_entries(&conn, "all", db::EntryScope::All)
            .unwrap()
            .into_iter()
            .next()
            .unwrap()
            .id;
        db::set_read(&conn, read_id, true).unwrap();

        // Second collection an hour later with identical state.
        let later = now + 3600;
        let (base, _) = server(normal_routes(later));
        let second = tokio::runtime::Runtime::new()
            .unwrap()
            .block_on(collect_from(URL, &base, later))
            .unwrap();
        let stored = fetch::store_feed(&conn, URL, &second).unwrap();
        assert_eq!(stored.new_entries, 1, "a later instant is a new entry");

        let rows = stored_rows(&conn);
        assert_eq!(rows.len(), 2);
        let now_stamp = chrono::DateTime::from_timestamp(now, 0)
            .unwrap()
            .to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        let earlier = rows
            .iter()
            .find(|(guid, _, _)| guid.ends_with(&now_stamp))
            .expect("the earlier entry is still there");
        assert!(earlier.2, "the earlier entry keeps its read state");
        assert!(earlier.1.contains("812.4 GB"), "{}", earlier.1);
    }

    // --- 4.3 same-second collections share a row ---
    #[test]
    fn two_collections_in_the_same_second_share_a_row_and_keep_read_state() {
        let _guard = credentials();
        set_token(Some(TOKEN.into()));
        let now = Utc::now().timestamp();
        let conn = open_memory().unwrap();

        let (base, _) = server(normal_routes(now));
        let first = tokio::runtime::Runtime::new()
            .unwrap()
            .block_on(collect_from(URL, &base, now))
            .unwrap();
        fetch::store_feed(&conn, URL, &first).unwrap();
        let id = db::list_all_entries(&conn, "all", db::EntryScope::All).unwrap()[0].id;
        db::set_read(&conn, id, true).unwrap();

        // Same instant, different remaining traffic: same guid, refreshed in place.
        let normal = NORMAL
            .replace("\"expires\":1797580800", &format!("\"expires\":{}", now + 213 * 86400))
            .replace("872307857818", "870000000000");
        let (base, _) = server(vec![
            (USER_INFO, 200, normal),
            (DATA_PLANS, 200, PLANS.to_string()),
            (TUNNELS, 200, TUNNELS_JSON.to_string()),
        ]);
        let second = tokio::runtime::Runtime::new()
            .unwrap()
            .block_on(collect_from(URL, &base, now))
            .unwrap();
        let stored = fetch::store_feed(&conn, URL, &second).unwrap();
        assert_eq!(stored.new_entries, 0, "same second, same identity");

        let rows = stored_rows(&conn);
        assert_eq!(rows.len(), 1);
        assert!(rows[0].2, "read state survives the in-place refresh");
        assert!(rows[0].1.contains("810.3 GB"), "{}", rows[0].1);
    }

    // --- 4.4 interval change re-keys nothing ---
    #[test]
    fn the_guid_carries_the_collection_instant_and_nothing_else() {
        let _guard = credentials();
        set_token(Some(TOKEN.into()));
        let now = Utc::now().timestamp();
        let mut guids = Vec::new();
        for offset in [0i64, 600] {
            let at = now + offset;
            let (base, _) = server(normal_routes(at));
            let feed = tokio::runtime::Runtime::new()
                .unwrap()
                .block_on(collect_from(URL, &base, at))
                .unwrap();
            let guid = feed.entries[0].guid.clone();
            assert!(guid.starts_with("timeline://natfrp/status/"), "{guid}");
            let stamp = guid.trim_start_matches("timeline://natfrp/status/");
            // The suffix is a full UTC instant, to the second — not a date
            // and not anything derived from a refresh interval.
            assert_eq!(
                stamp,
                chrono::DateTime::from_timestamp(at, 0)
                    .unwrap()
                    .to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
            );
            assert!(stamp.contains('T'), "{stamp}");
            guids.push(guid);
        }
        assert_ne!(guids[0], guids[1], "each collection instant is its own identity");
    }

    // --- 4.6 refused key fails with the API's own refusal ---
    #[test]
    fn a_refused_key_fails_with_the_apis_own_refusal() {
        let _guard = credentials();
        set_token(Some("bad-key".into()));
        let now = Utc::now().timestamp();
        let (base, _) = server(vec![(
            USER_INFO,
            500,
            r#"{"code":401,"msg":"访问密钥无效"}"#.to_string(),
        )]);
        let error = failure(
            tokio::runtime::Runtime::new()
                .unwrap()
                .block_on(collect_from(URL, &base, now)),
        );
        assert!(error.message.contains("401"), "{}", error.message);
        assert!(error.message.contains("访问密钥无效"), "{}", error.message);
        assert_eq!(error.status, Some(500));
    }

    // --- 4.7 the key reaches no other output ---
    #[test]
    fn the_key_reaches_no_url_entry_or_failure_message() {
        let _guard = credentials();
        let secret = "wdnmdtoken666666";
        set_token(Some(secret.into()));
        let now = Utc::now().timestamp();

        // Success path.
        let (base, _) = server(normal_routes(now));
        let feed = tokio::runtime::Runtime::new()
            .unwrap()
            .block_on(collect_from(URL, &base, now))
            .unwrap();
        let entry = &feed.entries[0];
        for text in [&feed.title, &entry.guid, &entry.title, &entry.content_html, &entry.excerpt] {
            assert!(!text.contains(secret), "key leaked into: {text}");
        }
        assert!(!URL.contains(secret), "the subscription URL carries no key");

        // Failure path: a transport failure quoting the URL, and a refusal
        // quoting the body.
        let (refusing, _) = server(vec![(
            USER_INFO,
            500,
            r#"{"code":401,"msg":"访问密钥无效"}"#.to_string(),
        )]);
        let error = failure(
            tokio::runtime::Runtime::new()
                .unwrap()
                .block_on(collect_from(URL, &refusing, now)),
        );
        assert!(!error.message.contains(secret), "{}", error.message);

        let error = failure(
            tokio::runtime::Runtime::new()
                .unwrap()
                .block_on(collect_from(URL, "http://127.0.0.1:1", now)),
        );
        assert!(!error.message.contains(secret), "{}", error.message);
    }
}
