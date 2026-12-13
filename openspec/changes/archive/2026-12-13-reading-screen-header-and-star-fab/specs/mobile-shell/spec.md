## ADDED Requirements

### Requirement: The reading screen's star sits at the foot of the screen

On a narrow viewport the reading screen SHALL offer the entry's star as a persistent control drawn over the foot of the article rather than in the header. It SHALL show the entry's current star state, SHALL toggle that star when activated without scrolling or navigating the article, SHALL present a target of at least 44 by 44 CSS pixels on a touch layout, and SHALL stay legible over the article's content. Holding it SHALL open the reading screen's action menu and SHALL NOT change the star. It SHALL be drawn only on a narrow viewport, where the header holds no star, and SHALL NOT appear on a wide layout. It SHALL sit clear of the system's navigation gesture area and of any report the application shows at the foot of the screen.

#### Scenario: Starring from the foot of the article

- **WHEN** the reader activates the floating star control on a narrow reading screen
- **THEN** the open entry becomes starred, the control shows the starred state, and the article neither scrolls nor navigates

#### Scenario: Unstarring the same way

- **WHEN** the reader activates the floating star control while the open entry is starred
- **THEN** the entry is no longer starred and the control shows the unstarred state

#### Scenario: Holding the control opens the menu without starring

- **WHEN** the reader holds the floating star control past the hold threshold
- **THEN** the reading screen's action menu opens, the entry's star is unchanged, and releasing the press afterwards changes nothing

#### Scenario: The header keeps a visible route to the same menu

- **WHEN** the reader wants the reading screen's actions without holding any control
- **THEN** the action-menu control in the header opens the same menu

#### Scenario: A report at the foot does not cover the control

- **WHEN** a refresh or sync report is shown at the foot of the screen while the reading screen is open
- **THEN** the floating star control remains visible and tappable, with the report stacked below it rather than over it

#### Scenario: The wide layout keeps its star in the header

- **WHEN** the reading pane is displayed on a wide layout
- **THEN** no floating star control is drawn, and the header's star toggles the entry as it does today

#### Scenario: Clear of the system's gesture area

- **WHEN** the reading screen is shown on a device with a gesture navigation area
- **THEN** the floating star control sits above that area and is tappable there

### Requirement: The reading screen is a separate screen on narrow viewports

On a narrow viewport, selecting an entry SHALL replace the entry list with the reading screen for that entry, and whenever the entry list becomes visible again while an entry is open — the reader returning from the reading screen by any of the routes the platform offers, or the viewport widening back to the three-column layout — the list SHALL show the entry that is open as the selected row and bring it into view if it is outside the visible rows. When the row is already within the visible rows, the list's own scroll position SHALL be left as it was. Marking an entry read on opening it SHALL behave as it does on desktop. The reading screen SHALL show a fixed header of its own: the entry's title SHALL open that header as the link to the original article, and the feed title and publication time, the action-menu control, and the return control or unread figure SHALL sit with it; the entry's star SHALL sit in the floating control at the foot of the reading screen instead. The header SHALL stay in place while the article scrolls beneath it. It SHALL NOT place its actions in a further row of text-labelled buttons.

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
- **THEN** it offers the entry's star through the floating control at the foot of the screen, the rest of its actions through the header's menu control, and the link to the original article through the entry's title in the header, and it offers a control that returns to the list only where the platform provides no back action of its own

#### Scenario: The actions do not cost a row

- **WHEN** the reading screen is shown on a narrow viewport
- **THEN** its chrome is the fixed header — the title on the first line, the feed with the publication time, the menu control, and the return control or unread figure on the second — plus the floating star control over the article's foot, no action is placed in a further row of text-labelled buttons, and the article fills the space between them

#### Scenario: The title stays with the header

- **WHEN** the reader scrolls the open article on a narrow viewport
- **THEN** the header and the title it holds stay in place above the article while the article scrolls, and the title does not leave the screen

#### Scenario: Every action is still reachable

- **WHEN** the reader is inside an article on a touch device and wants to star it, mark it read or unread, move to another entry, or open the original article
- **THEN** all of them remain available on the reading screen, each with a target of at least 44 by 44 CSS pixels

## REMOVED Requirements

### Requirement: The reading pane is a separate screen on narrow viewports

