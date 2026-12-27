## ADDED Requirements

### Requirement: A paused feed takes part in no fetch

Every subscription SHALL carry a pause switch, off by default. While a
subscription is paused, no refresh scope SHALL fetch it: the automatic check, the
list's refresh action and its keyboard shortcut, the pull gesture, a folder's
refresh, the whole-library force refresh, the subscription's own refresh
(ordinary or force), and the retry of failed feeds SHALL all leave it out.
Pausing SHALL NOT be lifted by a force refresh, and a paused feed SHALL NOT count
as skipped for its minimum interval. Resuming SHALL restore the subscription to
the ordinary interval rules without an immediate fetch triggered by the switch
itself.

#### Scenario: The schedule leaves a paused feed alone

- **WHEN** automatic updating runs and one subscription is paused
- **THEN** that subscription is not fetched while the others are

#### Scenario: A bulk refresh leaves a paused feed alone

- **WHEN** the reader triggers a refresh of the whole library, a folder, or the list's selection while a subscription is paused
- **THEN** that subscription is not fetched and the other eligible feeds are

#### Scenario: Force does not resume a paused feed

- **WHEN** a feed is paused and the reader chooses the whole-library or the feed's own force refresh
- **THEN** that feed is not fetched

#### Scenario: Retry leaves a paused feed alone

- **WHEN** a run failed on a feed that is paused before the reader activates retry
- **THEN** the retry does not fetch that feed

#### Scenario: Resuming restores fetching

- **WHEN** the reader resumes a paused feed and its minimum interval has passed
- **THEN** the next check or refresh fetches it as any other feed
