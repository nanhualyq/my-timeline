## Context

See `proposal.md` for motivation. The constraints that shape the approach:

- Every fetch already goes through one frontend runner (`src/lib/refresh.ts`) that
  decides which feeds, in what order, and how many at a time; the Rust command
  `refresh_feed` fetches exactly the feed it is given and re-reads no policy.
- The only existing due predicate is `isDue(target, intervalMinutes, now)` with a
  jitter of up to a minute derived from the feed id, called from
  `dueTargets(targets, intervalMinutes, now)`.
- `last_fetched_at` is written by `set_feed_fetch_result` on success *and* on
  failure, and is never shared.
- The schedule is `{enabled, interval_minutes}` in `app_meta`, device-local.
- Feed fields that are shared carry an ordering counter and travel in the sync
  document as `FeedRecord`; the merge rule is "higher counter wins", and the
  document version is 1 with unknown fields tolerated.

## Goals / Non-Goals

**Goals:**

- One place to answer "may this feed be fetched now?", used by every trigger that
  is not an explicit single-feed fetch.
- A stored value that survives a copy to another installation and merges under
  the same rule as a custom title.
- A form control whose value round-trips exactly through the storage.

**Non-Goals:**

- Changing host pacing, rate-limit backoff, de-duplication, or the shape of a run.
- Changing what `refresh_feed` does, or enforcing the interval in Rust.
- Sending `last_fetched_at` through the sync document.

## Decisions

### The interval lives on the feed row, in minutes only

`feeds.min_interval_minutes INTEGER NOT NULL DEFAULT 60`, plus
`feeds.min_interval_ctr INTEGER NOT NULL DEFAULT 0`, added through
`COLUMN_MIGRATIONS`, with a one-time
`UPDATE feeds SET min_interval_minutes = 60 WHERE min_interval_minutes IS NULL`.

The unit exists only in the form. Storing `(value, unit)` was rejected because a
shared field needs exactly one ordering counter: two columns would either share a
counter (and merge half an edit) or carry two (and let "value" win while "unit"
loses, producing a combination nobody typed). Storing the interval as text
(`"1d"`) was rejected for the same reason plus parsing.

Because the conversions are fixed — hour 60, day 1440, week 10080, month 43200
(30 days), year 525600 (365 days) — every `(n, unit)` the form can produce
decomposes back to itself by taking the largest unit that divides the stored
minutes evenly, in the order year, month, week, day, hour. A stored value no unit
divides evenly is displayed in hours, and the form refuses to save a value
shorter than one hour.

### "Never fetched" is due, unconditionally

The interval is a floor on how often a feed may be fetched, so it can only apply
to a feed that has a fetch record. `last_fetched_at === null` therefore means due,
whatever interval the feed carries. This is what makes a newly added subscription
and a subscription arriving from a sync document get fetched.

### The predicate is evaluated where targets are collected

`isDue` becomes per-target (`target.minIntervalMinutes`), the second argument
carrying the whole-library interval disappears with the schedule, and jitter
stays as it is (it can only make a gap longer, never shorter, so it cannot
violate the floor).

The check runs in `refreshScope` before the runner sees the targets, not inside
the run and not in Rust:

- `Run.drainHost` re-queues a target after a rate-limit backoff and after a stop
  resumes nothing; a predicate inside the run would silently drop the retry of a
  feed whose clock the failed attempt already advanced.
- `refresh_feed` is also the path `add_feed` uses and the path a single-feed
  refresh uses, and both must fetch unconditionally.

So `refreshScope` takes an option saying whether the interval gates the scope, and
the two explicit paths — a feed's own refresh and the retry of failed feeds — pass
it false.

### The tick stays, the library-wide interval goes

`RefreshSettings` becomes `{enabled}`; a stored
`{"enabled":true,"interval_minutes":30}` still parses because serde ignores
unknown fields, so no migration is needed. `REFRESH_INTERVALS_MINUTES` and the
validation in `save_refresh_settings` are deleted.

