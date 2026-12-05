## MODIFIED Requirements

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
