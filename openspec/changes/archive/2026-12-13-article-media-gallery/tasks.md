## 1. Vertical drag primitive

- [x] 1.1 Add a vertical drag hook to `src/lib/gestures.ts` reusing `beginDrag`/`resolveDrag`/`releaseDrag`, `DRAG_SLOP`, the direction lock, `COMMIT_NAVIGATION`, and the click-swallow pattern, committing `up`/`down` only when an item lies that way, and verify with new unit tests in `src/__tests__/gestures.spec.ts`: a vertical drag past the commit distance reports its direction, a predominantly horizontal drag reports nothing, an unavailable end reports nothing and returns to rest, and the click after a claimed drag is swallowed (`npm test` passes).

## 2. Opening from the article

- [x] 2.1 Add a media-collection helper in `ReadingPane.vue` that queries the rendered content root for `img, video` in document order (lead cover included) and resolves each item through `currentSrc → src → first <source src>` with `alt`/`poster`, and verify with a unit test: document order, the fallback chain under jsdom, and the lead-cover-only entry (`src/__tests__/mediaGallery.spec.ts`).
- [x] 2.2 Add the article's image click handler: `closest("img")` on click calls `preventDefault()` (a linked image must not navigate) and emits `openGallery` with the items and the tapped index, guarded by the pointerdown-to-click movement slop so a scroll or drag does not open, and verify with component tests: tapping an image opens at its index, tapping the lead cover opens `1 / 1`, a click after movement does not open (`src/__tests__/mediaGallery.spec.ts`).

## 3. The gallery component

- [x] 3.1 Create `src/components/MediaGallery.vue`: fixed full-viewport overlay (`role="dialog"`, `aria-modal`), the current item fitted with `object-fit: contain`, the count as visible text plus an accessible name, a close control, and tap handling — image tap closes, backdrop tap closes, video tap does not close; verify with component tests covering each scenario of "Tapping the enlarged image closes the gallery" and the count/order requirement (`src/__tests__/mediaGallery.spec.ts`).
- [x] 3.2 Give video items the reading pane's media policy (`controls`, `preload="metadata"`, `playsinline`, no autoplay) and pause every video on item switch and on close; verify with component tests asserting those attributes and that switching/closing pauses playback (`src/__tests__/mediaGallery.spec.ts`, following `articleMedia.spec.ts` conventions).
- [x] 3.3 Wire the vertical drag hook into the gallery surface with `touch-action: none`, so an upward drag shows the next item, a downward drag the previous, and an end bounce returns to rest; verify with component tests for switch, bounce, and "a horizontal drag switches nothing" (`src/__tests__/mediaGallery.spec.ts`).
- [x] 3.4 Implement focus handling — focus the close control on open, return focus to the tapped image on close — and size the close control for touch where the layout is touch, so it satisfies the existing touch-target rule; verify with assertions on `document.activeElement` and by extending `src/__tests__/touchTargets.spec.ts` with the gallery open.

## 4. Application wiring: layer, back, keyboard

- [x] 4.1 Hold the gallery state in `App.vue` (pane emits `openGallery`, gallery emits `close`), render `MediaGallery.vue` from it, and add `"gallery"` to `openLayers` above the reader; verify with tests that the system back action closes the gallery first and leaves the reading screen on the same entry, and that closing by control unwinds the mirrored history without a stray pop (`src/__tests__/app.spec.ts`, `src/__tests__/androidBack.spec.ts`, `src/__tests__/backStack.spec.ts` patterns).
- [x] 4.2 While the gallery is open, register `blockKeyboard()` and handle `ArrowUp`/`ArrowDown` (switch, no-op at the ends) and `Escape` (close) from the gallery's own keydown listener; verify with keyboard tests: `j`/`r` act on nothing, `Escape` closes the gallery and the reading screen is unchanged, arrows switch items, and ordinary bindings work again after close (`src/__tests__/keyboard.spec.ts`).

## 5. Integration verification

- [x] 5.1 Run `npm run check` and `npm test` for the whole suite, and `cd src-tauri && cargo test` to confirm the Rust side is untouched and green.
- [x] 5.2 Verify real behavior on the emulator over CDP (per AGENTS.md): a tap on an image opens at the right index, a real touch swipe switches and bounces at the ends without opening or closing anything unintentionally, Android back closes the gallery before the reading screen, and a `srcset` fixture image resolves to the expected `currentSrc` in the gallery.
- [x] 5.3 Verify the desktop path over CDP (`WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS`): a click opens, arrow keys switch, `Escape` closes, letter keys are suppressed while open, and the count is visible.
