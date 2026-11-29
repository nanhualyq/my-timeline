## REMOVED Requirements

### Requirement: Settings dialog hosts the scheduled refresh controls

**Reason**: The section offered one interval for the whole library, which cannot serve a library whose subscriptions publish on different rhythms, and which asked the reader to reason about two things at once: how often the application looks for work, and how short a gap between two fetches of any feed is tolerated. Only the second is the reader's decision, and it is now a property of each subscription. What survives of the section is the one thing that really is a library-wide choice: whether the application updates on its own at all.

**Migration**: The Settings dialog keeps a refresh section holding that switch and the time of the last check, described by "Settings dialog hosts the automatic-updating control". The interval per subscription is set in the feed's edit dialog, and a subscription that has never been given one carries one hour. No stored setting is lost: a library that had the schedule off stays off, and one that had it on stays on with every feed at the default interval until the reader edits individual feeds.

## ADDED Requirements

### Requirement: Settings dialog hosts the automatic-updating control

The Settings dialog SHALL contain a refresh section offering a switch for automatic updating and the time of the last check. Editing the switch SHALL persist the choice immediately and SHALL report the new setting inside the dialog, and the section SHALL state plainly whether automatic updating is on or off.

The section SHALL NOT offer an interval for the whole library, and SHALL NOT report a time at which the next check is due. How often a subscription is fetched is a property of that subscription, set in its own edit dialog, and the section SHALL say so.

#### Scenario: Turning automatic updating on from Settings

- **WHEN** the reader enables automatic updating in the Settings dialog
- **THEN** the dialog reports that it is on and the choice survives a restart

#### Scenario: The dialog reports the last check

- **WHEN** the reader opens the Settings dialog after a check ran
- **THEN** the refresh section shows when it ran

#### Scenario: Turning automatic updating off

- **WHEN** the reader switches automatic updating off
- **THEN** the dialog reports that it is off and no further check fetches anything

#### Scenario: No library-wide interval is offered

- **WHEN** the reader inspects the refresh section
- **THEN** it offers one switch and one statement of the last check, with no interval control and no statement of when the next check is due

#### Scenario: The section names where the interval lives

- **WHEN** the reader looks for a way to make one subscription refresh less often
- **THEN** the refresh section points to the subscription's own edit dialog
