## REMOVED Requirements

### Requirement: A sync runs at startup, when the window regains focus, and on demand

**Reason**: All three triggers are *arrival* triggers: they fire when the reader comes back to the application, never after the reader stops working. The changes made at the end of a session — the evening's last stars and read marks — therefore have no trigger left to carry them to the server once that device is shut down, so the next device cannot inherit them. A five-minute throttle then made the one trigger the reader could actually time (an activated sync) share the fate of the automatic ones.

**Migration**: A sync now runs only when the reader activates a sync control, and the entry list carries that control together with a statement of whether this installation still owes the server changes. See "A sync runs only when the reader asks for one" and "The entry list's sync control states where this installation stands".

## MODIFIED Requirements

### Requirement: A sync that changed the library refreshes the view

After a sync applies changes to the local library, the application SHALL refresh the view so the reader sees them without restarting: the sidebar's subscriptions and folders, the unread counts, the entry list the reader has loaded, and the open entry.

The decision SHALL be the recorded "library changed" statement alone, not the outcome: a sync that failed after it had already applied changes SHALL refresh, and a sync that applied nothing SHALL NOT refresh, whatever its outcome. Refreshing SHALL NOT change the reader's selection, the current filter, or how many rows were loaded, and a sync activated from Settings SHALL leave the Settings dialog open with its status line updated.

A refresh triggered this way SHALL NOT fetch the entries of newly synced subscriptions: entry bodies are re-acquired by each installation through the existing refresh actions, so a subscription imported by a sync appears in the sidebar with whatever entries this installation already holds.

#### Scenario: A download-only sync shows its changes immediately

- **WHEN** a sync imports subscriptions or folders written by another installation and nothing needs uploading
- **THEN** the sidebar and the entry counts show them as soon as the sync finishes, with no restart

#### Scenario: Imported read marks reach the list

- **WHEN** a sync imports a read mark or a star for an entry that is in the loaded list
- **THEN** that row and the unread counts reflect it as soon as the sync finishes

#### Scenario: A failure after a merge still refreshes

- **WHEN** a sync merges remote changes into the library and then fails to write the merged document back
- **THEN** the failure is reported and the view still shows the changes that were applied

#### Scenario: A manual sync refreshes without closing the dialog

- **WHEN** the reader activates "Sync now" and the sync applies changes
- **THEN** the status line shows the outcome and the view behind the dialog is refreshed, with the selection unchanged

#### Scenario: Nothing applied leaves the view alone

- **WHEN** a sync applies nothing to the local library, whether it found nothing to do or failed before merging
- **THEN** the view is not refreshed and the reader's scroll position and loaded rows are untouched

#### Scenario: A new subscription arrives without its entries

- **WHEN** a sync imports a subscription this installation has never fetched
- **THEN** the subscription is listed while its entry list stays as empty as the library is, until the reader refreshes it

### Requirement: WebDAV connection settings are configurable and stored locally

The system SHALL let the reader configure a WebDAV server URL, a remote document path, a username, a password, and whether to accept an invalid TLS certificate. The settings, including the password, SHALL be stored in the local database; a later session SHALL use them without the reader entering them again.

The remote document path SHALL be resolved against the server URL, and a path the reader leaves empty SHALL resolve to a default document name rather than to the collection root.

#### Scenario: Settings survive a restart

- **WHEN** the reader configures a server URL, path, username, and password, and then restarts the application
- **THEN** the connection is still configured, and a sync started from a sync control uses it without re-entering anything

#### Scenario: An empty path falls back to a default

- **WHEN** the reader supplies a server URL and leaves the remote path empty
- **THEN** the system uses a default document path under that server rather than writing to the collection root

#### Scenario: Incomplete configuration disables syncing

- **WHEN** no server URL has been configured
- **THEN** no sync is attempted, and the Settings dialog says the connection is not configured

## ADDED Requirements

### Requirement: A sync runs only when the reader asks for one

The system SHALL run a sync only when the reader activates a sync control: the control in the entry list, or "Sync now" in Settings. The system SHALL NOT run a sync at startup, when the window regains focus, when the application becomes visible again, when the connection settings are saved or tested, or on a background timer. None of those occasions SHALL cause a request to the WebDAV server.

