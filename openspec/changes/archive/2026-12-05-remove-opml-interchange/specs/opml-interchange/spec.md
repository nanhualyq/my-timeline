## REMOVED Requirements

### Requirement: User can import an OPML file

The system SHALL let the user choose an `.opml` file and import it: top-level and nested outlines that carry a feed URL SHALL become subscriptions, and outlines without a feed URL that contain feed outlines SHALL become folders; since folders are flat, feeds from nested folder outlines SHALL be assigned to their top-level ancestor folder. An outline whose URL names a source the application collects itself SHALL become a subscription to that source, and an outline whose URL names a source this build does not provide SHALL be skipped and reported as skipped, rather than stored as a subscription that can never be fetched. The import SHALL report how many feeds were added and how many were skipped. The file SHALL be chosen through the platform's file picker, and the system SHALL accept whatever reference the picker returns — a filesystem path or, where the platform provides one, an opaque document reference — without requiring the reader to copy or move the file first.

#### Scenario: Importing a fresh OPML file

- **WHEN** the user imports an OPML file containing a folder outline "Tech" with two feed outlines inside it, and neither URL is subscribed
- **THEN** a folder "Tech" is created containing both feeds, and the import reports two feeds added

#### Scenario: Importing an OPML file with nested folders

- **WHEN** the user imports an OPML file where a folder outline contains another folder outline containing feeds
- **THEN** the feeds are assigned to the top-level ancestor folder, since folders are flat

#### Scenario: Importing a hand-written custom source

- **WHEN** the user imports an OPML file whose outline URL names a source this build provides
- **THEN** a subscription to that source is created under the source's canonical URL, with no entries until the next refresh

#### Scenario: Importing a custom source this build does not provide

- **WHEN** the user imports an OPML file whose outline URL names a source this build does not provide, alongside outlines that are ordinary feeds
- **THEN** the ordinary feeds are created, no subscription is created for the unknown source, and the import reports it as skipped

#### Scenario: Importing an invalid file

- **WHEN** the user chooses a file that is not well-formed OPML
- **THEN** no folders or feeds are created and the user sees an error message

#### Scenario: Importing through a platform document picker

- **WHEN** the user chooses an OPML file on a platform whose picker returns an opaque document reference rather than a filesystem path
- **THEN** the file is read through that reference, its feeds and folders are created as for a path, and the reported outcome is the same

#### Scenario: A file that cannot be read

- **WHEN** the reference the picker returns cannot be opened or read
- **THEN** no folders or feeds are created and the user sees an error message naming the file

**Reason**: OPML interchange is no longer wanted; the sync document is this application's portable exchange format, and a second interchange path costs code, tests, and spec surface without serving a user need.

**Migration**: Move subscriptions between installations with Import Sync Document / Export Sync Document in the Settings dialog. Feeds and folders previously imported from OPML are ordinary records and stay in place — removing the feature changes no stored data. There is no in-app replacement for reading a foreign OPML file produced by another reader.

### Requirement: Import merges with existing subscriptions

Import SHALL be merge-only: a feed whose URL is already subscribed SHALL be skipped, keeping its existing folder assignment and entries; feeds already present SHALL NOT be duplicated or re-created.

#### Scenario: Importing a URL that is already subscribed

- **WHEN** the user imports an OPML file containing a URL already subscribed under folder "A", and the file lists it under folder "B"
- **THEN** the existing subscription remains in folder "A", no duplicate feed is created, and the import reports it as skipped

**Reason**: This requirement governs OPML import only; OPML interchange is being removed as a whole.

**Migration**: The sync document's own merge rules (see the sync-document capability) govern exchange between installations; no OPML-specific merge behavior remains.

### Requirement: Import does not trigger fetching

Import SHALL only create folder and feed records. It SHALL NOT fetch any feed; entries arrive only through a subsequent manual refresh.

#### Scenario: State after import

- **WHEN** an import adds three feeds to an empty subscription set
- **THEN** the three feeds appear in the sidebar with zero entries until the user refreshes

**Reason**: This requirement governs OPML import only; OPML interchange is being removed as a whole.

**Migration**: The no-fetch guarantee for the remaining exchange path is stated by the sync-document capability.

### Requirement: User can export an OPML file

The system SHALL let the user export their feed subscriptions as an `.opml` file, with each feed placed inside an outline for its folder; uncategorized feeds SHALL be exported as top-level feed outlines. Subscriptions to sources the application collects itself SHALL NOT be exported, because another reader cannot collect them, and a folder holding only such subscriptions SHALL NOT be written, because an import cannot restore it. The export SHALL state how many subscriptions were left out for that reason, so a smaller file is never silent. The exported file SHALL be valid OPML that can be re-imported without loss of folder grouping. The destination SHALL be chosen through the platform's file picker, and the system SHALL write through the reference the picker returns, including opaque document references on platforms that provide them, and SHALL report an error naming the destination when the write fails.

#### Scenario: Exporting subscriptions with folders

- **WHEN** the user exports a subscription set where feed X is in folder "Tech" and feed Y has no folder
- **THEN** the file contains a "Tech" outline wrapping feed X and feed Y as a top-level feed outline

#### Scenario: Round-trip export then import

- **WHEN** the user exports their feed subscriptions and re-imports the file into an empty application state
- **THEN** the same folders, folder grouping, and feed URLs are present afterwards

#### Scenario: A custom source is left out and counted

- **WHEN** the user exports a subscription set holding two feeds and one subscription collected by the application
- **THEN** the file contains the two feeds, the subscription is absent from it, and the export reports that one subscription was not exported

#### Scenario: A folder holding only custom sources is not written

- **WHEN** the user exports a subscription set where folder "BBC" holds one subscription collected by the application and nothing else
- **THEN** no "BBC" outline appears in the file

#### Scenario: Exporting through a platform document picker

- **WHEN** the user exports subscriptions on a platform whose picker returns an opaque document reference
- **THEN** the OPML content is written through that reference and the export reports the number of feeds exported

#### Scenario: A destination that cannot be written

- **WHEN** the destination the picker returns cannot be written
- **THEN** the user sees an error message naming the destination and the subscriptions are unchanged

**Reason**: OPML interchange is no longer wanted; export moves to the sync document, which is this application's own format and carries the same folder grouping.

**Migration**: Use Export Sync Document in the Settings dialog. Note the difference: the sync document is meant to be read back by this application, not by third-party readers, so a file another RSS reader can consume is no longer produced.
