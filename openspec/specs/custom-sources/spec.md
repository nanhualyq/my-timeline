# custom-sources Specification

## Purpose

Lets the reader subscribe to sources that have no usable feed — or whose publisher-supplied identity fields cannot be trusted — by collecting them in code, as subscriptions that refresh, sync, and read like any other.

## Requirements

### Requirement: A source can be subscribed to by a custom-source URL

The system SHALL accept a URL of the form `timeline://<source>/<path>` in the same input that adds a feed, and SHALL create a subscription for it when a source built into this build claims that URL. Once created, such a subscription SHALL appear in the sidebar, be movable between folders, carry a minimum interval, be fetched by every existing refresh trigger, and take part in the sync document under the same rules as a feed subscription.

#### Scenario: Adding a custom source

- **WHEN** the reader submits `timeline://bbc/zhongwen/trad` and this build provides that source
- **THEN** a subscription appears in the sidebar carrying the entries the source collected, and no error is reported

#### Scenario: A custom source is refreshed like a feed

- **WHEN** a refresh trigger covers a custom-source subscription
- **THEN** the source is collected, its new entries are stored, and the refresh summary reports it the same way it reports a feed

#### Scenario: A custom source carries shared state

- **WHEN** an installation holding a custom-source subscription syncs with another installation holding the same source
- **THEN** the subscription, its folder, and its minimum interval are merged, and read and star marks pair by the same rules as a feed's

#### Scenario: A custom source is editable like a feed

- **WHEN** the reader opens the edit dialog of a custom-source subscription
- **THEN** it offers the same folder, custom title, and interval controls as for a feed, and shows the subscription's URL

### Requirement: The URL alone identifies the subscription

A custom-source URL SHALL carry no fragment, and SHALL carry parameters only when the source it names accepts them. A source that accepts no parameters SHALL have a URL carrying one refused, with a message stating that the source takes no parameters and that a variant of a source is a path. A source that accepts parameters SHALL validate them, SHALL refuse a URL whose parameters it does not accept with a message naming what it does accept, and SHALL write the canonical form of the URL — its parameters included — so that the same subscription written differently is one subscription rather than two. The system SHALL store the canonical form of the URL rather than the text the reader typed, so that two spellings of one source are one subscription rather than two.

#### Scenario: Parameters are refused rather than dropped

- **WHEN** the reader submits `timeline://bbc/zhongwen/trad?limit=10`
- **THEN** no subscription is created and the error states that a custom source takes no parameters

#### Scenario: A fragment is refused whatever the source accepts

- **WHEN** the reader submits a custom-source URL carrying a fragment, for a source that accepts parameters and for one that does not
- **THEN** no subscription is created and the error states that the URL carries a fragment

#### Scenario: One source written two ways stays one subscription

- **WHEN** the reader subscribes to a source and later submits the same source written with different letter case
- **THEN** the existing subscription is selected and fetched, and no second subscription is created

#### Scenario: A source that accepts parameters refuses one it does not accept

- **WHEN** the reader submits a URL whose source accepts parameters, carrying a parameter that source does not accept
- **THEN** no subscription is created and the error names the parameters that source accepts

#### Scenario: Two spellings of one parameter-carrying URL are one subscription

- **WHEN** the reader subscribes to a source whose URL carries parameters and later submits the same subscription with its parameters in another order, or with a parameter the source drops when it writes the canonical form
- **THEN** the existing subscription is selected and fetched, and no second subscription is created

### Requirement: An unknown source is refused, and an uncollectable subscription fails visibly

The system SHALL refuse to add a custom-source URL whose source or path this build does not provide, and the error SHALL name the sources this build provides. When a source's paths are open-ended — a path followed by a value the source accepts — the error SHALL state how such a path is written and which values are accepted, rather than list every path, and the accepted range SHALL be enforceable without asking the network. A subscription naming a source this build does not provide — for instance one created by a newer build and received through sync — SHALL stay in the library, SHALL fail its refresh with a message saying the source is unknown to this build, SHALL NOT be reported as a network failure, and SHALL NOT be removed. One such subscription SHALL NOT prevent other subscriptions in the same run from being fetched.

#### Scenario: Unknown source at add time

- **WHEN** the reader submits `timeline://example/news` and no source of that name exists in this build
- **THEN** no subscription is created and the error names the sources this build provides

#### Scenario: Unknown path at add time

- **WHEN** the reader submits a URL whose source exists but whose path that source does not offer
- **THEN** no subscription is created and the error names the paths that source offers, and how a further value after a path is written when the source accepts one

#### Scenario: A synced subscription this build cannot collect

- **WHEN** a refresh covers a subscription whose source is unknown to this build alongside subscriptions it does collect
- **THEN** the refresh panel reports the unknown source as such, the other subscriptions are fetched, and the uncollectable subscription remains in the library

### Requirement: A source decides what identifies its entries

Each built-in source SHALL derive the identity of the entries it collects and SHALL keep that identity stable across collections, so that collecting an unchanged source again adds no entries and leaves stored read and star state untouched. Two entries the source considers the same article SHALL NOT both be stored by one collection.

#### Scenario: Collecting again adds nothing

- **WHEN** a source that has already been collected returns the same articles in a later collection
- **THEN** no entries are added and the read and star state of the stored entries is unchanged

#### Scenario: One collection stores one row per article

- **WHEN** one collection reports the same article more than once
- **THEN** the article is stored once and appears once in the entry list

### Requirement: BBC Chinese is provided as a built-in source

The system SHALL provide the sources `timeline://bbc/zhongwen/simp` and `timeline://bbc/zhongwen/trad`, collecting BBC Chinese's current articles with their titles, article links, and publication times. The identity of an entry from these sources SHALL be the article's own address, independent of any positional marker the publisher attaches to an entry, so that the same article collected at different times remains the same stored entry.

#### Scenario: A shifting publisher marker does not create a second entry

- **WHEN** the same article is collected at two different times with different positional markers attached by the publisher
- **THEN** the article occupies one row, and the read or star state recorded for it survives the second collection

#### Scenario: An article's address survives tracking parameters

- **WHEN** the publisher's entry carries tracking parameters on its article link, and those parameters change or disappear on a later collection
- **THEN** the article is still recognized as the same entry

### Requirement: Douban's hot lists are provided as built-in sources

