## Why

Every automatic sync trigger the reader has is an *arrival* trigger — startup, the window regaining focus, the app becoming visible again — and none of them fires after the reader stops working. A session that ends with an evening of reading and starring on the desktop, followed by a shutdown, therefore never uploads its last changes: the only device holding them is the one that just went dark, so continuing on the phone means going back to the desktop and waking it up first. Making the manual trigger the only one removes the guessing entirely: a sync happens exactly when the reader says it does, and the entry list — the screen the reader is actually on — carries both the control and the statement of whether this device still owes the server some changes.

## What Changes

- **BREAKING**: the automatic triggers are removed — no sync at startup, on window focus, on the app becoming visible again, on a timer, or as a side effect of saving the connection settings. A sync runs only when the reader activates a sync control.
- The sync control moves to the entry list header, where it sits beside the existing list actions on both layouts, and carries the device's state: changes the server has not been given yet, a sync in progress, a failed last attempt, and a connection that has never synced.
- The sync's outcome is reported in the notice area the refresh progress and the undo offer already share, so a sync started from the list does not require opening Settings to find out what happened.
- `y` triggers the same sync for readers who work without a mouse, with the same report and the same refresh, and is listed in the key map overlay.
- The focus throttle and the `forced` bypass are removed with the triggers they existed for: with no automatic trigger there is nothing to throttle, while the "one sync at a time" guard stays for a double tap.
- The library records the counter it had at the last successful sync, so "this device still owes the server some changes" is a stored fact rather than a session-only guess, and survives a restart.
- Settings keeps the connection form, the connection test, the "Sync now" action, and the status line; it reads the same recorded status the list control does.
- No change to what the sync document shares, how it is merged, or how a conditional write is retried.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `webdav-sync`: the trigger set changes from "startup, on focus, and on demand" to "only when the reader asks", the throttle that served the removed triggers goes with them, and the sync control in the entry list must show the device's sync state and report the outcome where the reader is.
- `keyboard-navigation`: a sync must be reachable from the keyboard, with the effect of the entry list's control and no effect where the control itself would refuse.

## Impact

- `src/App.vue`: `syncQuietly`, `onWindowFocus`, `onVisibleForSync` and their listeners are removed; the startup `reload().then(syncQuietly)` becomes `reload()`. The feed refresh schedule, the resume refresh, and the burst flush are untouched.
- `src/lib/background-sync.ts`: `runBackgroundSync` is removed; `appliedChanges` stays as the rule for refreshing the view after a sync.
- `src/components/EntryList.vue`: the list header gains the sync control and its state rendering.
- `src/lib/keymap.ts` and `src/App.vue`: `y` is bound to the sync action, and both it and the control call one shared module so their behavior cannot drift.
- `src/components/SettingsDialog.vue`: reads the same status, keeps "Sync now", loses nothing.
- `src-tauri/src/sync.rs`: `FOCUS_SYNC_THROTTLE_SECS`, `ran_within`, and the `forced` branch of `run_once` are removed along with their tests; the `SyncEngine` guard stays.
- `src-tauri/src/lib.rs`: `sync_now` loses its `force` parameter; the status query gains the pending statement.
- `src-tauri/src/db.rs`: the local counter's value at the last successful sync is stored alongside the per-document sync record.
- `src/api.ts`: the status type gains the pending statement; `syncNow` loses the argument.
- Tests: the frontend focus/startup trigger specs and `backgroundSync.spec.ts` shrink to what survives; new specs cover the list control's states and its report; the Rust throttle test is deleted.
