# Tasks: reveal-list-row-on-reader-return

## 1. Implementation

- [x] 1.1 In `src/App.vue`, add the list-visibility watcher per design.md: derive the list's visible state (`!narrow || !readerOpen`), and on a transition to visible with `selectedEntryId !== null` run `nextTick(() => listRef.value?.revealEntry(id))`; remove the now-redundant `revealEntry` call from `closeReader()`. Verify: the existing "returning from the reader" tests in `src/__tests__/touchGestures.spec.ts` (in-pane close and swipe cases) still pass, proving the watcher replaces the removed call.
- [x] 1.2 Confirm `closeTopLayer()` in `src/App.vue` still only closes state (its reader branch must not grow a second reveal path) and that `EntryList`'s cursor watch is untouched. Verify: `narrowLayout.spec.ts` back-navigation tests ("closes the reading screen before the drawer" and the android back bridge test) still pass unchanged.

## 2. Tests for the missing routes

- [x] 2.1 In `src/__tests__/narrowLayout.spec.ts`, extend the android back bridge test: open an entry, swipe/step to a further entry, call `pageBack()`, and assert the recorded `scrollIntoView` calls contain the entry last read (stub pattern from `touchGestures.spec.ts:945`). Verify: the new assertion fails if the reveal is removed and passes with 1.1.
- [x] 2.2 In the same file, add the same reveal assertion to the history `popstate` route (`systemBack()` after swiping to a further entry). Verify: focused run `npx vitest run src/__tests__/narrowLayout.spec.ts`.
- [x] 2.3 In the same file, add a breakpoint-crossing test: on a phone viewport with an entry open and swiped to a further entry, switch to the wide layout and assert the reveal request was made for that entry. Verify: focused run of the file; the test fails without 1.1.
- [x] 2.4 Assert the reveal request carries `block: "nearest"` (the spec's "leave the scroll position when already visible" clause, observable in jsdom only as the call's option), so a future change to `center`/`start` is caught. Verify: focused run of the file.

## 3. Verification

- [x] 3.1 Run `npm run check` and `npm test`; both pass with no new warnings. Verify: command output.
- [x] 3.2 On the emulator (AGENTS.md adb + CDP route): install the debug APK, open an entry, swipe to a further entry, perform the system back action, and over CDP assert via `getBoundingClientRect()` that the entry last read lies within the list's scroll port and that the list's `scrollTop` changed from its pre-back value. Verify: the CDP expression output shows the row inside the port.
