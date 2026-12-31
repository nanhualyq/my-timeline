## Why

Since the refresh panel was removed, a manual refresh has given no feedback at all: there is no way to tell whether the request is still running or already finished, and when nothing new arrives — or when every feed is inside its minimum interval, so nothing was even fetched — the screen does not change in any way. The reader presses refresh and has to guess whether the application heard them.

## What Changes

- **A manual refresh shows that it is running.** While a run that a manual trigger started or joined is in flight, the wide header's refresh control spins (stays enabled, announces itself as refreshing) and the narrow/pull refresh indicator shows "Refreshing…" and stays up until the whole run settles. Menu-triggered refreshes (a folder's or feed's refresh, force refresh, the empty-state check action) share the same in-flight state; the indicator appears only once a run has been in flight long enough to notice, so a quick run does not flash.
- **A manual refresh ends with a short notice.** When a manual run settles, a transient notice in the notice stack reports how many entries the whole run added — "N new entries" or "No new entries" — and withdraws on its own after the same 4-second window the undo/sync notices use. Failures, skips, and per-feed outcomes stay out of the notice; the refresh log remains the only place they are reported.
- **A manual trigger with nothing due is answered too.** When every feed in the triggered scope is inside its minimum interval (or the library holds no feeds), no run starts and no in-flight indicator appears, but the same "No new entries" notice is shown, so the action still visibly ends.
- **The background schedule stays silent.** The timer's automatic checks show no in-flight indicator and no completion notice, whether they add entries or not. A manual trigger that joins an in-flight automatic run turns that run into a manual one from that point on: the indicator shows until it settles and one completion notice reports the whole run's added entries.
- **Nothing else returns.** No progress panel, completed/total counter, per-feed outcome list, stop control, or retry control comes back, and no control is disabled because a refresh is running.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `feed-refresh`: the "silent in the interface" requirement is replaced by requirements for manual in-flight and completion feedback — and keeping background checks silent — while retaining the ban on the progress panel, per-feed outcomes, stop/retry, disabled controls, and failure surfacing outside the refresh log.
- `touch-gestures`: the pull's own indicator holds "Refreshing…" until the run it asked for settles instead of a short bounded acknowledgement, and a pull that starts no run shows the brief indicator plus the completion notice.

## Impact

- `src/App.vue`: a reactive manual-run flag and in-flight state driven by the runner callbacks (`onRunStart` / `onSettled`), an `origin` on `refreshScope` so only manual triggers produce feedback, the completion notice state, and the pull acknowledgement logic.
- `src/components/EntryList.vue`: a `refreshing` prop for the wide refresh control (spinning glyph, `aria-busy`, "Refreshing…" label, never disabled); the pull indicator keeps its existing styling and holds while refreshing.
- New `src/components/RefreshNotice.vue`, mounted in `NoticeStack` next to the undo and sync notices; it auto-withdraws after `NOTICE_LINGER_MS` and is replaced/re-armed by a second completion.
- Tests: `app.spec.ts`, `entryList.spec.ts`, `touchGestures.spec.ts`, `refreshInterval.spec.ts`, `narrowLayout.spec.ts`, plus a new `refreshNotice.spec.ts`.
- Specs synced and change archived after implementation. No Rust, API, storage, or refresh-log change: the runner already reports per-feed arrivals and settlement, and the refresh log already records every attempt.
