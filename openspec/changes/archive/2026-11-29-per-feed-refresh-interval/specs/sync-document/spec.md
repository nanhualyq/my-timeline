## MODIFIED Requirements

### Requirement: The sync document carries shared library state by stable key

The system SHALL define a versioned sync document that describes the parts of a library more than one installation shares: folders, feeds with their folder assignment, custom title, and minimum refresh interval, per-entry stars and read marks, and the removal of feeds and folders. Every record in the document SHALL be identified by a key that survives copying to another installation, never by a local integer id.

The document SHALL NOT contain entry bodies, entry headlines, entry excerpts, cover images, fetch timestamps, or fetch errors. A feed's minimum interval is shared, but when that feed was last fetched is not: each installation keeps its own fetch record and re-acquires content on its own. Neither the choice to update automatically nor that choice's timing SHALL appear in the document.

#### Scenario: Exported document holds shared state only

- **WHEN** the reader exports a sync document from a library with feeds, folders, stars, and read entries
- **THEN** the document identifies each feed by its feed URL, each folder by its own generated identifier, and each starred or read entry by the pairing of its feed URL and its entry identifier
- **AND** the document contains no entry headlines, entry bodies, or fetch timestamps

#### Scenario: A subscription's minimum interval travels

- **WHEN** an installation whose feed carries a minimum interval of one day exports a document and another installation imports it
- **THEN** that subscription's minimum interval is one day on both installations

#### Scenario: The last fetch does not travel

- **WHEN** the reader exports a document after refreshing a feed
- **THEN** the document carries no record of when that feed was last fetched, and importing it leaves the other installation's fetch record untouched

#### Scenario: The automatic-updating choice does not travel

- **WHEN** an installation that updates automatically syncs with one that does not
- **THEN** the document carries neither choice, and neither installation's setting changes

#### Scenario: Local numeric ids do not appear in the document

- **WHEN** the reader exports a document and then imports it into an installation whose local rows have different numeric ids
- **THEN** every folder, feed, star, and read mark still applies to the intended item

#### Scenario: Document declares its own format version

- **WHEN** the reader exports a document
- **THEN** the document states the format version it was written with

### Requirement: Two documents merge into a single document

The system SHALL merge two sync documents into one document that represents the union of both. Merging SHALL be order-independent and idempotent: merging A with B in either order yields the same result, and merging a document with itself changes nothing.

Subscriptions SHALL union by feed URL. A folder present in either document SHALL be present in the result. For each independently settable value — a feed's custom title, a feed's folder assignment, a feed's minimum refresh interval, and an entry's star and read state — the merge SHALL resolve to a single value.

#### Scenario: Subscriptions from both sides survive

- **WHEN** one document lists feeds A and B and another lists feeds B and C
- **THEN** the merged document lists feeds A, B, and C, with B appearing once

#### Scenario: Merging is symmetric

- **WHEN** the same two documents are merged in the opposite order
- **THEN** the result is identical
- **AND** merging the result with either input again leaves it unchanged

#### Scenario: A star set on either side is kept

- **WHEN** one document marks an entry starred and the other does not mention that entry
- **THEN** the merged document marks it starred

#### Scenario: A minimum interval from either side is kept

- **WHEN** one document gives a feed a minimum interval of one hour and the other gives the same feed one of one day, both recorded at the same ordering value
- **THEN** the merged document carries one of the two values, and merging the same pair in the opposite order yields the same document

### Requirement: Conflicting values resolve by recorded order, not by clock time

Each independently settable value SHALL carry a monotonically increasing ordering value, and a conflict between two different values for the same field SHALL resolve to the one with the higher ordering value. The system SHALL NOT compare wall-clock timestamps to decide which of two values is newer.

The ordering value of an installation's own edits SHALL be strictly greater than any ordering value it has observed from a merged document, so that an edit made after seeing a remote value always wins over that value.

An absent value and a value that has never been set SHALL be treated as different from an explicit "false", so that clearing a star or marking an entry unread can be propagated instead of being silently reinstated by the other side.

#### Scenario: Later edit wins over an observed remote value

- **WHEN** an installation imports a document in which a feed's custom title is "Old name" and then the reader renames that feed to "New name"
- **THEN** exporting and merging that document elsewhere yields "New name"

#### Scenario: An interval edited in either direction wins while it is current

- **WHEN** one installation raises a feed's minimum interval and another lowers the same feed's interval, and the raising one is the later edit
- **THEN** the merged result carries the raised value, whichever order the documents are merged in

#### Scenario: Equal values do not disturb the ordering value

- **WHEN** a merge finds the same value on both sides for a field
- **THEN** the resulting document keeps that value unchanged

#### Scenario: Clearing a star propagates

- **WHEN** one document clears a star that the other document still contains as set
- **THEN** the merged result reflects the clearing when the clearing carries the higher ordering value

#### Scenario: Skewed clocks do not change the outcome

- **WHEN** two installations with system clocks set far apart edit the same field
- **THEN** the merged result is decided by the recorded ordering values, not by the clock readings
