## ADDED Requirements

### Requirement: A debug desktop build is identifiable on screen

A desktop build compiled with debug assertions SHALL mark the window it opens so
that a release install running beside it can be told apart without reading what
the two windows display. The marker SHALL use what the operating system already
renders for a window — its icon and its title — so that it is visible in the
title bar, in the taskbar button and its tooltip, and in the window switcher.

The marker SHALL be produced while the application is running, from the icon the
release build already ships: no second icon asset SHALL be added to the
repository or to a build's resources, and the executable's own icon SHALL remain
unchanged on disk. The recoloured icon SHALL keep the shipped icon's shapes and
shading, so both builds remain the same logo in different colours rather than two
different marks. The title marker SHALL be a suffix on the product's title, so a
release window's title is still exactly the product name.

Desktop builds without debug assertions SHALL NOT be marked: their icon and title
SHALL be what the build ships, so that a packaged application is indistinguishable
from the current one.

Mobile builds SHALL NOT be marked. Their window has no icon of its own, and a
debug and a release install of the same package cannot coexist on one device, so
the marker would identify nothing and could only add noise.

#### Scenario: Debug and release windows side by side

- **WHEN** a debug desktop build and a release install are both running, each
  showing its window
- **THEN** the debug window's icon differs from the release window's in colour,
  and its title carries the build marker, so either signal alone identifies which
  window belongs to which build

#### Scenario: A packaged build is unmarked

- **WHEN** the packaged release application starts
- **THEN** its window icon and title are exactly the ones the build ships, with no
  marker applied

#### Scenario: The marker preserves the logo

- **WHEN** the debug window's icon is compared with the icon the build ships
- **THEN** the achromatic parts of the logo are unchanged in both, the coloured
  parts differ in hue, and the shapes and their shading are preserved

#### Scenario: Only the running window is recoloured

- **WHEN** the debug build's executable is inspected after the window has been
  marked
- **THEN** the icon resource embedded in the executable is the one the build
  produced, unmodified

#### Scenario: A mobile build starts unmarked

- **WHEN** the Android build starts on a device
- **THEN** it launches and shows the reader as before, with no desktop marker
  attempted
