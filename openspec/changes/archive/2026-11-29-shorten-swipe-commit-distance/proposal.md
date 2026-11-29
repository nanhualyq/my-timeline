## Why

Every touch gesture in this app commits at the same distance — 40% of the
surface's width, clamped to 72..160 px — even though the actions behind those
gestures are not equally costly to get wrong. On a 411 px phone that asks for a
160 px (about 4 cm) drag to turn a page, and the reading pane gives no visual
feedback at all while that drag is happening, so the reader drags blind and the
entry changes without warning.

The effort and the collision-with-scrolling are separate problems, and only one
of them is real. Whether a gesture belongs to us is decided in the first ~10 px
by the direction lock; the commit distance is decided afterwards, once the
browser can no longer scroll. Shortening it therefore does not make vertical
scrolling any harder to reach — it only removes the distance that was quietly
also acting as a filter against a mis-claimed drag committing.

## What Changes

- Gestures commit at a distance chosen by **what the action costs**, not by the
  surface width alone:
  - reading pane next / previous entry: short (~64 px, a finger-scale distance
    rather than a screen-scale one, so a tablet does not demand a longer flip);
  - row drag left (star / unstar): short (~72 px, the narrowest that still shows
    a legible `Unstar` panel);
  - row drag right (mark the rendered entries above read): unchanged at the
    current width-derived distance, because it is the only gesture here that
    reflows the list and loses the scroll position.
- A drag that has passed its own direction's threshold reports itself as armed,
  so the row panel can show "this release would commit" as a distinct state.
- The reading pane shows the direction a swipe would commit — a hint that fades
  in with the drag's progress and becomes solid once releasing would switch —
  so the pane stops being the one gesture with no feedback at all.
- The reading pane's reserved edge gutter drops from 64 px to the row default of
  32 px: with a shorter commit distance it is no longer worth 31% of the
  start zone on a phone.
- **Not** changing: the axis lock, the direction ratio, the edge gutter of rows,
  `touch-action: pan-y`, the tap / long-press / pull-to-refresh vocabulary, or
  any commit distance that already matches its action's cost.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `touch-gestures`: the commit threshold stops being one width-derived number
  applied to every gesture and becomes a property of the action; and the
  reading-pane swipe gains a requirement to show the entry it would switch to
  before it commits, which it currently does not have (only row drags do).

## Impact

- `src/lib/gestures.ts`: `DragState.commitAt` becomes per-direction, a per-gesture
  commit distance becomes an option, and the composable exposes an `armed`
  direction alongside the existing offset.
- `src/components/EntryList.vue`: passes the two row distances, renders the
  armed state of the revealed panel.
- `src/components/ReadingPane.vue`: consumes the drag offset and armed direction
  for the new hint; gutter reduced to the row default.
- `src/__tests__/gestures.spec.ts`, `src/__tests__/touchGestures.spec.ts`:
  thresholds are asserted there today and the per-direction asymmetry needs
  cases of its own.
- No Rust, no data model, no persistence, no new dependency. The change is
  confined to the touch layout; a pointer layout never claims a drag, so nothing
  observable changes there.
