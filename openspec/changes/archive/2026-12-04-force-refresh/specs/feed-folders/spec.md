## MODIFIED Requirements

### Requirement: Folder row actions live in a menu

The system SHALL expose a folder row's actions — refresh folder, force refresh folder, rename, and delete — through a single dropdown menu control on that row, and the row SHALL display only the folder's expand/collapse toggle, its name, its aggregated unread count, and that menu control.

#### Scenario: Folder menu contents

- **WHEN** the user opens a folder row's menu
- **THEN** it offers "Refresh folder", "Force refresh folder", "Rename", and "Delete"

#### Scenario: Row shows only name and count

- **WHEN** a folder row is rendered
- **THEN** it shows the expand/collapse toggle, the folder name, its unread badge, and the menu control, with no other inline action buttons beside the name
