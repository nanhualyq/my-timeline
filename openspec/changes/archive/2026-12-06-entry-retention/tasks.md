# Tasks: entry-retention

## 1. Retention setting (backend)

- [x] 1.1 Add retention setting load/save in `src-tauri/src/db.rs`: one `app_meta` JSON key, an enum with exactly `90 days` / `1 year` / `never`, default `1 year` when absent, unknown fields ignored — verify with `cargo test` round-trip and default tests (mirroring `refresh_settings`).
- [x] 1.2 Expose `load_retention` / `save_retention` Tauri commands in `src-tauri/src/lib.rs` (registered in `invoke_handler`) and matching `src/api.ts` wrappers — verify with `cargo build` and `npm run check`.

## 2. Age rule and write-side floor

- [x] 2.1 Implement the shared age predicate in `src-tauri/src/db.rs`: `coalesce(published_at, created_at)`, with `published_at < 2000-01-01` treated as absent — verify with `cargo test` covering NULL published, epoch published, and recent rows.
- [x] 2.2 Apply the floor in the store path (`store_feed` in `src-tauri/src/fetch.rs`): entries older than the window are not stored and `new_entries` counts only stored rows — verify with a `cargo test` fixture feed mixing in-window and over-age items (only in-window stored) and an archive-churn test: prune, refresh, row does not return.

## 3. Periodic prune

- [x] 3.1 Implement `prune_entries` in `src-tauri/src/db.rs`: batched deletes (bounded id batch per transaction, repeat until empty), `is_starred = 1` always excluded — verify with `cargo test`: over-age starred and unstarred rows, only unstarred removed; a library larger than one batch is emptied only after repeated calls (eventual completeness).
- [x] 3.2 Honor the `never` choice: zero rows deleted — verify with a `cargo test`.
- [x] 3.3 Verify the age expression is identical on both sides: a test asserting the floor and the prune agree for NULL/epoch/recent dates (the divergence would re-create the churn loop) — verify with `cargo test`.

## 4. Hooks

- [x] 4.1 Run the prune once at application startup from `src-tauri/src/lib.rs` setup, reading the saved setting — verify with a `cargo test` against a fixture database (startup path removes over-age rows) and a manual dev run.
- [x] 4.2 Run the prune from the frontend's existing refresh scheduler tick via a `prune` invoke — verify with a `vitest` (mockIPC) test asserting the tick invokes it, and that it does not run when the setting is `never`.
- [x] 4.3 Confirm a narrowed window applies to the next cleanup without a restart (no cached window in either process) — verify with a `vitest`/`cargo test` pair: change setting, next tick prunes to the new window.

## 5. Settings UI

- [x] 5.1 Add the retention section to `src/components/SettingsDialog.vue`: three choices, current choice shown (default `1 year` before any save), the starred-exemption statement, selection persists immediately — verify with new `vitest` settings tests (`npm test`) covering default display, choosing 90 days, and choosing Never.
- [x] 5.2 Confirm an entry pruned while open in the reading pane resolves gracefully (`getEntry` → null path) — verify with a `vitest` covering the missing-entry path; add the test only if the existing feed-removal coverage does not already prove it.

## 6. Integration verification

- [x] 6.1 Full local suite green: `npm run check`, `npm test`, `cd src-tauri && cargo test`.
- [x] 6.2 Real-app check over CDP (per AGENTS.md): on the dev library, set `90 days`, restart the app, observe over-age non-starred entries gone from the list and counts while a starred over-age entry remains; then set `Never` and observe no further removal.
