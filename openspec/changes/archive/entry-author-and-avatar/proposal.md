## Why

An entry carries no structured author, so who wrote a piece is invisible in the
list and in the reading pane header unless the publisher happened to bake it into
the body. Feeds already declare an author in their own markup, and the X source
already reads both a display name and an avatar for every tweet — but it can only
show them by pasting a table of avatar, name and handle into the article body and
by turning the list snippet into the author line. Storing the author and the
avatar URL as entry fields lets both surfaces attribute an entry in one place and
stops the X source from duplicating it.

## What Changes

- Every entry gains two stored fields: the author's display name and the author's
  avatar URL. Both are optional; an entry without them renders exactly as before.
- Feeds: the author name is read from the feed's own entry author metadata (Atom
  author name, Dublin Core `dc:creator`, RSS 2.0 `<author>` with a parenthesised
  name extracted and a bare email discarded). No avatar is derived for a feed
  entry from its standard markup — feeds have no avatar field.
- X source: an entry's author name and avatar URL are stored as the two fields.
  The body no longer embeds an author row, and the list snippet becomes the
  opening of the tweet's own text rather than the author line. The entry's cover
  is still the tweet's picture when it has one and the author's avatar when it
  does not.
- Entry list: the row's meta line leads with the author's avatar (when the entry
  has one) and the author's name, ahead of the feed label, so a single-feed view
  shows the author where the feed label would be omitted.
- Reading pane: the muted meta line of the header leads with the author's avatar
  and name, ahead of the feed title and publication time.
- No backfill of stored entries: rows stored before this change keep a NULL
  author until their feed is fetched again.
- The sync document is unchanged; the new fields are local ingest data like the
  excerpt and the cover.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `rss-reader`: entries persist an author name and author avatar URL alongside
  the excerpt and cover; the reading pane header's meta line carries the author
  ahead of the feed title and time.
- `entry-row-presentation`: an entry row's meta line leads with the author's
  avatar and name, and the row's uniform height and cover-failure rules extend to
  the avatar image.
- `custom-sources`: the X source stores an entry's author and avatar as the
  entry fields instead of embedding an author row in the body, and its snippet
  becomes the tweet's text.

## Impact

- `src-tauri/src/db.rs`: two migrated `entries` columns, `upsert_entry` and both
  entry DTOs.
- `src-tauri/src/fetch.rs`: `EntryParts` / `ParsedEntry` / `finish_entry`, and
  feed author parsing in `parse_feed_with`.
- `src-tauri/src/sources/x.rs`: author and avatar extraction, body and snippet
  construction, cover selection.
- `src/api.ts`, `src/components/EntryList.vue`, `src/components/ReadingPane.vue`.
- Existing tests and specs that assert the X author line as the snippet, the
  author row in the body, and the row's meta-line contents.
