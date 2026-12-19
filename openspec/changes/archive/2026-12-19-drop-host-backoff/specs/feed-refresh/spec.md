## MODIFIED Requirements

### Requirement: Force refresh is an explicit menu choice

The folder row's menu SHALL offer a force refresh beside its ordinary refresh, a feed row's menu SHALL offer a force refresh beside its ordinary refresh, and the "All entries" row's menu SHALL offer a force refresh covering the whole library. Choosing a force refresh SHALL fetch every feed in that scope regardless of each feed's own minimum interval, while the ordinary refresh items on the same menus remain gated. The "All entries" row's menu SHALL be offered whether or not the library holds any unread entries, so the force refresh stays reachable with nothing unread.

Force SHALL be reachable only from those menus: the list's refresh action, its keyboard shortcut, the pull gesture, the schedule's timer, and the automatic check SHALL NOT force-fetch and SHALL keep honouring the interval.

A forced run SHALL remain subject to the same concurrency limit, per-host request pacing, and per-run de-duplication as any other run, and its summary SHALL report no feeds skipped for their interval.

#### Scenario: Force refresh of a folder

- **WHEN** a feed in a folder was fetched ten minutes ago, its minimum interval is one hour, and the reader chooses the folder's force refresh
- **THEN** that feed is fetched, and the summary reports it as fetched rather than skipped

#### Scenario: Force refresh of the whole library

- **WHEN** every feed in the library is inside its minimum interval and the reader chooses the force refresh from the "All entries" row's menu
- **THEN** every feed is fetched and the summary reports no feeds skipped

#### Scenario: The force refresh is offered with nothing unread

- **WHEN** the library holds no unread entries and the reader looks at the "All entries" row
- **THEN** the row still offers its menu, and the menu still offers the force refresh

#### Scenario: A forced run keeps the pacing rules

- **WHEN** a forced refresh covers several feeds that share one hostname
- **THEN** those feeds are still fetched one at a time with the usual gap between requests, rather than in parallel

#### Scenario: The schedule never force-fetches

- **WHEN** the reader has just force-refreshed the library, feeds are fetched and inside their intervals, and the next scheduled check runs
- **THEN** the check fetches nothing, exactly as it would have without the forced run

## REMOVED Requirements

### Requirement: A host that refuses requests is backed off

When a host answers a fetch with a rate-limit or temporary-unavailable status, the run SHALL hold that host's remaining feeds and retry them after a delay that grows with each refusal, while continuing with every other host. The affected feeds SHALL be reported as deferred for that host rather than as individually failed, and a retry that succeeds SHALL leave no error recorded on those feeds.

#### Scenario: Rate limiting a host does not fail its feeds

- **WHEN** a run fetches four feeds on one host and the first answers with a rate-limit status
- **THEN** the remaining three are deferred rather than reported as failed, and the other hosts' feeds continue

#### Scenario: The deferred feeds are retried

- **WHEN** the delay for a backed-off host has passed and the run is still in flight
- **THEN** that host's deferred feeds are fetched and a success clears any recorded error

#### Scenario: A second refusal waits longer

- **WHEN** the retried request is refused again
- **THEN** the next retry waits longer than the previous one did

**Reason**: The wait it describes held a run open for up to about six minutes with no visible countdown, so a single refused feed read as a hung refresh rather than as a wait, and the retry it bought was one the reader can already ask for with the summary's retry action.

**Migration**: A refused feed is now failed on its first attempt by the requirement below; the reader retries it from the run's summary. Nothing in the library or the sync document changes.

## ADDED Requirements

### Requirement: A refusal fails the feed immediately

When a host answers a fetch with a rate-limit or temporary-unavailable status, the run SHALL record that feed as failed on that attempt, carrying the status and the reason the response gave, exactly as it records any other error answer. The run SHALL NOT wait before continuing, SHALL NOT defer the host's other feeds, and SHALL NOT retry the refused feed of its own accord. The retry action on the run's summary SHALL be the way a refused feed is fetched again.

#### Scenario: A refused feed fails on the first attempt

- **WHEN** a run fetches a feed whose host answers with a rate-limit status
- **THEN** that feed is reported as failed with that status, the completed count includes it, and the run moves on without waiting

#### Scenario: A refusal does not hold the host's other feeds

- **WHEN** a run's targets are mostly on one host whose first feed answers with a temporary-unavailable status
- **THEN** that host's remaining feeds are still fetched in the same run, one at a time with the usual gap between requests, rather than deferred

#### Scenario: The panel says what failed, not that a host is waiting

- **WHEN** a feed is refused while a run is reporting progress
- **THEN** the panel lists that feed with the reason it failed, and shows no line saying the host is refusing requests or that feeds are waiting

#### Scenario: The reader retries the refused feed

- **WHEN** a run finishes with a refused feed among its failures and the reader activates the retry action
- **THEN** that feed is fetched again
