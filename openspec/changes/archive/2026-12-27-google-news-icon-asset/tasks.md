## 1. Swap the default icon

- [x] 1.1 Change `ICON_URL` in `src-tauri/src/sources/google_news.rs` to
  `https://ssl.gstatic.com/news-static/img/favicon.ico` and update the unit
  test that asserts the constant; `cargo test sources::google_news` passes.
- [x] 1.2 `cargo test`, `npm test`, `npm run check` pass.
- [x] 1.3 `openspec validate --specs` and `openspec validate "google-news-icon-asset" --strict` pass.
- [x] 1.4 Sync the delta spec into `openspec/specs/custom-sources/spec.md`, archive the
  change, commit.