The system SHALL provide the source `douban` with the paths `movie_hot`, `tv_hot`, and `movie_showing`, collecting Douban's hot-movie list, hot-TV list, and now-showing film list respectively, each carrying the items the list holds when it is collected. A path MAY be followed by one numeric minimum rating, from zero to ten with at most one decimal place, which restricts the collection to items rated at least that value; any other value after a path SHALL be refused. The system SHALL canonicalise the spellings of one minimum rating to one path, so that the same constraint written differently is one subscription rather than two. The system SHALL NOT report a collection as failed because a minimum rating left it empty, and SHALL NOT record a collection as successful for an item it did not receive. Every entry SHALL carry the subject's own address as its identity, its title, its subject page as its link, and the list's cover art as its image.

#### Scenario: Adding a list

- **WHEN** the reader submits `timeline://douban/movie_hot` and Douban answers with items
- **THEN** a subscription appears in the sidebar holding those items, each linking to its Douban subject page, and no error is reported

#### Scenario: Restricting a list to a minimum rating

- **WHEN** the reader submits `timeline://douban/movie_hot/8`
- **THEN** the subscription holds only the items rated 8.0 or higher, and its title states the minimum it was collected with

#### Scenario: One minimum rating written two ways stays one subscription

- **WHEN** the reader subscribes to `timeline://douban/tv_hot/9` and later submits `timeline://douban/tv_hot/9.0`
- **THEN** the existing subscription is selected and fetched, and no second subscription is created

#### Scenario: A value outside the accepted range is refused

- **WHEN** the reader submits `timeline://douban/movie_hot/11`, or `timeline://douban/movie_hot/8.55`, or `timeline://douban/movie_hot/recent`
- **THEN** no subscription is created and the error states that a minimum rating runs from zero to ten with at most one decimal place

#### Scenario: A minimum nothing reaches is an empty subscription, not a failure

- **WHEN** the reader subscribes to a minimum rating that no item in the list currently meets
- **THEN** the subscription appears carrying no entries, reports no failure, and later collections that do meet the minimum add their entries

#### Scenario: An unrated item does not satisfy a minimum rating

- **WHEN** a list contains an item Douban has not rated and the subscription names a minimum rating
- **THEN** that item is not collected

#### Scenario: A TV entry carries its cover

- **WHEN** the reader subscribes to `timeline://douban/tv_hot`
- **THEN** every collected entry carries the cover art Douban publishes for that series, and its body names the series' region, genre and episode count as the list provides them

### Requirement: DXY's article list is provided as a built-in source

The system SHALL provide the source `dxy` with the path `articles`, collecting the
articles 丁香医生 publishes on its science-health list and carrying the items the
list holds when it is collected. Each entry SHALL carry the article's own address
derived from the id the list carries, so that the same article collected again —
including from a different position on the list — remains the same stored entry.
Each entry SHALL carry its title, its cover art as the entry's image, and the
brief the list publishes as its body. The list carries no publication time, so an
entry SHALL carry none, and the store SHALL date it by when it was first
collected. A collection SHALL read the list and nothing else: the articles
themselves are not fetched.

A page that carries no article list SHALL fail the collection with a message
naming what came back, including the response's status when the publisher sent
one, and SHALL NOT be recorded as a collection that found nothing. A collection
that reads the list and finds it empty SHALL be a successful collection carrying
no entries.

#### Scenario: Adding the list

- **WHEN** the reader submits `timeline://dxy/articles` and 丁香医生 answers with
  items
- **THEN** a subscription appears in the sidebar holding those items, each
  linking to its article, and no error is reported

#### Scenario: Collecting again adds nothing

- **WHEN** the same article is collected at two different times, at different
  positions on the list
- **THEN** the article occupies one row, and the read or star state recorded for
  it survives the second collection

#### Scenario: An entry carries its cover and brief

- **WHEN** the reader subscribes to `timeline://dxy/articles`
- **THEN** every collected entry shows the cover art the list publishes for that
  article and a body carrying the list's brief

#### Scenario: A list with no entries is not a failure

- **WHEN** the publisher answers with a list that carries no items
- **THEN** the collection succeeds, the subscription carries no new entries, and
  no failure is reported

#### Scenario: A page without a list fails visibly

- **WHEN** the publisher answers with something other than its list, such as a
  refusal carrying a response status
- **THEN** the collection fails, the message names what came back and the status
  when there was one, and the subscription is not reported as having collected
  nothing

#### Scenario: The source is named among those this build provides

- **WHEN** the reader submits a URL naming a source or path this build does not
  provide
- **THEN** the error names `dxy` and its `articles` path among the sources this
  build provides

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

### Requirement: 财新's author blog list is provided as a built-in source

The system SHALL provide the source `caixin` with the open-ended path
`blog/<author-slug>`, where `<author-slug>` is the subdomain the author's blog
is served from — the author at `https://<author-slug>.blog.caixin.com/` — and
SHALL collect that author's posts, carrying the items the list holds when it is
collected. The slug SHALL be canonicalised by folding its letter case, so that
the same author written in different cases is one subscription rather than two.
`blog` with no slug, a slug followed by a further path segment, and a slug that
is not a domain label SHALL be refused, and the error SHALL state how such a
path is written.

A collection SHALL read the author's blog page for the author identity the site
itself uses, and then that author's post list, and nothing else: it SHALL send
no credential, SHALL contact no host other than the publisher's own, and SHALL
NOT fetch the posts themselves. An answer that carries no author identity — an
address that is not an author's blog, for instance — SHALL fail the collection
with a message naming the slug, and SHALL NOT be collected as the site-wide
post list that the same endpoint answers when no author is named.

Each entry SHALL carry its title, the publisher's brief as its summary, the
publisher's thumbnail as its image when the post carries one, the post's own
address as both its identity and its link, and the publication time the
publisher states for the post, read as an absolute instant, so that the same
post collected again remains the same stored entry and an entry is ordered by
when it was published rather than by when it was collected.

#### Scenario: Adding an author's blog

- **WHEN** the reader submits `timeline://caixin/blog/wuxiaobo` and 财新 answers
  with that author's posts
- **THEN** a subscription appears in the sidebar holding those posts, each
  linking to its address on the author's own blog, and no error is reported

#### Scenario: One author written two ways stays one subscription

