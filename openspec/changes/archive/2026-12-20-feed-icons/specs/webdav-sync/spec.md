# webdav-sync Specification — feed icons delta

## ADDED Requirements

### Requirement: Shared feed record carries the icon URL

A feed's shared record SHALL carry its icon URL and the counter of the edit that set it, mirroring the custom title and its counter. An icon URL set by the user SHALL be exported in the document so another installation can apply it; an icon URL that was only automatically discovered SHALL NOT be exported and SHALL be re-derived locally on each installation. When merging, an icon URL whose counter is higher than the local one SHALL replace the local value, including replacing it with NULL when the edit cleared it.

#### Scenario: User-set icon URL is shared

- **WHEN** the user sets a feed's icon URL and syncs
- **THEN** the remote document carries the icon URL and another installation applying it shows the same icon

#### Scenario: Automatically discovered icon is not exported

- **WHEN** a feed's icon URL was only discovered automatically and never set by the user
- **THEN** the exported document does not carry an icon URL for that feed

#### Scenario: Merging takes the higher counter

- **WHEN** the local feed has no icon and the remote document carries an icon URL with a higher counter
- **THEN** after the merge the local feed shows the remote icon

#### Scenario: A cleared icon URL merges as NULL

- **WHEN** the local feed shows an icon and the remote document records a NULL icon URL with a higher counter
- **THEN** after the merge the local feed falls back to its letter avatar
