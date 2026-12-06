## ADDED Requirements

### Requirement: An automatic refresh does not modify the loaded rows

When a refresh run was started only by the schedule's automatic check, the
system SHALL NOT reload the entry list: the loaded rows, their order, the
list's cursor into the loaded window, and the entry open in the reading pane
SHALL remain as they are. The run SHALL still refresh the sidebar counts and
the browsing-progress total for the current view and scope, so the figures
follow what the run stored. The loaded rows SHALL be replaced only when the
reader navigates to another selection or view, explicitly refreshes (the
list's refresh action, its keyboard shortcut, the pull gesture, a
subscription's or folder's menu, a force item, or the summary's retry), or a
sync applies changes to the library. While the list holds no rows at all, an
automatic refresh SHALL load the first batch.

#### Scenario: Reading through the unread list while the schedule runs

- **WHEN** the reader has read several rows of the unread list and an
  automatic run stores new entries for the current scope
- **THEN** every loaded row stays where it was — rows the reader has read
  included — nothing is inserted above them, and the scroll position is
  unchanged

#### Scenario: Counts follow the run without touching rows

- **WHEN** an automatic run stores new entries in the current scope
- **THEN** the sidebar badges and the browsing-progress total reflect them
  while the loaded rows are exactly as the reader left them

#### Scenario: A run the reader also triggered still reloads

- **WHEN** an automatic run is in flight and the reader activates the list's
  refresh action before that run finishes
- **THEN** the run's completion reloads the list, because the reader asked
  for fresh rows

#### Scenario: An empty list gains its first entries

- **WHEN** the list holds no loaded rows and an automatic run stores
  matching entries
- **THEN** the first batch is loaded so the reader sees them

#### Scenario: Navigation applies the view's filter again

- **WHEN** the reader changes the selection or the view after an automatic
  run has left read rows in the unread list
- **THEN** the list starts over from the newest batch, where the view's
  filter applies to every row as it does after any other start over

## MODIFIED Requirements

### Requirement: Batch loading is cursor-based and stable under refresh

The system SHALL continue each batch from the ordering position of the last loaded row, and MUST NOT skip or repeat an entry between batches. Reloading SHALL keep the loaded rows in the same relative order without duplication and SHALL NOT discard rows the reader has already scrolled through.

#### Scenario: Successive batches have no gaps

- **WHEN** the reader loads several batches in a row
- **THEN** the concatenation of those batches matches the list's ordering exactly, with no entry appearing twice and none missing in between

#### Scenario: A refresh does not disturb the loaded rows

- **WHEN** the reader has scrolled into older entries and a reader-initiated refresh stores new entries
- **THEN** the loaded rows remain in the same order with no duplicates, and the newly stored entries appear above them
