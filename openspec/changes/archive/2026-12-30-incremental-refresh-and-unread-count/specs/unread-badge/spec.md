## MODIFIED Requirements

### Requirement: A platform without a badge surface reports nothing outside the application

On a platform whose shell offers no icon badge for this application (Android here), the application SHALL show no external indication of new entries by default: no badge, and — with the refresh-notification setting at its default off — no system notification. The application SHALL NOT fall back to a notification to compensate for a missing badge surface; the sidebar counts and the list's own unread count remain the report. When the reader explicitly enables the refresh-notification setting, that setting governs notification behavior on this platform like any other.

#### Scenario: An Android run stays quiet by default

- **WHEN** an automatic refresh run finishes on Android having added entries, with the refresh-notification setting at its default
- **THEN** no notification is shown, no badge appears on the launcher icon, and the entries appear in the list and its counts as they arrive

#### Scenario: The explicit setting still reaches Android

- **WHEN** the reader has enabled the refresh-notification setting and a run finishes on Android while the application is in the background
- **THEN** a system notification reports the added-entry count
