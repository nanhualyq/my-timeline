## MODIFIED Requirements

### Requirement: Batch loading is cursor-based and stable under refresh

The system SHALL continue each batch from the ordering position of the last loaded row, and MUST NOT skip or repeat an entry between batches. Reloading SHALL keep the loaded rows in the same relative order without duplication and SHALL NOT discard rows the reader has already scrolled through. Where a reload starts SHALL depend on where the reader is in the list: at the top of the list it SHALL start from the newest entry, and away from the top it SHALL start at the first row of the loaded window, so that no entry is inserted above rows the reader has scrolled past. A loaded row the current view no longer matches leaves the window either way.

#### Scenario: Successive batches have no gaps

- **WHEN** the reader loads several batches in a row
- **THEN** the concatenation of those batches matches the list's ordering exactly, with no entry appearing twice and none missing in between

#### Scenario: A refresh does not disturb the loaded rows

- **WHEN** the reader has scrolled into older entries and a reader-initiated refresh stores new entries
- **THEN** no row is inserted above the loaded rows, every loaded row the current view still matches keeps its place in the same order with no duplicates, and the newly stored entries are loaded when the reader returns to the top of the list

#### Scenario: A refresh at the top shows what arrived

- **WHEN** the reader is at the top of the list and a reader-initiated refresh stores new entries
- **THEN** the newly stored entries appear above the rows already loaded

#### Scenario: The view's filter still applies to a window read deep

- **WHEN** the reader has scrolled into older entries, reads a row of the loaded window, and a reader-initiated refresh reloads the list
- **THEN** that row leaves the unread window, the rows that still match keep their order, and nothing arrives from above

### Requirement: Changing view or scope starts over from the newest entries

The system SHALL clear the loaded rows and start from the newest batch whenever the selected feed, folder, global view, or all/unread filter changes, and SHALL keep the loaded rows when feeds are refreshed.

#### Scenario: Selecting a different feed after scrolling deep

- **WHEN** the reader has scrolled through several batches of "All entries" and selects a feed in the sidebar
- **THEN** that feed's newest entries are shown and no rows from the previous selection remain

#### Scenario: Refreshing keeps the reader's place

- **WHEN** the reader triggers a refresh after scrolling past the first batch
- **THEN** the rows they had loaded are still shown, with nothing inserted above them, and the entries stored since are loaded when they return to the top of the list

#### Scenario: Leaving Starred by its own control starts over

- **WHEN** the reader has scrolled deep into the Starred view and activates the Starred control to return to the feed they came from
- **THEN** that feed's newest batch is loaded and no starred rows from the previous list remain

## ADDED Requirements
### Requirement: What arrived above the loaded window waits for the reader

While the reader is away from the top of the list, the system SHALL NOT load entries newer than the loaded window, so that nothing joins the list above rows the reader cannot see. When the reader returns to the top of the list and such entries exist, the system SHALL load them above the loaded rows without any further action, SHALL NOT skip or repeat an entry while doing so, and SHALL NOT remove, reorder, or scroll the rows already loaded.

#### Scenario: Returning to the top after a refresh stored entries

- **WHEN** a reader-initiated refresh stores entries while the reader is scrolled into older entries, and the reader then scrolls back to the top of the list
- **THEN** the entries stored since are loaded above the rows already loaded, in the list's order, with no gap between them and no duplicate

#### Scenario: Returning to the top with nothing to load

- **WHEN** the reader returns to the top of the list and no entry newer than the loaded window exists
- **THEN** nothing is added, removed, moved, or scrolled

#### Scenario: Arrivals past one batch

- **WHEN** more entries were stored than one batch holds while the reader was away from the top, and the reader returns to the top
- **THEN** all of them are loaded above the loaded window, contiguously, without a hole between them and the rows already loaded

