## Why

Feeds have no visual identity in the reader: the sidebar, the entry list, and the reading pane all show feeds as plain text, so a reader with many subscriptions has to distinguish them by title alone. Adding a feed icon makes each subscription scannable at a glance and brings the reader in line with every other feed reader. The icon is a single URL attribute on the feed, discovered automatically at first fetch and freely overrideable by the user afterwards; because it is a URL it rides in the existing sync document like `custom_title`, so two installations converge on the same icon without either side shipping binary image data.

## What Changes

- `feeds` table gains two columns: `icon_url TEXT` (the feed's icon URL, NULL when none is known) and `icon_ctr INTEGER NOT NULL DEFAULT 0` (0 = automatically discovered, >0 = user-set).
- Feed refresh stores the discovered icon URL into `icon_url` only when the field is still NULL and `icon_ctr == 0`, so an automatic discovery never displaces a user's choice.
- A new command (`set_feed_icon`) lets the user set or clear `icon_url` from the feed edit dialog; saving bumps `icon_ctr` to a fresh counter so the value is treated as user-owned.
- Sync document's `FeedRecord` gains `icon_url` and `icon_ctr` (mirroring `custom_title` / `custom_title_ctr`), so a user-set icon URL travels between installations; automatic discoveries are not exported and are re-derived locally.
- UI shows the feed icon in three places: the sidebar feed rows, the entry-list feed label row, and the reading pane's feed meta line. Each resolves `icon_url` → guess `<site_url>/favicon.ico` → letter avatar generated from the feed title; a failed load falls straight to the letter avatar.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `rss-reader`: feed refresh now persists the discovered icon URL onto the feed, but never overwrites a user-set icon.
- `webdav-sync`: the shared document's `FeedRecord` carries `icon_url` and `icon_ctr`, so a user-set icon URL syncs between installations while automatic discoveries stay local.

## Impact

- `src-tauri/src/db.rs`: two column migrations, `FeedDto.icon_url`, `set_feed_icon` write path.
- `src-tauri/src/fetch.rs`: `ParsedFeed.icon_url`, conditional write at ingest.
- `src-tauri/src/sync.rs`: `FeedRecord` gains two fields; export/import/apply handle them like `custom_title`.
- `src-tauri/src/lib.rs`: `set_feed_icon` command.
- `src/api.ts`: `Feed.icon_url`, `setFeedIcon`.
- `src/components/Sidebar.vue`, `src/components/EntryList.vue`, `src/components/ReadingPane.vue`: render `FeedIcon` (new shared component) in each feed slot.
- `openspec/specs/rss-reader/spec.md`, `openspec/specs/webdav-sync/spec.md`: delta spec files.
