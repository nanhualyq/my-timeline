## 1. Fixtures

- [x] 1.1 Capture, unedited and dated, an author's blog page carrying `window.authorId` / `window.authorName` and the matching post-list JSON into `src-tauri/testdata/`, and add a test that includes them and asserts the author id, the author name, and the number of posts they carry. Verify: `cargo test` reads both fixtures through `include_str!` and the assertions pass.
- [x] 1.2 Capture the answer for an address that is not an author's blog (a page with no `window.authorId`) as a fixture, and a payload carrying no item list. Verify: a test asserts both are rejected for the reasons the spec names.

## 2. Path resolution

- [x] 2.1 Extend `canonical_path` in `src-tauri/src/sources/caixin.rs` to accept `blog/<slug>` with the slug folded to lowercase and validated character by character as a domain label, refusing `blog`, `blog/a/b`, and a label that is not one. Verify: unit tests cover each accepted and refused spelling, including `BLOG/Wuxiaobo` canonicalising to `blog/wuxiaobo`.
- [x] 2.2 Override `path_help` so a refusal reads `news, blog/<author-slug>`, and add the resolution tests in `src-tauri/src/sources/mod.rs`. Verify: `cargo test` — `resolve("timeline://caixin/blog/wuxiaobo")` yields `timeline://caixin/blog/wuxiaobo`, a refused path names both the `news` path and the blog shape, and the existing test that every offered URL resolves unchanged still passes with `blog` absent from the offers.

## 3. Collection

- [x] 3.1 Implement author resolution: GET `https://<slug>.blog.caixin.com/` with the app's own user agent, take `window.authorId` and `window.authorName` from it, and fail with a message naming the slug when the page carries no author id. Verify: tests against the fixtures of 1.1 and 1.2 show the id and name extracted, and the absent case failing with the slug in the message rather than producing entries.
- [x] 3.2 Implement the post-list read: build `https://blog.caixin.com/blog-api/post/posts?page=1&size=20&authorId=…&sort=publishTime&direction=DESC`, parse the payload so that a body with no item list is a failure naming it and a list carrying no items is a success with no entries, and read nothing else from the payload (the pagination fields describe the platform, not the author). Verify: tests for each of the three outcomes, plus a test that the request is a GET carrying the parameters in the query string.
- [x] 3.3 Build entries through `fetch::finish_entry`: `guid` and link both the post's address, `brief` as the summary, the thumbnail as the declared cover when present, and `publishTime` (epoch milliseconds) converted to an absolute instant. Verify: tests assert the stored time for `1796797272000` is `2026-12-09T06:21:12+00:00`, that a second collection of the same payload adds no rows and keeps read state, that a post without a thumbnail is still collected, and that no argument makes the date depend on the collection clock.
- [x] 3.4 Set the feed title to `<authorName>的财新博客` with the fallbacks from design.md, and the site URL to `https://<slug>.blog.caixin.com/`. Verify: a test asserts both from the captured payload.
- [x] 3.5 Dispatch `collect` on the canonical path — `news` collecting exactly as today, `blog/<slug>` collecting the author — and refuse a canonical URL that names neither. Verify: a test asserts a non-caixin canonical URL fails, and the existing `news` tests are unchanged and still pass.
- [x] 3.6 Record in the `caixin` module header what this route measured: the JSON body being ignored, the site-wide index that an unnamed author returns, the platform-wide pagination fields, and why the author id still comes from the page. Verify: the header states each fact and points at the decisions in `openspec/changes/add-caixin-blog-source/design.md`.

## 4. Verification

- [x] 4.0 Fix the pre-existing time bomb in the replaced `news` test: its sync-mark assertion expected a `sync_marks` row for an entry captured on 2026-12-02, but `record_read_mark` skips entries outside the seven-day window, so the test broke on 2026-12-10 on an untouched tree. Rewritten so the assertion that does not expire is the one that runs — a mark, when present, carries the publisher's own day, and its absence is checked against the window. Verify: the test passes and states why a mark may be missing.
- [x] 4.1 `cd src-tauri && cargo test` passes with the new tests and every existing test intact.
- [x] 4.2 `npm run check` and `npm test` pass unchanged — no Vue-side change is expected, so a diff there is a surprise to explain.
- [x] 4.3 On a dev build, subscribe `timeline://caixin/blog/dingjinkun`, refresh, and confirm the sidebar holds that author's posts with their own publication dates and addresses, then confirm a second refresh adds nothing. Verify: observed in the running app over CDP (`document.querySelector('.list-header').innerText` and the entry rows), not by screenshot.
