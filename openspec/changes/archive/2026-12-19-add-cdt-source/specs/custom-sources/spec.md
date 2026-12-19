## ADDED Requirements

### Requirement: CDT's feed is provided as a built-in source

The system SHALL provide the source `cdt` with the path `news`, collecting
中国数字时代's feed at the publisher's own feed address and carrying the items
the feed holds when it is collected. A collection SHALL read the feed and
nothing else: the articles themselves are not fetched.

Each entry SHALL carry its title, the article's own address as its link, the
publisher's own GUID as its identity, and the publication time the publisher
states, so that the same article collected again remains the same stored entry
and an entry is ordered by when it was published rather than by when it was
collected.

The stored body SHALL be the feed's content for the entry with the `CDT 档案卡`
block removed: the block whose own title text is `CDT 档案卡`, together with
whatever wrapper around it is left holding nothing else. The block's contents
SHALL NOT be stored anywhere — not as body, not as summary, not relocated
elsewhere — so the card's 标题, 作者, 发表日期, 来源, 主题归类, CDS收藏 and
版权说明 lines reach the reader nowhere. A body carrying no such block SHALL be
stored as published.

The removal SHALL happen before the shared ingest rules derive the row's
snippet and cover from the content, so an entry's snippet opens with the
article's own text rather than with the card's `标题：` line — including for an
item the feed carries no `<description>` for — and the entry's cover is still
the first image the content leads with. The card SHALL NOT take part in dating
an entry: an entry's time is the publication time the feed states, whatever the
card says.

A card whose title text the publisher has reworded SHALL NOT be recognised, and
the body SHALL then be stored as published rather than partially stripped, so
that a changed publisher is the status quo and not a failure.

A collection that cannot read the feed SHALL fail with a message naming what
came back, including the response's status when the publisher sent one, and
SHALL NOT be recorded as a collection that found nothing. A collection that
reads the feed and finds it carrying no items SHALL be a successful collection
carrying no entries.

#### Scenario: Adding the feed

- **WHEN** the reader submits `timeline://cdt/news` and the publisher answers
  with items
- **THEN** a subscription appears in the sidebar holding those items, each
  linking to its article on chinadigitaltimes.net, and no error is reported

#### Scenario: The archive card is not stored

- **WHEN** the feed carries an item whose content opens with the publisher's
  `CDT 档案卡` block, wrapped as
  `<div style="width:42%;float:right;padding-left:20px;"><div class="su-spoiler">…`
- **THEN** the stored body opens with the article's own content, carries no
  `CDT 档案卡` title, no `版权说明` line, and no wrapper left holding an empty
  box, and the entry's snippet does not begin with `标题：`

#### Scenario: The card's metadata reaches the reader nowhere

- **WHEN** the reader opens a collected entry whose feed content carried the
  card, or reads its row in the entry list
- **THEN** neither the body nor the snippet carries the card's 作者, 发表日期,
  来源, 主题归类, CDS收藏 or 版权说明 text, and the entry's time is the
  `pubDate` the feed states rather than the card's 发表日期

#### Scenario: A body with no card is stored unchanged

- **WHEN** the feed carries an item whose content has no `CDT 档案卡` block
- **THEN** its stored body is the feed's content as published, not a re-serialised
  version of it

#### Scenario: An item with no description is still snipped from the article

- **WHEN** the feed carries an item with no `<description>` whose content opens
  with the card
- **THEN** the entry's snippet opens with the article's own first text rather
  than with the card's `标题：` line

#### Scenario: A reworded card stops being recognised

- **WHEN** the publisher rewords the card's title so that no element of the
  content carries `CDT 档案卡` as its own text
- **THEN** the body is stored exactly as published, no failure is reported, and
  the rest of the collection is unaffected

#### Scenario: Collecting again adds nothing

- **WHEN** the same article is collected at two different times
- **THEN** the article occupies one row, and its read or star state recorded
  before the second collection survives it

#### Scenario: A feed that cannot be read fails visibly

- **WHEN** the publisher answers with a refusal carrying a response status, or
  with something that is not a feed
- **THEN** the collection fails, the message names what came back and the status
  when there was one, and the subscription is not reported as having collected
  nothing

#### Scenario: A feed with no items is not a failure

- **WHEN** the publisher answers with a feed that carries no items
- **THEN** the collection succeeds, the subscription carries no new entries, and
  no failure is reported

#### Scenario: The source is named among those this build provides

- **WHEN** the reader submits a URL naming a source or path this build does not
  provide
- **THEN** the error names `cdt` and its `news` path among the sources this
  build provides
