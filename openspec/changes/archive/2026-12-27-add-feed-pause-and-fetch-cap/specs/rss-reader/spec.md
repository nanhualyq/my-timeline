## ADDED Requirements

### Requirement: A feed keeps only its configured number of entries per fetch

Every subscription SHALL carry an optional per-fetch entry limit, absent by
default, meaning no limit. When a limit of N is set, every fetch of that
subscription — including the collection that creates it and every later refresh —
SHALL store only the first N entries of the feed's own entry list and discard
the remaining entries before they are written. The limit SHALL NOT delete entries
already stored when it is set or narrowed. Clearing the limit SHALL restore
storing every entry a later fetch offers, and widening it SHALL admit the
previously discarded entries on that fetch.

#### Scenario: A large fetch is trimmed to the limit

- **WHEN** a feed configured with a limit of 20 offers 200 entries in one fetch
- **THEN** only its first 20 entries are stored and the other 180 are not

#### Scenario: The limit does not delete stored entries

- **WHEN** a feed holding 50 stored entries has its limit narrowed to 10 and is refreshed
- **THEN** the 50 stored entries remain and new entries beyond the first 10 of the fetch are not stored

#### Scenario: No limit stores every entry

- **WHEN** a feed has no limit set and offers 200 entries
- **THEN** all 200 entries are stored

#### Scenario: Widening the limit admits the earlier entries

- **WHEN** a feed with a limit of 10 stored its first 10 entries and the limit is raised to 20 before the next fetch
- **THEN** the next fetch stores the entries from 11 through 20 as well

## MODIFIED Requirements

### Requirement: Feed row actions live in a menu

The system SHALL expose a feed row's actions — edit, refresh, force refresh,
pause or resume fetching, and remove — through a single dropdown menu control on
that row, and the row SHALL display the feed's icon, its title, its unread badge,
a paused indicator while fetching is paused, and that menu control. While a feed
is paused, its refresh and force refresh menu items SHALL be present but not
activatable.

#### Scenario: Feed menu contents

- **WHEN** the user opens a feed row's menu
- **THEN** it offers "Edit…", "Refresh", "Force refresh", a pause or resume item naming the current state, and "Remove"

#### Scenario: Pausing from the feed menu

- **WHEN** the user chooses "Pause fetching" from a feed's menu
- **THEN** fetching that feed is paused, the row shows its paused indicator, and the menu offers "Resume fetching" while its refresh actions are not activatable

#### Scenario: Resuming from the feed menu

- **WHEN** the user chooses "Resume fetching" from a paused feed's menu
- **THEN** fetching that feed resumes and the paused indicator is gone

#### Scenario: Row shows only title and count

- **WHEN** a feed row is rendered
- **THEN** it shows the feed title, its unread badge, and the menu control, with no inline refresh button, folder select, or remove button beside the name

#### Scenario: Row shows icon

- **WHEN** a feed has an icon URL set or discovered
- **THEN** the feed row displays the icon (or a letter avatar when none is set) beside the title

### Requirement: User can edit a feed in a dialog

The system SHALL provide an edit dialog for a feed, opened from that feed's menu
in the sidebar and from the actions menu of any entry row whose entry came from
that feed, containing a folder assignment control that moves the feed between
folders or to uncategorized, a custom title input, a minimum-interval control, a
per-fetch entry-limit control, a pause-fetching switch, and read-only status
information (feed URL, last fetched time, last fetch error). A custom title SHALL
persist across refreshes — subsequent fetches SHALL NOT overwrite it — and
clearing the custom title SHALL revert the displayed title to the feed-provided
one. Removal SHALL NOT be part of the dialog.

The minimum-interval control SHALL take a whole number greater than zero and a
unit chosen from a fixed set — minutes, hours, days, weeks, months, years — and
SHALL open showing the value the feed currently carries. A subscription that has
not been given one SHALL carry one hour. A minute SHALL be the shortest
expressible interval, so one minute is accepted and anything shorter is refused.
A month SHALL count as thirty days and a year as three hundred and sixty-five
days. Saving the dialog with the interval unchanged SHALL leave it as it was, and
the control SHALL NOT offer a value the application cannot represent.

The per-fetch entry-limit control SHALL accept either an empty value, meaning no
limit, or a whole number of one or more entries. A subscription that has not been
given a limit SHALL carry none. Saving a value that is not a whole number of one
or more SHALL report the problem and leave the stored limit unchanged. The pause
switch SHALL open reflecting whether fetching is currently paused, and the status
information's next-fetch line SHALL say the feed is paused while the switch is
on.

The dialog holds fields the reader fills in, so clicking the overlay SHALL NOT
close it — in particular a text-selection drag that starts in a field and is
released outside the dialog, which reports its click on the overlay, SHALL leave
the dialog and its draft in place. Escape and the dialog's own Cancel control
remain the ways to dismiss it.

#### Scenario: Pausing from the dialog

- **WHEN** the user turns on the pause switch in a feed's edit dialog and saves
- **THEN** the feed is paused, its row shows the paused indicator, and it takes part in no fetch until resumed

#### Scenario: Setting a per-fetch entry limit

- **WHEN** the user enters a limit of twenty entries in the edit dialog and saves, then reopens it
- **THEN** the control shows twenty and the limit is stored on the feed

#### Scenario: Clearing the entry limit

- **WHEN** the user empties a previously set entry limit and saves
- **THEN** the feed returns to taking every entry its fetches offer

#### Scenario: An unrepresentable entry limit is refused

- **WHEN** the user enters zero, a fraction, or a negative number as the entry limit and saves
- **THEN** the dialog reports the problem and the stored limit is unchanged

#### Scenario: Assigning a folder from the dialog

- **WHEN** the user opens a feed's edit dialog, chooses a folder, and saves
- **THEN** the feed appears nested under that folder in the sidebar

#### Scenario: Opening the dialog from an entry row

- **WHEN** the user opens the actions menu of a row of that feed and chooses to edit the feed
- **THEN** the dialog opens for that row's feed, showing its current title, folder, and interval

#### Scenario: Setting a custom title

- **WHEN** the user sets a custom title and later refreshes the feed
- **THEN** the sidebar and reading pane keep showing the custom title after the refresh

#### Scenario: Clearing a custom title

- **WHEN** the user clears a previously set custom title and saves
- **THEN** the displayed title reverts to the title provided by the feed

#### Scenario: Status info is read-only

- **WHEN** the user opens the edit dialog
- **THEN** the feed URL, last fetched time, and last fetch error are shown and cannot be edited there

#### Scenario: A new subscription shows the default interval

- **WHEN** the user opens the edit dialog of a feed that has never had its interval set
- **THEN** the control shows one hour

#### Scenario: Setting an interval

- **WHEN** the user enters a value and a unit for the minimum interval and saves
- **THEN** reopening the dialog shows the same value and the same unit, and the feed is not fetched again until that gap has passed

#### Scenario: A day saved and reopened is still a day

- **WHEN** the user sets the minimum interval to one day and reopens the dialog
- **THEN** the control shows one day rather than an equivalent count of minutes or hours

#### Scenario: A sub-hour interval can be chosen

- **WHEN** the user sets the minimum interval to five minutes and reopens the dialog
- **THEN** the control shows five minutes, and the stored interval is five minutes

#### Scenario: One minute is the shortest accepted interval

- **WHEN** the user enters one minute and saves
- **THEN** the interval is stored, and the dialog shows when the feed may next be fetched

#### Scenario: A value the application cannot represent is refused

- **WHEN** the user enters a value of zero, a fraction, or a number outside the representable range and saves
- **THEN** the dialog reports the problem and the stored interval is unchanged
