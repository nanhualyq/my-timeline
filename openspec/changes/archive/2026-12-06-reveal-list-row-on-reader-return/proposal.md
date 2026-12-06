# Proposal: reveal-list-row-on-reader-return

## Why

On Android, the system back action is the reading screen's only exit — the pane
deliberately renders no back control where the platform provides one — and that
route returns to the entry list at its old scroll position. If the reader
swiped through entries while reading, the entry last read lies outside the
visible rows, so the list comes back looking like it lost its place.
`mobile-shell` already requires the open entry to be brought into view "by any
of the routes the platform offers"; only the in-pane back control, which Android
never renders, performs the reveal. The same symptom appears when the viewport
crosses back to the wide layout while an entry is open: the list reappears with
a stale scroll position and no reveal.

## What Changes

- The system back route that closes the reading screen (the Android Activity
  bridge and the mirrored history `popstate`) performs the same reveal as the
  in-pane back control: once the list is on screen, the entry last read is
  scrolled into view (`block: nearest`), leaving the list's scroll position
  alone when the row is already visible.
- Crossing from the narrow layout to the wide layout while an entry is open
  reveals that entry's row in the list as it becomes visible again.
- Tests assert the reveal on both back routes (Activity bridge and history
  `popstate`) and on the breakpoint crossing, alongside the existing in-pane
  back control tests.

No breaking changes.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `mobile-shell`: "The reading pane is a separate screen on narrow viewports"
  currently scopes bringing the open entry into view to returning from the
  reading screen. The requirement gains explicit coverage of every route by
  which the list becomes visible again while an entry is open — the platform
  back action and the viewport crossing back to the wide layout.

## Impact

- `src/App.vue` — `closeTopLayer()`'s reader branch and the breakpoint
  watcher (`watch(narrow)`).
- `src/__tests__/narrowLayout.spec.ts` — android back bridge and `popstate`
  back-navigation tests gain reveal assertions; the reveal-stub pattern
  already exists in `src/__tests__/touchGestures.spec.ts`.
- No Rust, backend, API, or data changes.
