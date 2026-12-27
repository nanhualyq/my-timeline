## MODIFIED Requirements

### Requirement: Only entries that need translation are sent

The system SHALL send an entry for translation only when it has no stored
translation or its title or excerpt has changed since its last translation, its
text is not predominantly Chinese, it is either unread, starred, or listed under
the reader's current day, and it is one of the rows the list has loaded — the
loaded window, not the part of it inside the viewport — or the entry currently
open in the reading pane. Entries the list has not loaded SHALL NOT be sent,
whatever scope or view the list is showing and whatever else the library holds.
Candidates SHALL be attempted newest first, where newest is the list's own
order — publication time when it is known, arrival time otherwise — so the
entries at the top of the list are the ones translated first. Re-storing an
entry without changing its title or excerpt SHALL NOT result in another
provider request, however many times it is re-fetched.

Whether a text is predominantly Chinese SHALL be decided on the characters that
carry a language: Han characters against Han characters plus other letters.
Digits, punctuation, currency symbols, mathematical signs and emoji SHALL carry
no weight either way, so a Chinese title quoting a price is Chinese however many
figures it holds. Kana or hangul anywhere in the text SHALL disqualify it as
Chinese. A text with no letters at all SHALL NOT be treated as Chinese.

#### Scenario: A repeated fetch costs nothing

- **WHEN** an entry already translated is fetched again by a later refresh
- **THEN** no further provider request is made for it and its stored
  translation is unchanged

#### Scenario: An entry already in Chinese is never sent

- **WHEN** an entry's title and excerpt are predominantly Chinese
- **THEN** it is never sent for translation and lists with its original text

#### Scenario: A Chinese entry dense in numerals is never sent

- **WHEN** an entry's title and excerpt are Chinese but carry more digits,
  currency symbols and punctuation than Han characters — a gold-price quote,
  for instance
- **THEN** the text is still Chinese, so it is never sent for translation and
  lists with its original text only, with no repeated excerpt in the reading
  pane

#### Scenario: A Chinese entry naming Latin-script products is never sent

- **WHEN** a Chinese entry mentions English proper nouns, product names or
  repository paths alongside its Han text
- **THEN** the Han characters are weighed against the other letters alone, so
  the text stays Chinese and is never sent

#### Scenario: A read entry waits until it is relevant again

- **WHEN** a loaded entry listed under an earlier day than today is read while
  it has no translation and is not starred
- **THEN** a batch skips it, and when the reader marks it unread a later batch
  translates it

#### Scenario: A read entry from today is still translated

- **WHEN** a loaded entry that the list sorts under today's day has been read
  and is not starred
- **THEN** a later batch translates it, so a list mixing today's read and
  unread rows reads in Chinese throughout

#### Scenario: A starred read entry is still translated

- **WHEN** a read entry that is starred has no translation
- **THEN** a later batch translates it despite its read state, whatever day it
  is listed under

#### Scenario: An edited source is retranslated

- **WHEN** a publisher changes the title of an entry that already has a
  translation
- **THEN** a later batch translates it again, replacing the stale translation

#### Scenario: The candidates at the top of the list go first

- **WHEN** more loaded entries need translation than one batch carries
- **THEN** the untranslated entries at the top of the list — newest in the
  list's own order — are translated before older ones, so what the reader
  sees first is what gets translated first

#### Scenario: Only the loaded list is translated

- **WHEN** the list is showing one feed, the starred view, a folder, or the
  unread view, and the library holds other untranslated entries beside the rows
  that list has loaded
- **THEN** only those loaded rows are sent, and the entries of other feeds or
  below the loaded window make no provider request

#### Scenario: Nothing loaded means nothing sent

- **WHEN** the list has no loaded rows and no entry is open in the reading pane
- **THEN** no provider request is made, even with untranslated entries in the
  library

## ADDED Requirements

### Requirement: A stored translation over text that needs none is dropped

Where a loaded row holds a stored translation and the entry's current title and
excerpt are already Chinese, the system SHALL clear that translation and SHALL
report the cleared row so the list and the reading pane show the original text
again, without sending a provider request. This SHALL apply however the
translation came to be stored — a source edited into Chinese, or a model that
answered a Chinese entry by copying its text through unchanged.

#### Scenario: A no-op translation is retired

- **WHEN** a loaded row holds a stored translation of the very text it now
  shows, and that text is Chinese
- **THEN** the stored translation is cleared, the row is reported as changed so
  the reading pane stops drawing the translation block, and no provider request
  is made

#### Scenario: The repeated excerpt disappears without a reload

- **WHEN** the reader has a list loaded whose rows hold such translations
- **THEN** a later batch reports those rows cleared, and the rows update in
  place to their original text with the list not queried again

#### Scenario: Rows outside the loaded list keep what they have

- **WHEN** the library holds entries with such translations below the loaded
  window
- **THEN** no work is spent on them until they are loaded
