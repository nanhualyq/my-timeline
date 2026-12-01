## ADDED Requirements

### Requirement: A source publishes the URLs a reader can subscribe to

Each source SHALL make the subscription URLs it accepts available for suggestion, derived from the same name and paths it resolves, so a build's offered URLs cannot disagree with the URLs its resolver accepts. A source whose path space is open-ended SHALL be offered in a form it accepts without a further value; it SHALL NOT be offered as a template containing a placeholder. Every offered URL SHALL resolve to the source that offers it, in its canonical form.

#### Scenario: Every offered URL is one this build accepts

- **WHEN** the offered URLs are resolved one by one
- **THEN** each resolves to the source that offered it, and its canonical form is the offered URL itself

#### Scenario: An open-ended path is offered without its value

- **WHEN** a source accepts a value after a path, such as a minimum rating
- **THEN** the offered URL for that path carries the path alone, with no placeholder text, and subscribing to it is accepted

#### Scenario: The offers name the sources of this build

- **WHEN** the offered URLs are read for the source names they carry
- **THEN** each name is one this build provides, and no source this build provides is missing from the offers
