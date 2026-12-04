## Why

Every bulk refresh in the reader is gated by each subscription's minimum
interval, so a reader who wants the whole library fetched *now* — after fixing
a source, after coming back from travel, when a folder should simply be caught
up — can only wait out the intervals one by one. The gate already exists as a
flag (`gate: false`) that a single subscription's row menu uses; the menus just
never offer it for a scope.

## What Changes

- The folder's row menu gains a **Force refresh folder** item beside the
  existing **Refresh folder**, which fetches every feed in the folder
  regardless of its minimum interval.
- The **All entries** row's menu gains a **Force refresh all** item, fetching
  the whole library regardless of intervals. That row's menu is currently
  rendered only while the library holds unread entries, because its only action
  was "Mark all as read"; it now becomes always available, since the force
  action is useful with nothing unread.
- **BREAKING (behavior)**: a single subscription's row-menu **Refresh** stops
  bypassing the interval. It becomes a normal, gated refresh, and a separate
  **Force refresh** item on the same menu keeps the old "fetch this one now"
  behavior. The reader who wants an ungated fetch now says so explicitly, the
  same way a folder or the whole library does.
- Every other trigger — the list's **Refresh all** action, its keyboard
  shortcut, the pull gesture, and the schedule's timer — stays normal and
  unaffected. Force exists only as an explicit menu choice; no trigger gains a
  mode, and the timer never force-fetches.
- The refresh run itself is unchanged: concurrency, the per-host request gap,
  rate-limit backoff, and per-run de-duplication apply identically to a forced
  run. Force lifts only the interval gate.
- The refresh panel reports a forced run with no skipped feeds, since a forced
  run has none; the existing summary and retry behaviour is untouched.

## Capabilities

### New Capabilities

- None.

### Modified Capabilities

- `feed-refresh`: the rule for which refreshes are gated by a subscription's
  minimum interval changes — bulk refreshes gain menu-selectable force
  variants, and a single subscription's row-menu refresh moves from ungated to
  gated-with-a-force-alternative. The All entries menu's availability rule
  changes as well.
- `rss-reader`: the feed row's menu contents gain "Force refresh" beside
  "Refresh".
- `feed-folders`: the folder row's menu contents gain "Force refresh folder"
  beside "Refresh folder".

## Impact

- `src/App.vue`: `refreshScope`'s `gate` option gains more callers;
  `doRefreshOne` loses its unconditional `gate: false`; force variants of the
  folder and whole-library refreshes are added; the new menu events are wired.
- `src/components/Sidebar.vue`: three menu arrays gain items, the feed and
  folder refresh events carry a force flag, and the All entries `RowMenu`'s
  `v-if` on unread count is removed.
- `openspec/specs/rss-reader/spec.md` and `openspec/specs/feed-folders/spec.md`:
  the menu-content enumerations gain the force items (deltas in this change).
- `src/lib/refresh.ts`, `src-tauri/src/*`: unchanged. The interval gate lives
  entirely in the frontend; the backend never checks it.
- `openspec/specs/feed-refresh/spec.md`: the gating requirement and its
  scenarios are rewritten (delta in this change).
- Tests: `src/__tests__/refreshInterval.spec.ts` (the single-feed scenario
  inverts), `src/__tests__/sidebar.spec.ts` and
  `src/__tests__/touchGestures.spec.ts` (menu item lists gain entries).
