## 1. The unit table and the floor

- [x] 1.1 Add `minute(s)` (1 minute) as the last, smallest entry of `INTERVAL_UNITS` in `src/lib/interval.ts`, lower `MIN_INTERVAL_MINUTES` to 1, and make `fromMinutes` fall back to minutes rather than hours
- [x] 1.2 Lower `db::MIN_MIN_INTERVAL_MINUTES` to 1 and reword its refusal, and verify with `cd src-tauri && cargo test` that one minute is stored while zero and a negative value are refused and thirty minutes is no longer treated as too short
- [x] 1.3 Update the dialog's refusal message in `src/components/FeedEditDialog.vue` to name one minute

## 2. Due time and the timer

- [x] 2.1 Give `jitterFor` the interval and cap the spread at `min(DUE_JITTER_MS, intervalMs / 4)`, keeping the id-derived value and its ordering, and verify unit tests that the spread of a one-minute interval stays under a quarter of a minute while a thirty-minute interval keeps the full minute
- [x] 2.2 Lower `AUTO_TICK_MS` in `src/App.vue` to 30 s and update its comment, and verify with the existing jsdom timer tests that checks still run while visible and not while hidden

## 3. Tests and specs

- [x] 3.1 Extend `src/__tests__/refreshInterval.spec.ts`: five minutes reopens as five minutes, one minute is stored, and zero or a fraction is still refused
- [x] 3.2 Extend `src/__tests__/refreshRunner.spec.ts` for the scaled spread, adjusting the existing `jitterFor` calls to pass the interval
- [x] 3.3 Verify with `npm test`, `npm run check`, and `cd src-tauri && cargo test`
- [x] 3.4 Apply the delta specs of this change to `openspec/specs/feed-refresh/spec.md` and `openspec/specs/rss-reader/spec.md` — done ahead of archiving, so archiving this change needs no further spec edit
