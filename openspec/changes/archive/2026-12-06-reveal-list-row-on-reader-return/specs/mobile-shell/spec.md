## MODIFIED Requirements

### Requirement: The reading pane is a separate screen on narrow viewports

On a narrow viewport, selecting an entry SHALL replace the entry list with the reading screen for that entry, and whenever the entry list becomes visible again while an entry is open — the reader returning from the reading screen by any of the routes the platform offers, or the viewport widening back to the three-column layout — the list SHALL show the entry that is open as the selected row and bring it into view if it is outside the visible rows. When the row is already within the visible rows, the list's own scroll position SHALL be left as it was. Marking an entry read on opening it SHALL behave as it does on desktop. The reading screen SHALL show no fixed header of its own: the entry's title SHALL open the scrolling article, and the controls and figures the header used to hold SHALL sit in a bar fixed at the foot of the screen — the entry's star and action-menu control, the feed title and publication time, and the return control or unread figure. The entry's title SHALL remain the link to the original article. It SHALL NOT place its actions in a further row of text-labelled buttons.

#### Scenario: Opening an entry

- **WHEN** the reader taps an entry row on a narrow viewport
- **THEN** the reading screen for that entry fills the viewport and the entry is marked read

#### Scenario: Returning to the list

- **WHEN** the reader leaves the reading screen by any of the routes the platform offers
- **THEN** the entry list reappears with the entry that was open as its selected row, visible within the list

#### Scenario: Returning after reading several entries

- **WHEN** the reader opens an entry, swipes through several further entries, and then leaves the reading screen
- **THEN** the entry list is shown with the entry last read as its selected row and visible within the list

#### Scenario: Returning through the platform's back action

- **WHEN** the reader opens an entry, swipes to a further entry, and leaves the reading screen with the platform's back action or back gesture — the only route a platform that provides one offers
- **THEN** the entry list reappears with the entry last read as its selected row, visible within the list

#### Scenario: Crossing back to the wide layout

- **WHEN** the reader has an entry open on a narrow viewport and the viewport widens to the three-column layout
- **THEN** the entry list is shown with the open entry as its selected row and visible within the list

#### Scenario: The reading screen has its own actions

- **WHEN** the reading screen is shown
- **THEN** it offers the entry's star in the bottom bar, the rest of its actions through the bottom bar's menu control, and the link to the original article through the entry's title, and it offers a control that returns to the list only where the platform provides no back action of its own

#### Scenario: The actions do not cost a row

- **WHEN** the reading screen is shown on a narrow viewport
- **THEN** the entry's title opens the scrolling article with no fixed header above it, the feed title and publication time, the star, and the menu control occupy the bar fixed at the foot of the screen without a further row of text buttons, and the article fills the space above that bar

#### Scenario: The title scrolls with the article

- **WHEN** the reader scrolls the open article on a narrow viewport
- **THEN** the title scrolls away with the article while the bottom bar stays fixed at the foot of the screen

#### Scenario: Every action is still reachable

- **WHEN** the reader is inside an article on a touch device and wants to star it, mark it read or unread, move to another entry, or open the original article
- **THEN** all of them remain available on the reading screen, each with a target of at least 44 by 44 CSS pixels
