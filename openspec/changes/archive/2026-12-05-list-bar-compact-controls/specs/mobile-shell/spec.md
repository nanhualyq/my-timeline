## ADDED Requirements

### Requirement: The entry list's control row holds one line

The entry list's controls SHALL occupy a single line: as the header at the top of
the list on a wide layout, and as the bar at the foot of the list on a narrow one.
They SHALL fit at the narrowest width each layout supports — 320 CSS pixels of
viewport width on a narrow layout, and the entry list column of a window at the
desktop shell's minimum width — without wrapping onto a second line and without
any control's own label wrapping inside it. The row SHALL carry the control that
opens the drawer on a narrow layout, the unread filter, the Starred toggle, and
sync; the batch mark action where the current list offers one; and the refresh
control on the layout that offers it. Every control in the row SHALL keep the
touch-target minimum wherever that minimum applies.

#### Scenario: A narrow viewport at 320 pixels

- **WHEN** the application runs at 320 CSS pixels of viewport width on a touch layout
- **THEN** the entry list's bottom bar shows every control it offers on one line, and the bar is one row of touch-sized controls plus its padding

#### Scenario: The entry list column in the smallest window

- **WHEN** the application runs in a window at the desktop shell's minimum width
- **THEN** the entry list's header shows its controls on one line, with no control's label wrapped inside it

#### Scenario: Compaction does not shrink the targets

- **WHEN** a touch layout renders the compacted control row on either layout
- **THEN** each control in it presents a target of at least 44 by 44 CSS pixels

#### Scenario: A list with no batch action still fits

- **WHEN** the Starred view is shown, where no batch mark action is offered
- **THEN** the remaining controls still hold one line and nothing reflows when the view changes
