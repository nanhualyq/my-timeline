# touch-gestures Specification

## Purpose

Defines the horizontal drag vocabulary of the touch layout — what a leftward drag on an entry row and a swipe in the reading pane do — together with the mechanics that keep those drags from colliding with vertical scrolling, tapping, the operating system's edge gestures, and assistive technology.

## Requirements

### Requirement: A leftward drag on an entry row toggles its star

On a touch layout, dragging an entry row leftward SHALL claim the drag and toggle that row's star. Releasing before the drag passes the commit threshold SHALL commit nothing, and the row SHALL return to its resting position. A rightward drag SHALL commit nothing and SHALL NOT move the row, because the row has no action in that direction. The same drag beginning where a pointer can hover SHALL NOT act on the row.

#### Scenario: Starring by dragging left

- **WHEN** the reader drags an unstarred row to the left past the commit threshold and releases
- **THEN** the entry becomes starred, the row shows itself as starred, and the entry does not open

#### Scenario: Unstarring by dragging left again

- **WHEN** the reader drags an already-starred row to the left past the commit threshold and releases
- **THEN** the entry is no longer starred

#### Scenario: A rightward drag commits nothing

- **WHEN** the reader drags a row to the right and releases, however far the finger travelled
- **THEN** no entry's read state changes, the entry's star is unchanged, and the row does not leave its resting position

#### Scenario: A short drag commits nothing

- **WHEN** the reader drags a row leftward without passing the commit threshold and releases
- **THEN** no action is taken and the row returns to its resting position

#### Scenario: A pointer layout keeps its controls

- **WHEN** a row is displayed where a pointer can hover
- **THEN** no horizontal drag acts on the row, and the row's actions remain available through its controls and its actions menu


### Requirement: A leftward drag shows what a release would commit

While a leftward drag on a row is in progress, the row SHALL follow the drag and SHALL reveal the action the release would commit. The revealed action SHALL distinguish the state in which releasing would commit from the state in which it would restore the row, and SHALL disappear if the drag is cancelled. A rightward drag SHALL reveal nothing.

#### Scenario: The drag reveals its action

- **WHEN** the reader drags a row halfway to the commit threshold
- **THEN** the action that releasing would commit is visible before the release

#### Scenario: The revealed action says whether it is ready

- **WHEN** the reader drags a row leftward short of the distance that would commit it
- **THEN** the revealed action shows that releasing commits nothing, and shows the ready state only once the release would commit

#### Scenario: A short drag indicates and then withdraws

- **WHEN** the reader drags a row leftward far enough to reveal the action and releases before the commit distance
- **THEN** the revealed action disappears and no entry changes

#### Scenario: A rightward drag reveals nothing

- **WHEN** the reader drags a row rightward and holds the finger down
- **THEN** no action is revealed on that row


### Requirement: A gesture commits at an effort that matches what it costs

The distance a gesture must travel to commit SHALL follow what the action does rather than the surface it happens on. Actions that are reversible in place — switching to a neighbouring entry, starring or unstarring a row — SHALL commit on a short drag measured at a finger's scale, so that a wider screen does not demand a longer gesture. Shortening a reversible action's distance SHALL NOT change how a gesture is recognised at all: the distance a gesture must travel to be claimed as horizontal, the ratio between horizontal and vertical travel at which that is decided, and the area left to the operating system's edge gestures SHALL remain as they are.

#### Scenario: A short drag switches the entry

- **WHEN** the reader drags the reading pane sideways by a short distance and releases
- **THEN** the neighbouring entry is shown

#### Scenario: A short drag stars a row

- **WHEN** the reader drags a row leftward by a short distance and releases
- **THEN** the entry's star state changes

#### Scenario: The same short drag does not mark the entries above

- **WHEN** the reader drags a row rightward by the same short distance and releases
- **THEN** no entry's read state changes and the row returns to its resting position

#### Scenario: A short sideway movement still scrolls

- **WHEN** the reader scrolls the list with a movement that is mostly vertical
- **THEN** the list scrolls and no gesture commits, as before


### Requirement: A gesture claims the drag only after locking its direction

