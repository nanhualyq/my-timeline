# entry-list-pagination Specification

## Purpose

Governs how the entry list is loaded and scrolled: bounded batches appended through a stable cursor, a deterministic order, progress feedback, and on-demand retrieval of the selected entry's content.

## Requirements

### Requirement: The entry list loads in bounded batches

The system SHALL load at most 50 entries in the first batch and SHALL NOT load every matching entry up front. It SHALL request further batches as the reader reaches the end of the loaded rows, and SHALL stop once no matching entries remain.

#### Scenario: Many stored entries

- **WHEN** 12,438 entries match the current view and scope and the list is opened
- **THEN** exactly 50 entry rows are rendered, not all 12,438

#### Scenario: Reaching the end of the loaded rows

- **WHEN** the reader scrolls to the last loaded row and more entries match
- **THEN** another batch is requested and appended, and the rows already loaded stay in place

#### Scenario: Fewer entries than one batch

- **WHEN** fewer than 50 entries match the current view and scope
- **THEN** every matching entry is rendered and no further batch is requested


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


### Requirement: Entries have a deterministic total order

The system SHALL order entries newest first using the publication time when one is known and the time the entry was stored otherwise, SHALL break ties by entry identity, and SHALL keep an entry's position stable for as long as it is stored. No entry may become unreachable or skipped while loading more.

#### Scenario: An entry without a publication date

- **WHEN** an entry has no publication date and the list is ordered
- **THEN** it is ordered by the time it was stored and remains reachable through further batch loading

#### Scenario: Entries sharing a publication date

- **WHEN** several entries carry the same publication time
- **THEN** their relative order is identical on every load, so no entry is shown twice or skipped between batches


### Requirement: List responses exclude entry content

The entry list response SHALL carry only the metadata needed to render a row: titles, times, feed identity, read and starred state, a short derived plain-text excerpt, and a cover image URL. It MUST NOT include the stored entry HTML or any other entry body. The full content SHALL be requested separately for the entry being read.

#### Scenario: Loading a batch

- **WHEN** a batch of entries is loaded
- **THEN** the response contains titles, times, feed identity, read/starred state, excerpts, and cover image URLs, but no entry bodies

#### Scenario: Reading an entry

- **WHEN** the user selects an entry from the list
- **THEN** that entry's content is fetched and displayed in the reading pane

#### Scenario: Excerpt is bounded

- **WHEN** an entry's stored content is a long article
- **THEN** the excerpt in the list response is a short plain-text fragment rather than the full article text

#### Scenario: An entry without a cover

- **WHEN** no cover image could be derived for an entry
- **THEN** the list response carries no cover image URL for it and the response stays valid


### Requirement: The reading pane persists while the list loads

The system SHALL keep displaying the selected entry when further batches are loaded, and SHALL clear the reading pane only when the selected entry no longer exists.

#### Scenario: Loading more while reading

- **WHEN** the reader has an entry open and scrolls until another batch is loaded
- **THEN** the reading pane continues to display that entry

#### Scenario: The selected entry is deleted

- **WHEN** the feed containing the open entry is removed
- **THEN** the reading pane is cleared


### Requirement: Browsing progress is displayed

The system SHALL show, for the current view and scope, how many entries have been loaded so far and how many entries match in total. The loaded count SHALL reflect the rows on screen, and the total SHALL be the count for the current view and scope rather than a global count.

#### Scenario: Several batches loaded

- **WHEN** the reader has loaded three batches of 50 entries
- **THEN** the progress display reads "150 / 12,438 entries viewed" for a view that matches 12,438 entries

#### Scenario: Total follows the active filter

- **WHEN** the unread view is selected and 240 entries are unread
- **THEN** the total shown is 240, not the number of all stored entries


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
