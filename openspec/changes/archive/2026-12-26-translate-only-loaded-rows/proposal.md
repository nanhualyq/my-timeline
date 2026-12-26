## Why

The translation queue selects candidates from the whole library, so a list load
spends provider requests on entries the reader cannot see — other feeds and
folders than the one selected, and everything below the loaded window. A cycle
can drain up to 200 entries per load while the list shows 50, and switching to
one feed still pays for every unread entry in the library. Translation should
follow what is actually on screen.

## What Changes

- The translation queue takes the entry ids the list has loaded (the loaded
  window, not the viewport) and translates only those; the current open entry
  is included so the reading pane's translation block can fill in.
- Selection no longer walks the whole table: with no loaded rows there is
  nothing to translate and no provider request.
- The read rule is kept but grants today's entries: a read entry is still
  translated when it is starred or when it is the reader's current day
  (the day the list sorts it under is today), so a list that mixes read and
  unread rows from today still reads in Chinese, while an older read row keeps
  its original.
- Loading another page of the list runs the cycle too, so rows that arrive by
  scrolling are translated without a refresh.
- The per-cycle round cap is derived from the size of the loaded window rather
  than assuming a library-wide backlog.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `entry-translation`: candidate selection is bounded by the rows the list has
  loaded; the read/star eligibility rule gains a same-day exception; the cycle
  is re-run when more rows are loaded.

## Impact

- `src-tauri/src/db.rs`: `translation_candidates` takes the id set and applies
  the same-day read rule.
- `src-tauri/src/translate.rs`: `select` / `translate_batch` take the ids;
  `pending` counts only that set.
- `src-tauri/src/lib.rs`: the `translate_batch` command gains an `ids`
  argument.
- `src/api.ts`, `src/App.vue`: the cycle sends the loaded row ids (plus the open
  entry), and runs after a page is appended.
