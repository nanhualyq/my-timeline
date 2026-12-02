## 1. The fallback rule

- [x] 1.1 Add `fallback_html: &'a str` to `fetch::EntryParts` in `src-tauri/src/fetch.rs`, documented as "used only when the entry has neither content nor summary" and naming Media RSS's `media:description` as what a feed puts there. Verify: `cd src-tauri && cargo check` reports the three caller sites that now miss the field (`fetch.rs`'s own `finish_entry` call, `sources/caixin.rs`, `sources/douban.rs`, `sources/dxy.rs`).
- [x] 1.2 Make `finish_entry` pick the body as content, else summary, else `fallback_html` (each step kept when it carries non-whitespace text), leaving sanitising, the excerpt rule and the cover rule untouched. Verify: `cargo test fetch` passes, and the excerpt of a fallback-only entry is non-empty without any change to the excerpt code.
- [x] 1.3 Fill the field in `parse_feed` from the first non-empty `Entry::media[*].description`, and pass `""` from the three collectors. Verify: `cargo test` is green and `grep -n 'fallback_html' src-tauri/src` shows one producer per ingestion path.

## 2. What the rule has to survive

- [x] 2.1 Test a Media-RSS-only entry in `fetch.rs`: a `<media:description>` with no `<description>` and no `<content:encoded>` yields a `content_html` containing that text and a non-empty `excerpt`. Verify: the new test fails before 1.2 and passes after.
- [x] 2.2 Test that a summary still wins: an entry carrying `description`, `content:encoded` and `media:description` stores the content as body and the summary as excerpt, and the media description appears nowhere in either. Verify: the test's assertions on both strings.
- [x] 2.3 Test that an entry with nothing at all is unchanged: body empty, excerpt empty, still stored, title untouched. Verify: the test passes against the code before 1.2 as well as after.
- [x] 2.4 Test that a description carrying HTML is sanitised, not escaped into visible tags or let through unfiltered: `<media:description>` holding `<p>x</p><script>alert(1)</script>` stores no `<script` and no literal `&lt;p&gt;`. Verify: the assertion on the stored `content_html`.
- [x] 2.5 Check the non-feed paths did not move: a collector's entry built with `fallback_html: ""` renders as before. Verify: `cargo test sources` is green.

## 3. Verification in the real app

- [x] 3.1 Run both suites. Verify: `cd src-tauri && cargo test` and `npm test` are green, `npm run check` reports no type errors.
- [x] 3.2 In the running dev app driven over CDP as described in `AGENTS.md`, subscribe to a fixture feed served locally whose entry has only `<media:description>` (and script it from `src-tauri/testdata`), then read the list and the pane back. Verify: the row shows a snippet where it previously showed none, and the pane shows the description text; an entry of the same feed that carries a summary still shows the summary.
- [x] 3.3 Confirm a stored blank entry heals on the next fetch without a migration. Verify: in the dev library, an entry with empty `content_html` from a feed that declares `media:description` has a non-empty `content_html` after that feed is refreshed, and its `id`, `is_read` and `is_starred` are unchanged (`select id, is_read, is_starred, length(content_html) from entries where guid = …` before and after).
- [x] 3.4 Re-read `design.md` against what was built and record anything the implementation learned that changes it — how `feed-rs` actually presents a second `media:group`, whether the description arrives with markup, and whether any real subscription's row changes. Verify: `design.md`'s Decisions and Risks agree with the code, and a change to the shipped behavior is written there and not only in a code comment.
