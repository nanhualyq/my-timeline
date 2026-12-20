## 1. Database and fetch layer

- [x] 1.1 Add `icon_url TEXT` and `icon_ctr INTEGER NOT NULL DEFAULT 0` column migrations to `src-tauri/src/db.rs`, idempotent like existing migrations; verify by opening a test DB and confirming both columns exist
- [x] 1.2 Add `icon_url: Option<String>` to `FeedDto` and to the `list_feeds`/`get_feed` SELECT; verify the field round-trips through `list_feeds`
- [x] 1.3 Add `icon_url: Option<String>` to `ParsedFeed` in `src-tauri/src/fetch.rs` and write it at ingest only when `icon_url IS NULL AND icon_ctr = 0`; verify a refresh stores a discovered icon and a second refresh with a different icon does not replace it
- [x] 1.4 Add `set_feed_icon` command in `src-tauri/src/lib.rs` that sets `icon_url` (or NULL to clear) with a fresh `next_counter()`; verify saved value persists and `icon_ctr` increments

## 2. Sync layer

- [x] 2.1 Add `icon_url` (optional) and `icon_ctr` (default 0) to `FeedRecord` in `src-tauri/src/sync.rs` and update the export projection; verify exporting a feed with an icon emits both fields
- [x] 2.2 Update `apply` to insert/update `icon_url`/`icon_ctr` by counter on insert and on conflict; verify merging takes the higher counter, including NULL to clear
- [x] 2.3 Add a round-trip test: export a feed with a user-set icon, import into a fresh DB, verify the icon URL lands and is user-owned (`icon_ctr > 0`)

## 3. Frontend API and types

- [x] 3.1 Add `icon_url: string | null` to the `Feed` interface in `src/api.ts` and add a `setFeedIcon(id, iconUrl)` invoke wrapper; verify `vue-tsc` compiles
- [x] 3.2 Add an "Icon URL" input to `FeedEditDialog.vue` bound to `setFeedIcon` (empty clears to NULL); verify saving writes via invoke and the dialog reflects the stored value

## 4. UI rendering

- [x] 4.1 Create `src/components/FeedIcon.vue` implementing `iconUrl ?? faviconGuess ?? letterAvatar` with `@error` → letter avatar and a fixed width; verify it renders an icon URL, falls back to avatar on a bad URL, and never shifts adjacent text
- [x] 4.2 Render `FeedIcon` in `Sidebar.vue` feed rows before the title; verify the icon appears next to each feed title
- [x] 4.3 Render `FeedIcon` in `EntryList.vue` before `.entry-feed` only when `showFeedLabel`; verify the icon appears in list rows but not in single-feed views
- [x] 4.4 Render `FeedIcon` in `ReadingPane.vue` feed meta line before `feed.title`; verify the icon appears beside the feed name in the reading pane

## 5. Verification

- [x] 5.1 Run `cargo test` and `npm test`; verify no regressions and the new fetch/sync behavior is covered
- [x] 5.2 End-to-end: refresh a feed whose document declares an icon, confirm the icon shows in sidebar, entry list, and reading pane; then set/clear a different icon from the edit dialog and confirm it survives a refresh
