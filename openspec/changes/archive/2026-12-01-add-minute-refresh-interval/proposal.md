## Why

The minimum interval a subscription may carry bottoms out at one hour, because
hours are the smallest unit the edit dialog offers. That is the wrong floor:
feeds that are cheap to fetch and worth watching closely — a breaking-news
ticker, a status page, a comment thread — publish several times an hour, and the
reader can only tell the application to look less often than the site changes.

The units below an hour are already the storage unit: the interval is stored as
one number of minutes. Offering minutes only removes an artificial restriction
the form put on top of a value it can already hold.

## What Changes

- The minimum-interval control gains **minute(s)** as its smallest unit, so
  "every 5 minutes" is expressible.
- The shortest interval a subscription may carry becomes **one minute**, in the
  dialog and in the command that stores it.
- The schedule's timer runs **twice a minute** instead of once, and the per-feed
  due-time spread is **scaled to the interval** instead of always being up to a
  minute, so a one-minute interval is actually honoured rather than doubled.
- Nothing about the storage, the sync document, the default (one hour), or the
  gating rules changes.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `feed-refresh`: the shortest representable minimum interval becomes one
  minute, and the check timer plus the due-time spread must not turn a one-minute
  interval into a two-minute one.
- `rss-reader`: the edit dialog's unit set gains minutes and its shortest value
  becomes one minute.

## Impact

- **Frontend**: `src/lib/interval.ts` (unit table, minimum), `src/lib/refresh.ts`
  (`jitterFor` takes the interval and scales the spread), `src/App.vue` (the tick
  period), `src/components/FeedEditDialog.vue` (the refusal message).
- **Rust**: `db::MIN_MIN_INTERVAL_MINUTES` and the error text of
  `set_feed_interval`; no migration, no schema change.
- **Tests**: unit, jsdom, and `cargo test` coverage for the new floor and for the
  scaled spread.
- **Specs**: `feed-refresh`, `rss-reader`.
