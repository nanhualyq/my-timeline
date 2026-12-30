## Context

See `proposal.md` — Why, and the delta specs for the required behavior. The current implementation this design replaces:

- `src/lib/refresh.ts` owns the single-flight runner. Each feed finishes inside `Run.record()`, but the runner only reports through `onProgress` (a snapshot with a growing `results` array) and `onDone` (a `RefreshSummary`), and it keeps `cancel()`/`skipped`/`nextDueAt` for the panel's stop button, summary, and nothing-due report.
- `src/App.vue` drives the panel from that progress/summary state (`refreshProgress`, `refreshSummary`, `panelOpen`, `panelTimer`, `summaryTimer`, `closePanel`, `reportNothingDue`, `retryFailedFeeds`, `stopRefresh`, `scopeSkips`, `runManualTouched`), derives `busy` from `refreshRunning`, and reloads the list only when `onDone` fires — `reload()` when a reader trigger joined the run, `refreshAfterAutomaticRun()` otherwise. `reload()` at the top of the list re-queries the newest window (`fetchWindow`), which re-applies the unread filter and can drop rows the reader has read since loading.
- The list already has the right primitive for non-destructive arrivals: `newerPending` plus `loadNewerRows()` (`src/App.vue`). It pages from the newest row down to the first row the list already holds using the current view/scope query, prepends everything it found in one insertion, keeps the cursor by object identity (`trackCursor`), and never removes or reorders a loaded row. Today it is only armed by `fetchWindowAnchored` and flushed by the list's `at-top` event.
- `src/components/EntryList.vue` renders the narrow bottom bar: nav toggle, unread filter toggle (`filterLabel`), Starred toggle, search, refresh (wide only), batch-mark (`renderedUnread`), sync. On the wide layout `src/components/Sidebar.vue` badges each scope's unread count; on narrow, the same numbers only appear when the drawer is open. `selectionUnread` in `App.vue` already computes the current selection's unread total (and `null` for Starred and search).
- `src-tauri/src/reader.rs::refresh_feed` already returns `FeedRefresh { new_entries, error, http_status }` per feed, so no backend change is needed.

## Goals / Non-Goals

**Goals:**

- Make each feed's completion an immediately usable event: counts follow every arrival, and the first feed that added anything makes its entries readable without waiting for the rest.
- Guarantee that no refresh trigger ever re-queries or replaces the loaded rows; rows enter only by merging above the loaded window.
- Remove the refresh panel and every control/state that existed only for it, including the `busy` disabling of unrelated controls.
- Put the current scope's total unread count on the narrow list's unread filter control without changing the one-line control bar's fit.

**Non-Goals:**

- Refresh logging/observability (failures, per-feed outcomes, added counts over time) — deliberately a separate later change; for now failures are only recorded by the run (and `last_fetched_at`/error state in the library) and surfaced nowhere in the UI.
- Changing the schedule, interval gating, force refresh, pause switch, single-flight, host pacing, or de-duplication rules.
- Any Rust, schema, or IPC change.
- Moving counts around on the wide layout; the sidebar stays the figure there.

## Decisions

### 1. The runner emits per-feed results; the app owns all presentation

Replace `onStart`/`onProgress`/`onDone` and the `RefreshProgress`/`RefreshSummary`/`RefreshPanelState` types with:

- `onRunStart?: () => void` — a fresh run was created (first `start()` after the previous settled). The app uses it to reset its per-run `listMerged` flag and clear any per-run bookkeeping.
- `onFeedResult?: (result: FeedResult) => void` — called as each feed finishes (success or failure), replacing `Run.record()`'s snapshot report.
- `onSettled?: () => void` — the run drained; used only to clear app-side "run in flight" guards (`dueCheckRunning`, pull acknowledgement if still pending).

`cancel()`, the `stopped` flag, and `skipped`/`nextDueAt` leave `RefreshDeps`/`RefreshSummary`; the host-group queues, concurrency bound, per-host gap, and `covered` de-duplication set stay exactly as they are.

*Alternative considered:* keep `onDone`/summary and simply not render it. Rejected: the accumulated `results` array exists only for the panel, and the incremental UI needs a per-feed signal anyway; per-feed reporting gives the merge trigger with less state.

### 2. Arrival handling: counts always, rows once, then only on request

Add `handleFeedResult(result: FeedResult)` in `App.vue`, wired to `onFeedResult`. For every result (with or without new entries, success or failure):

