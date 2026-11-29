## ADDED Requirements

### Requirement: The reading pane's title opens the original article

The reading pane SHALL render the open entry's title as the link to that entry's original article, and activating it SHALL open the article in the external browser while the application stays on the entry. The link SHALL carry the entry's URL as its target, so the platform's own link affordances — copying the link address, following it from a context menu — keep working. Where the entry has no link, the title SHALL be plain text and SHALL NOT be interactive. The pane SHALL NOT present a separate control whose purpose is to open the original article.

#### Scenario: Activating the title

- **WHEN** the reader activates the title of an entry that has a link
- **THEN** the article opens in the external browser and the reading pane still shows that entry

#### Scenario: The link address is available from the title

- **WHEN** the reader invokes the platform's link action on the title
- **THEN** the entry's original URL is what the platform offers

#### Scenario: An entry without a link

- **WHEN** the open entry has no link
- **THEN** its title is displayed as plain text that does nothing when activated, and the pane offers no other way to open an original article

### Requirement: The reading pane's read toggle is an icon control

The reading pane SHALL present its read/unread toggle as an icon-only control with no visible text label. Its glyph SHALL show the entry's current state — an open eye for a read entry, an eye struck through for an unread entry — and its accessible name SHALL state the action it performs: "Mark entry unread" for a read entry and "Mark entry read" for an unread one. Its purpose SHALL be carried by that accessible name rather than by a pressed state or a tooltip. Activating it SHALL have exactly the effect of the pane's existing read toggle: the open entry's read state changes, its list row and the sidebar's unread counts follow, and the glyph and accessible name update to offer the opposite action. The control SHALL keep the hit area the pane's controls require on a touch layout — at least 44 by 44 CSS pixels — even though it draws no button box.

#### Scenario: Marking the open entry read

- **WHEN** the reader activates the read toggle while reading an unread entry
- **THEN** the entry becomes read, the glyph becomes an open eye, and the control now offers "Mark entry unread"

#### Scenario: Marking the open entry unread

- **WHEN** the reader activates the read toggle while reading a read entry
- **THEN** the entry becomes unread, the glyph becomes a struck-through eye, and the sidebar's unread count increases

#### Scenario: The purpose is not only a tooltip

- **WHEN** the read toggle is shown on a touch layout
- **THEN** its purpose and target are available from its accessible name, without hovering

#### Scenario: The icon is still tappable

- **WHEN** a touch layout shows the read toggle with no button box around it
- **THEN** its tappable area is at least 44 by 44 CSS pixels

### Requirement: The reading pane header is a compact single block

The reading pane's header SHALL present its contents as one block rather than as a meta column beside a row of action buttons: the entry's title as the link above, a single muted line carrying the feed's title and the entry's publication time, and the star and read toggles aligned with the end of that block. On a wide layout the title SHALL take the header's first line with the controls beside it; on a narrow viewport the controls MAY share the meta line instead of occupying a further line. The narrow layout's return control or unread figure and its touch previous/next steps SHALL keep their current positions. The header SHALL NOT contain a control whose only content is a visible text label, and it SHALL remain fixed above the article on every layout — scrolling the article SHALL NOT move or hide it.

#### Scenario: Wide layout header

- **WHEN** the reading pane is displayed on a wide layout
- **THEN** the title and the two icon toggles share the header's first line, the feed title and publication time sit on the muted line below, and no control in the header is labelled only by text

#### Scenario: Narrow layout header

- **WHEN** the reading screen is displayed on a narrow viewport
- **THEN** the title, the muted meta line, and the icon toggles fit in the header without a further row of text buttons, and the article begins immediately below

#### Scenario: A long title

- **WHEN** the open entry's title is longer than the width available
- **THEN** the title wraps without pushing the icon toggles out of the header or out of reach

#### Scenario: Scrolling the article

- **WHEN** the reader scrolls the open article
- **THEN** the header, its title link, and its controls stay in place above the article
