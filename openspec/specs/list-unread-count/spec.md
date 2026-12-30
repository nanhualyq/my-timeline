# list-unread-count Specification

## Purpose

Shows the current list's total unread count on the entry list's own unread-filter control in the narrow one-pane layout, so a reader on a phone can tell how many unread entries the list still holds — not only how many of the rows already loaded are unread.

## Requirements

### Requirement: The narrow list's unread filter control carries the list's total unread count

On a narrow layout, the unread filter control in the entry list's control bar SHALL show the current list's total unread count as a badge on the control whenever that figure is above zero, and SHALL show no badge when it is zero. The figure SHALL be the same count the sidebar badges for the selected scope: the library's unread count for "All entries", and the subscription's or folder's unread count for a feed or folder selection. Where the current selection has no unread concept — the Starred shelves and a search — no badge SHALL be shown. The count SHALL describe the whole scope, not the rows loaded into the list or the rows rendered on screen.

The batch-mark control's existing number — how many unread rows the list has rendered — SHALL stay as it is. The two figures answer different questions and both are shown.

The badge SHALL NOT grow the control: the control row SHALL still hold one line of controls at 320 CSS pixels of viewport width without wrapping or clipping. The badge SHALL be drawn inside the filter control's bounds, and the control's accessible name or title SHALL state the count, because a corner badge alone is not read out.

The figure SHALL follow the library without the reader doing anything: a refresh arrival that stores unread entries, reading or unreading an entry, a batch mark, a sidebar mark-all-read, a sync applying changes, and removing a subscription SHALL each update it.

On a wide layout the sidebar already carries the scope's unread count, so this requirement governs the narrow control bar only and SHALL NOT add a second copy of the figure to the wide header.

#### Scenario: A phone reader sees the list's total unread count

- **WHEN** the narrow list shows the unread view of a scope holding 45 unread entries, 50 rows are loaded, and 12 of them are still unread
- **THEN** the unread filter control's badge reads 45 and the batch-mark control reads 12

#### Scenario: The figure follows the selected scope

- **WHEN** the reader selects a feed in the drawer, and then selects "All entries"
- **THEN** the badge shows that feed's unread count for the first selection and the library's unread count for the second

#### Scenario: A list with nothing unread shows no badge

- **WHEN** the selected scope holds no unread entries
- **THEN** the unread filter control shows no badge

#### Scenario: Selections without an unread concept show no badge

- **WHEN** the list shows the Starred view or a search
- **THEN** the unread filter control shows no badge

#### Scenario: Background arrivals raise the badge without touching rows

- **WHEN** a refresh run stores new unread entries for the current scope while the reader is reading an entry
- **THEN** the badge shows the increased total while the loaded rows and the open entry stay as they were

#### Scenario: Reading lowers the badge and the last read clears it

- **WHEN** the reader marks an unread entry read, and later reads the last unread entry of the scope
- **THEN** the badge drops by one and then disappears

#### Scenario: The badge does not grow the control row

- **WHEN** the narrow entry list is rendered at 320 CSS pixels of viewport width with a two-digit unread count in the badge
- **THEN** the control row still holds every control on one line and no control's own label wraps

#### Scenario: The count is part of the control's name

- **WHEN** assistive technology reads the unread filter control
- **THEN** its accessible name or title includes the unread count

#### Scenario: The wide header is unchanged

- **WHEN** the application runs on a wide layout
- **THEN** the header's unread filter control carries no count badge and the sidebar badges remain the figure
