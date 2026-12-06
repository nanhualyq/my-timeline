# Proposal: entry-retention

## Why

The `entries` table grows without bound: every fetched entry keeps its full sanitized body forever, and nothing ever deletes a row except removing its feed. Measured on the production library after ~10 days of use: 2171 entries in an 8.1 MB file, growing ~0.8 MB/day (~200 entries/day, ~290 MB/year at the current rate), with 72% of the file inside `entries`. Nothing shrinks the file either (no VACUUM, no auto_vacuum), so a long-lived installation — especially on Android — keeps climbing toward its disk limit. The library needs a retention policy that turns unbounded growth into a predictable steady state before the question is "why is my disk full" rather than "how do we bound this".

## What Changes

- Add an age-based retention window for stored entries. The default keeps **1 year** of entries; the reader can choose **90 days**, **1 year**, or **never** (retention off).
- Entries older than the window are deleted, **regardless of read state** (unread is not exempt), and **starred entries are never deleted** — a star is permanent by design, and the sync ledger would re-materialize a deleted starred entry as an empty placeholder anyway.
- An entry's age is `coalesce(published_at, created_at)` — the same expression the list's keyset ordering already uses. A `published_at` earlier than 2000-01-01 is treated as absent (a feed shipping epoch-era dates must not have every entry refused or instantly pruned).
- The window is enforced on both sides:
  - **Write-side floor**: the store path refuses entries older than the window, so archive-shaped feeds whose payload still carries old items cannot churn rows back in after a prune (the same "left out at write time rather than pruned later" pattern `record_read_mark` already uses).
  - **Periodic prune**: existing over-age entries are deleted in batches at application startup and on the refresh scheduler's tick, never as one multi-thousand-row transaction on the shared connection.
- The settings dialog gains a retention control beside the automatic-updating control.
- No VACUUM in this change: freed pages are reused by later writes, so the file stops growing at its high-water mark. Reclaiming disk is deliberately out of scope.

## Capabilities

### New Capabilities

- `entry-retention`: how long stored entries are kept, which entries are exempt (starred), how age is computed, how the window is enforced at write time and periodically, and what happens to a library that outlives the window.

### Modified Capabilities

- `settings`: the settings dialog hosts the retention control (new requirement alongside the automatic-updating control).

## Impact

- **Code**: `src-tauri/src/db.rs` (prune function, age expression, retention setting in `app_meta`), `src-tauri/src/fetch.rs` (write-side floor in `store_feed`/`upsert_entry` path), `src-tauri/src/lib.rs` (startup hook) and the frontend refresh tick (`src/App.vue`) or a follow-up refresh hook, `src/components/SettingsDialog.vue`, `src/api.ts`.
- **Existing libraries**: the first run after upgrade prunes against the default window — on the measured production library that is 55 rows (2.5%, feed backfill older than a year). Counts, badges, and the list follow automatically (they read the same table).
- **Sync**: no sync-document change. Entries are not part of the sync document; marks for pruned entries remain valid ledger rows and are already tolerated without their entry. Starred marks keep their entries alive by re-materializing placeholders, which the starred-exemption rule respects.
- **UI**: an entry open in the reading pane when it is pruned resolves to `null` on its next `getEntry` — `App.vue` is already null-tolerant on `selectedEntry`.
- **Non-goals**: VACUUM/incremental vacuum, per-feed caps, size-budget triggers, stripping bodies while keeping rows.
