## ADDED Requirements

### Requirement: Stored entries carry an author name and an author avatar URL

For each entry it stores, the system SHALL persist the entry's author as a
display name and, when the ingestion path knows one, an absolute author avatar
URL. Both fields are optional: an entry whose source declares no author is stored
with no author, and an entry whose source knows no avatar is stored with no
avatar URL even when its author name is known. From a feed, the author name SHALL
be read from the entry's own author metadata — the Atom author's name, the Dublin
Core `dc:creator`, or an RSS 2.0 `<author>` value — with a parenthesised name
extracted from an RSS 2.0 author value such as `editor@example.com (Jane Doe)`
and a value that is only an email address discarded; a feed-level author SHALL
NOT be applied to its entries. No avatar URL SHALL be derived for a feed entry
from standard feed markup. A source that reads its own data SHALL supply the
author and the avatar URL it already knows for the entries it produces. The
author and avatar URL SHALL be refreshed together with the entry's other derived
fields when the entry is stored again, and SHALL NOT be backfilled for entries
stored before these fields existed. The fields are local ingest data and SHALL
NOT be carried in the sync document.

#### Scenario: A feed entry that declares an author

- **WHEN** a fetched entry declares an author name in its Atom author, Dublin Core
  creator, or a parenthesised RSS 2.0 author value
- **THEN** the stored entry carries that author name and no avatar URL

#### Scenario: A feed entry whose author is a bare email address

- **WHEN** a fetched entry's only author value is a bare email address
- **THEN** the stored entry carries no author

#### Scenario: A feed-level author is not copied to entries

- **WHEN** a feed declares an author at the feed level and its entries declare
  none of their own
- **THEN** those entries carry no author

#### Scenario: A source that knows an author and an avatar

- **WHEN** a source collects an entry with an author display name and an avatar
  URL
- **THEN** the stored entry carries both the name and the absolute avatar URL

#### Scenario: A stored entry without an author

- **WHEN** an entry collected from a source that declares no author is stored
- **THEN** it is stored successfully with no author and no avatar URL

#### Scenario: Re-fetching updates the author

- **WHEN** a feed that previously declared no author is fetched again and now
  declares one for an entry
- **THEN** the stored entry carries the new author

#### Scenario: Entries stored before the fields existed

- **WHEN** the application opens a database whose entries predate the author
  fields
- **THEN** those entries carry no author until their feed is fetched again

## MODIFIED Requirements

### Requirement: The reading pane header is a compact single block

The reading pane's header SHALL present its contents as one block rather than as a meta column beside a row of action buttons: the entry's title as the link above, a single muted line carrying the entry's author when it has one, the feed's title and the entry's publication time, and the header's controls aligned with the end of that block. The author SHALL lead that line, drawn as the author's avatar followed by the author's name when an avatar URL is stored and as the name alone otherwise, and the author name SHALL be the label that yields width — ellipsizing before the feed title, the publication time, or any control is pushed out. On a wide layout the title SHALL take the header's first line with the star and read toggles beside it, and the header SHALL remain fixed above the article — scrolling the article SHALL NOT move or hide it. On a narrow viewport the reading screen SHALL also keep a fixed header: the title SHALL take the header's first line and SHALL remain the link to the original article, the muted line SHALL sit beneath it with the action-menu control and the return control or unread figure, and scrolling the article SHALL move neither the header nor the title. The entry's star SHALL NOT be drawn in a narrow header. On a wide touch layout the previous/next steps SHALL stay in the header. No control on any layout SHALL carry a visible text label as its only content.

#### Scenario: Wide layout header

- **WHEN** the reading pane is displayed on a wide layout
- **THEN** the title and the two icon toggles share the header's first line, the feed title and publication time sit on the muted line below, and no control in the header is labelled only by text

#### Scenario: Narrow layout header

- **WHEN** the reading screen is displayed on a narrow viewport
- **THEN** a fixed header above the article holds the title on its first line and, beneath it, the muted meta line with the action-menu control and the return control or unread figure — and no star among them

#### Scenario: An entry with an author

- **WHEN** the open entry carries an author name
- **THEN** the muted line of the header shows the author's name, preceded by the author's avatar when one is stored, ahead of the feed title and the publication time

#### Scenario: An entry whose author has no avatar

- **WHEN** the open entry carries an author name and no avatar URL
- **THEN** the muted line shows the author's name with no avatar and no empty slot where an avatar would be

#### Scenario: A long author name

- **WHEN** the open entry's author name is longer than the space the muted line has for it
- **THEN** the author name ends in an ellipsis while the feed title, the publication time, and the header's controls all stay visible

#### Scenario: A long title

- **WHEN** the open entry's title is longer than the width available
- **THEN** the title wraps within its own block — beside the icon toggles on a wide layout without pushing them out of the header or out of reach, and within the header on a narrow one without pushing the meta line or its controls out of the header

#### Scenario: Scrolling the article

- **WHEN** the reader scrolls the open article
- **THEN** on both layouts the header, its title link, and its controls stay in place above the article while the article scrolls beneath them
