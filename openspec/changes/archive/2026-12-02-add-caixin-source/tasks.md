## 1. The `caixin` source's URL space

- [x] 1.1 Add `src-tauri/src/sources/caixin.rs` with `struct Caixin` implementing `name() = "caixin"`, `paths() = ["news"]`, and `canonical_path` that trims slashes, folds case, and accepts only `news`. Verify: `cd src-tauri && cargo test sources` shows `timeline://caixin/news` resolving, `timeline://CAIXIN/News` resolving to the same `Resolved.url`, and `timeline://caixin/photos` refused with a message naming `news`.
- [x] 1.2 Register the source in `sources::SOURCES` next to `DXY` and add `caixin` to the tests in `sources/mod.rs` that name what this build provides. Verify: `cargo test sources` passes, and `suggestions()` contains `timeline://caixin/news`.

## 2. Reading the two lists

- [x] 2.1 Capture today's responses (`subject=100589266&count=50`, `subject=101117089&count=10`) and trim each to the items the tests assert on, keeping the envelope's fields; write `src-tauri/testdata/caixin-news.json` and `caixin-photos.json`. Verify: the trimmed files still parse as JSON, and `caixin-news.json` still holds `102511037` (the reported entry) and at least one item stamped later in the day than any plausible collection clock.
- [x] 2.2 Write `parse_list(bytes: &[u8], which: &str) -> Result<Vec<Item>, String>` mapping `datas[]` with `Item { nid, desc, summ, link, time, pict }`, every field but `nid`/`link` optional, and distinguishing the three outcomes: no `datas` key → error naming the list and what came back, `datas: []` → empty `Vec`, items → the collection. Verify: a fixture yields the expected first title and link; a `{"code":400,…}` payload yields an `Err` whose message names the list; a `{"datas":[]}` payload yields an empty `Vec`, not an error.
- [x] 2.3 Add the two upstream URLs as pure functions (`text_list_url()`, `photo_list_url()`) so a wrong URL is catchable without the network. Verify: a test asserts both URLs verbatim, including `subject=100589266` / `subject=101117089` and the counts.

## 3. The time rule

- [x] 3.1 Write `published_at(time: &str) -> Option<String>`: parse `%Y-%m-%d %H:%M:%S` naive, attach `+08:00`, convert to UTC, and format RFC3339 (`2026-12-02T10:08:52+00:00`). Verify: a test on `2026-12-02 18:08:52` asserts exactly that string, and a test that no argument makes the function consult the current clock (the same input at two different "now"s gives one answer).
- [x] 3.2 Return `None` for an absent, empty, or unparseable time, and never substitute the collection time. Verify: `published_at("")`, `published_at("昨天 18:08")`, and `published_at("2026-12-02")` are all `None`, and a stored entry built from one of them carries `published_at == None` so the store dates it by arrival.

## 4. Mapping items to entries

- [x] 4.1 Build entries through `fetch::finish_entry` with `guid` and `link` both the item's `link`, `title` from `desc`, `summary_html` from `summ`, `body_html` of `<img src=first image alt=title>` followed by `<p>summ</p>` (both escaped), `declared_cover` from `pict.imgs[0].url`, and `published_at` from 3.1. Verify: a test asserts guid, link, a non-empty excerpt, `image_url == Some(first image)`, and that the body contains the cover URL and the abstract.
- [x] 4.2 Drop an item with no `link` rather than storing an entry with no identity. Verify: a fixture item with `link: ""` is absent from the collection while the rest survive.
- [x] 4.3 Title the collection `财新网 - 首页新闻` and set `site_url` to `https://www.caixin.com/`. Verify: a test asserts both.
- [x] 4.4 Merge the two lists into one collection, de-duplicating by identity, and hand the result to the store unsorted-by-position. Verify: a test that feeds an item present in both fixtures asserts one entry for it, and that the count equals the union.

## 5. Collecting

- [x] 5.1 Implement `collect` as two `fetch::fetch_bytes` calls followed by 2.2 and 4.4; a failure in either names the list it was (`caixin's news list: …` / `caixin's photo list: …`) and fails the collection. Verify: `cargo test caixin` passes, and `grep` the source for `502` returns nothing (a status is passed through, not replaced).
- [x] 5.2 Keep the "no list" and "empty list" outcomes distinguishable in `collect` itself, not only in the parser. Verify: a test over a payload without `datas` asserts the collection errors, and one over `{"datas":[]}` for both lists asserts `Ok` with zero entries.

## 6. Verification in the real app

- [x] 6.1 Run both suites. Verify: `cd src-tauri && cargo test` and `npm run check` are green.
- [x] 6.2 In the running dev app, driven over CDP as described in `AGENTS.md`, add `timeline://caixin/news` and read the DOM back. Verify: the sidebar gains `财新网 - 首页新闻`, the list holds the live items, every row shows an abstract, cover-bearing rows show their cover, and no error notice appears.
- [x] 6.3 Check the reported entry's date in the database of that run. Verify: `select published_at from entries where guid like '%102511037%'` is `2026-12-02T10:08:52+00:00` and `substr(published_at,1,10)` is `2026-12-02` — not `2025-12-02`.
- [x] 6.4 Mark that entry read and refresh the view. Verify: `select day, read, read_ctr from sync_marks where guid like '%102511037%'` has a row with `day = 2026-12-02`, i.e. inside the sharing window, and a second refresh adds no rows.
- [x] 6.5 In the same session, collect twice and diff the entry rows. Verify: the second collection adds no rows, the read mark survives, and the refresh summary reports the subscription fetched and not failed.
- [ ] 6.6 Remove the `https://my-rsshub…/caixin?token=…` subscription by hand and refresh. Verify: the sidebar has one 财新 row, the refresh summary names no failure, and the old subscription's 25 misdated entries are gone with it.
  - **Not done, and deliberately so:** the removal belongs to the reader's release library, and the phone has not been given a build with this source yet. Deleting the old subscription now would leave the phone with no 财新 subscription at all until it is upgraded, which is worse than a feed with wrong dates. The mechanics (`removeFeed` → entries cascade, no refresh failure) are covered by `deleting_feed_cascades_to_entries` and by the dev library's own subscriptions.
- [x] 6.7 Re-read `design.md` against what was actually built and record anything the implementation learned that changes it — the real field set, whether `pict` is ever empty in a way the body must handle, how a refusal reads. Verify: `design.md`'s Decisions and Risks agree with the code, and a change to the shipped behavior is written there and not only in a code comment.
