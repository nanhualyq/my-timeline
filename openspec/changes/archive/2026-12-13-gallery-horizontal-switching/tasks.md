## 1. The gesture machine returns to horizontal

- [x] 1.1 Remove `useVerticalDrag` and the axis generalization it needed from `src/lib/gestures.ts` (`DragState.axis`, `DragAxis`, `AnyDragDirection`, `VerticalCommitThresholds`, the axis-aware branches of `resolveDrag`/`dragIntent`/`armed`, and the vertical narrowing inside `useHorizontalDrag`), and update `src/__tests__/gestures.spec.ts` to drop the vertical suites and restore the horizontal-only assertions — verify `npx vue-tsc --noEmit` exits clean and `npx vitest run src/__tests__/gestures.spec.ts` passes.

## 2. The gallery switches on the horizontal axis

- [x] 2.1 In `src/components/MediaGallery.vue`, replace `useVerticalDrag` with `useHorizontalDrag` — left commits the next item, right the previous, `null` thresholds at the ends — and translate the stage on X instead of Y — verify with updated `src/__tests__/mediaGallery.spec.ts` cases: a leftward drag advances the count and the image, a rightward drag returns, an end drag bounces without switching, a vertical drag switches nothing, and the tap-to-close and click-suppression cases still hold.
- [x] 2.2 Change the gallery's keydown handler to `ArrowRight` (next) and `ArrowLeft` (previous), leaving `ArrowUp`/`ArrowDown` unhandled — verify with updated `src/__tests__/keyboard.spec.ts` cases: the right arrow advances, the left returns, the ends do nothing, up and down change nothing, and the suppression, `Escape`, and modified-key cases from the existing suite still pass.

## 3. Verification

- [x] 3.1 Run `npm run check` and `npm test` for the whole suite, and `cd src-tauri && cargo test` to confirm the Rust side is untouched and green.
- [x] 3.2 Verify the gesture on the emulator over CDP (per AGENTS.md, with the local fixture feed set up as before): a real touch swipe left advances and right returns, a vertical swipe switches nothing, an end swipe bounces without closing the gallery, and the system back action still closes the gallery before the reading screen.
