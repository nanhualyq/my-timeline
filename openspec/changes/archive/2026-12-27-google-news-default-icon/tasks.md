## 1. Default icon

- [x] 1.1 Add `const ICON_URL: &str = "https://www.gstatic.com/images/branding/searchlogo/ico/favicon.ico";`
  to `src-tauri/src/sources/google_news.rs` and return it as `icon_url` from
  `topic_feed` and `rss_feed`. Verify with unit tests that a topic feed and an
  RSS feed both carry it, and that a reader-set icon is not displaced (existing
  store behaviour).
- [x] 1.2 `cargo test` passes; `npm test` passes; `npm run check` passes.
- [x] 1.3 `openspec validate --specs` and `openspec validate "google-news-default-icon" --strict` pass.
- [x] 1.4 Sync the delta spec into `openspec/specs/custom-sources/spec.md`, archive the
  change, and commit.
