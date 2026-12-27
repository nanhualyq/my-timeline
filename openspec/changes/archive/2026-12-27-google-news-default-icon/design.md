## Context

See proposal.md. The Google News source returns `icon_url: None` on the topic
route and `parsed.icon_url` (Google's channel logo) on the RSS routes. The
reader has to type an icon by hand into the edit dialog when the slot is empty.

## Goals / Non-Goals

**Goals:**

- One default icon URL for all Google News variants.
- Existing subscriptions with an empty icon slot pick it up on the next refresh.

**Non-Goals:**

- No change to how icons are stored or shown.
- No per-variant icon.

## Decisions

### D1: One constant icon on every route

`const ICON_URL: &str = "https://www.gstatic.com/images/branding/searchlogo/ico/favicon.ico";`
is returned as `ParsedFeed.icon_url` from both `topic_feed` and `rss_feed`.
Google's RSS channel logo is ignored so a subscription's icon does not depend on
which route collected it. The store (`db::insert_or_update_feed`) writes an icon
only into an empty slot, so a reader-set icon is never displaced and an existing
empty slot fills on the next refresh.

## Risks / Trade-offs

- The gstatic URL is Google's branding asset; it answered 200 with
  `Cross-Origin-Resource-Policy: cross-origin` when probed. If it moves, the
  icon simply fails to load, as any broken icon would.
