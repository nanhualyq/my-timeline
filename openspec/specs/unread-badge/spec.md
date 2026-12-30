# unread-badge Specification

## Purpose

Lets a reader who is away from the window see whether anything new has arrived without being interrupted: the application's icon carries the library-wide unread count, consulted on the reader's own schedule instead of announced through notifications.

## Requirements

### Requirement: The desktop application shows the library-wide unread count as an icon badge

On a desktop platform, the application SHALL show the library-wide unread count — the same figure as the sidebar's "All entries" badge — as a number on its icon where the operating system presents the application (the taskbar entry, the dock). The badge SHALL follow the library rather than any one refresh run: it SHALL appear at startup when unread entries exist, grow as runs add entries, fall as entries are read, and clear entirely when the count reaches zero. A badge surface that is temporarily unavailable (no permission, a shell that ignores badges) SHALL fail silently and SHALL never turn into an error, a notification, or a broken refresh.

#### Scenario: Unread entries arrive while the reader is away

- **WHEN** the application has five unread entries, the reader is in another application, and an automatic run adds seven more
- **THEN** the icon badge shows twelve

#### Scenario: Reading entries lowers the badge

- **WHEN** the icon badge shows twelve and the reader reads ten entries
- **THEN** the icon badge shows two

#### Scenario: The last unread entry clears the badge

- **WHEN** the icon badge shows one and the reader marks that entry read
- **THEN** no badge is shown

#### Scenario: A startup with existing unread shows the badge

- **WHEN** the application starts with unread entries in the library
- **THEN** the icon badge shows the library-wide unread count without waiting for a refresh run

#### Scenario: Nothing unread means no badge

- **WHEN** the library holds no unread entries
- **THEN** no badge is shown


### Requirement: A platform without a badge surface reports nothing outside the application

On a platform whose shell offers no icon badge for this application (Android here), the application SHALL show no external indication of new entries by default: no badge, and — with the refresh-notification setting at its default off — no system notification. The application SHALL NOT fall back to a notification to compensate for a missing badge surface; the sidebar counts and the list's own unread count remain the report. When the reader explicitly enables the refresh-notification setting, that setting governs notification behavior on this platform like any other.

#### Scenario: An Android run stays quiet by default

- **WHEN** an automatic refresh run finishes on Android having added entries, with the refresh-notification setting at its default
- **THEN** no notification is shown, no badge appears on the launcher icon, and the entries appear in the list and its counts as they arrive

#### Scenario: The explicit setting still reaches Android

- **WHEN** the reader has enabled the refresh-notification setting and a run finishes on Android while the application is in the background
- **THEN** a system notification reports the added-entry count
