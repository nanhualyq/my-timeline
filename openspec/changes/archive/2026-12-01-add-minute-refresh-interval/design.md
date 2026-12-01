## Context

See `proposal.md` for motivation. The constraints that shape the approach:

- The interval is stored as one integer number of minutes on the feed row
  (`min_interval_minutes`, default 60) and travels in the sync document. The unit
  exists only in `src/lib/interval.ts`, whose table is ordered largest first and
  whose conversions are fixed multiples of a minute.
- `MIN_INTERVAL_MINUTES` in that file and `db::MIN_MIN_INTERVAL_MINUTES` in
  `src-tauri/src/db.rs` are the same floor, enforced independently in the form
  and in `set_feed_interval`.
- The due predicate lives in `src/lib/refresh.ts`: `isDue` and `dueAt` add
  `minIntervalMinutes * 60_000` plus `jitterFor(feedId)`, where the jitter is a
  number derived from the feed id and less than `DUE_JITTER_MS` (60 s).
- The schedule in `src/App.vue` calls that predicate from a timer whose period is
  `AUTO_TICK_MS` (60 s), and only while the application is visible.

## Goals / Non-Goals

**Goals:**

- "Every 1 minute" is expressible and means what it says: the feed becomes due
  about a minute after its last fetch, not two.
- One floor, one unit table, one spread function — no second copy of the rules.
- No change to what is stored, synced, or defaulted.

**Non-Goals:**

- Sub-minute intervals (seconds): the storage unit is a whole minute.
- Changing the default interval, host pacing (`HOST_GAP_MS`), rate-limit
  backoff, or the "explicit single-feed refresh is not gated" rule.
- Enforcing the interval in Rust beyond the existing floor check.

## Decisions

### A minute is the last row of the unit table

`INTERVAL_UNITS` gains `{ id: "minute", label: "minute(s)", minutes: 1 }` as its
last (smallest) entry, and `MIN_INTERVAL_MINUTES` becomes `1`. Because every
conversion is a whole number of minutes, `fromMinutes` now round-trips every
stored integer minute exactly: the "largest unit that divides evenly, else round
up in hours" fallback collapses to "round up in minutes", which only matters for
a stored value below one or a fraction.

`db::MIN_MIN_INTERVAL_MINUTES` becomes `1` and the error text says one minute. The
two floors must agree: the form refuses first, the command refuses anything that
reaches it by another route (an old sync document, a hand edit).

### The spread scales with the interval, not with the clock

`jitterFor(feedId, minIntervalMinutes)` returns the same id-derived value as
before, taken modulo `min(DUE_JITTER_MS, intervalMs / 4)`. The cap keeps the
existing purpose — a batch of feeds imported together does not share a due time
forever — while leaving a short interval recognisable: at 1 minute the spread is
0–15 s (so a due feed is picked up by the timer within ~1¼ min), and from 4
minutes up it is the full 0–60 s as today.

The constant stays 60 s rather than shrinking to a few seconds: the spread is a
load-spreading device across feeds, and hosts are already paced by `HOST_GAP_MS`
and the backoff list.

### The timer ticks twice a minute

`AUTO_TICK_MS` becomes `30_000`. A one-minute interval is only meaningful if the
timer that notices it is not coarser than the interval itself; two ticks per
interval keeps the worst-case lateness of a due feed at one tick. A tick with
nothing due sends no request — it only reads the already-loaded target list — so
the extra tick costs a timer callback, not traffic. The default one-hour interval
is unaffected: 120 idle ticks either way.

## Risks / Trade-offs

- A feed set to one minute is fetched every minute or so while the application is
  visible. That is exactly what the reader asked for, and the dialog makes it
  explicit that this is the shortest value; nothing is clamped or silently
  slowed.
- Doubling the tick rate doubles the no-op checks. Measured cost is one
  `Date.now()` per feed and some filtering, so it is not a concern for a library
  in the hundreds; the visibility gate and the "one run at a time" guard are
  unchanged.
