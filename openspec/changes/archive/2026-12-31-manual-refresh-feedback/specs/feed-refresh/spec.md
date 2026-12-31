## ADDED Requirements

### Requirement: No progress panel, per-feed report, or failure notice is shown

The application SHALL NOT present a refresh progress panel, a completed/total counter, per-feed outcome rows, a stop control, a retry control, or any notice naming a failed or skipped feed. A run's attempts — successful and failed alike — SHALL be recorded in the refresh log, and a run's failures SHALL surface in no notice, badge, dot, or notification: the log is read only where the reader opens it from the sidebar (see `refresh-log`). Controls elsewhere in the application — the settings dialog, the sidebar's row menus, the sync control, the batch-mark control — SHALL NOT be disabled because a refresh run is in flight, and the refresh control itself SHALL stay activatable while it shows a run as in flight.

The reader learns that a run worked from the library itself: the first feed that brought new entries becomes readable as soon as it finishes (see `entry-list-pagination`), and the counts follow every arrival.

#### Scenario: A long run shows no panel or per-feed progress

- **WHEN** a refresh run over twenty feeds takes several seconds
- **THEN** no progress panel, completed/total counter, per-feed row, or stop control appears in the application

#### Scenario: Controls stay usable during a run

- **WHEN** a run is in flight and the reader looks at the settings dialog, the sidebar's row menus, the sync control, and the batch-mark control
- **THEN** none of them is disabled because of the run, and each acts when activated

#### Scenario: A failing feed shows nothing outside the log

- **WHEN** a run finishes with a feed that failed
- **THEN** the application shows no notice naming the feed or the reason, no dot or badge on the feed's sidebar row, and no retry control, while the failed attempt is present in the refresh log

#### Scenario: A refused feed raises no notice

- **WHEN** a feed's fetch is refused by its host
- **THEN** no notice mentions the refusal or says the host is refusing requests, and the attempt is present in the refresh log

### Requirement: A manual refresh shows that it is running and how it ended

A manual trigger — the list's refresh action, its keyboard shortcut, the pull gesture, a folder's or feed's own refresh or force refresh from its row menu, the empty-state check action, or the whole-library force refresh — SHALL mark the run it starts or joins as a manual run. While a manual run is in flight long enough to notice, the application SHALL show an in-flight indication: on a wide layout the list header's refresh control SHALL spin and announce itself as refreshing, and on a narrow layout the list's refresh indicator SHALL read "Refreshing…" in the gap the pull opens and SHALL stay visible until the run settles. A run that settles before the indication would have become visible SHALL NOT flash it.

When a manual run settles, the application SHALL show, in the notice area, a transient notice reporting how many entries the whole run added: `1 new entry`, `N new entries`, or `No new entries` when none were added. The notice SHALL withdraw on its own after the notice area's standard linger window, without the reader dismissing it. A second completion SHALL replace the notice and start a fresh window rather than inherit the remainder of the first. The notice SHALL report the added-entry count only: failures, skips, and per-feed outcomes stay out of it and in the refresh log.

When a manual trigger finds no feed due in its scope — or the library holds no feeds — no run SHALL start and no in-flight indication SHALL appear, but the same `No new entries` notice SHALL be shown so the action still visibly ends. While a manual run is already in flight, a manual trigger that finds nothing new to add to it SHALL leave the answer to that run's own completion notice instead of raising a second one.

#### Scenario: A wide manual refresh spins its control while it runs

- **WHEN** the reader activates the list's refresh action over feeds that take several seconds to answer, on a wide layout
- **THEN** the header's refresh control spins and announces itself as refreshing while the run is in flight, stays activatable, and stops spinning when the run settles

#### Scenario: A pull keeps its indicator until the run settles

- **WHEN** the reader pulls down past the commit threshold on a narrow layout and the run it starts takes several seconds
- **THEN** the list stays open below its resting position showing "Refreshing…" until the whole run settles, and only then returns to rest

