## ADDED Requirements

### Requirement: An unknown source is refused, and an uncollectable subscription fails without blocking the run

The system SHALL refuse to add a custom-source URL whose source or path this build does not provide, and the error SHALL name the sources this build provides. When a source's paths are open-ended — a path followed by a value the source accepts — the error SHALL state how such a path is written and which values are accepted, rather than list every path, and the accepted range SHALL be enforceable without asking the network. A subscription naming a source this build does not provide — for instance one created by a newer build and received through sync — SHALL stay in the library, SHALL fail its refresh with a message saying the source is unknown to this build, SHALL NOT be reported as a network failure, and SHALL NOT be removed. One such subscription SHALL NOT prevent other subscriptions in the same run from being fetched.

#### Scenario: Unknown source at add time

- **WHEN** the reader submits `timeline://example/news` and no source of that name exists in this build
- **THEN** no subscription is created and the error names the sources this build provides

#### Scenario: Unknown path at add time

- **WHEN** the reader submits a URL whose source exists but whose path that source does not offer
- **THEN** no subscription is created and the error names the paths that source offers, and how a further value after a path is written when the source accepts one

#### Scenario: A synced subscription this build cannot collect

- **WHEN** a refresh covers a subscription whose source is unknown to this build alongside subscriptions it does collect
- **THEN** the other subscriptions are still fetched, the uncollectable subscription fails without interrupting them, and it remains in the library

## REMOVED Requirements

### Requirement: An unknown source is refused, and an uncollectable subscription fails visibly

**Reason**: The requirement is restated above as "An unknown source is refused, and an uncollectable subscription fails without blocking the run": the refresh panel that reported the unknown source to the reader is removed, and refresh failures are deferred to a separate refresh-log change.

**Migration**: No behavior change to the library. An uncollectable subscription still stays in the library, still fails its refresh with the unknown-source reason recorded by the run, and still does not prevent other subscriptions from being fetched; the reason is no longer shown in a panel.
