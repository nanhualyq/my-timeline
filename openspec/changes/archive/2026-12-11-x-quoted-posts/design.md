## Context

See `proposal.md` — Why. What shapes the approach is the measured wire answer, so
the facts below are from the live endpoint (the same request `x.rs` sends, issued
with a stored cookie), not from documentation.

- The home timeline is delivered as `home_timeline_urt.instructions[]` entries;
  the reader walks `content.itemContent.tweet_results.result` and every tweet is
  expected as `{"__typename":"Tweet","legacy":{…},"core":{…}}`.
- A tweet whose media X labels sensitive arrives instead as
  `{"__typename":"TweetWithVisibilityResults","mediaVisibilityResults":{…},"tweet":{…}}`.
  The payload tweet **has no `__typename` field of its own**, carries the usual
  `legacy`/`core`/`note_tweet`, and is otherwise a complete tweet. Measured on
  `tweet-2130668085447369179`, whose quoted post (@tokyo_feng) is an
  adult/graphic-marked video; `mediaVisibilityResults.blurred_image_interstitial`
  holds `title.text` = "Content Warning: Graphic Content".
- The same tweet read while signed out comes back as
  `{"__typename":"TweetTombstone","tombstone":{…}}` with a "log in to view" text,
  and nothing else; the only trace of the quoted post left in the answer is
  `legacy.quoted_status_permalink.expanded`
  (a `twitter.com` address).
- `rowdetail::cover_from_html` takes the **first** `<img>` in the body, and
  `ReadingPane.vue`'s `bodyHasMedia` is true for any `img` — which every tweet
  body already has, because the author row's avatar is one.
- `sanitize::entry_html` strips `style` attributes and keeps `src`/`width`/
  `height` on `img`; that is why the avatar is `width="48"` rather than styled.
- `db::upsert_entry` overwrites `content_html` on conflict, so a row picks up a
  better body the next time its tweet is collected.

## Goals / Non-Goals

**Goals:**

- One way to read a tweet, used everywhere a tweet is read, so the wrapper
  cannot be handled in one place and forgotten in another.
- A quote always reaches the reader as *something*: full content when the answer
  has it, a link when it does not.
- The cover rule, the title, the snippet and entry identity stay exactly as they
  are — this change adds body content at the end of the body and nothing else.

**Non-Goals:**

- Repairing bodies already stored. The answer is transient (a home timeline only
  holds recent items), so there is nothing to repair from; the improvement lands
  on rows as they are collected again, which is what `upsert_entry` already does.
- Embedding quoted videos. The existing rule is poster plus a link to the mp4,
  and a quote does not get a second, richer media path.
- Lifting X's blur. The warning is stated next to the media, not enforced.

## Decisions

### D1. One accessor unwraps, keyed on the wrapper's own name

A single helper returns the tweet payload of any of the three shapes
(`Tweet`, `TweetWithVisibilityResults`, and anything else whose payload is a
tweet), and `None` for a shape that carries no tweet (`TweetTombstone`,
`TweetUnavailable`). Every read — item, retweet target, quoted post — goes
through it.

The obvious alternative, "accept `__typename` `"Tweet"` or `"TweetWithVisibilityResults"`
and carry on", fails on a detail that only shows up in the real answer: the
payload inside the wrapper has **no `__typename` at all**. Anything that
continues to validate the inner object as a tweet by its typename silently keeps
dropping it. So the wrapper names the member (`tweet`), and the check for "is
this a tweet" is the presence of an object `legacy` — the same test the module
already uses as its second condition.

**Rejected — special-case the quote only.** The wrapper is not a quote-only
shape: X wraps a timeline item or a retweet target the same way, and today those
are dropped whole (no row at all), which is a worse loss than a missing quote.

### D2. The quote keeps its media, sized by attribute

`pictures()` is generalized to take the width to draw at, and the quote calls it
with a small width: the quoting tweet's own media keeps full size, the quoted
post's media is visibly narrower. Attributes are the only lever — the sanitizer
drops `style` — and this is the same lever the avatar uses.

**Rejected — a separate quoted-media reader.** It would be a second copy of the
`extended_entities` → photo/video/animated-GIF dispatch and of `best_mp4`, which
is exactly the kind of duplicate that drifts.

**Rejected — no media in quotes.** It is the current behaviour, and the reason
the reader reported the bug in the first place: a post that is a video shows up
as quoted text with nothing to look at.

### D3. X's content warning is rendered as text, not as a blur

