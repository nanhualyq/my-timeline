## 1. Platform predicate

- [x] 1.1 Add `src/lib/platform.ts` with `isAndroid(userAgent?: string): boolean`, defaulting to `navigator.userAgent` and returning false where `navigator` is absent; verify with a new `src/__tests__/platform.spec.ts` covering an Android UA, a desktop UA, a missing UA argument on a stubbed non-Android `navigator`, and a missing `navigator`.
- [x] 1.2 Replace the inlined `/Android/i.test(navigator.userAgent)` in `src/lib/opml-file.ts` and `src/lib/sync-file.ts` with the shared predicate; verify `npx vitest run src/__tests__/opmlFile.spec.ts src/__tests__/syncFile.spec.ts src/__tests__/platform.spec.ts` passes.

## 2. Selection unread figure

- [x] 2.1 Add a `selectionUnread` computed in `src/App.vue` mapping the selection to `unread_count` of the selected feed, of the selected folder, or `counts.unread_entries` for `all`, and `null` for `starred`; verify by extending the fake backend's assertions in `src/__tests__/narrowLayout.spec.ts` — a feed selection with unread rows reports that feed's count, a folder selection its aggregate, and a starred selection reports none.
- [x] 2.2 Confirm the figure follows a read change: after opening an entry in a narrow viewport the reported figure is one lower than before the tap, and marking the open entry unread raises it again; verify in `src/__tests__/narrowLayout.spec.ts` (`npm test` green).

## 3. Reading screen header

- [x] 3.1 Extend `src/components/ReadingPane.vue` props with the unread figure (`number | null`) and with whether the platform has a back action; render the back control only on a narrow layout without one, and otherwise render the figure starting the header; verify with a jsdom test that mounts the pane directly and asserts the arrow and the figure never appear together.
- [x] 3.2 Render the figure as non-interactive text with a scope-describing accessible name (e.g. `12 unread entries in this feed`) and no live region, and hide it when the figure is null or zero; verify by asserting in the component test that the element is not a button/link, has no tabindex, and is absent at zero and null.
- [x] 3.3 Space the figure in `.pane-header`: muted `0.85rem` text, `flex-shrink: 0`, on one line beside `.pane-steps`, and no touch-target sizing; verify on the narrow emulator layout over CDP that the header's single line does not wrap awkwardly at phone width and that the figure's box is at least as tall as the adjacent step buttons (read boxes via `getBoundingClientRect()`).
- [x] 3.4 Pass both props from `src/App.vue` (`:unread="selectionUnread"`, and the Android/system-back flag derived from `isAndroid()`), with a comment recording why the desktop branch exists despite `minWidth: 900`; verify `npm run check` and `npm test` pass.

## 4. Regression and behavior verification

- [x] 4.1 Update the narrow-layout expectations that assume an unconditional back control — `src/__tests__/narrowLayout.spec.ts` ("offers the reading screen its own way back") and `src/__tests__/touchTargets.spec.ts` ("sizes the reading screen's back control for a fingertip") — so they cover both platforms: arrow plus tap-to-return with a non-Android user agent, and no arrow with an Android one; verify `npx vitest run src/__tests__/narrowLayout.spec.ts src/__tests__/touchTargets.spec.ts` passes.
- [x] 4.2 Verify the system-back route still returns to the list on Android with no arrow present: over CDP on the emulator (`adb` + `Input.dispatchKeyEvent` `KEYCODE_BACK`, or the back gesture), assert the reading screen closes and the list shows the entry as selected.
- [x] 4.3 Add a task-level note to this change's `design.md` recording what the emulator run showed (badge figure versus the sidebar badge after opening two entries, and the header's wrap at 411 CSS px); verify the note is present before archiving.

## 5. Android system back (adopted during implementation)

The emulator run for 4.2 showed the system back action finishing the activity instead of unwinding a layer, in every layer and not only this change's: the generated `TauriActivity` leaves Wry's forwarding disabled, and enabling it still fails because this WebView reports `canGoBack() == false` for `pushState` entries. Removing the arrow depends on back working, so the bridge is part of this change.

- [x] 5.1 Add `src/lib/android-back.ts` exposing one install/release pair for the page-side handler the Activity calls (`__closeTopLayer`), with the boolean contract documented: true when a layer was closed, false when there was nothing to close; verify with a new `src/__tests__/androidBack.spec.ts` covering install, the handler's return value passing through, and release.
- [x] 5.2 Install the bridge from `App.vue` (returns false when `openLayers` is empty, otherwise closes the top layer and returns true) and verify in `src/__tests__/narrowLayout.spec.ts` that it closes the reading screen from the page side and reports nothing to close at the top level and on the wide layout.
- [x] 5.3 Register an `OnBackPressedCallback` in `src-tauri/gen/android/app/src/main/java/com/mytimeline/app/MainActivity.kt` that asks the page first and falls through to the platform's own back handling only when the page reports nothing to close, finding the WebView from the activity's view tree because `WryActivity` keeps it private; verify by building the debug APK.
- [x] 5.4 Verify on the emulator that back now unwinds one layer at a time with no arrow present — reading screen, then drawer, then an open dialog — and that at the top level it still leaves the app as the platform expects.
