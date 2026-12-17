## MODIFIED Requirements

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

## ADDED Requirements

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
