## REMOVED Requirements

### Requirement: In-list batch actions mark only the entries the list has shown

**Reason**: The scope and the effect are unchanged; the route is not. The requirement named a hover-revealed control on a pointer layout and a rightward drag on a touch layout, and the rightward drag has been removed. The row menu is now the only route to it, on every layout.

**Migration**: The row action still marks exactly the rendered entries above the row whose menu offers it and still excludes that row, and its item still states the count. A reader who used to drag a row rightward opens that row's actions menu instead.

### Requirement: Batch marking is immediate and reversible for a short window

**Reason**: Its undo scenario asserted that the undo offer covers the drag that could activate a batch mark, and that drag no longer exists. The rule itself is unchanged, and restating it is cheaper than keeping a scenario about a gesture the application does not have.

**Migration**: Every batch mark is still applied at once with no confirmation, and still offers the same undo control for the same window, however it was activated.

## ADDED Requirements

### Requirement: In-list batch actions reach only the entries the list has shown

The entry list SHALL offer two batch read actions: one in the list header that marks the entries rendered in the current list, and one in a row's actions menu that marks the rendered entries positioned above that row. Both SHALL affect only entries already rendered at the moment the action is activated, and MUST NOT mark entries that match the current selection but have not been loaded into the list. The row action SHALL exclude the row whose menu offered it. The row action SHALL be activated from that menu on every layout, so one route reaches it where a pointer can hover and where a finger is the only pointer.

#### Scenario: Header action on a partially loaded list

- **WHEN** 12,438 unread entries match the current selection, 50 of them are rendered, and the user activates the header batch action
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

### Requirement: Batch marking is immediate and reversible wherever it is activated

A batch action SHALL apply as soon as it is activated, without a confirmation step, and SHALL then offer an undo control for a short window. Choosing undo SHALL restore exactly the entries that batch marked to the read state they held before it, SHALL NOT touch entries the batch did not mark, and SHALL update the unread counts the sidebar shows. The undo control SHALL withdraw itself when its window passes, and the system SHALL still NOT provide a batch action that marks entries unread.

#### Scenario: No confirmation step

- **WHEN** the user activates any batch read action
- **THEN** the read state changes without a confirmation dialog

#### Scenario: Undo is offered after a batch mark

- **WHEN** a batch mark completes, whether it was activated from the header, a row menu, or a sidebar menu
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

#### Scenario: No batch unread action

- **WHEN** the user inspects every batch affordance in the application
- **THEN** none of them marks entries unread apart from undoing a batch that just ran