- **WHEN** the reader subscribes to `timeline://caixin/blog/wuxiaobo` and later
  submits `timeline://CAIXIN/BLOG/Wuxiaobo`
- **THEN** the existing subscription is selected and fetched, and no second
  subscription is created

#### Scenario: A path without an author is refused

- **WHEN** the reader submits `timeline://caixin/blog`, or
  `timeline://caixin/blog/wuxiaobo/extra`, or `timeline://caixin/blog/wu xiaobo`
- **THEN** no subscription is created and the error states that such a path is
  written `blog/<author-slug>`

#### Scenario: The blog path is not offered without its value

- **WHEN** the subscription input offers the URLs this build accepts
- **THEN** the offers for `caixin` carry `timeline://caixin/news` only, because
  `timeline://caixin/blog` is not a subscription this build can collect, and no
  offer carries placeholder text

#### Scenario: An entry carries its brief and its thumbnail

- **WHEN** the reader subscribes to `timeline://caixin/blog/wuxiaobo` and a
  collected post carries a brief and a thumbnail
- **THEN** the entry's snippet is the brief rather than the beginning of the
  title, and its image is that thumbnail; a post carrying no thumbnail is
  collected without one rather than not at all

#### Scenario: An entry is dated by the post's own publication time

- **WHEN** the publisher states a publication time of `1796797272000` for a post
  and any collection reads it later
- **THEN** the entry's stored time is the instant `2026-12-09T06:21:12+00:00`,
  its ordering day is the day the post was published, and the collection's own
  clock takes no part in dating it

#### Scenario: Collecting again adds nothing

- **WHEN** the same author's blog is collected at two different times and the
  posts are unchanged
- **THEN** no second row appears for a post already stored, and its read or star
  state survives

#### Scenario: An address that is not an author's blog fails visibly

- **WHEN** the reader submits a slug whose blog page carries no author
  identity, such as a name that is not an author of this publisher
- **THEN** the collection fails with a message naming the slug, and the
  subscription is not reported as having collected nothing and is not given the
  publisher's site-wide post list instead

#### Scenario: An answer that is not a post list fails visibly

- **WHEN** the publisher answers the post-list read with something other than a
  payload carrying a list of posts, such as a refusal carrying a response
  status
- **THEN** the collection fails, the message names what came back and the status
  when there was one, and the subscription is not reported as having collected
  nothing

#### Scenario: A list with no items is not a failure

- **WHEN** the publisher answers with a post list that carries no items
- **THEN** the collection succeeds, the subscription carries no new entries,
  and no failure is reported

#### Scenario: The source is named among those this build provides

- **WHEN** the reader submits a URL whose source this build does not provide
- **THEN** the error names `caixin` among the sources this build provides, and
  an unknown path of `caixin` states the shape of its blog path alongside its
  `news` path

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

### Requirement: Gold price is provided as a built-in source

The system SHALL provide the source `gold-price` with the path `new`,
collecting the current spot gold price from a key-free price API by two
requests — one quoted in USD and one quoted in CNY — and carrying the reading
those answers describe. Each request either yields a usable quote or is
treated as having answered nothing: a refusal status, an unparseable body, a
price or an `updatedAt` the answer does not carry, a quote in a currency other
than the one the endpoint promises, or a stamp that is not an instant each
make that quote unusable rather than usable-but-wrong.

A collection SHALL succeed when at least one quote is usable, and the entry
SHALL carry every figure its usable quotes support. With both quotes the title
SHALL state the USD price per troy ounce and the CNY price per gram, the CNY
figure being the API's CNY quote divided by the number of grams in a troy
ounce; with only the USD quote the title SHALL state the dollar figure alone;
with only the CNY quote the title SHALL state the gram figure alone. Each
entry SHALL carry the API's own `updatedAt` of the quote it was built from —
the USD quote's when both answered — as its publication time, SHALL carry a
public quote page as its link, and SHALL carry no image. The source SHALL
collect the price and nothing else: no chart, no history endpoint, and no
other metal.

A collection in which no quote is usable SHALL fail with a message naming what
came back for each request, including the body the price API sent with a
refusal, and SHALL NOT be recorded as a collection that found nothing.

#### Scenario: Adding the source

- **WHEN** the reader submits `timeline://gold-price/new` and the price API
  answers both quotes
- **THEN** a subscription appears in the sidebar holding an entry whose title
  states the dollar price and the gram price, whose time is the reading's
  `updatedAt`, and no error is reported

#### Scenario: The CNY quote becomes a gram price

- **WHEN** the API answers a USD quote of `3795.15` per troy ounce and a CNY
  quote of `25373.99` per troy ounce
- **THEN** the entry's title states `3795.15` and `815.8` (25373.99 divided by
  31.1034768, rounded for display), and the title names both currencies' units

#### Scenario: One refused quote still yields a reading

- **WHEN** the API answers the USD quote of `3781.38` and refuses the CNY quote
  with a status
- **THEN** the collection succeeds with one entry whose title states the dollar
  price and no gram price, whose body carries no yuan figure, and no error is
  reported

#### Scenario: A CNY-only reading is still a reading

- **WHEN** the API refuses the USD quote and answers the CNY quote of
  `25373.99` per troy ounce
- **THEN** the collection succeeds with one entry whose title states the gram
  price `815.8 元/克` and no dollar price, and whose time is the CNY quote's
  `updatedAt`

#### Scenario: A quote that answered wrongly is not used

- **WHEN** one quote answers in a currency the endpoint does not promise, or
  with a stamp that is not an instant, or with a body that is not an answer,
  and the other quote answers with a price and an `updatedAt`
- **THEN** the collection succeeds carrying only the usable quote's figure, and
  no figure from the unusable quote reaches the entry

#### Scenario: A refused or incomplete answer fails visibly

- **WHEN** both requests answer a refusal status, or neither answer carries a
  usable price and `updatedAt`
- **THEN** the collection fails, the message names what came back — including
  the body the API sent with the refusal — and the subscription is not reported
  as having collected nothing

#### Scenario: The source is named among those this build provides

- **WHEN** the reader submits a URL naming a source or path this build does
  not provide
- **THEN** the error names `gold-price` and its `new` path among the sources
  this build provides

### Requirement: A gold-price entry is identified by the reading's timestamp

