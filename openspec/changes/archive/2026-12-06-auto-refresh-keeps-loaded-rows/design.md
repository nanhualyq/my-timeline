## Context

See proposal.md for why. The mechanics that shape this design:

- Every trigger funnels through `refreshScope()` in `src/App.vue`; the only
  caller that is not reader-initiated is `dueRefresh()`, whose sole caller is
  `scheduledCheck()` (the 30 s timer). All other callers — list action,
  keyboard shortcut, pull gesture, feed/folder menus, force items, the
  summary's retry — are reader-initiated.
- The runner (`src/lib/refresh.ts`) is single-flight: a later trigger extends
  the run in flight, and `onDone` fires once for the merged run. `onDone`
  currently calls `reload()` whenever anything was fetched.
- `reload()` = `refreshCounts()` + `fetchWindow()` (replaces the whole loaded
  window with a fresh query) + `trackCursor()` + re-read of the open entry. In
  the default unread view the fresh query filters out rows that became read,
  which is what contracts the list under the reader.
- Run-scoped trigger state already lives at module level in `App.vue`
  (`scopeSkips`), so a per-run flag has a precedent.

## Goals / Non-Goals

**Goals:**

- A run that only the schedule touched never modifies the loaded rows, the
  cursor window, or the open entry.
- Counts (sidebar badges and the browsing-progress total) stay honest after
  every run, automatic or not.
- Any run a reader-initiated trigger has touched reloads exactly as today, so
  explicit refreshes keep their current meaning.

**Non-Goals:**

- Changing what a reader-initiated refresh does in the unread view (it still
  re-applies the filter and drops read rows; `bulk-mark-read` documents that
  lifecycle).
- Any change to sync-applied reloads, the refresh panel, the completion
  notification, or the Rust side.
- A "new entries" affordance for parked lists; the panel summary and the
  sidebar badges already report what a run stored.

## Decisions

### Origin is a per-run flag in `App.vue`, not a second runner

A separate automatic runner was rejected: it would break the single-flight
de-duplication and the one progress/summary story that `refresh.ts` exists to
provide. Instead `refreshScope()` gains an `origin` option (defaulting to
reader-initiated) passed only by `dueRefresh()`, and a module-level
`runManualTouched` flag mirrors the `scopeSkips` pattern:

- When `refreshScope()` starts a fresh run, the flag is set to whether *this*
  trigger is reader-initiated.
- When it extends a run in flight, the flag is OR-ed with this trigger's
  origin — an automatic extension never clears a reader's claim, and a
  reader's pull during an automatic run claims the run.
- `onDone` branches on the flag: untouched-by-reader → counts-only path;
  otherwise → today's `reload()`.

Defaulting to reader-initiated means a future trigger that forgets to declare
its origin gets today's behaviour (a reload), which is the safe direction.
The flag is reset only when a fresh run starts, so it cannot leak across runs.

### The counts-only path

Shares `reload()`'s counting helpers but never replaces a non-empty window:

1. `refreshCounts()` — sidebar badges for feeds, folders, and the global
   figures (unchanged from today's first `reload()` step).
2. `total.value = await countEntries(activeView(), scopeOf(selection.value))`
   — the browsing-progress total must stay the real count for the current
   view and scope (`entry-list-pagination` requires it), even though the rows
   beneath it do not move.
3. If `entries.value.length === 0`, fall through to `loadFirstBatch()`: an
   empty list has nothing to disturb, and without this a newly subscribed
   feed would keep showing "No entries." while its first entries arrive.

Explicitly skipped: `fetchWindow()` on a non-empty list, `trackCursor()`, the
`getEntry()` re-read of the open entry (re-reading could re-render the article
mid-read; the pane picks the entry up again on the next navigation), and the
vanished-folder selection guard (an automatic run cannot remove a folder —
removal happens through user actions and sync, which carry their own
reloads). Errors in the counts calls set `loadError` the way `reload()` does.

The panel, the summary, `lastCheckAt`, and the not-looking notification are
untouched: they are how a parked reader learns what the run stored.

### Manual-extends-auto reloads, and so does the reverse

`onDone` sees one merged run, so the flag is the whole truth: if any
reader-initiated trigger joined the run, the completion reloads.

Implementation note: `retryFailedFeeds()` bypasses `refreshScope()` — it
builds its own targets and calls the runner directly — so it must declare its
claim itself (`runManualTouched = true` beside the `scopeSkips` reset it
already performs). Without that line a retry after an automatic run would
quietly stay on the counts-only path, which the spec's reader-initiated list
(the summary's retry is named there) forbids.

## Risks / Trade-offs

- [A parked list never shows entries the run stored] → accepted by design:
  badges, the panel summary, and the background notification report them;
  navigation or an explicit refresh applies them. Spec'd as the contract.
- [An unread list can sit full of read rows while the badge reads zero] →
  rows already render as read in place between reloads today; the next
  navigation applies the filter (spec scenario). The badge is the honest
  figure.
- [Rows deleted by retention prune linger in a parked list] → clicking one is
  already handled by `replaceVanishedCursor()`; the next navigation clears
  them.
- [Header total grows while the rows under it do not] → deliberate: the total
  is spec'd as the view and scope's count, not the loaded-row count; it would
  be a lie to freeze it.
- [A future trigger forgets to declare its origin] → default is
  reader-initiated → reload, i.e. today's behaviour; only `dueRefresh()` opts
  into the automatic path.
- [The flag is mutable module state] → same precedent and lifecycle as
  `scopeSkips`; reset on fresh run start only, covered by tests for the
  extension cases.

## Migration Plan

None: frontend behaviour only, no data or schema changes, no rollout ordering
concerns. Rollback is reverting the change.
