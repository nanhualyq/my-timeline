## 1. Source module

- [x] 1.1 Create `src-tauri/src/sources/natfrp.rs` implementing `Source` with
  `name = "natfrp"`, `paths = ["status"]`, and a `canonical_path` accepting only
  `status` (case-folded, slash-trimmed, as `gold.rs` does); verify with a unit
  test that `status`, `/Status/` canonicalise and that `""`, `tunnels`,
  `status/1` are refused
- [x] 1.2 Add the process-global access key: `set_token(Option<String>)` and
  `token()` holding the key the way `x.rs` holds its cookie; verify with a unit
  test that a token set is returned, a cleared one reads as none, and that
  `collect` with no token returns a failure naming the missing key and the
  Settings "SakuraFrp" section without making any request
- [x] 1.3 Implement `api_get(path, token)` over `fetch::fetch_bytes_with` with
  `Authorization: Bearer <key>`; verify with unit tests against a local fixture
  server that the header is sent and that a refusal (including the API's
  measured `HTTP 500` + `{"code":401,"msg":"访问密钥无效"}` body) yields a
  `FetchError` naming the endpoint, carrying the status and the API's `code`
  and `msg`, and never the key
- [x] 1.4 Parse the three answers with `serde` into optional-field structs:
  user info (normal shape: `name`, `group{name, expires}`, `traffic[2]`; frozen
  shape: `ban{title, reason, expires_text, expires}`), valid traffic plans
  (`id`, `name?`, `remaining`, `end_time`), and tunnels (`name`, `type`,
  `online`, `remote`, `local_ip`, `local_port`); verify with unit tests that
  each shape parses and that a missing or wrongly-typed field names the endpoint
  and the field instead of failing as a generic parse error
- [x] 1.5 Implement the formatters: bytes scaled by 1024 with one decimal
  (unit test `872307857818` → `812.4 GB`), Unix seconds rendered as Beijing time
  (unit test `1797580800` → `2026-12-18 16:00`), and whole days remaining
  rounded down with an instant at or before the collection instant stating
  `已过期` (unit tests at 23 hours → 0 days, 5 days 23 hours → 5 days, past → expired)
- [x] 1.6 Build the snapshot entry from the three answers: `guid` and
  `published_at` = the collection instant in UTC RFC 3339 to the second,
  `link` = `https://www.natfrp.com/tunnel`, no image, no author; title
  `SakuraFrp · 剩余 <days> 天 · 流量 <size> · <n> 条隧道在线` (or `已过期` for an
  expired group), body `<ul>` carrying the group line, one line per traffic plan
  (named by `name` or `id`), the remaining/today traffic line, and only online
  tunnels with type, remote address and `local_ip:local_port`, all text escaped;
  verify with unit tests asserting the title states days/traffic/online count
  and the body carries each plan and only online tunnels
- [x] 1.7 Implement the frozen short-circuit: when `/user/info` answers the
  freeze shape, return one entry stating the freeze title, reason, unfreeze
  time in Beijing time and days remaining, with no traffic/plan/tunnel lines,
  and make no `/user/data_plans` or `/tunnels` request; verify with a
  fixture-server test that only `/user/info` is hit and the entry carries the
  freeze fields
- [x] 1.8 Implement the collection over the three endpoints: any refusal or
  unreadable body fails the whole collection naming the endpoint, status and
  API `code`/`msg`; an empty plan list or empty tunnel list succeeds stating
  none; assemble `ParsedFeed` with title `SakuraFrp 账户状态`, `site_url` the
  API base, and exactly one entry; verify with fixture-server tests covering the
  success path, each endpoint's refusal, a malformed body, empty lists, and the
  one-entry feed shape

## 2. Registry wiring

- [x] 2.1 Add `static NATFRP: natfrp::Natfrp = natfrp::Natfrp;` and include it
  in the non-test and test `SOURCES` slices in `src-tauri/src/sources/mod.rs`;
  verify with `cargo test` that the existing registry tests pass unchanged
  (`every_offered_url_is_one_this_build_accepts_unchanged`,
  `the_offers_are_exactly_the_paths_the_names_this_build_has`)
