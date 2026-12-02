## Why

An entry's cover is derived from the feed's own metadata as well as from its
body, but the reading pane renders only the stored body. So an entry that
declares a `media:thumbnail`, a `media:content` image or an image enclosure —
and whose body is therefore text only — shows a picture in the entry list and
then opens to an article with no picture at all. The reader sees the cover
once, in a row, and never at the size it was meant to be seen.

## What Changes

- The reading pane shows the entry's cover image above the article text when the
  entry's own body carries no media of its own.
- The cover is supplemental, never a duplicate: a body that already carries an
  `img`, `picture`, `video` or `audio` element renders exactly as stored and
  gets no lead image.
- The lead image sits at the top of the scrolling article, below the reading
  pane's header, and scrolls with the text.
- It is fitted to the pane (never wider than the article, capped so a poster
  cannot fill the screen, scaled without cropping) and, like a row's cover, a
  lead image that fails to load disappears rather than showing a broken-image
  indicator.
- The entry the reading pane loads carries its cover image URL, so the pane can
  render it without a second lookup.
- Stored entry bodies are unchanged: this is a rendering decision, not a change
  to what each entry stores.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `rss-reader`: adds a requirement that the reading pane presents an entry's
  cover image when the entry's stored body carries no media of its own, and that
  the entry fetched for the reading pane carries its cover image URL.

## Impact

- `src-tauri/src/db.rs`: `EntryDto` (and its `get_entry` query and row mapper)
  gains the entry's `image_url`. The list-side `EntryListItemDto` is unchanged.
- `src/api.ts`: the `Entry` type gains `image_url`.
- `src/components/ReadingPane.vue`: template, a body-media check over the same
  stored HTML the pane renders, a per-entry "cover failed to load" flag, and CSS
  for the lead image.
- Tests: `src-tauri/src/db.rs` (the fetched entry carries the cover),
  `src/__tests__/` (a new pane test: lead image appears, is not duplicated, is
  hidden when it fails to load), `src/__tests__/fakeBackend.ts` (the stub's
  `get_entry` must return the field).
- No new dependency, no storage migration, no change to ingest.
