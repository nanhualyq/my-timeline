# Tasks: starred-waiting-placeholders

## 1. Schema and backfill

- [x] 1.1 Add nullable `title` and `link` columns to `sync_marks` through the existing `COLUMN_MIGRATIONS` pattern, and verify with a test that `init_schema` on an already-migrated database is a no-op (re-run tolerates the duplicate column).
- [x] 1.2 Backfill existing star marks from local entries (`UPDATE sync_marks SET title = … , link = … FROM entries … WHERE star = 1`), and verify with a test that a star marked before the upgrade exports with a headline and link afterwards.

## 2. Recording and export

- [x] 2.1 Extend `entry_mark_key` / `record_star_mark` so starring writes the entry's headline and link into `sync_marks`, and verify with a test that `set_starred` persists both columns (unstarring keeps them).
- [x] 2.2 Extend `MarkRow` and export to coalesce the live entry's headline/link over the stored columns (LEFT JOIN), add optional `title`/`link` to `MarkRecord` (serde default, skip-if-none), and verify with tests that: a star exports headline+link, a read-only mark exports neither, and a document written without the fields still parses (older-document scenario).

## 3. Merge

- [x] 3.1 Resolve `title`/`link` in `merge` via `pick_field` with the mark's `star_ctr` (present beats absent; both present resolve by counter with the existing deterministic tie-break), and verify with tests that merge is symmetric for the new fields, keeps a headline present on only one side, and renders byte-identically in either merge order.

## 4. Import materialization

- [x] 4.1 Add a `materialize_waiting_stars` helper that inserts placeholder rows (`content_html = ''`, `published_at` = mark day, `is_starred` = 1, `is_read` = mark read value) for star marks with no matching entry whose feed exists, idempotently (`ON CONFLICT DO NOTHING` / `WHERE NOT EXISTS`), and verify with a unit test that a second run inserts nothing.
- [x] 4.2 Call the helper from import and re-bucket the summary: a materialized star counts in `stars_applied`, read-only waiting marks and stars whose feed is absent stay in `marks_recorded_for_later`; verify with tests for all three cases (spec scenarios "Star imported before its feed is fetched", "Import counts a materialized star as applied", "A star for a feed this library does not have waits").
- [x] 4.3 Run the helper once after schema migration so stars already waiting before the upgrade materialize, and verify with a test that a waiting star mark present before the upgrade yields a listed placeholder on first open.

## 5. Upgrade path when the real entry arrives

- [x] 5.1 Add a regression test that, after a placeholder exists, `upsert_entry` with the real entry replaces headline/link/body and precise `published_at`, keeps `is_starred`, and leaves no duplicate row (spec scenario "The placeholder becomes the real entry").

## 6. Verification

- [x] 6.1 Run `cd src-tauri && cargo test`, `npm test`, and `npm run check`; all pass with no frontend changes expected.
- [x] 6.2 Verify end-to-end on the real app (desktop dev build + CDP, or the Android route in AGENTS.md): import a document starring an entry the local feed has not returned, then confirm the Starred view lists the placeholder with a clickable link, the sidebar count includes it, and a subsequent refresh upgrades the row in place.
