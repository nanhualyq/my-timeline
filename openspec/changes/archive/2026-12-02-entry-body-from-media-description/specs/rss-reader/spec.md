## MODIFIED Requirements

### Requirement: Stored entries carry a plain-text excerpt and a cover image URL

For each entry it stores, the system SHALL persist a short plain-text excerpt and, when one can be derived, a cover image URL. An entry's stored body SHALL be the feed's own content for that entry, and SHALL be the feed's own summary when the feed gives no content. When the feed gives neither content nor summary, the stored body SHALL be the entry's Media RSS description, sanitised on the same terms as any other body; an entry with a body or a summary MUST ignore its media description. The excerpt SHALL be derived from the feed's own summary when the feed provides one, and otherwise from the entry's stored body; excerpts MUST be plain text with markup removed and consecutive whitespace collapsed, and SHALL be truncated to a bounded length at a word boundary. A cover image URL SHALL be derived from the entry's media or image attachments, or from the first image in its content, and SHALL be an absolute URL resolved against the entry's link or the feed's site address. The system SHALL NOT download or store image bytes.

#### Scenario: Feed supplies a summary

- **WHEN** a fetched entry carries a summary and full content
- **THEN** its stored excerpt is derived from the summary, not from the content

#### Scenario: Feed supplies only content

- **WHEN** a fetched entry carries content but no summary
- **THEN** its stored excerpt is derived from the beginning of that content with markup removed

#### Scenario: Feed supplies neither content nor summary

- **WHEN** a fetched entry carries a media description and neither content nor summary
- **THEN** its stored body and excerpt are derived from that description rather than being empty

#### Scenario: A media description does not displace a summary

- **WHEN** a fetched entry carries both a summary and a media description
- **THEN** its stored body and excerpt are derived from the summary, and the description is not stored as the body

#### Scenario: Nothing to show

- **WHEN** a fetched entry carries no content, no summary, and no media description
- **THEN** the entry is still stored, with the title as the only visible text

#### Scenario: Cover from a media attachment

- **WHEN** a fetched entry carries a media thumbnail or an image enclosure
- **THEN** its stored cover image URL is that image's URL

#### Scenario: Cover from content markup

- **WHEN** a fetched entry carries no media attachment but its content contains an image
- **THEN** its stored cover image URL is the first such image, resolved to an absolute URL

#### Scenario: Relative image reference

- **WHEN** a cover image reference is relative rather than absolute
- **THEN** it is stored as an absolute URL resolved against the entry's link or the feed's site address

#### Scenario: No derivable cover

- **WHEN** a fetched entry carries no image material at all
- **THEN** the entry is stored successfully with no cover image URL
