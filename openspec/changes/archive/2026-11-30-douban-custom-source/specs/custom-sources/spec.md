## MODIFIED Requirements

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

## ADDED Requirements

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
