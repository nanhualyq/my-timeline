## MODIFIED Requirements

### Requirement: Back navigation unwinds the narrow layout

On a narrow viewport, the system back action SHALL close the reading screen when it is open, otherwise close the drawer when it is open, and otherwise leave the application. The same unwinding SHALL apply to an open dialog or overlay, which SHALL close first — including the open media gallery, the reading screen's action menu and an entry row's long-press menu, which SHALL close before the reading screen or the list beneath them.

#### Scenario: Back from the reading screen

- **WHEN** the reading screen is open and the reader performs the system back action
- **THEN** the reading screen closes and the entry list is shown

#### Scenario: Back from the drawer

- **WHEN** the entry list is shown with the drawer open and the reader performs the system back action
- **THEN** the drawer closes and the entry list remains

#### Scenario: Back from an open dialog

- **WHEN** a dialog is open on a narrow viewport and the reader performs the system back action
- **THEN** the dialog closes and the underlying view is unchanged

#### Scenario: Back from the reading screen's action menu

- **WHEN** the reading screen's action menu is open and the reader performs the system back action
- **THEN** the menu closes, the reading screen remains open on the same entry, and a further back action closes the reading screen

#### Scenario: Back from the media gallery

- **WHEN** the media gallery is open over the reading screen and the reader performs the system back action
- **THEN** the gallery closes, the reading screen remains open on the same entry as it was, and a further back action closes the reading screen

#### Scenario: Back at the top level

- **WHEN** the entry list is shown with no drawer, screen, or dialog open and the reader performs the system back action
- **THEN** the application leaves, as the platform expects
