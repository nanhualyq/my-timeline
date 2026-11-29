## Why

A library holds feeds that publish on wildly different rhythms. A news site posts
every ten minutes; a personal blog posts twice a year; a comic updates on
Mondays. One global refresh interval cannot serve all of them: set it short and
the application asks a dormant site for content it does not have several times an
hour, set it long and the fast feeds arrive stale.

The schedule's interval is also the one setting nobody can predict the effect of,
because it is simultaneously "how often the application looks for work" and "the
shortest gap between two fetches of any feed". Those are two different questions,
and only the second one is the reader's business: the first is an implementation
detail of a timer.

## What Changes

- A feed gains a **minimum interval**: the shortest gap allowed between two
  fetches of that feed. Every feed starts at **one hour**.
- The interval is edited in the feed's edit dialog as a **number plus a unit**
  (hour, day, week, month, year), next to the custom title and the folder.
- The interval is **shared state**: it travels in the sync document like a feed's
  custom title or folder assignment, resolved on merge by the same
  last-edit-wins counter.
- The schedule's **interval control is removed** from Settings. What remains is
  the on/off switch for automatic updating and the time of the last check. The
  application keeps checking every minute; which feeds a check fetches is decided
  by each feed's own minimum interval.
- **BREAKING** (behavioral): a manual bulk refresh — the list's refresh action,
  its keyboard shortcut, a folder's refresh, the pull gesture — no longer
  refetches feeds that are inside their minimum interval. Skipped feeds are
  reported rather than silently dropped. A single feed's explicit refresh and the
  retry of failed feeds are NOT gated.
- The triggers that fetched on arrival (returning to the foreground) are removed;
  a check runs on its timer while the application is visible, and never in the
  background.

## Capabilities

### New Capabilities

None. The interval belongs to the subscription model the existing capabilities
already describe.

### Modified Capabilities

- `feed-refresh`: the schedule's interval becomes each feed's own minimum
  interval; a check and a bulk refresh both honour it; the arrival triggers are
  removed and the skipped feeds are reported.
- `settings`: the refresh section loses its interval control and keeps the switch
  plus the last-check statement.
- `rss-reader`: the feed edit dialog gains the minimum-interval control and its
  default.
- `sync-document`: a feed record carries the minimum interval as an
  independently settable value.
- `mobile-shell`: returning to the foreground no longer refreshes anything; the
  narrow layout keeps its manual refresh actions and its non-blocking report.

## Impact

- **Database**: two columns on `feeds` (`min_interval_minutes`, backfilled to 60,
  and `min_interval_ctr`), added through the existing column-migration list.
- **Sync**: `FeedRecord`, `project`, `import`, and `merge`; the document version
  stays at 1 because the new fields are optional and unknown fields are ignored.
- **Rust commands**: one new command that sets a feed's interval (and raises the
  shared counter); the schedule settings lose their interval and its validation.
- **Frontend**: `src/lib/refresh.ts` (due predicate and its callers),
  `src/App.vue` (the schedule tick, target collection, the removal of the
  foreground trigger, the skipped-count report), `src/components/FeedEditDialog.vue`,
  `src/components/SettingsDialog.vue`, `src/components/RefreshPanel.vue`,
  `src/api.ts`.
- **Tests**: `src/__tests__/resumeRefresh.spec.ts` is replaced by tests for the
  due predicate and the skipped report; the feed fixtures in the frontend suites
  and the sync documents in the Rust tests gain the new field.
- **Specs**: `feed-refresh`, `settings`, `rss-reader`, `sync-document`,
  `mobile-shell`.
