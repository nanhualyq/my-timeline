## Why

The gallery's item switching was built vertical (drag up/down, arrow keys
up/down) as originally specified, but the reader wants the horizontal
vocabulary instead: it matches the reading pane's own entry swipe — leftward
is the next one — and the universal carousel convention, so one direction
scheme now teaches both surfaces.

## What Changes

- The gallery's touch switch becomes horizontal: dragging left shows the next
  item, dragging right the previous, with the same direction lock and the same
  bounce at the ends. Vertical drags in the gallery switch nothing.
- The gallery's arrow keys become `ArrowRight` (next) and `ArrowLeft`
  (previous), doing nothing at the ends; `ArrowUp` and `ArrowDown` no longer
  act.
- The vertical drag machinery built for the previous change (`useVerticalDrag`
  and the axis generalization it needed in the drag machine) is removed: the
  gallery now shares `useHorizontalDrag` with the reading pane, and the machine
  returns to being horizontal-only.

## Capabilities

### New Capabilities

- (none)

### Modified Capabilities

- `media-gallery`: "A vertical drag switches items" becomes a horizontal drag
  with left/right directions, and "A hardware keyboard drives the gallery"
  becomes `ArrowLeft`/`ArrowRight`.

## Impact

- `src/components/MediaGallery.vue`: the drag hook, the commit directions, the
  stage's translation axis, and the keydown handler.
- `src/lib/gestures.ts`: delete `useVerticalDrag` and the vertical/axis types;
  simplify `useHorizontalDrag` back to the horizontal-only machine.
- Tests: `gestures.spec.ts` (vertical suites removed), `mediaGallery.spec.ts`
  (horizontal drags), `keyboard.spec.ts` (arrow keys).
- Specs: one delta file on `media-gallery`; no other capability's requirements
  move — the keyboard-navigation delta was deliberately written without naming
  which arrows the gallery uses.
