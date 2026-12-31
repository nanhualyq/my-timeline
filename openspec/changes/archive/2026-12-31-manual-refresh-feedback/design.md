## Context

See `proposal.md` — Why, and the delta specs for required behavior. Current state after `incremental-refresh-and-unread-count` and `refresh-log`:

- `src/lib/refresh.ts`'s runner calls `onRunStart` when a fresh run is created, `onFeedResult(result)` per finished feed, and `onSettled` when it drains. `App.vue` tracks `listMerged` and `runAdded` per run in `onRunStart`, merges arrivals in `handleFeedResult`, and reports `runAdded` only through the system notification when the refresh-notification setting is on and the reader is not looking. Nothing reactive tracks "a run is in flight", and `refreshScope` does not distinguish a manual trigger from the schedule's `dueRefresh`.
- The wide header's refresh control (`EntryList.vue` `.refresh-all`) is always enabled and never spins; the narrow layout has no refresh button, and the pull gesture's indicator (`pullRefreshing` prop) is held for `PULL_ACK_MS = 600` after release regardless of the run.
- `NoticeStack` already hosts transient reports — `UndoBar`, `SyncNotice` (auto-retire after `NOTICE_LINGER_MS = 4000` for non-failed outcomes, wait to dismiss for failures), `TranslationNotice` — and publishes its height so the reading screen's floating controls ride above it. `RefreshNotice.vue` will sit in the same stack.
- Failures and per-feed outcomes are recorded in the refresh log (sidebar "Refresh log" dialog) and must not be surfaced anywhere else; any completion notice here reports only the added-entry count.

## Goals / Non-Goals

**Goals:**

- Make a manual refresh observable from press to finish: a visible running state that does not appear for sub-threshold runs, and a self-withdrawing completion notice that always appears — including when nothing was added or nothing was due.
- Keep background checks silent and keep the notice free of failure/per-feed data.
- Reuse the existing notice stack, linger constant, runner callbacks, and refresh-control styling; no new global state mechanism.

**Non-Goals:**

- Bringing back a progress panel, completed/total counter, per-feed outcome rows, stop, retry, or failure notices — those stay removed and live in the refresh log.
- Disabling any control during a run.
- Changing the interval gate, force semantics, incremental list merge rules, refresh log, or backend.

## Decisions

### 1. Manual vs automatic attribution lives in `App.vue`

Add reactive refs `runInFlight` and `runManual` (or a single computed `manualRunning = runInFlight && runManual`):

- Runner `onRunStart`: `runInFlight = true; runManual = false` (fresh run, reset per-run state as today).
- `refreshScope(sel, { gate?, origin?: "manual" | "auto" } = {})`, default `origin: "manual"`; `dueRefresh` passes `{ origin: "auto" }`. After `refreshRunner.start(targets)`, when `origin === "manual"` set `runManual = true`. Setting it *after* `start()` is deliberate: a fresh run's `onRunStart` fires synchronously inside `start()` and would otherwise wipe a flag set beforehand; no feed result or `onSettled` can fire synchronously because `refresh_feed` is async IPC.
- Runner `onSettled`: `runInFlight = false`; if `runManual` was true, show the completion notice with the run's `runAdded`; keep the existing count-refresh scheduling and system-notification logic unchanged.
- A manual trigger joining an in-flight automatic run only flips `runManual = true` (no `onRunStart` fires for an extension), so the run becomes manual from that point and reports the whole run's `runAdded`. Automatic checks joining a manual run change nothing, because `origin: "auto"` never clears `runManual`.

*Alternative considered:* inferring "manual" from the trigger call site without a runner flag. Rejected: a trigger that joins an existing run is still manual and must flip an already-running automatic run, which needs state shared between `refreshScope` and the runner callbacks.

### 2. In-flight indication with a short visibility delay, gesture feedback immediate

