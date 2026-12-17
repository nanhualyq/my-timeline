## Context

The entry list is a scroll port (`ul.entries`) inside a flex column, and the
pull gesture exists only where there is no refresh button to press — the
one-pane, touch layout. Today the list snaps back to rest the instant the
finger leaves, and the only report of a run is the refresh panel, which opens
after a delay, opens only when a run actually starts, and does not open at all
when the gesture found nothing due. The empty list is one `<li>` whose text
was "No entries."

See proposal.md for why. The requirements are in the change's deltas for
`touch-gestures` and `entry-list-empty-state`.

## Goals / Non-Goals

**Goals:**

- One number drives both halves of the pull's feedback, so the words and the
  list's position can never disagree.
- The empty list distinguishes the empties the application can actually be in,
  using facts the container already has, and offers exactly one action.
- Feedback that survives the awkward cases: a pull that starts no run, a run
  that settles before the state that asked for it is checked.

**Non-Goals:**

- Changing what the refresh panel reports, or when it opens.
- A loading state for the first batch (the list still shows its empty message
  while the first batch is in flight, as it did before).
- Any pull on a wide layout, where the header's refresh button is present.

## Decisions

**The feedback lives in a slot behind the list, sized by the same value that
moves the list.** An absolutely positioned box at the top of the list's own
wrapper carries the words, and the list's `transform: translateY(...)` and the
box's `height` are the same computed value (`pullVisible`). Alternatives
considered: an in-flow bar above the rows, which pushes the rows down and jumps
back when it disappears; and a toast, which competes with the refresh panel
that already reports the run. With one number the box is exactly the gap the
pull opens, so the words are always centred in what the reader can see — at a
20 px pull and at the 96 px cap alike.

**The list's own state, not the finger's, owns the slot after release.**
`pullRefreshing` lives in `App.vue`, because only the container knows whether
`refreshScope` started a run and when that run settles (`onDone`). The list
renders it. Holding the slot open instead of snapping back is what says the
gesture was heard; the alternative — watching `busy` inside the list — cannot
see the case where no run starts at all.

**A gesture that starts no run still gets a bounded answer.** `refreshScope`
returns `false` when nothing is due (or there are no feeds), and then no
`onDone` will ever clear the state, so the acknowledgement timer clears it
after 600 ms. The panel that explains *why* nothing was due is a separate,
slower report; for an empty library there is no panel at all.

**The empty list reads two facts the container already has.** `hasFeeds` and
`librarySize` arrive with the counts in one `Promise.all`, so they cannot
disagree with each other. The list cannot infer these from the rows it was
handed: an unread view with no rows is a library that has been read *or* one
that was never filled, and `total` is the filtered total, which is 0 in both.
Alternatives considered: a single "is the library empty" flag, which loses the
distinction between "no subscriptions" and "subscriptions with no articles";
and letting the list ask the backend itself, which would put data loading in a
presentational component.

**The list paints over its own feedback.** The slot sits behind the rows, so
`.entries` needs `position: relative; z-index: 1` and an opaque background —
an absolutely positioned sibling otherwise paints above a non-positioned block,
and the rows are not fully opaque themselves (the empty state and the sentinel
have no background of their own). Verified in a real browser rather than
assumed: `elementsFromPoint` over the slot returns `.entries` before
`.pull-hint`, and the hint's text sits above `.list-body` in the gap.

**The two halves move as one, except while the finger owns them.** Both the
list and the box get the same 200 ms `ease-out` travel; the class `following`
turns that off while the gesture is claimed, because a transition on a value
that tracks the touch is lag, not feedback. `visibility` is transitioned with
the same duration so the words do not vanish a frame before the list that was
covering them has moved.

**One action, chosen where the four empties are chosen.** The message and its
action come from the same conditions, so they cannot contradict each other; the
action is emitted (`openSettings`, `setView`, `refreshAll`) rather than the
list performing it, and is disabled while `busy`.

## Risks / Trade-offs

- [The list is translated while a refresh runs, so its last rows are clipped
  by the 56 px slot.] → Temporary and bounded; the progress footer sits
  outside the scroll port, and the list returns to rest the moment the run
  settles. The pull itself has always clipped the bottom the same way.
- [`min-height: 100%` on the empty block resolves against the flex item.] →
  If a browser refuses to resolve it, the block falls back to sitting at the
  top of the column; nothing else depends on the centring, and the wide and
  narrow layouts were both measured in Chromium.
- [`pullRefreshing` could be stuck on if a run settles between `start()` and
  the check that follows it.] → The acknowledgement timer bounds it, and
  `onDone` clears it; the inverse — a run still live — is the case that
  returns early and waits for `onDone`.
- [The words are a live region, so a screen reader may announce the gesture's
  progress.] → The box is `visibility: hidden` at rest, so nothing is in the
  reading order until the gesture actually starts, and it is announced as one
  change rather than per frame.
- [The empty state's action opens Settings on a layout where the reader may
  not expect a dialog.] → Settings is the single settings entry point the
  sidebar already offers on every layout, and it is where the subscription
  form lives.

## Migration Plan

Frontend only; no data, schema, or backend change. Rollback is reverting the
commit — the previous behaviour (a bare "No entries." line and a snapping
list) is fully described by the specs this change modifies.

## What implementation found

- `createRefreshRunner().start()` reuses a finished run when every target it
  covers was already fetched by that run: `Run.add` reports 0 fresh targets and
  `pump()` returns immediately on a finished run, so neither `onStart` nor
  `onDone` fires. A pull taking that path would leave the indicator up
  forever. The check is therefore `started && refreshRunner.isRunning()`, not
  `started` alone.
- In tests, `vi.useFakeTimers({ shouldAdvanceTime: true })` *before*
  `mountApp()` hangs the worker: the mount's `flush()` awaits `setTimeout(0)`
  and the auto-advance never runs while the mount is what is blocking. Enable
  fake timers after the mount and before the gesture.
- jsdom serialises `transform` and `height` through `cssText`, so the position
  of the list and of the box can be asserted from the `style` attribute; the
  paint order cannot, and was checked in Chromium instead.

## Open Questions

None.
