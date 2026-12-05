## ADDED Requirements

### Requirement: Starred is reachable from the entry list's control row

The entry list's control row SHALL offer a control that switches the list to the
Starred view, on both layouts, without opening the drawer. Activating it while
another selection is shown SHALL select the Starred view; activating it while the
Starred view is shown SHALL return to the selection the reader came from — the
feed, folder or global view selected before — with that list's filter as it stood.
The control SHALL carry an accessible name that names the action it will take,
including the selection it returns to, SHALL show which of the two it is currently
in, and SHALL present a target of at least 44 by 44 CSS pixels on a touch layout.
Selecting a feed or folder from the sidebar SHALL keep behaving as it does today,
and SHALL leave the control ready to return to that selection.

#### Scenario: One activation to Starred from a feed

- **WHEN** the reader is on a feed's list and activates the Starred control
- **THEN** every starred entry is listed newest first and the sidebar highlights Starred

#### Scenario: One activation back to that feed

- **WHEN** the reader is in the Starred view after leaving a feed's list and activates the Starred control again
- **THEN** that feed's list is shown again with the filter it had when the reader left it

#### Scenario: The selection left behind no longer exists

- **WHEN** the feed the reader left was removed while the Starred view was open
- **THEN** the control returns the list to "All entries" rather than to a selection that cannot be listed

#### Scenario: The accessible name says where it goes

- **WHEN** a screen reader reads the Starred control while a feed named "News" is selected, and then again while the Starred view is shown
- **THEN** its accessible name offers switching to Starred first and returning to "News" second

#### Scenario: Choosing a selection from the drawer still wins

- **WHEN** the reader opens the drawer from the bottom bar and selects a folder while the Starred view is shown
- **THEN** that folder's list is shown and the Starred control is ready to return to that folder

## MODIFIED Requirements

### Requirement: Starred view always shows all starred entries

The system SHALL make every starred entry — read or unread — reachable whenever the Starred view is selected, and SHALL NOT offer the unread filter while the Starred view is selected. The unread filter state used by "All entries" SHALL be unaffected by visiting the Starred view.

#### Scenario: Selecting Starred from the unread list

- **WHEN** the user is viewing the unread filter of "All entries" and selects the Starred view
- **THEN** starred entries from any feed are listed newest first with no filter control offered, and every starred entry remains reachable by loading further batches

#### Scenario: Unread filter is not offered in the Starred view

- **WHEN** the Starred view is selected
- **THEN** no unread filter control is displayed, so the starred list cannot be filtered to unread entries

#### Scenario: Returning to All entries keeps its filter

- **WHEN** the user was on the unread filter of "All entries", visits the Starred view, and then reselects "All entries"
- **THEN** the list shows only unread entries again

#### Scenario: Unread filter still works on All entries

- **WHEN** the user selects "All entries" and then the unread filter
- **THEN** only unread entries are listed, newest first

#### Scenario: Scrolling through starred entries

- **WHEN** the user has starred more entries than fit on one batch and reaches the end of the loaded rows
- **THEN** further starred entries are loaded and appended, read and unread alike, with no unread filter applied
