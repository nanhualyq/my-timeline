## MODIFIED Requirements

### Requirement: Refreshing is available on resume

On a narrow viewport the application SHALL keep the existing manual refresh actions reachable, and a refresh activated that way SHALL NOT block interaction while it runs. Returning to the foreground SHALL NOT start a refresh of its own: the feeds of the current selection are fetched by the reader's own action, or by the automatic check one timer period later, whichever comes first. A refresh that fails SHALL be reported as it is everywhere else, leaving the list usable.

While the application is not in the foreground it SHALL schedule no fetch of its own.

#### Scenario: Returning to the app refreshes

- **WHEN** the application is brought back to the foreground after being in the background
- **THEN** nothing is fetched at the moment of returning, and a feed whose minimum interval has passed is fetched by the automatic check that follows, when automatic updating is on

#### Scenario: Manual refreshes stay reachable

- **WHEN** the reader is on a narrow viewport
- **THEN** the manual refresh actions are reachable and refresh the current selection without blocking the list

#### Scenario: A failed refresh is reported without blocking

- **WHEN** a refresh fails for one or more feeds
- **THEN** the failure is reported as the existing refresh reporting does and the list remains usable

#### Scenario: No background work while stopped

- **WHEN** the application is not in the foreground
- **THEN** it schedules no fetch of its own and performs no reading-loop work
