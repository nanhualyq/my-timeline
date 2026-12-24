## Context

See proposal.md for why. What shapes the design is the SakuraFrp API and the
existing custom-source machinery.

Measured from the published OpenAPI document (`https://api.natfrp.com/docs/openapi.yaml`,
"OpenAPI Schema for SakuraFrp API v4", version 4.1.0) and a probe of the
unauthenticated endpoint (2026-12-23):

- **Base and auth.** Server `https://api.natfrp.com/v4`. Auth is a personal
  access key (访问密钥, `UserToken`) sent as `Authorization: Bearer <key>`; the
  schema also allows `?token=`, which this source does not use so the key never
  appears in a URL.
- **Refusals carry their own code in the body.** `GET /v4/user/info` with no
  key answered **HTTP 500** with `{"code":401,"msg":"访问密钥无效"}`, and a
  collection from the dev build with an invalid key returned the same refusal
  live over CDP during verification. So the HTTP status alone does not say the
  key was rejected: the API's `code` and `msg` in the body are the diagnosis
  the reader needs, and the message has to carry both.
- **`GET /user/info`** is a `oneOf`:
  - normal account: `name`, `group{name, level, expires}` (`expires` is Unix
    seconds), `traffic[2]` = `[todayUsed, totalRemaining]` in bytes, plus
    `speed`, `tunnels` (cap), `sign`, …;
  - frozen account: `id`, `name`, `avatar`, `ban{title, reason, expires_text,
    expires}` — and no `group` and no `traffic` at all.
- **`GET /user/data_plans`** defaults to `status=valid`; items carry `id`,
  `name?` (optional in the schema), `total`, `remaining`, `start_time`,
  `end_time` (Unix seconds).
- **`GET /tunnels`** returns an array of `Tunnel{id, name, type, node, online,
  status, status_reason, remote, local_ip, local_port, status_reason, …}`.
  `online` is the running flag; `status` (`0` normal, `2` banned) describes the
  tunnel's standing, not its liveness.
- **`https://www.natfrp.com/tunnel`** answers `200` — the panel's tunnel page is
  where a reader acts on an entry.
- **Credentials in this codebase.** `Source::collect` receives only the
  canonical URL. The X source's cookie reaches it through a `meta` row in the
  local database (`db::load_x_cookie` / `db::save_x_cookie`), Tauri commands
  (`load_x_cookie` / `save_x_cookie`), a process-global (`sources::x::set_cookie`)
  set at startup and after each save, and a password field in the Settings
  dialog's sources tab. The sync document never carries it.
- **Shared helpers.** `fetch::finish_entry` derives excerpt and cover from the
  body; `fetch::fetch_bytes_with` attaches headers and turns refusals into
  `FetchError{message, status}` with the status and up to 200 characters of the
  response body. There is no shared byte-size or timestamp formatter.

## Goals / Non-Goals

**Goals:**

- One source, one path: `timeline://natfrp/status`.
- One successful collection = one snapshot entry, the reader's chosen shape,
  with an identity rule that is deterministic from the collection event.
- Credentials handled exactly as the X cookie is: reader-stored in Settings,
  device-local, out of the sync document and out of every URL and message.
- Every unreadable answer is a named failure (endpoint, HTTP status, API
  `code`/`msg`), never an empty snapshot.
- Reuse the registry, resolver, suggestions, storage, sanitising, and sync with
  no change to `Source`, `fetch.rs` or `db.rs`'s schema.

**Non-Goals:**

- No writes to the API: no starting/stopping/creating/editing tunnels, no
  check-in (`sign` uses a separate action), no turning traffic plans on or off.
- No `/user/traffic_history`, `/node/stats`, `/system/bulletin` or `/computers`
  reads — the reader asked for remaining time, traffic and running tunnels.
- No change to `Source`, `ResolveError`, suggestions, or the sync document.
- No encryption at rest for the key beyond what the X cookie has (a plain
  `meta` row in the local database).

## Decisions

### D1: A snapshot is identified by the collection instant

The guid is `timeline://natfrp/status/<instant>` where `<instant>` is the
collection's UTC time to the second in RFC 3339 (`2026-12-11T14:30:00Z`);
`published_at` is the same instant. One collection → one entry; a later
collection → a new entry even if nothing changed; two collections within the
same second → the same guid, so the row is refreshed in place and keeps its
read/star state.

Alternatives considered (the user chose "one entry per collection"):

