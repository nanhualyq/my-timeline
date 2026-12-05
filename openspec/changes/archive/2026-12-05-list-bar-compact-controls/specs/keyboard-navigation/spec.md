## MODIFIED Requirements

### Requirement: Existing actions are available as single keys

The application SHALL bind the row and list actions to single keys: `m` SHALL toggle the cursor row between read and unread, `s` SHALL toggle its starred state, `o` SHALL open the entry's original link in the browser, `v` SHALL switch the list between the all-entries and unread-only filters where the filter is offered, `A` SHALL mark every unread row currently rendered read, and `r` SHALL refresh all feeds. Each binding SHALL have exactly the effect of the corresponding existing control, including its effect on unread counts and on the reading pane.

#### Scenario: Toggling read state from the keyboard

- **WHEN** the cursor is on an unread entry and the reader presses `m`
- **THEN** the entry becomes read, the sidebar's unread counts decrease, and pressing `m` again makes it unread again

#### Scenario: Starring from the keyboard

- **WHEN** the cursor is on an unstarred entry and the reader presses `s`
- **THEN** the entry becomes starred and the Starred view and its badge reflect that

#### Scenario: Opening the original article

- **WHEN** the cursor is on an entry that has a link and the reader presses `o`
- **THEN** the article is opened in the external browser and the application stays on that entry

#### Scenario: Switching the filter

- **WHEN** the reader presses `v` in a feed's list
- **THEN** the list switches to the other filter, the newly filtered list loads from its newest row, and the sidebar selection stays on that feed

#### Scenario: The filter key does nothing in the Starred view

- **WHEN** the reader presses `v` while the Starred view is selected
- **THEN** the list stays on the Starred view and no new list is loaded

#### Scenario: Marking the current page read

- **WHEN** the reader presses `A` on a triage list whose rendered rows include unread entries
- **THEN** exactly the rendered unread entries become read, as if the list header's batch control had been clicked

#### Scenario: Refreshing

- **WHEN** the reader presses `r`
- **THEN** every feed is refreshed and the loaded rows are kept, as if the refresh control had been clicked

#### Scenario: Actions that need a cursor row

- **WHEN** the reader presses `m`, `s`, or `o` while no entry is open
- **THEN** nothing happens and no request is made
