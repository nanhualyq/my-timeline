## MODIFIED Requirements

### Requirement: The reading pane header is a compact single block

The reading pane's header SHALL present its contents as one block rather than as a meta column beside a row of action buttons: the entry's title as the link above, a single muted line carrying the feed's title and the entry's publication time, and the header's controls aligned with the end of that block. On a wide layout the title SHALL take the header's first line with the star and read toggles beside it, and the header SHALL remain fixed above the article — scrolling the article SHALL NOT move or hide it. On a narrow viewport the reading screen SHALL also keep a fixed header: the title SHALL take the header's first line and SHALL remain the link to the original article, the muted line SHALL sit beneath it with the action-menu control and the return control or unread figure, and scrolling the article SHALL move neither the header nor the title. The entry's star SHALL NOT be drawn in a narrow header. On a wide touch layout the previous/next steps SHALL stay in the header. No control on any layout SHALL carry a visible text label as its only content.

#### Scenario: Wide layout header

- **WHEN** the reading pane is displayed on a wide layout
- **THEN** the title and the two icon toggles share the header's first line, the feed title and publication time sit on the muted line below, and no control in the header is labelled only by text

#### Scenario: Narrow layout header

- **WHEN** the reading screen is displayed on a narrow viewport
- **THEN** a fixed header above the article holds the title on its first line and, beneath it, the muted meta line with the action-menu control and the return control or unread figure — and no star among them

#### Scenario: A long title

- **WHEN** the open entry's title is longer than the width available
- **THEN** the title wraps within its own block — beside the icon toggles on a wide layout without pushing them out of the header or out of reach, and within the header on a narrow one without pushing the meta line or its controls out of the header

#### Scenario: Scrolling the article

- **WHEN** the reader scrolls the open article
- **THEN** on both layouts the header, its title link, and its controls stay in place above the article while the article scrolls beneath them
