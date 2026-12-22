## Context

See proposal.md — Why. The relevant current shape:

- Ingestion has two entry points that meet at `ParsedEntry` (`fetch.rs`): feeds
  through `parse_feed_with` (feed-rs 2.4.0) and custom sources through their own
  `collect`, both funnelled through `finish_entry(EntryParts)` and written by
  `store_feed` → `db::upsert_entry`. `EntryParts` is the single contract between
  an ingestion path and the shared sanitising/excerpt/cover rules.
- Additional `entries` columns are added through `COLUMN_MIGRATIONS` in `db.rs`,
  each statement skipped when the column already exists; the same list carries
  `excerpt` and `image_url`, so the mechanism is established.
- `x.rs::entry_from` already reads the tweet's author: `display_name`,
  `screen_name`, and an avatar URL (`avatar.image_url`, falling back to
  `legacy.profile_image_url_https`). Today it spends them by pasting `author_row`
  (a table holding the avatar, name and handle) into `body_html` and passing
  `author_line` as `summary_html`, which is what makes the list snippet the author
  line and the cover the avatar when a tweet has no picture.
- feed-rs's author shape has one quirk that drives the feed parsing decision: an
  RSS 2.0 `<author>` value becomes `Person { name: "author", email: <value> }`
  (the placeholder literal in `name`), whereas an Atom `<author><name>` and a
  Dublin Core `<dc:creator>` become `Person { name: <value> }`. RSS 2.0 specifies
  the element's content as an email address, in practice often
  `editor@example.com (Jane Doe)`.

## Goals / Non-Goals

**Goals:**

- Two nullable `entries` columns (`author`, `author_avatar_url`) as the single
  source of truth for attribution, filled through `EntryParts` so every ingestion
  path shares one place to decide what an author is.
- Feed author parsing that reads the real name and never publishes a bare email
  address as an author.
- X source emits author and avatar as data, not as body markup, while keeping its
  cover rule (picture first, avatar otherwise).
- Both display surfaces (row meta line, reading-pane meta line) render from the
  two fields, with the same lazy / no-referrer / hide-on-error treatment the
  cover already uses.

**Non-Goals:**

- No avatar discovery for ordinary feeds: no scraping of the author's page, no
  guessing from `Person.uri`, no lifting an image out of the body.
- No backfill of stored rows; rows written before this change keep NULL author
  fields until their feed is fetched again (re-fetching an X entry also replaces
  the old body that carries the embedded author row).
- No change to the sync document, no per-installation edit of author (both fields
  are ingest-derived like `excerpt` and `image_url`).
- No change to sources other than X now that could carry an author (e.g. the
  Caixin author blog knows the author name); `EntryParts` makes that a later,
  localized addition.

## Decisions

**Two plain columns, no counters, no backfill.** `author TEXT` and
`author_avatar_url TEXT` join `entries` via `COLUMN_MIGRATIONS`, NULL meaning
absent. They are derived data, not shared intent, so they stay out of
`sync_marks`/sync documents and need no `_ctr` columns. Unlike `excerpt` and
`image_url` there is no one-time backfill: an entry's author cannot be recovered
from what was stored before (the body has whatever the publisher put there), and
the next fetch writes it. `upsert_entry` sets both on insert and reassigns them in
the `DO UPDATE` clause exactly as it already does for `excerpt` and `image_url`,
so a publisher's edit — or an X entry re-fetched with the new body — overwrites
the old value; the trade-off is that a feed that temporarily omits an author
loses the stored one, which is the same behaviour as the sibling derived fields
and is accepted for consistency.

**Author parsing lives in `parse_feed_with`, reading `entry.authors` in order.**
For each `Person` the rules are:
1. an `email` value containing a parenthesised name (`x@y (Jane Doe)`) yields the
   parenthesised name;
2. otherwise, a non-empty `name` that is not feed-rs's placeholder (`"author"`,
   `"unknown"`) is the name;
3. otherwise, a non-empty `email` value that does not contain `@` is taken as the
   name (an RSS 2.0 `<author>` holding a plain name);
4. otherwise this person yields nothing and the next is tried.

`feed.authors` is deliberately not consulted — a feed-level author on a
multi-author feed would mis-attribute every entry. This works with feed-rs's
shape rather than around it; the alternative was parsing the raw XML a second
time, which would duplicate the library and diverge from its namespace handling.

**`EntryParts` gains `author: Option<&str>` and `author_avatar_url: Option<&str>`**
(trimmed; empty treated as absent) and carries them into `ParsedEntry`
unchanged. `finish_entry` does not derive an avatar from anything: who knows an
avatar supplies it. `store_feed` passes both to `upsert_entry`.

**X source: author and avatar straight from the user object.** `author` is
`display_name` when non-empty, otherwise `@{screen_name}`; `author_avatar_url` is
the same `avatar.image_url ?? legacy.profile_image_url_https` read that
`author_row` made, empty treated as absent. `body_html` drops the `author_row`
call, so the body is pictures/video posters, text, quote. `summary_html` becomes
empty so `finish_entry` derives the snippet from the body — the opening of the
tweet's own text, skipping the leading images because they carry no text. The
cover keeps its rule by passing the tweet's first picture, when it has one, as
`declared_cover`, and the author avatar otherwise, rather than relying on the
avatar being the first image in the body. `author_line` goes away with its only
caller; `author_row` is only kept if the quoted-tweet renderer still uses it.

**DTOs and UI.** `EntryDto` and `EntryListItemDto` gain `author` and
`author_avatar_url` (JSON `author`, `author_avatar_url`), read by the same
queries and mirrored in `src/api.ts`. `EntryList.vue` renders the avatar (a
`<img>` reusing the cover's `loading="lazy"`, `referrerpolicy="no-referrer"` and
per-entry broken-image set) and the name at the start of `.entry-meta` when
`entry.author` is present; the name span gets `min-width: 0` / ellipsis, the
avatar `flex: none`, and neither is rendered at all when absent so row height and
the touch/pointer control layout are untouched. `ReadingPane.vue` renders the
same pair at the start of `.pane-sub` when `entry.author` is present, ahead of
the feed title and time, with the author name ellipsizing first.

## Risks / Trade-offs

- feed-rs's placeholder `name` for RSS 2.0 `<author>` is a library detail, not a
  documented contract → the parser is covered by tests with real Atom,
  `dc:creator`, RSS 2.0 `email (name)`, bare-email, and plain-name fixtures, so a
  future feed-rs change surfaces as a failing test rather than silent wrong
  authors.
- X entries already stored keep the old embedded author row and author-line
  snippet until re-fetched → accepted (no backfill); the next X refresh upserts
  the same GUID and replaces content and snippet. Entries that have scrolled out
  of the timeline keep the duplication only where the body had it, which is the
  status quo, not a regression.
- `upsert_entry` reassigning `author` can drop a stored author when a feed
  temporarily omits it → same trade-off the sibling derived fields already make;
  if it proves visible in practice, switching the `DO UPDATE` to
  `COALESCE(excluded.author, entries.author)` is a one-line change with no spec
  effect beyond the "re-fetching updates" scenario.
- The list meta line now has one more chunk on narrow rows → the author name
  yields width like the feed label (existing spec limits), and a missing author
  renders nothing, so the current layout only changes for entries that have one.

## Migration Plan

Additive: the two `ALTER TABLE entries ADD COLUMN …` entries run on next open and
are skipped on later ones. Rolling back the code leaves the columns in place
unused; no data is destroyed. No sync format version change, so older builds
ignore the fields.
