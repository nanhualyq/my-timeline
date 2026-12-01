## MODIFIED Requirements

### Requirement: User can edit a feed in a dialog

The system SHALL provide an edit dialog for a feed, opened from its row menu, containing a folder assignment control that moves the feed between folders or to uncategorized, a custom title input, a minimum-interval control, and read-only status information (feed URL, last fetched time, last fetch error). A custom title SHALL persist across refreshes — subsequent fetches SHALL NOT overwrite it — and clearing the custom title SHALL revert the displayed title to the feed-provided one. Removal SHALL NOT be part of the dialog.

The minimum-interval control SHALL take a whole number greater than zero and a unit chosen from a fixed set — minutes, hours, days, weeks, months, years — and SHALL open showing the value the feed currently carries. A subscription that has not been given one SHALL carry one hour. A minute SHALL be the shortest expressible interval, so one minute is accepted and anything shorter is refused. A month SHALL count as thirty days and a year as three hundred and sixty-five days. Saving the dialog with the interval unchanged SHALL leave it as it was, and the control SHALL NOT offer a value the application cannot represent.

#### Scenario: Assigning a folder from the dialog

- **WHEN** the user opens a feed's edit dialog, chooses a folder, and saves
- **THEN** the feed appears nested under that folder in the sidebar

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
