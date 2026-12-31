## 1. Schema and migration

- [x] 1.1 Add the `refresh_log` table and its two indexes to `db.rs` (design D2) and apply it from `init_schema`, then verify with a test that `open_memory()` reports the table, both indexes, and the `ON DELETE CASCADE` foreign key via `pragma_table_info` / `pragma_foreign_key_list`
- [x] 1.2 Add a `RETIRED_COLUMNS` list in `init_schema` running `ALTER TABLE feeds DROP COLUMN last_error` and ignoring the "no such column" error, and remove `last_error` from the base `SCHEMA`; verify with a test that builds a pre-upgrade `feeds` table carrying `last_error`, runs `init_schema` twice, and asserts the column is gone and both runs succeed

## 2. Recording attempts

- [x] 2.1 Replace `db::set_feed_fetch_result` with `db::record_refresh_attempt(conn, feed_id, attempted_at, new_entries, status, error)` writing `feeds.last_fetched_at` and the `refresh_log` row in one transaction (design D3); verify with a test that both writes happen and that a second attempt leaves two rows
- [x] 2.2 Update `fetch::fetch_and_store` to pass the `FetchError.status` alongside the message and the `new_entries` count to `record_refresh_attempt`; verify with tests that a successful fetch records `ok = 1` with the added count (and 0 when nothing is new), a failing fetch records `ok = 0` with 0 added, its status and reason, and a pre-response failure records no status
- [x] 2.3 Verify with a test that `reader::add_feed` records no attempt (the first `refresh_feed` on the new subscription records the first one)

## 3. Pruning and ownership

- [x] 3.1 Extend `prune_with_retention` with the 30-day cutoff and the per-feed 50-row cap (design D5); verify with tests that a 31-day-old row is removed, that 60 recent rows of one feed shrink to its 50 newest, and that another feed's rows are untouched
- [x] 3.2 Verify with a test that `db::remove_feed` deletes that feed's `refresh_log` rows and leaves every other feed's rows in place

## 4. Remove `feeds.last_error`

- [x] 4.1 Remove the field from `db.rs` (`FEED_COLUMNS`, `FeedDto`, any remaining writer) and update the `db.rs` tests that assert or seed it; verify `cargo test` in `src-tauri` passes
- [x] 4.2 Update the Rust tests that read `last_error` — `reader.rs` (the unknown-source test asserts the `refresh_log` row instead) and the `sources/gold.rs` call site — and verify `cargo test` passes
- [x] 4.3 Remove `Feed.last_error` from `api.ts`, the `.error-dot` markup and CSS from `Sidebar.vue`, and the "Last error" row from `FeedEditDialog.vue`; verify `npm run check` passes after updating the fixtures (`fakeBackend.ts` and the spec files that carry `last_error: null`) and that no `last_error` reference remains under `src/`

## 5. Reading the log

- [x] 5.1 Add the `RefreshLogDto` type and `db::list_refresh_log(feed_id, failures_only, before_id, limit)` joining `feeds` for the current title, newest first, keyset-paged on `(attempted_at, id)` with a clamped limit (design D7); verify with tests covering ordering, paging past a full page, the failures-only filter, and the per-feed filter
- [x] 5.2 Register the `list_refresh_log` Tauri command in `lib.rs` and its typed wrapper in `api.ts`; verify the command round-trips through the `mockIPC`-style test or a Rust test asserting the serialized shape (`id`, `feed_title`, `attempted_at`, `ok`, `new_entries`, `http_status`, `error`)
- [x] 5.3 Add a test that the sync export/import path neither reads nor writes `refresh_log` (design: device-local), verifying that exporting after recording attempts yields the same document as before and that importing changes no log rows

## 6. Sidebar entry and dialog

- [x] 6.1 Add the `Refresh log` button beside Settings in `Sidebar.vue` emitting `openRefreshLog`, wire it in `App.vue`, and verify with a Vitest test that activating it opens the dialog and that no error dot is rendered for a feed whose latest attempt failed
- [x] 6.2 Create `RefreshLogDialog.vue` following `SettingsDialog.vue`'s overlay pattern (design D8): rows newest first with feed title, relative time with the exact timestamp in `title`, and outcome (`+N` or failed with status and reason), the failures-only switch (off on every open), load-more, and the empty state; verify with Vitest tests for each scenario in the "lists attempts newest first", "narrowed to failures", and "opened from the sidebar" requirements
- [x] 6.3 Verify the dialog closes on Escape and overlay click and leaves the selection and list unchanged, with a Vitest test

## 7. Full verification

- [x] 7.1 Run `npm run check`, `npm test`, and `cd src-tauri && cargo test`, and verify all pass
- [x] 7.2 Run `openspec validate refresh-log --strict` and verify it passes
