## 1. Language test

- [x] 1.1 Change `is_chinese` to weigh Han characters against Han plus other letters only, keeping the kana/hangul veto and the "no letters is not Chinese" rule, and extend the Han ranges to compatibility ideographs; verify with `cargo test` that the existing detection cases still hold (`chinese_detection_counts_han_and_vetoes_on_other_scripts`)
- [x] 1.2 Add detection cases for the two shapes seen in the library — a Chinese price quote (`金价 $3636.99/盎司 (782.3 元/克)` plus its excerpt) and a Chinese article naming Latin-script products (`Birch and Swinnerton-Dyer`, `GitHub`, `openai/math`) — and verify both read as Chinese while English text with a short Chinese quote does not (`chinese_text_dense_in_numerals_or_latin_names_still_reads_as_chinese`)

## 2. Retiring no-op translations

- [x] 2.1 Add a database query returning the loaded ids that hold a stored translation (id, title, excerpt), documented as the sibling of `translation_candidates` for rows the candidate query has finished with; verify with `translated_entries_finds_stored_pairs_the_candidate_query_has_finished_with` that it returns only rows with a stored `title_zh` among the given ids
- [x] 2.2 Have `select` clear every such row whose text is already Chinese, reporting each as `WrittenTranslation { title_zh: None, excerpt_zh: None }` without selecting it for sending; verify with `a_stored_translation_over_chinese_text_is_retired_without_a_request` (clear reported, no provider request) and `a_numerals_heavy_chinese_entry_is_never_sent`
- [x] 2.3 Verify a round whose only work was retiring translations reports `pending: false`, so the translation cycle stops (`a_stored_translation_over_chinese_text_is_retired_without_a_request` asserts it)

## 3. Verification

- [x] 3.1 Run `cd src-tauri && cargo test` (560 passed) and `npm test` (808 passed) plus `npm run check`, and confirm the whole suite passes
- [x] 3.2 Replay the real library's rows through the new rule: of the 196 rows in `reader.db` holding a translation, only the 3 whose stored translation equals their own title (ids 6409, 7098, 7132 — the two screenshots' entries) read as Chinese; the other 193 English sources stay untouched
- [x] 3.3 Add a jsdom cycle test (`translationCycle.spec.ts`: "drops the translation block when a batch retires a translation") proving a reported clear removes the translation block from the open article and the translated text from the rows in place, without re-reading the list
