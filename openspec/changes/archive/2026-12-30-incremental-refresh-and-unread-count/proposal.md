## Why

A refresh currently holds the whole list hostage: nothing the run stored is visible until every feed in the run has answered, and the run then re-queries the list, which can move the rows the reader has already started on. Meanwhile the refresh panel narrates progress and per-feed outcomes that the reader does not need in order to read, and its `busy` state disables unrelated controls for the whole run. On a phone the entry list also only shows how many of the *loaded* rows are unread — the list's total unread count is nowhere on screen unless the drawer is opened.

## What Changes

- **The list becomes readable on the first arrival.** As soon as a feed that brought something new finishes, its entries are merged into the top of the loaded list (when the reader is at the top of the list and has not opened an entry). The remaining feeds keep fetching in the background; their completions silently update the unread counts, and their new rows are queued as "newer pending" and appear the next time the reader returns to the top of the list or asks for a refresh.
- **A run never re-queries the list when it ends.** The end-of-run reload is gone for every origin of a run; loaded rows, their order, the reader's place, and the open entry are preserved.
- **The refresh panel is removed entirely.** No progress bar, completed count, per-feed outcome rows, completion summary, stop button, retry action, or nothing-due report. The refresh control no longer spins or disables itself, and the `busy` state that disabled settings, sync, and batch-mark controls during a run is removed as well. Feed failures are not surfaced anywhere for now (refresh logging is a separate, later change).
- **The narrow list shows the current list's total unread count** as a badge on the unread-filter control (hidden when zero, absent where the list has no unread concept), alongside the existing rendered-row unread count on the batch-mark control.

## Capabilities

### New Capabilities

- `list-unread-count`: the unread filter control in the entry list's narrow control bar carries the current list's total unread count, so a phone reader can tell how much is left without opening the drawer.

### Modified Capabilities

- `feed-refresh`: the requirements for the progress panel, the actionable summary, stopping a run, and the panel's stacking are removed; the notification requirement is reworded to drop references to the removed panel.
- `entry-list-pagination`: the "automatic refresh does not modify the loaded rows" requirement is replaced by the incremental-arrival rule (first arrival merges, later completions update counts and queue rows, run completion never reloads); the "refresh at the top shows what arrived" rule is restated to match.
- `touch-gestures`: the pull's own indicator no longer reports through the refresh panel and no longer waits for the whole run to settle.
- `rss-reader`: the manual refresh requirements no longer promise progress and summary reporting or failure listing.
- `custom-sources`: an uncollectable subscription still fails without blocking the rest of the run, but the failure is no longer reported in a panel.
- `unread-badge`: references to the in-app refresh panel as the fallback report become the sidebar and list counts.
- `settings`: the refresh-notification requirement drops the in-app panel as its fallback when permission is missing.

## Impact

- `src/lib/refresh.ts`: the runner reports per-feed results instead of progress and summary; the stop request and the progress/summary types leave the public surface.
- `src/App.vue`: refresh orchestration is rewritten around per-feed arrivals — merge on the first arrival, coalesced count refreshes on each completion, pending-row flushing on return-to-top and explicit refresh; refresh panel state, `busy`, `stopRefresh`, `retryFailedFeeds`, and `reportNothingDue` are removed.
- `src/components/RefreshPanel.vue` is deleted together with `src/__tests__/refreshPanel.spec.ts`.
- `src/components/EntryList.vue`: drops the `busy` prop and the spinning/disabled refresh control; adds the unread-total badge to the unread-filter control on the narrow layout; `src/components/SettingsDialog.vue` and `src/components/SyncControl.vue` drop their `busy` prop.
- Tests: `refreshRunner.spec.ts`, `app.spec.ts`, `entryList.spec.ts`, `touchGestures.spec.ts`, and `narrowLayout.spec.ts` are updated; new coverage for incremental arrival and the unread-total badge.
- No Rust, API, or storage change: `refresh_feed` already reports the entries each feed added, and the existing list queries already support prepending rows above the loaded window.
