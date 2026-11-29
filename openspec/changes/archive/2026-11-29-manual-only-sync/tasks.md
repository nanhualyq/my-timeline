## 1. Rust: record what the last successful sync saw

- [x] 1.1 Add a per-document baseline record in `db.rs` beside the etag and uploaded-text records (`remote_baseline` / `set_remote_baseline`, keyed `sync.baseline.<document_url>`, same `remote_get`/`remote_set` path). Verify with a test that the value is per document URL and absent on a fresh database.
- [x] 1.2 Read the library's edit counter inside the same lock acquisition in `sync::cycle` that runs `project()` and `render()`, and pass it to `store_remote_state` so it is stored with the merged text. Verify with a test that a recorded baseline equals the counter the render saw, and that it is above the value `raise_counter` lifts the counter to during the import (i.e. a download-only sync leaves `pending` false).
- [x] 1.3 Add the pending query to `sync.rs` (`counter > baseline`, with a missing baseline reading as pending). Verify with tests for: an edit after a sync is pending, no edit after a sync is not, a missing baseline is pending, and a file import (`import_sync_document`) is pending.
- [x] 1.4 Confirm a failed cycle leaves the baseline untouched. Verify with a stub-server test that fails the PUT (and one that fails the GET) and asserts the pending statement still stands afterwards.

## 2. Rust: one command, no throttle

- [x] 2.1 Delete `FOCUS_SYNC_THROTTLE_SECS`, `ran_within`, and the `forced` branch of `run_once`, keeping the `SyncEngine::enter()` re-entry guard. Verify with `cd src-tauri && cargo test` and by confirming the deleted throttle test (`a_focus_trigger_is_throttled_and_a_forced_one_is_not`) is gone with it.
- [x] 2.2 Remove the `force` parameter from `sync_now`. Verify with `cargo test` and `cargo check`, and that a second activation during a running sync still returns the "already running" status rather than starting a second cycle (existing test, adapted).
- [x] 2.3 Replace the `sync_status` command with `sync_state` returning `{ configured, pending, last }`, and update `every_sync_command_is_registered_with_the_handler`. Verify with a test that an unconfigured connection reports `configured: false` without touching the network, and that a configured one carries the pending statement.

## 3. Frontend: one state module

- [x] 3.1 Create `src/lib/sync-state.ts` holding the shared reactive state (`configured`, `pending`, `last`, `syncing`), `refresh()`, `noteEdited()`, and `runSync()`, and move `appliedChanges` into it unchanged; delete `src/lib/background-sync.ts` and rename its spec to `syncState.spec.ts`. Verify with `npm test -- syncState` and `npm run check`.
- [x] 3.2 Call `noteEdited()` from the `src/api.ts` wrappers that change shared state (`set_read`, `mark_read_many`, `mark_scope_read`, `set_starred`, `create_folder`, `rename_folder`, `delete_folder`, `move_feed_to_folder`, `set_feed_title`, `add_feed`, `remove_feed`, `import_opml`, `import_sync_document`), and deliberately not from `refresh_feed` or any entry query. Verify with a spec asserting a star marks the state pending and a feed refresh does not, using `mockIPC` so the real command names are exercised.

## 4. UI: the control, its report, and Settings

- [x] 4.1 Add `src/components/SyncControl.vue`: always present, disabled with a pointer to Settings when the connection is unconfigured; shows clean, pending, syncing, and failed states with a `title`/`aria-label` for each; emits the status after a run. Verify with a component spec covering every state and the unconfigured case.
- [x] 4.2 Mount it in `EntryList.vue`'s `list-header` so it is present on both layouts (icon-only, 44px touch target on narrow) and so a finished sync reaches `App.vue` as an `applied` signal. Verify with `entryList.spec.ts` for presence, the disabled-while-syncing state, and the emitted signal.
- [x] 4.3 Render the sync outcome in `NoticeStack` beside `RefreshPanel` and `UndoBar`, with a dismissal, and refresh the view when `appliedChanges` says the library changed. Verify with an `app.spec.ts` case that a list-started sync which applied changes both reports and reloads, and that a failed one reports the reason without reloading.
- [x] 4.4 Point `SettingsDialog.vue`'s "Sync now" and status line at the shared state instead of `syncNow(true)` and `syncStatus()`, keeping the dialog open and the status line updated. Verify with `syncSettings.spec.ts` that a sync from the dialog leaves it open and that the recorded status still shows for a dialog opened later.

## 5. Frontend: the `y` key

- [x] 5.1 Extract the run-and-report pipeline into `src/lib/sync-state.ts` (`startSync` owning the guards, the "nothing was attempted" wording, and the applied-changes decision), and have `SyncControl` call it. Verify with `syncControl.spec.ts` unchanged and green, which is the point: the control's behavior did not move.
- [x] 5.2 Bind `y` to a `sync-now` action in `src/lib/keymap.ts` and dispatch it in `App.vue` to the same `startSync`, reporting into the notice area and reloading when applied. Verify with `keymap.spec.ts` for the resolution (including `gy` still resolving the `y`) and `keyboard.spec.ts` for a sync that reports, one that refreshes the list, and the two refusals: no connection, and the key map overlay open.
- [x] 5.3 Confirm the binding documents itself: the overlay reads `BINDINGS`, so `?` lists `y` with no second edit. Verify with the existing `lists every binding` case in `keyboard.spec.ts`.

## 6. Frontend: remove the automatic triggers

- [x] 6.1 Delete `syncQuietly`, `onWindowFocus`, `onVisibleForSync` and their `window.focus` / `visibilitychange` registrations from `App.vue`, and reduce the startup call to `void reload()`. Verify with `app.spec.ts` asserting that neither a `focus` event nor mounting with a configured connection sends a sync command.
- [x] 6.2 Confirm the removals did not disturb their neighbours: the feed refresh schedule, the resume refresh on visibility, and the read-burst flush still behave as before. Verify with `resumeRefresh.spec.ts`, `refreshRunner.spec.ts`, and `undo.spec.ts` unchanged and green.

## 7. Verification and record

- [x] 7.1 Run the full set: `npm run check`, `npm test`, `cd src-tauri && cargo test`. All green.
- [x] 7.2 Drive the real app over CDP (`npm run dev` with `--remote-debugging-port`, or the Android build): star an entry and confirm the control reports pending; activate it and confirm the report names what was applied and the dot clears; restart and confirm the pending state survived; leave an unsynced edit, restart, and confirm it still says pending.
- [x] 7.3 Record in `design.md` anything the implementation learned that changes the design — in particular whether `NoticeStack` needed new layout rules for two simultaneous reports, and whether the 44px control fits the narrow header without wrapping the tabs out of reach.
