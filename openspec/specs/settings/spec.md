# settings Specification

## Purpose

Gathers infrequent subscription-management actions — adding a feed, creating a folder, sync-document import/export, and WebDAV sync — into a single Settings dialog opened from one sidebar entry, so the sidebar's first screen stays dedicated to navigation.

## Requirements

### Requirement: Settings dialog hosts subscription-management actions

The system SHALL provide a Settings dialog containing an add-feed-by-URL input, a create-folder action, sync-document import and export actions, and a WebDAV sync section with the connection settings, the last sync status, and a "Sync now" action. Each action SHALL retain the behavior required by its own capability (adding a feed, creating a folder, sync-document import/export, WebDAV sync), and every validation error and outcome message for these actions SHALL be visible while the Settings dialog is open — either directly or by switching to the tab that hosts the action. The dialog SHALL NOT offer OPML import or export.

#### Scenario: Opening settings reveals the management actions

- **WHEN** the user opens the Settings dialog
- **THEN** it shows a tab bar and, on the tab selected by default, a feed URL input and a folder-name input, and the Import Sync Document / Export Sync Document controls and the sync section with the server URL, remote path, username, password, certificate toggle, last-sync status, and a "Sync now" button are reachable by switching to the Sync tab

#### Scenario: Adding a feed from the Settings dialog

- **WHEN** the user enters a valid feed URL in the Settings dialog and submits it
- **THEN** a success or error message is shown inside the dialog and, on success, the new feed appears in the sidebar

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

#### Scenario: No OPML controls are offered

- **WHEN** the user inspects the Settings dialog
- **THEN** it offers no Import OPML or Export OPML control


### Requirement: Settings dialog presents its sections as tabs

The Settings dialog SHALL group its sections into five tabs — "Feeds" (add feed, new folder), "Sync" (sync-document import/export, WebDAV sync), "Behavior" (automatic updating, retention), "Sources" (X credentials), and "Translation" (translation provider) — and SHALL show only the selected tab's sections at a time. The dialog SHALL open on the Feeds tab on every invocation, without remembering a previously selected tab. A dialog-level notice SHALL remain visible above the tab bar from every tab. The tab controls SHALL be plain buttons: the dialog SHALL NOT require a tab-list assistive pattern or arrow-key navigation, and switching tabs SHALL NOT close the dialog, alter the current selection, or change any data.

#### Scenario: The dialog opens on the Feeds tab

- **WHEN** the reader opens the Settings dialog
- **THEN** the Feeds tab is selected and its add-feed input and folder-name input are shown, with no other tab's sections visible

#### Scenario: Switching tabs replaces the visible sections

- **WHEN** the reader activates the Behavior tab
- **THEN** the refresh and retention sections are shown and the Feeds tab's sections are hidden, and activating another tab likewise shows only that tab's sections

#### Scenario: Switching tabs keeps dialog state and data intact

- **WHEN** the reader fills in a section, switches to another tab, and switches back
- **THEN** the entered values are still present, no data has changed, and the dialog is still open

#### Scenario: A dialog-level notice stays visible across tabs

- **WHEN** the dialog shows a notice that is not owned by one section, such as a sync-import summary, and the reader switches to another tab
- **THEN** the notice remains visible while the dialog is open

#### Scenario: Escape and overlay click still close the dialog from any tab

- **WHEN** a non-default tab is selected and the reader presses Escape or clicks the overlay
- **THEN** the dialog closes and the current selection and data are unchanged


### Requirement: Single settings entry point in the sidebar

The system SHALL expose exactly one settings control in the sidebar, and activating it SHALL open the Settings dialog. The dialog SHALL be dismissible via the Escape key and via clicking the overlay, and opening or closing it SHALL NOT alter the current selection or any feed, folder, or entry data. A click means a press that both starts and ends on the overlay: a text-selection drag that begins inside a field and is released on the overlay SHALL NOT dismiss the dialog or discard what was typed.

#### Scenario: Opening settings from the sidebar

- **WHEN** the user activates the settings control in the sidebar
- **THEN** the Settings dialog opens over the current view with the sidebar selection unchanged

#### Scenario: Escape closes the dialog

- **WHEN** the user presses Escape while the Settings dialog is open
- **THEN** the dialog closes and the current selection and data are unchanged


### Requirement: Sidebar first screen is dedicated to navigation

The sidebar SHALL NOT display an add-feed URL form or a new-folder button in its body. Below the settings control, the sidebar's first screen SHALL begin with the global views (All entries, Starred), followed by the folders and feeds list, and the "Folders" group header SHALL carry no action control.

#### Scenario: First screen shows navigation only

- **WHEN** the sidebar is displayed
- **THEN** it shows the settings control, the global views, and the folders/feeds list, with no add-feed input and no "+" button on the Folders header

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

- **WHEN** the reader opens the Settings dialog after a check ran and switches to the tab hosting the refresh section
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


### Requirement: Settings dialog hosts the retention control

The Settings dialog SHALL contain a retention section offering the retention window choices "90 days", "1 year", and "Never", showing the current choice and defaulting to "1 year" for a library that has saved no choice. The section SHALL state plainly that starred entries are never removed. Editing the choice SHALL persist immediately, SHALL be reported inside the dialog, and SHALL take effect at the next cleanup without a restart.

#### Scenario: Choosing a window from Settings

- **WHEN** the reader selects "90 days" in the Settings dialog
- **THEN** the dialog reports "90 days" and the choice survives a restart

#### Scenario: Turning retention off

- **WHEN** the reader selects "Never"
- **THEN** the dialog reports "Never" and no entry is removed by cleanup

#### Scenario: The default is shown before any choice is saved