#### Scenario: A menu-triggered refresh shares the in-flight indication

- **WHEN** the reader chooses a folder's force refresh from its sidebar row menu on a wide layout and the run takes several seconds
- **THEN** the header's refresh control shows the in-flight indication until that run settles

#### Scenario: A short run does not flash the in-flight indication

- **WHEN** a manual run settles before the in-flight indication would have become visible
- **THEN** the refresh control never spins, and the completion notice still reports the run's added entries

#### Scenario: A clean manual run reports that nothing was added

- **WHEN** a manual run settles having added no entries
- **THEN** a notice reading "No new entries" appears in the notice area and withdraws on its own after the standard linger window

#### Scenario: A manual run reports what it added

- **WHEN** a manual run settles having added twelve entries across its feeds
- **THEN** a notice reading "12 new entries" appears and withdraws on its own after the standard linger window

#### Scenario: A single added entry is stated in the singular

- **WHEN** a manual run settles having added one entry
- **THEN** the notice reads "1 new entry"

#### Scenario: A second completion restarts the window

- **WHEN** a second manual run settles while the first run's notice is still on screen
- **THEN** the second run's notice replaces the first and gets the full linger window of its own

#### Scenario: Failures stay out of the completion notice

- **WHEN** a manual run settles with one feed failed and two entries added by other feeds
- **THEN** the notice reports only the two added entries and names no failed feed or reason, while the failure is present in the refresh log

#### Scenario: Nothing due still ends with an answer

- **WHEN** the reader activates the list's refresh action and every feed in scope is inside its minimum interval
- **THEN** no feed is fetched, the refresh control does not spin, and a "No new entries" notice appears and withdraws on its own

#### Scenario: A nothing-due trigger during a manual run does not answer twice

- **WHEN** a manual run is in flight and the reader triggers a scope in which nothing is due
- **THEN** no second notice appears, and the in-flight run's own completion notice is the one that withdraws

### Requirement: A background check stays silent

The schedule's automatic check SHALL show no in-flight indication and no completion notice, whether it adds entries or not, and a check that finds nothing due SHALL be silent. A manual trigger that joins an in-flight automatic run SHALL turn that run into a manual run from that point on: the in-flight indication SHALL show until the run settles, and one completion notice SHALL report the entries the whole run added. An automatic check that joins an in-flight manual run SHALL leave the run manual, so its indication and completion notice are unaffected.

#### Scenario: A background check adds entries silently

- **WHEN** the automatic check fetches feeds and adds entries while the reader is not interacting with a refresh control
- **THEN** the refresh control does not spin and no completion notice appears, while the entries and counts follow their arrival rules

#### Scenario: A background check with nothing due is silent

- **WHEN** the automatic check runs and no feed is due
- **THEN** no notice, indicator, or other feedback appears

#### Scenario: A manual trigger joining a scheduled run is answered

- **WHEN** the automatic check's run is in flight and the reader activates the list's refresh action before it settles, and the run after that adds entries
- **THEN** the in-flight indication shows until the run settles and one completion notice reports the entries the whole run added

#### Scenario: A scheduled check joining a manual run leaves it manual

- **WHEN** a manual run is in flight, the automatic check joins it, and the run then settles
- **THEN** the in-flight indication stayed visible throughout and the manual run's completion notice still appears

## REMOVED Requirements

### Requirement: A refresh run is silent in the interface

**Reason**: Replaced by "No progress panel, per-feed report, or failure notice is shown", "A manual refresh shows that it is running and how it ended", and "A background check stays silent". The old requirement forbade any in-flight indication and any feedback for a trigger that started no run, which is exactly what the reader now needs for manual refreshes; the ban on panels, per-feed outcomes, stop/retry, disabled controls, and failure surfacing is kept in the replacement requirement, and background checks remain silent.

**Migration**: No data or behavior migration. Manual triggers gain an in-flight indication and a transient completion notice; automatic checks behave exactly as before.
