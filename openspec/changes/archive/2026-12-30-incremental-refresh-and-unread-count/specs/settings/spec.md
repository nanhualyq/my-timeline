## MODIFIED Requirements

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
