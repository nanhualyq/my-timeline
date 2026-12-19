## MODIFIED Requirements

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
