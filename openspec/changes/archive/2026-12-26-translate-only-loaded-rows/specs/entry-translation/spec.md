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

#### Scenario: A repeated fetch costs nothing

- **WHEN** an entry already translated is fetched again by a later refresh
- **THEN** no further provider request is made for it and its stored
  translation is unchanged

#### Scenario: An entry already in Chinese is never sent

- **WHEN** an entry's title and excerpt are predominantly Chinese
- **THEN** it is never sent for translation and lists with its original text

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
