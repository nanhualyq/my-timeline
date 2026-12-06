# entry-retention (delta)

## Purpose

Keeps the local library's storage bounded by removing entries older than a configurable retention window, while never touching starred entries, so a long-lived installation does not grow toward its disk limit.

## ADDED Requirements

### Requirement: Entries older than the retention window are removed

The system SHALL keep a retention window for stored entries with the choices "90 days", "1 year", and "Never", defaulting to "1 year" for a library that has saved no choice. When a cleanup runs, every stored entry whose age exceeds the window SHALL be removed regardless of its read state, and an entry the reader has starred SHALL NEVER be removed by retention. An entry's age SHALL be measured from its publication date when that date is present and plausible, and from the time the entry was stored otherwise; a publication date earlier than 2000-01-01 SHALL count as absent.

#### Scenario: The default window bounds a long-lived library

- **WHEN** a library that has saved no retention choice holds non-starred entries published more than a year ago
- **THEN** those entries are gone after the next cleanup while entries within the year remain

#### Scenario: Starred entries are exempt

- **WHEN** a starred entry is older than the window
- **THEN** it remains stored and still appears in the Starred view

#### Scenario: Unread is not exempt

- **WHEN** an unread entry older than the window is present
- **THEN** the cleanup removes it and the unread count drops accordingly

#### Scenario: Never keeps everything

- **WHEN** the reader has chosen "Never"
- **THEN** no entry is removed by cleanup

#### Scenario: An implausible publication date counts from storage

- **WHEN** an entry carries a publication date earlier than 2000-01-01
- **THEN** its age is measured from when it was stored, so a freshly stored entry with a bogus date is not removed immediately

### Requirement: The window is enforced when entries are stored

The store path SHALL refuse any entry whose age exceeds the window, using the same age rule as the cleanup, so a feed whose payload still carries old items cannot reintroduce rows a cleanup removed.

#### Scenario: An archive-shaped feed does not churn

- **WHEN** a feed's payload contains an item older than the window that a cleanup already removed
- **THEN** refreshing the feed stores no row for it and the entry stays gone

#### Scenario: Subscribing to a feed with a deep backfill

- **WHEN** a subscription's first fetch returns items older than the window alongside in-window items
- **THEN** only the in-window items are stored

### Requirement: Cleanup runs without the reader asking

The system SHALL run cleanup automatically at application startup and while the automatic-refresh schedule runs, with no reader action required, and a changed window SHALL apply to the next cleanup without a restart. Removals SHALL keep the reader usable while they run, even when the first cleanup on an old library has many thousands of rows to remove.

#### Scenario: Startup cleanup

- **WHEN** the application starts and the library holds entries older than the window
- **THEN** those entries are removed without the reader asking

#### Scenario: A narrowed window applies without a restart

- **WHEN** the reader changes the window from "1 year" to "90 days"
- **THEN** the next cleanup removes non-starred entries beyond 90 days without an application restart

#### Scenario: A large first cleanup stays responsive

- **WHEN** the first cleanup after upgrading has thousands of over-age rows to remove
- **THEN** the entry list, counts, and the open entry remain usable while removal proceeds

### Requirement: Retention does not undo through refresh or sync

An entry removed by retention SHALL NOT reappear through a later feed refresh or through a sync-document import: sync documents carry no entries, and the store path refuses over-age items. Read and star marks left behind by a removed entry SHALL remain valid ledger rows; a read mark SHALL NOT by itself recreate the entry.

#### Scenario: Refresh does not re-add a removed entry

- **WHEN** a feed whose over-age item was removed by retention is refreshed
- **THEN** the item does not reappear in the library

#### Scenario: A sync import does not re-add a removed entry

- **WHEN** a sync document carrying a read mark for a removed entry is imported
- **THEN** the mark is recorded in the ledger and no entry row appears for it
