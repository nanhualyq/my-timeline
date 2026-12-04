## MODIFIED Requirements

### Requirement: Feed row actions live in a menu

The system SHALL expose a feed row's actions — edit, refresh, force refresh, and remove — through a single dropdown menu control on that row, and the row SHALL display only the feed's title, its unread badge, and that menu control.

#### Scenario: Feed menu contents

- **WHEN** the user opens a feed row's menu
- **THEN** it offers "Edit…", "Refresh", "Force refresh", and "Remove"

#### Scenario: Row shows only title and count

- **WHEN** a feed row is rendered
- **THEN** it shows the feed title, its unread badge, and the menu control, with no inline refresh button, folder select, or remove button beside the name