A sync already in progress SHALL NOT be started a second time; a second activation that arrives during a sync SHALL be ignored rather than queued.

Because no sync is automatic, the system SHALL NOT decline a sync the reader asked for on the grounds that another one ran recently: an activated sync SHALL run.

#### Scenario: Startup leaves the server untouched

- **WHEN** the application starts with a configured connection
- **THEN** no sync runs and the document on the server is neither read nor written, and the entry list states whatever the last recorded sync left

#### Scenario: Returning to the window does not sync

- **WHEN** the reader leaves the window and comes back to it, or brings the application back to the foreground on a device that hides it
- **THEN** no sync runs

#### Scenario: Saving the connection does not sync

- **WHEN** the reader saves the WebDAV connection settings, or tests the connection
- **THEN** no sync runs, and the first document written is the one an activated sync produces

#### Scenario: Activating the control syncs

- **WHEN** the reader activates the entry list's sync control with a configured connection
- **THEN** a sync runs immediately and its outcome is reported to the reader

#### Scenario: A running sync is not duplicated

- **WHEN** the reader activates a sync control while a sync is already running
- **THEN** no second sync starts and the running one completes normally

#### Scenario: A sync is never refused as too recent

- **WHEN** the reader activates a sync control immediately after a previous sync finished
- **THEN** the sync runs rather than being skipped or answered with the previous status

### Requirement: The entry list's sync control states where this installation stands

The entry list SHALL carry a sync control that runs a sync when activated, and SHALL state, without the reader opening Settings:

- whether the local library holds changes the server has not been given yet,
- that a sync is running,
- that the last sync attempt failed,
- that no sync has ever completed for the configured document,
- that no connection is configured at all.

The "changes not yet given to the server" statement SHALL be recorded in the local database rather than held in memory, so it survives a restart, and SHALL be derived from the library's own record of edits rather than from elapsed time: an edit made after the last successful sync SHALL be reported as pending, and a library unchanged since that sync SHALL NOT be.

An edit made while a sync is running SHALL leave the changes pending rather than being reported as uploaded, because that edit may have missed the upload.

The control SHALL be present whether or not a connection is configured. With none configured it SHALL be disabled, SHALL NOT start a sync, and SHALL say that the connection has not been set up and where it is set up. A control that appears only once the reader has already found the connection form cannot be discovered by using the list.

Activating the control SHALL report the outcome where the reader is, in the same transient area that the refresh progress and the undo offer use, naming what the sync applied and, on failure, why. The outcome SHALL NOT require the Settings dialog to be opened, and SHALL NOT close or replace any view the reader has open.

#### Scenario: An edit is reported as pending

- **WHEN** the reader marks an entry read, stars an entry, or changes subscriptions after the last successful sync
- **THEN** the sync control states that the library holds changes the server has not been given

#### Scenario: A successful sync clears the statement

- **WHEN** a sync completes without failing
- **THEN** the sync control no longer states that changes are pending

#### Scenario: Pending changes survive a restart

- **WHEN** the reader makes an edit, does not sync, and restarts the application
- **THEN** the sync control still states that changes are pending

#### Scenario: An edit during a sync stays pending

- **WHEN** the reader makes an edit while a sync is running
- **THEN** after that sync finishes the control still states that changes are pending

#### Scenario: A failed sync stays pending

- **WHEN** a sync fails
- **THEN** the control states that the last attempt failed and that changes remain pending

#### Scenario: An unconfigured control says so instead of disappearing

- **WHEN** the entry list is shown with no WebDAV connection configured
- **THEN** the sync control is present and disabled, and states that the connection has not been set up and that Settings is where it is set up

#### Scenario: A never-synced connection is distinguishable

- **WHEN** a connection is configured but no sync has completed for it
- **THEN** the control states that this installation has never synced, rather than presenting an old or unknown timestamp

#### Scenario: The outcome is reported where the sync was started

- **WHEN** the reader activates the control in the entry list and the sync applies changes
- **THEN** a transient report names what was applied, the view behind it shows those changes, and Settings stays closed

#### Scenario: A failure names its reason where the sync was started

- **WHEN** the reader activates the control and the sync fails
- **THEN** the transient report gives the reason the sync failed
