# bulk-mark-read Specification

## Purpose

Lets a reader acknowledge entries in batches — the ones currently on screen, a whole subscription, or the whole library at once — instead of opening every entry to clear it from the unread list.

## Requirements

### Requirement: In-list batch actions reach only the entries the list has shown

The entry list SHALL offer two batch read actions: one in a list-level control — the entry list's header on a wide layout, the entry list's bottom bar on a narrow one — that marks the entries rendered in the current list, and one in a row's actions menu that marks the rendered entries positioned above that row. The list-level control is the list batch action. Both SHALL affect only entries already rendered at the moment the action is activated, and MUST NOT mark entries that match the current selection but have not been loaded into the list. The row action SHALL exclude the row whose menu offered it. The row action SHALL be activated from that menu on every layout, so one route reaches it where a pointer can hover and where a finger is the only pointer.

#### Scenario: Header action on a partially loaded list

- **WHEN** 12,438 unread entries match the current selection, 50 of them are rendered, and the user activates the list batch action
- **THEN** those 50 entries become read and the remaining 12,388 stay unread

#### Scenario: Row action excludes its own row

- **WHEN** the user activates the row batch action on the 20th rendered entry
- **THEN** every rendered entry above it becomes read, and that entry together with everything below it keeps its read state

#### Scenario: Row action activated from the row menu

- **WHEN** the user opens the actions menu of the 20th rendered entry and activates the batch item
- **THEN** exactly the rendered entries above it become read, as the item's count states

#### Scenario: Row action absent when nothing is unread above

- **WHEN** no rendered entry above a row is unread
- **THEN** that row's actions menu offers no batch item, and no other gesture on that row commits a batch mark

#### Scenario: Rendered entries that are already read

- **WHEN** the rendered entries above the row action's row include entries that are already read
- **THEN** only the unread ones among them are affected

#### Scenario: Batch read state persists

- **WHEN** the user marks entries read in a batch and restarts the application
- **THEN** those entries are still read

### Requirement: In-list batch actions are offered only on triage lists

The list and row batch actions SHALL be offered when the current list is a single feed's entries, a folder's entries, or the unread view of "All entries". They SHALL NOT be offered when "All entries" is showing its unfiltered view, nor in the Starred view.

#### Scenario: Offered inside a feed

- **WHEN** the user selects a feed in the sidebar
- **THEN** the list offers both the list batch action and the per-row batch action

#### Scenario: Offered in the global unread view

- **WHEN** the user selects "All entries" and then the unread filter
- **THEN** the list offers both the list batch action and the per-row batch action

#### Scenario: Not offered in the unfiltered All entries view

- **WHEN** the user selects "All entries" and the all-entries filter
- **THEN** neither batch read action is offered

#### Scenario: Not offered in the Starred view

- **WHEN** the user selects the Starred view
- **THEN** neither batch read action is offered

### Requirement: Batch read is offered per subscription and for the whole library

A feed's and a folder's sidebar row menu SHALL offer an action that marks every unread entry of that subscription or folder as read, including entries never loaded into the list. The "All entries" row's menu SHALL offer an equivalent action covering every unread entry in the library, whichever feed or folder it belongs to. Both actions SHALL be available regardless of which view or selection the list currently shows. The "Starred" row SHALL offer no batch action, and an action SHALL NOT be offered when the range it covers holds no unread entries.

#### Scenario: Marking a whole feed read

- **WHEN** a feed holds 300 unread entries of which 50 are rendered and the user activates "mark all as read" from the feed's sidebar row menu
- **THEN** all 300 become read

#### Scenario: Marking a folder read from another view

- **WHEN** the list is showing the Starred view and the user activates "mark all as read" from a folder's sidebar row menu
- **THEN** every unread entry of that folder's feeds becomes read and the Starred list's starring is unaffected

#### Scenario: Marking every entry in the library read

- **WHEN** the library holds 12,438 unread entries spread over several feeds and folders and the user activates "mark all as read" from the "All entries" row's menu
- **THEN** every stored entry becomes read, including entries never loaded into the list

#### Scenario: The global action ignores the current view

- **WHEN** the list is showing the unread view of a single feed and the user activates "mark all as read" from the "All entries" row's menu
- **THEN** every unread entry in the library becomes read, not only the selected feed's entries

#### Scenario: Starred row offers no batch action

- **WHEN** the user inspects the "Starred" sidebar row
- **THEN** it offers no batch read action

#### Scenario: Nothing unread to mark

- **WHEN** a feed, a folder, or the library has no unread entries
- **THEN** the corresponding row menu does not offer its batch action

### Requirement: Batch actions state how many entries they will affect

Each batch action SHALL display the number of entries it would mark read, derived from what that action can reach: the rendered unread entries for the list action, the rendered unread entries above the row for the row action, and the subscription's or folder's unread count for the sidebar action. The displayed number SHALL match the number of entries the action actually marks.

