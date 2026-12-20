## Context

The `feeds` table already carries `url, title, custom_title, site_url, folder_id, last_fetched_at, last_error, min_interval_minutes` plus per-field `_ctr` counters for the user-set fields. Feed refresh (`src-tauri/src/fetch.rs`) parses with feed-rs and persists via `db::insert_or_update_feed`; the sync document (`src-tauri/src/sync.rs`) exports `FeedRecord` with `url, custom_title, title_ctr, folder, folder_ctr, min_interval_minutes, min_interval_ctr, sync_ctr`. The frontend shows feeds in three places: `Sidebar.vue` (feed rows), `EntryList.vue` (`.entry-feed` label), and `ReadingPane.vue` (feed meta line). See `proposal.md` for motivation — not restated here.

## Goals / Non-Goals

**Goals:**
- Every feed gets an icon slot in the sidebar, the entry-list feed label, and the reading-pane meta line.
- Icon is discovered automatically at first fetch and stored as a single URL; discovery never displaces a user's choice.
- The user can set or clear a feed's icon URL from the feed edit dialog; the value is then user-owned.
- A user-set icon URL syncs between installations through the existing WebDAV document, mirroring `custom_title`.
- Feeds without an icon degrade to a letter avatar; a failed image load degrades to the same avatar without an error indicator on the feed.

**Non-Goals:**
- No binary image upload or storage: only a URL is saved, consistent with "只要一个属性保存".
- No full HTML scan for `<link rel="icon">`: discovery uses feed-rs's declared `icon`/`logo` plus an optional `<site_url>/favicon.ico` guess in the frontend; a deeper discovery pass is a later change.
- No per-feed icon settings screen outside the edit dialog; no icon search or picker.
- Icon does not participate in entry-level sync or read/star marks.

## Decisions

### One attribute plus one counter

Store `feeds.icon_url TEXT` and `feeds.icon_ctr INTEGER NOT NULL DEFAULT 0`, and mirror both in `sync.FeedRecord` as `icon_url` (optional) and `icon_ctr` (default 0). `icon_ctr == 0` means "automatic"; `> 0` means "user-set". This is the same shape as `custom_title`/`custom_title_ctr`, so sync merge (higher counter wins, including NULL to clear) is already proven in this codebase.

### Discovery writes only into an empty slot

During refresh, the parsed feed's icon URL is stored only when `feeds.icon_url IS NULL AND icon_ctr = 0`. Once a value exists (auto or user), later refreshes never touch it. A user save always bumps `icon_ctr` to a fresh counter, after which no automatic discovery can overwrite — including after the user clears to NULL (a cleared, user-owned slot stays cleared until the user sets it again).

### Frontend resolution chain

`<img :src="iconUrl ?? faviconGuess ?? letterAvatar">` where `faviconGuess` is `new URL("/favicon.ico", siteUrl)` and the letter avatar is generated from the feed title with a color hashed from the feed URL. A load failure (`@error`) falls to the letter avatar immediately. The guess is not written to the database, so a 404 does not pollute stored state.

### Shared FeedIcon component

One component (`src/components/FeedIcon.vue`) takes `iconUrl`, `siteUrl`, `title`, `feedUrl`, and an optional `size`, implements the resolution chain and avatar, and is used in `Sidebar.vue`, `EntryList.vue`, and `ReadingPane.vue`. Rows reserve a fixed icon width so text never shifts when an icon loads late or fails.

### Where the user edits it

A new `set_feed_icon` command (signature like `setFeedTitle`) is invoked from `FeedEditDialog` via a new "Icon URL" input: empty clears to NULL, a value is stored as given. No file picker — the user pastes a URL, keeping this change to a single attribute.

## Risks / Trade-offs

[Relative icon URLs] → `feed-rs` may return `/logo.png`; resolve against the feed's site address (`rowdetail.resolve_url`) before storing, so the stored URL is always absolute and directly loadable.

[Cleartext icon URLs on Android release] → release builds block plain HTTP; an `http://` icon fails to load and falls to the avatar. Acceptable — discovery can be upgraded to HTTPS later without changing the schema.

[Favicon guess 404s] → the `/favicon.ico` guess is frontend-only and never stored; a miss is silent and falls to the avatar.

[First-discovered icon sticks] → if a site changes its icon, the reader keeps the first one until the user overrides. Acceptable: matches "discovery never displaces a user's choice" extended to automatic values, and avoids thrashing on every refresh.

[Two installations discover different icons] → automatic discoveries are not exported, so each installation shows its own discovery until one user sets an explicit URL that then syncs. This is intentional: icon is decorative, not identity.

[Layout shift] → fixed-width icon slot in all three placements prevents text reflow on load/failure.

## Migration Plan

- Add the two column migrations to `db.rs` (`ALTER TABLE feeds ADD COLUMN icon_url TEXT`, `ALTER TABLE feeds ADD COLUMN icon_ctr INTEGER NOT NULL DEFAULT 0`), idempotent like existing migrations; no backfill — existing feeds start NULL/0 and discover on next refresh.
- Export/import in `sync.rs` gains the two fields with the same optional/default pattern as `custom_title`; old documents without the fields load fine (`skip_serializing_if` on `icon_url`, default 0 on `icon_ctr`), so no document-version bump is needed.
- Rollback: drop the new UI rendering and the `set_feed_icon` command; the columns and sync fields are additive and harmless to leave in place.

## Open Questions

None. All decisions are captured; implementation can proceed from this design and the specs.
