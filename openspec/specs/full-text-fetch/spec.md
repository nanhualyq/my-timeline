# full-text-fetch Specification

## Purpose

Lets the reader explicitly fetch the full text of one entry from its linked
article page, extract and safely store that article's main content as the
entry's displayed body, and see whether the fetch is running, succeeded, or
failed.

## Requirements

### Requirement: Full text is fetched only on an explicit reader action

The system SHALL fetch an entry's linked article page only when the reader
activates the full-text fetch action for that entry. It SHALL NOT request
article pages during feed refresh, source collection, opening an entry,
translation, syncing, or any other time without that activation. There SHALL be
no batch full-text fetch and no setting that makes fetching automatic.

The action SHALL be offered for an entry whose link is an `http` or `https`
URL — in the reading pane's action menu and in every presentation of the entry
row's actions menu — and SHALL NOT be offered for an entry with no such link.

#### Scenario: Refreshing or opening an entry fetches no article page

- **WHEN** a feed refresh stores an entry and the reader opens that entry
- **THEN** the article page at the entry's link is never requested, and the
  reading pane shows the body the feed supplied

#### Scenario: The action is activated from the reading pane

- **WHEN** the reader opens the entry in the reading pane and chooses the
  full-text fetch action from its action menu
- **THEN** the article page at the entry's link is requested once and the
  reading pane shows the extracted article content

#### Scenario: The action is activated from a row's menu

- **WHEN** the reader opens a row's actions menu by its control, by right-click,
  or by a touch long press and chooses the full-text fetch action
- **THEN** the article page at that row's entry's link is requested once, and
  the entry is not opened or selected by the activation

#### Scenario: An entry without an article link

- **WHEN** an entry has no link, or its link is not an `http` or `https` URL
- **THEN** neither the reading pane's action menu nor the entry row's actions
  menu offers the full-text fetch action

### Requirement: The article page's main content is extracted and sanitized

When the action runs, the system SHALL request the entry's link, follow
redirects, decode the response using the page's declared character encoding,
and extract the page's main article content: the article's own prose and media,
in preference to navigation, headers, footers, sidebars, comments, sharing
controls, advertisements, scripts, styles, and hidden elements.

Relative and protocol-relative references in the extracted content — link
targets, image and media sources, posters, and `srcset` candidates — SHALL be
resolved against the page's own address (or a base address the page declares)
so they remain usable from stored content. The extracted HTML SHALL pass through
the same sanitization and media policy as feed bodies: the same allowed
elements and attributes, the same `http` resource upgrades, and the same
exclusion of executable and hidden content. Images and videos allowed by that
policy SHALL be preserved.

The action SHALL fail, storing nothing, when the page cannot be fetched, is not
an HTML document, or yields no visible article text.

#### Scenario: Surrounding page chrome is dropped

- **WHEN** the linked page contains an article surrounded by site navigation, a
  sidebar, a footer, comments, share buttons, scripts, and stylesheets
- **THEN** the stored full text carries the article's content and none of that
  surrounding chrome

#### Scenario: A page without semantic article markup

- **WHEN** the linked page has no `article` or `main` element and carries its
  prose in ordinary containers among navigation and sidebars
- **THEN** the system extracts the container holding the article's prose rather
  than the whole page

#### Scenario: Relative references become absolute

- **WHEN** the extracted article links to `../other` and shows an image at
  `/images/a.jpg`, after the page redirected to its final address
- **THEN** the stored HTML carries absolute `http(s)` URLs resolved against
  that final address, including relative `srcset`, poster, and media sources

#### Scenario: Media survives with the shared policy

- **WHEN** the extracted article carries an image and a video
- **THEN** the stored full text keeps them, with any `http` media resource
  upgraded the same way feed bodies are

#### Scenario: A page that is not HTML fails

- **WHEN** the entry's link answers with a non-HTML document
- **THEN** the fetch fails, no full text is stored, and the entry's displayed
  body is unchanged

#### Scenario: A page with no readable article fails

