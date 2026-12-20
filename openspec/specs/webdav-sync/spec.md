# webdav-sync Specification

## Purpose

Keeps the sync document on a WebDAV collection so a reader's shared library state moves between installations without anyone carrying a file: connection settings and where they are stored, the conditional read / merge / conditional write cycle, what counts as a change worth sending, when a sync runs, what the reader is told about it, and how the view reflects the changes a sync applied.

## Requirements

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

### Requirement: Records for retired document URLs are not kept

When the connection is saved, or when the application starts with a connection configured, the system SHALL discard the local per-document sync records — the last status, the etag, the baseline, and the fingerprint of the last uploaded document — recorded for any document URL other than the one now configured. Records for the configured document SHALL be kept, since the sync control's "never synced" / "pending" / last-status statements are derived from them. Discarding SHALL be a local operation only and SHALL NOT send any request to the server.

#### Scenario: Switching documents discards the old records

- **WHEN** the reader points the connection at a different document and saves the connection
- **THEN** no records for the previously configured document remain locally, no request is sent to the server, and the new document is reported as never synced until a sync runs

#### Scenario: Records accumulated by earlier switches are cleaned up

- **WHEN** the application starts and the local database holds records for document URLs the reader is not configured for
- **THEN** those records are discarded while the configured document's records are kept

#### Scenario: Saving unchanged coordinates keeps its records

- **WHEN** the reader saves the connection with the same server and document but different credentials
- **THEN** the configured document's records are kept, so its last status and pending state are not lost

### Requirement: The connection can be tested before it is relied on

The system SHALL provide a way to test the configured connection, reporting whether the server is reachable, whether the credentials are accepted, and whether the configured document exists. A failed test SHALL report the reason: unreachable host, rejected credentials, missing collection, or rejected certificate.

#### Scenario: Testing a working connection

- **WHEN** the reader tests a connection to a reachable server with valid credentials
- **THEN** the system reports that the connection succeeded and whether the document already exists there

#### Scenario: Rejected credentials are named as such

- **WHEN** the server answers the test request with an authentication failure
- **THEN** the message says the username or password was rejected, not that the host was unreachable

#### Scenario: A self-signed certificate is reported unless accepted

- **WHEN** the server presents a certificate the system does not trust, and accepting invalid certificates is switched off
- **THEN** the test fails with a certificate error, and the message names that cause

### Requirement: A sync merges before it overwrites

The system SHALL read the remote document, merge it into the local library using the sync-document rules, and upload the merged result. Uploading SHALL be conditional on the version that was read, so a document changed by another installation in the meantime is not silently overwritten: on a rejected write the system SHALL read the new version, merge again, and retry a bounded number of times before giving up and reporting the failure.

When the remote document does not exist, the system SHALL upload the current local document and create it. This SHALL hold even when the library has not changed since the last upload: the "nothing to send" short-circuit applies only to a server that still holds the document, and SHALL NOT report "nothing changed" while the server holds nothing.

#### Scenario: Local and remote changes are both kept

- **WHEN** the local library gained a star and the remote document gained a subscription since the last sync
- **THEN** after the sync the local library has both, and the remote document describes both

#### Scenario: A concurrent write is re-read rather than overwritten

- **WHEN** another installation writes the document between the read and the conditional write
- **THEN** the write is rejected, the system reads the new version, merges again, and uploads the result

#### Scenario: A missing remote document is created

- **WHEN** the remote document does not exist
- **THEN** the sync uploads the current library's document and reports that it created it

#### Scenario: A missing document is recreated even when the library is unchanged

- **WHEN** the remote document does not exist and the library has not changed since the last upload
- **THEN** the sync uploads the current library's document and reports that it created it, rather than reporting that nothing changed while the server holds nothing

#### Scenario: Unreachable server changes nothing locally

- **WHEN** the server cannot be reached
- **THEN** the local library is unchanged and the failure is reported

### Requirement: A sync does no work when nothing changed

The system SHALL avoid downloading when the remote document is unchanged since the last sync, and SHALL avoid uploading when the merged document is identical to what it last uploaded.

For this comparison to be exact, rendering the same shared library state SHALL produce identical text: the document's records SHALL be emitted in a stable order, and re-exporting an unchanged library SHALL produce byte-identical text.

#### Scenario: Unchanged remote document is not downloaded

- **WHEN** the remote document has not changed since the last sync
- **THEN** the sync downloads nothing and reports that nothing changed

#### Scenario: Unchanged library is not uploaded

- **WHEN** neither the remote document nor the local library changed since the last sync
- **THEN** the sync writes nothing to the server

#### Scenario: Two installations with the same state render the same text

- **WHEN** two installations hold the same shared state and each exports a document
- **THEN** the two documents are byte-identical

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

### Requirement: A sync report states its outcome at a glance and only a failure waits to be dismissed

The transient report of a sync's outcome SHALL carry a mark that identifies the outcome without reading the sentence: a check in green for an outcome that did not fail (`synced`, `created`, `nothing_changed`), and a cross in red for `failed`. The mark SHALL be a filled badge rather than a bare glyph, so it cannot be mistaken for the report's dismiss control, and it SHALL be hidden from assistive technology because the sentence already names the outcome.

