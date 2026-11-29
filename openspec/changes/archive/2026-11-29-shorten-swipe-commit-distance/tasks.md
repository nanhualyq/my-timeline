## 1. The state machine

- [x] 1.1 In `src/lib/gestures.ts`, change `DragState.commitAt` to `{ left: number; right: number }` and have `beginDrag` fill both, defaulting each to `commitDistance(width)`; verify `src/__tests__/gestures.spec.ts` still passes after updating its `commitAt` assertions to the per-direction shape
- [x] 1.2 Add an optional `commit?: (width: number) => { left: number; right: number }` to the begin options so a call site can set the two distances independently; verify a new unit test in `gestures.spec.ts` shows `beginDrag` honouring a supplied pair
- [x] 1.3 Make `releaseDrag` compare travel against the threshold of the direction `dragIntent` reports, so a leftward drag is judged by the left distance and a rightward drag by the right one; verify with a test asserting that one travel distance commits one direction and not the other
- [x] 1.4 Export `armed(state): DragDirection | null`, returning the direction whose threshold the travel has reached and null otherwise (including before the drag is claimed); verify with tests covering before the lock, between the two thresholds, and past the longer one
- [x] 1.5 Expose `armed` from `useHorizontalDrag` as `Ref<DragDirection | null>` and clear it in `reset()`, so every end-of-drag path including `pointercancel` drops it; verify by driving the probe component in `gestures.spec.ts` through a claimed drag and a `pointercancel`

## 2. The row

- [x] 2.1 Add the two row distances as named constants next to the existing threshold constants, with a comment saying what each is bound by (a finger-scale star distance; the width-derived one for the action that reflows the list)
- [x] 2.2 Pass them to `useHorizontalDrag` in `src/components/EntryList.vue` as `commit: (width) => ({ left: <star distance>, right: commitDistance(width) })`; verify `npm test` passes and that `touchGestures.spec.ts`'s existing ±200 px swipes still commit
- [x] 2.3 Consume the new `armed` ref in `EntryList.vue` and put an `armed` class on the revealed panel of the direction that is ready; add the CSS that distinguishes it (filled background rather than a tint)
- [x] 2.4 Add cases to `src/__tests__/touchGestures.spec.ts`: a short leftward drag commits the star, the same short rightward drag commits nothing, and the panel carries the `armed` class only past the longer threshold — stubbing `getBoundingClientRect` so the row has a real width, since jsdom reports 0 and `commitDistance` would otherwise fall to its floor

## 3. The reading pane

- [x] 3.1 Pass a fixed short commit distance for both directions in `src/components/ReadingPane.vue` and reduce `gutter` from `2 * 32` to the default; verify `npm test` passes and that the pane's existing swipe tests in `touchGestures.spec.ts` still switch entries at ±200 px
- [x] 3.2 Consume `offset` and `armed` from the composable and render the direction hint overlay: an `aria-hidden`, `pointer-events: none` element whose opacity follows `min(1, |dx| / commit)` and which goes solid when `armed` matches its direction; verify by mounting the pane in a test and asserting the hint's presence, its direction and its armed class at three drag distances
- [x] 3.3 Suppress the hint for a direction with no neighbour (`hasPrevious` / `hasNext` false); verify with a test that swiping toward the end of the list renders no hint and leaves the open entry unchanged
- [x] 3.4 Confirm the hint is gone after a release that commits nothing and after a `pointercancel`; verify with tests for both paths

## 4. Verification

- [x] 4.1 `npm run check` and `npm test` pass
- [x] 4.2 On the Android emulator, drive the real gestures over CDP and confirm by observation: a short leftward drag on a row stars it, the same short rightward drag snaps back, a ~100 px rightward drag shows the panel unarmed, a short swipe in the reading pane shows the hint and then switches, and a vertical drag in either surface scrolls without a hint — `Input.dispatchTouchEvent` with coordinates read from `getBoundingClientRect()`, not from a screenshot
- [x] 4.3 Record in `design.md` anything the device run contradicts (a distance that feels wrong, a mis-claim frequency that argues for the revocable claim) before the change is archived