- **WHEN** the entry's link answers with an HTML document that carries no
  visible article text
- **THEN** the fetch fails, no full text is stored, and the entry's displayed
  body is unchanged

### Requirement: Fetched full text is stored on the entry and survives refreshes

On success the system SHALL store the extracted HTML as the entry's displayed
body for this installation. The feed's own body SHALL remain stored separately
and SHALL continue to be updated by later feed refreshes, while the fetched full
text remains the entry's displayed body: a refresh SHALL NOT overwrite or clear
it. A later full-text fetch SHALL replace the previous full text with the new
extraction.

The fetched body SHALL appear immediately in an open reading pane for that
entry and whenever the entry is opened later, including after a restart, and
the article text shared or copied from the reading pane SHALL be the fetched
body. The entry's title, feed, publication time, read state, starred state,
position in the list, and feed-provided excerpt SHALL be unchanged. The fetched
body SHALL be device-local: it SHALL NOT enter the sync document and SHALL NOT
mark shared library state as having unsynced changes.

#### Scenario: The full text survives a restart

- **WHEN** the reader fetches an entry's full text, closes the application, and
  starts it again
- **THEN** opening that entry shows the fetched full text rather than the feed's
  own body

#### Scenario: A later refresh does not overwrite the full text

- **WHEN** the reader has fetched full text for an entry and a later refresh of
  its feed delivers a truncated body for the same entry
- **THEN** the reading pane still shows the fetched full text

#### Scenario: A second fetch replaces the first

- **WHEN** the reader fetches full text for an entry that already has fetched
  full text
- **THEN** the entry's displayed body becomes the newly extracted content

#### Scenario: An open entry updates without reopening

- **WHEN** the reader fetches full text for the entry open in the reading pane
- **THEN** the reading pane shows the fetched body immediately, and sharing the
  article text carries that body

#### Scenario: The rest of the entry and list stay unchanged

- **WHEN** the reader fetches full text for a listed entry
- **THEN** its title, excerpt, read and starred state, and position in the list
  are unchanged, and activating the action does not open or select the entry

#### Scenario: Fetched full text stays out of the sync document

- **WHEN** an entry has fetched full text and the reader exports the sync
  document
- **THEN** the document carries no content of the entry's body, and the sync
  control does not report the fetch as an unsynced change

### Requirement: Fetch progress and outcome are reported

Only one full-text fetch SHALL run at a time. While one is in flight, the
full-text fetch item SHALL be present but unavailable and SHALL say that a fetch
is in progress, a further activation SHALL start no second request, and a notice
SHALL say that the full text is being fetched.

On success a transient notice SHALL report that the full text was fetched and
SHALL withdraw on its own after the notice area's standard linger window. On
failure the entry's displayed body SHALL remain what it was, a notice SHALL
state the reason and wait until the reader dismisses it, and no other entry or
library state SHALL change. Full-text fetch attempts SHALL NOT be recorded in
the refresh log.

#### Scenario: A fetch in flight is visible and blocks a second request

- **WHEN** the reader activates the full-text fetch action and the page takes
  several seconds to answer
- **THEN** the notice says the full text is being fetched, the full-text fetch
  item is present but unavailable and says a fetch is in progress, and choosing
  it again starts no second request

#### Scenario: Success withdraws on its own

- **WHEN** a full-text fetch succeeds
- **THEN** a notice reports that the full text was fetched and withdraws on its
  own after the standard linger window

#### Scenario: Failure keeps the existing body and gives the reason

- **WHEN** a full-text fetch fails
- **THEN** the entry's displayed body is unchanged, and a notice naming the
  reason stays until the reader dismisses it

#### Scenario: Failure changes nothing else

- **WHEN** a full-text fetch fails for an entry
- **THEN** the entry's read and starred state, its position in the list, and
  every other entry are unchanged

#### Scenario: Full-text failures stay out of the refresh log

- **WHEN** a full-text fetch fails
- **THEN** the refresh log holds no record of that attempt
