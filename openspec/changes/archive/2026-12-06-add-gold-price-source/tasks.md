## 1. Source module

- [x] 1.1 Create `src-tauri/src/sources/gold.rs` implementing `Source` with
  `name = "gold-price"`, `paths = ["new"]`, and a `canonical_path` that accepts
  only `new` (case-folded, slash-trimmed, as `dxy` does); verify with a unit
  test that `new`, `/New/` canonicalise and that `today`, `spot`, and `""` are
  refused
- [x] 1.2 Implement collection: two `fetch::fetch_bytes` GETs to
  `api.gold-api.com/price/XAU` and `/price/XAU/CNY`, both required; verify
  with a unit test that a failure of either request surfaces its `FetchError`
  (status travels in the message)
- [x] 1.3 Parse both answers with `serde` (fields `price`, `updatedAt`,
  `currency`); verify with unit tests that a 200 body missing `price` or
  `updatedAt` yields a failure message naming the missing field (design D5),
  not an empty collection
- [x] 1.4 Build the entry: `guid` = `timeline://gold-price/new/<updatedAt>`,
  `published_at` = `updatedAt`, `link` =
  `https://finance.sina.com.cn/futures/quotes/GC.shtml`, no image; verify with
  a unit test asserting all four fields from a fixed fixture pair
- [x] 1.5 Build the title `金价 $<usd> (<cny/31.1034768> 元/克)` (escape via
  the shared `escape` helper pattern); verify with a unit test that a USD
  `3795.15` / CNY `25373.99` fixture produces a title stating `3795.15` and
  `815.8` with both units named
- [x] 1.6 Assemble `ParsedFeed` (title naming gold spot, `site_url` = the
  API's XAU endpoint) with exactly one entry; verify with a unit test that the
  feed carries one entry per fixture reading

## 2. Registry wiring

- [x] 2.1 Add `static GOLD: gold::Gold = gold::Gold;` and include it in the
  non-test and test `SOURCES` slices in `src-tauri/src/sources/mod.rs`;
  verify with `cargo test` that the existing registry tests pass unchanged
  (`every_offered_url_is_one_this_build_accepts_unchanged`,
  `the_offers_are_exactly_the_paths_the_names_this_build_has`)
- [x] 2.2 Extend the unknown-source test's name list with `gold-price` and add
  a resolve test asserting `timeline://gold-price/new` resolves to itself
  canonically; verify with `cargo test`
- [x] 2.3 Check the suggestion surfaced to the frontend:
  `suggestions()` contains `timeline://gold-price/new`; verify with the
  existing `src/__tests__/sourceSuggestions.spec.ts` pattern (extend its
  expected list) and `npm test`

## 3. Behavioral tests against the spec

- [x] 3.1 Same-reading re-collection: store a fixture reading, re-store the
  identical fixture, assert `new_entries == 0`, row count unchanged, read
  state preserved (spec scenario "Collecting the same reading again adds
  nothing"); verify with `cargo test`
- [x] 3.2 Later reading is a new entry: store fixture A (`updatedAt`
  `08:41:48Z`), then fixture B (`09:00:00Z`), assert two rows, earlier row's
  price unchanged; verify with `cargo test`
- [x] 3.3 Same `updatedAt` from two "installations" = one guid: store the same
  fixture under two in-memory DBs, assert both derive the identical guid so
  marks can pair (spec scenario "Two installations collecting one reading
  share it"); verify with `cargo test`
- [x] 3.4 Unchanged price with later `updatedAt` still adds a row (spec
  scenario "A reading whose price did not change is still a reading"); verify
  with `cargo test`
- [x] 3.5 Interval change re-keys nothing: store readings, then assert guid
  strings contain only the API stamp — no date/local-clock component — by
  construction and with an explicit test on the guid format; verify with
  `cargo test`

## 4. End-to-end verification

- [x] 4.1 `cd src-tauri && cargo test` passes in full (all sources plus the
  new module)
- [x] 4.2 `npm run check` and `npm test` pass (no frontend change expected;
  the suggestion test from 2.3 is the only edit)
- [x] 4.3 Live probe against the real API from a scratch test or one-off
  `curl` reproduction of the collection path: both endpoints answer, the
  parsed numbers land in the title as expected (marked as a network test that
  must not be part of the default suite — fixtures only, per the repo's
  "a test that reached the internet is a test that fails in a train" rule)
- [x] 4.4 Optional manual check on the real app: add
  `timeline://gold-price/new`, confirm the sidebar entry, one reading row with
  title/time/link, and a second refresh within the same `updatedAt` adds no
  row
