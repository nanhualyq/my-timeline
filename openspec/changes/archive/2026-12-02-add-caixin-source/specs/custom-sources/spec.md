## ADDED Requirements

### Requirement: 财新's news and photo lists are provided as a built-in source

The system SHALL provide the source `caixin` with the path `news`, collecting
财新网's homepage news list together with the photo-gallery list that homepage
draws from, and carrying the items those lists hold when they are collected.
Each entry SHALL carry its title, the publisher's abstract as its summary, the
publisher's first image as its cover, and the article's own address as both its
identity and its link, so that the same article collected again remains the same
stored entry. An entry SHALL carry the publication time the publisher states,
read as Beijing time and stored as the absolute instant, so that the day an
entry is ordered by is the day it was published on every installation.

A collection SHALL read those two lists and nothing else: the articles
themselves are not fetched. A list that cannot be read SHALL fail the collection
with a message naming which list it was and the response's status when the
publisher sent one, and SHALL NOT be recorded as a collection that found
nothing. A list that is read and carries no items SHALL be a successful
collection carrying no entries. An item whose publication time the publisher
does not state SHALL carry none, and the store SHALL date it by when it was
first collected.

#### Scenario: Adding the lists

- **WHEN** the reader submits `timeline://caixin/news` and 财新 answers with items
- **THEN** a subscription appears in the sidebar holding those items, each
  linking to its article, and no error is reported

#### Scenario: A stated publication time is Beijing time

- **WHEN** the publisher states a publication time of `2026-12-02 18:08:52` for an
  item and the collection runs at any moment of that day
- **THEN** the entry's stored time is the instant `2026-12-02T10:08:52+00:00`,
  its ordering day is `2026-12-02`, and no item is dated a year earlier because
  its clock time lay later in the day than the collection did

#### Scenario: Collecting again adds nothing

- **WHEN** the same article is collected at two different times
- **THEN** the article occupies one row, and the read or star state recorded for
  it survives the second collection

#### Scenario: An entry carries its abstract and its cover

- **WHEN** the reader subscribes to `timeline://caixin/news`
- **THEN** every collected entry shows the abstract the publisher publishes for
  it and, when the list carries one, its first image as the entry's image

#### Scenario: An item with no stated time is not given one

- **WHEN** an item arrives without a publication time, or with one that cannot be
  read as a time
- **THEN** the entry carries no publication time and the store dates it by when
  it was first collected, rather than by the moment of collection being recorded
  as if the publisher had said so

#### Scenario: A list that cannot be read fails visibly

- **WHEN** either list cannot be read, such as a refusal carrying a response
  status or a payload that is not a list
- **THEN** the collection fails, the message names which list it was and the
  status when there was one, and the subscription is not reported as having
  collected nothing

#### Scenario: A list with no items is not a failure

- **WHEN** the publisher answers with a list that carries no items
- **THEN** the collection succeeds, the subscription carries no new entries, and
  no failure is reported

#### Scenario: The source is named among those this build provides

- **WHEN** the reader submits a URL naming a source or path this build does not
  provide
- **THEN** the error names `caixin` and its `news` path among the sources this
  build provides
