## MODIFIED Requirements

### Requirement: FitGirl's feed is provided as a built-in source

The system SHALL provide the source `fitgirl` with the path `feed`, collecting
`https://fitgirl-repacks.site/feed/` and carrying the items the feed holds when
it is collected, except for the items this source skips: the items the
publisher files under the WordPress category `Updates Digest`, and the items
whose title ends with `Repack Updated` — the publisher's repack-update
notices, which announce a game post already carried. For either kind no entry
SHALL be stored, the item SHALL be counted by no list, and skipping it SHALL
NOT be reported as a failure or as a collection that found nothing. The title
rule SHALL decide on the title's ending alone: a title containing `Updated`
earlier, or `Repack Updated` as part of a longer title, SHALL be collected as
any other title, and no item SHALL be skipped for its category beyond the
`Updates Digest` rule. Each entry SHALL carry its title, its article link, the
publication time the publisher states, and the publisher's own GUID as its
identity, so that the same post collected again remains the same stored entry.
Items of any other kind SHALL be collected exactly as they are today, the
site's `Upcoming Repacks` post — `Uncategorized`, like the notices — among
them.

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
reads the feed and finds it carrying no items, or carrying only items of the
two skipped kinds, SHALL be a successful collection carrying no entries.

#### Scenario: Adding the feed

- **WHEN** the reader submits `timeline://fitgirl/feed` and the publisher
  answers with items
- **THEN** a subscription appears in the sidebar holding those items, each
  linking to its article on fitgirl-repacks.site, and no error is reported

#### Scenario: A digest post is not stored

- **WHEN** the feed carries an item the publisher files under the category
  `Updates Digest`, such as `Updates Digest for December 10, 2026`
- **THEN** no entry is stored for it, it is counted by no list, no failure or
  skip message is reported, and the feed's other items are stored as they
  would be otherwise

#### Scenario: A repack-update notice is not stored

- **WHEN** the feed carries an item whose title ends with `Repack Updated`,
  such as `Wartales Repack Updated`
- **THEN** no entry is stored for it, it is counted by no list, no failure or
  skip message is reported, and the feed's other items are stored as they
  would be otherwise

#### Scenario: The title's ending decides, not the words it contains

- **WHEN** the feed carries a game post whose title contains `Updated` but does
  not end with `Repack Updated`, such as
  `Wartales: The Mercenaries Edition – Updated v1.0.49836 + 10 DLCs/Bonuses`
- **THEN** it is stored as an entry with its title, link and publisher GUID as
  identity

#### Scenario: Posts of other categories are collected as today

- **WHEN** the feed carries the site's `Upcoming Repacks` post, filed under
  `Uncategorized` — the category the notices are filed under too — alongside
  game posts filed under their genre categories
- **THEN** each of them is stored as an entry with its title, link and
  publisher GUID as identity, and none of them is dropped for being a list
  rather than a game post

#### Scenario: A feed of only digest posts is an empty collection, not a failure

- **WHEN** every item the feed carries is filed under the `Updates Digest`
  category
- **THEN** the collection succeeds carrying no entries, and the refresh
  reports it the same way it reports a collection that carried no items rather
  than as a failure

#### Scenario: A feed of only repack-update notices is an empty collection, not a failure

- **WHEN** every item the feed carries is titled to end with `Repack Updated`
- **THEN** the collection succeeds carrying no entries, and the refresh
  reports it the same way it reports a collection that carried no items rather
  than as a failure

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

- **WHEN** the feed carries an item whose body has no `Screenshots` heading,
  such as the site's upcoming-list posts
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
