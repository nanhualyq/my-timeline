# settings Specification

## Purpose

Gathers infrequent subscription-management actions — adding a feed, creating a folder, OPML import/export, sync-document import/export, and WebDAV sync — into a single Settings dialog opened from one sidebar entry, so the sidebar's first screen stays dedicated to navigation.

## Requirements

### Requirement: Settings dialog hosts infrequent subscription-management actions

The system SHALL provide a Settings dialog containing an add-feed-by-URL input, a create-folder action, OPML import and export actions, sync-document import and export actions, and a WebDAV sync section with the connection settings, the last sync status, and a "Sync now" action. Each action SHALL retain the behavior required by its own capability (adding a feed, creating a folder, OPML import/export, sync-document import/export, WebDAV sync), and every validation error and outcome message for these actions SHALL be visible while the Settings dialog is open.

#### Scenario: Opening settings reveals the management actions

- **WHEN** the user opens the Settings dialog
- **THEN** it shows a feed URL input, a folder-name input, Import OPML / Export OPML controls, Import Sync Document / Export Sync Document controls, and a sync section with the server URL, remote path, username, password, certificate toggle, last-sync status, and a "Sync now" button

#### Scenario: Adding a feed from the Settings dialog

- **WHEN** the user enters a valid feed URL in the Settings dialog and submits it
- **THEN** a success or error message is shown inside the dialog and, on success, the new feed appears in the sidebar

#### Scenario: Import summary is reported in the Settings dialog

- **WHEN** the user imports an OPML file from the Settings dialog
- **THEN** the import summary (feeds added, feeds skipped, folders created) is shown in the dialog, and the imported feeds and folders appear in the sidebar

#### Scenario: Creating a folder from the Settings dialog

- **WHEN** the user creates a folder named "Tech" from the Settings dialog
- **THEN** an empty folder named "Tech" appears in the sidebar and the dialog reports success

#### Scenario: Sync-document import summary is reported in the Settings dialog

- **WHEN** the user imports a sync document from the Settings dialog
- **THEN** the applied-changes summary is shown in the dialog, and the imported feeds and folders appear in the sidebar

#### Scenario: Sync-document export outcome is reported in the Settings dialog

- **WHEN** the user exports a sync document from the Settings dialog and picks a destination
- **THEN** the dialog reports that the document was written

#### Scenario: A rejected sync document reports why

- **WHEN** the user picks a sync document that this build cannot read
- **THEN** the dialog shows the reason it was rejected and the sidebar is unchanged

#### Scenario: WebDAV settings are edited and saved in the dialog

- **WHEN** the user enters a server URL, remote path, username, and password and saves them
- **THEN** the dialog reports that the connection was saved and keeps the values on screen

#### Scenario: The dialog reports the last sync

- **WHEN** the user opens the Settings dialog after a sync ran
- **THEN** the sync section shows when that sync ran and what it did, or why it failed

#### Scenario: Sync now runs from the dialog

- **WHEN** the user activates "Sync now" in the dialog
- **THEN** a sync runs and the status line shows its outcome without the dialog closing or the selection changing

#### Scenario: The dialog keeps closing on Escape and overlay click

- **WHEN** the Settings dialog is open and the user presses Escape or clicks the overlay
- **THEN** the dialog closes and the current selection and data are unchanged

### Requirement: Single settings entry point in the sidebar

The system SHALL expose exactly one settings control in the sidebar, and activating it SHALL open the Settings dialog. The dialog SHALL be dismissible via the Escape key and via clicking the overlay, and opening or closing it SHALL NOT alter the current selection or any feed, folder, or entry data.

#### Scenario: Opening settings from the sidebar

- **WHEN** the user activates the settings control in the sidebar
- **THEN** the Settings dialog opens over the current view with the sidebar selection unchanged

#### Scenario: Escape closes the dialog

- **WHEN** the user presses Escape while the Settings dialog is open
- **THEN** the dialog closes and the current selection and data are unchanged

### Requirement: Sidebar first screen is dedicated to navigation

The sidebar SHALL NOT display an add-feed URL form, OPML import/export buttons, or a new-folder button in its body. Below the settings control, the sidebar's first screen SHALL begin with the global views (All entries, Starred), followed by the folders and feeds list, and the "Folders" group header SHALL carry no action control.

#### Scenario: First screen shows navigation only

- **WHEN** the sidebar is displayed
- **THEN** it shows the settings control, the global views, and the folders/feeds list, with no add-feed input, no OPML buttons, and no "+" button on the Folders header

#### Scenario: Add feed remains reachable

- **WHEN** the user wants to add a feed while looking at the sidebar
- **THEN** the add-feed input is available by opening the Settings dialog rather than being present in the sidebar body

### Requirement: Settings dialog hosts the automatic-updating control

The Settings dialog SHALL contain a refresh section offering a switch for automatic updating and the time of the last check. Editing the switch SHALL persist the choice immediately and SHALL report the new setting inside the dialog, and the section SHALL state plainly whether automatic updating is on or off.

The section SHALL NOT offer an interval for the whole library, and SHALL NOT report a time at which the next check is due. How often a subscription is fetched is a property of that subscription, set in its own edit dialog, and the section SHALL say so.

#### Scenario: Turning automatic updating on from Settings

- **WHEN** the reader enables automatic updating in the Settings dialog
- **THEN** the dialog reports that it is on and the choice survives a restart

#### Scenario: The dialog reports the last check

- **WHEN** the reader opens the Settings dialog after a check ran
- **THEN** the refresh section shows when it ran

#### Scenario: Turning automatic updating off

- **WHEN** the reader switches automatic updating off
- **THEN** the dialog reports that it is off and no further check fetches anything

#### Scenario: No library-wide interval is offered

- **WHEN** the reader inspects the refresh section
- **THEN** it offers one switch and one statement of the last check, with no interval control and no statement of when the next check is due

#### Scenario: The section names where the interval lives

- **WHEN** the reader looks for a way to make one subscription refresh less often
- **THEN** the refresh section points to the subscription's own edit dialog

### Requirement: The add-feed input suggests the sources this build provides

The add-feed input SHALL offer, as autocomplete candidates, the subscription URLs of the custom sources this build provides, and SHALL continue to accept any text the reader types, so a publisher feed URL and a source URL outside the offered set remain submittable. The candidates SHALL be obtained from the application rather than compiled into the frontend, so that the offers follow the sources the running build actually collects. The input's own hint text SHALL name the `timeline://` form, so the source route is discoverable before the candidate list is opened. When the application provides no custom sources, the input SHALL show no candidates and no hint that a source exists.

#### Scenario: Focusing the add-feed input offers the sources

- **WHEN** the reader opens the Settings dialog and focuses the add-feed input
- **THEN** the input offers one candidate per custom-source URL this build provides, each of the form `timeline://<source>/<path>`

#### Scenario: A candidate fills the input

- **WHEN** the reader picks an offered candidate
- **THEN** the input holds that URL and submitting it creates the subscription, with no error

#### Scenario: Typed text is still submitted as typed

- **WHEN** the reader types a publisher feed URL that is not among the candidates and submits it
- **THEN** the application subscribes to it exactly as it does without the candidate list

#### Scenario: Candidates follow the build, not the frontend

- **WHEN** a source is added to or removed from the build, with no change to the frontend
- **THEN** the offered candidates are exactly the URLs of the sources that build provides

#### Scenario: A build with no sources offers no candidates

- **WHEN** the running build provides no custom sources
- **THEN** the add-feed input offers no candidates and its hint text does not imply that a source subscription is available
