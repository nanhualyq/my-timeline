## MODIFIED Requirements

### Requirement: An entry row shows cover, title, excerpt, feed label, and time

Each entry row SHALL display, when available, a cover thumbnail, the entry title, a plain-text excerpt, the display name of the feed that provided the entry, and the entry's time. A row SHALL additionally keep its existing read indicator. A row SHALL show its starred state as a marker in the row's meta line and SHALL NOT reserve a control slot for it. Where a pointer can hover, a row SHALL additionally keep its star control and SHALL offer the entry's actions menu through the control described by the row-actions requirement below. On a touch layout the row SHALL NOT render a star control or an actions control, and the star SHALL be reachable by a leftward drag on the row while the row's actions SHALL be reachable through a long press. The feed display name SHALL be the same name the sidebar shows for that feed, including any custom title the reader has set.

#### Scenario: An entry with every detail available

- **WHEN** an entry with a cover image, an excerpt, and a resolvable feed is listed
- **THEN** its row shows the cover thumbnail, the title, the excerpt, the feed's display name, and the relative time, plus the star control and the actions control where a pointer can hover

#### Scenario: A feed the reader has renamed

- **WHEN** an entry belongs to a feed for which the reader has set a custom title
- **THEN** the row's feed label shows that custom title, not the title supplied by the feed

#### Scenario: A starred row on a touch layout

- **WHEN** a starred entry is listed on a touch layout
- **THEN** its row shows the starred state as a marker and offers no star control or actions control

#### Scenario: The row's width goes to its content

- **WHEN** a row is listed on a touch layout
- **THEN** the title and excerpt extend to the row's trailing edge, with no space held for a control the row does not show

#### Scenario: A starred row where a pointer can hover

- **WHEN** a starred entry is listed where a pointer can hover
- **THEN** its row shows the star control in its starred appearance, and does not duplicate that state as a second marker

## ADDED Requirements

### Requirement: A row's actions live in one menu

A row SHALL offer all its actions in a single menu, in this order: toggle the entry's star, mark the rendered entries above it read, edit the feed that provided the entry, delete that feed. The two feed actions SHALL act on the feed the row's entry came from, not on the feed currently selected in the sidebar, and SHALL reach the same dialog and the same confirmed removal the sidebar offers for that feed. The batch item SHALL be present only when unread entries above the row are rendered, and SHALL NOT be shown as an unavailable item; the two feed actions SHALL be present on every row. The menu SHALL present the same items in the same order wherever it is opened.

Where a pointer can hover, the menu SHALL be opened by the row's actions control and by activating the row's context menu, and neither opening an existing entry nor changing the selection. The actions control SHALL be visible for the row the pointer is over, the row the entry cursor is on, and the row that holds keyboard focus, so the menu is reachable without pointing at the row first. Where no pointer can hover, the row SHALL render no actions control and the menu SHALL be opened by a long press.

A menu opened over the list SHALL be drawn entirely inside the window and SHALL NOT be clipped by the row it belongs to or by the list it is drawn over.

#### Scenario: The menu lists the row's actions

- **WHEN** the reader opens the menu of a row with 3 unread entries above it
- **THEN** it offers the star toggle, an item stating that 3 entries above become read, an item that edits the entry's feed, and a destructive item that deletes that feed, in that order

#### Scenario: Nothing unread above the row

- **WHEN** the reader opens the menu of a row with no unread entries above it
- **THEN** it offers no batch item and still offers the two feed items

#### Scenario: Opening the menu does not open the entry

- **WHEN** the reader opens a row's menu from its control or by right-clicking the row
- **THEN** the menu opens over the list and the reading pane keeps showing the entry it showed

#### Scenario: The control is visible for the cursor row

- **WHEN** the reader moves the entry cursor with the keyboard to a row and the pointer is elsewhere
- **THEN** that row's actions control is visible without the reader pointing at it

#### Scenario: A touch row renders no actions control

- **WHEN** the list is displayed on a touch layout
- **THEN** no row renders an actions control, and a long press on a row opens the menu

#### Scenario: A row near the bottom of the list

- **WHEN** the reader opens the menu of a row close to the bottom edge of the window
- **THEN** the whole menu is drawn inside the window with every item reachable

#### Scenario: The feed actions act on the row's own feed

- **WHEN** the list shows every feed's entries and the reader opens the menu on a row of one feed and chooses the edit action
- **THEN** the dialog that opens edits that row's feed, and not another feed's

#### Scenario: The menu closes when the list scrolls

- **WHEN** the reader opens a row's menu and then scrolls the list
- **THEN** the menu closes rather than being left over a different row
