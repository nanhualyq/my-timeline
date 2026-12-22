## 1. Storage and DTOs

- [x] 1.1 Add `author TEXT` and `author_avatar_url TEXT` to `entries` through `COLUMN_MIGRATIONS` in `src-tauri/src/db.rs`, and verify `cargo test` covers opening an existing database and reading back a NULL author
- [x] 1.2 Extend `db::upsert_entry` with `author` and `author_avatar_url`, written on insert and reassigned in the `DO UPDATE` clause, and add tests asserting a re-upsert replaces both values and that a pre-existing row's NULL author becomes the fetched one
- [x] 1.3 Add `author` and `author_avatar_url` to `EntryDto` and `EntryListItemDto` and to the queries that build them, and verify the existing list/entry tests still pass with both fields populated in the fixtures
- [x] 1.4 Mirror the two fields in the TypeScript entry types in `src/api.ts` and verify `npm run check` passes

## 2. Shared ingest contract

- [x] 2.1 Add `author` and `author_avatar_url` to `EntryParts` and `ParsedEntry` in `src-tauri/src/fetch.rs`, trimming them and treating empty as absent in `finish_entry`, and pass them through `store_feed`, verifying with a fetch test that a stored entry carries what its source supplied
- [x] 2.2 In `parse_feed_with`, derive the author from `entry.authors` in order with the rules in design.md (parenthesised name from an RSS 2.0 author value, Atom/`dc:creator` name, non-email raw value as name, bare email or placeholder discarded, no feed-level fallback), verifying with tests for Atom, `dc:creator`, `editor@example.com (Jane Doe)`, a bare email, a plain name, and a feed-level author not copied to entries
- [x] 2.3 Verify a feed entry with an author stores no avatar URL, and that an entry with no author stores neither field (tests in `src-tauri/src/fetch.rs`)

## 3. X source

- [x] 3.1 In `src-tauri/src/sources/x.rs`, set `author` (display name, else `@handle`) and `author_avatar_url` (avatar `image_url`, falling back to `legacy.profile_image_url_https`) on the entry, verifying with tests for a user with both, a user with no display name, and a user with no avatar
- [x] 3.2 Stop embedding the author row in the tweet's `body_html` (keeping it in the quoted-tweet renderer if that still needs it) and remove the author-line snippet so the snippet is derived from the body text, verifying the existing body-order and quoted-tweet tests after updating their expectations
- [x] 3.3 Keep the X cover rule by passing the tweet's first picture as the declared cover and the author avatar otherwise, verifying the "picture covers" and "avatar covers when no picture" tests pass without an avatar image in the body
- [x] 3.4 Run `cd src-tauri && cargo test` and verify the whole Rust suite passes

## 4. Display

- [x] 4.1 Render the author avatar (lazy, `referrerpolicy="no-referrer"`, hidden on error via a broken-image set like the cover's) and the author name at the start of `.entry-meta` in `src/components/EntryList.vue`, with the author name ellipsizing and no avatar/slot rendered when absent; verify with jsdom tests for author + avatar, author without avatar, no author, a broken avatar, and the single-feed view
- [x] 4.2 Verify the existing row tests for uniform height, the touch meta line and the pointer-layout trailing controls still pass with an author present, and add a test that a long author name does not push the time or controls out of the meta line
- [x] 4.3 Render the author avatar and name at the start of `.pane-sub` in `src/components/ReadingPane.vue`, ahead of the feed title and time, with the author name ellipsizing first; verify with jsdom tests for an entry with an author, an author without an avatar, and a long author name
- [x] 4.4 Run `npm test` and `npm run check` and verify both pass
