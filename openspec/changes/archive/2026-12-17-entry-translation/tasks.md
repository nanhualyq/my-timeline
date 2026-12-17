# Tasks: entry-translation

## 1. Storage

- [x] 1.1 Add `title_zh`, `excerpt_zh`, `zh_src_title`, `zh_src_excerpt` to
      `COLUMN_MIGRATION` and verify with a `cargo test` that opening an
      existing database adds them as `NULL` and an untouched row stays
      untranslated.
- [x] 1.2 Add a regression test proving `upsert_entry` preserves stored
      translations across a re-fetch and that a publisher's title change is
      detectable by comparing `zh_src_title` with the new `title`
      (`cargo test`).
- [x] 1.3 Add the write helper that stores a translation pair and its source
      fingerprint in one statement, and a clear-back-to-`NULL` helper, each
      verified by `cargo test` (`cargo test`).

## 2. Provider configuration

- [x] 2.1 Implement `translation_settings` load/save in `app_meta` following
      the `refresh_settings` pattern, defaulting to disabled with
      `https://openrouter.ai/api/v1` and empty key/model, verified by
      `cargo test` round-trip and default tests.
- [x] 2.2 Expose load/save of the settings (and any validation of an
      incomplete configuration) as invoke commands, verified by building the
      workspace (`cargo build`).
- [x] 2.3 Add the "Translation" tab to `SettingsDialog.vue` — enablement
      switch, base URL, API key, and model inputs, save reported inside the
      dialog, incomplete configuration reported as an error naming the missing
      field — verified by a `npm test` component test for each spec scenario
      and by `npm run check`.

## 3. Queue and batch execution (Rust)

- [x] 3.1 Implement the Chinese-eligibility detection (Han ratio over
      non-whitespace characters in title+excerpt, kana/hangul presence sends)
      with `cargo test` cases: pure Chinese, English, mixed, Japanese,
      symbol-only, and the ambiguous middle erring toward "send".
- [x] 3.2 Implement the candidate query — no translation or changed source,
      not Chinese, unread-or-starred, newest first, bounded — with `cargo test`
      covering every conjunct: translated entries excluded, source-changed
      included, read-unstarred skipped, read-starred included, Chinese
      excluded, and newest-first ordering.
- [x] 3.3 Implement `translate_batch`: select candidates, exclude in-flight
      ids, one bounded JSON-array request through `fetch::post_json`, write
      each result as a pair, return the number of entries written; verify with
      `cargo test` against the existing echo-server pattern, including a
      partial-failure run where written entries keep their translations and
      unwritten ones stay candidates.
- [x] 3.4 Implement prompt construction and strict response parsing so a
      missing or malformed translation leaves the row `NULL` (still
      eligible), and a source found to be already Chinese on a
      retranslation attempt clears the translation back to `NULL`; verify
      both with `cargo test`.
- [x] 3.5 Classify provider failures (retryable 429/402/424 and network
      errors versus configuration 4xx) so retryable ones change nothing and
      configuration errors surface a single notice, verified by `cargo test`.

## 4. Frontend

- [x] 4.1 Add typed `translate_batch` and translation-settings calls to
      `src/api.ts`, verified by `npm run check`.
- [x] 4.2 Wire the cycle in `App.vue` — after every list load, invoke
      `translate_batch` and merge the rows it reports into the loaded window
      and into the open entry, re-reading nothing — with a `npm test`
      (mockIPC) covering "writes are shown without a second list read", "zero
      writes do nothing", "the open entry follows the batch", and "a run only
      the schedule started catches up too".
- [x] 4.3 Show the translated title and excerpt with fallback to the original
      in `EntryList.vue` rows and the reading pane header, with `npm test`
      coverage for translated, untranslated, and mixed-list rows (both fields
      always from the same side).

## 5. Verification

- [x] 5.1 Run the full default set — `npm run check`, `npm test`,
      `cd src-tauri && cargo test` — with all green.
- [x] 5.2 Verify the behavior on the real app over CDP (desktop dev build):
      with a stubbed provider, new English entries in an open list flip to
      Chinese without a reader action, and a repeated refresh issues no
      further provider request (observable at the stub). Verified against the
      dev build on `:9222` with the fixture+stub server on `:8899`: one
      `list_entries` for the whole cycle (the batch's writes cause no second
      read), the stub's counter unchanged across a repeated refresh, and — away
      from the top — `list_window` instead of `list_entries` with the first
      five rows, the row count, and `scrollTop` untouched; back at the top, the
      three arrivals loaded above the window in order. That run found the probe
      row bug recorded in design.md.
