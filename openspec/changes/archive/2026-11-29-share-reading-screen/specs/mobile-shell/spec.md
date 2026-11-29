## ADDED Requirements

### Requirement: The reading pane's actions live in one menu

On every layout, the reading pane SHALL show the entry's star as an inline icon control and SHALL offer its remaining actions through a single control in the header that opens the application's action menu. The menu SHALL carry the entry's read toggle, the previous and next entry, and — where the platform offers a sharing interface — the entry's two share actions. Actions that cannot be performed at the moment, such as moving past either end of the list, SHALL be present but unavailable rather than silently missing.

On a narrow viewport the read toggle and the previous/next steps SHALL NOT also be drawn inline: the menu is where they are. On a wide viewport they MAY remain inline as shortcuts, and the menu SHALL offer the same items regardless.

The control that opens the menu SHALL carry an accessible name, SHALL present a target of at least 44 by 44 CSS pixels on a touch layout, and every item in the menu SHALL present the same minimum. Opening the menu SHALL change nothing about the entry; dismissing it SHALL change nothing either.

#### Scenario: The star stays inline

- **WHEN** the reading screen is shown
- **THEN** the entry's star is a control in the header itself, not an item in the menu

#### Scenario: The menu holds the rest

- **WHEN** the reader opens the header's menu control
- **THEN** the menu offers the entry's read toggle, the previous entry, the next entry, and the share actions where the platform can share

#### Scenario: The ends of the list

- **WHEN** the open entry is the first or last of the list and the menu is opened
- **THEN** the action for the missing direction is shown as unavailable, and choosing it does nothing

#### Scenario: A narrow header keeps two lines

- **WHEN** the reading screen is shown on a narrow viewport
- **THEN** its header is at most two lines — the title, and the feed with the publication time beside the star and the menu control — and the article starts directly below it

#### Scenario: A wide layout keeps its shortcuts

- **WHEN** the reading pane is shown beside the other columns
- **THEN** the read toggle and the previous/next steps are still drawn inline, and the menu control opens a menu with the same items

#### Scenario: The menu's items meet the touch minimum

- **WHEN** a touch layout shows the action menu
- **THEN** each item and the control that opened it present a target of at least 44 by 44 CSS pixels

#### Scenario: Dismissing the menu

- **WHEN** the reader dismisses the action menu without choosing an item
- **THEN** the entry is unchanged and the reading screen still shows it

## MODIFIED Requirements

### Requirement: The reading pane is a separate screen on narrow viewports

On a narrow viewport, selecting an entry SHALL replace the entry list with the reading screen for that entry, and returning from the reading screen SHALL restore the entry list with the entry that is open shown as the selected row and brought into view if it is outside the visible rows. Marking an entry read on opening it SHALL behave as it does on desktop. The reading screen SHALL offer the entry's star as an icon control in the header, SHALL offer its remaining actions through the header's action-menu control, and SHALL offer the link to the original article as the entry's title. It SHALL NOT place its actions in a further row of text-labelled buttons.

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
- **THEN** it offers the entry's star in the header, the rest of its actions through the header's menu control, and the link to the original article through the entry's title, and it offers a control that returns to the list only where the platform provides no back action of its own

#### Scenario: The actions do not cost a row

- **WHEN** the reading screen is shown on a narrow viewport
- **THEN** the entry's title, the feed title and publication time, the star, and the menu control occupy the header without a further row of text buttons, and the article starts directly below the header

#### Scenario: Every action is still reachable

- **WHEN** the reader is inside an article on a touch device and wants to star it, mark it read or unread, move to another entry, or open the original article
- **THEN** all of them remain available on the reading screen, each with a target of at least 44 by 44 CSS pixels

### Requirement: Back navigation unwinds the narrow layout

On a narrow viewport, the system back action SHALL close the reading screen when it is open, otherwise close the drawer when it is open, and otherwise leave the application. The same unwinding SHALL apply to an open dialog or overlay, which SHALL close first — including the reading screen's action menu and an entry row's long-press menu, which SHALL close before the reading screen or the list beneath them.

#### Scenario: Back from the reading screen

- **WHEN** the reading screen is open and the reader performs the system back action
- **THEN** the reading screen closes and the entry list is shown

#### Scenario: Back from the drawer

- **WHEN** the entry list is shown with the drawer open and the reader performs the system back action
- **THEN** the drawer closes and the entry list remains

#### Scenario: Back from an open dialog

- **WHEN** a dialog is open on a narrow viewport and the reader performs the system back action
- **THEN** the dialog closes and the underlying view is unchanged

#### Scenario: Back from the reading screen's action menu

- **WHEN** the reading screen's action menu is open and the reader performs the system back action
- **THEN** the menu closes, the reading screen remains open on the same entry, and a further back action closes the reading screen

#### Scenario: Back at the top level

- **WHEN** the entry list is shown with no drawer, screen, or dialog open and the reader performs the system back action
- **THEN** the application leaves, as the platform expects
