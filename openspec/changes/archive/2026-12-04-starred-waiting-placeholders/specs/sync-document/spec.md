## MODIFIED Requirements

### Requirement: The sync document carries shared library state by stable key

The system SHALL define a versioned sync document that describes the parts of a library more than one installation shares: folders, feeds with their folder assignment, custom title, and minimum refresh interval, per-entry stars and read marks, and the removal of feeds and folders. Every record in the document SHALL be identified by a key that survives copying to another installation, never by a local integer id.

The document SHALL NOT contain entry bodies, entry excerpts, cover images, fetch timestamps, or fetch errors. The only entry content it may carry is a star mark's headline and link, and only on star marks: a starred entry may never be re-acquired from its feed, so its headline and link cannot be left to local re-fetching the way an unstarred entry's can. A feed's minimum interval is shared, but when that feed was last fetched is not: each installation keeps its own fetch record and re-acquires content on its own. Neither the choice to update automatically nor that choice's timing SHALL appear in the document.

#### Scenario: Exported document holds shared state only

- **WHEN** the reader exports a sync document from a library with feeds, folders, stars, and read entries
- **THEN** the document identifies each feed by its feed URL, each folder by its own generated identifier, and each starred or read entry by the pairing of its feed URL and its entry identifier
- **AND** the document contains no entry bodies, excerpts, cover images, or fetch timestamps
- **AND** a headline and link appear only on star marks, and read-only marks carry neither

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

#### Scenario: An older document without headlines is still accepted

- **WHEN** the reader imports a document written before star marks carried headlines and links
- **THEN** it imports without error, and its star marks produce placeholders whose display falls back to the link or identifier the mark does carry

### Requirement: Two documents merge into a single document

The system SHALL merge two sync documents into one document that represents the union of both. Merging SHALL be order-independent and idempotent: merging A with B in either order yields the same result, and merging a document with itself changes nothing.

Subscriptions SHALL union by feed URL. A folder present in either document SHALL be present in the result. For each independently settable value — a feed's custom title, a feed's folder assignment, a feed's minimum refresh interval, and an entry's star and read state — the merge SHALL resolve to a single value.

A star mark's headline and link are descriptive rather than independently settable: a value present on either side SHALL be carried through even when the other side's mark carries a higher ordering value, and when both sides carry one they SHALL resolve by the mark's recorded order with a deterministic tie-break, so that merging stays symmetric.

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

#### Scenario: A headline present on only one side is kept

- **WHEN** one document carries a headline and link for a star and the other carries the same star without them
- **THEN** the merged document carries the headline and link, whichever order the documents are merged in

#### Scenario: A minimum interval from either side is kept

- **WHEN** one document gives a feed a minimum interval of one hour and another gives the same feed one of one day, both recorded at the same ordering value
- **THEN** the merged document carries one of the two values, and merging the same pair in the opposite order yields the same document

### Requirement: A mark can be recorded for an entry that has not arrived yet

The system SHALL record a star or read mark independently of whether the entry it refers to exists in the local library, and SHALL apply a recorded mark when the entry arrives in a later fetch.

A star mark that carries the entry's headline and link SHALL materialize a placeholder entry when the entry does not exist locally and its feed does: an ordinary entry row holding the headline, the link, an empty body, the star, and the read state of the same mark, with its ordering day taken from the mark. The placeholder SHALL become visible without any fetch, SHALL be reported by import as an applied star rather than a mark recorded for later arrival, and SHALL be upgraded in place — headline, link, body, and precise time replaced, star kept — when a later fetch returns the entry. A star mark whose feed is not present locally, and a read mark with no star, SHALL be recorded for later arrival as before.

#### Scenario: Star imported before its feed is fetched

- **WHEN** an imported document marks an entry starred, and the local library has that feed but has not yet fetched the entry
- **THEN** the entry is not lost from the import
- **AND** before any fetch, a placeholder entry is listed as starred with the headline and link the mark carried
- **AND** after the feed is fetched the entry is listed as starred with its full content

#### Scenario: Import counts a materialized star as applied

- **WHEN** a document stars an entry that is absent locally while its feed is present
- **THEN** the import summary counts it among the applied stars, not among the marks recorded for later arrival

#### Scenario: A star for a feed this library does not have waits

- **WHEN** a document stars an entry whose feed is not present locally
- **THEN** no placeholder is created and the import reports the mark as recorded for later arrival
- **AND** if the feed and entry arrive later, the star is applied to the entry

#### Scenario: Mark recorded locally before the entry arrives

- **WHEN** a mark is recorded for an entry that is not present locally, and that entry is fetched later
- **THEN** the entry appears with the recorded mark applied
