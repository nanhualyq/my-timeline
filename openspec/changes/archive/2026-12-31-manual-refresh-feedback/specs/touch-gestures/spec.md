## MODIFIED Requirements

### Requirement: A downward pull at the top of the list refreshes the current scope

On a touch layout, a downward drag that begins while the entry list is scrolled to its top SHALL become a pull: the list SHALL follow the finger with resistance up to a limit, and releasing past the commit threshold SHALL refresh the scope the list is currently showing — the selected feed, the selected folder, the starred entries' feeds, or every feed when the list is showing all entries. Releasing before the threshold SHALL return the list to rest and refresh nothing. The pull SHALL carry an indicator of its own: while the finger is down, the gap the pull opens SHALL say what the gesture is doing and SHALL change to say that releasing would refresh once the travel has reached the commit distance. After a release that starts or joins a run, the list SHALL stay open below its resting position showing "Refreshing…" until that whole run settles, and SHALL then return to rest; the completion notice described in `feed-refresh` then reports what the run added. Where the gesture starts no run at all — nothing is due, or the library holds no feeds — the indicator SHALL be shown for a short bounded time and SHALL then disappear, while the transient completion notice reports that nothing was added. The indicator SHALL NOT be visible while the list is at rest.

#### Scenario: Pulling the list refreshes what it shows

- **WHEN** the reader pulls down at the top of a list showing one feed's entries
- **THEN** that feed is fetched by the same shared run as any other refresh trigger

#### Scenario: Pulling the all-entries list refreshes every feed

- **WHEN** the reader pulls down at the top of the list showing all entries
- **THEN** every eligible feed is fetched

#### Scenario: A short pull refreshes nothing

- **WHEN** the reader drags the list down without passing the commit threshold
- **THEN** the list returns to its resting position, no feed is fetched, and the indicator disappears with it

#### Scenario: A pull does not restart a run in flight

- **WHEN** the reader pulls while a run is already fetching the same feeds
- **THEN** no second run starts and each feed is fetched once

#### Scenario: The pull says what it is doing while the finger is down

- **WHEN** the reader drags the list down at its top, short of the commit threshold
- **THEN** the gap the pull opens follows the finger and says that pulling refreshes

#### Scenario: The pull says when releasing would refresh

- **WHEN** the reader's downward travel reaches the commit threshold
- **THEN** the gap says that releasing refreshes, before the finger leaves the screen

#### Scenario: The refresh the pull asked for stays on screen

- **WHEN** the reader releases past the commit threshold and a run starts over many feeds
- **THEN** the list stays open below its resting position showing "Refreshing…" until the whole run settles, and then returns to rest

#### Scenario: A pull at the top shows what arrived

- **WHEN** the reader pulls down at the top of the list and a feed answers with new entries while the run is still in flight
- **THEN** the new entries merge into the top of the list as any refresh arrival does

#### Scenario: A pull that finds nothing to fetch still answers

- **WHEN** the reader releases past the commit threshold while no feed is due or the library holds no feeds
- **THEN** no run starts, the indicator is shown briefly and then disappears, the list returns to rest, and a "No new entries" completion notice appears and withdraws on its own

#### Scenario: A pull reports what its run added

- **WHEN** the reader pulls down past the commit threshold and the run it starts settles having added entries
- **THEN** the indicator clears to rest and the completion notice reports the entries the run added

#### Scenario: Nothing of the indicator shows through the rows

- **WHEN** the entry list is at rest
- **THEN** no part of the pull's indicator is visible anywhere in the list
