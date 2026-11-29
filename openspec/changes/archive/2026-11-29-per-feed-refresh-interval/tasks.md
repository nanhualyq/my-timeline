## 1. Storage

- [x] 1.1 Add `min_interval_minutes INTEGER NOT NULL DEFAULT 60` and `min_interval_ctr INTEGER NOT NULL DEFAULT 0` to `COLUMN_MIGRATIONS` in `src-tauri/src/db.rs`, plus the one-time backfill `UPDATE feeds SET min_interval_minutes = 60 WHERE min_interval_minutes IS NULL`, and verify with `cd src-tauri && cargo test` that a database created before the change opens with every feed at 60
- [x] 1.2 Carry the interval on `FeedDto` and select it in `list_feeds` and `get_feed`, and verify a test asserts a feed added by `insert_or_update_feed` reports 60 while its `min_interval_ctr` stays 0
- [x] 1.3 Add `db::set_feed_interval(conn, feed_id, minutes)` that validates the bound (at least one hour), writes the column and raises the shared counter, modelled on `set_feed_title`, and verify tests cover the refusal, the stored value, and the counter strictly increasing
- [x] 1.4 Register a `set_feed_interval` Tauri command in `src-tauri/src/lib.rs` and add it to the handler-registration test, verifying with `cargo test`

## 2. Sync

- [x] 2.1 Add `min_interval_minutes: Option<i64>` and `min_interval_ctr: i64` to `FeedRecord` in `src-tauri/src/sync.rs`, both `#[serde(default)]`, and select them in `project`, verifying that a library's export names the interval and that a document written without the fields still parses
- [x] 2.2 Teach `import` to apply the interval: update an existing row only when the document's counter is higher, and insert a missing feed with the document's value or 60 when the document carries none, verifying with tests for both branches and for a document that omits the field entirely
- [x] 2.3 Resolve the interval in `merge` through `pick_field`, and verify the symmetry, idempotence, and fixed-point tests still pass with two documents that disagree on the value
- [x] 2.4 Replace the Rust test that asserted the schedule is absent from the document with one asserting the interval IS carried while `last_fetched_at` is not, verifying with `cargo test`

## 3. Due predicate and the run report

- [x] 3.1 Give `RefreshTarget` a `minIntervalMinutes`, change `isDue` to read it from the target, delete the library-wide interval argument from `dueTargets`, and verify unit tests cover: never fetched is due, exactly-at-the-interval is due, one minute short is not, and jitter never shortens the gap
- [x] 3.2 Make `refreshScope` in `src/App.vue` gate its targets by default, take an option to bypass the gate, and return the skipped count plus the next due time; pass the bypass only from the single-feed refresh path, and verify with jsdom tests that a bulk refresh skips a feed inside its interval while a row-menu refresh fetches it
- [x] 3.3 Add `skipped` and the next due time to `RefreshSummary`, show both in `RefreshPanel`, and verify the panel reports "no feed fetched, eight skipped, next in 23 minutes" for a scope with nothing due and withdraws on its own

## 4. Schedule and triggers

- [x] 4.1 Reduce `RefreshSettings` to `{enabled}`, delete `REFRESH_INTERVALS_MINUTES` and the interval validation from `save_refresh_settings`, and verify a stored `{"enabled":true,"interval_minutes":30}` still loads as enabled with `cargo test`
- [x] 4.2 Remove the arrival trigger from `src/App.vue` (`RESUME_REFRESH_MS`, `hiddenAt`, `dueRefresh`, and the resume branch of `onVisibilityChange`), start and stop the one-minute tick on becoming visible and hidden with its first check one period later, and verify with jsdom tests that becoming visible after a long hidden period fetches nothing until a tick fires
- [x] 4.3 Remove the interval control and the next-check statement from `SettingsDialog.vue`, keep the switch and the last-check line, point the section at the feed dialog, and verify with jsdom tests for turning updating on, turning it off, and the absence of an interval control

## 5. The edit form

- [x] 5.1 Add the minimum-interval control to `FeedEditDialog.vue` as a number plus a unit select (hours, days, weeks, months, years), converting to and from minutes with the fixed table, and verify unit tests that a stored 1440 reopens as "1 day", a stored 525600 as "1 year", and a value below one hour is refused with a message
- [x] 5.2 Send the interval only when it changed, through `api.ts`'s shared-state wrapper so the sync control records the edit, and verify with a `mockIPC` test that the command is invoked once with minutes and that the sync notice reports a pending change
- [x] 5.3 Show the feed's next fetch time in the dialog's status list, derived from `last_fetched_at` plus the interval, and verify a test where a feed fetched ten minutes ago with a one-hour interval reports about fifty minutes

## 6. Frontend fixtures and cleanup

- [x] 6.1 Rebuild `src/__tests__/resumeRefresh.spec.ts` as tests for the due predicate, the skipped report, and the removal of the arrival trigger, and verify `npm test` passes
- [x] 6.2 Add the interval to every feed fixture (`fakeBackend.ts`, `app.spec.ts`, `sidebar.spec.ts`) and to the `Feed` interface in `src/api.ts`, and verify `npm run check` and `npm test` pass

## 7. Verification

- [x] 7.1 Run `npm run check`, `npm test`, and `cd src-tauri && cargo test`, and verify all three pass
- [x] 7.2 Drive the desktop app over CDP (`WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222 npm run dev`) and verify: a feed fetched minutes ago is reported as skipped by the refresh action, the row menu refetches it, the edit dialog round-trips "1 day", and Settings shows a switch with no interval control
