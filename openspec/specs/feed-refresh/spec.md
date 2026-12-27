## Purpose

Keeps the local library current without the reader asking for each fetch, and makes every fetch legible while it runs: automatic updating the reader turns on, a minimum interval per subscription, a single shared refresh runner behind every trigger, polite per-host request pacing, live per-feed progress in a floating panel, and a summary that says what the run actually added and what it left alone.

## Requirements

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

### Requirement: Feeds on the same host are fetched one at a time

A run SHALL fetch feeds from different hosts in parallel, bounded by a concurrency limit, and SHALL NEVER have more than one request in flight to the same host at a time. Two consecutive requests to the same host SHALL be separated by a delay, and the run's dispatch order SHALL spread its first requests across the distinct hosts it has targets for rather than exhausting one host first. Feeds are grouped by hostname for this purpose.

#### Scenario: Two feeds on one host do not overlap

- **WHEN** a run fetches two feeds whose URLs share a hostname, and both are eligible
- **THEN** the second request starts only after the first has finished

#### Scenario: Many feeds on one host do not crowd out the others

- **WHEN** a run's targets are mostly on one host with a few on other hosts
- **THEN** the feeds on other hosts are fetched concurrently with that host's first feed, not queued behind its whole queue

#### Scenario: Different hosts run in parallel

- **WHEN** a run's targets are spread across several hosts
- **THEN** several requests are in flight at the same time, up to the concurrency limit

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

### Requirement: A run reports its progress while it is in flight

A run SHALL report, as it proceeds, how many feeds it has finished out of how many it is fetching and the outcome of each feed. The application SHALL present this in a floating panel that shows the completed count, the outcome of the feeds finished so far, and which feed is failing and why. The panel SHALL NOT block interaction with the rest of the application, SHALL NOT be a modal dialog, and SHALL NOT appear for a run that finishes before the reader could notice it.

#### Scenario: Progress is visible during a long run

- **WHEN** a run fetches twenty feeds and takes several seconds
- **THEN** the panel shows the completed count rising before the run ends

#### Scenario: A failing feed names its reason

- **WHEN** a feed fails because the server answered with an error status
- **THEN** the panel names that feed and shows the reason it failed

#### Scenario: The reader keeps working during a run

- **WHEN** a run is in flight and the reader opens an entry or changes the selection
- **THEN** the application responds and the run continues

#### Scenario: A short run does not flash a panel

- **WHEN** a run finishes almost immediately
- **THEN** no panel is presented for it, and its summary is not lost

### Requirement: A run ends with a summary the reader can act on

When a run finishes the panel SHALL report how many entries were added, or that none were added, and — when a feed failed — how many feeds failed, with each failure listed. It SHALL report nothing else: feed counts and skipped feeds stay out of the summary. That summary SHALL withdraw on its own when nothing failed, whether or not feeds were skipped, and SHALL remain, with a way to retry the failed feeds and a way to dismiss it, when a feed failed. A retry SHALL fetch only the failed feeds.

A bulk refresh in which every feed was skipped SHALL still be reported: the reader who asked for a refresh sees the summary rather than nothing happening.

#### Scenario: A clean run summarizes and withdraws

- **WHEN** a run fetches every feed successfully
- **THEN** the summary reports the number of entries added and nothing else, then withdraws without the reader dismissing it

#### Scenario: A run with failures stays

- **WHEN** a run finishes with two failed feeds
- **THEN** the summary stays and reports the added entries and the two failed feeds, both failures are listed, and a retry action is offered

#### Scenario: Retrying fetches only what failed

- **WHEN** the reader activates the retry action on a summary listing two failed feeds
- **THEN** only those two feeds are fetched

#### Scenario: Newly added entries are counted

- **WHEN** a run stores twelve entries that the library did not hold before
- **THEN** the summary reports twelve added entries

#### Scenario: Skipped feeds stay out of the summary

- **WHEN** a bulk refresh covers twelve feeds and eight of them are inside their minimum interval
- **THEN** only the four due feeds are fetched, and the summary names neither the fetched nor the skipped count

#### Scenario: A refresh with nothing due still reports

- **WHEN** the reader activates the list's refresh action and every feed is inside its minimum interval
- **THEN** the panel is shown reporting that no entries were added

### Requirement: A run finishing while the reader is not looking is reported with a system notification

When a refresh run finishes while the reader is not looking at the application AND the refresh-notification setting is enabled, the application SHALL surface the number of entries the run added as a system notification, so a summary that opens into a window nobody is watching still reaches them. The setting SHALL default to off: with the default setting, a finished run SHALL NOT notify on any platform, and the in-app panel plus the sidebar counts remain the report. "Not looking" SHALL be judged by whichever signal the platform actually reports when the reader goes away: a desktop window that is covered by other windows loses focus while staying visible, and an application sent to the background on mobile becomes hidden while its focus state is not dependable — so neither signal alone is sufficient on both. The notification SHALL report only the added-entry count; failures and skips remain the in-app panel's report. A run that added no entries SHALL NOT notify. The in-app panel SHALL keep behaving as it does for a run the reader is watching; the notification is an additional channel, not a replacement.

