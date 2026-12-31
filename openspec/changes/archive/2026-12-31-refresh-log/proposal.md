## Why

A refresh that fails leaves almost no trace today: the only record is one string on the feed row (`feeds.last_error`), it is overwritten by the next attempt, cleared by the next success, and the only way to read it is a hover-only dot in the sidebar (invisible on touch) or a line inside the subscription's edit dialog. The reader cannot tell which feeds failed overnight, when an attempt happened, what the server answered, or whether a feed that looks quiet has stopped fetching altogether. `feed-refresh` already states that failures are recorded by the run and that surfacing them belongs to a separate refresh-log capability; this change is that capability.

## What Changes

- Record every fetch attempt — success and failure alike — in a new device-local `refresh_log` table: when it was attempted, which feed, whether it worked, how many entries it added, the HTTP status when the server answered, and the failure reason.
- Show the log from a plain entry in the sidebar, opening a modal dialog: attempts newest first, with a "failures only" filter and incremental paging.
- **BREAKING** (internal data model): remove `feeds.last_error` and the sidebar error dot that was its only always-visible surface. The current failure reason is no longer stored on the feed row; the log holds it. `feed-refresh`'s requirement that failures surface nowhere is rewritten to point at the sidebar entry.
- Prune the log on the existing cleanup tick: keep 30 days, and at most the latest 50 attempts per feed.
- A feed's log rows are removed with the feed.

## Capabilities

### New Capabilities

- `refresh-log`: what each fetch attempt records, how the log is opened and read from the sidebar, how it is pruned, how its rows follow the feed they belong to, and the guarantee that the log never enters the sync document.

### Modified Capabilities

- `feed-refresh`: the requirement that failures are recorded and surface nowhere in the interface changes — the attempt record now lands in the refresh log and the log is reachable from the sidebar, while a refresh run itself stays silent (no notice, no badge, no notification, no progress).

## Impact

- Rust: `db.rs` (new table, migration dropping `feeds.last_error`, record/prune/read functions, `FeedDto` loses `last_error`), `fetch.rs` (`fetch_and_store` writes the attempt), `reader.rs` (single-feed and unknown-source tests), `sources/*` (test call sites), a new read command in `lib.rs`.
- Frontend: `api.ts` (`Feed.last_error` removed, log command types), `Sidebar.vue` (error dot removed, log entry added), a new `RefreshLogDialog.vue`, `App.vue` wiring, `FeedEditDialog.vue` ("Last error" row removed), test fixtures across `src/__tests__/`.
- Storage: new `refresh_log` table in the local database; device-local only, never exported in the sync document, so no sync-document version change.
- No new dependencies.
