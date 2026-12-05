## MODIFIED Requirements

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
