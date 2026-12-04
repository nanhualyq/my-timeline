## MODIFIED Requirements

### Requirement: Only feeds whose content is older than the interval are fetched

Every subscription SHALL carry a minimum interval: the shortest gap allowed between two fetches of it, expressed in whole minutes and no shorter than one minute. A check SHALL fetch a feed only when that feed's own minimum interval has passed since that feed was last fetched, counting any fetch — automatic, manual, or per-feed — as a fetch. A feed that has never been fetched SHALL always be due, whatever interval it carries. An empty library SHALL be reported as empty rather than as nothing due.

A bulk manual refresh — the list's refresh action and its keyboard shortcut, a folder's refresh, and the pull gesture — SHALL honour the same rule unless the reader has chosen a force refresh for that scope from a menu. A single subscription's row menu SHALL offer both a normal refresh, which the rule gates, and a force refresh, which it does not. The retry of feeds the previous run reported as failed SHALL NOT be gated by it.

The gap a check actually leaves between two fetches of a feed SHALL NOT exceed that feed's minimum interval by more than one check period, whatever per-feed spread the schedule adds to keep a batch of feeds from sharing a due time.

#### Scenario: A recently fetched feed is skipped

- **WHEN** a check runs two minutes after the reader refreshed one feed by hand, and that feed's minimum interval is thirty minutes
- **THEN** that feed is not fetched and the other eligible feeds are

#### Scenario: Nothing is eligible

- **WHEN** a check runs and no feed's minimum interval has passed
- **THEN** no feed is fetched and no run is reported to the reader

#### Scenario: The first check after enabling fetches everything

- **WHEN** the reader enables automatic updating on a library whose feeds were last fetched long ago
- **THEN** every feed is fetched by the following check

#### Scenario: A feed fetched once is due when its interval passes

- **WHEN** a feed was fetched and its minimum interval is one day
- **THEN** it is fetched again by the first check after that day has passed, and not before

#### Scenario: A minute-level interval is meaningfully shorter than an hour

- **WHEN** a feed was fetched and its minimum interval is one minute, and the application stays visible
- **THEN** it is fetched again within roughly a quarter of a minute of that minute elapsing, rather than being held back by a fixed minute of spread

#### Scenario: Never fetched is always due

- **WHEN** a subscription has never been fetched and its minimum interval is one year
- **THEN** the next check, or a bulk refresh, fetches it

#### Scenario: A bulk refresh honours the interval

- **WHEN** a feed was fetched ten minutes ago, its minimum interval is one hour, and the reader activates the list's refresh action
- **THEN** that feed is not fetched, and the run reports it as skipped

#### Scenario: A single feed refreshed from its row menu is not gated

- **WHEN** the reader chooses the force refresh from a feed's row menu while that feed is inside its minimum interval
- **THEN** the feed is fetched

#### Scenario: A single feed refreshed normally from its row menu is gated

- **WHEN** a feed was fetched ten minutes ago with a one-hour interval, and the reader chooses its ordinary refresh from the feed's row menu
- **THEN** that feed is not fetched, and the refresh reports it as skipped rather than reaching for it

#### Scenario: Retrying failed feeds is not gated

- **WHEN** a run reports a feed as failed, that feed's fetch timestamp was advanced by the attempt, and the reader activates retry
- **THEN** the feed is fetched without waiting for its minimum interval

## ADDED Requirements

### Requirement: Force refresh is an explicit menu choice

The folder row's menu SHALL offer a force refresh beside its ordinary refresh, a feed row's menu SHALL offer a force refresh beside its ordinary refresh, and the "All entries" row's menu SHALL offer a force refresh covering the whole library. Choosing a force refresh SHALL fetch every feed in that scope regardless of each feed's own minimum interval, while the ordinary refresh items on the same menus remain gated. The "All entries" row's menu SHALL be offered whether or not the library holds any unread entries, so the force refresh stays reachable with nothing unread.

Force SHALL be reachable only from those menus: the list's refresh action, its keyboard shortcut, the pull gesture, the schedule's timer, and the automatic check SHALL NOT force-fetch and SHALL keep honouring the interval.

A forced run SHALL remain subject to the same concurrency limit, per-host request pacing, host backoff, and per-run de-duplication as any other run, and its summary SHALL report no feeds skipped for their interval.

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
