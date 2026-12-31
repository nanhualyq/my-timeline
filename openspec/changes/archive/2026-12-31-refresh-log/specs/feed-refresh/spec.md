## MODIFIED Requirements

### Requirement: A refresh run is silent in the interface

The application SHALL NOT present refresh progress, a completed count, per-feed outcomes, a completion summary, a stop control, a retry control, or a report for a trigger that found nothing due. The refresh control SHALL NOT spin or become disabled while a run is in flight, and controls elsewhere in the application SHALL NOT be disabled because a run is in flight. A trigger that starts no run SHALL produce no interface feedback. A run's attempts — successful and failed alike — SHALL be recorded in the refresh log, and a run's failures SHALL surface in no notice, badge, dot, or notification: the log is read only where the reader opens it from the sidebar (see `refresh-log`).

The reader learns that a run worked from the library itself: the first feed that brought new entries becomes readable as soon as it finishes (see `entry-list-pagination`), and the counts follow every arrival.

#### Scenario: A long run shows no progress anywhere

- **WHEN** a refresh run over twenty feeds takes several seconds
- **THEN** no progress panel, per-feed row, or completion summary appears in the application

#### Scenario: Controls stay usable during a run

- **WHEN** a run is in flight and the reader looks at the refresh control, the settings dialog, the sync control, and the batch-mark control
- **THEN** none of them is disabled or spinning because of the run, and each acts when activated

#### Scenario: Nothing due shows nothing

- **WHEN** the reader activates the list's refresh action and every feed in scope is inside its minimum interval
- **THEN** no notice, panel, or flash reports the skips

#### Scenario: A failing feed shows nothing

- **WHEN** a run finishes with a feed that failed
- **THEN** the application shows no notice naming the feed or the reason, no dot or badge on the feed's sidebar row, and no retry control, while the failed attempt is present in the refresh log


### Requirement: A refusal fails the feed at once and is not retried by the run

When a host answers a fetch with a rate-limit or temporary-unavailable status, the run SHALL record that feed as failed on that attempt in the refresh log, carrying the status and the reason the response gave, exactly as it records any other error answer. The run SHALL NOT wait before continuing, SHALL NOT defer the host's other feeds, and SHALL NOT retry the refused feed of its own accord. A refused feed SHALL be fetched again only by a later trigger that covers it — the schedule once its interval has passed, a manual refresh, or a force refresh.

#### Scenario: A refused feed fails on the first attempt

- **WHEN** a run fetches a feed whose host answers with a rate-limit status
- **THEN** that feed's attempt is recorded as failed in the refresh log with that status, and the run moves on without waiting

#### Scenario: A refusal does not hold the host's other feeds

- **WHEN** a run's targets are mostly on one host whose first feed answers with a temporary-unavailable status
- **THEN** that host's remaining feeds are still fetched in the same run, one at a time with the usual gap between requests, rather than deferred

#### Scenario: A refusal is not announced

- **WHEN** a feed is refused
- **THEN** the application shows no notice about it and no line saying the host is refusing requests or that feeds are waiting
