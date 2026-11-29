## MODIFIED Requirements

### Requirement: One refresh runs at a time and no feed is fetched twice

Every trigger — the list's refresh action, its keyboard shortcut, a folder's or feed's own refresh, the pull gesture, and the automatic check — SHALL be served by one shared run. While a run is in flight, a further trigger SHALL NOT start a second concurrent run and SHALL NOT fetch a feed the in-flight run has already dispatched or completed. A trigger asking for feeds the in-flight run does not cover SHALL add those feeds to it.

#### Scenario: A second trigger during a run adds nothing

- **WHEN** the reader activates the refresh action twice in quick succession
- **THEN** each feed is fetched once and one summary is reported

#### Scenario: A narrower trigger during a full run

- **WHEN** a full run is in flight and the reader pulls to refresh the feed they have selected
- **THEN** that feed is not fetched a second time and the run's summary covers it once

#### Scenario: A wider trigger during a run adds feeds

- **WHEN** a run for one folder is in flight and the reader triggers a refresh of all feeds
- **THEN** the feeds outside that folder are added to the same run

### Requirement: The reader can schedule refreshes

The system SHALL offer automatic updating as a switch, and SHALL keep the chosen value across application restarts. The switch SHALL be stored with the device's own library and SHALL NOT be carried into or read from the sync document, so two installations may run different choices. The application SHALL report when it last looked for feeds to fetch.

The section SHALL state plainly whether automatic updating is on or off, and SHALL NOT offer an interval control: how often a subscription is fetched is a property of that subscription, set in the subscription's own edit dialog.

#### Scenario: Turning the schedule on

- **WHEN** the reader enables automatic updating
- **THEN** the application begins checking for feeds whose minimum interval has passed, without any further action

#### Scenario: The choice survives a restart

- **WHEN** the reader enables or disables automatic updating, closes the application, and starts it again
- **THEN** the choice is unchanged

#### Scenario: The schedule is not shared

- **WHEN** an installation with automatic updating on syncs with an installation that has it off
- **THEN** neither installation's choice changes

#### Scenario: The schedule is off by default

- **WHEN** the application is started for the first time
- **THEN** no automatic check runs until the reader enables it

#### Scenario: No interval is offered for the whole library

- **WHEN** the reader inspects the refresh section
- **THEN** it offers a switch and the time of the last check, and no control that sets one interval for every feed

### Requirement: Only feeds whose content is older than the interval are fetched

Every subscription SHALL carry a minimum interval: the shortest gap allowed between two fetches of it. A check SHALL fetch a feed only when that feed's own minimum interval has passed since that feed was last fetched, counting any fetch — automatic, manual, or per-feed — as a fetch. A feed that has never been fetched SHALL always be due, whatever interval it carries. An empty library SHALL be reported as empty rather than as nothing due.

A bulk manual refresh — the list's refresh action and its keyboard shortcut, a folder's refresh, and the pull gesture — SHALL honour the same rule. A single subscription's explicit refresh, and the retry of feeds the previous run reported as failed, SHALL NOT be gated by it.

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

A check SHALL run on the application's own timer and SHALL NOT fetch anything while the application is hidden or in the background. There SHALL be no fetch triggered by arriving at the application: neither returning to the foreground nor starting it fetches anything, and the feeds that went overdue while the application was away are fetched by the following check.

#### Scenario: No fetching while hidden

- **WHEN** the application is in the background and an interval elapses
- **THEN** no feed is fetched until the application is visible again

#### Scenario: Returning catches up

- **WHEN** the application becomes visible after being hidden beyond a feed's minimum interval
- **THEN** nothing is fetched at the moment of returning, and the check that follows fetches that feed

#### Scenario: A check runs while the application is visible

- **WHEN** automatic updating is on and the application is visible
- **THEN** a check runs on its timer and fetches the feeds whose minimum interval has passed

### Requirement: A run ends with a summary the reader can act on

When a run finishes the panel SHALL report how many feeds were fetched, how many entries were added, how many feeds failed, and how many feeds were skipped because their minimum interval had not passed. The summary SHALL name when the next skipped feed becomes due. That summary SHALL withdraw on its own when nothing failed, whether or not feeds were skipped, and SHALL remain, with a way to retry the failed feeds and a way to dismiss it, when a feed failed. A retry SHALL fetch only the failed feeds.

A bulk refresh in which every feed was skipped SHALL still be reported: the reader who asked for a refresh learns that nothing was fetched and why, rather than seeing nothing happen.

#### Scenario: A clean run summarizes and withdraws

- **WHEN** a run fetches every feed successfully
- **THEN** the summary reports the feed count and the number of entries added, then withdraws without the reader dismissing it

#### Scenario: A run with failures stays

- **WHEN** a run finishes with two failed feeds
- **THEN** the summary stays, both failures are listed, and a retry action is offered

#### Scenario: Retrying fetches only what failed

- **WHEN** the reader activates the retry action on a summary listing two failed feeds
- **THEN** only those two feeds are fetched

#### Scenario: Newly added entries are counted

- **WHEN** a run stores twelve entries that the library did not hold before
- **THEN** the summary reports twelve added entries

#### Scenario: Skipped feeds are counted

- **WHEN** a bulk refresh covers twelve feeds and eight of them are inside their minimum interval
- **THEN** the summary reports four feeds fetched and eight skipped

#### Scenario: A refresh with nothing due still reports

- **WHEN** the reader activates the list's refresh action and every feed is inside its minimum interval
- **THEN** the summary reports that no feed was fetched, how many were skipped, and when the next one becomes due