A horizontal gesture on a row SHALL take over the drag only once the movement has locked its direction as horizontal; until then the movement SHALL remain available to the list for vertical scrolling, except at the top of the entry list, where a downward movement past the movement slop belongs to the pull that refreshes the current scope. A touch that moves less than the gesture's movement slop SHALL be treated as a tap and SHALL open the entry as a tap does.

#### Scenario: Scrolling a row still scrolls

- **WHEN** the reader drags a row vertically while the list is scrolled away from its top
- **THEN** the list scrolls and no row action is committed

#### Scenario: A slightly diagonal downward drag scrolls

- **WHEN** the reader drags a row downwards with a small horizontal component while the list is scrolled away from its top
- **THEN** the list scrolls and the row action is not committed

#### Scenario: A tap still opens the entry

- **WHEN** the reader touches a row and releases it without moving beyond the movement slop
- **THEN** the entry opens exactly as a tap opens it

#### Scenario: A downward movement at the top is not scrolling

- **WHEN** the reader drags downwards past the movement slop while the list is at its top
- **THEN** the movement becomes a pull and starts no row action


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


### Requirement: The pull is claimed only where it is a pull

The pull SHALL be recognized only for a downward movement that begins with the entry list already at its top, and SHALL NOT be claimed for a movement that begins while the list is scrolled, inside the reading pane, or during a stationary hold that the row menu owns. A movement the pull does not claim SHALL stay available to the browser for scrolling and to the row gestures.

#### Scenario: A downward drag mid-list scrolls

- **WHEN** the reader drags downwards while the list is scrolled away from its top
- **THEN** the list scrolls and no refresh is triggered

#### Scenario: The reading pane never pulls to refresh

- **WHEN** the reader drags downwards inside an article
- **THEN** the article scrolls and no refresh is triggered

#### Scenario: A hold is still the row menu

- **WHEN** the reader presses a row at the top of the list and holds without moving
- **THEN** the row menu opens and no refresh is triggered

#### Scenario: A horizontal drag at the top is still a row action

- **WHEN** the reader drags a row at the top of the list horizontally
- **THEN** the row action commits and no refresh is triggered


### Requirement: Refresh stays reachable without the pull

Because the one-pane layout no longer shows a refresh button, the refresh actions SHALL remain reachable from the sidebar's feed and folder menus, and the scheduled refresh SHALL keep the library current on its own, so the pull is never the only way to fetch.

#### Scenario: Refreshing a feed without the pull

- **WHEN** a reader who does not know about the pull opens a feed's menu in the sidebar
- **THEN** a refresh action is offered there and running it fetches the feed


### Requirement: Row gestures stay clear of the system's edge gestures

A horizontal row gesture SHALL NOT be claimed when the touch begins within the gutter that the operating system reserves for its own edge gestures, so that the system back action continues to work from any row.

#### Scenario: A drag from the left edge is not a row action

- **WHEN** the reader begins a leftward drag inside the reserved edge gutter
- **THEN** the row does not toggle its star and the system's own gesture keeps the touch


### Requirement: A long press on an entry row opens the row's actions menu

On a touch layout, a long press on an entry row SHALL open the row's actions menu, so every action the row offers stays reachable without a horizontal drag and where an assistive technology consumes drags. The gesture SHALL work from every part of the row the reader can touch, including the row's cover thumbnail: the browser's own handling of an image — its context menu, its drag, or any cancellation of the touch stream it causes — SHALL NOT preempt the row's long press, and no native menu SHALL be offered where the row's own menu is the answer. Choosing an item SHALL commit it and close the menu; dismissing the menu SHALL change nothing.

#### Scenario: The menu is offered without gesturing

- **WHEN** the reader long-presses an entry row
- **THEN** the row's actions menu opens and the entry does not open

#### Scenario: A long press over the row's cover opens the menu

- **WHEN** the reader long-presses a row that has a cover thumbnail, with the finger landing on the cover image itself
- **THEN** the row's actions menu opens, the entry does not open, and no browser-native image menu or drag is offered

#### Scenario: A press on the cover still cancels as a press would

