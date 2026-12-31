## Context

See `proposal.md` — Why. Current state that shapes the approach:

- Every refresh path funnels through one backend call: `refresh_feed(feed_id)` → `reader::refresh_feed` → `fetch::fetch_and_store` (`src-tauri/src/fetch.rs:545-567`). `fetch_and_store` already holds the three facts an attempt record needs: the `new_entries` count on success, the `FetchError` (`message` + `status`) on failure, and it is already the one place that stamps the attempt time (`Utc::now().to_rfc3339()`) and writes the outcome with `db::set_feed_fetch_result`. The frontend runner (`src/lib/refresh.ts`) needs no change to record.
- The local database already holds every device-local surface: `init_schema` applies `SCHEMA`, a tolerant `COLUMN_MIGRATIONS` loop, `SYNC_TABLES`, and `prune_with_retention` (called on startup from `src-tauri/src/lib.rs:626` and by the `prune_now` command). `db::open` and `db::open_memory` both set `PRAGMA foreign_keys = ON`.
- `feeds.last_error` is device-local: `sync.rs` neither reads nor writes it, nor `last_fetched_at`. A new local table is therefore invisible to the sync document with no version change.
- Its only readers are `Sidebar.vue` (the `.error-dot` with `title`), `FeedEditDialog.vue` (a "Last error" line), and tests.

## Goals / Non-Goals

**Goals:**

- Record every attempt from the single existing write site, with no new IPC for recording.
- One place to read attempts (the sidebar-opened modal), with keyset paging that matches the entry list's pattern.
- Remove `feeds.last_error` and its two surfaces cleanly, including the migration for existing databases.

**Non-Goals:**

- Trigger attribution (scheduled / manual / forced / single). `RefreshRunner.start(targets)` and `refresh_feed(feed_id)` carry no trigger today, and threading one through six call sites and the command signature buys nothing for diagnosis.
- Recording the subscription's title or URL in the log row (rows die with the feed, so there is nothing to keep them readable for).
- A "clear log" control.
- Recording the first fetch performed while adding a subscription (`reader::finish_add` stores directly and never calls `fetch_and_store`; its failures are already reported in the dialog).
- A failure badge anywhere, or any change to how a run reports while it is in flight.

## Decisions

**D1 — SQLite table, not a log file.** The reader-visible question ("which feeds failed, when, why, how much did the successes add") is a query; the app's every visible surface is already SQLite; a rolling file would still need an in-app viewer, i.e. this dialog, plus path/rotation/parsing/platform work on Android. Alternatives: a file log (rejected above), an in-memory run record (lost on restart, cannot answer "did the overnight check run").

**D2 — One row per attempt, in `refresh_log`:**

```sql
CREATE TABLE IF NOT EXISTS refresh_log (
  id INTEGER PRIMARY KEY,
  feed_id INTEGER NOT NULL REFERENCES feeds(id) ON DELETE CASCADE,
  attempted_at TEXT NOT NULL,
  ok INTEGER NOT NULL,
  new_entries INTEGER NOT NULL DEFAULT 0,
  http_status INTEGER,
  error TEXT
);
CREATE INDEX IF NOT EXISTS idx_refresh_log_time ON refresh_log(attempted_at DESC, id DESC);
CREATE INDEX IF NOT EXISTS idx_refresh_log_feed ON refresh_log(feed_id, attempted_at DESC, id DESC);
```

