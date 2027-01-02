## MODIFIED Requirements

### Requirement: A row's actions live in one menu

A row SHALL offer all its actions in a single menu, in this order: toggle the
entry's star, fetch the entry's full text, mark the rendered entries above it
read, edit the feed that provided the entry, delete that feed. The full-text
fetch item SHALL be present only when the entry's link is an `http` or `https`
URL, and SHALL be present but unavailable, labelled as fetching, while a
full-text fetch is in flight. The two feed actions SHALL act on the feed the
row's entry came from, not on the feed currently selected in the sidebar, and
SHALL reach the same dialog and the same confirmed removal the sidebar offers
for that feed. The batch item SHALL be present only when unread entries above
the row are rendered, and SHALL NOT be shown as an unavailable item; the two
feed actions SHALL be present on every row. The menu SHALL present the same
items in the same order wherever it is opened.

Where a pointer can hover, the menu SHALL be opened by the row's actions control
and by activating the row's context menu, and neither opening an existing entry
nor changing the selection. The actions control SHALL be visible for the row the
pointer is over, the row the entry cursor is on, and the row that holds keyboard
focus, so the menu is reachable without pointing at the row first. Where no
pointer can hover, the row SHALL render no actions control and the menu SHALL be
opened by a long press.

A menu opened over the list SHALL be drawn entirely inside the window and SHALL
NOT be clipped by the row it belongs to or by the list it is drawn over.

#### Scenario: The menu lists the row's actions

- **WHEN** the reader opens the menu of a row with an article link and 3 unread
  entries above it
- **THEN** it offers the star toggle, the full-text fetch item, an item stating
  that 3 entries above become read, an item that edits the entry's feed, and a
  destructive item that deletes that feed, in that order

#### Scenario: Nothing unread above the row

- **WHEN** the reader opens the menu of a row with no unread entries above it
- **THEN** it offers no batch item and still offers the full-text fetch item and
  the two feed items

#### Scenario: A row whose entry has no article link

- **WHEN** the reader opens the menu of a row whose entry has no `http` or
  `https` link
- **THEN** the menu offers no full-text fetch item and still offers the other
  items in their order

#### Scenario: A full-text fetch is in flight

- **WHEN** the reader opens a row's menu while a full-text fetch is running
- **THEN** the full-text fetch item is present but unavailable and says a fetch
  is in progress

#### Scenario: Opening the menu does not open the entry

- **WHEN** the reader opens a row's menu from its control or by right-clicking
  the row
- **THEN** the menu opens over the list and the reading pane keeps showing the
  entry it showed

#### Scenario: The control is visible for the cursor row

- **WHEN** the reader moves the entry cursor with the keyboard to a row and the
  pointer is elsewhere
- **THEN** that row's actions control is visible without the reader pointing at
  it

#### Scenario: A touch row renders no actions control

- **WHEN** the list is displayed on a touch layout
- **THEN** no row renders an actions control, and a long press on a row opens
  the menu

#### Scenario: A row near the bottom of the list

- **WHEN** the reader opens the menu of a row close to the bottom edge of the
  window
- **THEN** the whole menu is drawn inside the window with every item reachable

#### Scenario: The feed actions act on the row's own feed

- **WHEN** the list shows every feed's entries and the reader opens the menu on
  a row of one feed and chooses the edit action
- **THEN** the dialog that opens edits that row's feed, and not another feed's

#### Scenario: The menu closes when the list scrolls

- **WHEN** the reader opens a row's menu and then scrolls the list
- **THEN** the menu closes rather than being left over a different row
