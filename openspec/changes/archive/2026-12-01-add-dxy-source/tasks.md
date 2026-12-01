## 1. The `dxy` source's URL space

- [x] 1.1 Add `src-tauri/src/sources/dxy.rs` with `struct Dxy` implementing `name() = "dxy"`, `paths() = ["articles"]`, and `canonical_path` that trims slashes, folds case, and accepts only `articles`. Verify: `cd src-tauri && cargo test sources` shows `timeline://dxy/articles` resolving, `timeline://DXY/Articles` resolving to the same `Resolved.url`, and `timeline://dxy/health` refused with the message naming `articles`.
- [x] 1.2 Register the source in `sources::SOURCES` next to `BBC` and `DOUBAN`. Verify: the existing test that asserts the unknown-source error names every source this build has now passes with `dxy` added to its expected list, and `resolve("timeline://dxy/articles")` is covered by a new test in `sources/mod.rs`.

## 2. Finding the payload in the page

- [x] 2.1 Write `payload(html: &str) -> Result<&str, String>`: locate `window.$$data=`, then scan forward tracking brace depth, string state, and backslash escapes, and return the slice up to the matching `}`. Verify: a test over a fixture whose `content_brief` contains `{`, `}`, and `\"` inside a string asserts the extracted slice parses as JSON, and that a naive depth-only scan of the same fixture would stop early — record that assertion so the string handling cannot be dropped as "dead code".
- [x] 2.2 Write `parse_list(bytes: &[u8]) -> Result<Vec<Article>, String>` on top of 2.1 plus `serde_json`, with `Article { id, title, cover, cover_small, content_brief }` and every field but `id` optional. Verify: a fixture captured from a real page yields ten articles with the expected first title and cover; a 564-byte nginx `429` page yields an `Err` whose message says the page carried no article list; a payload whose `list.items` is `[]` yields an empty `Vec`, not an error.
- [x] 2.3 Confirm the fixture is a captured page, not a hand-written one, and trim it to the `$$data` script so the test does not carry 26 KB of markup. Verify: the trimmed fixture still parses through 2.2, and a diff of the fixture against a freshly fetched page shows only markup removal.

## 3. Mapping the list to entries

- [x] 3.1 Build entries through `fetch::finish_entry` with `guid` and `link` both `https://dxy.com/article/<id>`, `published_at: None`, `declared_cover` from `cover`, no summary, and a body of `<img src=cover alt=title>` followed by `<p>brief</p>`, escaping title and brief as `douban.rs` does. Verify: a test asserts the guid, the link, `published_at == None`, a non-empty `image_url`, and that the body contains the cover URL and the brief.
- [x] 3.2 Title the collection `丁香医生 - 科普文章` and set `site_url` to `https://dxy.com/articles`. Verify: a test asserts both.
- [x] 3.3 Test the identity rule over the fixture: feed the same article twice at two different list positions and assert one guid, and assert the guid does not depend on the position or on the host the list happens to link to. Verify: the test fails if the guid is built from the list's `href` instead of the id.

## 4. Collecting

- [x] 4.1 Implement `collect` as one `fetch::fetch_bytes("https://dxy.com/articles")` followed by `parse_list`, with `upstream_url()` as a separate pure function so a wrong URL is catchable without the network. Verify: a test asserts the exact upstream URL, as `bbc.rs` does for its publisher feed; `cargo test dxy` passes.
- [x] 4.2 Make a non-2xx response surface as a `FetchError` carrying its status and a page without a list surface as an error naming what came back — never as a successful empty collection. Verify: a test over the `429` fixture asserts the error path, and a test over an empty-`items` fixture asserts `Ok` with zero entries; `grep` the source for `502` returns nothing.

## 5. Verification in the real app

- [x] 5.1 Run both suites. Verify: `cd src-tauri && cargo test` and `npm run check` are green.
- [x] 5.2 In the running dev app, driven over CDP as described in `AGENTS.md`, add `timeline://dxy/articles` and read the DOM back. Verify: the sidebar gains `丁香医生 - 科普文章`, the list holds the ten articles the live page returns, every row links to `https://dxy.com/article/<id>`, and no error notice appears.
- [x] 5.3 In the same session, refresh twice and diff the entry rows. Verify: the refresh summary reports the subscription fetched and not failed, and the second refresh adds no rows — the count is unchanged and the read marks survive.
- [x] 5.4 Unsubscribe the `https://my-rsshub-dun-one.vercel.app/dxy?token=…` subscription and refresh. Verify: the sidebar has no entry carrying `HTTP 502 Bad Gateway`, and the refresh summary names no failure.
- [x] 5.5 Re-read `design.md` against what was actually built and record anything the implementation learned that changes it — the real payload's field set, whether `cover` is ever empty, how a refusal page actually reads. Verify: `design.md`'s Decisions and Risks agree with the code, and a change to the shipped behaviour is written there and not only in a code comment.
