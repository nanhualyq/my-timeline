## MODIFIED Requirements

### Requirement: The reading pane is a separate screen on narrow viewports

On a narrow viewport, selecting an entry SHALL replace the entry list with the reading screen for that entry, and returning from the reading screen SHALL restore the entry list with the entry that is open shown as the selected row and brought into view if it is outside the visible rows. Marking an entry read on opening it SHALL behave as it does on desktop.

#### Scenario: Opening an entry

- **WHEN** the reader taps an entry row on a narrow viewport
- **THEN** the reading screen for that entry fills the viewport and the entry is marked read

#### Scenario: Returning to the list

- **WHEN** the reader leaves the reading screen by any of the routes the platform offers
- **THEN** the entry list reappears with the entry that was open as its selected row, visible within the list

#### Scenario: Returning after reading several entries

- **WHEN** the reader opens an entry, swipes through several further entries, and then leaves the reading screen
- **THEN** the entry list is shown with the entry last read as its selected row and visible within the list

#### Scenario: The reading screen has its own actions

- **WHEN** the reading screen is shown
- **THEN** it offers the entry's read toggle, the entry's star toggle, and the link to the original article, and it offers a control that returns to the list only where the platform provides no back action of its own

## ADDED Requirements

### Requirement: The return control follows the platform's back action

On a narrow viewport, the reading screen SHALL show a visible control that returns to the entry list only where the platform provides no back action the reader can perform. Where the platform does provide one — an Android back button or back gesture, which the application already unwinds — the reading screen SHALL NOT duplicate it with its own control.

#### Scenario: No duplicate control on Android

- **WHEN** the reading screen is shown on a device whose platform provides a back action
- **THEN** the reading screen shows no control that returns to the entry list, and the platform's back action returns to the list as before

#### Scenario: A platform without a back action keeps the control

- **WHEN** the reading screen is shown on a narrow viewport whose platform provides no back action
- **THEN** the reading screen shows the control that returns to the entry list, and activating it returns to the list

### Requirement: The reading screen reports the selection's remaining unread entries

On a narrow viewport, the reading screen SHALL show how many entries of the current selection are still unread, occupying the position the return control occupies where that control is shown. The figure SHALL describe the selection whose list the screen was opened from — a single feed, a folder including its feeds, or the whole library under the "All entries" view — and SHALL NOT report only the rows the list has loaded. The figure SHALL include a visible unit rather than being a bare number, SHALL decrease when an entry becomes read while the screen is open, and SHALL increase when an entry is marked unread. It SHALL be informational: it SHALL NOT be a control, SHALL NOT be focusable, and activating it SHALL change nothing.

#### Scenario: Opening the first unread entry of a feed

- **WHEN** the reader opens an entry from a feed with 12 unread entries
- **THEN** the reading screen shows "12 unread" and, because opening marks the entry read, then shows "11 unread"

#### Scenario: A folder figure covers its feeds

- **WHEN** the reader opens an entry from a folder holding two feeds with 3 and 4 unread entries
- **THEN** the reading screen reports 7 unread

#### Scenario: The figure follows the reader

- **WHEN** the reader swipes to further unread entries, or marks the open entry unread
- **THEN** the figure decreases or increases to match the selection's unread entries

#### Scenario: Nothing unread remains

- **WHEN** every entry of the current selection is read
- **THEN** the reading screen shows no unread figure, neither a zero nor an empty badge

#### Scenario: Starred shelf has no unread figure

- **WHEN** the reading screen is shown for an entry opened from the Starred selection
- **THEN** no unread figure is shown

#### Scenario: The figure is not a control

- **WHEN** the reader taps or activates the unread figure
- **THEN** the screen does not navigate, mark anything read, or otherwise change state
