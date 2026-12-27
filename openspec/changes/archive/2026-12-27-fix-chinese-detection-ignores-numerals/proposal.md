## Why

The language test that keeps already-Chinese entries out of the translation
queue counts every non-whitespace character against the Han characters, so a
Chinese entry that is dense in digits, currency symbols or Latin proper nouns
falls under the Chinese threshold and is sent to the provider anyway. The model
obeys its prompt ("if an item is already in Simplified Chinese, copy its text
unchanged") and the reader gets a stored translation identical to the original:
in the reading pane the translated excerpt and the grey original excerpt are the
same line, printed twice, for an entry that never needed translating at all.

## What Changes

- Language eligibility judges Chinese on the characters that carry a language —
  Han against Han plus other letters — so digits, punctuation, currency symbols
  and emoji no longer count as evidence of English. Kana and hangul keep their
  veto; a text with no letters at all is still sent.
- A stored translation whose entry's current text is already Chinese is retired
  on the next batch that sees the row loaded, and the clear is reported so the
  list and the reading pane drop the translation block in place. Without this
  the entries already spoilt by the old test keep their no-op translation
  forever: they are no longer candidates (their fingerprint matches), so the
  existing clear-on-Chinese-source path never reaches them.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `entry-translation`: what counts as already Chinese is defined on letters
  alone, with scenarios for numeral-heavy and Latin-name-heavy Chinese entries;
  a stored translation over text that needs none is dropped instead of kept.

## Impact

- `src-tauri/src/translate.rs`: `is_chinese` stops counting non-letter
  characters; `select` gains a pass that retires stored translations whose
  source is Chinese, reported through `written`.
- `src-tauri/src/db.rs`: a query for the loaded rows that hold a translation,
  so the retirement pass can see rows the candidate query has already finished
  with.
- No API, schema, sync or frontend changes: clearing a translation is already
  reported as an entry in `written` with `title_zh: null` and the list already merges
  that in place.
