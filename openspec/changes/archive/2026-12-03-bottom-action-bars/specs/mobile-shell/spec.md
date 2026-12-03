## MODIFIED Requirements

### Requirement: The sidebar is an overlay drawer on narrow viewports

On a narrow viewport the sidebar SHALL be reachable from a control that is always visible in the entry list's bottom bar, SHALL open over the list with a dimmed backdrop, and SHALL close on backdrop tap, on selection of a feed, folder, or global view, or on the existing sidebar toggle. Choosing a selection SHALL leave the reader on the entry list for that selection.

#### Scenario: Opening the drawer

- **WHEN** the reader activates the navigation control on a narrow viewport
- **THEN** the sidebar appears over the entry list with a backdrop behind it

#### Scenario: Selecting a feed closes the drawer

- **WHEN** the drawer is open and the reader activates a folder or feed row
- **THEN** the drawer closes and the entry list shows that selection's entries

#### Scenario: Dismissing the drawer without selecting

- **WHEN** the drawer is open and the reader taps the backdrop
- **THEN** the drawer closes and the current selection is unchanged

### Requirement: The reading pane is a separate screen on narrow viewports

On a narrow viewport, selecting an entry SHALL replace the entry list with the reading screen for that entry, and returning from the reading screen SHALL restore the entry list with the entry that is open shown as the selected row and brought into view if it is outside the visible rows. Marking an entry read on opening it SHALL behave as it does on desktop. The reading screen SHALL show no fixed header of its own: the entry's title SHALL open the scrolling article, and the controls and figures the header used to hold SHALL sit in a bar fixed at the foot of the screen — the entry's star and action-menu control, the feed title and publication time, and the return control or unread figure. The entry's title SHALL remain the link to the original article. It SHALL NOT place its actions in a further row of text-labelled buttons.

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

### Requirement: The reading pane's actions live in one menu

On every layout, the reading pane SHALL show the entry's star as an inline icon control and SHALL offer its remaining actions through a single control that opens the application's action menu — beside the star in the header on a wide layout, and beside the star in the bottom bar on a narrow one. The menu SHALL carry the entry's read toggle, the previous and next entry, and — where the platform offers a sharing interface — the entry's two share actions. Actions that cannot be performed at the moment, such as moving past either end of the list, SHALL be present but unavailable rather than silently missing.

On a narrow viewport the read toggle and the previous/next steps SHALL NOT also be drawn inline: the menu is where they are. On a wide viewport they MAY remain inline as shortcuts, and the menu SHALL offer the same items regardless.

The control that opens the menu SHALL carry an accessible name, SHALL present a target of at least 44 by 44 CSS pixels on a touch layout, and every item in the menu SHALL present the same minimum. Opening the menu SHALL change nothing about the entry; dismissing it SHALL change nothing either.

#### Scenario: The star stays inline

- **WHEN** the reading screen is shown
- **THEN** the entry's star is a control shown next to the action-menu control — in the header on a wide layout, in the bottom bar on a narrow one — and not an item in the menu

#### Scenario: The menu holds the rest

- **WHEN** the reader opens the action-menu control
- **THEN** the menu offers the entry's read toggle, the previous entry, the next entry, and the share actions where the platform can share

#### Scenario: The ends of the list

- **WHEN** the open entry is the first or last of the list and the menu is opened
- **THEN** the action for the missing direction is shown as unavailable, and choosing it does nothing

#### Scenario: A narrow header keeps two lines

- **WHEN** the reading screen is shown on a narrow viewport
- **THEN** its chrome stays at most two lines — the title opening the scrolling article, and a bar fixed at the foot of the screen carrying the feed with the publication time beside the star and the menu control — and the article fills the space between them

#### Scenario: A wide layout keeps its shortcuts

- **WHEN** the reading pane is shown beside the other columns
- **THEN** the read toggle and the previous/next steps are still drawn inline, and the menu control opens a menu with the same items

#### Scenario: The menu's items meet the touch minimum

- **WHEN** a touch layout shows the action menu
- **THEN** each item and the control that opened it present a target of at least 44 by 44 CSS pixels

#### Scenario: Dismissing the menu

- **WHEN** the reader dismisses the action menu without choosing an item
- **THEN** the entry is unchanged and the reading screen still shows it

### Requirement: Touch targets are large enough to hit

On a touch layout, every interactive control in the entry list, reading screen, sidebar, dialogs, and the row long-press menu SHALL present a touch target of at least 44 by 44 CSS pixels, and each entry row SHALL remain at least 44 CSS pixels tall, without shrinking the visible row content below its existing layout rules.

#### Scenario: Row controls meet the minimum

- **WHEN** a touch layout renders the entry list's controls and the reading screen's controls — in the header on a wide layout, in the bottom bar on a narrow one
- **THEN** each control's tappable area is at least 44 by 44 CSS pixels

#### Scenario: The row's own targets meet the minimum

- **WHEN** a touch layout renders an entry row
- **THEN** the row is at least 44 CSS pixels tall and every item in its long-press menu is at least 44 by 44 CSS pixels

#### Scenario: Rows keep their proportions

- **WHEN** touch targets are enlarged on a touch layout
- **THEN** entry rows still show cover, title, excerpt, feed label, and time without the meta line overlapping adjacent rows

### Requirement: Content respects system insets

On Android, the narrow layout SHALL keep its topmost and bottommost content clear of the status bar, the navigation gesture area, and the on-screen keyboard, so that the entry list's first rows, the reading screen's title, the fixed bottom bars, and focused inputs are not obscured.

#### Scenario: Header below the status bar

- **WHEN** the application is shown on a device with a status bar
- **THEN** the narrow layout's topmost content — the entry list's first row and the reading screen's title — is fully visible below it

#### Scenario: Bottom bars clear of the navigation area

- **WHEN** the application is shown on a device with a gesture navigation area
- **THEN** the entry list's bottom bar and the reading screen's bottom bar are fully visible, and every control in them is tappable above that area

#### Scenario: Inputs stay visible while typing

- **WHEN** the reader focuses the add-feed field and the on-screen keyboard appears
- **THEN** the field and the action that submits it remain visible above the keyboard
