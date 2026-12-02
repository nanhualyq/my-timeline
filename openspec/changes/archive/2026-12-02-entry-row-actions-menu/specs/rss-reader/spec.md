## MODIFIED Requirements

### Requirement: User can remove a feed

The system SHALL allow the user to remove a subscription, and removal SHALL also remove its stored entries. Removal SHALL be offered from a feed's own menu in the sidebar and from the actions menu of any entry row whose entry came from that feed, so a feed whose folder is collapsed can still be removed from its entries. Both routes SHALL ask for confirmation naming the feed and SHALL proceed only when the reader confirms. When the list is scoped to the removed feed, the selection SHALL fall back to "All entries", and an open entry that belonged to the removed feed SHALL close.

#### Scenario: Removing a feed

- **WHEN** the user removes a feed from the sidebar and confirms
- **THEN** the feed and all its entries disappear from the application and do not reappear after a restart

#### Scenario: Removing a feed from an entry row

- **WHEN** the user opens the actions menu of a row of that feed, chooses to delete the feed, and confirms
- **THEN** that feed and all its entries disappear, and the row the menu was opened on is no longer in the list

#### Scenario: Declining the confirmation

- **WHEN** the user opens a removal and dismisses the confirmation
- **THEN** the feed, its entries, and the current selection are unchanged

#### Scenario: Removing the feed the list is showing

- **WHEN** the user removes the feed whose entries the list is scoped to
- **THEN** the list falls back to "All entries" and any open entry of that feed closes

### Requirement: User can edit a feed in a dialog

The system SHALL provide an edit dialog for a feed, opened from that feed's menu in the sidebar and from the actions menu of any entry row whose entry came from that feed, containing a folder assignment control that moves the feed between folders or to uncategorized, a custom title input, a minimum-interval control, and read-only status information (feed URL, last fetched time, last fetch error). A custom title SHALL persist across refreshes — subsequent fetches SHALL NOT overwrite it — and clearing the custom title SHALL revert the displayed title to the feed-provided one. Removal SHALL NOT be part of the dialog.

The minimum-interval control SHALL take a whole number greater than zero and a unit chosen from a fixed set — minutes, hours, days, weeks, months, years — and SHALL open showing the value the feed currently carries. A subscription that has not been given one SHALL carry one hour. A minute SHALL be the shortest expressible interval, so one minute is accepted and anything shorter is refused. A month SHALL count as thirty days and a year as three hundred and sixty-five days. Saving the dialog with the interval unchanged SHALL leave it as it was, and the control SHALL NOT offer a value the application cannot represent.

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