- [x] 2.2 Extend the unknown-source test's name list with `natfrp` and add a
  resolve test asserting `timeline://natfrp/status` resolves to itself
  canonically and `timeline://natfrp/status/1` is refused; verify with `cargo
  test`
- [x] 2.3 Confirm `suggestions()` contains `timeline://natfrp/status` and update
  the expected list in `src/__tests__/sourceSuggestions.spec.ts`; verify with
  `npm test`

## 3. Key storage and Settings UI

- [x] 3.1 Add `db::load_natfrp_token` / `db::save_natfrp_token` over a
  `natfrp_token` meta key with whitespace-only reading back as `None`; verify
  with in-memory database tests (none when nothing saved, round-trips trimmed, a
  cleared key reads as none)
- [x] 3.2 Add `load_natfrp_token` / `save_natfrp_token` Tauri commands in
  `lib.rs` (save refreshes the global so the next collection uses the new key),
  register them in the invoke handler, and load the stored key at startup
  beside `sources::x::set_cookie`; verify with `cargo test` and that the built
  app's Settings save takes effect on the next refresh without a restart
- [x] 3.3 Add `loadNatfrpToken` / `saveNatfrpToken` bridge calls in `src/api.ts`
  and a "SakuraFrp" block in the Settings dialog's sources tab (password input,
  Save, stored/not-stored hint, error line, mirroring the "X timeline" block);
  verify with a `mockIPC` test in `src/__tests__/` following `xSettings.spec.ts`
  (shows not stored initially, saves through `save_natfrp_token`, reports
  stored, clears back to not stored) and `npm test`
- [x] 3.4 Verify the stored key never enters the sync document: inspect the
  sync-document export path for the new `meta` key (only the keys the sync
  serialiser names are exported) and assert in a Rust test or existing sync test
  that a stored natfrp token leaves the document unchanged; verify with `cargo
  test`

## 4. Behavioral tests against the spec

- [x] 4.1 One collection is one entry: store a fixture collection into an
  in-memory database and assert one row whose guid is
  `timeline://natfrp/status/<collection instant>` and whose `published_at` is
  that instant (spec "One collection is one entry")
- [x] 4.2 A later collection is a new entry even when nothing changed: collect
  identical fixtures at two instants and assert two rows, the earlier row's
  contents and read/star state untouched (spec "A later collection is a new
  entry even when nothing changed")
- [x] 4.3 Same-second collections share a row: collect twice with the same
  instant, assert one row, refreshed contents, read/star state preserved (spec
  "Two collections in the same second are one row")
- [x] 4.4 Interval change re-keys nothing: assert stored guids carry only the
  collection instant, no date or interval component (spec "Changing the interval
  does not re-key the past")
- [x] 4.5 No key sends no request: run the collection with no token against a
  fixture server that counts requests and assert zero requests, a failure naming
  the missing key and the Settings section (spec "The source is subscribed
  before a key is stored")
- [x] 4.6 Refused key fails with the API's own refusal: serve the measured
  `HTTP 500` + `{"code":401,"msg":"访问密钥无效"}` body for `/user/info` and assert
  the message carries `401` and `访问密钥无效` (spec "A refused key fails with the
  API's own refusal")
- [x] 4.7 The key reaches no other output: after a successful and a failing
  collection with a stored key, assert the stored entry, the failure message
  and the subscription URL contain no part of the key (spec "The key reaches no
  other output")

## 5. Whole-build verification

- [x] 5.1 Run `cargo test` in `src-tauri` and `npm test` and `npm run check`;
  verify all pass
- [x] 5.2 Drive the dev build over CDP: save a key in Settings → SakuraFrp,
  add `timeline://natfrp/status` from the add-feed input (confirm the offer
  appears), refresh, and inspect the stored entry's title and body in the entry
  list and reading pane; verify the snapshot shows days remaining, remaining
  traffic and the online tunnel list (or record that no live key was available
  and the fixture-server tests stand in)