The identity of an entry from `gold-price` SHALL be the `updatedAt` the API
states for the quote the reading was built from — the USD quote's when both
answered, the answering quote's when only one did — so that the same reading
collected twice, by the same installation within one refresh interval, or by
two installations at different moments, is one stored entry, and a later
reading is a new entry. The identity SHALL NOT be derived from the local
collection clock or from a calendar date, so changing a subscription's refresh
interval SHALL NOT re-key entries already stored, and SHALL only change how
finely later readings are recorded. Two installations that have collected the
same reading SHALL pair their read and star marks for it through sync.

#### Scenario: Collecting the same reading again adds nothing

- **WHEN** a source whose last collection read `updatedAt` `08:41:48Z` is
  collected again while the API still reports `08:41:48Z`
- **THEN** no entry is added, the stored entry's price is refreshed in place,
  and its read and star state are unchanged

#### Scenario: A later reading is a new entry

- **WHEN** a collection finds the API reporting a later `updatedAt` than any
  stored entry
- **THEN** one entry is added, dated by that `updatedAt`, and earlier readings
  remain stored with the prices they carried

#### Scenario: Two installations collecting one reading share it

- **WHEN** two installations each collect the reading the API stamps
  `2026-12-06T08:41:48Z`, at different moments
- **THEN** they both store one entry whose identity is that timestamp, and a
  read mark set on one installation pairs with the other through sync

#### Scenario: Changing the interval does not re-key the past

- **WHEN** a subscription that is collected hourly is changed to collect every
  ten minutes
- **THEN** the entries already stored keep their identities and their read and
  star state, and later readings are recorded at the finer granularity

#### Scenario: A reading whose price did not change is still a reading

- **WHEN** a collection finds the same price as the previous entry but a later
  `updatedAt`
- **THEN** a new entry is added carrying that `updatedAt`, so the timeline
  records each reading rather than each price change

#### Scenario: A degraded reading is keyed by the quote it came from

- **WHEN** the USD quote is refused and the CNY quote answers with
  `updatedAt` `08:41:48Z`
- **THEN** the stored entry's identity is `timeline://gold-price/new/
  2026-12-06T08:41:48Z`, the same form a complete reading of that stamp would
  have

#### Scenario: The missing figure arrives with the same reading

- **WHEN** an entry was stored from the USD quote alone at `08:41:48Z` and a
  later collection finds both quotes still stamped `08:41:48Z`
- **THEN** no entry is added: that entry gains its gram figure in place, and
  its read and star state are unchanged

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

### Requirement: X's home timeline is provided as a built-in source

The system SHALL provide the source `x.com` with the path `home`, collecting the
reader's authenticated X home timeline — `timeline://x.com/home`. One collection
SHALL request twenty items and SHALL store an entry for every item of the answer
that carries a tweet, in the order X returns them, with the tweet's own creation
time as its publication time so that an entry is ordered by when it was posted
rather than by when it was collected. The number of items the answer carries is
X's to choose and is commonly more than the number requested, so the collection
SHALL NOT drop items it was given.

An item that is not a tweet — a promoted slot, a module, a cursor — SHALL be
skipped rather than stored as an entry. A tweet SHALL be collected with its
text, its author, its pictures, its videos and animated GIFs, and the tweet it
quotes when it quotes one. A retweet SHALL be collected as the content it
retweets, with a line naming the account that retweeted it.

An answer that carries no timeline item SHALL fail the collection with a message
saying that no item was read from the answer, so that a response this build
cannot read is visible to the reader rather than appearing as a refresh that
found nothing.

#### Scenario: Adding the timeline

- **WHEN** the reader submits `timeline://x.com/home` with credentials stored
  and X answers with timeline items
- **THEN** a subscription appears in the sidebar holding an entry per tweet,
  each linking to its status address, and no error is reported

#### Scenario: Collecting again adds nothing

- **WHEN** the same timeline is collected twice and the items are unchanged
- **THEN** no second row appears for a tweet already stored, and its read or
  star state survives

#### Scenario: An entry is ordered by when it was posted

- **WHEN** a tweet posted two days ago is collected today
- **THEN** the entry carries the tweet's own time rather than the time of the
  collection that read it

#### Scenario: A promoted slot is not an entry

- **WHEN** the answer carries an item that is not a tweet
- **THEN** no entry is stored for it and the remaining items are collected

#### Scenario: A retweet carries what it retweets

- **WHEN** the timeline carries a retweet of a tweet with pictures
- **THEN** the entry shows the original tweet's text and pictures, with a line
  naming the account that retweeted it

#### Scenario: An answer with no item fails visibly

- **WHEN** X answers a collection with a body this build reads as carrying no
  timeline item
- **THEN** the collection fails with a message saying that no item was read, and
  the subscription is not reported as having collected nothing

### Requirement: The X source collects with a cookie the reader stores

The X timeline is not readable anonymously, so the source SHALL collect with a
cookie the reader stores in the Settings dialog. With no cookie stored, the
collection SHALL fail with a message that names the missing credential and where
the reader stores it, and SHALL NOT send a request the answer of which cannot be
an item. When X refuses the request because the credentials are not accepted,
the collection SHALL fail with a message carrying the refusal's status rather
than with an empty timeline.

The stored cookie SHALL stay in this library's own storage and SHALL NOT be
written into the sync document, so that syncing with another installation never
carries it.

#### Scenario: The timeline is subscribed before a cookie is stored

- **WHEN** the reader submits `timeline://x.com/home` on a library that has
  stored no cookie
- **THEN** no request is sent, and the message names the missing cookie and the
  Settings section that stores it

#### Scenario: A stored cookie is used

- **WHEN** the reader stores a cookie and the timeline is collected
- **THEN** the collection reads the timeline and no credential is reported as
  missing

#### Scenario: A refused cookie fails with the refusal

- **WHEN** X answers the collection with a refusal status because the stored
  cookie is no longer accepted
- **THEN** the collection fails with a message carrying that status

#### Scenario: The cookie does not travel with sync

- **WHEN** the library holding a stored cookie syncs with another installation
- **THEN** the document they exchange carries no cookie, and the other
  installation's X collections still fail for want of one

### Requirement: The X source recovers when X rotates what its endpoint requires