- Add `REFRESH_INDICATOR_DELAY_MS = 400` (same rationale as the old panel's 400 ms delay): `indicatorOn = ref(false)` is set by a timer 400 ms after `manualRunning` becomes true, and is cleared immediately (timer cancelled) when the manual run settles. A run that finishes sooner never shows the indicator; its completion notice still appears.
- `pullAck = ref(false)` keeps the gesture's own answer immediate: `refreshCurrentList()` sets it before awaiting `refreshScope`, and it stays true through the whole manual run a pull started or joined (the gap the gesture opened simply remains until `onSettled`), or clears on the existing `PULL_ACK_MS` timer when the pull started no run (nothing due / empty library).
- `EntryList` gains a `refreshing` prop (wide refresh control): spinning glyph (the `.refresh-all .glyph.spinning` CSS still exists), `aria-busy`, title/aria-label "Refreshing…", never `:disabled`. `App` passes `:refreshing="indicatorOn"` and `:pull-refreshing="narrow && (pullAck || indicatorOn)"` — so on the narrow layout a menu-triggered run opens the gap after the 400 ms threshold, a pull's gap stays from release to settle, and the wide layout never shows the pull gap.

*Alternative considered:* no delay, spin from the first millisecond. Rejected: a refresh that settles in tens of milliseconds would flash the spinner and look like a glitch, and the completion notice already answers those runs. *Alternative considered:* applying the delay to the pull indicator too. Rejected: the pull gap is gesture feedback the reader is already watching; it must not close and re-open.

### 3. Completion notice is a small dedicated notice component

- New `src/components/RefreshNotice.vue`, rendered inside `NoticeStack` beside `UndoBar`, `SyncNotice`, and `TranslationNotice`. Props: the added-entry count (wrapped in a fresh object like `SyncNotice`'s `status`, or an `id`), emits `dismiss`. Text: `No new entries`, `1 new entry`, `N new entries`. `role="status"`, `aria-live="polite"`, styled like the other notice pills (dark rounded box, no action button needed). Armed with `NOTICE_LINGER_MS` via a `watch` on the prop with `{ immediate: true }`, matching `SyncNotice`; a second completion replaces the object, re-arming the window.
- `App.vue`: `refreshNotice = ref<{ added: number } | null>(null)`; `showRefreshNotice(added)` assigns a fresh object; cleared on dismiss. `onRunStart` clears any previous notice? The spec says a second completion replaces the first — clearing on start would make the first disappear when the next run starts, which is fine and avoids showing a stale count while the next run runs; keep it simple: leave the existing notice until replaced or retired (fewer moving parts), and only replace on settle.
- Nothing-due path: in `refreshScope`, when the gated target list is empty and `origin === "manual"`, show `showRefreshNotice(0)` unless a manual run is already in flight (then that run's settle answers). `origin === "auto"` with nothing due stays silent.
- Failures are never passed to the notice: it receives only `runAdded`, which sums `newEntries` (0 for failed feeds).

*Alternative considered:* extending `SyncNotice` into a generic notice component. Rejected: sync notices carry an outcome mark/dismiss-vs-retire policy tied to sync outcomes; a refresh completion has no failure state of its own (failures live in the log) and a different text shape.

### 4. No backend or refresh-log change

`runAdded`, `onRunStart`/`onSettled`, and `NOTICE_LINGER_MS` all already exist. The refresh log already records every attempt; the notice must not name feeds, reasons, or skips.

## Risks / Trade-offs

- **Manual trigger joining an auto run reports the whole run's added entries**, including entries fetched by the automatic part before the reader asked. The run is one unit and the notice is about the run, not the trigger; the alternative (counting only arrivals after the join) would under-report what just became available.
- **Manual trigger with nothing due while an auto run is in flight** shows `No new entries` immediately while the auto run keeps fetching silently; if the auto run later adds entries they arrive without a notice. This matches "the reader's own action is answered" and "background checks stay silent".
- **Very fast runs never show the in-flight indicator** (by design); the completion notice is always the evidence that the run happened.
- **Notice collision with undo/sync notices** → all three already stack inside `NoticeStack`, whose height drives the reading screen's floating controls; the notice component must stay inside that stack and not overlay.
- **`runManual` reset timing** → reset in `onRunStart` and set after `start()` in `refreshScope`; `onSettled` reads `runManual` before the next `onRunStart` can reset it. Worth a test for "auto check joins manual run" and "manual joins auto run".

## Migration Plan

Single frontend change: `App.vue`, `EntryList.vue`, new `RefreshNotice.vue`, tests. No persisted state, schema, or backend change; rollback is a plain revert. Verify with `npm run check`, `npm test`, `cargo test` (unchanged backend), and a CDP spot check of the dev app with local slow/fast feeds (manual refresh: spinner after ~400 ms and held until settle, notice count/no-new then auto-withdraw; scheduled check silent).
