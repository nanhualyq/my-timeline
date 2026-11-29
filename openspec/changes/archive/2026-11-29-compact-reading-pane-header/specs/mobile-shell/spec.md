## MODIFIED Requirements

### Requirement: The reading pane is a separate screen on narrow viewports

On a narrow viewport, selecting an entry SHALL replace the entry list with the reading screen for that entry, and returning from the reading screen SHALL restore the entry list with the entry that is open shown as the selected row and brought into view if it is outside the visible rows. Marking an entry read on opening it SHALL behave as it does on desktop. The reading screen SHALL offer the entry's read toggle and star toggle as icon controls and the link to the original article as the entry's title, and SHALL NOT place its actions in a further row of text-labelled buttons.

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
- **THEN** it offers the entry's read toggle as an icon control, the entry's star toggle, and the link to the original article through the entry's title, and it offers a control that returns to the list only where the platform provides no back action of its own

#### Scenario: The actions do not cost a row

- **WHEN** the reading screen is shown on a narrow viewport
- **THEN** the entry's title, the feed title and publication time, and the two icon toggles occupy the header without a further row of text buttons, and the article starts directly below the header

#### Scenario: Every action is still reachable

- **WHEN** the reader is inside an article on a touch device and wants to star it, mark it read or unread, or open the original article
- **THEN** all three remain available on the reading screen, each with a target of at least 44 by 44 CSS pixels
