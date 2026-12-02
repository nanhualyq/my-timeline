## 1. The shared window

- [x] 1.1 Add `src/lib/notice.ts` exporting `NOTICE_LINGER_MS = 4000`, with a comment saying what it is for: one window for every "this is done" report in the notice area. Verify `npm run check` passes and the module has no other exports.
- [x] 1.2 Point `App.vue` at it in place of its local `SUMMARY_LINGER_MS` (same value, `PANEL_DELAY_MS` untouched), and verify `npm test` still passes the refresh-panel specs and that a clean summary still withdraws after 4 s in `src/__tests__/refreshPanel.spec.ts` / `app.spec.ts`.

## 2. The mark

- [x] 2.1 Render the outcome badge in `SyncNotice.vue` — a filled circular span before the text, `✓` for any outcome other than `failed` and `✕` for `failed`, with `aria-hidden="true"` and a class per outcome — and verify with a new `src/__tests__/syncNotice.spec.ts` that mounts one report per outcome and asserts the badge's glyph and class (`synced`, `created`, `nothing_changed` → success; `failed` → failure).
- [x] 2.2 Style the badge (filled circle, white glyph, dark green / dark red tones) and verify in a real browser that it reads as a badge rather than a second dismiss button: the `×` dismiss control is still the only bare glyph in the row.
- [x] 2.3 Assert in the same spec that the sentence is unchanged: `Sync: <detail>` for a success and `Sync failed: <detail>` for a failure, so the mark adds to the words instead of replacing them.

## 3. The lifetime

- [x] 3.1 Give `SyncNotice.vue` a `watch` on the `status` prop (`immediate`) that clears any armed timer and, when `outcome !== "failed"`, arms one for `NOTICE_LINGER_MS` that emits `dismiss`; clear it in `onUnmounted`. Add the comment about the watch comparing by reference.
- [x] 3.2 Verify with `vi.useFakeTimers()` in `syncNotice.spec.ts`: a successful report emits `dismiss` after 4 s, a failed report has emitted nothing after 4 s and 60 s, and a report replaced shortly after it appeared gets a full window of its own rather than the remainder of the first.
- [x] 3.3 Verify the failure path still works: activating the dismiss control on a failed report emits `dismiss` immediately, and no timer survives the unmount (no pending-timer warning from vitest).

## 4. The application wiring

- [x] 4.1 Rewrite the doc comments that state the old rule — the header of `SyncNotice.vue` ("stays until dismissed rather than timing out") and `App.vue`'s `syncReport` comment ("until it is dismissed") — to say that a success retires and a failure waits; verify with `grep -rn "until it is dismissed" src/` finding nothing.
- [x] 4.2 Leave both producers untouched (`SyncControl`'s `report` event and `runSyncFromKeyboard`) and verify with `npm test` that `src/__tests__/syncControl.spec.ts`, the sync block of `src/__tests__/app.spec.ts`, and the `the sync key` block of `src/__tests__/keyboard.spec.ts` pass unchanged — both surfaces still report through `syncReport`.
- [x] 4.3 Add one app-level spec (fake timers) proving the rule survives the wiring: after activating the list's sync control with a successful outcome the notice is gone once the window passes, and after a failed one it is still there with its reason.

## 5. Verification

- [x] 5.1 `npm run check` and `npm test` both pass.
- [x] 5.2 Check the real rendering, since jsdom does no layout: run `npm run dev:web`, drive headless Edge over CDP with a stubbed `__TAURI_INTERNALS__` that answers `sync_state`/`sync_now`, and confirm (a) the badge is circular and does not widen the notice or the row beside it, (b) a successful report leaves after ~4 s without a click, and (c) a failed report stays with its red mark and its `×` still dismisses it.
