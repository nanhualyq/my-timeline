## Why

A quoted tweet can reach the collector wrapped in a shape the reader does not
accept, and then the quote disappears from the entry entirely — not degraded,
not linked, just gone. Measured on the live endpoint: the home timeline item
`tweet-2130668085447369179` (王局志安) carries
`quoted_status_result.result.__typename = "TweetWithVisibilityResults"` because
the quoted post (@tokyo_feng) contains media X labels "Graphic Content", and the
quoted tweet's text, author and video live one level down under `.tweet`. The
collector's filter requires `__typename == "Tweet"`, so the whole quote was
dropped and the stored row holds only the author row and the quoting text.

Two smaller gaps sit behind the same cause. When a quote *does* read, its
pictures and video posters are dropped — `quote_html` renders author and text
only. And when X sends a `TweetTombstone` instead (age-restricted content to a
signed-out viewer), the answer still carries
`legacy.quoted_status_permalink.expanded`, which the reader currently ignores:
that address is the one fact the answer does have, and it does not reach the
reader.

## What Changes

- Read a quoted tweet through the wrappers X puts around it
  (`TweetWithVisibilityResults`, whose payload is the inner `tweet`) instead of
  requiring the bare `Tweet` shape, so a quote is no longer silently dropped.
- Accept those same wrappers wherever a tweet is read, not only for quotes: a
  top-level timeline item, the tweet a retweet stands for, and a quoted tweet.
- Render a quoted tweet's own pictures and video posters inside the quote block,
  sized down so they read as part of the quoted post rather than as the quoting
  tweet's own media, and leaving the entry's cover rule untouched (the quote is
  still last in the body, after the author row).
- State X's own content warning when the wrapper carries one
  (`mediaVisibilityResults`), so a picture that X blurs is not silently shown
  unblurred with no explanation.
- Fall back to the quoted post's permalink when the quote cannot be read at all
  (`TweetTombstone`, `TweetUnavailable`, a wrapper with no payload), so the row
  always says that a quote exists and where it is.
- Add the quoted-tweet cases the module has never had tests for — it currently
  has none.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `custom-sources`: the X entry body requirement gains what a quoted tweet must
  carry (its own author and text, its media, a content warning when X states
  one, and a link when it cannot be read), and gains the requirement that a
  tweet wrapped by X is read through the wrapper instead of being dropped —
  stated for entries, retweets and quotes, since all three share the read.

## Impact

- `src-tauri/src/sources/x.rs` only: the tweet-reading helpers (`entry_from`,
  `body_html`, `quote_html`, `pictures`) and their tests. The request, the
  credential path, the query-id derivation and the parsing of the timeline
  envelope are untouched.
- No database, frontend or sanitizer change: the body already carries `<img>`
  and `<blockquote>`, and the sanitizer keeps `img` with `src`/`width`/`height`,
  which is how the avatar is sized today.
- No spec-level change to entry identity: a quote's address is not the entry's
  address, so read and star state are unaffected.
