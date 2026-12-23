## 1. X source cover and body order

- [x] 1.1 In `src-tauri/src/sources/x.rs`, drop the author-avatar fallback from `entry_from`'s `declared_cover` so it is `first_picture(tweet)` alone, verifying with a test that a text-only tweet's entry has `image_url == None` even when its author has an avatar
- [x] 1.2 In `body_html`, emit the text block before `pictures(tweet, None)` (keeping the retweeter line and content warning ahead of the text, and the quote after the pictures), and update `pictures`'s doc comment; verify with a test that the tweet text precedes the first `<img>` in the body
- [x] 1.3 Rewrite the module doc bullet in `src-tauri/src/sources/x.rs` that describes body order as a list-design decision, so it says the cover comes from the tweet's own picture and the body reads in natural order
- [x] 1.4 Update the X source tests that assert the old rules: the avatar-cover test expects no cover, the bare-tweet half of `a_quoted_picture_never_becomes_the_rows_cover` expects `image_url == None`, and `the_body_carries_no_author_row` is renamed/adjusted to also assert text-before-pictures; verify `cd src-tauri && cargo test` passes

## 2. Verification

- [x] 2.1 Verify the X test suite and the full Rust suite pass (`cd src-tauri && cargo test`), and that no test or doc comment still claims the avatar is a cover
