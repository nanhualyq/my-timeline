## Context

Today `translate_batch()` takes no arguments and
`db::translation_candidates(conn)` selects from the whole `entries` table with
one predicate:

```sql
WHERE (title_zh IS NULL OR zh_src_title IS NOT title OR zh_src_excerpt IS NOT excerpt)
  AND (is_read = 0 OR is_starred = 1)
ORDER BY COALESCE(published_at, created_at) DESC, id DESC
```

The frontend drives it: `runTranslationCycle()` (`src/App.vue`) loops up to
`MAX_BATCH_ROUNDS = 40` rounds of `BATCH_SIZE = 5` entries whenever `pending`
is true, so one list load can spend 200 entries' worth of provider calls while
the list shows `PAGE_SIZE = 50` rows. The list is a scope (`All`, `Feed`,
`Folder`, `Starred`) crossed with a view (`all`, `unread`; `Starred` pins the
view to `all`), and the scope filter lives in `db::filter_conditions` — the
queue never consults it.

## Goals / Non-Goals

**Goals:**

- Provider requests only ever cover entries the reader can see: the rows the
  list has loaded, plus the open entry.
- No scope or view logic duplicated in the translation queue.
- The read rule keeps a visible list reading in Chinese: a read row from today
  is translated.

**Non-Goals:**

- Translating on viewport visibility (intersection) instead of the loaded
  window — scrolling would then fire requests both ways, and rows already
  loaded would flip languages as they scroll past.
- Translating entries the list has not loaded "for later".
- Changing batch size, prompt, provider shape, or the in-place merge rule.

## Decisions

### D1: The frontend passes the ids; the queue never guesses what is on screen

The loaded window is frontend state (`entries.value`), and the reading pane's
open entry (`selectedEntryId`) is too. So the cycle sends
`ids = [...entries.value.map(r => r.id), selectedEntryId]` with each
`translate_batch` call, and the query adds `id IN (…)` to its predicate.

*Alternatives rejected:*

- **Pass scope + view and reuse `filter_conditions` in the queue.** That makes
  the backend re-derive the list (four scopes crossed with two views, plus the
  `Starred` view pinning) and still translates beyond the loaded window: 300
  unread entries with 50 loaded would send all 300. It also has to be kept in
  step with `list_rows` forever.
- **A translation "window" cursor on the backend** (e.g. same `after` cursor the
  list used). The ids are already on the wire-worth of state the frontend holds,
  and a cursor would still miss the open entry and the re-anchored reload cases.

The ids are taken fresh from `entries.value` at the top of **each round**, not
once per cycle, so a page appended by scrolling while the cycle is running
joins it.

With no ids (empty list, nothing open) the frontend does not call at all, and
the command also short-circuits on an empty set — "nothing loaded, nothing
sent" holds on both sides.

*Size:* a loaded window is a handful of pages, so the `IN` list is in the low
hundreds at most, far under SQLite's 32766-parameter ceiling. No chunking is
added for that.

### D2: The read rule gains a same-day exception, in SQL

The predicate becomes:

```sql
WHERE id IN (…)
  AND (title_zh IS NULL OR zh_src_title IS NOT title OR zh_src_excerpt IS NOT excerpt)
  AND (is_read = 0 OR is_starred = 1
       OR date(COALESCE(CASE WHEN published_at >= '2000-01-01' THEN published_at END,
                        created_at), 'localtime')
          = date('now', 'localtime'))
```

The day compared is the *list's* day: the same `COALESCE(published_at,
created_at)` the list sorts by, with the same `>= '2000-01-01'` plausibility
floor `ENTRY_AGE_EXPR` uses (a bogus `published_at` of `1970-…` must not turn a
today row into a not-today one), normalized to the reader's local date with
SQLite's `localtime` — matching the dates the frontend formats with
`toLocaleDateString()`. The day is decided in SQL, not in Rust, so the rule
stays one predicate over row state (D1 of the original design) and is testable
in `db.rs` with `datetime('now')` / `datetime('now', '-2 days')` rows.

Why keep the rule at all once the loaded rows bound the set: a long-scrolled
list mixes today's rows with a feed's older archive; translating a read row
from last week is a request spent on something the reader is demonstrably done
with. Today's read rows stay in, because that is what a refreshed list is
mostly made of — the reader reads a few, the rest still needs to read in
Chinese.

### D3: `pending` is scoped to the set that was asked about

`select` returns `more = true` only when a candidate in the given id set was
left over past `BATCH_SIZE`; the id set is the whole universe of the call. So
`pending: true` now means "these loaded rows still have work", not "the library
has work", and the cycle ends when the loaded window is done.

The frontend's round cap drops its fixed library-backlog meaning: each
successful round writes at least one row of the set, so the cycle cannot
usefully run more rounds than there are ids. The cap becomes
`max(1, ids.length)` per cycle, with `MAX_FAILED_ROUNDS` unchanged as the brake
on rounds that write nothing.

### D4: The cycle also runs when a page is appended

`loadMore()` (`src/App.vue`) appends rows to `entries.value`; today nothing
re-asks the queue afterwards, so the newly loaded rows would stay original until
the next refresh. `loadMore()` ends by calling `runTranslationCycle()` (guarded
by the existing `cycling` latch and `generation` check). Nothing about the
in-place merge changes: appended rows are rows already in `entries.value` by the
time a batch reports them.

### D5: The reading pane's open entry rides along

`selectedEntryId` is added to the id set even when it is not among the loaded
rows (a cursor that walked off the window, or an entry opened from a list that
has since been reloaded). The reading pane draws the translation block at the
top of the article, so the entry *is* content the reader is looking at; the
cost is at most one extra entry per batch.

## Notes from implementation

- The jsdom fake backend (`src/__tests__/fakeBackend.ts`) stays permissive about
  the `ids` argument: it records the ids so a test can assert what was sent, but
  does not filter its scripted writes by them. Some cycle tests script a write
  for a row the loaded window does not hold (e.g. a read row in the unread
  view); filtering there would turn those rounds into empty ones. The id bound
  itself is therefore pinned on the Rust side (`an_entry_outside_the_loaded_window_is_never_sent`,
  `nothing_loaded_sends_nothing`, `translation_candidates_select_by_state_not_by_events`).
- The same-day read rule compares local dates on both sides (`date(…,
  'localtime') = date('now', 'localtime')`), so the tests are stable in any
  timezone with rows stamped `datetime('now')` and `datetime('now', '-2 days')`
  — no clock or zone stubbing needed.
