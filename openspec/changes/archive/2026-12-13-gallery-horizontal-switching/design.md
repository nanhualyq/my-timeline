## Context

See proposal.md for why. The relevant current state, all shipped by
`article-media-gallery`:

- `MediaGallery.vue` switches items with `useVerticalDrag` (up = next,
  down = previous, `null` thresholds at the ends), translates its stage on
  `translateY`, and handles `ArrowUp`/`ArrowDown` from its own keydown
  listener.
- `gestures.ts` carries an axis generalization built for that hook:
  `DragState.axis`, `DragAxis`, `AnyDragDirection`, `VerticalCommitThresholds`,
  axis-aware `resolveDrag`/`armed`/`dragIntent`, and the `useHorizontalDrag`
  narrowing that goes with them.
- The reading pane already switches entries with `useHorizontalDrag`, where a
  leftward drag is the next entry — the vocabulary this change aligns with.
- The `media-gallery` main spec (just synced) states the vertical behavior in
  exactly two requirements; nothing else names the direction.

## Goals / Non-Goals

**Goals:**

- One horizontal switching vocabulary: left/right for the touch drag and the
  arrow keys, on both the reading pane and the gallery.
- The gallery shares the reading pane's proven horizontal hook.
- The vertical machinery leaves the codebase with the behavior — no dead axis
  nothing sets.

**Non-Goals:**

- No swipe hint in the gallery (the reading pane's hint stays its own).
- No change to the reading pane's entry swipe or to the row gestures.
- No wheel, trackpad, or button switching on pointer layouts (still the open
  question recorded in the archived change).

## Decisions

### D1: Left is next, right is previous — and `ArrowRight` is next

The drag mapping mirrors the reading pane exactly: a leftward drag shows the
next item, a rightward drag the previous, so the two surfaces teach one
gesture. The key mapping follows the carousel convention instead — the arrow
pointing forward advances, so `ArrowRight` is next and `ArrowLeft` is
previous.

*Why they differ in physical direction:* each is the standard for its medium
(swipe left = advance in every touch lightbox; right arrow = advance in every
desktop carousel), and each matches the surface it is used on. Forcing one
physical direction onto both would break the convention of one of them.

`ArrowUp`/`ArrowDown` fall out of the keydown handler unhandled: they carry no
binding anywhere in the app, so they simply do nothing — which is what the
spec now requires.

### D2: The gallery calls `useHorizontalDrag`, with `null` at the ends

The hook exists, is tested, and is what the reading pane drives; a horizontal
sibling would duplicate it. The commit thresholds are
`{ left: hasNext ? COMMIT_NAVIGATION : null, right: hasPrev ? COMMIT_NAVIGATION
: null }` — `null` where no item lies that way, which is the ends-bounce
mechanism the vertical hook used and `EntryList` already relies on for its
rightward star.

*Alternative considered:* keep `useVerticalDrag` and add the gallery as a
second consumer of the vertical machine — rejected, the user wants no vertical
switching anywhere.

### D3: The axis generalization is reverted, not left in place

With no vertical consumer, `DragState.axis`, `DragAxis`,
`VerticalCommitThresholds`, `AnyDragDirection`, `useVerticalDrag` and the
`useHorizontalDrag` narrowing become vestigial: an axis parameter every caller
omits, directions no function can return. Reverting `gestures.ts` to its
horizontal-only shape returns the file to the single-machine story its header
tells, and the mechanical undo is guarded by the suite that already passed
before the axis existed.

*Alternative considered:* delete only `useVerticalDrag` and keep the
axis-aware core "for a future vertical surface" — rejected as speculative
generality the repository's comment culture would immediately question, and
the gallery is unlikely to be the app's last gesture surface anyway: a future
vertical gesture can reintroduce the axis with a consumer attached.

### D4: The edge gutter already covers the new axis

A horizontal drag can now begin at the side edge, where the operating system
owns the back gesture. `beginDrag` already refuses presses inside
`EDGE_GUTTER` — the check was there before this change and is axis-agnostic in
effect (it tests the press's `x`), so the gallery inherits it unchanged. The
overlay's `touch-action: none` does not affect system gestures, which are
handled outside the WebView.

### D5: The stage translates on `X`, everything else stands

`stageStyle` becomes `translateX`; the transition, the tap-to-close rules, the
count, focus handling, video policy, and layer registration are untouched —
this change moves the switching axis and nothing else.

## Risks / Trade-offs

- [A horizontal drag in the gallery could fight the reading pane's entry swipe
  underneath] → impossible by construction: the gallery is a fixed overlay
  covering the viewport with its own pointer handlers; while it is up, no
  event reaches the pane. The layer is also above the reader in `openLayers`.
- [Reverting the axis machine regresses horizontal behavior] → the revert
  lands on code that passed the full suite before the axis existed, and the
  reading-pane/row suites still exercise it; `npm test` green is the gate.
- [Readers of the previous release lose the up/down habit] → the feature is
  days old and never archived a stable contract; the spec delta records the
  replacement explicitly.
- [Swipe-left = next but `ArrowRight` = next reads inconsistent] → deliberate,
  per D1; each convention is the standard for its input medium.

**Verified on the emulator (task 3.2).** Real touch swipes left advanced and
right returned through every item, both ends bounced without switching or
closing, a vertical swipe switched nothing, and the system back action still
unwound gallery before reader. One platform observation outside this change's
scope: the debug APK sometimes dies seconds after launch with
`FORTIFY: pthread_mutex_lock called on a destroyed mutex` on the emulator's GL
threads (the mesa bridge) — native, flaky, present before this change, and a
restart starts cleanly.

## Migration Plan

None — a behavior swap inside an unreleased-in-practice feature; no data, no
schema, no compatibility surface. Rollback is the revert of this change's
commits.
