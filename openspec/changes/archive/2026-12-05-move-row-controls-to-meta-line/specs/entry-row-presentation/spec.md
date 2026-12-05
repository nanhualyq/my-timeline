## ADDED Requirements

### Requirement: A pointer layout's row controls sit at the trailing end of the meta line

Where a pointer can hover, a row SHALL draw its star control and its
actions-menu trigger inside the row's meta line, pinned to the row's trailing
edge with the star control first and the menu trigger after it, and SHALL NOT
draw them beside the title or the excerpt. The title and the excerpt SHALL
therefore extend to the row's trailing edge on a pointer layout exactly as they
do on a touch layout, yielding no width to those two controls. On the meta line
the feed label is what yields width to them: it SHALL ellipsize rather than
push the time label or either control off the row, and the time label and both
controls SHALL remain fully visible at every list width the layout offers. The
controls' appearance, their reveal rules, and their reachable states SHALL be
unchanged from the row-actions requirement: the menu trigger is still revealed
by the pointer being over the row, by the entry cursor, and by keyboard focus.

#### Scenario: A long title gets the whole row

- **WHEN** an entry whose title fills two lines is listed where a pointer can hover
- **THEN** the title and the excerpt extend to the row's trailing edge, and the star control and the actions-menu trigger appear in the meta line below them, at that edge

#### Scenario: A long feed name on a narrow list

- **WHEN** a row where a pointer can hover shows a feed display name too long for the remaining space
- **THEN** the feed label ends in an ellipsis while the time label, the star control, and the actions-menu trigger all stay fully visible in the meta line

#### Scenario: The single-feed view's meta line

- **WHEN** the list is scoped to one feed, so the feed label is omitted
- **THEN** the meta line shows the time label and the two controls with no empty label slot, the controls still at the row's trailing edge

#### Scenario: A touch row's meta line is unchanged

- **WHEN** a row is listed where no pointer can hover
- **THEN** its meta line carries only the feed label, the time label, and the starred marker, with no star control or actions control in it
