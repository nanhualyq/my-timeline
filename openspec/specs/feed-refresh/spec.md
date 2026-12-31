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


### Requirement: Force refresh is an explicit menu choice

The folder row's menu SHALL offer a force refresh beside its ordinary refresh, a feed row's menu SHALL offer a force refresh beside its ordinary refresh, and the "All entries" row's menu SHALL offer a force refresh covering the whole library. Choosing a force refresh SHALL fetch every feed in that scope regardless of each feed's own minimum interval, while the ordinary refresh items on the same menus remain gated. The "All entries" row's menu SHALL be offered whether or not the library holds any unread entries, so the force refresh stays reachable with nothing unread.

Force SHALL be reachable only from those menus: the list's refresh action, its keyboard shortcut, the pull gesture, the schedule's timer, and the automatic check SHALL NOT force-fetch and SHALL keep honouring the interval.

A forced run SHALL remain subject to the same concurrency limit, per-host request pacing, and per-run de-duplication as any other run, and it SHALL skip no feed for its interval.

#### Scenario: Force refresh of a folder

- **WHEN** a feed in a folder was fetched ten minutes ago, its minimum interval is one hour, and the reader chooses the folder's force refresh
- **THEN** that feed is fetched rather than skipped for its interval

#### Scenario: Force refresh of the whole library

- **WHEN** every feed in the library is inside its minimum interval and the reader chooses the force refresh from the "All entries" row's menu
- **THEN** every feed is fetched and none is skipped for its interval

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


### Requirement: A run finishing while the reader is not looking is reported with a system notification

When a refresh run finishes while the reader is not looking at the application AND the refresh-notification setting is enabled, the application SHALL surface the number of entries the run added as a system notification, so a run that finishes into a window nobody is watching still reaches them. The setting SHALL default to off: with the default setting, a finished run SHALL NOT notify on any platform, and the sidebar counts and the list's unread indicator remain the report. "Not looking" SHALL be judged by whichever signal the platform actually reports when the reader goes away: a desktop window that is covered by other windows loses focus while staying visible, and an application sent to the background on mobile becomes hidden while its focus state is not dependable — so neither signal alone is sufficient on both. The notification SHALL report only the added-entry count; failures and skips are not reported anywhere in the application.

When the reader is looking at the application, a finished run SHALL NOT notify even when the setting is enabled: the new entries arriving in the list are the report.

On a platform that requires a runtime permission for system notifications, the application SHALL request it at the moment the reader enables the setting, while the application is focused, before it can be needed — not at startup, when the default-off setting means there is nothing to ask for. If permission is refused or unavailable, the application SHALL fall back silently to the behavior without notifications and SHALL NOT treat the refusal as an error.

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
- **THEN** no system notification is shown

#### Scenario: A focused run does not notify

- **WHEN** a run finishes while the reader is looking at the application and has added entries
- **THEN** no system notification is shown

#### Scenario: Nothing added means no notification

- **WHEN** a run finishes while the reader is not looking and added no entries
- **THEN** no system notification is shown

#### Scenario: Refused permission degrades quietly

- **WHEN** the reader has denied the notification permission, the setting is enabled, and a run finishes while the reader is not looking
- **THEN** no notification is attempted and no error is raised

#### Scenario: Disabling the setting stops notifications at once

- **WHEN** the reader turns the refresh-notification setting off and a later run finishes while they are not looking
- **THEN** no system notification is shown, without a restart


### Requirement: Feeds are fetched only when their own minimum interval has passed

Every subscription SHALL carry a minimum interval: the shortest gap allowed between two fetches of it, expressed in whole minutes and no shorter than one minute. A check SHALL fetch a feed only when that feed's own minimum interval has passed since that feed was last fetched, counting any fetch — automatic, manual, or per-feed — as a fetch. A feed that has never been fetched SHALL always be due, whatever interval it carries. An empty library SHALL start no run.

A bulk manual refresh — the list's refresh action and its keyboard shortcut, a folder's refresh, and the pull gesture — SHALL honour the same rule unless the reader has chosen a force refresh for that scope from a menu. A single subscription's row menu SHALL offer both a normal refresh, which the rule gates, and a force refresh, which it does not.

The gap a check actually leaves between two fetches of a feed SHALL NOT exceed that feed's minimum interval by more than one check period, whatever per-feed spread the schedule adds to keep a batch of feeds from sharing a due time.

#### Scenario: A recently fetched feed is skipped

- **WHEN** a check runs two minutes after the reader refreshed one feed by hand, and that feed's minimum interval is thirty minutes
- **THEN** that feed is not fetched and the other eligible feeds are

#### Scenario: Nothing is eligible

- **WHEN** a check runs and no feed's minimum interval has passed
- **THEN** no feed is fetched and nothing is reported to the reader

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
- **THEN** that feed is not fetched while the other eligible feeds are

#### Scenario: A single feed refreshed from its row menu is not gated

- **WHEN** the reader chooses the force refresh from a feed's row menu while that feed is inside its minimum interval
- **THEN** the feed is fetched

#### Scenario: A single feed refreshed normally from its row menu is gated

- **WHEN** a feed was fetched ten minutes ago with a one-hour interval, and the reader chooses its ordinary refresh from the feed's row menu
- **THEN** that feed is left alone rather than reached for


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


### Requirement: A paused feed takes part in no refresh scope

Every subscription SHALL carry a pause switch, off by default. While a
subscription is paused, no refresh scope SHALL fetch it: the automatic check, the
list's refresh action and its keyboard shortcut, the pull gesture, a folder's
refresh, the whole-library force refresh, and the subscription's own refresh
(ordinary or force) SHALL all leave it out.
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

#### Scenario: Resuming restores fetching

- **WHEN** the reader resumes a paused feed and its minimum interval has passed
- **THEN** the next check or refresh fetches it as any other feed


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
