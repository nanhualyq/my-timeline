# Tasks — `timeline://cdt/news`

## 1. Fixture

- [x] 1.1 Write `src-tauri/testdata/cdt-feed.xml` — the 2026-12-18 capture of
      `https://chinadigitaltimes.net/chinese/feed` trimmed to three items: one
      carrying the card and a `<description>`, one carrying neither (the
      `每日一语` shape), and one carrying a card with an empty `<description>`
      (written by hand, so the snippet-ordering rule has a test that fails if
      the strip ever moves after `finish_entry`). Verify: the file parses as
      RSS and the fixture tests in 3.2 read exactly those three items.

## 2. Ingest hook (`src-tauri/src/fetch.rs`)

- [x] 2.1 Add `parse_feed_with(bytes, rewrite)`, applying `rewrite` to an
      entry's content and its summary before `finish_entry` derives the
      snippet, the cover and the sanitised body, and reduce `parse_feed` to it
      with the identity rewrite. Verify: a new unit test shows a rewrite
      changing the stored snippet (an entry whose content carries a marker
      yields a snippet without it, and one with an empty `<description>` too),
      while every existing `fetch.rs` test still passes unchanged.

## 3. The source (`src-tauri/src/sources/cdt.rs`)

- [x] 3.1 Implement `Cdt`: `name() = "cdt"`, `paths() = ["news"]`,
      `canonical_path` folding case and trimming slashes, `collect` reading
      `https://chinadigitaltimes.net/chinese/feed` through `fetch_bytes` and
      `parse_feed_with` with the archive-card rule of design.md decision 3
      (fast path on the marker, exact-text element, climb while the ancestor's
      text equals the block's, never past the fragment container, detach).
      Verify: unit tests for the climb, for the fast path returning the input
      string unchanged, and for a reworded title leaving the body as published.
- [x] 3.2 Fixture tests against `testdata/cdt-feed.xml`: the card-bearing body
      carries no `CDT 档案卡`, no `版权说明` line and no empty wrapper left
      behind; the card-free body equals `sanitize::entry_html` of the
      fixture's own content byte for byte; the entry with an empty
      `<description>` gets a snippet opening with the article's own text;
      every entry keeps the publisher's GUID as identity, its article link and
      its `pubDate`. Verify: `cargo test sources::cdt`.
- [x] 3.3 Store round trip: `fetch::store_feed` on the fixture twice reports
      `new_entries` the second time as 0 and leaves a read mark on the first
      entry intact. Verify: the test passes.
- [x] 3.4 Add the `#[ignore]` live test `cdt_live`: the feed answers, every
      collected body is free of the marker, and no snippet opens with
      `标题：` — the tripwire for a publisher rewording the card. Verify:
      `cargo test -- --ignored cdt_live` on a machine that reaches the
      publisher (explicit run only; the default suite stays offline).

## 4. Registration (`src-tauri/src/sources/mod.rs`)

- [x] 4.1 Add the static, the line in the non-test and test source lists, and
      the `cdt` entry in `the_unknown_source_error_names_every_source_this_build_has`.
      Verify: `cargo test` — including `every_offered_url_is_one_this_build_accepts_unchanged`
      and `the_offers_are_exactly_the_paths_the_names_this_build_has`, which
      pick `timeline://cdt/news` up from the registry with no second edit.
- [x] 4.2 Add `a_cdt_news_url_resolves_to_its_canonical_form` alongside the
      other sources' resolve tests (`timeline://CDT/News` canonicalises to
      `timeline://cdt/news`). Verify: `cargo test sources::mod`.

## 5. Verification

- [x] 5.1 `cd src-tauri && cargo test` — the whole Rust suite green.
- [x] 5.2 `npm run check` and `npm test` — no frontend change, both still
      green (the default set).
- [x] 5.3 On a running dev build (`WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222 npm run dev`),
      add `timeline://cdt/news` through the dialog, refresh, and open a
      collected entry over CDP: the reading pane's text contains neither
      `档案卡` nor `版权说明`, the row snippet opens with the article's own
      text, and the suggestion list offered the URL before it was typed.
- [x] 5.4 Record in this change's `design.md` anything the implementation
      learned that changes the design (a measurement, a platform limit), and
      tick the boxes above as work lands — per `AGENTS.md`.