- **WHEN** the reader opens the Settings dialog on a library that has saved no retention choice and switches to the tab hosting the retention section
- **THEN** the section shows "1 year" as the current choice

#### Scenario: The exemption is stated

- **WHEN** the reader inspects the retention section
- **THEN** it states that starred entries are never removed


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


### Requirement: Settings dialog hosts the X credentials control

The Settings dialog SHALL contain a section in which the reader stores the cookie
that the X source collects with, showing whether a cookie is stored and letting
the reader replace or clear it. Editing it SHALL persist immediately, SHALL be
reported inside the dialog, and SHALL take effect at the next collection without
a restart.

The cookie SHALL be kept in this library's own storage and SHALL NOT be written
into the sync document, so that a document exported or exchanged with another
installation carries no cookie.

#### Scenario: No cookie is stored yet

- **WHEN** the reader opens the Settings dialog on a library that has stored no
  cookie and switches to the tab hosting the X credentials section
- **THEN** the section reports that none is stored, and the dialog says where
  the X source reads it from

#### Scenario: The cookie is stored and survives a restart

- **WHEN** the reader pastes a cookie into the section and restarts the
  application
- **THEN** the section still shows the stored cookie and the X source collects
  with it

#### Scenario: The stored cookie is cleared

- **WHEN** the reader clears the cookie in the section
- **THEN** the dialog reports that none is stored, and the next X collection
  fails for want of one rather than using the cleared value

#### Scenario: The cookie is not part of the synced state

- **WHEN** the reader exports a sync document from a library that has stored a
  cookie
- **THEN** the document carries no cookie, and importing it into another
  installation does not give that installation the ability to collect X


### Requirement: Settings dialog hosts the translation control

The Settings dialog SHALL contain a translation section on the "Translation"
tab offering an enablement switch, a provider base URL input, an API key
input, and a model name input, showing the saved values. Saving SHALL persist
immediately, SHALL be reported inside the dialog, and SHALL take effect for
the next translation batch without a restart. An incomplete configuration
saved while the switch is on SHALL be reported as an error inside the dialog
rather than failing silently later.

#### Scenario: Saving a provider configuration

- **WHEN** the reader enables translation, enters a base URL, an API key, and a
  model, and saves
- **THEN** the dialog reports the configuration was saved and keeps the values
  on screen, and a later list load uses them

#### Scenario: The default is off

- **WHEN** the reader opens the Settings dialog on a library that has saved no
  translation configuration
- **THEN** the translation section shows the feature off, with empty provider
  fields

#### Scenario: An incomplete configuration is reported

- **WHEN** the reader saves with the switch on but at least one provider field
  empty
- **THEN** the dialog shows an error naming the missing field inside the
  translation section


### Requirement: Settings dialog hosts the refresh-notification control

The Settings dialog SHALL contain a refresh-notification section offering a
toggle that reports a finished refresh run as a system notification. The
toggle SHALL default to off for an installation that has saved no choice,
SHALL persist immediately as a device-local choice, SHALL be reported inside
the dialog, and SHALL take effect for the next finished run without a
restart. Enabling the toggle SHALL request the platform's notification
permission while the reader is looking at the application; a refused or
unavailable permission SHALL NOT be reported as an error and SHALL NOT block
the toggle — with permission missing, a finished run simply raises no
notification and the sidebar and list counts remain the report.

#### Scenario: The default is shown before any choice is saved

- **WHEN** the reader opens the Settings dialog on an installation that has
  saved no refresh-notification choice and switches to the tab hosting the
  section
- **THEN** the section shows the toggle as off

#### Scenario: Turning the notification on

- **WHEN** the reader turns the toggle on and a later refresh run finishes
  while they are not looking
- **THEN** a system notification reports the added-entry count and the choice
  survives a restart

#### Scenario: Turning the notification off

- **WHEN** the reader turns the toggle off
- **THEN** the dialog reports it as off, the choice survives a restart, and no
  further finished run notifies without a restart

#### Scenario: Enabling asks for permission while the reader is there

- **WHEN** the reader turns the toggle on on a platform that requires a
  runtime notification permission
- **THEN** the permission is requested while the dialog is open rather than at
  application startup

#### Scenario: A refused permission is not an error

- **WHEN** the reader enables the toggle but the platform refuses the
  notification permission
- **THEN** the dialog reports the toggle as on, no error is raised, and
  finished runs raise no notification


### Requirement: Settings dialog hosts the SakuraFrp credentials control

The Settings dialog SHALL contain a section in which the reader stores the access
key (访问密钥) that the natfrp source collects with, showing whether a key is
stored and letting the reader replace or clear it. Editing it SHALL persist
immediately, SHALL be reported inside the dialog, and SHALL take effect at the
next collection without a restart.

The key SHALL be kept in this library's own storage and SHALL NOT be written into
the sync document, so that a document exported or exchanged with another
installation carries no key.

#### Scenario: No key is stored yet

- **WHEN** the reader opens the Settings dialog on a library that has stored no
  SakuraFrp key and switches to the tab hosting the sources sections
- **THEN** the SakuraFrp section reports that none is stored, and the dialog says
  where the natfrp source reads it from

#### Scenario: The key is stored and survives a restart

- **WHEN** the reader enters an access key in the section and restarts the
  application
- **THEN** the section still shows a key as stored and the natfrp source collects
  with it

#### Scenario: The stored key is cleared

- **WHEN** the reader clears the access key in the section
- **THEN** the dialog reports that none is stored, and the next natfrp collection
  fails for want of one rather than using the cleared value

#### Scenario: The key is not part of the synced state

- **WHEN** the reader exports a sync document from a library that has stored a
  SakuraFrp key
- **THEN** the document carries no key, and importing it into another
  installation does not give that installation the ability to collect natfrp
