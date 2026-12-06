## ADDED Requirements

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
