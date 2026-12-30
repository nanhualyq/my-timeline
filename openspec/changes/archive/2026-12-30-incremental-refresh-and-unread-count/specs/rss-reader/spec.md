## ADDED Requirements

### Requirement: User can refresh all feeds manually without waiting for the run

The system SHALL provide a manual action that fetches the subscribed feeds that are due and stores new or updated entries, and the run SHALL complete in a bounded time with per-request timeouts. The run SHALL NOT hold the reader until every feed has answered: entries stored by the first feed that added any SHALL become visible and readable as soon as that feed finishes, and the remaining feeds SHALL continue in the background without progress, a completion summary, or a failure notice appearing in the application.

#### Scenario: Refreshing all feeds

- **WHEN** the user triggers a full refresh and the feeds respond successfully
- **THEN** new entries appear in the entry list ordered by publication time and each feed's last-fetched timestamp is updated

#### Scenario: A full refresh does not hold the list

- **WHEN** the user triggers a full refresh covering many feeds
- **THEN** the reader can open and read entries stored by the first feed that added any without waiting for the remaining feeds

#### Scenario: A failing feed does not hold the successful ones

- **WHEN** a full refresh runs and some feeds fail while others succeed
- **THEN** the successful feeds' entries are stored and become readable, and the run continues with the remaining feeds

### Requirement: User can refresh a single feed without disturbing reading

The system SHALL provide a manual per-feed refresh action that fetches only the selected feed and stores its entries. The run SHALL be the same kind of run as a full refresh, obeying the same rules, and it SHALL NOT refetch feeds that a run already in flight has fetched.

#### Scenario: Refreshing one feed

- **WHEN** the user triggers refresh on one feed
- **THEN** only that feed is fetched and its entries are updated; other feeds' data is unchanged

#### Scenario: A per-feed refresh leaves reading untouched

- **WHEN** the user refreshes one feed while an entry is open
- **THEN** the open entry and the loaded rows stay as they are, and any entries the feed added wait until the reader returns to the top of the list

## MODIFIED Requirements

### Requirement: User can refresh a folder

The system SHALL provide a refresh action for a folder that fetches only the feeds assigned to it, and SHALL NOT open a dialog or otherwise interrupt the reader while it runs.

#### Scenario: Refreshing a folder

- **WHEN** the user refreshes a folder holding four feeds
- **THEN** only those four feeds are fetched and feeds outside the folder are unchanged

#### Scenario: A folder refresh does not block the application

- **WHEN** a folder refresh runs
- **THEN** the reader can still open entries and change the selection while it proceeds

## REMOVED Requirements

### Requirement: User can refresh all feeds manually

**Reason**: Restated above as "User can refresh all feeds manually without waiting for the run", dropping the in-flight progress report and completion summary because the refresh panel is removed.

**Migration**: No behavior gap. A full refresh still fetches every due feed and stores their entries; the reader sees the first arrivals instead of a summary.

### Requirement: User can refresh a single feed manually

**Reason**: Restated above as "User can refresh a single feed without disturbing reading", dropping the panel-report promise because the refresh panel is removed.

**Migration**: No behavior gap. Per-feed refresh is still the same kind of run as a full refresh and still de-duplicates against a run in flight.
