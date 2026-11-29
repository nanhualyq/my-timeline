## RENAMED Requirements

- FROM: `### Requirement: Sidebar shows the total entry count on All entries`
- TO: `### Requirement: Sidebar All entries badge follows the current filter`

## MODIFIED Requirements

### Requirement: Sidebar All entries badge follows the current filter

The system SHALL show a count badge on the "All entries" row in the sidebar containing the number of stored entries that the "All entries" list would show under the filter currently in effect: the library's unread entries while the unread filter is active, and every stored entry, read and unread alike, while the all-entries filter is active. The badge SHALL describe the whole library regardless of which feed, folder, or Starred view is currently selected, and SHALL agree with the total the entry list reports for that filter. The badge SHALL be hidden when the number it would show is zero, and SHALL stay current as entries arrive, are read or unread, or are removed.

#### Scenario: Count reflects stored entries

- **WHEN** the feeds hold 40 stored entries in total, of which 12 are unread, and the sidebar is displayed
- **THEN** the "All entries" badge shows 12 under the unread filter and 40 under the all-entries filter, matching the total the entry list reports for each

#### Scenario: Count includes read entries

- **WHEN** every stored entry has been marked read and the all-entries filter is active
- **THEN** the "All entries" badge still shows the total number of stored entries

#### Scenario: Badge hidden when there are no entries

- **WHEN** no entry is stored
- **THEN** no badge is shown on the "All entries" row under either filter

#### Scenario: Count updates after a refresh stores new entries

- **WHEN** a refresh stores five entries while the unread filter is active
- **THEN** the "All entries" badge increases by the number of those entries that are unread

#### Scenario: Badge hidden when the filtered count is zero

- **WHEN** every stored entry has been marked read and the unread filter is active
- **THEN** no badge is shown on the "All entries" row, and switching to the all-entries filter shows the stored total again

#### Scenario: Badge stays library-wide whatever is selected

- **WHEN** a single feed or a folder is selected and the unread filter is active
- **THEN** the "All entries" badge still shows the library's unread count, not that feed's or folder's count

#### Scenario: Badge follows the retained filter while Starred is selected

- **WHEN** the reader was on the unread filter and then selects the Starred view
- **THEN** the "All entries" badge still shows the library's unread count, which is what selecting "All entries" returns to

#### Scenario: Marking an entry read updates the badge

- **WHEN** the reader marks one unread entry read while the unread filter is active
- **THEN** the "All entries" badge decreases by one
