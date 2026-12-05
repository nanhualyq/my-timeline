## MODIFIED Requirements

### Requirement: Changing view or scope starts over from the newest entries

The system SHALL clear the loaded rows and start from the newest batch whenever the selected feed, folder, global view, or all/unread filter changes, and SHALL keep the loaded rows when feeds are refreshed.

#### Scenario: Selecting a different feed after scrolling deep

- **WHEN** the reader has scrolled through several batches of "All entries" and selects a feed in the sidebar
- **THEN** that feed's newest entries are shown and no rows from the previous selection remain

#### Scenario: Refreshing keeps the reader's place

- **WHEN** the reader triggers a refresh after scrolling past the first batch
- **THEN** the rows they had loaded are still shown, with any newly stored entries above them

#### Scenario: Leaving Starred by its own control starts over

- **WHEN** the reader has scrolled deep into the Starred view and activates the Starred control to return to the feed they came from
- **THEN** that feed's newest batch is loaded and no starred rows from the previous list remain
