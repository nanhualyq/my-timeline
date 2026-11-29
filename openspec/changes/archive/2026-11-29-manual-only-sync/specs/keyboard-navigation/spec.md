## ADDED Requirements

### Requirement: Syncing is reachable from the keyboard

Where the application can receive hardware keyboard input, the application SHALL bind `y` to a sync, with exactly the effect of activating the entry list's sync control: the same cycle, the same report in the transient notice area, and the same refresh of the view when the sync applied changes to the library. It SHALL NOT open the Settings dialog, and it SHALL NOT bypass any rule the control obeys.

When no connection is configured, or a sync is already in flight, `y` SHALL do nothing and report nothing, matching a disabled control. The binding SHALL be listed in the key map overlay and SHALL be suppressed wherever other bindings are suppressed — while a dialog, a menu, or the key map overlay is open, and while a text field has focus.

#### Scenario: Syncing from the keyboard

- **WHEN** a connection is configured and the reader presses `y`
- **THEN** a sync runs, the notice area reports what it did, and the dialog stays closed

#### Scenario: A download-only sync from the keyboard refreshes the list

- **WHEN** the reader presses `y` and the sync imports changes written by another installation
- **THEN** the sidebar, the counts, and the loaded rows show them, and the reader's selection is unchanged

#### Scenario: The key does nothing without a connection

- **WHEN** no connection is configured and the reader presses `y`
- **THEN** no sync is attempted and no report appears

#### Scenario: The key does not act through the key map overlay

- **WHEN** the key map overlay is open and the reader presses `y`
- **THEN** no sync runs

#### Scenario: The reference lists the key

- **WHEN** the reader opens the key map overlay
- **THEN** `y` is listed with the action it performs
