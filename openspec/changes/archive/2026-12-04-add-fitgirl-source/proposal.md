# Proposal: add-fitgirl-source

## Why

The reader wants to follow FitGirl Repacks, whose posts bury their `Screenshots`
section below two long Download Mirrors lists — every open requires scrolling
past the mirrors to see the pictures. The site publishes a standard RSS feed, but
the Screenshots relocation is site-specific presentation logic that belongs in
compiled source code, not in a generic feed rule.

## What Changes

- A new built-in custom source `timeline://fitgirl/feed` that collects
  `https://fitgirl-repacks.site/feed/` — subscribing costs the reader one pick
  from the add-feed suggestions, and the subscription behaves like any other
  (folders, interval, refresh, sync).
- On collection, each entry's stored body is rewritten: the `Screenshots`
  section (its heading and everything up to the next same-level heading) is
  relocated to sit directly after the post's opening section — above the
  Download Mirrors lists. Entries without a Screenshots section are stored
  unchanged.
- The entry's excerpt and cover are derived before the relocation, so a row's
  snippet and thumbnail are exactly what the feed's content leads with —
  the post's intro text and featured image, not a screenshot.
- Identity is the publisher's GUID (`?p=68049`), stable across collections, so
  re-collecting adds no entries and read/star state survives.
- Accepted consequence of the `timeline://` route: like every custom source,
  this subscription is left out of OPML export.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `custom-sources`: a new requirement providing the FitGirl source — its URL,
  what a collection carries, the Screenshots relocation rule and its
  no-op/failure scenarios, and the source being named among those this build
  provides.

## Impact

- `src-tauri/src/sources/fitgirl.rs` (new), registered with one line in
  `src-tauri/src/sources/mod.rs`'s `SOURCES` — suggestions, resolution, and the
  unknown-source error pick it up automatically.
- `scraper` is already a dependency (used by `rowdetail.rs`); no new
  dependencies.
- Existing `rss-reader` requirements are untouched by design: the relocation
  happens after excerpt/cover derivation and after the body's opening section,
  so every scenario that requirement guards still holds (recorded in
  design.md).
- Tests: new Rust tests for the source and the relocation rule; the existing
  unknown-source test that enumerates this build's sources gains `fitgirl`.
