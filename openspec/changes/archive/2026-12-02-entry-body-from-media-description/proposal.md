## Why

An entry whose feed gives it neither `<description>` nor `<content:encoded>` is
stored with an empty body and an empty excerpt, so its row shows a title alone
and the reading pane is blank under the header. Media RSS feeds are exactly this
shape: they describe the item in `<media:description>`, an element this app
parses but never reads. `feed-rs` 2.4.0 already puts that text on
`MediaObject::description` (`feed-rs/src/model.rs:713`), so the text is in hand
at ingest and only the ingest rule ignores it.

## What Changes

- An entry's body falls back to its media description when the feed supplies
  neither a body nor a summary: the chain becomes content, then summary, then
  the media description. The text goes through the same sanitiser as any other
  body, so markup a publisher writes there is handled the way markup in a
  summary already is.
- The row's excerpt follows from that: the existing excerpt rule already reads
  the body when the summary is empty, so a media-described entry gains a snippet
  without a second rule.
- The media description is a *fallback only*. An entry that has a body or a
  summary keeps the text it has today, even when it also carries a media
  description; nothing already stored renders differently.
- `media:title` is not part of this fallback (see `design.md`).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `rss-reader`: the requirement that stored entries carry a plain-text excerpt
  and a cover image URL — the summary-then-content rule for what an entry's body
  and excerpt are derived from gains a last resort, the entry's Media RSS
  description.

## Impact

- `src-tauri/src/fetch.rs`: `EntryParts` gains the fallback text, `finish_entry`
  uses it after `body_html` and `summary_html`, and `parse_feed` fills it from
  `Entry::media`. Callers in `src-tauri/src/sources/{caixin,douban,dxy}.rs` pass
  nothing, because a collector writes its own body.
- `src-tauri/src/rowdetail.rs`: no change — `declared_cover` keeps reading only
  thumbnails, media content and image enclosures.
- `openspec/specs/rss-reader/spec.md`: the requirement and its scenarios above.
- Storage, the sync document and the frontend are untouched: the fallback lands
  in `content_html`, a column that already exists, so no format version moves
  and no migration runs.
