## MODIFIED Requirements

### Requirement: Google News is provided as a built-in source

The system SHALL provide the source `google.com` with the path `news`,
subscribed as `timeline://google.com/news?url=<address>`, where `<address>` is a
Google News address (`https://news.google.com/…`) copied from a browser. That
`url` parameter SHALL be the only parameter the source accepts; any other
parameter, and a fragment, SHALL be refused with a message showing the shape
that is accepted.

The source SHALL read the address's path to decide the variant it names: a topic
(`/topics/<id>`), a subsection (`/topics/<id>/sections/<section-id>`), a search
(`/search` with `q`), or top stories (`/` or `/home`). It SHALL require the
address's edition parameters `hl`, `gl` and `ceid`, all three, and SHALL refuse
an address missing any of them with a message that shows a complete example. It
SHALL refuse an address naming another host, another scheme, or a variant it
does not collect, naming the variants it does collect. When the source writes
the canonical form of the subscription, it SHALL rebuild the address from the
variant and edition it read — dropping every other parameter of the address, and
writing the edition's parameters in one fixed order — so that two spellings of
one subscription are one subscription rather than two.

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

A topic or subsection SHALL be collected from Google's topic page — the address
the reader gave — because that page is the one route that carries both a cover
and the publisher's address for each article it lists. A search SHALL be
collected from Google's RSS for that query, and top stories from Google's
top-stories feed; those routes carry no covers, because Google answers its
search page itself with a request-for-verification page rather than with the
articles.

A collection that Google refuses SHALL fail the refresh with the response status
and SHALL NOT be recorded as a collection that found nothing. An RSS answer
carrying no article SHALL succeed as an empty collection. A topic page whose
articles cannot be read SHALL fail the refresh with a message naming what could
not be read, rather than being recorded as a topic that lists nothing.

The subscription's title SHALL be the name Google states for the variant it
collected, falling back to `Google News` when Google states none. Every
subscription of this source SHALL carry
`https://www.gstatic.com/images/branding/searchlogo/ico/favicon.ico` as its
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
  `https://www.gstatic.com/images/branding/searchlogo/ico/favicon.ico` as its
  icon, and the reader does not have to type one

#### Scenario: Adding a subsection

- **WHEN** the reader submits an address naming a subsection
  (`/topics/<id>/sections/<section-id>`) and the edition's three parameters
- **THEN** a subscription appears in the sidebar carrying the articles the
  subsection lists, and no error is reported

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
