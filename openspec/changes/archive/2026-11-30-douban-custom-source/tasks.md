## 1. Fetching with headers

- [x] 1.1 Add `fetch::fetch_bytes_with(url, headers)` and make `fetch_bytes(url)` delegate with no extra headers, so the timeout, user agent, and status-to-`FetchError` rule stay in one place. Verify: `cd src-tauri && cargo test fetch` passes unchanged, and `cargo clippy` reports no unused-parameter warnings.
- [x] 1.2 Test that the extra headers reach the wire, using a local server in `fetch.rs`'s tests that echoes the request head it received (the one in `reader.rs` answers by path and cannot show a header). Verify: the new test fails when the header is dropped from `fetch_bytes_with`.

## 2. The `douban` source's URL space

- [x] 2.1 Implement `Douban::canonical_path` over the grammar `<collection>[/<min>]` with `collection` in `movie_hot`, `tv_hot`, `movie_showing` and `min` from 0 to 10 with at most one decimal. Verify: a table test asserts `movie_hot/8.0` → `movie_hot/8`, `movie_hot/08` → `movie_hot/8`, `movie_hot/8.50` → `movie_hot/8.5`, `movie_hot/0` → `movie_hot`, `TV_HOT/9` → `tv_hot/9`, and `None` for `movie_hot/11`, `movie_hot/8.55`, `movie_hot/recent`, `movie_hot/-1`, `movies`.
- [x] 2.2 Add `Source::path_help` with the default `paths().join(", ")` and use it in `sources::resolve`'s unknown-path message; override it in `Douban`. Verify: `cargo test sources` shows the BBC message unchanged and the Douban message naming the range, and `timeline://douban/movie_hot/11` is refused with a message stating zero to ten with at most one decimal.

## 3. Collecting a list

- [x] 3.1 Write `upstream_url(collection)` as a pure function building the `rexxar` items URL with `start=0&count=50`. Verify: a test asserts the exact URL for all three collections, as `bbc.rs` does for its publisher feed URLs.
- [x] 3.2 Model the item with optional fields and the fallbacks from `design.md` (`cover.url | pic.large`, `info | card_subtitle`, `episodes_info`, `rating.value`) and parse with `serde_json`. Verify: fixture tests over one trimmed payload of each shape — a movie item yields a cover from `cover.url`, a TV item yields a cover from `pic.large` and an info line from `card_subtitle`.
- [x] 3.3 Build entries through `fetch::finish_entry`: `guid` and `link` are `https://movie.douban.com/subject/<id>/`, `published_at` is `None`, and the body is the cover `<img>` plus one line per available field. Verify: a test asserts the guid, the link, a non-empty `image_url` derived from the body, and `published_at == None`.
- [x] 3.4 Filter by the canonical path's minimum rating, treating an item with no rating as not meeting any minimum above zero. Verify: against the fixture, `movie_hot/8` yields exactly the expected subset and `movie_hot` yields every item.
- [x] 3.5 Title each collection as `豆瓣电影 - 最近热门电影` / `…最近热门电视剧` / `…正在热映`, appending `（评分 ≥ <min>）` when a minimum was given. Verify: a test asserts the three plain titles and one suffixed title.
- [x] 3.6 Wire `collect` to `upstream_url` + `fetch_bytes_with` with `Referer: https://m.douban.com/movie/` and `Accept: application/json`, returning an empty `ParsedFeed` rather than an error when the filter leaves nothing. Verify: `cargo test douban` passes; the network path itself is exercised in task 5.2.

## 4. Registration and docs

- [x] 4.1 Register the source in `sources::SOURCES` and add `pub mod douban;`. Verify: `cargo test sources` passes, and `resolve("timeline://douban/tv_hot")` returns the canonical URL in a test while the unknown-source error now names `douban` among the provided sources.
- [x] 4.2 Re-read `design.md` against what was actually built and record anything the implementation learned that changes it (a fixture shape that differs, a field that is missing, a path the grammar could not express). Verify: `design.md` and the code agree on the grammar table, the field fallbacks, and the empty-collection rule.

## 5. Verification in the real app

- [x] 5.1 Run the whole Rust suite and the frontend check. Verify: `cd src-tauri && cargo test` and `npm run check` are both green.
- [x] 5.2 In the running dev app, driven over CDP as described in `AGENTS.md`, add `timeline://douban/movie_hot/8` and read the DOM back. Verified: the sidebar gains `豆瓣电影 - 最近热门电影（评分 ≥ 8）`, the list holds the 9 entries the live endpoint returns for that minimum, and every one of them is stored with its poster in `image_url` — the rows do not render a thumbnail, for the reason recorded under Risks in `design.md`. Then add `timeline://douban/movie_hot/9`. Verified: accepted, an empty subscription, and no error notice.
- [x] 5.3 Over the same CDP session, add `timeline://douban/tv_hot/9` and then `timeline://douban/tv_hot/9.0`. Verified: the second add selects the existing subscription instead of creating a second one, the TV entry carries the poster Douban publishes for the series in `image_url`, and the row does not render it — same `ERR_BLOCKED_BY_ORB` cause, recorded under Risks in `design.md`.
- [ ] 5.4 Migrate the three subscriptions: add `movie_hot/8`, `tv_hot/9`, `movie_showing` (no threshold), then unsubscribe the `my-rsshub` URLs. Verify: a manual full refresh ends with a summary reporting every remaining subscription fetched and none failed.
