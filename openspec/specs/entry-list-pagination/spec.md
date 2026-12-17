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

### Requirement: An automatic refresh does not modify the loaded rows

When a refresh run was started only by the schedule's automatic check, the system SHALL NOT reload the entry list: the loaded rows, their order, the list's cursor into the loaded window, and the entry open in the reading pane SHALL remain as they are. The run SHALL still refresh the sidebar counts and the browsing-progress total for the current view and scope, so the figures follow what the run stored. The loaded rows SHALL be replaced only when the reader navigates to another selection or view, explicitly refreshes (the list's refresh action, its keyboard shortcut, the pull gesture, a subscription's or folder's menu, a force item, or the summary's retry), or a sync applies changes to the library. While the list holds no rows at all, an automatic refresh SHALL load the first batch.

#### Scenario: Reading through the unread list while the schedule runs

- **WHEN** the reader has read several rows of the unread list and an automatic run stores new entries for the current scope
- **THEN** every loaded row stays where it was — rows the reader has read included — nothing is inserted above them, and the scroll position is unchanged

#### Scenario: Counts follow the run without touching rows

- **WHEN** an automatic run stores new entries in the current scope
- **THEN** the sidebar badges and the browsing-progress total reflect them while the loaded rows are exactly as the reader left them

#### Scenario: A run the reader also triggered still reloads

- **WHEN** an automatic run is in flight and the reader activates the list's refresh action before that run finishes
- **THEN** the run's completion reloads the list, because the reader asked for fresh rows

#### Scenario: An empty list gains its first entries

- **WHEN** the list holds no loaded rows and an automatic run stores matching entries
- **THEN** the first batch is loaded so the reader sees them

#### Scenario: Navigation applies the view's filter again

- **WHEN** the reader changes the selection or the view after an automatic run has left read rows in the unread list
- **THEN** the list starts over from the newest batch, where the view's filter applies to every row as it does after any other start over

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

