## MODIFIED Requirements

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
