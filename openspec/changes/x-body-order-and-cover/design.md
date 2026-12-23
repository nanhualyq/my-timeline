## Context

See proposal.md — Why. Current state in `src-tauri/src/sources/x.rs`:

- `entry_from` passes `declared_cover: first_picture(tweet).or(avatar_url.clone())`.
  That fallback is why a text-only tweet's cover is the author's avatar, which
  the reading pane then shows as a lead image (its `leadCover` falls back to
  `image_url` when the body carries no media) and the row shows as a thumbnail.
  The author name and avatar are already shown by the author fields in the row's
  meta line and the pane's meta line.
- `body_html` emits `pictures(tweet, None)` before the text, with the comment
  "pictures first, so the first of them is the row's cover". That ordering was
  only there so the first image in the body was the cover — the body's own order
  has no other reason to put pictures first.
- `first_picture(tweet)` already extracts the tweet's own picture (article cover,
  then first photo or video poster) independently of body order, and is passed
  as `declared_cover`, which `finish_entry` prefers over the body's first image.

## Goals / Non-Goals

**Goals:**

- An X entry has a cover only when its tweet carries a picture; the avatar is
  never used as a cover.
- The body reads in natural order: retweeter line, content warning, text,
  pictures/video posters, quoted tweet.
- Cover selection stays explicit and independent of body order.

**Non-Goals:**

- No change to the author/avatar fields, the list-row or pane meta-line
  rendering, or the shared ingest rules in `fetch.rs`.
- No change to quoted-tweet rendering (its own author line and narrower pictures
  stay as they are).
- No migration or backfill: stored X entries keep the `image_url` they were
  stored with until their timeline is fetched again (a re-fetch upserts the same
  guid and replaces cover, body and snippet).

## Decisions

**Drop the avatar fallback in `declared_cover`.** `declared_cover` becomes
`first_picture(tweet)` alone. A text-only tweet then has `declared_cover: None`
and a body with no images, so `finish_entry` derives no cover either — its
`image_url` is `None`. The row renders no thumbnail and the reading pane shows no
lead image, while the avatar remains visible in both meta lines via
`author_avatar_url`. Keeping the fallback and only hiding it in the reading pane
was rejected: the row thumbnail would then still show the avatar, which is the
same duplication one surface over.

**Move `pictures(tweet, None)` after the text block in `body_html`.** The body
becomes: retweeter line (if any), content warning (if any), text (article
title/preview or tweet text), pictures, quote. The cover remains `first_picture`
(the same URL as the first image in `pictures()`), so the derived cover from
`cover_from_html` agrees even without `declared_cover`; keeping `declared_cover`
explicit keeps the rule stated in one place and unaffected if the body order
changes again. The module doc bullet that called body order a list-design
decision is rewritten to say the cover comes from the tweet's own picture and
the body reads in natural order.

**Tests in `x.rs` updated to the new rules**:
`a_tweet_without_a_picture_is_covered_by_the_avatar` becomes a test that a
text-only tweet has no cover (`image_url == None`) even though its author has an
avatar; the bare-tweet half of `a_quoted_picture_never_becomes_the_rows_cover`
expects `image_url == None` rather than `profile_images`;
`a_quoted_picture_is_drawn_narrower_than_the_quoting_tweets_own` and
`the_body_carries_no_author_row` are adjusted for text-before-pictures (its
`images` index assertions already count only images; add an assertion that the
text precedes the first image).

## Risks / Trade-offs

- A tweet with no picture now has no thumbnail, so a row in the timeline list
  can look barer than before → accepted: the avatar is already shown beside the
  author name in the row's meta line, and keeping the avatar cover would leave
  the same avatar duplicated in the article content.
- Stored entries keep their old cover/body order until re-fetched → accepted, no
  backfill; an X refresh upserts each entry by its guid and replaces the cover,
  body and snippet.
- The `the_body_carries_no_author_row` test and doc comments mentioning the
  old order could confuse later readers → updated in the same change.