The timer keeps its one-minute period and is started on becoming visible, stopped
on becoming hidden, with its first check one period later — so nothing is fetched
at the moment the reader returns, which is what the removed arrival trigger used
to do. The visibility listener survives; the resume path (`RESUME_REFRESH_MS`,
`hiddenAt`, `dueRefresh`) does not.

Keeping `interval_minutes` as the tick period was rejected: the reader read it as
a promise about each feed, and with per-feed defaults it would have been
overridden by `max()` on most feeds.

### Skipping is part of the run's report, not a separate notice

`RefreshScope` grows a `skipped` count and the next due time of the earliest
skipped feed; `RefreshSummary` carries both to the panel. A scope whose targets
were all filtered is still a finished run with `total: 0` — which is why the panel
is shown even though no request was made. With a one-hour default, "I pressed
refresh and nothing happened" is the common case, and it is the one that most
needs an answer.

The single-feed pull gesture is gated while the row menu's refresh is not. That
asymmetry is deliberate: a gesture on a list means "refresh what is on screen",
a menu entry names one subscription and therefore overrides the pacing.

### Sharing uses the existing per-field counter

`FeedRecord` gains `min_interval_minutes: Option<i64>` and
`min_interval_ctr: i64`, both `#[serde(default)]`. `Option` is only about reading
documents written before this change; the column is never null in this build, so
the export always writes a number.

- `project` selects the two columns.
- `import` updates an existing row only when `doc.min_interval_ctr` exceeds the
  local counter, and inserts a missing feed with the document's value or the
  default when the document has none.
- `merge` resolves the field through `pick_field` like any other shared value.

`DOC_VERSION` stays 1: an older build ignores the fields it does not know and
writes a counter of 0, so it can never outrank a real edit.

`set_feed_interval` raises the shared counter and is called through the
frontend's `shared()` wrapper, exactly like setting a custom title — the interval
is shared state, so the sync control's "the server has not been given this yet"
statement must be able to see it.

### What the switch means to the running application

While implementing this, the switch turned out never to have reached the
application: the dialog stored it, but `App.vue` read `RefreshSettings` once at
mount, so a change only took effect after a restart. The spec always said that
enabling it starts the checks "without any further action", so the dialog now
emits the stored value and the application adopts it. Worth recording because the
shape recurs: a preference written by one component and read by another has two
copies, and only the disk write is guaranteed.

## Risks / Trade-offs

- **Two installations disagree on how often to fetch the same feed** → the later
  edit wins, so a phone can silently undo a desktop setting. Accepted: it is the
  same rule as folders and titles, and the edit dialog always shows the value
  currently in force.
- **A reader sets one year and later thinks refreshing is broken** → the edit
  dialog reports the interval it will honour, and the panel's skipped summary
  names when the next feed becomes due.
- **A feed that keeps failing is inside its interval for an hour** (the attempt
  advances the clock) → the failure summary offers retry, which is not gated.
  Rejected alternative: not advancing the clock on failure, which would let a
  bulk refresh hammer a dead host.
- **Jitter adds up to a minute to every gap** → a feed set to "1 day" is fetched
  between 24 and 24.04 hours later. Harmless, and it keeps a batch of feeds that
  were refreshed together from coming due in the same second.
- **The frontend is the only enforcer** → a future trigger that bypasses
  `refreshScope` would bypass pacing. Mitigated by keeping the predicate in one
  exported function and asserting in tests that every trigger routes through it.

## Migration Plan

1. The two columns are additive with a default, so an existing database opens and
   every existing feed carries one hour.
2. A schedule stored by the previous build (`enabled` plus `interval_minutes`)
   loads as `enabled` alone; the library keeps the choice the reader made.
3. A sync document written by the previous build imports with no interval, so a
   feed it creates takes the default and a feed that already exists keeps the
   value it has (the document's counter is 0).
4. Rollback is a code revert: the new columns and counters are simply unread, and
   the previous build ignores them in both directions.

## Open Questions

None. The remaining choices are presentational and settled by the specs.
