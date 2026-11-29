## Context

See `proposal.md` — Why, for the motivation. What shapes the approach:

- `src/lib/gestures.ts` already separates the meaning of a finger's samples
  (`beginDrag` / `resolveDrag` / `dragIntent` / `releaseDrag`, pure, no DOM) from
  the Pointer Event plumbing (`useHorizontalDrag`). The commit distance is a
  single number computed at touch-down by `commitDistance(width)` and carried in
  `DragState.commitAt`.
- There are three gestures on one axis with three different costs: the reading
  pane's previous / next (reversible by swiping back), a row's leftward star
  toggle (reversible by dragging again), and a row's rightward "mark the
  entries above read" (reflows the list; in an unread view `applyBatchRead` calls
  `startOver()`, so the reader loses their scroll position; it does arm a
  three-second undo, but only the reader who is still looking at the list can
  use it).
- `ReadingPane` consumes only `onPointerDown` from the composable — `offset` and
  `activeKey` are discarded — so a swipe there currently moves nothing on screen
  for its whole 160 px on a 411 px viewport, then switches entry.
- The reading pane reserves `gutter: 2 * 32`, i.e. 64 px from each screen edge;
  on a 411 px viewport that leaves 283 px of start zone, 69% of the width.
- `markAboveLabel()` renders a sentence ("Mark 12 entries above read", roughly
  130 px at the panel's 0.8rem), while the row is tracked 1:1 with the finger
  and only the strip the surface has moved away from is visible.

## Goals / Non-Goals

**Goals:**

- The effort a gesture demands is a property of the action, expressed once per
  call site and inert everywhere else.
- A reader can tell, while still holding the finger down, whether releasing will
  commit — for both directions on a row and for the reading pane.
- The touch vocabulary, the axis lock and every existing guarantee about
  scrolling, tapping, long-pressing and pulling are untouched.

**Non-Goals:**

- Velocity / flick commits. Deferred; see Decisions.
- Naming the neighbouring entry in the reading pane's hint. It would need new
  props threaded from `App.vue` and is worth doing only if the hint alone proves
  not to be enough.
- Removing the swipe in favour of the long-press menu and the pane's `‹ ›`
  buttons. Both already satisfy the discoverability requirement, but the change
  is meant to make the swipe cheap, not to retire it.
- Any change to the pointer layout. A pointer never claims a drag, so nothing
  observable there changes.

## Decisions

### Per-direction commit distances, not one smaller number

`DragState.commitAt` becomes `{ left: number; right: number }` and
`useHorizontalDrag` takes an optional `commit: (width: number) => { left; right }`,
defaulting both directions to `commitDistance(width)`. `releaseDrag` compares
`Math.abs(dx)` against the entry for `dragIntent`'s direction.

```
                       today        after
reading pane  left/right  160 px    64 px
row           left  (star) 160 px    72 px
row           right (mark) 160 px    160 px   unchanged
```

Why the numbers are what they are:

- 64 px for navigation is deliberately a finger's scale, not the surface's. A
  page flip should not cost more on a tablet than on a phone, and the reading
  pane has no panel whose width would constrain it.
- 72 px for the star is the narrowest distance that still reveals a legible
  panel: `Unstar` at 0.8rem plus the panel's `0 1rem` padding is about 64 px, and
  the trailing panel right-aligns its text, so the label is the first thing
  revealed.
- 160 px on a phone for "mark above" is `commitDistance`'s ceiling, and it stays.
  The alternative — shortening it — was rejected because the strip revealed at,
  say, 72 px cannot show the sentence that makes the action trustworthy, and
  because getting it wrong is the one mistake here that costs the reader their
  place in the list.

The naive fix — lowering `COMMIT_RATIO` — was rejected: the distance is doing
three jobs at once. It is the commit threshold, it is the width of the revealed
panel (the row tracks the finger 1:1), and it is the filter that keeps a
mis-claimed drag from ever committing anything. Only the first is what we want
to change, and it is the only one that can be changed in isolation.

### Asymmetric thresholds are made legible rather than avoided

Two thresholds on one axis would read as "sometimes it doesn't work" without a
signal, so the state machine gains `armed(state): DragDirection | null` — the
direction whose threshold the travel has reached — and the composable exposes it
as `armed: Ref<DragDirection | null>`. The row's revealed panel gets an `armed`
class that fills in; the reading pane's hint goes solid. A reader who pulls
120 px intending to mark the entries above sees an outline that has not filled
and learns the gesture is not ready without being told a number.

### The reading pane gets an overlay, not a slid article

Three forms were considered: sliding the article with a neighbouring card
behind it (most like a page turn, needs the neighbour's title threaded from
`App.vue` and a non-scrolling wrapper around the scroll port); sliding nothing
and showing a directional hint; and a small parallax on the header only.

The hint overlay wins because it needs no new props, cannot interact with the
`overflow-y: auto` scroll port (a translated scroller is a compositing and text
rendering hazard), and communicates the same two facts — which way, and whether
it is ready. It is `aria-hidden` and `pointer-events: none`: it is a picture of
the gesture, and the header's `‹ ›` buttons are what a screen reader uses.

The hint is only shown for a direction in which a neighbour exists. Swiping with
no entry in that direction shows nothing rather than a rejected-looking
indicator — the header's own buttons already communicate the end of the list, and
the commit is a no-op either way.

### The reading pane's edge gutter returns to the row default

`gutter: 2 * 32` becomes the default 32. The reserved strip exists so a swipe
does not swallow the system back gesture, and Android's back-gesture inset is
about 20 dp; 32 px covers it with margin, which is exactly the argument the rows
already use. Doubling it was affordable when the commit distance was 160 px and
the gesture was rare; with a 64 px commit it would be the largest cost in the
gesture.

### Velocity commits stay out

A flick — commit when horizontal speed exceeds a threshold and a minimum
distance — would deliver most of the same feel and is the industry-standard
mechanism. It is not part of this change because it needs a sampling window with
timestamps, an estimator that behaves under coalesced pointer events, and its own
tests, while the shorter distance already produces the intended effort. It also
composes cleanly later: it would enter `resolveDrag`/`releaseDrag` via the sample
the machine already receives, with no change to the options this change adds.

## Risks / Trade-offs

- [A mis-claimed drag now commits at 64–72 px where it used to need 160] →
  The axis lock is untouched, so a mostly-vertical movement is still never
  claimed, and the two actions that got shorter are reversible in place. The one
  costly action keeps the long distance. If mis-claims are observed on a device,
  the follow-up is a revocable claim (drop the claim when vertical travel
  overtakes horizontal after the drag was taken), which is a smaller change than
  raising the distance again.
- [Two thresholds on one axis feel inconsistent] → the armed state above; the
  revealed panel is already the place the reader looks during a drag.
- [jsdom reports `getBoundingClientRect().width` as 0, so `commitDistance` falls
  to its 72 px floor there] → any test asserting the rightward row gesture does
  *not* commit at a short distance must give it a real width by stubbing
  `getBoundingClientRect`, or it will pass for the wrong reason. The reading
  pane's fixed 64 px is unaffected.
- [The hint overlay is easy to leave visible] → it is derived from the drag's own
  offset and cleared by the same `reset()` that every other end-of-drag path
  uses, including `pointercancel`, which is what a claimed vertical scroll sends.

## Device verification

Driven over CDP on the Android emulator (viewport 411 x 914 CSS px, rows 120 px
high) with `Input.dispatchTouchEvent`, coordinates read from
`getBoundingClientRect()`. What the run confirmed, and the two things it
taught:

- A 90 px leftward row drag arms the star panel and stars the entry — under the
  previous width-derived 160 px it would have been cancelled.
- The same 90 px rightward drag reveals "Mark 1 entry above read" with no armed
  state and commits nothing; 185 px arms it and commits, marking exactly the two
  entries above.
- The reading pane's hint appears at 40 px (a third of the way, `opacity 0.74`)
  and withdraws on release; at 110 px it is armed and the entry switches.
- A rightward swipe toward a direction with no neighbour draws nothing at all,
  as decided.
- Vertical drags — 300 px up inside a 3183 px article, 250 px up inside the list
  — scroll and produce no hint and no claim.
- A swipe starting at x = 20 is refused, and the same swipe from x = 60 commits:
  the reduced 32 px gutter still covers the system back gesture.

Two notes for whoever repeats this:

- **A long rightward drag in the Unread view really is the disruptive one.** The
  run marked two entries read and the list refilled from 20 rows to 18 with the
  scroll position gone. That is the behaviour the long distance protects, and it
  is worth re-reading before anyone proposes shortening it.
- **`http://10.0.2.2:<port>` did not reach a host-side `python -m http.server`
  on this emulator** — `add_feed` timed out and the WebView's own `fetch`
  failed. `adb reverse tcp:8899 tcp:8899` plus `http://127.0.0.1:8899/rss.xml`
  worked and is the more reliable route here.

## Migration Plan

None. No persistence, no protocol, no data shape. Rolling back is reverting the
thresholds and deleting the hint; nothing written by the application depends on
this.
