## 1. Accept subsection paths in the Google News source

- [x] 1.1 Extend `read_address` in `src-tauri/src/sources/google_news.rs` to accept
  path segments `["topics", id, "sections", section_id]`. `Kind::Topic` gains an
  optional `section` field; the canonical address rebuilds
  `/topics/<id>/sections/<section-id>?ceid=…&gl=…&hl=…`. Verify with unit tests:
  a sections address resolves, the canonical URL keeps the section, and a
  bare `/topics/<id>` still works.
- [x] 1.2 Update the refusal message for unsupported variants to name "topics,
  subsections, searches, and top stories"; add a unit test that a `/publications/…`
  address is refused naming those four.
- [x] 1.3 Verify `Kind::Topic` with a section produces the same `article_address`
  and `rss` behavior as before (section is irrelevant to RSS; topic pages use the
  HTML route). Add unit tests.

## 2. Tests against the live site

- [x] 2.1 Add a unit test that a subsection address (the `…/sections/…` URL from
  the user's request) resolves to the source and its canonical form keeps the
  `sections` segment; two parameter orders collapse to one subscription.
- [x] 2.2 `cargo test sources::google_news` passes; `cargo test` passes; `npm test`
  passes; `npm run check` passes.

## 3. OpenSpec validation

- [x] 3.1 `openspec validate --specs` passes for `spec/custom-sources`.
- [x] 3.2 `openspec validate "support-google-news-sections" --strict` passes.

## 4. Archive and commit

- [x] 4.1 Sync the delta spec into `openspec/specs/custom-sources/spec.md` and
  validate the main spec.
- [x] 4.2 Archive the change and commit all artifacts plus code.
