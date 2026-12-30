## ADDED Requirements

### Requirement: A refresh run never replaces the loaded list

A refresh run — automatic, manual, folder, force, per-feed, pull, or the schedule's check — SHALL NOT re-query or replace the loaded rows when it finishes, whatever trigger started it: the loaded rows, their order, the list's cursor, the scroll position, and the entry open in the reading pane SHALL remain as they are.

Each feed a run finishes with new entries for the current scope SHALL silently refresh the sidebar counts and the browsing-progress total for the current view and scope, and SHALL mark that newer entries are pending above the loaded window.

The first such arrival in a run SHALL merge the newly stored entries into the top of the loaded list when the reader is at the top of the list and has no entry open, so the reader can start reading them at once without waiting for the rest of the run. Every later arrival in the same run SHALL NOT modify the loaded rows, whatever the reader's position: it updates the counts only and queues its rows as pending.

Pending rows SHALL be merged into the top of the list in one insertion when the reader returns the list to its top — including closing the reading pane onto a list that is at its top — and when the reader asks for a refresh while at the top of the list. When the list holds no rows at all, the first arrival SHALL load the first batch.

A merge SHALL insert only rows the list does not already hold, SHALL NOT remove, reorder, or replace any loaded row, and SHALL NOT touch the open entry. Rows that a loaded view no longer matches — for example rows read after an unread list was loaded — SHALL stay in the window until a navigation, a view or scope change, or a sync re-reads the list.

#### Scenario: The first arrival makes the list readable

- **WHEN** the reader is at the top of the list with no entry open, a run over twenty feeds is in flight, and the third feed finishes having added five entries
- **THEN** those five entries appear at the top of the loaded list while the remaining feeds are still being fetched

#### Scenario: Later arrivals leave the rows alone

- **WHEN** the reader has started reading after the first arrival and two further feeds in the same run finish with new entries
- **THEN** the loaded rows, their order, the scroll position, and the open entry are unchanged, while the unread counts rise by the entries those feeds added

#### Scenario: The run's completion changes no row

- **WHEN** every feed in a run has finished
- **THEN** no row is queried, inserted, removed, or reordered because the run ended

#### Scenario: Pending rows appear on returning to the top

- **WHEN** the reader has scrolled into older entries, a run stores new entries for the current scope, and the reader scrolls back to the top
- **THEN** nothing was inserted while they were away, and at the top the pending rows are inserted above the loaded window in one go

#### Scenario: An arrival while an entry is open waits

- **WHEN** the reader has an entry open, a run stores new entries for the current scope, and the reader later closes the reading pane onto a list that is at its top
- **THEN** the open entry and loaded rows were untouched while it was open, and the pending rows appear when the list is shown at its top

#### Scenario: An explicit refresh at the top shows what arrived

- **WHEN** the reader is at the top of the list with pending rows and activates the list's refresh action
- **THEN** the pending entries appear above the rows already loaded

#### Scenario: A read row is not dropped by a refresh

- **WHEN** the unread list shows a row the reader marks read and a later refresh arrival stores new entries for the same scope
- **THEN** the read row stays in the loaded window where it was, and the new entries merge above the window

#### Scenario: An empty list gains its first entries

- **WHEN** the list holds no loaded rows and a run stores matching entries
- **THEN** the first batch is loaded so the reader sees them

#### Scenario: The sidebar counts follow every arrival

- **WHEN** a run stores entries in the current scope while the reader is reading
- **THEN** the sidebar badges and the browsing-progress total reflect them without any row changing

#### Scenario: Navigation still applies the view's filter

- **WHEN** the reader changes the selection or the view after read rows have stayed in the unread list
- **THEN** the list starts over from the newest batch, where the view's filter applies to every row as it does after any other start over

## MODIFIED Requirements

### Requirement: Batch loading is cursor-based and stable under refresh

The system SHALL continue each batch from the ordering position of the last loaded row, and MUST NOT skip or repeat an entry between batches. Loading rows the list did not hold SHALL keep every loaded row in the same relative order without duplication and SHALL NOT discard rows the reader has already scrolled through. Rows that arrived since the window was loaded SHALL be inserted only above the loaded window, merging from the newest entry down to the first row the list already holds, and only under the conditions in "A refresh run never replaces the loaded list": at the top of the list, with no entry open for the first arrival of a run, or on an explicit refresh at the top, and never away from the top. A full re-read of the list — a change of selection or view, a sync applying changes to the library, or an arrival while the list is empty — SHALL start from the newest entry and re-apply the current view's filter, so a loaded row the view no longer matches leaves the window then.

#### Scenario: Successive batches have no gaps

- **WHEN** the reader loads several batches in a row
- **THEN** the concatenation of those batches matches the list's ordering exactly, with no entry appearing twice and none missing in between

#### Scenario: A refresh does not disturb the loaded rows

- **WHEN** the reader has scrolled into older entries and a refresh run stores new entries
- **THEN** no row is inserted above the loaded rows, every loaded row the current view still matches keeps its place in the same order with no duplicates, and the newly stored entries are loaded when the reader returns to the top of the list

#### Scenario: A refresh at the top shows what arrived

- **WHEN** the reader is at the top of the list and a refresh stores new entries
- **THEN** the newly stored entries appear above the rows already loaded

#### Scenario: The view's filter still applies to a window read deep

- **WHEN** the reader has scrolled into older entries, reads a row of the loaded window, and then changes the selection and returns
- **THEN** that row leaves the unread window, the rows that still match keep their order, and nothing arrives from above

## REMOVED Requirements

### Requirement: An automatic refresh does not modify the loaded rows

**Reason**: Replaced by "A refresh run never replaces the loaded list": the same protection now applies to every trigger, the end-of-run reload is gone for manual triggers too, and the first arrival of a run is allowed to merge rows when the reader is at the top of the list with nothing open so reading can start immediately.

**Migration**: No behavior gap. Automatic runs still leave rows alone while the reader is reading or scrolled away and still refresh counts; the explicit-refresh reload is replaced by merging pending rows at the top.
