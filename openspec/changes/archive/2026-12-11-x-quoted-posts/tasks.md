## 1. Read a tweet through whatever X wrapped it in

- [x] 1.1 Add the single tweet accessor to `src-tauri/src/sources/x.rs`: given a
      `tweet_results`-style object it returns the tweet payload, unwrapping
      `TweetWithVisibilityResults` to its `tweet` member and returning `None` for
      a shape that carries no tweet (`TweetTombstone`, `TweetUnavailable`); "is
      this a tweet" is the presence of an object `legacy`, never the inner
      object's `__typename`, which the payload does not have. Verify with unit
      tests over hand-built values for all four shapes, including the tombstone.
- [x] 1.2 Route all three reads through it — the timeline item's own tweet, the
      tweet a retweet stands for, the quoted post — and delete the two
      `__typename == "Tweet"` filters it replaces. Verify with a test that a
      wrapped timeline item is collected with the tweet's own address as its
      identity, a test that a retweet of a wrapped tweet is collected as the
      original with the retweeter named, and that the existing
      `cargo test --manifest-path src-tauri/Cargo.toml sources::x` suite still
      passes.

## 2. Give the quoted post its content

- [x] 2.1 Generalize `pictures()` to take the width it draws at, so the quoting
      tweet's media stays full size and the quoted post's media is drawn narrower
      (`width` attribute — `style` does not survive the sanitizer). Verify with a
      body-order test over a tweet that has both its own picture and a quoted
      picture: two images, the quoted one carrying the smaller width, and the
      quoted image after the author row.
- [x] 2.2 Render the quoted post's pictures and video poster (poster plus mp4
      link, the existing video rule) inside the quote block. Verify with a test
      over a quoted post carrying a video: the blockquote holds its poster and a
      link to the highest-bitrate mp4, and no `video` element is emitted.
- [x] 2.3 State X's content warning when the wrapper carries
      `mediaVisibilityResults`: write `blurred_image_interstitial.title.text`
      (falling back to its `text.text`) as an escaped paragraph before the quoted
      media. Verify with a test over the measured wrapper — a quote of an
      adult/graphic-marked video — asserting the warning text and the poster are
      both in the body.
- [x] 2.4 When the quote resolves to no tweet, render
      `legacy.quoted_status_permalink.expanded` as a link labelled 引用的帖子.
      Verify with a tombstone quote: the body holds the link to that address and
      no quoted text, and with a quote-less tweet: no quote block at all.

## 3. Pin the shapes and confirm nothing else moved

- [x] 3.1 Add a test built from the measured answer — a quote whose result is
      `TweetWithVisibilityResults` and whose payload tweet has no `__typename` —
      so a future change that reintroduces a typename check fails here. Verify by
      temporarily restoring the old filter and confirming the test fails.
- [x] 3.2 Verify the cover rule is untouched: a test asserting the entry's cover
      is the quoting tweet's own picture (and its avatar when it has none) for a
      tweet that quotes a picture — `rowdetail::cover_from_html` over the built
      body, plus `cargo test --manifest-path src-tauri/Cargo.toml` green.
- [x] 3.3 Confirm end to end against the real app: collect `timeline://x.com/home`
      and read the stored row for a quoting post (SQL against `reader.db`, or the
      reading pane over CDP), asserting the quote block is present with the
      quoted author and its warning or media. Verify by pasting the stored
      `content_html` in the summary of the run.

## 4. Warn about the media a wrapper marks, wherever it is shown

- [x] 4.1 Read the warning from the wrapper around the tweet the entry shows, not
      from the node the entry was reached through, and state it before that
      tweet's own media: an item's own wrapper for a plain tweet, the retweeted
      tweet's wrapper for a retweet, the quote's wrapper inside the blockquote.
      Verify with `a_retweet_of_a_wrapped_tweet_states_the_warning_the_wrapper_carries`
      (warning before the poster, retweeter named first, no quote block) plus the
      quoted-warning tests, and with `cargo test --lib sources::x` green.
