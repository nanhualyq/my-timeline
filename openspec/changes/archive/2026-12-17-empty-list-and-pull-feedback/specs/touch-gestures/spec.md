## MODIFIED Requirements

### Requirement: A downward pull at the top of the list refreshes the current scope

On a touch layout, a downward drag that begins while the entry list is scrolled to its top SHALL become a pull: the list SHALL follow the finger with resistance up to a limit, and releasing past the commit threshold SHALL refresh the scope the list is currently showing — the selected feed, the selected folder, the starred entries' feeds, or every feed when the list is showing all entries. Releasing before the threshold SHALL return the list to rest and refresh nothing. The pull SHALL report itself through the same refresh panel as every other trigger, and SHALL carry an indicator of its own: while the finger is down, the gap the pull opens SHALL say what the gesture is doing and SHALL change to say that releasing would refresh once the travel has reached the commit distance; after a release that refreshes, the list SHALL stay where the gesture left it, showing that the refresh is running, until that refresh settles. Where the gesture starts no run at all — nothing is due, or the library holds no feeds — the indicator SHALL still be shown for a short bounded time and SHALL then disappear. The indicator SHALL NOT be visible while the list is at rest, and it SHALL NOT replace the panel's report of the run.

#### Scenario: Pulling the list refreshes what it shows

- **WHEN** the reader pulls down at the top of a list showing one feed's entries
- **THEN** that feed is fetched and the panel reports the run

#### Scenario: Pulling the all-entries list refreshes every feed

- **WHEN** the reader pulls down at the top of the list showing all entries
- **THEN** every feed is fetched and the panel reports the run

#### Scenario: A short pull refreshes nothing

- **WHEN** the reader drags the list down without passing the commit threshold
- **THEN** the list returns to its resting position, no feed is fetched, and the indicator disappears with it

#### Scenario: A pull does not restart a run in flight

- **WHEN** the reader pulls while a run is already fetching the same feeds
- **THEN** no second run starts and the in-flight run's summary covers those feeds once

#### Scenario: The pull says what it is doing while the finger is down

- **WHEN** the reader drags the list down at its top, short of the commit threshold
- **THEN** the gap the pull opens follows the finger and says that pulling refreshes

#### Scenario: The pull says when releasing would refresh

- **WHEN** the reader's downward travel reaches the commit threshold
- **THEN** the gap says that releasing refreshes, before the finger leaves the screen

#### Scenario: The refresh the pull asked for stays on screen

- **WHEN** the reader releases past the commit threshold and a run starts
- **THEN** the list stays open below its resting position showing that the refresh is running until that run settles, while the panel still reports the run as it does for every other trigger

#### Scenario: A pull that finds nothing to fetch still answers

- **WHEN** the reader releases past the commit threshold while no feed is due or the library holds no feeds
- **THEN** no run starts, the indicator is shown briefly and then disappears, and the list returns to rest

#### Scenario: Nothing of the indicator shows through the rows

- **WHEN** the entry list is at rest
- **THEN** no part of the pull's indicator is visible anywhere in the list
