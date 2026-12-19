## Context

The refresh runner (`src/lib/refresh.ts`) treats a 429/503 as a host-level
event rather than a feed-level one: it puts the host's whole queue on a
delay drawn from `RATE_LIMIT_DELAYS_MS` (60s, then 300s), retries up to
`RATE_LIMIT_DELAYS_MS.length` times, and only then records the feed as
failed. The floating panel renders `RefreshProgress.backoffs` as
"<host> is refusing requests · N feeds waiting", dropping the `until`
field it carries, so nothing on screen says how long the wait is.

Measured on the reported case (one feed on `www.youtube.com`): a per-request
`FETCH_TIMEOUT` of 20s in `src-tauri/src/fetch.rs`, plus the two backoff
delays, puts the worst case for a single feed at roughly 6.5 minutes at
`0 / 1` before the panel flips to a failure summary. See proposal.md for
why that reads as a hang. The spec being changed is
`openspec/specs/feed-refresh/spec.md`, requirement "A host that refuses
requests is backed off".

## Goals / Non-Goals

**Goals:**

- A run never waits on a host: every dispatch resolves into a recorded
  result, so `done` advances on every attempt.
- A refusal is reported through the existing failure path — failed row in
  the panel, failure in the summary, Retry action — instead of a
  deferral the reader cannot act on.
- Leave the run's other politeness rules untouched: concurrency limit,
  one request at a time per host, `HOST_GAP_MS` spacing, interleaved
  dispatch, per-run de-duplication, interval gating.

**Non-Goals:**

- No countdown, attempt counter, or any new panel text for refusals.
- No change to the Rust fetcher: `FETCH_TIMEOUT`, the user agent, and
  `FetchError.status` stay as they are.
- No change to how often a failed feed becomes due again: a failed attempt
  still advances the feed's clock, exactly as any other failure does.
- No change to the source-level retry `custom-sources` performs when X
  rotates its endpoint; that retry is about identifiers, not rate limits.

## Decisions

**1. Remove the backoff instead of shortening it.**
Alternatives considered: (a) a single 20s delay before one retry, (b)
keeping two retries at 20s each, (c) no wait and no retry, which is what
this design takes. (a) and (b) were rejected because the reader already has
the summary's retry action, which fetches exactly the failed feeds on
demand; a wait inside the run only delays the moment that button appears.
The user's decision recorded during planning: the first refusal is a
failure, and the retry interaction is the recovery path.

**2. The requirement is removed and replaced, not edited in place.**
`A host that refuses requests is backed off` is deleted with a Reason and
Migration, and `A refusal fails the feed immediately` is added — the old
name would be false after the change, and a MODIFIED requirement keeps its
header. `Force refresh is an explicit menu choice` is MODIFIED only to drop
"host backoff" from the list of policies a forced run obeys; its scenarios
are unchanged.

**3. `FeedResult.status` stays.**
It no longer drives policy, but it is what distinguishes "the server
refused us" from "the request never reached a server" in tests and in any
future row detail, and the backend already returns `http_status`. Removing
it would ripple through `fakeBackend.ts` and the summary tests for no
observable gain.

**4. `sleep` and `now` stay injected in `RefreshDeps`.**
They lose their backoff caller but still drive `HOST_GAP_MS` spacing, and
the runner's tests assert on that spacing with a fake clock. Only the
backoff-specific constants and helpers (`RATE_LIMIT_DELAYS_MS`,
`RATE_LIMIT_STATUSES`, `backoffFor`, `isRateLimited`, `HostBackoff`,
`currentBackoffs`) go away, because nothing outside the backoff branch uses
them.

**5. The panel's backoff line is deleted rather than left inert.**
`RefreshProgress.backoffs` disappears from the type, so the `<p>` and
`.panel-backoff` cannot render; keeping dead markup would imply the panel
still reports waits. The seeded progress in `src/App.vue` drops the field
with it.

## Risks / Trade-offs

- [A hard-limited host now receives one request per feed in the run instead
  of one shared backoff] → They are still spaced by `HOST_GAP_MS` and never
  run twice in one run, and the interval gate keeps the next run away until
  the feed is due; a host that refuses every one of them simply produces
  failed rows the reader can retry.
- [More failures appear in a run's summary for such a host] → That is the
  honest report: the panel's failure rows and the summary's Retry action
  are the existing path for it, and both already handle any other status.
- [The removed scenarios are replaced by new ones, so a reader of the old
  spec loses the "deferral" contract] → The Migration note names the
  replacement requirement, and `openspec validate` checks the delta before
  it is applied.
- [A reader who relied on the run silently recovering from a transient 429]
  → They lose one automatic second chance per run; the Retry action is
  one click and is offered whenever anything failed.

## Migration Plan

No data, schema, or sync-document change, so nothing to migrate. The change
is applied by editing `src/lib/refresh.ts`, `src/components/RefreshPanel.vue`,
`src/App.vue` and the affected specs/tests in one commit; rollback is that
commit reverted. `openspec validate drop-host-backoff` runs before
implementation, and the delta is archived into
`openspec/specs/feed-refresh/spec.md` once the tasks are done.

## What implementation found

- **A refused feed never shows the running panel now.** With the wait gone,
  a one-feed run against a refusing host finishes in about 100 ms, well
  under `PANEL_DELAY_MS`, so the reader sees only the summary — which is what
  the spec's "A short run does not flash a panel" already required. The
  "panel says what failed, not that a host is waiting" scenario is therefore
  exercised by the panel unit test and by multi-feed runs, not by the
  single-feed case that motivated this change.
- **`add_feed` fetches before it stores**, so a URL that refuses every
  request cannot be subscribed to at all (`failed to fetch URL: HTTP 429`).
  The verification fixture in task 4.3 had to answer 200 once for the add and
  429 afterwards, which is also why the run's single attempt is visible as
  exactly one extra request in the fixture's log.
- The refusal left `last_fetched_at` null, so the ordinary (gated) refresh
  still considered the feed due; no force item was needed to start the run.

## Open Questions

None. The two decisions that could have changed the specs — how long a
refusal waits (not at all) and whether the panel keeps a waiting line (it
does not) — were answered during planning.
