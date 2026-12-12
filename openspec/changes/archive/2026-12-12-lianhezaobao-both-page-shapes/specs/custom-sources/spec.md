## MODIFIED Requirements

### Requirement: 联合早报's china article list is provided as a built-in source

The system SHALL provide the source `lianhezaobao` with the path `china`,
collecting 联合早报's china channel article list and carrying the items the
collection's answer holds when it is collected. The publisher serves that list
in two shapes depending on the address that asks for it — a server-rendered
card list, and a streaming payload that carries the same articles as data
without any article markup — and a collection SHALL read whichever shape the
answer carries, without requiring the other to be present.

Each entry SHALL carry its title, the article's own address in the form the
publisher declares canonical as both its identity and its link — so that the
same article collected again, at another position on the list, or from the
other shape, remains the same stored entry — and the page's image for that
article as its cover when the page carries one. An article the page describes
without an image SHALL still be collected.

A collection SHALL read the page and nothing else: the articles themselves are
not fetched. An entry SHALL carry no body. An entry SHALL carry a summary when
the page states one for the article and SHALL carry none when it does not, so
that whether a summary appears follows what the page declared rather than
which shape it was served in.

An entry's day SHALL come from the article's own address, which states the
publication date. When the page states an exact publication time for the
article, that instant SHALL be stored as stated. Otherwise the clock time SHALL
come from the card's label when that label states a clock time, read as the
publisher's local time (UTC+8) and stored as the absolute instant, so that an
entry is ordered by when it was published rather than by when it was
collected, on every installation. A label that states an age rather than a
clock time SHALL give the entry no publication time, and the store SHALL date
it by when it was first collected. A label that states a day SHALL give the
entry that day, so that an article days old SHALL NOT be ordered above articles
published later.

A page that carries neither the article list nor the payload SHALL fail the
collection with a message naming what came back — naming both of the shapes it
looked for — including the response's status when the publisher sent one, and
SHALL NOT be recorded as a collection that found nothing. A page that carries
one of the shapes and finds it carrying no items SHALL be a successful
collection carrying no entries.

#### Scenario: Adding the list

- **WHEN** the reader submits `timeline://lianhezaobao/china` and 联合早报 answers
  with items
- **THEN** a subscription appears in the sidebar holding those items, each
  linking to its article, and no error is reported

#### Scenario: Collecting again adds nothing

- **WHEN** the same article is collected at two different times, at different
  positions on the list
- **THEN** the article occupies one row, and the read or star state recorded for
  it survives the second collection

#### Scenario: An entry carries its cover

- **WHEN** the reader subscribes to `timeline://lianhezaobao/china` and the list
  carries an article whose card has an image
- **THEN** the entry shows that image as its cover, and an article whose card has
  no image is collected without one rather than not at all

#### Scenario: The payload shape is collected like the list

- **WHEN** the publisher answers with its streaming payload — the same articles
  as data, carrying their addresses, titles, publication timestamps, summaries
  and thumbnails, and no article markup at all
- **THEN** every article in the payload is collected, each entry's stored time is
  the instant its timestamp states, its summary is the summary the payload
  states, and its cover is the thumbnail the payload states

#### Scenario: One article from either shape is one row

- **WHEN** an article was collected from one shape and a later collection of the
  same subscription answers with the other shape carrying the same article
- **THEN** the article occupies one row with the address it had before, and its
  read and star state survive; the change of shape creates no second entry

#### Scenario: A stated clock time is publisher-local time on the address's day

- **WHEN** the publisher states a clock time of `18:11` on a card whose address
  is `/news/china/story20261207-10118391`
- **THEN** the entry's stored time is the instant `2026-12-07T10:11:00+00:00`,
  its ordering day is `2026-12-07`, and no item is dated a day early because the
  clock time lay later in the day than the collection did

#### Scenario: A card labelled with an age is dated by collection

- **WHEN** an article is collected while its card states an age such as
  `28分钟前` rather than a clock time
- **THEN** the entry carries no publication time and the store dates it by when
  it was first collected, rather than by the age being read as a clock time or
  the moment of collection being recorded as if the publisher had said so

#### Scenario: A card labelled with a day is dated to that day

- **WHEN** an article published three days earlier is collected while its card
  states `12月4日`
- **THEN** the entry is dated to the day its address states rather than to the
  day it was collected, so it appears below the articles collected today rather
  than above them

#### Scenario: A card that later states a clock time is dated by it

- **WHEN** an article is first collected while its card states an age, and a
  later collection finds the same article stating a clock time
- **THEN** the stored entry takes that clock time on its address's day, its read
  and star state are untouched, and no second row appears

#### Scenario: An entry carries no body

- **WHEN** the reader opens a collected article whose page stated no summary
- **THEN** the entry shows its title and its cover with no summary and no body
  text, because the page the collection read stated none; an entry collected
  from a page that stated a summary shows that summary

#### Scenario: A list that cannot be read fails visibly

- **WHEN** the publisher answers with something other than either shape it
  serves, such as a refusal carrying a response status or a page that carries
  neither the article list nor the payload
- **THEN** the collection fails, the message names what came back — both of the
  shapes it looked for — and the status when there was one, and the subscription
  is not reported as having collected nothing

#### Scenario: A list with no items is not a failure

- **WHEN** the publisher answers with one of its two shapes carrying no items
- **THEN** the collection succeeds, the subscription carries no new entries, and
  no failure is reported

#### Scenario: The source is named among those this build provides

- **WHEN** the reader submits a URL naming a source or path this build does not
  provide
- **THEN** the error names `lianhezaobao` and its `china` path among the sources
  this build provides