When the wrapper carries `mediaVisibilityResults.blurred_image_interstitial`,
its `title.text` (else its `text.text`) is written as a plain paragraph before
the media it marks. No blurring, no click-to-reveal: the reader is in their own
timeline, and the media itself is already shown unblurred today.

The warning is read from **the wrapper around the tweet the entry shows**, which
is not always the node the entry was reached through. For a retweet it lives on
the wrapper around `retweeted_status_result`, not on the retweet, and reading it
off the retweet would quietly find nothing on exactly the entries that need it.
So the accessor's callers pass the warning along with the tweet they chose: the
item's own wrapper for a plain tweet, the retweeted tweet's wrapper for a
retweet, and the quote's wrapper inside the blockquote.

**Rejected — reuse the height/opacity of X's interstitial.** The values are
CSS, the sanitizer strips CSS, and reproducing X's client chrome inside an RSS
body is not this source's job.

### D4. The fallback link comes from the answer, not from a guess

When `quoted_status_result` resolves to no tweet, the quote is rendered from
`legacy.quoted_status_permalink.expanded` as a link labelled 引用的帖子 (the
language the module already uses for 转推自). Its `twitter.com` host is left as
written: it redirects to the same post.

**Rejected — reconstruct the address from `legacy.quoted_status_id_str`.** The
id alone cannot name the author, and the answer already carries an address X
built itself.

**Rejected — drop the quote silently when unreadable.** Indistinguishable from a
tweet that quotes nothing, which is what made this bug hard to see.

### D5. Body order is unchanged, so the cover is unchanged

The quote stays last in the body, after the author row. Since the cover is the
first image, quoted pictures — however many, however large — cannot become a
row's thumbnail, and `bodyHasMedia`, already true because of the avatar, does not
change either. No change is needed in `rowdetail.rs`, `ReadingPane.vue`, or the
one-time backfill in `db.rs`.

## Risks / Trade-offs

- **X ships another wrapper name** → the accessor keys on "does this object have
  an object `legacy`", not on a list of names, so an unknown wrapper whose
  payload sits under a differently named member still yields no tweet rather than
  a wrong one; a test pins the tombstone case so the failure is a missing quote,
  never a panic or a wrong entry.
- **Quoted media is X-marked graphic, and we show its poster** → the warning
  text always travels with it, and the poster is the frame X itself shows in a
  blurred teaser. Embedding the video is out of scope, so the worst case is one
  still image plus a warning.
- **Rows already stored keep their quote-less body until the tweet is collected
  again** → accepted; `upsert_entry` rewrites `content_html` on the next
  collection that still carries the item, and older items are gone from the
  timeline.
- **More images per body** → quoted media is poster-only and sized down, so the
  reading pane fetches one image per quoted picture, the same cost as any feed
  that embeds pictures.
- **The reply/conversation modules in the same answer are not read at all** (only
  `tweet-*` entry ids are), so a wrapped tweet inside a conversation module stays
  invisible. Out of scope here and unchanged by this design.
- **A retweet of a wrapped tweet shows its media without the warning** → fixed
  rather than accepted: the warning is read from the wrapper that wrapped the
  tweet the entry stands for, so the retweet case carries it too ("a retweet of
  a wrapped tweet states the warning the wrapper carries"). The wrapped top-level
  items measured in a real answer were all promoted slots (`promoted-tweet-…`),
  which `entry_from` rejects by id before the wrapper is looked at, so in
  practice the reachable cases are the retweet target and the quote.

## Verification

Measured on the real app (debug build, `refresh_feed` over CDP against
`timeline://x.com/home` with a stored cookie), not on fixtures:

- 131 entries collected, 56 of them carrying a quote block; exactly one carried
  a content warning — the post (`wangzhian8848/status/2130668085447369179`) that
  prompted this change, whose quoted @tokyo_feng video X marks
  "Graphic Content". Its stored `content_html` now holds the quoted post's full
  long-form text from `note_tweet`, the warning, and the 320-wide poster linked
  to the mp4, while its cover stayed the author's avatar.
- No tombstone shape appeared in a signed-in collection, so the permalink
  fallback is exercised by tests only. It stays worth having: the same tweet read
  signed out is a tombstone.
- The sanitizer really does drop the `style` on the quote box and on the video
  label, as `D2` assumes; the narrower width survives because it is an attribute.
- Widening the warning to the retweet target (D3) was re-verified the same way:
  the collection was run again on a rebuilt debug app and the counts were
  unchanged — 131 entries, 56 quote blocks, 1 warning, and the measured post's
  body byte-identical.