1. **Counts, coalesced.** Schedule a trailing refresh (~200 ms, single-flight with at most one queued repeat) that calls the existing `refreshCounts()` (`listFeeds` + `listFolders` + `entryCounts`) and re-reads `total = countEntries(activeView(), scopeOf(selection))`. This is required even for zero-new results: `refreshCounts()` is what updates `feeds[].last_fetched_at`, and `targetsFor()` reads that snapshot to gate the next trigger. Without it, a second manual refresh in the same session would treat feeds as still due. Coalescing keeps a twenty-feed run to a handful of IPC round trips instead of three per feed.

2. **Row arrival** only when `result.ok && result.newEntries > 0`:
   - Set `newerPending = true`.
   - If `entries.value.length === 0`, call `loadFirstBatch()` (the existing "an empty list gains its first entries" behavior; the reader is not reading anything).
   - Else, if this run has not merged rows yet (`listMerged === false`) **and** the list is at its top **and** the reading pane is not showing an entry, call `loadNewerRows()` and set `listMerged = true`. "Reading pane is showing an entry" is `narrow ? readerOpen && selectedEntryId !== null : selectedEntryId !== null` — on the wide layout the pane is always beside the list, so a non-null selection is an open article; on narrow, a list that is on screen with a cursor (the entry was read and closed) is not reading.
   - Otherwise do nothing to rows.

3. **Translations.** Kick the existing single-cycle-guarded `runTranslationCycle()` after a merge or a count refresh that brought new rows, so the entries that just arrived get their Chinese fields like any other load.

`newerPending` is set regardless of whether the feed belongs to the current scope; the merge query (`fetchRows`) already filters by the active view and scope, so a false positive costs at most one extra query the next time the reader is at the top, and no out-of-scope row can enter the list.

*Alternatives considered:* re-querying with the existing `fetchWindow` at the top on each arrival — rejected because it drops rows read since the load from the unread list, re-reads more than arrived, and reintroduces the "list moves while reading" failure. Merging on every arrival while at top — rejected: the accepted policy is that after the first arrival, later feeds' rows wait for the reader's return to the top so a reader who is already working through the newly arrived rows never has the list grow or shift under them.

### 3. Flushing pending rows

`loadNewerRows()` keeps its current contract (bridge down from the newest row to the first held row; prepend in one insertion; `newerPending = false` when bridged). It is flushed from:

- the existing `@at-top` handler on the list (scrolling back to the top),
- `closeReader()` / leaving the reading screen on the narrow layout, when the list is at its top — because `v-show` does not fire a scroll event, so returning to an already-scrolled-to-top list would otherwise never ask,
- an explicit refresh trigger while the reader is at the top of the list and has no entry open: instead of the old `reload()` at the end of the run, set `newerPending` (if pending) and call `loadNewerRows()` right away, after dispatching the run's targets. A refresh while away from the top inserts nothing.

`reload()`/`reloadRows()` remain the full re-read path for navigation, `startOver()`, sync applied, and feed edits/removals — those are the moments the spec says the filter is re-applied and read rows may leave the window. The refresh path no longer calls `reload()` or `refreshAfterAutomaticRun()`, which are deleted along with `runManualTouched`.

### 4. Removing the panel, the `busy` state, and the stop/retry paths

- Delete `src/components/RefreshPanel.vue` and `src/__tests__/refreshPanel.spec.ts`; remove its mount in `App.vue`, `panelState`, `panelOpen`, `refreshProgress`, `refreshSummary`, `panelTimer`, `summaryTimer`, `clearPanelTimers`, `closePanel`, `reportNothingDue`, `scopeSkips`, `retryFailedFeeds`, `stopRefresh`, and the `RefreshPanelState` import. `NOTICE_LINGER_MS` stays — `SyncNotice.vue` uses it.
- Delete `refreshRunning`/`busy` from `App.vue` and the `busy` prop from `EntryList.vue`, `SettingsDialog.vue`, and `Sidebar.vue` (the row-menu triggers of the sidebar were disabled by it too; `SyncControl` never took it). The refresh control loses `:disabled`, `aria-busy`, the spinning glyph, and the "Refreshing…" title; it is always "Refresh all feeds". The batch-mark control and the empty-state action lose their guard, leaving `renderedUnread === 0` alone on the batch mark. Settings, sidebar, and sync controls are simply enabled: the shared SQLite connection already serializes writes, and the sync-applied reload path is guarded by `generation`, so a background arrival cannot corrupt it.
- `refreshCurrentList()` (the pull) no longer waits for the run to settle: after `refreshScope()` returns (or fails to start a run), clear `pullRefreshing` on the existing short bounded `PULL_ACK_MS` timer. The list's own pull hint text/glyph stays; nothing else reports the run.
- Keep the notification wiring in `onSettled`: `notifyRefreshComplete` needs the run's total added entries, so track a `runAdded` counter per fresh run (sum of `result.newEntries`) plus the per-run `addedAny`. On `onSettled`, evaluate the existing `looking` predicate and `refreshNotification` setting and notify with `runAdded` when `> 0`. That preserves the notification requirement without a summary panel.
- A trigger that finds nothing due returns `false` silently; `reportNothingDue` is gone, and `refreshScope`'s `quiet`/`origin` options reduce to plain gating.

