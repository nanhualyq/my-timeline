## 1. Runner: no wait, first refusal fails

- [x] 1.1 Remove the backoff machinery from `src/lib/refresh.ts` — `RATE_LIMIT_DELAYS_MS`, `RATE_LIMIT_STATUSES`, `backoffFor`, `isRateLimited`, `HostBackoff`, the per-host `backoffs` map, `canRetry`, `currentBackoffs`, and the `backoffs` field of `RefreshProgress` — and verify `rg -n "backoff|RATE_LIMIT|isRateLimited|HostBackoff" src/lib/refresh.ts` finds nothing while `npm run check` still passes.
- [x] 1.2 In `Run.drainHost`, record a rate-limit status as an ordinary failed result on the first attempt (no `unshift`, no `sleep`, no second dispatch) and verify with a new runner test that a feed refused with 429 is dispatched exactly once, `done` reaches `total` without any injected sleep longer than `HOST_GAP_MS`, and the summary counts it as failed.
- [x] 1.3 Keep the run's other policies untouched — concurrency limit, one request at a time per host, `HOST_GAP_MS` spacing, host interleaving, per-run de-duplication — and verify the existing pacing, single-flight, and concurrency tests in `src/__tests__/refreshRunner.spec.ts` still pass with `npm test`.

## 2. Panel and wiring

- [x] 2.1 Remove the backoff line from `src/components/RefreshPanel.vue` (the `<p v-for="host in running.backoffs">` block and the `.panel-backoff` rule) and verify `rg -n "backoff" src/components/RefreshPanel.vue` finds nothing while `npm run check` passes.
- [x] 2.2 Drop `backoffs: []` from the seeded progress in `src/App.vue` and verify `npm run check` passes with no other reference to the field in `src/`.
- [x] 2.3 Update `src/__tests__/fakeBackend.ts` and any progress fixture that carries `backoffs`, and verify `npm test` passes with no `backoffs` property left in the frontend sources or tests (`rg -n "backoffs" src` returns nothing).

## 3. Tests that encoded the old contract

- [x] 3.1 In `src/__tests__/refreshRunner.spec.ts`, replace the backoff expectations ("publishes the backoff while the host waits", "retries the deferred feeds after the delay", "waits longer after a second refusal", "only treats refusals as rate limits", and the `a host that keeps refusing` describe block) with tests asserting a refused feed fails immediately and that other feeds on the same host keep being fetched one at a time, and verify `npm test` is green.
- [x] 3.2 In `src/__tests__/refreshPanel.spec.ts`, replace "says which host is refusing requests" with a test that a refused feed appears as a failed row carrying its reason and that no waiting line is rendered, and verify `npm test` is green.
- [x] 3.3 Verify the panel no longer waits anywhere in the app: `npm test` green overall, with `rg -n "refusing requests|waiting" src` returning no refresh-panel wording.

## 4. Verification

- [x] 4.1 `openspec validate drop-host-backoff` passes, so the delta's REMOVED/MODIFIED/ADDED blocks are well formed before implementation starts.
- [x] 4.2 Full suite green: `npm run check`, `npm test`, and `cd src-tauri && cargo test` (no Rust change is expected; the run proves it).
- [x] 4.3 Observable behavior checked against a real run: point a feed at a local fixture that answers 429 (`python -m http.server` plus `adb reverse` on Android, or the desktop dev build per AGENTS.md) and confirm the run reaches "Refresh complete · 1 failed" within seconds, with no "is refusing requests · N feeds waiting" line at any point, and that the Retry action fetches that feed again.
