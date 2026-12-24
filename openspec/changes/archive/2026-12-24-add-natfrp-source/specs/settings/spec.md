## ADDED Requirements

### Requirement: Settings dialog hosts the SakuraFrp credentials control

The Settings dialog SHALL contain a section in which the reader stores the access
key (访问密钥) that the natfrp source collects with, showing whether a key is
stored and letting the reader replace or clear it. Editing it SHALL persist
immediately, SHALL be reported inside the dialog, and SHALL take effect at the
next collection without a restart.

The key SHALL be kept in this library's own storage and SHALL NOT be written into
the sync document, so that a document exported or exchanged with another
installation carries no key.

#### Scenario: No key is stored yet

- **WHEN** the reader opens the Settings dialog on a library that has stored no
  SakuraFrp key and switches to the tab hosting the sources sections
- **THEN** the SakuraFrp section reports that none is stored, and the dialog says
  where the natfrp source reads it from

#### Scenario: The key is stored and survives a restart

- **WHEN** the reader enters an access key in the section and restarts the
  application
- **THEN** the section still shows a key as stored and the natfrp source collects
  with it

#### Scenario: The stored key is cleared

- **WHEN** the reader clears the access key in the section
- **THEN** the dialog reports that none is stored, and the next natfrp collection
  fails for want of one rather than using the cleared value

#### Scenario: The key is not part of the synced state

- **WHEN** the reader exports a sync document from a library that has stored a
  SakuraFrp key
- **THEN** the document carries no key, and importing it into another
  installation does not give that installation the ability to collect natfrp