### 5. Unread-total badge on the narrow filter control

- Pass `unread-total` to `EntryList.vue` from the existing `selectionUnread` computed (`number | null`): it already yields the library unread count for "All entries", the feed's or folder's count for a selection, and `null` for Starred/search.
- In `EntryList.vue`, when `narrow && unreadTotal !== null && unreadTotal > 0`, render `<span class="filter-badge" aria-hidden="true">{{ unreadTotal }}</span>` inside the unread filter button. The button gets `position: relative`; the badge is absolutely positioned at the top-right corner with a small pill style, so it adds no layout width and cannot wrap the control row at 320 px. The existing `view-toggles button` styles and `:active` feedback are unchanged. The batch-mark control keeps showing `renderedUnread` as it does now.
- Extend `filterLabel` so the control's accessible name and title carry the figure when present, e.g. `Showing unread only (45 unread)` / `Showing all entries (45 unread)`; the badge itself is `aria-hidden` to avoid double announcement.
- The wide header renders no badge (`narrow` gate): the sidebar already carries each scope's count there.

*Alternative considered:* reusing the sidebar's `unread-badge` class inside the button. Its layout (`margin-left: auto`, inline-flex sizing, hover rules tied to `.feed-item`) assumes a sidebar row; a dedicated absolutely-positioned `filter-badge` class is fewer surprises.

### 6. No backend change

`refresh_feed` returns `new_entries` per feed; `list_entries`/`list_window_from` already filter by the active view and scope. Nothing in `src-tauri` changes.

## Risks / Trade-offs

- **A feed finishing during a navigation or sync reload** → every list fetch and merge already reads `generation` and discards stale responses; `startOver()` bumps `generation` and resets `newerPending`, and the next merge starts clean. The coalesced count refresh re-reads the current selection at execution time, not at scheduling time.
- **Many feeds finishing in a burst** → counts are coalesced behind a trailing timer with a single follow-up pass; the merge happens at most once per run automatically, so IPC stays bounded.
- **The first merge shifts rows down under a reader who is merely looking at the top of the list** → this is the accepted trade-off of starting reading on the first arrival; later arrivals never move rows, and the spec restricts the automatic merge to "at top, nothing open". The reader's scroll position stays at the top, so nothing they were viewing is scrolled out of sight; the new rows are what appears above.
- **`busy` no longer blocks settings/sync during a fetch** → SQLite writes serialize on the shared connection mutex, and sync's list reload is generation-guarded. If an overlapping edit and fetch ever race, the fetch result for a removed feed is recorded as a failed feed and discarded, which the runner already tolerates (`refresh_feed` error path).
- **`newerPending` set by an out-of-scope feed** → one wasted merge query next time the reader is at the top; the query filters by scope so no wrong row can appear. Acceptable in exchange for not teaching `App.vue` every scope-membership rule.
- **Deleting the summary removes the only UI surface for failed feeds** (including unknown custom sources) → deliberate; the run still records failures in `result`/library error state, and the follow-up refresh-log change is where they are reported. Called out in the specs and proposal.

## Migration Plan

Single application-level change; no data migration. Remove the panel component and its spec first (so nothing imports the deleted runner types), update the runner and its unit tests, then `App.vue`, then the list/settings/sync props and the badge. Rollback is a plain revert — no persisted state is added or removed.

Verify with `npm run check` and `npm test` (jsdom: runner arrival callbacks, incremental merge/pending-flush behavior in `app.spec.ts`, narrow badge in `entryList.spec.ts`/`narrowLayout.spec.ts`, pull acknowledgement in `touchGestures.spec.ts`), plus `cd src-tauri && cargo test` for the unchanged backend. A real-app spot check over CDP on desktop (feed served from a local fixture; a run over feeds on one slow host and one fast host shows the fast feed's entries before the slow one finishes, and no panel appears) is optional but cheap.
