## MODIFIED Requirements

### Requirement: A run finishing while the reader is not looking is reported with a system notification

When a refresh run finishes while the reader is not looking at the application AND the refresh-notification setting is enabled, the application SHALL surface the number of entries the run added as a system notification, so a summary that opens into a window nobody is watching still reaches them. The setting SHALL default to off: with the default setting, a finished run SHALL NOT notify on any platform, and the in-app panel plus the sidebar counts remain the report. "Not looking" SHALL be judged by whichever signal the platform actually reports when the reader goes away: a desktop window that is covered by other windows loses focus while staying visible, and an application sent to the background on mobile becomes hidden while its focus state is not dependable — so neither signal alone is sufficient on both. The notification SHALL report only the added-entry count; failures and skips remain the in-app panel's report. A run that added no entries SHALL NOT notify. The in-app panel SHALL keep behaving as it does for a run the reader is watching; the notification is an additional channel, not a replacement.

When the reader is looking at the application, a finished run SHALL NOT notify even when the setting is enabled: the panel they are looking at is the report.

On a platform that requires a runtime permission for system notifications, the application SHALL request it at the moment the reader enables the setting, while the application is focused, before it can be needed — not at startup, when the default-off setting means there is nothing to ask for. If permission is refused or unavailable, the application SHALL fall back silently to today's behavior — the in-app panel only — and SHALL NOT treat the refusal as an error.

Enabling or disabling the setting SHALL take effect for the next finished run, without a restart.

#### Scenario: A run completes after the reader switched away

- **WHEN** the reader has enabled the refresh-notification setting, a refresh run is in flight, the reader switches to another application, and the run finishes having added twelve entries
- **THEN** a system notification reports twelve added entries

#### Scenario: A covered desktop window completes a run

- **WHEN** the refresh-notification setting is enabled, automatic updating is on, the desktop window is visible but covered by other windows, and a run finishes having added three entries
- **THEN** a system notification reports three added entries

#### Scenario: A backgrounded mobile run notifies even though focus state disagrees

- **WHEN** the refresh-notification setting is enabled, a refresh run is in flight on a mobile platform, the reader sends the application to the background (the document reports hidden while its focus state still reads as focused), and the run finishes having added one entry
- **THEN** a system notification reports one added entry

#### Scenario: The default setting notifies nobody

- **WHEN** a refresh run finishes while the reader is not looking, having added entries, and no refresh-notification choice has been saved
- **THEN** no system notification is shown and the in-app panel remains the report

#### Scenario: A focused run does not notify

- **WHEN** a run finishes while the reader is looking at the application and has added entries
- **THEN** no system notification is shown and the in-app panel reports the run as it does today

#### Scenario: Nothing added means no notification

- **WHEN** a run finishes while the reader is not looking and added no entries
- **THEN** no system notification is shown

#### Scenario: Refused permission degrades quietly

- **WHEN** the reader has denied the notification permission, the setting is enabled, and a run finishes while the reader is not looking
- **THEN** no notification is attempted and the in-app panel remains the only report

#### Scenario: Disabling the setting stops notifications at once

- **WHEN** the reader turns the refresh-notification setting off and a later run finishes while they are not looking
- **THEN** no system notification is shown, without a restart
