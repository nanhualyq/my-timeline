## REMOVED Requirements

### Requirement: A horizontal drag on an entry row acts on that row

**Reason**: The rightward half of this requirement is gone. Marking the rendered entries above a row read is a rare, position-dependent action, and it cost the reader their scroll position when committed by accident; it is now offered by the row's actions menu instead of by a drag that needs its own reveal panel and its own commit distance. What remains of the row gesture vocabulary is the reversible, in-place half.

**Migration**: The leftward drag still toggles the star, with the same recognition rules, the same commit distance, and the same tapped-or-dragged distinction. A rightward drag on a row now commits nothing at all. The batch action it used to commit is in the row's actions menu, on the layout a pointer can hover as well as on touch.

### Requirement: A drag in progress shows the action before it commits

**Reason**: With one direction left on the row, there is no longer a second action on the same axis to distinguish from the first, so the requirement's account of two thresholds and of a drag changing direction no longer describes anything.

**Migration**: A leftward drag still follows the finger, still reveals what a release would commit, and still distinguishes the state where it would commit from the state where it would not. A rightward drag reveals nothing because it commits nothing.

### Requirement: Row gestures leave the screen edges to the operating system

**Reason**: Its only scenario tested a rightward drag, which no longer exists in any form; the rule it states still applies, to the one row gesture that remains.

**Migration**: The gutter is unchanged — a drag beginning inside it is not claimed, so the system's own back gesture still works from any row.

### Requirement: A long press on an entry row offers the same row actions

**Reason**: The long press used to be described as the second route to the same two actions as the drags. The menu now offers the whole row action set — the star toggle, the batch mark, and the two feed actions — and it is the same menu the pointer layout opens, not a touch-only equivalent.

**Migration**: Long-pressing a row still opens a menu, still offers the star toggle and the batch mark, and dismissal still changes nothing. It additionally offers editing and deleting the entry's feed.

## ADDED Requirements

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

### Requirement: Row gestures stay clear of the system's edge gestures

A horizontal row gesture SHALL NOT be claimed when the touch begins within the gutter that the operating system reserves for its own edge gestures, so that the system back action continues to work from any row.

#### Scenario: A drag from the left edge is not a row action

- **WHEN** the reader begins a leftward drag inside the reserved edge gutter
- **THEN** the row does not toggle its star and the system's own gesture keeps the touch

### Requirement: A long press on an entry row opens the row's actions menu

On a touch layout, a long press on an entry row SHALL open the row's actions menu, so every action the row offers stays reachable without a horizontal drag and where an assistive technology consumes drags. Choosing an item SHALL commit it and close the menu; dismissing the menu SHALL change nothing.

#### Scenario: The menu is offered without gesturing

- **WHEN** the reader long-presses an entry row
- **THEN** the row's actions menu opens and the entry does not open

#### Scenario: Choosing from the menu commits the action

- **WHEN** the reader long-presses a row and chooses the star toggle
- **THEN** the entry's star state changes and the entry does not open

#### Scenario: Dismissing the menu changes nothing

- **WHEN** the menu is open and the reader dismisses it without choosing
- **THEN** the row's star and read state are unchanged and the entry list remains

#### Scenario: The menu is reachable where a drag is not

- **WHEN** an assistive technology consumes horizontal drags on the entry list
- **THEN** the row's actions remain reachable through the long-press menu

## MODIFIED Requirements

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
