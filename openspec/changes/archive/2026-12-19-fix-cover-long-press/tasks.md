## 1. Measure before changing anything

- [x] 1.1 Build and install the current debug APK on the emulator, start a host fixture feed whose entries have cover images (`adb reverse tcp:8899 tcp:8899`, per AGENTS.md), and confirm in the running app that rows render `.entry-cover`. Verify by `Runtime.evaluate` that `document.querySelector('.entry-cover')` exists and the app fetched the fixture through its own `invoke`.
- [x] 1.2 Attach a temporary CDP listener recording `pointerdown`, `pointermove`, `contextmenu`, and `pointercancel` on the row, then dispatch a real held touch (`Input.dispatchTouchEvent`) for >600 ms at the centre of `.entry-cover` (coordinates from `getBoundingClientRect()`). Verify by reading back the recorded sequence: note whether `contextmenu`/`pointercancel` fire and whether `.touch-menu` appears — this confirms or refutes the mechanism in design.md's Context, and the finding must be recorded in design.md before proceeding.
- [x] 1.3 Repeat the same held touch on the row's title text as a control, and repeat the cover press twice more. Verify the title press opens `.touch-menu` and record whether the cover press fails consistently.

## 2. Fix

- [x] 2.1 Make the cover transparent to hit testing (`pointer-events: none` on `.entry-cover` in `src/components/EntryList.vue`), keeping the `@error`/lazy attributes intact. Verify with `npm run check` and the existing cover tests (`npm test`, `src/__tests__/entryList.spec.ts` cover cases) passing.
- [x] 2.2 Change `onRowContextMenu` so a touch layout calls `event.preventDefault()` instead of returning without suppressing the browser default. Verify by `npm test` and by a jsdom test asserting `contextmenu` on a touch row is default-prevented while the pointer layout still opens its anchored menu.
- [x] 2.3 Re-measure with the task 1.2 procedure on the rebuilt APK. Verify that a held touch over `.entry-cover` now opens `.touch-menu`, that the recorded sequence shows no `pointercancel` before the menu opens, and that no native image UI appears. If a `pointercancel` still arrives over the inert cover, apply design decision 3 (keep an armed, motionless long-press timer across a cancel) and re-verify — and record the decision and its evidence in design.md either way.

## 3. Regression pinning in jsdom

- [x] 3.1 Add tests in `src/__tests__/touchGestures.spec.ts`: a `pointerdown` dispatched on the element inside `.entry-cover` bubbles to the row and opens the menu after the 500 ms timer; a press that moves beyond `DRAG_SLOP` before the timer opens nothing. Verify with `npm test` green.
- [x] 3.2 Run the full default verification set: `npm run check`, `npm test`, `cd src-tauri && cargo test`. Verify all three exit clean.

## 4. Behavior pass on the emulator

- [x] 4.1 On the rebuilt APK, verify each spec scenario with CDP: long press on a cover opens the menu and the entry does not open; a press on the cover that moves beyond the slop opens nothing and scrolls instead; a tap on the cover opens the entry; a leftward drag starting on the cover still stars the row; a long press on the title still opens the menu.
- [x] 4.2 Verify a flick/scroll started on a cover leaves no menu behind and the list scrolls normally, and that a long press at the list top still resolves as the pull rather than opening a menu mid-scroll. Verify by asserting `.touch-menu` absence after each gesture and the list's `scrollTop`.
- [x] 4.3 Update this change's checkboxes as work lands, and record in design.md anything the emulator run learned that changes the design (per AGENTS.md).
