## Why

The one-pane reading screen spends its top-left corner on a back arrow that duplicates the Android back button, so the most prominent control on the screen only repeats something the platform already does. The corner could instead answer the question a reader has while working through a backlog: how much is left in the list behind this screen.

## What Changes

- On a narrow viewport, the reading screen's back arrow is removed where the platform provides its own back action (Android), and the corner instead shows how many entries of the current selection are still unread (`12 unread`). Back navigation there is unchanged: the system back action already closes the reading screen and is already mirrored by the back stack.
- Where the platform provides no back action (a narrow window in the web build, a future narrow desktop window), the arrow stays: without it nothing on the screen would return a pointer-only reader to the list.
- The unread figure is the count for the current sidebar selection — the feed, the folder, or the global "All entries" library — so it matches the badge the reader saw before opening the entry, and it drops as entries are marked read on open.
- The new indicator is informational only: it is not a button and performs no action.
- On the Starred shelf, which has no unread concept, nothing is shown in that corner rather than a misleading count.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `mobile-shell`: the reading screen's action set no longer requires a visible control to return to the list where the system back action provides one; a new requirement states that the screen shows the current selection's remaining unread entries in place of the removed control, and that the control to return is still present where no system back action exists.

## Impact

- `src/components/ReadingPane.vue` — replace the narrow-only back control with the unread indicator; keep the back control for narrow layouts without a system back action; new prop carrying whether the platform offers one.
- `src/App.vue` — derive the current selection's unread count from data already loaded for the sidebar (`feeds`, `folders`, `counts`) and pass it, and the platform's back availability, to the reading pane.
- `src/lib/platform.ts` (new) — one shared Android predicate, replacing the copies currently inlined in `src/lib/opml-file.ts` and `src/lib/sync-file.ts`.
- Tests: `src/__tests__/narrowLayout.spec.ts` (the existing "offers the reading screen its own way back" case is scoped to platforms without a back action), plus a new `src/__tests__/platform.spec.ts`.
- No API, backend, or persistence changes; no new dependencies.