When the reader is looking at the application, a finished run SHALL NOT notify even when the setting is enabled: the panel they are looking at is the report.

On a platform that requires a runtime permission for system notifications, the application SHALL request it at the moment the reader enables the setting, while the application is focused, before it can be needed — not at startup, when the default-off setting means there is nothing to ask for. If permission is refused or unavailable, the application SHALL fall back silently to today's behavior — the in-app panel only — and SHALL NOT treat the refusal as an error.

Enabling or disabling the setting SHALL take effect for the next finished run, without a restart.

#### Scenario: A run completes after the reader switched away

- **WHEN** the reader has enabled the refresh-notification setting, a refresh run is in flight, the reader switches to another application, and the run finishes having added twelve entries
- **THEN** a system notification reports twelve added entries

#### Scenario: A covered desktop window completes a run

- **WHEN** the refresh-notification setting is enabled, automatic updating is on, the desktop window is visible but covered by other windows, and a run finishes having added three entries
- **THEN** a system notification reports three added entries

#### Scenario: A backgrounded mobile run notifies even though focus state disagrees

- **WHEN** the refresh-notification setting is enabled, a refresh run is in flight on a mobile platform, the reader sends the application to the background (the document reports hidden while its focus state still reads as focused), and the run finishes having added one entry
- **THEN** a system notification reports one added entry

#### Scenario: The default setting notifies nobody

- **WHEN** a refresh run finishes while the reader is not looking, having added entries, and no refresh-notification choice has been saved
- **THEN** no system notification is shown and the in-app panel remains the report

#### Scenario: A focused run does not notify

- **WHEN** a run finishes while the reader is looking at the application and has added entries
- **THEN** no system notification is shown and the in-app panel reports the run as it does today

#### Scenario: Nothing added means no notification

- **WHEN** a run finishes while the reader is not looking and added no entries
- **THEN** no system notification is shown

#### Scenario: Refused permission degrades quietly

- **WHEN** the reader has denied the notification permission, the setting is enabled, and a run finishes while the reader is not looking
- **THEN** no notification is attempted and the in-app panel remains the only report

#### Scenario: Disabling the setting stops notifications at once

- **WHEN** the reader turns the refresh-notification setting off and a later run finishes while they are not looking
- **THEN** no system notification is shown, without a restart

### Requirement: A run can be stopped

While a run is in flight the reader SHALL be able to stop it. Stopping SHALL prevent further feeds from being fetched, SHALL keep the results already recorded, and SHALL leave the run's summary reporting that it was stopped early and how many feeds it completed.

#### Scenario: Stopping a long run

- **WHEN** the reader stops a run partway through
- **THEN** no further feeds are fetched, the completed feeds keep their results, and the summary says it was stopped

#### Scenario: Stopping does not undo a stored feed

- **WHEN** a feed was fetched successfully before the run was stopped
- **THEN** its entries remain stored and its error state stays cleared

### Requirement: The refresh panel does not collide with the undo offer

The refresh panel and the undo offer that follows a batch mark SHALL be presented in one stacked region rather than overlapping each other, and both SHALL sit below any dialog the reader has open. The panel's content SHALL be announced to assistive technology without moving focus out of the reader's current control.

#### Scenario: Both notices at once

- **WHEN** a batch mark shows its undo offer while a run is reporting progress
- **THEN** both notices are readable at the same time and neither covers the other

#### Scenario: A dialog stays on top

- **WHEN** the reader opens a dialog while the panel is showing
- **THEN** the dialog is above the panel and usable

#### Scenario: Progress is announced without stealing focus

- **WHEN** the panel reports progress while the reader is typing in a field
- **THEN** the announcement does not move focus out of that field

### Requirement: A paused feed takes part in no fetch

Every subscription SHALL carry a pause switch, off by default. While a
subscription is paused, no refresh scope SHALL fetch it: the automatic check, the
list's refresh action and its keyboard shortcut, the pull gesture, a folder's
refresh, the whole-library force refresh, the subscription's own refresh
(ordinary or force), and the retry of failed feeds SHALL all leave it out.
Pausing SHALL NOT be lifted by a force refresh, and a paused feed SHALL NOT count
as skipped for its minimum interval. Resuming SHALL restore the subscription to
the ordinary interval rules without an immediate fetch triggered by the switch
itself.

#### Scenario: The schedule leaves a paused feed alone

- **WHEN** automatic updating runs and one subscription is paused
- **THEN** that subscription is not fetched while the others are

#### Scenario: A bulk refresh leaves a paused feed alone

- **WHEN** the reader triggers a refresh of the whole library, a folder, or the list's selection while a subscription is paused
- **THEN** that subscription is not fetched and the other eligible feeds are

#### Scenario: Force does not resume a paused feed

- **WHEN** a feed is paused and the reader chooses the whole-library or the feed's own force refresh
- **THEN** that feed is not fetched

#### Scenario: Retry leaves a paused feed alone

- **WHEN** a run failed on a feed that is paused before the reader activates retry
- **THEN** the retry does not fetch that feed

#### Scenario: Resuming restores fetching

- **WHEN** the reader resumes a paused feed and its minimum interval has passed
- **THEN** the next check or refresh fetches it as any other feed
