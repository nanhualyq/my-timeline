## ADDED Requirements

### Requirement: Settings dialog hosts the X credentials control

The Settings dialog SHALL contain a section in which the reader stores the cookie
that the X source collects with, showing whether a cookie is stored and letting
the reader replace or clear it. Editing it SHALL persist immediately, SHALL be
reported inside the dialog, and SHALL take effect at the next collection without
a restart.

The cookie SHALL be kept in this library's own storage and SHALL NOT be written
into the sync document, so that a document exported or exchanged with another
installation carries no cookie.

#### Scenario: No cookie is stored yet

- **WHEN** the reader opens the Settings dialog on a library that has stored no
  cookie
- **THEN** the section reports that none is stored, and the dialog says where
  the X source reads it from

#### Scenario: The cookie is stored and survives a restart

- **WHEN** the reader pastes a cookie into the section and restarts the
  application
- **THEN** the section still shows the stored cookie and the X source collects
  with it

#### Scenario: The stored cookie is cleared

- **WHEN** the reader clears the cookie in the section
- **THEN** the dialog reports that none is stored, and the next X collection
  fails for want of one rather than using the cleared value

#### Scenario: The cookie is not part of the synced state

- **WHEN** the reader exports a sync document from a library that has stored a
  cookie
- **THEN** the document carries no cookie, and importing it into another
  installation does not give that installation the ability to collect X