The mark SHALL NOT replace the sentence: the report SHALL still say what the sync did, or why it failed, in words. A reader who cannot see the mark SHALL still be told the same outcome.

A report whose outcome did not fail SHALL retire on its own after a short window, so that a successful sync never has to be dismissed to uncover the list behind it. That window SHALL be the same one the refresh report already uses for a finished run, because both are the same kind of "this is done" statement in the same area.

A report whose outcome failed SHALL NOT retire on its own: it SHALL stay until the reader dismisses it, because the reason it names is the part worth reading more than once. It SHALL remain dismissible by the same control that dismisses it today.

The rules SHALL be the same wherever the report appears, since the entry list's sync control and the `y` key produce one report, not two.

#### Scenario: A successful sync clears itself away

- **WHEN** the reader activates the sync control and the sync completes without failing
- **THEN** the report carries the success mark, and after the retirement window it is gone without the reader touching it

#### Scenario: Every non-failed outcome carries the same success mark

- **WHEN** a sync reports `synced`, `created`, or `nothing_changed`
- **THEN** the report carries the green check and retires on its own, including the `nothing_changed` outcome that applied changes to the local library

#### Scenario: A failure waits for the reader

- **WHEN** the reader activates the sync control and the sync fails
- **THEN** the report carries the red cross and the reason, and it is still on screen after the retirement window has passed

#### Scenario: The failure can still be dismissed

- **WHEN** a failed report is on screen and the reader activates its dismiss control
- **THEN** the report is removed

#### Scenario: A second sync restarts the window

- **WHEN** the reader syncs twice in a row and both succeed
- **THEN** the second report replaces the first and is given the full retirement window of its own, rather than inheriting the first one's remaining time

#### Scenario: The mark adds to the sentence rather than replacing it

- **WHEN** the reader reads the report with a screen reader, or reads the text of a failure
- **THEN** the outcome and, on failure, the reason are still stated in words

#### Scenario: The keyboard's report obeys the same rule

- **WHEN** the reader presses `y`, the sync succeeds, and the reader waits
- **THEN** the report that appears in the notice area retires on its own exactly as the control's does

### Requirement: The reader can see the sync status

The Settings dialog SHALL show when the last sync ran and what it did — up to and including "nothing changed" — and the reason it failed when it failed. The status SHALL be recorded so that a sync that ran before the dialog was opened is still reported.

The status SHALL state, separately from the outcome, whether that sync applied changes to the local library. The outcome SHALL keep describing what happened to the remote document (`synced`, `created`, `nothing_changed`, `failed`); a sync that downloaded and merged remote changes without needing to upload anything SHALL report a "nothing changed" outcome together with a "library changed" statement, and its detail SHALL still name how many subscriptions, folders, stars, and read marks were applied.

A status recorded by an earlier build, which carries no "library changed" statement, SHALL still be shown rather than discarded.

#### Scenario: A successful sync is reported

- **WHEN** a sync applies remote changes
- **THEN** the status line names when it ran and how many subscriptions, folders, stars, and read marks were applied

#### Scenario: A no-op sync still reports

- **WHEN** a sync finds nothing to do
- **THEN** the status line says nothing changed and when that was determined

#### Scenario: A download-only sync reports both facts

- **WHEN** a sync applies remote changes and the merged document is identical to the document it just read, so nothing is uploaded
- **THEN** the status line reports that the document on the server was unchanged and names the changes applied to the local library

#### Scenario: A failed sync keeps its reason

- **WHEN** a sync fails, and the reader opens Settings afterwards
- **THEN** the status line shows the failure reason from that sync

#### Scenario: A status from an earlier build is still shown

- **WHEN** the recorded status was written by a build that did not record whether the library changed
- **THEN** the dialog shows the recorded outcome, time, and detail as before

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

### Requirement: Shared feed record carries the icon URL

A feed's shared record SHALL carry its icon URL and the counter of the edit that set it, mirroring the custom title and its counter. An icon URL set by the user SHALL be exported in the document so another installation can apply it; an icon URL that was only automatically discovered SHALL NOT be exported and SHALL be re-derived locally on each installation. When merging, an icon URL whose counter is higher than the local one SHALL replace the local value, including replacing it with NULL when the edit cleared it.

#### Scenario: User-set icon URL is shared

- **WHEN** the user sets a feed's icon URL and syncs
- **THEN** the remote document carries the icon URL and another installation applying it shows the same icon

#### Scenario: Automatically discovered icon is not exported

- **WHEN** a feed's icon URL was only discovered automatically and never set by the user
- **THEN** the exported document does not carry an icon URL for that feed

#### Scenario: Merging takes the higher counter

- **WHEN** the local feed has no icon and the remote document carries an icon URL with a higher counter
- **THEN** after the merge the local feed shows the remote icon

#### Scenario: A cleared icon URL merges as NULL

- **WHEN** the local feed shows an icon and the remote document records a NULL icon URL with a higher counter
- **THEN** after the merge the local feed falls back to its letter avatar