- [x] 5.3 Record anything implementation learned that changes the design
      (provider quirks, platform limits) in this change's `design.md`, per
      AGENTS.md.

## 6. A reload starts where the reader is

Found while implementing 4.2: showing a batch's writes by reloading the list
re-anchored the loaded window on the newest row, which is what put entries the
reader had not seen above the row they were reading — and a batch mark sweeps
everything rendered above its row. Folded into this change after the reader
raised it.

- [x] 6.1 Report the rows a batch changed instead of a count: `translate_batch`
      returns `WrittenTranslation`s (clears included) and reports nothing when
      translation was switched off while the request was in flight, verified
      by `cargo test` for the pair, the clear, and the mid-flight switch.
- [x] 6.2 Reload from the loaded window's own first row when the reader is
      away from the top of the list (`list_window`, `db::list_window_from`), and
      from the newest row when they are at it — with `cargo test` for the
      boundary row and its view filter, and `npm test` for "a refresh away from
      the top changes nothing", "the filter still applies deep in the list",
      and "a refresh at the top still shows what arrived".
- [x] 6.3 Load what arrived above the window when the reader returns to the
      top, paging down from the newest row until a batch reaches a row the list
      already holds, inserted in one piece so batches keep their order — with
      `npm test` for a single arrival, for arrivals spanning two batches, and
      for the case where nothing is newer (the response's `hasMore` probe row
      must not be read as an arrival; the bug CDP found).
- [x] 6.4 Record the rule as design decision D7 and delta the
      `entry-list-pagination` and `entry-translation` specs.

## 7. What a batch may carry

Found while choosing a provider: at twenty entries every model tried failed
inside the app's constraints — reasoning blew the 4,096-token budget, larger
models dropped `excerpt_zh`, smaller ones wrote the wrong keys, and most
answers outran the 20 s fetch timeout. D6 carries the measurements.

- [x] 7.1 Shrink `BATCH_SIZE` from 20 to 5, with the measured reasoning in
      its doc comment, and pin the bound with a `cargo test` asserting that one
      request carries exactly the batch size, the rest wait for the next batch,
      nothing is sent twice, and a finished queue asks for nothing at all.

## 8. A fetched backlog clears, in the order it is read

Reported straight after a fresh fetch: five entries translated and the rest
untouched — with scheduled pulling off, nothing ran a second round — and the
five that did translate sat in the middle of the list rather than at its top.

- [x] 8.1 Order candidates by the list's own order (`SORT_KEY`: publication
      time, arrival time as the fallback) instead of arrival time, so the top
      of the list is what gets translated first — with a `cargo test`
      asserting the queue's order is the list's order.
- [x] 8.2 Keep a cycle running while the backend reports work waiting:
      `MAX_BATCH_ROUNDS` (40) as the cap, single-flight across reloads,
      aborting when the reader changes list, merging every round in place —
      with a `npm test` covering "an empty round with nothing pending ends the
      cycle" and that no round re-reads the list.
- [x] 8.3 Report `pending` beside the written rows (`BatchOutcome`), so a
      finished queue and a failed round stop being the same empty answer, and
      retry a failed round `MAX_FAILED_ROUNDS` (3) times with a 3 s pause —
      with `cargo test` asserting `pending` on a refused round, on a round with
      work left over, and `false` on a drained one, plus a `npm test` covering
      the retry itself. Found by a reader hitting it: one transient failure
      ended the cycle and stranded the rest of a freshly fetched feed.

## 9. The article is headed with its translation

Asked for while judging a translation: the reading pane put the translation in
its header and showed no original excerpt anywhere, so there was nothing to
compare the model's work against.

- [x] 9.1 Carry the original excerpt with the full entry (`EntryDto`,
      `get_entry`, `api.ts`), keep the publisher's title in the header, and
      head the article's own content with the pair — translated title,
      translated excerpt, original excerpt in grey — drawn only when a
      translation exists. Verified by `cargo test`, `npm run check`, and
      `npm test`: the pair when a translation exists, no block when it does
      not, and the header's title unchanged either way.
