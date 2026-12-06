# webdav-sync (delta)

## MODIFIED Requirements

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

## ADDED Requirements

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
