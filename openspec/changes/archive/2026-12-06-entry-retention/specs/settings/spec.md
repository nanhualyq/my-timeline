# settings (delta)

## ADDED Requirements

### Requirement: Settings dialog hosts the retention control

The Settings dialog SHALL contain a retention section offering the retention window choices "90 days", "1 year", and "Never", showing the current choice and defaulting to "1 year" for a library that has saved no choice. The section SHALL state plainly that starred entries are never removed. Editing the choice SHALL persist immediately, SHALL be reported inside the dialog, and SHALL take effect at the next cleanup without a restart.

#### Scenario: Choosing a window from Settings

- **WHEN** the reader selects "90 days" in the Settings dialog
- **THEN** the dialog reports "90 days" and the choice survives a restart

#### Scenario: Turning retention off

- **WHEN** the reader selects "Never"
- **THEN** the dialog reports "Never" and no entry is removed by cleanup

#### Scenario: The default is shown before any choice is saved

- **WHEN** the reader opens the Settings dialog on a library that has saved no retention choice
- **THEN** the section shows "1 year" as the current choice

#### Scenario: The exemption is stated

- **WHEN** the reader inspects the retention section
- **THEN** it states that starred entries are never removed
