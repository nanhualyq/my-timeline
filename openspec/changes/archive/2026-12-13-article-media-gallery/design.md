## Context

See proposal.md for motivation. The pieces this design builds on, all verified
in the codebase:

- `ReadingPane.vue` renders the entry with `v-html` into `.content-html`, plus
  a lead-cover `<figure>` when the body carries no media, and post-processes
  `video`/`audio` (`controls`, `preload="metadata"`, `playsinline`) after every
  render via `prepareMedia()`.
- `App.vue` owns the layer stack: `openLayers` (a computed array) feeds both
  `back-stack.ts` (history mirroring) and `closeTopLayer()` (the Android
  Activity's `__closeTopLayer` handler), so a new overlay is a layer by virtue
  of appearing in that array.
- `gestures.ts` has a horizontal drag state machine (`beginDrag` /
  `resolveDrag` / `releaseDrag`, direction lock at `DIRECTION_RATIO`, commit at
  `COMMIT_NAVIGATION`, `DRAG_SLOP`) wrapped by `useHorizontalDrag`, which also
  swallows the click a drag would otherwise synthesize.
- `keyboard-blocks.ts` exposes a counter (`blockKeyboard()`) that suppresses
  every list binding while a surface holds it; `App.vue`'s `onKeydown` returns
  early when blocked, except for the help overlay's own `Escape`/`?`.

## Goals / Non-Goals

**Goals:**

- Full-screen viewing of an entry's images and videos with a position count.
- Switching by vertical drag on touch, arrow keys on a hardware keyboard.
- Closing by tapping the image, the backdrop, the close control, `Escape`, or
  the system back action — all five returning to the article unchanged.
- The gallery behaves as one more layer, so back unwinding and keyboard
  suppression extend to it through the existing machinery rather than new
  mechanisms.

**Non-Goals:**

- Zooming (pinch or double-tap), panning a zoomed image, sharing or saving an
  image from the gallery.
- A gallery for entry-list cover thumbnails — the list stays as it is.
- Fixing the separate suspicion that body links have no click handler at all
  (only the image-wrapped-in-a-link case is specified here, because the
  gallery's open handler must intercept it anyway).
- Wheel/scroll switching on pointer layouts, and visible prev/next buttons —
  see Open Questions.

## Decisions

### D1: `App.vue` owns the gallery state; the pane only reports the tap

`ReadingPane` emits `openGallery` with the collected media list and the tapped
index; `App` stores `{ items, index }` (index thereafter owned by the gallery
component), adds `"gallery"` to `openLayers`, and renders `MediaGallery.vue`.
Closing clears the state, which the existing `openLayers` watcher turns into a
`backStack.sync()` and makes `closeTopLayer()` close it first.

*Alternatives:* a pane-local overlay keeps collection and display together,
but the layer arrays, the Android back handler, and the history mirror all
live in `App` — a pane-local overlay would still need to publish its open/closed
state to `App`, which is the same wiring with a less obvious owner. Collecting
in `App` instead would reach into the pane's DOM from outside.

### D2: Collect media from the rendered DOM at tap time, preferring `currentSrc`

On tap, `querySelectorAll("img, video")` over the pane's content root (lead
cover included — it is the only item when it is shown, since a body with media
never gets a cover) yields document order for free. Each item records
`{ kind, src, alt, poster? }` with the fallback chain
`currentSrc → src → first <source src>`.

*Why not parse `content_html`* (the `bodyHasMedia` style): `currentSrc` is the
candidate the browser actually selected for this viewport — already fetched,
so the gallery re-requests nothing — and the document order of the live DOM
cannot disagree with what the reader tapped. The cost is that jsdom performs no
srcset selection, so tests exercise the fallback chain; the real selection is
verified on the emulator over CDP, per the project's verification rules.

### D3: The open/close taps ride the existing click-suppression machinery

Opening is a `click` handler on the article that matches
`event.target.closest("img")` and `preventDefault()`s (a linked image opens the
gallery rather than navigating). The article's horizontal drag already
suppresses the click it produced (`suppressClick` in `useHorizontalDrag`), so a
page-turn swipe never opens the gallery; a movement-slop guard on the
pointerdown→click pair backstops the cases the drag does not claim (a vertical
scroll on a pointer layout, where `enabled()` is false).

Closing in the gallery matches only `img`, the backdrop, and the close control
— a video click retargets to the `video` element and therefore never matches,
which is exactly the specified "video taps operate controls, not close".

### D4: A sibling vertical drag hook in `gestures.ts`

`useVerticalDrag` reuses `DRAG_SLOP`, `DIRECTION_LOCK`, `DIRECTION_RATIO`,
`COMMIT_NAVIGATION`, and the click-swallow pattern; the axis is swapped, the
commit callback reports `"up"`/`"down"` only when an item lies in that
direction (no commit at the ends is the bounce), and the gallery surface sets
`touch-action: none` — the overlay has nothing to scroll natively.

*Alternative considered:* a CSS `scroll-snap` carousel would switch items with
zero gesture code and give wheel scrolling for free. Rejected because the
current index would be derived from scroll pixels instead of held as state:
the count must be exact at all times, jsdom cannot assert snap behaviour, and
the app's existing vocabulary (claimed drag → commit distance → release) is
already tested and understood here.

### D5: The gallery holds the keyboard through `blockKeyboard()`

While open it registers the shared counter, so every list binding is
suppressed exactly as under a dialog (this is what the
keyboard-navigation delta specifies). Its own keys — arrows, `Escape` — are
handled by a `keydown` listener the gallery component installs while mounted,
so the listener's lifetime is the gallery's lifetime. Arrow keys are named
keys with no list binding (`tokenOf` returns null), so no binding competes
with them; `Escape` is suppressed by `App`'s early return, which the gallery's
own listener answers.

### D6: Video lifecycle

Video items render `<video controls preload="metadata" playsinline>` with the
recorded `src`/`poster` — the same policy `prepareMedia()` applies inline
(`articleMedia.spec.ts` pins it). Switching items and closing the gallery pause
every video first; a video playing into the next item's view would otherwise
be audible with no visible player.

### D7: Presentation and focus

A `position: fixed; inset: 0` overlay above everything (header, star fab,
notice stack), `role="dialog"` with `aria-modal="true"`, the count as visible
text plus an accessible name ("Item 3 of 12"). Focus moves to the close
control on open and returns to the image that was tapped on close, so a
screen-reader or keyboard user is not dropped at the document start.

## Risks / Trade-offs

- [`currentSrc` is empty under jsdom, and srcset selection is untested there]
  → the fallback chain is the tested path in unit tests; the real selection is
  checked on the emulator over CDP against a fixture feed with `srcset`.
- [A scroll that starts on an image synthesizes a click and opens the gallery
  unintentionally] → the drag machinery's click suppression covers touch
  layouts; the movement-slop guard covers the rest. Verify with a real touch
  gesture on the emulator (jsdom dispatches no gestures), per AGENTS.md.
- [z-index fights with the star fab, notice stack, and drawer] → one fixed
  overlay with a top-most z-index, opened only from the reader; confirm
  stacking on both layouts over CDP.
- [The vertical hook duplicates drag logic that could drift from the
  horizontal one] → both stay thin wrappers over the same
  `beginDrag`/`resolveDrag`/`releaseDrag` primitives; only the axis-specific
  commit and offset code is new.
- [Back-stack depth mismatch if the gallery opens/closes without the array
  updating] → no separate wiring: the gallery is in `openLayers`, and the
  existing post-flush watcher syncs history depth.
- [A tap on a video's native controls cannot be distinguished from a tap on
  the video element] → irrelevant to opening (images only) and handled by
  target matching for closing; no spike needed after the entry-point decision.

**Resolved by verification on the real surfaces (tasks 5.2 / 5.3).** On both
WebView2 and the Android WebView the gallery loaded exactly the `srcset`
candidate the article's `currentSrc` named (the `2x` file on each), so D2's
chain holds where it matters. On the emulator, real touch gestures — swipes that
began on the enlarged image, and a scroll of the article that began on an image
— neither opened nor closed the gallery unintentionally: the click suppression
D3 relied on holds under the browser's own gesture arbitration, and the
desktop's arrows, `Escape`, key suppression, and focus return were confirmed
over CDP. One observation outside this change's scope: leaving the app at the
top level with the system back action exits as expected but then drops a native
tombstone (an ART mutex destroyed during `std::process::exit`'s static
teardown) — pre-existing in the tao/tauri exit path, untouched by this work.

## Migration Plan

None — additive feature, no schema or data changes; ships with the normal
builds. Rollback is reverting the change's commits.

## Open Questions

- Visible prev/next controls (or wheel switching) on pointer layouts: arrow
  keys cover hardware keyboards, but a desktop reader may not discover them.
  Deferrable — adding it later is an additive requirement in `media-gallery`
  and changes no decision above.
- Whether entry-list covers should open the same gallery: out of scope for
  this change (proposal scopes it to the reading pane); revisit on request.
