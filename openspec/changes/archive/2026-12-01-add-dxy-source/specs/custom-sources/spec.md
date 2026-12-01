## ADDED Requirements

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