The identifiers X's home-timeline endpoint requires change when X ships
front-end code, and a build that only carried them would start failing with no
change of its own. The source SHALL therefore recover from such a rotation
without an application update: when the request is refused in a way that
indicates the identifiers no longer match, it SHALL re-derive them from X's own
front-end code, retry the collection once with the derived values, and use them
for later collections until they are refused again. A retry that is also refused
SHALL fail the collection with the status the endpoint returned.

#### Scenario: The endpoint starts refusing after a rotation

- **WHEN** X has shipped new front-end code and the compiled-in request is
  refused
- **THEN** the source re-derives the identifiers, retries once, and the reader's
  subscription keeps collecting without the application being updated

#### Scenario: The derived values are reused

- **WHEN** a collection has re-derived the identifiers and later collections run
- **THEN** they use the derived values directly rather than re-deriving on every
  refresh

#### Scenario: A retry that is also refused fails with the status

- **WHEN** the retried request is refused as well
- **THEN** the collection fails with the status the endpoint returned, and the
  failure is not reported as an empty timeline

### Requirement: An X entry is identified by the status address of the tweet it stands for

Each entry's identity and link SHALL be the status address of the tweet the
timeline item stands for: the original author and the original tweet's id when
the item is a retweet, and the tweeting account and id otherwise. The address
SHALL be the same at every collection, whatever position the item holds in the
timeline, so that the same tweet collected again remains the same stored entry
with its read and star state intact.

Because a retweet is identified by the tweet it retweets, a tweet and a retweet
of it SHALL be one stored entry rather than two rows carrying the same text.

#### Scenario: A tweet collected at two positions is one entry

- **WHEN** the same tweet appears at different positions in two collections
- **THEN** it occupies one row, and its read and star state recorded before the
  second collection survives it

#### Scenario: A tweet and a retweet of it are one entry

- **WHEN** one collection carries both a tweet and a retweet of that tweet
- **THEN** the subscription holds one row for them, and no second row appears
  when the collection runs again

#### Scenario: Two different tweets are two entries

- **WHEN** the timeline carries two tweets with different ids
- **THEN** each occupies its own row with its own read state

### Requirement: A source publishes the URLs a reader can subscribe to

Each source SHALL make the subscription URLs it accepts available for suggestion, derived from the same name, paths and parameters it resolves, so a build's offered URLs cannot disagree with the URLs its resolver accepts. A source whose path space is open-ended SHALL be offered in a form it accepts without a further value; it SHALL NOT be offered as a template containing a placeholder. A source whose accepted URLs carry parameters SHALL be offered in a form that carries them. Every offered URL SHALL resolve to the source that offers it, in its canonical form.

#### Scenario: Every offered URL is one this build accepts

- **WHEN** the offered URLs are resolved one by one
- **THEN** each resolves to the source that offered it, and its canonical form is the offered URL itself

#### Scenario: An open-ended path is offered without its value

- **WHEN** a source accepts a value after a path, such as a minimum rating
- **THEN** the offered URL for that path carries the path alone, with no placeholder text, and subscribing to it is accepted

#### Scenario: A source whose URLs carry parameters offers one that carries them

- **WHEN** the offered URLs include one from a source that accepts parameters
- **THEN** that URL carries the parameters it requires, contains no placeholder text, and subscribing to it is accepted

#### Scenario: The offers name the sources of this build

- **WHEN** the offered URLs are read for the source names they carry
- **THEN** each name is one this build provides, and no source this build provides is missing from the offers

### Requirement: A tweet X delivers wrapped is read through the wrapper

X does not always deliver a tweet as a tweet: it may deliver it inside a wrapper
whose payload is that tweet — its own statement that the media is sensitive — or
deliver a placeholder standing in for a tweet it will not hand over. The source
SHALL read the tweet out of such a wrapper and SHALL NOT drop it because of the
wrapper's shape, wherever it reads a tweet: the timeline item's own tweet, the
tweet a retweet stands for, and the quoted tweet. An item that X delivers wrapped
SHALL be collected as an entry exactly as it would have been unwrapped, with the
same identity, so wrapping alone never changes which rows exist.

A wrapper that carries no tweet SHALL NOT be treated as a tweet, and SHALL NOT
fail the collection: the placeholder is one item's loss, not the timeline's.

#### Scenario: A wrapped timeline item is an entry

- **WHEN** a collection carries a tweet X delivered inside a wrapper
- **THEN** the item is collected, and its identity is the tweet's own address

#### Scenario: A retweet of a wrapped tweet keeps the original

- **WHEN** an item retweets a tweet X delivered inside a wrapper
- **THEN** the entry is the wrapped tweet's text, media and author, with the
  retweeting account named, and the entry's identity is the wrapped tweet's
  address

#### Scenario: A wrapped quote is read as a quote

- **WHEN** a collected tweet quotes a tweet X delivered inside a wrapper
- **THEN** the quoted tweet appears with its own author, text and media

#### Scenario: A wrapped retweet keeps X's warning
- **WHEN** an item retweets a tweet X delivered inside a wrapper that states a
  content warning
- **THEN** the entry states that warning next to the retweeted media, and the
  retweeting account is named before it

#### Scenario: A placeholder is not an entry

- **WHEN** a collection carries an item whose tweet X replaced with a
  placeholder it will not hand over
- **THEN** that item yields no entry, the collection succeeds, and the other
  items are unaffected

### Requirement: An X entry shows its text before its pictures and takes a cover only from its own picture

An entry's title SHALL be the tweet's text, truncated to eighty characters, so
that the list shows what was written. Its list snippet SHALL be the opening of
the tweet's own text rather than the author line, so that a row says what was
written while the author is carried by the entry's own author field. The entry's
author SHALL be stored as the entry's author name — the author's display name, or
the handle alone when the author carries no display name — together with the
author's avatar URL as the entry's author avatar, rather than as an author row
inside the body.

The entry's body SHALL present the text, then the item's pictures and video
posters, then the quoted tweet, and SHALL NOT carry an author row of its own.
Pictures SHALL NOT be moved ahead of the text. The entry's cover SHALL be the
tweet's own picture when it has one, and an entry whose tweet carries no picture
SHALL have no cover: the author's avatar SHALL NOT be used as the entry's cover,
neither as the row's thumbnail nor as the reading pane's lead image.

