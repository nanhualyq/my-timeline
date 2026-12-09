## 1. Credentials: storage, snapshot, commands

- [x] 1.1 Add load and save of the stored X cookie to `src-tauri/src/db.rs`
  beside `refresh_settings`, with a unit test proving the default when nothing
  is stored, a round trip, and a stored value that survives being read back
  (`cd src-tauri && cargo test x_cookie`).
- [x] 1.2 Add the process-wide snapshot `sources/x.rs` reads from, plus the
  function the save path calls to refresh it, with a unit test that a snapshot
  set by one call is what a later read sees (`cargo test snapshot`).
- [x] 1.3 Load the cookie into the snapshot during application startup in
  `src-tauri/src/lib.rs`, and refresh it from the save command, verified by
  `npm run check` and by the startup path being covered in 7.2 (a saved cookie
  is used by the next collection without a restart).

## 2. Settings section

- [x] 2.1 Add the X credentials section to `src/components/SettingsDialog.vue`
  — load on open, save on edit, report the stored state — and verify with a new
  `src/__tests__/xSettings.spec.ts` modelled on `retentionSettings.spec.ts`:
  none stored is reported, a pasted cookie is saved and re-read, a cleared cookie
  reports none (`npm test`).
- [x] 2.2 Verify the section does not reach sync: the export test in
  `src/__tests__/syncFile.spec.ts`'s style, or a `cargo test` asserting the sync
  document carries no cookie field, per the settings spec scenario
  (`npm test` / `cargo test sync`).

## 3. POST helper

- [x] 3.1 Add `post_json` to `src-tauri/src/fetch.rs` mirroring
  `fetch_bytes_with` (same timeout, user agent, status-carrying refusal), and
  verify with a test against the existing `echo_server` fixture that the body and
  headers reach the wire and that a non-2xx arrives as a `FetchError` carrying
  its status (`cargo test post_json`).

## 4. The source

- [x] 4.1 Capture a `HomeLatestTimeline` answer as
  `src-tauri/testdata/x-home.json`, trimmed like `caixin-news.json`, and verify
  it is read by the parse tests (`cargo test sources::x`).
- [x] 4.2 Create `src-tauri/src/sources/x.rs` with `name` = `x.com`, `paths` =
  `["home"]`, and case-folding `canonical_path`, registered with one static and
  one line in `sources/mod.rs`; verify `cargo test sources` covers
  `timeline://x.com/home` resolving to itself and `timeline://X.COM/Home`
  resolving to the same URL.
- [x] 4.3 Implement the read and the item walk: twenty items in X's order,
  non-tweet items skipped, `published_at` from the tweet's own `created_at`,
  guid and link from the status address of the tweet the item stands for (the
  original author and id for a retweet); verify with tests on the fixture that a
  promoted item yields no entry, that a tweet and a retweet of it produce one
  guid, and that two different tweets produce two (`cargo test sources::x`).
- [x] 4.4 Implement the entry assembly: title truncated to eighty characters,
  `summary_html` = the author line, body ordered pictures → author row → text →
  quoted tweet, retweet notice first when the item is a retweet; verify with
  tests that the first `img` in the body is the tweet's picture when it has one
  and the avatar when it does not, and that the excerpt is the author line
  rather than the opening of the text (`cargo test sources::x`).
- [x] 4.5 Implement the three failures the specs require — no cookie stored
  (message naming the cookie and the Settings section), an upstream refusal
  (status carried), an answer with no item (message saying no item was read) —
  and verify each with a test asserting the message, none of them reaching the
  network (`cargo test sources::x`).

## 5. Query-id re-derivation

- [x] 5.1 Provide X's page and the bundle holding `HomeLatestTimeline` as
  fixtures under `src-tauri/testdata/`, labelled **synthetic rather than
  captured**: a real page of that shape is behind the reader's login, and the
  reader chose to proceed on synthetic fixtures (recorded in design.md). A test
  extracts the query id from them; the feature flags are the compiled-in set
  and are not extracted from the bundle (`cargo test sources::x`).
- [x] 5.2 Implement the derivation (page → script addresses → search → retry
  once) with the derived values kept in memory for the rest of the run, and
  verify against a local fixture server that an unknown-query-id refusal
  triggers one re-derivation and a successful retry, that a later collection
  reuses the derived values without re-fetching the bundle, and that a `403`
  does not trigger it (`cargo test sources::x`).
- [x] 5.3 Verify the degraded path: a derivation that finds nothing keeps the
  compiled-in id and the collection fails carrying the endpoint's status
  (`cargo test sources::x`).

## 6. Registration and offers

- [x] 6.1 Add `x.com` to the tests that state what this build provides — the
  unknown-source error and the offers — and verify `cargo test sources` proves
  `timeline://x.com/home` is offered and resolves to itself unchanged.
- [x] 6.2 Verify the add-feed input offers `timeline://x.com/home` in the real
  app over CDP, as `sourceSuggestions.spec.ts` covers it in jsdom
  (`npm test sourceSuggestions` plus the CDP check in 7.2).

## 7. Whole-application verification

- [x] 7.1 Run `npm run check`, `npm test`, and `cd src-tauri && cargo test`, all
  green.
- [x] 7.2 Drive the desktop app over CDP (`WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=
  --remote-debugging-port=9222 npm run dev`): with no cookie stored,
  `timeline://x.com/home` fails with the message naming Settings; after a cookie
  is stored, entries appear with covers, each row showing the tweet's text as
  its title and the author line as its snippet, and a second refresh adds
  nothing.
- [x] 7.3 Repeat the **settings and credential path** on the Android emulator
  per AGENTS.md (debug APK installed over `adb`, CDP through
  `adb forward tcp:9333 localabstract:webview_devtools_remote_<pid>`): the X
  timeline section is present and reports no cookie stored, the add-feed input
  offers `timeline://x.com/home`, a cookie saved through the real
  `save_x_cookie` command reads back (1226 characters), and adding the source
  without one fails with the message naming Settings — byte-identical to the
  desktop. **Not verified: a successful collection.** `x.com` times out from
  the emulator on this network (`example.com` and `baidu.com` answer; `x.com`
  does not), because the egress needs a proxy that the desktop build reads from
  the Windows registry and the Android build has no equivalent source:
  `settings put global http_proxy` is not honoured by reqwest, and the
  playstore image refuses `adb root`. Recorded in design.md as a known gap.

## 8. Record what the implementation learned

- [x] 8.1 Update this change's `design.md` with anything the build revealed that
  changes or qualifies the design (a status X actually answers, a bundle shape
  the derivation had to handle), and tick this change's task checkboxes as work
  lands, per AGENTS.md.
