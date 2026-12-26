## MODIFIED Requirements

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

## ADDED Requirements

### Requirement: Google News is provided as a built-in source

The system SHALL provide the source `google.com` with the path `news`,
subscribed as `timeline://google.com/news?url=<address>`, where `<address>` is a
Google News address (`https://news.google.com/…`) copied from a browser. That
`url` parameter SHALL be the only parameter the source accepts; any other
parameter, and a fragment, SHALL be refused with a message showing the shape
that is accepted.

The source SHALL read the address's path to decide the variant it names: a topic
(`/topics/<id>`), a search (`/search` with `q`), or top stories (`/` or
`/home`). It SHALL require the address's edition parameters `hl`, `gl` and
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

A topic SHALL be collected from Google's topic page — the address the reader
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
collected, falling back to `Google News` when Google states none.

#### Scenario: Adding a topic

- **WHEN** the reader submits
  `timeline://google.com/news?url=https%3A%2F%2Fnews.google.com%2Ftopics%2FCAAqJggK…%3Fhl%3Den-US%26gl%3DUS%26ceid%3DUS%3Aen`
- **THEN** a subscription appears in the sidebar carrying the articles the topic
  page lists, and no error is reported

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
  not a topic, a search or top stories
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
