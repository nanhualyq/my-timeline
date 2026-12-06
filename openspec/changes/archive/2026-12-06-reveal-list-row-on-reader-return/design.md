# Design: reveal-list-row-on-reader-return

## Context

See proposal.md for motivation. The pieces that shape the approach:

- The list and the reading screen are both always mounted; the narrow layout
  shows one at a time with `v-show` (`App.vue` template), so the list keeps its
  scroll position while hidden, and `scrollIntoView` on a row inside a
  `display: none` subtree is a no-op.
- `EntryList` already exposes `revealEntry(id)` → `scrollIntoView({block:
  "nearest"})`, and already watches `selectedEntryId` to reveal the row — but
  that watch runs while the list is hidden during reading, so it does nothing.
- `closeReader()` (the in-pane back control's handler, rendered only where the
  platform has no back action) reveals explicitly: `nextTick(() =>
  listRef.revealEntry(id))`.
- `closeTopLayer()` handles the Android Activity bridge (`__closeTopLayer`) and
  the mirrored history `popstate`. Its reader branch only flips `readerOpen`,
  so the reveal never runs — and on Android that branch is the *only* exit.
- `watch(narrow)` reconciles the narrow-only state when the breakpoint
  crossing happens; nothing reveals the list there either.

## Goals / Non-Goals

**Goals:**

- Every route by which the list becomes visible again while an entry is open
  reveals that entry's row — platform back, in-pane back control, breakpoint
  crossing — without a per-route call that future routes can forget.
- Keep the list's scroll position untouched when the row is already visible
  (the "list comes back where the reader left it" behavior).

**Non-Goals:**

- Changing the reading screen's exit routes, back-layer unwinding, or the
  decision to hide the in-pane back control where the platform has one.
- Scrolling to a centered or remembered offset; `block: nearest` (visible, not
  centered) is what the spec asks for.
- Desktop/wide-layout cursor behavior beyond the breakpoint crossing — the
  wide layout's list is always visible and `EntryList`'s cursor watch already
  keeps the cursor row in view there.

## Decisions

### One visibility watcher, not a reveal call per exit route

**Chosen:** derive the list's visibility (`!narrow || !readerOpen`) and watch it
in `App.vue`. On a transition to visible with `selectedEntryId !== null`, run
`nextTick(() => listRef.revealEntry(id))`. `closeReader()`'s bespoke reveal call
becomes redundant and is removed; `closeTopLayer()` keeps closing only state.

**Why:** the bug exists precisely because the reveal was attached to one exit
route instead of to the invariant "the list reveals the selection whenever it
becomes visible". A watcher covers the two known hidden routes (system back,
breakpoint crossing) and any future one — an entry vanishing under retention, a
new dialog route — with no call site to remember. It also makes the breakpoint
crossing and the back path the same code instead of two copies.

**Alternative considered:** reuse `closeReader()` from `closeTopLayer()`'s
reader branch and add a separate reveal to `watch(narrow)` (what was sketched
during exploration). Smaller diff, but it is two call sites again, and
`closeReader()` — a function whose job is "leave the reading screen" — would
keep doing double duty as the reveal trigger. Rejected: same class of bug
waiting to happen.

### Timing: reveal after the render, not after the state flip

The watcher must wait for the `v-show` patch to land; `scrollIntoView` on a
still-hidden row is a silent no-op, which is how this bug hid in plain sight.
The callback therefore wraps the reveal in `nextTick`, same as `closeReader()`
does today. `flush: "pre"` or `"post"` both work with the `nextTick` wrapper;
tests must assert the reveal actually happened (recorded `scrollIntoView` calls)
rather than that the handler ran.

### Idempotence is free

`scrollIntoView({block: "nearest"})` does nothing when the row is already
visible, so a reveal that fires when it did not need to (list already visible,
row in view) is unobservable. No guard beyond "there is a selection" is worth
the branch.

### Verification on a real device, not only jsdom

jsdom performs no layout, so the existing tests only prove the *request* was
made for the right row. The Android route has never executed the reveal on a
real WebView at all — the button route it mirrors was only ever tested in
jsdom. One task therefore verifies on the emulator over CDP that returning via
the system back actually moves the list's scroll (`getBoundingClientRect` of
the row inside the scroll port), following the AGENTS.md adb + CDP route.

## Risks / Trade-offs

- [The watcher fires before the DOM shows the list, so the reveal silently
  no-ops] → wrap in `nextTick`; the back-route tests assert recorded
  `scrollIntoView` calls for the exact row, which fails if the timing is wrong.
- [`scrollIntoView` scrolls the document instead of the list port on the real
  WebView] → the list is its own scroll port inside a 100vh app shell, and the
  same call already works for the in-pane route by construction; the emulator
  CDP task checks the row's rect against the port to confirm.
- [Double reveal (visibility watcher + `EntryList`'s cursor watch)] →
  `block: nearest` is a no-op when visible; no ordering requirement between the
  two.
- [Wide-layout behavior changes for keyboard users] → the watcher only fires
  on a visibility *transition*; on the wide layout the list never transitions,
  so `j`/`k` behavior is untouched (`keyboard-navigation` is unaffected).

## Migration Plan

None — a client-side behavior fix that ships with the next build; no data,
schema, or API changes. Rollback is the previous build.

## Open Questions

None.
