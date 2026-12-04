## ADDED Requirements

### Requirement: FitGirl's feed is provided as a built-in source

The system SHALL provide the source `fitgirl` with the path `feed`, collecting
`https://fitgirl-repacks.site/feed/` and carrying the items the feed holds when
it is collected. Each entry SHALL carry its title, its article link, the
publication time the publisher states, and the publisher's own GUID as its
identity, so that the same post collected again remains the same stored entry.

The stored body SHALL be the feed's content for the entry, with the Screenshots
section relocated: that section is the heading whose text begins with
`Screenshots` together with the content following it up to the next heading of
the same or higher level, and it SHALL be placed directly after the body's
opening section — the first heading and the content up to the next heading of
the same or higher level — so that it precedes the download-mirror lists. A body
carrying no such heading SHALL be stored unchanged. The relocation SHALL NOT
change the entry's excerpt or cover: the excerpt still opens with the opening
section's text and the cover is still the first image the content leads with.

A collection that cannot read the feed SHALL fail with a message naming what
came back, including the response's status when the publisher sent one, and
SHALL NOT be recorded as a collection that found nothing. A collection that
reads the feed and finds it carrying no items SHALL be a successful collection
carrying no entries.

#### Scenario: Adding the feed

- **WHEN** the reader submits `timeline://fitgirl/feed` and the publisher
  answers with items
- **THEN** a subscription appears in the sidebar holding those items, each
  linking to its article on fitgirl-repacks.site, and no error is reported

#### Scenario: The Screenshots section sits above the download mirrors

- **WHEN** the reader opens a collected post whose body carries a `Screenshots`
  heading after its download-mirror lists
- **THEN** the stored body presents that section directly after the post's
  opening section and before the download-mirror lists, so the screenshots are
  visible without scrolling past the mirrors

#### Scenario: The relocation leaves the row's snippet and thumbnail alone

- **WHEN** the entry list shows a collected post whose Screenshots section was
  relocated
- **THEN** the row's excerpt still opens with the post's introduction and its
  cover is still the featured image the content leads with, not a screenshot

#### Scenario: A body with no Screenshots section is stored unchanged

- **WHEN** the feed carries an item whose body has no `Screenshots` heading, such
  as the site's digest or upcoming-list posts
- **THEN** its stored body is the feed's content in the order the feed published
  it

#### Scenario: Collecting again adds nothing

- **WHEN** the same post is collected at two different times
- **THEN** the post occupies one row, and the read or star state recorded for it
  survives the second collection

#### Scenario: A feed that cannot be read fails visibly

- **WHEN** the publisher answers with a refusal carrying a response status, or
  with something that is not a feed
- **THEN** the collection fails, the message names what came back and the status
  when there was one, and the subscription is not reported as having collected
  nothing

#### Scenario: The source is named among those this build provides

- **WHEN** the reader submits a URL naming a source or path this build does not
  provide
- **THEN** the error names `fitgirl` and its `feed` path among the sources this
  build provides
