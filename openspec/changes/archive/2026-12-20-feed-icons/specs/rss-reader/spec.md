# rss-reader Specification — feed icons delta

## MODIFIED Requirements

### Requirement: Feed row actions live in a menu

The system SHALL expose a feed row's actions — edit, refresh, force refresh, and remove — through a single dropdown menu control on that row, and the row SHALL display the feed's icon, its title, its unread badge, and that menu control.

#### Scenario: Feed menu contents

- **WHEN** the user opens a feed row's menu
- **THEN** it offers "Edit…", "Refresh", "Force refresh", and "Remove"

#### Scenario: Row shows only title and count

- **WHEN** a feed row is rendered
- **THEN** it shows the feed title, its unread badge, and the menu control, with no inline refresh button, folder select, or remove button beside the name

#### Scenario: Row shows icon

- **WHEN** a feed has an icon URL set or discovered
- **THEN** the feed row displays the icon (or a letter avatar when none is set) beside the title

## ADDED Requirements

### Requirement: Feed carries an icon URL

The system SHALL attempt to discover an icon URL for each feed when it is fetched, from the feed's own declared icon or image, and SHALL store it as an absolute URL. The system SHALL NOT overwrite a stored icon URL when a later fetch discovers a different one. The user SHALL be able to set or clear a feed's icon URL from the feed's edit dialog; once set, the value SHALL be treated as user-owned and SHALL NOT be replaced by later automatic discovery. Feeds without an icon SHALL be shown with a letter avatar derived from the feed title.

#### Scenario: Icon discovered at first fetch

- **WHEN** a feed is fetched and its document declares an icon
- **THEN** the feed stores the declared icon URL, resolved to an absolute URL

#### Scenario: Later discovery does not replace a stored icon

- **WHEN** a feed already stores an icon URL and is refreshed, and the refreshed document declares a different icon
- **THEN** the stored icon URL is unchanged

#### Scenario: User sets an icon URL

- **WHEN** the user opens a feed's edit dialog, enters an icon URL, and saves
- **THEN** the feed row, entry list, and reading pane show that icon

#### Scenario: User clears an icon URL

- **WHEN** the user clears a previously set icon URL and saves
- **THEN** the feed falls back to a letter avatar, and later refreshes do not restore a discovered icon

#### Scenario: Feed without an icon shows a letter avatar

- **WHEN** a feed has no icon URL stored
- **THEN** its row, list label, and reading-pane meta line show a letter avatar derived from the feed title
