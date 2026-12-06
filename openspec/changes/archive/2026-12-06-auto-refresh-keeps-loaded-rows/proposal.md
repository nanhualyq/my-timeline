## Why

The scheduled refresh shares one completion path with every reader-initiated
trigger, so each automatic run re-queries the loaded window. In the default
unread-filtered list that re-query drops every row the reader has already read,
the list contracts, and the scroll position lands on different content — the
reader loses their place roughly every 30 seconds while reading. The list should
only change when the reader asks it to (or navigates); an automatic fetch is a
background catch-up, not an instruction to rebuild the view.

## What Changes

- A refresh run that only the schedule's automatic check started SHALL no longer
  reload the entry list: no refetch of the loaded window, no cursor re-track, no
  re-read of the open entry. It refreshes only the sidebar counts (feeds,
  folders, global) and the browsing-progress total for the current view and
  scope.
- The loaded rows stay exactly as they are — including rows that have become
  read since they were loaded — until the reader navigates (selection or view
  change), explicitly refreshes (list action, keyboard shortcut, pull gesture,
  per-feed/folder menu, force item, retry), or a sync applies library changes.
- A run that any reader-initiated trigger has touched — including one that
  extends an automatic run already in flight — keeps today's behaviour and
  reloads on completion, because the reader asked for fresh rows.
- Empty-list exception: when the list holds no rows at all, an automatic run
  loads the first batch as before; there is nothing to disturb.
- Reader-initiated refreshes, the refresh panel, the completion notification,
  and sync-applied reloads are unchanged.

## Capabilities

### New Capabilities

<!-- none -->

### Modified Capabilities

- `entry-list-pagination`: an automatic refresh SHALL NOT modify the loaded
  rows while still keeping the browsing-progress total honest; the existing
  "new entries appear above" behaviour of a refresh is re-scoped to
  reader-initiated refreshes.

## Impact

- `src/App.vue`: the refresh trigger plumbing (`refreshScope` callers,
  `scheduledCheck`/`dueRefresh`) records the run's origin, and the runner's
  `onDone` splits into a counts-only path (automatic) and today's `reload()`
  (anything the reader touched).
- `src/__tests__/app.spec.ts` (and the refresh-related specs): new coverage for
  the split — automatic runs leave rows and the open entry alone, manual runs
  still reload, an automatic run extended by a manual trigger reloads.
- `openspec/specs/entry-list-pagination/spec.md`: delta applied when the change
  is archived.
- No Rust, database, sync, panel, or notification changes.
