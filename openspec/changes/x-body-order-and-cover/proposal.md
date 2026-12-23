## Why

Now that an X entry carries its author and avatar as their own fields, two rules
the X source was built around are no longer needed. The entry's cover falling back
to the author's avatar puts the avatar back into the article content — as a big
lead image above a text-only tweet — while the same avatar is already shown beside
the author name in the list row and the reading-pane header. And the body order
"pictures first, then the text" existed only so that the first image in the body
would be the row's cover, which no longer depends on body order.

## What Changes

- An X entry's cover becomes the tweet's own picture only. The author's avatar is
  no longer used as the entry's cover, so a tweet without a picture has no
  thumbnail and no lead image in the reading pane.
- The tweet's body returns to its natural reading order: the retweeter line, the
  content warning, the text, then the pictures and video posters, then the quoted
  tweet. Pictures are no longer moved ahead of the text.
- The entry's author name and avatar remain stored and shown as before — only the
  cover fallback and the forced body order go away.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `custom-sources`: the X entry requirement changes — its cover is the tweet's
  own picture only (never the author's avatar), and its body presents the text
  before the pictures rather than the pictures before the text.

## Impact

- `src-tauri/src/sources/x.rs`: the declared cover drops the avatar fallback, the
  body builder emits the text before the pictures, the module doc bullet about
  body order is rewritten, and the X source tests that assert the avatar cover
  and the picture-first ordering are updated.
- `openspec/specs/custom-sources/spec.md`: the X entry requirement and its
  scenarios.