**Reason**: The reading screen's chrome is rewritten — it regains a fixed header holding the title, the meta line, and the menu control, with the star moving to the floating control at the foot — so the requirement that pinned a header-less screen with a scrolling title and a foot bar no longer describes the screen, and its scenario "The title scrolls with the article" inverts.

**Migration**: Read "The reading screen is a separate screen on narrow viewports" above, which keeps every scenario of this requirement that still holds and replaces the inverted one with "The title stays with the header".

## MODIFIED Requirements

### Requirement: The reading pane's actions live in one menu

On every layout, the reading pane SHALL show the entry's star as an icon control of its own — in the header on a wide layout, in the floating control at the foot of the reading screen on a narrow one — and SHALL offer its remaining actions through a single control that opens the application's action menu. The menu SHALL carry the entry's read toggle, the previous and next entry, an action that returns the article to its beginning, and — where the platform offers a sharing interface — the entry's two share actions. Actions that cannot be performed at the moment, such as moving past either end of the list, SHALL be present but unavailable rather than silently missing.

On a narrow viewport the read toggle and the previous/next steps SHALL NOT also be drawn inline: the menu is where they are. On a wide viewport they MAY remain inline as shortcuts, and the menu SHALL offer the same items regardless. The menu SHALL be reachable on every layout from its control in the header, which requires no gesture, and on a narrow viewport also from the floating star control when it is held; both routes SHALL open the same menu with the same items.

The control that opens the menu SHALL carry an accessible name, SHALL present a target of at least 44 by 44 CSS pixels on a touch layout, and every item in the menu SHALL present the same minimum. Opening the menu SHALL change nothing about the entry; dismissing it SHALL change nothing either.

#### Scenario: The star stays inline

- **WHEN** the reading screen is shown
- **THEN** the entry's star is a control of its own — in the header on a wide layout, in the floating control at the foot of the reading screen on a narrow one — and not an item in the menu

#### Scenario: The menu holds the rest

- **WHEN** the reader opens the action-menu control
- **THEN** the menu offers the entry's read toggle, the previous entry, the next entry, the action that returns the article to its beginning, and the share actions where the platform can share

#### Scenario: The ends of the list

- **WHEN** the open entry is the first or last of the list and the menu is opened
- **THEN** the action for the missing direction is shown as unavailable, and choosing it does nothing

#### Scenario: Returning to the beginning of the article

- **WHEN** the reader has scrolled into an article and chooses the action that returns to its beginning
- **THEN** the article is scrolled back to its first element, and the entry, its star, and its read state are unchanged

#### Scenario: A narrow header keeps two lines

- **WHEN** the reading screen is shown on a narrow viewport
- **THEN** its chrome stays at most two lines — the title on the header's first line, and the feed with the publication time beside the menu control and the return control or unread figure on the second — with the star in the floating control over the article's foot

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

- **WHEN** a touch layout renders the entry list's controls and the reading screen's controls — in the header on a wide layout, and on a narrow one in the header and in the floating star control
- **THEN** each control's tappable area is at least 44 by 44 CSS pixels

#### Scenario: The row's own targets meet the minimum

- **WHEN** a touch layout renders an entry row
- **THEN** the row is at least 44 CSS pixels tall and every item in its long-press menu is at least 44 by 44 CSS pixels

#### Scenario: Rows keep their proportions

- **WHEN** touch targets are enlarged on a touch layout
- **THEN** entry rows still show cover, title, excerpt, feed label, and time without the meta line overlapping adjacent rows

### Requirement: Content respects system insets

On Android, the narrow layout SHALL keep its topmost and bottommost content clear of the status bar, the navigation gesture area, and the on-screen keyboard, so that the entry list's first rows, the reading screen's header and title, the entry list's bottom bar, the reading screen's floating star control, and focused inputs are not obscured.

#### Scenario: Header below the status bar

- **WHEN** the application is shown on a device with a status bar
- **THEN** the narrow layout's topmost content — the entry list's first row and the reading screen's title in its header — is fully visible below it

#### Scenario: Bottom bars clear of the navigation area

- **WHEN** the application is shown on a device with a gesture navigation area
- **THEN** the entry list's bottom bar and the reading screen's floating star control are fully visible, and every control in them is tappable above that area

#### Scenario: Inputs stay visible while typing

- **WHEN** the reader focuses the add-feed field and the on-screen keyboard appears
- **THEN** the field and the action that submits it remain visible above the keyboard