- **WHEN** the reader touches a row's cover and moves beyond the gesture's movement slop before the long press elapses
- **THEN** no menu opens and the movement belongs to scrolling or to the row's drag, exactly as it does over the rest of the row

#### Scenario: Choosing from the menu commits the action

- **WHEN** the reader long-presses a row and chooses the star toggle
- **THEN** the entry's star state changes and the entry does not open

#### Scenario: Dismissing the menu changes nothing

- **WHEN** the menu is open and the reader dismisses it without choosing
- **THEN** the row's star and read state are unchanged and the entry list remains

#### Scenario: The menu is reachable where a drag is not

- **WHEN** an assistive technology consumes horizontal drags on the entry list
- **THEN** the row's actions remain reachable through the long-press menu


### Requirement: Horizontal swipes in the reading pane switch entries

On a touch layout, the reading pane SHALL switch to the next entry on a leftward swipe and to the previous entry on a rightward swipe, using the same movement the pointer layout's next and previous commands use, including marking the entry it opens as read and continuing into the next batch of entries when the swipe walks past the loaded rows. A swipe at either end of the available entries SHALL leave the open entry unchanged.

#### Scenario: Swiping to the next entry

- **WHEN** the reader swipes left in the reading pane
- **THEN** the next entry's article is shown and that entry is marked read

#### Scenario: Swiping to the previous entry

- **WHEN** the reader swipes right in the reading pane
- **THEN** the previous entry's article is shown and that entry is marked read

#### Scenario: Swiping past the loaded rows continues the list

- **WHEN** the reader swipes to the next entry at the last loaded row while more entries match the current list
- **THEN** the next batch is loaded and the following entry is shown

#### Scenario: Swiping at the end keeps the open entry

- **WHEN** the reader swipes to the next entry while the open entry is the last one available
- **THEN** the open entry stays open and no error is reported


### Requirement: A swipe in the reading pane shows its direction before it commits

On a touch layout, a horizontal swipe in the reading pane SHALL indicate the direction it is travelling while the drag is in progress, SHALL show whether releasing would switch entries, and SHALL stop indicating once the drag is released or abandoned. The indication SHALL NOT be the only way to reach the neighbouring entries, and SHALL NOT appear for a direction in which no entry exists.

#### Scenario: The swipe shows where it is going

- **WHEN** the reader begins a leftward swipe in the reading pane and holds the finger down
- **THEN** the pane indicates that releasing would move to the next entry

#### Scenario: The swipe shows when releasing would commit

- **WHEN** the reader drags past the distance that switches entries
- **THEN** the indication shows that releasing commits

#### Scenario: A short swipe indicates and then withdraws

- **WHEN** the reader drags a short distance and releases before the commit distance
- **THEN** the indication disappears and the open entry is unchanged

#### Scenario: No indication at the end of the list

- **WHEN** the reader swipes toward a direction in which no entry exists
- **THEN** no direction is indicated and the open entry stays open

#### Scenario: A vertical drag shows no direction

- **WHEN** the reader scrolls the article vertically
- **THEN** no switching direction is indicated and the open entry does not change


### Requirement: A swipe in the reading pane leaves article content usable

The reading pane's entry swipe SHALL NOT claim vertical movement, so the article still scrolls, and SHALL preserve the ability to select text in the article.

#### Scenario: Vertical drag scrolls the article

- **WHEN** the reader drags vertically inside an article
- **THEN** the article scrolls and the open entry does not change

#### Scenario: Text stays selectable

- **WHEN** the reader long-presses inside an article to select text
- **THEN** text selection starts and the open entry does not change


### Requirement: The swipe vocabulary is taught where it cannot be discovered

The application SHALL make the row gestures discoverable on a touch layout through the long-press menu, and the reading pane's entry swipe SHALL be discoverable without requiring a drag first.

#### Scenario: The row's actions are discoverable without gesturing

- **WHEN** a reader who never drags a row long-presses it
- **THEN** the row's actions are offered

#### Scenario: The reading screen indicates it can be swiped

- **WHEN** the reading screen is shown on a touch layout
- **THEN** its neighbouring entries are indicated in the screen's own controls, so the swipe is not the only way to learn that switching exists