A quoted tweet SHALL appear after the text, attributed to its own author, with
its own text and its own pictures and video posters. What the quoted tweet
carries SHALL NOT become the entry's cover and SHALL NOT alter its title or its
snippet, so that quoting a picture is not a way to change what the row looks
like. Pictures inside the quote SHALL be drawn smaller than the quoting tweet's
own pictures, so that the reader can tell the quoted post's media from the
quoting post's.

When X states that the media of a tweet the entry shows requires a content
warning — the tweet's own, or a quoted post's — the entry SHALL state that
warning alongside that media, rather than presenting it without comment. The
warning a retweet carries SHALL be the one X stated about the tweet the retweet
stands for.

When the answer carries no readable quoted tweet, the entry SHALL still show
that the tweet quotes one, as a link to the quoted post's address when the
answer carries that address, so that a quote is never silently absent.

#### Scenario: The list shows the text and the author

- **WHEN** the reader scans the list holding collected tweets
- **THEN** each row shows the tweet's text as its title, the opening of the text as its snippet, and the tweet's author as the entry's author

#### Scenario: The author and avatar are entry fields

- **WHEN** a collected tweet's author carries a display name and an avatar
- **THEN** the stored entry carries that display name as its author and the avatar URL as its author avatar

#### Scenario: A tweet whose author has no display name

- **WHEN** a collected tweet's author carries a handle but no display name
- **THEN** the stored entry's author is the handle

#### Scenario: The body carries no author row

- **WHEN** a collected tweet is opened in the reading pane
- **THEN** its body begins with its text, carries no author row of its own, and the author is shown by the pane's meta line instead

#### Scenario: The text comes before the pictures

- **WHEN** a collected tweet carries both text and a picture
- **THEN** the entry's body places the text before the picture

#### Scenario: A tweet with a picture is covered by that picture

- **WHEN** a collected tweet carries a picture
- **THEN** the row's thumbnail is that picture, and the reading pane leads with it when the body carries no media of its own

#### Scenario: A tweet without a picture has no cover

- **WHEN** a collected tweet carries no picture, even when its author has an avatar
- **THEN** the entry has no cover, and the author's avatar appears only as the entry's author avatar, not as a thumbnail or a lead image

#### Scenario: A quoted tweet follows the text

- **WHEN** a collected tweet quotes another tweet
- **THEN** the quoted tweet appears after the text, attributed to its own author

#### Scenario: A quoted tweet keeps its own pictures

- **WHEN** a collected tweet quotes a tweet that carries a picture
- **THEN** the quoted tweet's body shows that picture inside the quote, and the
  row's thumbnail is still the quoting tweet's own picture or absent when the
  quoting tweet carries none

#### Scenario: Quoted media that X warns about says so

- **WHEN** the quoted post's media arrives with a content warning from X
- **THEN** the entry shows the quoted media together with that warning

#### Scenario: A quote that cannot be read is a link

- **WHEN** a collected tweet quotes a post the answer carries no text for, only
  its address
- **THEN** the entry shows the quote as a link to that address, and the row
  carries no quoted text it does not have

### Requirement: SakuraFrp account status is provided as a built-in source

The system SHALL provide the source `natfrp` with the path `status`,
addressable as `timeline://natfrp/status`, collecting the reader's SakuraFrp
account state from the SakuraFrp v4 API with the access key the reader stores.
One collection SHALL read three endpoints of that API — the user's basic
information, the valid traffic plans, and the user's tunnels — and SHALL store
one snapshot entry describing the state those answers report when they are
collected. Only the GET endpoints that carry that state are read: no other
endpoint, no write, and no request without the access key.

The entry's title SHALL state the days remaining until the user group expires,
the account's remaining traffic, and the number of tunnels that are online.
The entry's body SHALL carry, from the answers the collection read:

- the user group's name and the instant it expires, read as Beijing time
  (UTC+8), and the days remaining until then;
- each valid traffic plan's remaining amount and the instant it expires, read
  as Beijing time (UTC+8), named by the plan's name when the API states one and
  by its identifier otherwise;
- the account's total remaining traffic and the traffic consumed today;
- how many of the user's tunnels are online out of how many the API lists, and
  for each online tunnel its name, its type, its remote address, and its local
  target as the API states them.

A tunnel the API does not report as online SHALL NOT be listed among the
running tunnels. A collection the API answers with no traffic plans, or with no
tunnels at all, SHALL succeed and state none, rather than failing or reporting
zero as if the API had said so.

Traffic amounts SHALL be stated as human-readable units scaled by 1024 (B, KB,
MB, GB, TB) with one decimal place. Days remaining SHALL be whole days counted
down from the collection instant, and an instant at or before the collection
instant SHALL be stated as expired.

The API answers a frozen account with a distinct account shape carrying the
freeze's title, reason and unfreeze time instead of the user group and traffic
figures. Such an answer SHALL be a successful collection carrying one entry
that states the account is frozen, the freeze's title and reason, and the
unfreeze time read as Beijing time (UTC+8) with the days remaining until it;
the entry SHALL NOT state remaining traffic, traffic plans, or tunnels, because
the API's answer does not carry them, and the collection SHALL NOT read the
other two endpoints.

An answer that cannot be read — a refusal carrying a response status, or a body
that is not the shape the endpoint promises — SHALL fail the collection with a
message naming which endpoint it was and what came back, including the response
status and the API's own `code` and `msg` when the API sent them, and SHALL NOT
be recorded as a collection that found nothing.

Every entry SHALL carry `https://www.natfrp.com/tunnel` as its link, SHALL carry
no image, and SHALL carry no author.

#### Scenario: Adding the source

- **WHEN** the reader submits `timeline://natfrp/status` with an access key
  stored and the API answers all three endpoints
- **THEN** a subscription appears in the sidebar holding one entry describing
  the account state those answers report, and no error is reported

#### Scenario: The entry states the three figures the reader asked for

- **WHEN** a collection reads a user group expiring 213 days later, a remaining
  traffic of `872307857818` bytes, and three tunnels of which three are online
- **THEN** the entry's title states `213` days, `812.4 GB`, and `3` online
  tunnels, and its body names the group's expiry in Beijing time and lists the
  three online tunnels with their types and remote addresses

#### Scenario: An expiry date is Beijing time

