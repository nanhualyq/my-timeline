## Context

- Refresh policy lives in the frontend (`src/lib/refresh.ts` and
  `src/App.vue`): `refreshScope` collects targets through `targetsFor`, gates
  them by interval, then hands them to the runner. Rust `refresh_feed` fetches
  exactly the feed it is given.
- Ingestion converges on `fetch::store_feed`, which already applies the
  retention window before writing each entry.
- Shareable feed fields carry a value plus an ordering counter, are projected
  into `sync::FeedRecord`, merged with `db::pick_field`, and applied by counter.

## Goals / Non-Goals

**Goals:**

- One place answers whether a feed participates in a refresh: target collection
  filters paused feeds for every scope, including force and retry.
- The entry cap trims at ingest, so no path stores more than the first N entries
  of a fetch.
- Pause and cap survive restarts and sync like the interval.

**Non-Goals:**

- Deleting already-stored entries when a cap is set or narrowed.
- Changing the interval gate, runner ordering, pacing, or retry semantics.
- Pausing folders (pause is per subscription).

## Decisions

### Pause is a boolean on the feed, filtered where targets are collected

`feeds.is_paused INTEGER NOT NULL DEFAULT 0` with `is_paused_ctr`. The frontend
filters `is_paused` feeds out of `targetsFor` and the retry target list, so a
paused feed never reaches the runner from any trigger. Force refresh lifts only
the interval gate, never the pause. Paused feeds are excluded before the skip
count is computed, so they are not reported as interval-skipped.

The backend `refresh_feed` stays a fetch-what-you-are-given command, matching
the existing design where the interval is enforced by the frontend runner.

### The cap is stored nullable and applied at store time

`feeds.max_entries_per_fetch INTEGER` (NULL = no limit) with
`max_entries_per_fetch_ctr`. `db::set_feed_max_entries` accepts only `None` or a
whole number of one or more. `fetch::store_feed` reads the feed's cap after
insert/update and iterates only `parsed.entries[..N]`, before retention and
upsert; already-stored rows are untouched. A non-positive value in a hand-edited
document is treated as no limit.

### Both fields are shared state

Each field has its own ordering counter, follows the custom-title/interval rules
in `sync::FeedRecord`, and merges through `pick_field` so clearing the cap (`None`
with a higher counter) wins symmetrically. Absent fields in older documents
import as not paused and no limit. `highest_counter` includes all feed field
counters so a local edit after import always outranks observed remote values.