`attempted_at` uses the same `Utc::now().to_rfc3339()` format as the existing `last_fetched_at`, so string comparison and `formatRelativeTime` both work unchanged. `new_entries` is 0 on failure; `error` and `http_status` are NULL on success. Rows carry no title/url: the display joins `feeds` for the title (so a renamed feed's history reads with its current name — acceptable, and the alternative snapshot would only matter if rows outlived the feed, which D6 forbids).

**D3 — Write through one DB function replacing `set_feed_fetch_result`.** `db::record_refresh_attempt(conn, feed_id, attempted_at, new_entries, status, error)` runs `UPDATE feeds SET last_fetched_at = ?1 WHERE id = ?2` and the `INSERT INTO refresh_log` in one transaction, so the interval gate and the log can never disagree about whether an attempt happened. `fetch_and_store` passes `FetchError.status` alongside the message (today it throws the status away when writing `last_error`). Alternative: recording in the frontend on `onFeedResult` — rejected: it would lose attempts from any future backend caller and split one outcome across two stores.

**D4 — `feeds.last_error` is dropped, not merely retired.** The base `SCHEMA` drops the column, and a dedicated `RETIRED_COLUMNS` list in `init_schema` runs `ALTER TABLE feeds DROP COLUMN last_error`, ignoring the "no such column" error on fresh databases (the existing `COLUMN_MIGRATIONS` loop only tolerates "duplicate column name", so it is not reused). Bundled SQLite 3.46 supports `DROP COLUMN`; `feeds` has no index, trigger, or view over it and holds tens to hundreds of rows, so the rewrite is trivial. Alternative: keep the column and stop reading it — rejected because a stale, device-local column that nothing maintains is exactly the kind of thing a later change trusts by mistake. Existing databases lose their current last-error string; that is the point of the change (there was never any history to migrate).

**D5 — Pruning is `prune_refresh_log`, called from both cleanup paths.** Two statements: `DELETE FROM refresh_log WHERE attempted_at < <cutoff>` (cutoff = now − 30 days, formatted like stored timestamps) and a per-feed cap deleting rows whose `ROW_NUMBER() OVER (PARTITION BY feed_id ORDER BY attempted_at DESC, id DESC) > 50` (bundled SQLite 3.46 has window functions). Learnt while wiring it: the startup cleanup (`db::prune_with_retention`) and the scheduler tick (`prune_now` in `lib.rs`) are *different* paths — the tick loops `prune_next_batch` only and never calls `prune_with_retention` — so the log prune is its own function called from both, and the log's limits apply even when entry retention is set to "Never". No new timer. Alternative: cap by total row count only — rejected, one noisy feed could starve the rest.

**D6 — Deleting a feed cascades.** `ON DELETE CASCADE` does it in the existing `DELETE FROM feeds WHERE id = ?1`; both connection openers already enable foreign keys. No code change in `db::remove_feed`.

**D7 — Read through one paged command.** `list_refresh_log(feed_id: Option<i64>, failures_only: bool, before_id: Option<i64>, limit: u32)` returns rows newest first joined with the feed title, using keyset paging on `(attempted_at DESC, id DESC)` — the same shape as the entry list, so a row arriving mid-read cannot shift a page. A per-feed variant is available for free (`feed_id` + `idx_refresh_log_feed`) even though the dialog only asks for the whole log today. No clear command (non-goal). `limit` is clamped server-side so a bad caller cannot pull the table.

**D8 — Sidebar entry + modal dialog.** `Sidebar.vue` gains a second button stacked under the existing `.settings-btn` (`Refresh log`, same styling, emitting `openRefreshLog`); `App.vue` mounts a new `RefreshLogDialog.vue` that follows `SettingsDialog.vue`'s pattern (Teleport overlay, plain buttons, closed by Escape/overlay, fresh state on each open — so the failures-only switch is always off and no tab memory is needed). The dialog joins the back-stack's `dialog` layer alongside Settings and the feed editor. Rows render `formatRelativeTime` with `fullTimestamp` in `title`, matching the entry list. `SettingsDialog`'s five tabs are untouched. Alternative: a `Selection` kind showing the log in the main pane — rejected: it would touch every selection-scoped rule (counts, batch mark, search, sync refresh) for a read-only list.

**D9 — Sweep of the removed field.** `db.rs` (`FEED_COLUMNS`, `FeedDto`), `api.ts` (`Feed.last_error`), `Sidebar.vue` (`.error-dot` + its CSS), `FeedEditDialog.vue` (the "Last error" row), the Rust tests that assert or seed `last_error` (`db.rs`, `reader.rs` — the unknown-source test switches to asserting the `refresh_log` row — and the `sources/gold.rs` test call site), and the frontend fixtures that carry `last_error: null`.

## Risks / Trade-offs

- [Readers who used the sidebar dot lose the at-a-glance signal] → This is the deliberate trade the spec's "no dot, badge, notice, or notification" rule makes; the sidebar entry is one click away, and the log adds history and added-counts the dot never had.
- [Dropping a column rewrites the `feeds` table on upgrade] → `feeds` is small (one row per subscription) and the drop runs once, guarded by "no such column" tolerance on every later open.
- [Log rows grow with feed count × interval] → 30-day cutoff plus 50-per-feed cap bounds it; both run on the existing cleanup tick. A library of 200 hourly feeds is at most 10 000 rows.
- [Cascade depends on `PRAGMA foreign_keys = ON`] → Both `db::open` and `db::open_memory` already set it, and `db::remove_feed` runs on the shared connection opened by `db::open`; the delete test covers it.
- [The build gets larger by one table and one dialog, and the sync doc stays untouched] → No sync-document change is needed; a test asserts exporting/syncing neither reads nor writes `refresh_log`.

## Migration Plan

No user action and no data migration: `init_schema` creates the table, drops the retired column on the next open, and the log starts empty. There is nothing to roll back to — the dropped error strings were single overwritten values. Ship in one change; the frontend and backend must move together only in the sense that old `Feed.last_error` readers are removed in the same commit (no compatibility shim, since both sides ship in one binary).

## Open Questions

None.
