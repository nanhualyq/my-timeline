## MODIFIED Requirements

### Requirement: A drag in progress shows the action before it commits

While a horizontal drag on a row is in progress, the row SHALL follow the drag and SHALL reveal the action the drag would commit, including the number of entries a rightward drag would mark read. The revealed action SHALL update when the drag changes direction, and SHALL disappear if the drag is cancelled. Because the two directions commit at different efforts, the revealed action SHALL also distinguish the state in which releasing would commit from the state in which it would not.

#### Scenario: The drag reveals its action

- **WHEN** the reader drags a row halfway to the commit threshold
- **THEN** the action that releasing would commit is visible before the release

#### Scenario: The revealed count matches the effect

- **WHEN** a rightward drag reveals that it would mark 3 entries read and the reader releases past the threshold
- **THEN** exactly 3 entries become read

#### Scenario: Changing direction changes the revealed action

- **WHEN** the reader drags left past the threshold and then continues the same touch rightward
- **THEN** the revealed action becomes the one the rightward drag commits, and the leftward action is not committed

#### Scenario: Reversing the drag does not commit the abandoned action

- **WHEN** the reader drags left past the threshold into the rightward direction and then releases
- **THEN** the entry's star state is unchanged by the abandoned leftward drag

#### Scenario: The revealed action says whether it is ready

- **WHEN** the reader drags a row rightward past the distance that would star it but not past the distance that would mark the entries above read
- **THEN** the revealed action shows that releasing commits nothing, and shows the ready state only once the release would commit

## ADDED Requirements

### Requirement: A gesture commits at an effort that matches what it costs

The distance a gesture must travel to commit SHALL follow what the action does rather than the surface it happens on. Actions that are reversible in place — switching to a neighbouring entry, starring or unstarring a row — SHALL commit on a short drag measured at a finger's scale, so that a wider screen does not demand a longer gesture. The action that reorders the list by marking the rendered entries above a row read SHALL keep a longer, deliberate drag, because an accidental commit costs the reader their place in the list. Shortening a reversible action's distance SHALL NOT change how a gesture is recognised at all: the distance a gesture must travel to be claimed as horizontal, the ratio between horizontal and vertical travel at which that is decided, and the area left to the operating system's edge gestures SHALL remain as they are.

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
