## Why

A host that answers 429/503 puts its whole queue on a growing backoff (60s,
then 300s) before the run gives up, so a single feed on such a host holds the
refresh panel at `0 / 1` with "is refusing requests · N feeds waiting" for up
to about six and a half minutes. The panel shows no countdown and no attempt
number, which reads as a hang rather than as a wait, and the wait buys nothing
the reader can see: the panel already offers a Retry action for failed feeds,
and a second refusal is what the reader would press it for anyway.

## What Changes

- A rate-limit refusal (429/503) is an ordinary failure: it is recorded on the
  feed on the first attempt, exactly like any other non-2xx answer, instead of
  deferring the host's queue and retrying it after a delay.
- **BREAKING** The host backoff machinery is removed from the refresh runner:
  `RATE_LIMIT_DELAYS_MS`, `RATE_LIMIT_STATUSES`, `backoffFor`,
  `isRateLimited`, the per-host `backoffs` map, the retry accounting, and the
  `backoffs` field of `RefreshProgress`.
- The floating panel's "… is refusing requests · N feeds waiting" line and its
  style are removed, because a run no longer waits on a host. No countdown or
  attempt counter is added.
- Per-host request pacing (`HOST_GAP_MS`), the global concurrency limit, and
  per-run de-duplication are unchanged: a refused host's feeds are still spaced
  and still never fetched twice in one run.

## Capabilities

### New Capabilities

<!-- none -->

### Modified Capabilities

- `openspec/specs/feed-refresh/spec.md`: the requirement "A host that refuses
  requests is backed off" is replaced by a requirement that a refusal fails the
  feed immediately and leaves the rest of the run unaffected; the forced-run
  requirement stops naming host backoff among the policies a forced run obeys.

## Impact

- `src/lib/refresh.ts` — removes the backoff constants, helpers, `HostBackoff`,
  the `backoffs` progress field, and the wait/retry branch in `Run.drainHost`.
- `src/components/RefreshPanel.vue` — removes the backoff line and
  `.panel-backoff`.
- `src/App.vue` — the seeded `refreshProgress` no longer carries `backoffs`.
- `src/__tests__/refreshRunner.spec.ts`, `refreshPanel.spec.ts`,
  `refreshInterval.spec.ts`, `fakeBackend.ts` — backoff expectations are
  replaced by "a refusal fails on the first attempt".
- No Rust change: the 20s `FETCH_TIMEOUT` and the status-carrying `FetchError`
  stay as they are.
