## 1. Storage, sync, and ingest

- [x] 1.1 Add `is_paused`/`is_paused_ctr` and
      `max_entries_per_fetch`/`max_entries_per_fetch_ctr` to `feeds` via
      `COLUMN_MIGRATIONS`, expose them on `FeedDto`/`get_feed`/`list_feeds`,
      and add `set_feed_paused`, `set_feed_max_entries`, `feed_max_entries`
      with defaults and counter tests in `db.rs`.
- [x] 1.2 Apply the per-fetch cap in `fetch::store_feed` by taking only the
      first N parsed entries, with Rust tests covering trim, refetch, widening,
      clearing, and not deleting stored rows.
- [x] 1.3 Carry both fields through `sync::FeedRecord`, `project`, `merge`,
      `apply`, and `highest_counter`, with tests for round-trip, older-document
      defaults, and merge-by-counter.
- [x] 1.4 Register `set_feed_paused` and `set_feed_max_entries` commands in
      `lib.rs` and mirror the fields and calls in `src/api.ts`.

## 2. Frontend behavior and UI

- [x] 2.1 Exclude paused feeds from every target list in `src/App.vue`
      (`targetsFor` scopes and `retryFailedFeeds`), verifying with jsdom tests
      for bulk, folder, force, single-feed, and scheduled refresh.
- [x] 2.2 Add the pause switch and max-entries input to `FeedEditDialog.vue`
      with validation and only-on-change saves; show the paused next-fetch
      state, verified by dialog tests.
- [x] 2.3 Add the pause/resume menu item, disabled refresh items while paused,
      and paused indicator to `Sidebar.vue`, with jsdom tests.
- [x] 2.4 Add `set_feed_paused` / `set_feed_max_entries` handling to
      `FakeBackend` and update feed fixtures for the new fields.

## 3. Verification and specs

- [x] 3.1 Run `npm run check`, `npm test`, and `cargo test`.
- [x] 3.2 Update `feed-refresh`, `rss-reader`, and `sync-document` specs.