#### Scenario: Header action shows the rendered unread count

- **WHEN** the list renders 50 entries of which 12 are unread
- **THEN** the list batch action's label states 12

#### Scenario: Sidebar action shows the subscription's unread count

- **WHEN** a feed holds 300 unread entries
- **THEN** that feed's sidebar batch action states 300

#### Scenario: Counts agree with the effect

- **WHEN** a batch action stated 12 and is activated
- **THEN** exactly 12 entries become read

### Requirement: The list is restored after a batch mark

After a batch mark completes the list SHALL NOT be left with a gap. Which batch action ran decides what happens next. The list-level batch action marks every rendered row, so when the list is filtered to unread entries the marked entries SHALL be replaced by the next unread entries, leaving a populated page that the reader does not have to scroll to reach. The row-level batch action marks only the rendered entries above one row: those entries SHALL keep their position and SHALL render as read, and the action MUST NOT clear, refill, or reorder the list — they stay listed until the list is next reloaded, when the view's filter applies to them again. When the list also shows read entries, either action's marked entries SHALL keep their position and SHALL render as read, preserving the reader's scroll position.

#### Scenario: Unread list refills without scrolling

- **WHEN** the user marks the rendered page read with the list's batch action while the list is filtered to unread entries and more unread entries match
- **THEN** the marked rows disappear, the next unread entries fill the page, and no scrolling is required

#### Scenario: Unread list when nothing remains

- **WHEN** the user marks the rendered page read with the list's batch action while the list is filtered to unread entries and no unread entries remain
- **THEN** the list reports that no entries match

#### Scenario: Scroll position is preserved when read and unread entries share the list

- **WHEN** the user has scrolled deep into a feed's list and marks the rendered page read
- **THEN** the same entries stay in the list at the same positions, rendered as read

#### Scenario: Row action keeps its rows in an unread list

- **WHEN** the user marks the entries above a row read from that row's actions menu while the list is filtered to unread entries
- **THEN** the marked rows stay on screen at the positions they held, rendered as read, no other row moves, and the rows at and below that row are untouched

### Requirement: Batch marking leaves unread counts consistent

Every batch mark SHALL update the unread counts the sidebar shows for the affected feeds and folders, and SHALL keep an open entry's read toggle in step when that entry was marked.

#### Scenario: Feed and folder badges decrease

- **WHEN** a batch mark makes 12 entries of a feed read
- **THEN** that feed's unread badge decreases by 12 and its folder's badge decreases by the same amount

#### Scenario: Open entry follows the batch

- **WHEN** the entry open in the reading pane is included in a batch mark
- **THEN** the reading pane shows it as read and offers to mark it unread

### Requirement: Batch marking is immediate and reversible wherever it is activated

A batch action SHALL apply as soon as it is activated, without a confirmation step, and SHALL then offer an undo control for a short window. Choosing undo SHALL restore exactly the entries that batch marked to the read state they held before it, SHALL NOT touch entries the batch did not mark, and SHALL update the unread counts the sidebar shows. The undo control SHALL withdraw itself when its window passes, and the system SHALL still NOT provide a batch action that marks entries unread.

#### Scenario: No confirmation step

- **WHEN** the user activates any batch read action
- **THEN** the read state changes without a confirmation dialog

#### Scenario: Undo is offered after a batch mark

- **WHEN** a batch mark completes, whether it was activated from the list batch action, a row menu, or a sidebar menu
- **THEN** an undo control is presented that states how many entries it would restore

#### Scenario: Undo restores the marked entries

- **WHEN** the user chooses undo within its window after a batch marked 12 entries read
- **THEN** exactly those 12 entries are unread again, their rows show as unread, and the sidebar's unread counts return to their previous values

#### Scenario: Undo leaves other entries alone

- **WHEN** the user chooses undo after a batch mark, and an entry that the batch did not mark was marked read or unread in the meantime
- **THEN** that entry's read state is unchanged by the undo

#### Scenario: Undo expires

- **WHEN** the undo window passes without the user choosing undo
- **THEN** the undo control is no longer offered and the batch mark stands

#### Scenario: Undo covers the row menu path

- **WHEN** the reader marks the entries above a row read from that row's actions menu
- **THEN** the same undo control is offered and restores the same entries

#### Scenario: Undo of a row action leaves the list in place

- **WHEN** the reader undoes a batch that was activated from a row's actions menu while the list is filtered to unread entries
- **THEN** the marked rows become unread again at the positions they held, and no row is added, removed, or moved

#### Scenario: No batch unread action

- **WHEN** the user inspects every batch affordance in the application
- **THEN** none of them marks entries unread apart from undoing a batch that just ran