- **WHEN** the API states a user group expiry of `1797580800` and the
  collection runs at any moment before it
- **THEN** the body states that instant as `2026-12-18 16:00` Beijing time,
  and the days remaining are counted from the collection instant to that expiry,
  not from the date the collection ran

#### Scenario: An expired group is stated as expired rather than as negative days

- **WHEN** the API states a user group expiry at or before the collection
  instant
- **THEN** the entry states the expiry is expired and the title states no
  positive day count for it

#### Scenario: Each traffic plan is named with its own expiry

- **WHEN** the API answers valid traffic plans carrying `remaining` and
  `end_time`
- **THEN** the body carries one line per plan stating the plan's remaining
  amount and its expiry in Beijing time, using the plan's `name` when the answer
  carries one and its `id` when it does not

#### Scenario: Only online tunnels are listed as running

- **WHEN** the API lists five tunnels of which two are online, and one of the
  offline ones is marked as banned
- **THEN** the entry states that two of five tunnels are online and lists only
  those two by name, type, remote address and local target

#### Scenario: No traffic plans and no tunnels is not a failure

- **WHEN** the API answers an empty traffic-plan list and an empty tunnel list
- **THEN** the collection succeeds, the entry states that there are none, and no
  failure is reported

#### Scenario: A frozen account is a readable entry

- **WHEN** the API answers the user information with the freeze shape carrying
  a title, a reason and an unfreeze time
- **THEN** the collection succeeds with one entry stating that the account is
  frozen, the reason, and the unfreeze time in Beijing time with the days
  remaining, states no traffic or tunnels, and sends no traffic-plan or tunnel
  request

#### Scenario: A refused request fails visibly

- **WHEN** any of the three endpoints answers a refusal carrying a response
  status
- **THEN** the collection fails, the message names that endpoint and carries the
  status and the API's `code` and `msg`, and the subscription is not reported as
  having collected nothing

#### Scenario: A body that is not the promised shape fails visibly

- **WHEN** an endpoint answers `200` with a body that does not carry the fields
  the collection reads — a user group without an expiry, traffic that is not a
  pair of numbers, a tunnel list that is not a list
- **THEN** the collection fails with a message naming the endpoint and what came
  back, and the subscription is not reported as having collected nothing

#### Scenario: The source is named among those this build provides

- **WHEN** the reader submits a URL naming a source or path this build does not
  provide
- **THEN** the error names `natfrp` and its `status` path among the sources this
  build provides

#### Scenario: The offer is the URL the source resolves

- **WHEN** the add-feed input offers the URLs this build accepts
- **THEN** the offers carry `timeline://natfrp/status` and that URL resolves to
  itself

### Requirement: A SakuraFrp entry is identified by its collection instant

The identity of an entry from `natfrp` SHALL be the instant the collection ran,
written in UTC to the second, as `timeline://natfrp/status/<instant>`, and the
entry's publication time SHALL be the same instant. The API carries no stamp of
its own for the account state, so the collection instant is what distinguishes
one snapshot from the next: every collection SHALL yield one entry, a later
collection SHALL be a new entry even when the state is unchanged, and two
collections within the same second SHALL occupy one row whose contents are
refreshed in place with its read and star state kept.

The identity SHALL NOT depend on the account state, on a calendar date, or on
the subscription's refresh interval, so changing the interval SHALL NOT re-key
entries already stored and SHALL only change how many snapshots later
collections record.

Because the instant is the collecting installation's own clock, two
installations collecting the same account state at different moments derive
different identities and do not pair that snapshot's read and star marks
through sync; a snapshot collected by two installations in the same second does
pair them.

#### Scenario: One collection is one entry

- **WHEN** a collection reads the account state successfully
- **THEN** exactly one entry is stored, its identity is
  `timeline://natfrp/status/` followed by the collection instant in UTC, and its
  publication time is that instant

#### Scenario: A later collection is a new entry even when nothing changed

- **WHEN** the account state is identical at two collections an hour apart
- **THEN** two entries are stored, each carrying its own collection instant, and
  the earlier entry's contents and read and star state are untouched

#### Scenario: Two collections in the same second are one row

- **WHEN** two collections run within the same second
- **THEN** they derive the same identity, the row's contents are refreshed in
  place, and its read and star state are preserved

#### Scenario: Changing the interval does not re-key the past

- **WHEN** a subscription that is collected hourly is changed to collect every
  ten minutes
- **THEN** the entries already stored keep their identities and their read and
  star state, and only later snapshots are recorded at the finer rate

### Requirement: The SakuraFrp source collects with an access key the reader stores

The SakuraFrp API requires a personal access key (访问密钥), so the source SHALL
collect with the key the reader stores in the Settings dialog. With no key
stored, the collection SHALL fail with a message naming the missing access key
and where the reader stores it, and SHALL NOT send a request. The key SHALL be
sent only to `api.natfrp.com`, over HTTPS, as the API's bearer credential, and
SHALL NOT be written into the subscription URL, the entry, a failure message, or
the sync document.

The stored key SHALL stay in this library's own storage and SHALL NOT be written
into the sync document, so that syncing with another installation never carries
it.

When the API refuses the key, the collection SHALL fail with a message carrying
the API's own refusal — its `code` and `msg`, such as `401 访问密钥无效` — rather
than with an empty account state.

#### Scenario: The source is subscribed before a key is stored

- **WHEN** the reader submits `timeline://natfrp/status` on a library that has
  stored no access key
- **THEN** no request is sent, and the message names the missing access key and
  the Settings section that stores it

#### Scenario: A stored key is used

- **WHEN** the reader stores an access key and the account status is collected
- **THEN** the collection reads the three endpoints with that key and no
  credential is reported as missing

#### Scenario: A refused key fails with the API's own refusal

- **WHEN** the API answers a collection with its invalid-key refusal
  `{"code":401,"msg":"访问密钥无效"}`
- **THEN** the collection fails with a message carrying `401` and
  `访问密钥无效`, and the subscription is not reported as having collected
  nothing

#### Scenario: The key reaches no other output

- **WHEN** a collection runs, succeeds or fails, with a stored access key
- **THEN** the subscription URL, the stored entry, and any recorded failure
  message carry no part of the key

#### Scenario: The key does not travel with sync

