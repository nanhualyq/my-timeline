# entry-translation Specification

## Purpose

Translates entry titles and excerpts into the reader's language so the list is
scannable without reading English, using an opt-in, provider-configured
background queue whose failures and absence never disturb fetching or reading.

## Requirements


### Requirement: Translation is opt-in and provider-configured

The system SHALL translate entry titles and excerpts only when the reader has
enabled translation and configured a provider with a base URL, an API key, and
a model name in the OpenAI-compatible chat-completions shape. Until both are
in place no provider request SHALL be made and displayed text SHALL be
unchanged. The configuration SHALL be stored with the device's own library and
SHALL NOT be carried into or read from the sync document, so two installations
may run different providers or none.

#### Scenario: A fresh library translates nothing

- **WHEN** the reader has saved no translation configuration
- **THEN** entries list exactly as before, and no provider request is made

#### Scenario: Configuring a provider starts producing translations

- **WHEN** the reader enables translation with a base URL, an API key, and a
  model, and a later list load runs a translation batch
- **THEN** eligible entries whose text is not Chinese display translated titles
  and excerpts

#### Scenario: The configuration survives a restart

- **WHEN** the reader configures a provider, closes the application, and starts
  it again
- **THEN** the saved values are still in effect

#### Scenario: The configuration is not shared

- **WHEN** an installation with a configured provider syncs with an
  installation that has none
- **THEN** neither installation's configuration changes, and the unconfigured
  one still makes no provider requests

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

### Requirement: An entry's title and excerpt translate together

A stored translation SHALL cover an entry's title and excerpt as a pair: the
row and the reading pane SHALL NOT show one of the two fields translated while
the other shows its original.

#### Scenario: A row never mixes translated and original halves

- **WHEN** an entry's translation is stored
- **THEN** its title and excerpt both display translated from the same list
  load onward

### Requirement: A failed batch disturbs nothing and stays pending

A provider error, rate limit, or timeout SHALL leave stored originals and
displayed text unchanged, SHALL NOT affect fetching, storing, reading, or
marking of entries, and SHALL NOT prevent the list from loading. The entries a
failed batch reached SHALL remain candidates for a later batch.

#### Scenario: The provider is unreachable

- **WHEN** a translation batch fails because the provider cannot be reached
- **THEN** the list still loads showing original text, refreshes still succeed,
  and a later batch retries the same entries

#### Scenario: Rate limited partway through a run

- **WHEN** a batch is rejected after storing some of its entries
- **THEN** the stored entries keep their translations and the rest remain
  candidates

### Requirement: A row shows the translation, falling back to the original

Where a row shows an entry's title or excerpt, the system SHALL display the
stored translation when one exists for the entry's current text, and the
original text otherwise. The original title and excerpt SHALL remain stored
unchanged beside any translation.

#### Scenario: A translated entry's row

- **WHEN** an entry with a stored translation is listed
- **THEN** its row shows the translated title and the translated excerpt

#### Scenario: An entry without a translation lists the original

- **WHEN** an entry with no stored translation is listed
- **THEN** its row shows the original title and excerpt, with no empty or
  placeholder text

#### Scenario: Turning translation off reveals the originals in rows

- **WHEN** the reader disables translation after translations exist
- **THEN** rows show the original title and excerpt again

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

### Requirement: The reading pane keeps the publisher's title and heads the article with the translation

The reading pane header SHALL show the entry's original title — it is the
link to the publisher's page — and SHALL NOT replace it with a translation.
Where a translation exists for the entry's current text, the reading pane
SHALL show it at the top of the article's own content: the translated title,
then the translated excerpt, then the original excerpt beneath it in grey, so
the pair can be read and judged together. Where no translation exists, no such
block SHALL appear and the article SHALL open as it otherwise would. The
original title and excerpt SHALL remain stored unchanged beside any
translation.

#### Scenario: A translated entry heads its article with the translation

- **WHEN** an entry with a stored translation is opened in the reading pane
- **THEN** the header shows the publisher's title as the link to their page,
  and the top of the article's content shows the translated title, the
  translated excerpt, and the original excerpt beneath it

#### Scenario: An untranslated entry shows no block

- **WHEN** an entry with no stored translation is opened in the reading pane
- **THEN** the header shows the publisher's title and no translation block is
  drawn above the article

#### Scenario: Turning translation off removes the block

- **WHEN** the reader disables translation after translations exist
- **THEN** the reading pane heads the article with no translation block, and
  the header still shows the publisher's title

### Requirement: The list shows new translations without reader action

After a batch stores translations, the application SHALL update the displayed
list in place so the translated text appears without the reader reloading,
switching views, or restarting. It SHALL NOT re-read the list to do so: a
translation changes text and nothing else, so the loaded rows, their order,
their membership, the reader's scroll position, and the entry open in the
reading pane SHALL be left as they are. The queue SHALL run after a refresh the
reader started, after a run only the schedule started, and after another page
of rows is appended to the loaded list, so entries either of those stored or
loaded are translated without further action. Because the queue reaches only
the loaded rows, entries the list has not loaded SHALL wait until they are
loaded rather than being translated ahead of time.

#### Scenario: Fresh entries become translated in place

- **WHEN** a refresh adds English entries and a later batch translates them
- **THEN** the same open list shows the translated titles and excerpts without
  any action by the reader

#### Scenario: A batch does not move the list

- **WHEN** a batch stores translations for rows the reader has loaded, including
  rows far below the top of a scrolled list
- **THEN** no row is added, removed, reordered, or scrolled, and the list is not
  queried again — only the displayed text of the translated rows changes

#### Scenario: A scheduled run's entries translate without reader action

- **WHEN** the schedule's automatic run stores English entries that land inside
  the loaded list and a later batch translates them while the reader is reading
- **THEN** the loaded rows show the translated text, in the order and at the
  position they already held

#### Scenario: A page added by scrolling is translated

- **WHEN** the reader scrolls and another page of rows is appended to the
  loaded list
- **THEN** a later batch translates the newly loaded untranslated rows without
  a refresh, and the list is not queried again to show them

#### Scenario: A fetched backlog clears without further reader action

- **WHEN** the loaded rows hold more eligible entries than one batch carries and
  the reader does nothing afterwards
- **THEN** the cycle keeps running batches — each one merging its rows into the
  list in place — until nothing eligible is left among the loaded rows, with no
  reload of the list and no reader action in between, and a round that produced
  nothing while work was still waiting is retried after a pause rather than
  taken for a finished queue

#### Scenario: A finished queue is not asked again

- **WHEN** a round reports that no eligible entry among the loaded rows is
  waiting
- **THEN** the cycle ends there, without a further provider request, and the
  next round of work happens at the next load or the next page appended

### Requirement: Translations are device-local

Translations SHALL NOT be written to or read from the sync document, and a sync
SHALL NOT remove, replace, or alter stored translations on either
installation.

#### Scenario: A sync leaves translations alone

- **WHEN** an installation holding translations completes a sync with another
  installation
- **THEN** its stored translations are unchanged, and the other installation
  gains none from the document

#### Scenario: Each installation translates for itself

- **WHEN** two installations both have a provider configured
- **THEN** each translates its own library independently, with no translation
  state exchanged between them