- **One row per calendar day** (refresh today's row in place): rejected by the
  user; a status that changes within a day would only ever show its last value,
  and the row's identity would depend on the collecting device's timezone.
- **Identity from the state itself** (hash of days/traffic/online set):
  rejected; remaining traffic changes on every refresh, so it would still add a
  row per collection unless the traffic were quantised, and quantising is an
  invented rule.
- **One fixed guid, updated in place forever**: rejected; no history, and the
  subscription would hold a single row whose position shifts on every refresh.

Trade-off accepted: SakuraFrp publishes no stamp for the account state (unlike
gold-price's `updatedAt`), so identity has to come from the collecting
installation's clock. Two installations collecting the same state at different
moments derive different guids and do not pair that snapshot's read/star marks
through sync; only same-second collections pair. That follows from the choice
of one entry per collection and is written into the spec rather than papered
over.

### D2: The access key is stored like the X cookie

- `db.rs`: `meta` key `natfrp_token`, with `load_natfrp_token` /
  `save_natfrp_token`; an empty or whitespace value reads back as `None`
  (cleared means no key, matching `x_cookie`).
- `sources/natfrp.rs`: a process-global `Option<String>` with
  `set_token(Option<String>)` / `token()`, the same shape as `x::set_cookie`.
- `lib.rs`: `load_natfrp_token` / `save_natfrp_token` Tauri commands (save
  refreshes the global so the next collection uses the new key without a
  restart), plus the startup load next to `sources::x::set_cookie`.
- Settings dialog: a "SakuraFrp" block in the existing `sources` tab, a
  password input and Save button mirroring the "X timeline" block, showing
  whether a key is stored and never echoing the stored value unless the reader
  typed it.
- `api.ts`: `loadNatfrpToken` / `saveNatfrpToken` bridge wrappers.

Alternatives considered:

- **Key in the URL path** (`timeline://natfrp/<key>`): rejected by the user; the
  URL is stored in `feeds.url`, written into the sync document, shown in the
  edit dialog and carried in unknown-source errors, and a rotated key would
  mean a new subscription with orphaned read state.
- **Giving `Source::collect` a context (db handle / settings)**: cleaner in the
  abstract, but changes the trait, every source, and both call sites for one
  value when the X cookie already established the global-plus-Settings pattern.
  Rejected as disproportionate; if a third credential-using source appears, the
  context refactor is the better move then.

With no key stored the collection fails before sending any request, with a
message naming the missing key and the Settings section ("SakuraFrp"), as the
X source does. The key is sent only in the `Authorization` header to
`api.natfrp.com`; it is never put in a URL, so it cannot surface in a
`FetchError` message (which quotes the URL on a transport failure) and never
enters the entry or the sync document.

### D3: Three GETs, all required; a refusal names the endpoint

One collection reads `/user/info`, `/user/data_plans?status=valid`, and
`/tunnels`, each with `Authorization: Bearer <key>` via
`fetch::fetch_bytes_with`. Any refusal or unreadable body fails the whole
collection with a message naming the endpoint, the HTTP status, and — when the
body is the API's error object — its `code` and `msg` (the key-rejected case
answers HTTP 500 with `{"code":401,"msg":"访问密钥无效"}`, so both the status
and the body's code/msg are kept in the message). The error carries the HTTP
status in `FetchError::status` so the refresh panel reports it like any other
refusal.

Alternatives considered:

- **Tolerate a partial answer like gold-price**: rejected. Gold tolerated a
  refused quote because its provider was measured answering `404` per IP and
  the reading was still useful. Here a refusal is a statement about the key or
  the endpoint; silently omitting the tunnel section would read as "zero
  tunnels online", which is the exact kind of false statement the source exists
  to avoid.
- **Retry**: no. The API has no documented transient refusal mode; a retry
  doubles the request count against a reader's own key quota and hides the
  refusal behind a delay.

An empty `data_plans` array or an empty `tunnels` array is a successful
collection, stated as "no traffic plans" / "0 of 0 tunnels online", not a
failure (matching the empty-list rule the other sources follow).

All fields are read with `serde` into `Option`s so a missing or wrongly-typed
field produces a message naming the endpoint and the missing field instead of
serde's generic complaint; unknown fields are ignored, so an API addition does
not break the source.

### D4: A frozen account short-circuits

When `/user/info` answers the freeze shape (the answer carries `ban`), the
collection succeeds with one entry stating that the account is frozen, the
freeze's `title` and `reason`, and the unfreeze instant read as Beijing time
with the days remaining, and it sends no `/user/data_plans` or `/tunnels`
request. The entry states no traffic, no plans and no tunnels — the API's
answer does not carry them, and writing zeroes would be inventing figures.

Why short-circuit rather than read the other two endpoints: the freeze is the
account state that matters, and the other endpoints' answers under a freeze
are not documented; a refusal from either would otherwise hide the freeze
behind a failure.

### D5: Rendering — units, days, and Beijing time

- **Bytes** are scaled by 1024 (B, KB, MB, GB, TB) and written with one
  decimal place (`872307857818` → `812.4 GB`). The same formatter is used for
  the total remaining, today's consumed, and each plan's remaining amount.
- **Instants** from the API (Unix seconds) are rendered as Beijing time
  (UTC+8) `YYYY-MM-DD HH:MM`, matching the publisher's locale; the stored
  `published_at` stays the collection instant in UTC.
- **Days remaining** = whole days between the collection instant and the
  instant, rounded down, so 23 hours left is 0 days and 5 days 23 hours is 5
  days; an instant at or before the collection instant is stated as `已过期`
  (expired) rather than a negative count.
- **Title** (normal account):
  `SakuraFrp · 剩余 <days> 天 · 流量 <size> · <n> 条隧道在线`, with `已过期` in
  place of `剩余 <days> 天` when the group has expired and `<n> 条隧道在线`
  counting only online tunnels. Frozen account:
  `SakuraFrp · 账户已冻结 · <days> 天后解冻` (`已到期` when the unfreeze instant
  has passed).
- **Body**: an HTML `<ul>` whose items are the user group line, one line per
  valid traffic plan, the remaining/today traffic line, and a tunnel line per
  online tunnel (name, type, remote address, `local_ip:local_port`). Every
  text value is escaped before it enters the HTML; numbers are formatted.
  `fetch::finish_entry` derives the excerpt and cover from that body; no cover
  is declared, so the entry has no image.
- **Feed**: channel title `SakuraFrp 账户状态`, `site_url` = the API base, one
  entry, `link` = `https://www.natfrp.com/tunnel`, no author, no categories.

### D6: Tests sit at the same layers as the other sources

Unit tests cover path canonicalisation, response parsing (normal, frozen,
missing fields, wrong types), title/body composition, byte/day/time
formatting, and refusal messages. Collection tests point the three endpoints
at a local fixture HTTP server (the `serve` helper pattern in `gold.rs`) with
fixture ledgers modelled on the OpenAPI schema's examples, and seed the token
through `set_token`; they cover success, the frozen short-circuit, each
endpoint's refusal, a malformed body, no token (asserting no request is made),
and persistence through an in-memory database for guid/serialisation rules.
A live test against `api.natfrp.com` is ignored by default and reads the key
from an environment variable, so no key is ever committed.

## Risks / Trade-offs

- **A row per refresh can fill the list at a short interval** (a 1-minute
  interval is 1440 rows/day) → the retention window already prunes old entries
  and the row is tiny; the reader can set a longer interval for this
  subscription, and the user chose this shape explicitly.
- **Cross-install read/star pairing is lost for snapshots** (each device's
  clock names the row) → accepted trade-off of D1 and stated in the spec; the
  alternative would require an upstream stamp the API does not provide.
- **The API answers refusals with an HTTP 500 in at least one measured case** →
  the message carries the HTTP status *and* the JSON `code`/`msg`, so the reader
  sees `401 访问密钥无效` regardless of the transport status.
- **The key sits in plaintext in the local SQLite file** → same posture as the
  stored X cookie; the file is device-local and never synced. A platform
  keystore is out of scope for this change.
- **API changes** (new field required, tunnel `status` values, plan shape) → all
  fields are optional in the parse, missing ones fail visibly naming the
  endpoint, and unknown ones are ignored; a reworded refusal still reaches the
  reader through its body.
- **Subscriptions created here and later opened by an older build** → the
  existing unknown-source rule applies: the subscription stays and fails with
  "unknown source" rather than being deleted.

## Migration Plan

No schema migration: one new `meta` row is written when the reader first saves
a key, and the source registers itself in `sources::mod`. Rolling back means
removing the module, the registry line, the two commands, the Settings block,
and the `meta` key — subscriptions already created remain in the library and
fail visibly as an unknown source under the existing rule.
