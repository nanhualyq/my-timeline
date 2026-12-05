## MODIFIED Requirements

### Requirement: User can star and unstar an entry

The system SHALL let the user toggle a star on any stored entry, SHALL persist the star across restarts, and SHALL show the current star state on the entry in the list.

#### Scenario: Starring an entry

- **WHEN** the user stars an entry
- **THEN** the entry shows as starred in the list and remains starred after a restart

#### Scenario: Unstarring an entry

- **WHEN** the user stars an already-starred entry
- **THEN** the star is removed and the entry no longer appears as starred

#### Scenario: Unstarring inside the Starred view keeps the row in place

- **WHEN** the reader unstars a listed entry while the Starred view is shown, from the row, the reading pane, a gesture, or the keyboard
- **THEN** the star clears on that row where it sits, no other row moves, and the row stays listed until the list is next reloaded, when the Starred view's scope applies to it again

### Requirement: A starred entry that has not been fetched is still listed

The system SHALL list a starred entry as soon as its star is known, even when the entry itself has not been fetched locally: a star arriving from sync for an absent entry SHALL materialize a placeholder entry carrying the entry's headline and link, an empty body, and the star. A placeholder SHALL be an ordinary entry in every list and count: it appears in the Starred view, in All entries, and in its feed's list, and it is counted in the sidebar's starred badge and in unread counts. When a later fetch returns the entry, the placeholder SHALL become the full entry — headline, link, body, and precise publication time replaced — without losing the star and without a second row for the same entry. Unstarring a placeholder SHALL behave like unstarring any entry.

#### Scenario: The star is visible before the entry arrives

- **WHEN** another installation's document stars an entry this library's feed has not returned yet
- **THEN** the entry is listed in the Starred view with its headline and link, with no fetch having happened
- **AND** the sidebar's starred count includes it

#### Scenario: The placeholder becomes the real entry

- **WHEN** a later refresh of that feed returns the starred entry
- **THEN** the same row shows the entry's body and precise publication time, stays starred, and no duplicate row appears

#### Scenario: The placeholder is an ordinary row

- **WHEN** a placeholder exists and the reader opens All entries or the placeholder's feed
- **THEN** the placeholder is listed there like any other entry, and unread counts include it

#### Scenario: Unstarring a placeholder

- **WHEN** the reader unstars a placeholder whose entry has never been fetched
- **THEN** the star clears on its row in the Starred view, the starred count decreases, and the row stays listed until the list is next reloaded
- **AND** the row remains in its feed's list until a fetch replaces it with the real entry
