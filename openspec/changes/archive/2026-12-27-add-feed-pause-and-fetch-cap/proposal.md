## Why

Some subscriptions are noise most of the time, and some publish far more items
per fetch than the reader can ever look at. Today every subscription is fetched
on every scope it falls in, and a single fetch stores every entry the feed
offers, so a busy source can flood the library in one refresh. The reader needs a
per-subscription pause switch and a per-fetch entry cap.

## What Changes

- Every feed gains a pause switch, editable in its edit dialog and toggled from
  its sidebar row menu. While paused, the feed takes part in no fetch: the
  automatic schedule, bulk/folder/pull refreshes, force refreshes, per-feed
  refreshes, and retry all leave it out. Its row shows a paused indicator and
  its refresh menu items are not activatable until it is resumed.
- Every feed gains an optional per-fetch entry limit. When set to N, each fetch
  stores only the first N entries of the feed's own list and discards the rest
  before writing. Existing stored entries are never deleted by the limit;
  clearing it returns to no limit.
- Both fields are shared state with their own ordering counters and travel in
  the sync document, merging by the same recorded-order rule as the interval.
  Older documents without them import as "not paused, no limit".

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `feed-refresh`: a paused feed is excluded from every refresh scope.
- `rss-reader`: feed row menu and edit dialog gain the pause switch and entry
  limit; ingest applies the per-fetch cap.
- `sync-document`: pause state and per-fetch entry limit are shared fields.

## Impact

- `src-tauri/src/db.rs`: new feed columns and migrations, DTO fields, setters,
  and read helper for the cap.
- `src-tauri/src/fetch.rs`: `store_feed` slices parsed entries to the feed's cap.
- `src-tauri/src/lib.rs`: `set_feed_paused` and `set_feed_max_entries` commands.
- `src-tauri/src/sync.rs`: pause state and cap in `FeedRecord`, projection,
  merge, and apply.
- `src/api.ts`, `src/App.vue`, `src/components/Sidebar.vue`,
  `src/components/FeedEditDialog.vue`.
- Tests across `src/__tests__` and Rust unit tests.
