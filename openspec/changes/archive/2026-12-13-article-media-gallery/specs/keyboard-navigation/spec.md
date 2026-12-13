## MODIFIED Requirements

### Requirement: Keystrokes are suppressed while typing or while a dialog is open

The application SHALL ignore every navigation and action binding while a text input, text area, or editable element has focus, while the settings dialog or a feed edit dialog is open, while a row menu is open, and while the media gallery is open. Keys pressed in the first three states SHALL reach the focused control with their normal meaning; in the gallery the keys mean what the gallery defines them to mean. `Escape` SHALL keep closing the open dialog, menu, or gallery.

#### Scenario: Typing a feed URL

- **WHEN** the feed dialog is open and the reader types `j` into the URL field
- **THEN** the character appears in the field and the cursor does not move and no entry is opened

#### Scenario: Letter keys do not leak through a dialog

- **WHEN** the settings dialog is open and the reader presses `r` or `A`
- **THEN** no refresh and no batch mark is triggered

#### Scenario: Letter keys do not leak through the gallery

- **WHEN** the media gallery is open and the reader presses `r` or `A`
- **THEN** no refresh and no batch mark is triggered, and the gallery is unchanged

#### Scenario: Escape still closes

- **WHEN** a dialog or a row menu is open and the reader presses `Escape`
- **THEN** it closes and previously typed text is unaffected

#### Scenario: Escape closes the gallery

- **WHEN** the media gallery is open and the reader presses `Escape`
- **THEN** the gallery closes and the reading screen beneath it is unchanged

#### Scenario: Bindings are restored afterwards

- **WHEN** the reader closes a dialog and presses `j`
- **THEN** the cursor moves as usual
