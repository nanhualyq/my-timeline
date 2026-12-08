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

A custom-source URL SHALL carry no query string and no fragment; the system SHALL reject input that has either, with a message stating that a custom source takes no parameters and that a variant of a source is expressed as a path. The system SHALL store the claimed source's canonical form of the URL rather than the text the reader typed, so that two spellings of one source are one subscription rather than two.

#### Scenario: Parameters are refused rather than dropped

- **WHEN** the reader submits `timeline://bbc/zhongwen/trad?limit=10`
- **THEN** no subscription is created and the error states that a custom source takes no parameters

#### Scenario: One source written two ways stays one subscription

- **WHEN** the reader subscribes to a source and later submits the same source written with different letter case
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

### Requirement: Gold price is provided as a built-in source

The system SHALL provide the source `gold-price` with the path `new`,
collecting the current spot gold price from a key-free price API by two
requests — one quoted in USD and one quoted in CNY — and carrying the reading
those answers describe. Each entry SHALL carry a title stating the USD price
per troy ounce and the CNY price per gram, the CNY figure being the API's CNY
quote divided by the number of grams in a troy ounce. Each entry SHALL carry
the API's own `updatedAt` of the reading as its publication time, SHALL carry a
public quote page as its link, and SHALL carry no image. The source SHALL
collect the price and nothing else: no chart, no history endpoint, and no other
metal.

A collection in which either request fails, the publisher answers with a
status, or an answer lacks a price or an `updatedAt` SHALL fail the collection
with a message naming what came back, and SHALL NOT be recorded as a
collection that found nothing.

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

#### Scenario: A refused or incomplete answer fails visibly

- **WHEN** either request answers a refusal status, or an answer carries no
  price or no `updatedAt`
- **THEN** the collection fails, the message names what came back, and the
  subscription is not reported as having collected nothing

#### Scenario: The source is named among those this build provides

- **WHEN** the reader submits a URL naming a source or path this build does not
  provide
- **THEN** the error names `gold-price` and its `new` path among the sources
  this build provides

### Requirement: A gold-price entry is identified by the reading's timestamp

The identity of an entry from `gold-price` SHALL be the `updatedAt` the API
states for the reading, so that the same reading collected twice — by the same
installation within one refresh interval, or by two installations at different
moments — is one stored entry, and a later reading is a new entry. The
identity SHALL NOT be derived from the local collection clock or from a
calendar date, so changing a subscription's refresh interval SHALL NOT re-key
entries already stored, and SHALL only change how finely later readings are
recorded. Two installations that have collected the same reading SHALL pair
their read and star marks for it through sync.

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
- **THEN** both store one entry whose identity is that timestamp, and a read
  mark set on one installation pairs with the other through sync

#### Scenario: Changing the interval does not re-key the past

- **WHEN** a subscription that has been collected hourly is changed to collect
  every ten minutes
- **THEN** the entries already stored keep their identities and their read and
  star state, and later readings are recorded at the finer granularity

#### Scenario: A reading whose price did not change is still a reading

- **WHEN** a collection finds the same price as the previous entry but a later
  `updatedAt`
- **THEN** a new entry is added carrying that `updatedAt`, so the timeline
  records each reading rather than each price change

### Requirement: 联合早报's china article list is provided as a built-in source

The system SHALL provide the source `lianhezaobao` with the path `china`,
collecting 联合早报's china channel article list and carrying the items the list
holds when it is collected. Each entry SHALL carry its title, the article's own
address in the form the publisher declares canonical as both its identity and its
link — so that the same article collected again, at another position on the list,
remains the same stored entry — and the card's image as its cover when the card
carries one. A card without an image SHALL still be collected.

The list states no abstract, and a collection SHALL read the list and nothing
else: the articles themselves are not fetched. An entry SHALL therefore carry no
summary and no body.

An entry's day SHALL come from the article's own address, which states the
publication date, and its clock time from the card's label when that label states
a clock time, read as the publisher's local time (UTC+8) and stored as the
absolute instant, so that an entry is ordered by when it was published rather
than by when it was collected, on every installation. A label that states an age
rather than a clock time SHALL give the entry no publication time, and the store
SHALL date it by when it was first collected. A label that states a day SHALL
give the entry that day, so that an article days old SHALL NOT be ordered above
articles published later.

A page that carries no article list SHALL fail the collection with a message
naming what came back, including the response's status when the publisher sent
one, and SHALL NOT be recorded as a collection that found nothing. A page that
carries the list and finds it carrying no items SHALL be a successful collection
carrying no entries.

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

- **WHEN** the reader opens a collected article
- **THEN** the entry shows its title and its cover with no summary and no body
  text, because the list the collection read states none

#### Scenario: A list that cannot be read fails visibly

- **WHEN** the publisher answers with something other than its article list, such
  as a refusal carrying a response status or a page that carries no list
- **THEN** the collection fails, the message names what came back and the status
  when there was one, and the subscription is not reported as having collected
  nothing

#### Scenario: A list with no items is not a failure

- **WHEN** the publisher answers with an article list that carries no items
- **THEN** the collection succeeds, the subscription carries no new entries, and
  no failure is reported

#### Scenario: The source is named among those this build provides

- **WHEN** the reader submits a URL naming a source or path this build does not
  provide
- **THEN** the error names `lianhezaobao` and its `china` path among the sources
  this build provides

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