- **WHEN** the library holding a stored key syncs with another installation
- **THEN** the document they exchange carries no key, and the other
  installation's SakuraFrp collections still fail for want of one


### Requirement: Google News is provided as a built-in source

The system SHALL provide the source `google.com` with the path `news`,
subscribed as `timeline://google.com/news?url=<address>`, where `<address>` is a
Google News address (`https://news.google.com/…`) copied from a browser. That
`url` parameter SHALL be the only parameter the source accepts; any other
parameter, and a fragment, SHALL be refused with a message showing the shape
that is accepted.

The source SHALL read the address's path to decide the variant it names: a topic
(`/topics/<id>`), a subsection (`/topics/<id>/sections/<section-id>`), a search
(`/search` with `q`), or top stories (`/` or `/home`). It SHALL require the address's edition parameters `hl`, `gl` and
`ceid`, all three, and SHALL refuse an address missing any of them with a
message that shows a complete example. It SHALL refuse an address naming another
host, another scheme, or a variant it does not collect, naming the variants it
does collect. When the source writes the canonical form of the subscription, it
SHALL rebuild the address from the variant and edition it read — dropping every
other parameter of the address, and writing the edition's parameters in one
fixed order — so that two spellings of one subscription are one subscription
rather than two.

Each collection SHALL store one entry per article Google lists for that variant:

- Google's own article token as the entry's identity, so the same article
  collected at another time, or through another of the source's routes, is one
  entry rather than two;
- the article's title as Google states it, with the publisher's name appended
  as Google's own listings show it;
- the publisher's address as the link when the collection learned it, and
  Google's address for the article when it did not;
- the publication instant Google states for it, when it states one;
- the cover Google shows for it, when Google shows one, and no cover otherwise;
- no author.

A topic or subsection SHALL be collected from Google's topic page — the address the reader
gave — because that page is the one route that carries both a cover and the
publisher's address for each article it lists. A search SHALL be collected from
Google's RSS for that query, and top stories from Google's RSS top-stories feed;
those routes carry no covers, because Google answers its search page itself with
a request-for-verification page rather than with the articles.

A collection that Google refuses SHALL fail the refresh with the response status
and SHALL NOT be recorded as a collection that found nothing. An RSS answer
carrying no article SHALL succeed as an empty collection. A topic page whose
articles cannot be read SHALL fail the refresh with a message naming what could
not be read, rather than being recorded as a topic that lists nothing.

The subscription's title SHALL be the name Google states for the variant it
collected, falling back to `Google News` when Google states none. Every
subscription of this source SHALL carry
`https://lh3.googleusercontent.com/-DR60l-K8vnyi99NZovm9HlXyZwQ85GMDxiwJWzoasZYCUrPuUM_P_4Rb7ei03j-0nRs0c4F=w48` as its
icon, whichever variant it collects.

#### Scenario: Adding a topic

- **WHEN** the reader submits
  `timeline://google.com/news?url=https%3A%2F%2Fnews.google.com%2Ftopics%2FCAAqJggK…%3Fhl%3Den-US%26gl%3DUS%26ceid%3DUS%3Aen`
- **THEN** a subscription appears in the sidebar carrying the articles the topic
  page lists, and no error is reported

#### Scenario: A subscription carries a default icon

- **WHEN** the reader subscribes to any Google News variant without naming an
  icon
- **THEN** the subscription carries
  `https://lh3.googleusercontent.com/-DR60l-K8vnyi99NZovm9HlXyZwQ85GMDxiwJWzoasZYCUrPuUM_P_4Rb7ei03j-0nRs0c4F=w48` as its
  icon, and the reader does not have to type one

#### Scenario: Adding a search

- **WHEN** the reader submits an address naming a search and the edition's three
  parameters
- **THEN** the subscription holds the articles Google's RSS answers for that
  query, each identified by Google's article token and linking to Google's
  address for it

#### Scenario: A topic entry carries its cover and its publisher's address

- **WHEN** a topic collection reads an article for which Google's page shows a
  cover
- **THEN** the entry carries that cover, links to the publisher's address of
  the article rather than Google's, and publishes the instant Google states
- **AND WHEN** Google's page shows no cover for an article
- **THEN** the entry carries none, and the collection still succeeds

#### Scenario: An entry without a cover does not lose its place

- **WHEN** one collection reads articles of which some have covers and some do
  not
- **THEN** every article is stored, and the ones without a cover are not
  mistaken for failures

#### Scenario: The same article through the page and through RSS is one entry

- **WHEN** a topic is collected from Google's page and the same topic's articles
  are read through Google's RSS, or the same topic is collected twice
- **THEN** an article both routes name occupies one row, and its read and star
  state survives

#### Scenario: An address missing the edition is refused

- **WHEN** the reader submits an address lacking `hl`, `gl` or `ceid`, or
  submits top stories with no address parameters at all
- **THEN** no subscription is created and the error shows a complete example of
  an address carrying all three

#### Scenario: An address this source does not collect is refused

- **WHEN** the reader submits an address on another host, or one whose path is
  not a topic, a subsection, a search or top stories
- **THEN** no subscription is created and the error names the variants this
  source collects

#### Scenario: Two spellings of one subscription are one subscription

- **WHEN** the reader subscribes to a topic and later submits the same topic
  with the edition's parameters in another order, or with a parameter Google
  adds to its links
- **THEN** the existing subscription is selected and fetched, and no second
  subscription is created

#### Scenario: Google's refusal fails the refresh

- **WHEN** Google answers a collection with a refusal, such as its
  request-for-verification page for automated requests
- **THEN** the refresh reports that subscription as failed with the response
  status, and the subscription remains in the library

#### Scenario: A query Google lists nothing for is empty, not failed

- **WHEN** Google answers a search or top-stories collection with no article
- **THEN** the refresh reports the subscription as collected, holding no new
  entries

#### Scenario: A topic page that cannot be read is a failure

- **WHEN** Google answers a topic collection with a page from which no article
  can be read
- **THEN** the refresh reports that subscription as failed with a message stating
  what could not be read, and the subscription remains in the library

#### Scenario: A source whose URLs carry parameters is offered that way

- **WHEN** the offered subscription URLs of this build are read
- **THEN** one of them names `google.com` and carries a `url` parameter holding
  a complete Google News address, contains no placeholder text, and subscribing
  to that URL is accepted
