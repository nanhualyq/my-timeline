## MODIFIED Requirements

### Requirement: Only feeds whose content is older than the interval are fetched

Every subscription SHALL carry a minimum interval: the shortest gap allowed between two fetches of it, expressed in whole minutes and no shorter than one minute. A check SHALL fetch a feed only when that feed's own minimum interval has passed since that feed was last fetched, counting any fetch — automatic, manual, or per-feed — as a fetch. A feed that has never been fetched SHALL always be due, whatever interval it carries. An empty library SHALL be reported as empty rather than as nothing due.

A bulk manual refresh — the list's refresh action and its keyboard shortcut, a folder's refresh, and the pull gesture — SHALL honour the same rule. A single subscription's explicit refresh, and the retry of feeds the previous run reported as failed, SHALL NOT be gated by it.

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

- **WHEN** the reader refreshes a feed explicitly from its row menu while that feed is inside its minimum interval
- **THEN** the feed is fetched

#### Scenario: Retrying failed feeds is not gated

- **WHEN** a run reports a feed as failed, that feed's fetch timestamp was advanced by the attempt, and the reader activates retry
- **THEN** the feed is fetched without waiting for its minimum interval

### Requirement: The schedule runs only while the application is visible

A check SHALL run on the application's own timer and SHALL NOT fetch anything while the application is hidden or in the background. The timer's period SHALL be shorter than the shortest minimum interval a subscription may carry, so an interval of one minute is noticed within the minute it elapses. There SHALL be no fetch triggered by arriving at the application: neither returning to the foreground nor starting it fetches anything, and the feeds that went overdue while the application was away are fetched by the following check.

#### Scenario: No fetching while hidden

- **WHEN** the application is in the background and an interval elapses
- **THEN** no feed is fetched until the application is visible again

#### Scenario: Returning catches up

- **WHEN** the application becomes visible after being hidden beyond a feed's minimum interval
- **THEN** nothing is fetched at the moment of returning, and the check that follows fetches that feed

#### Scenario: A check runs while the application is visible

- **WHEN** automatic updating is on and the application is visible
- **THEN** a check runs on its timer and fetches the feeds whose minimum interval has passed

#### Scenario: A minute-long interval is noticed in time

- **WHEN** automatic updating is on, the application is visible, and a feed's minimum interval is one minute
- **THEN** the check that follows its due time is at most one timer period later
