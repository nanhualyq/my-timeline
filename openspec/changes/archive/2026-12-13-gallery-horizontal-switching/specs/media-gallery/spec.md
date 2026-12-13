## REMOVED Requirements

### Requirement: A vertical drag switches items

**Reason**: The reader wants the gallery's switching on the horizontal axis — left and right, matching the reading pane's entry swipe — instead of the vertical up/down vocabulary this requirement specified.
**Migration**: Replaced by "A horizontal drag switches items", which keeps the direction lock, the commit distance, and the bounce at the ends, on the horizontal axis.

## ADDED Requirements

### Requirement: A horizontal drag switches items

On a touch layout, dragging leftward in the gallery SHALL show the next item
and dragging rightward SHALL show the previous one — the same direction
vocabulary the reading pane's entry swipe uses. The drag SHALL be claimed only
after locking to the horizontal direction, so a predominantly vertical drag
SHALL switch nothing. At the first or last item a further drag SHALL leave the
item where it is and return it to its resting position on release.

#### Scenario: Dragging left shows the next item

- **WHEN** the reader drags leftward on the first of several items and passes the commit distance
- **THEN** the second item is shown and the count advances

#### Scenario: The ends bounce

- **WHEN** the reader drags rightward on the first item and releases
- **THEN** no item change happens and the item returns to its resting position

#### Scenario: A vertical drag switches nothing

- **WHEN** the reader drags up or down in the gallery and releases
- **THEN** the item shown and the count are unchanged

## MODIFIED Requirements

### Requirement: A hardware keyboard drives the gallery

Where the application can receive hardware keyboard input, the arrow keys
SHALL switch the gallery's items — right for the next, left for the previous —
and SHALL do nothing at the ends, where no item lies. The up and down arrow
keys SHALL NOT switch items.

#### Scenario: Arrow keys switch items

- **WHEN** the gallery is open with several items and the reader presses the right arrow
- **THEN** the next item is shown and the count advances

#### Scenario: The arrow keys do nothing at the ends

- **WHEN** the gallery is open on its first item and the reader presses the left arrow
- **THEN** the item shown and the count are unchanged

#### Scenario: The up and down arrows do nothing

- **WHEN** the gallery is open and the reader presses the up or down arrow
- **THEN** the item shown and the count are unchanged
