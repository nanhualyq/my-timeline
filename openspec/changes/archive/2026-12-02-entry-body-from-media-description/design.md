## Context

See `proposal.md` — Why. Two facts about the current code shape the approach:

- `feed-rs` 2.4.0 models Media RSS as `Entry::media: Vec<MediaObject>`, one object
  per `media:group` or a single default object for loose `media:*` elements, and
  puts `<media:description>` on `MediaObject::description: Option<Text>`. The
  text is therefore parsed and available at ingest; nothing in this repo reads it
  (`rowdetail::declared_cover` reads `thumbnails`, `content` and image
  enclosures only).
- Every ingest path — a feed parsed by `fetch::parse_feed`, and each collector in
  `src-tauri/src/sources/` — meets at `fetch::finish_entry`, which owns the body
  choice, the sanitiser, the snippet and the cover. Nothing else chooses what an
  entry's body is.

`ReadingPane.vue` renders `content_html` directly with `v-html`, so an empty body
shows a header over blank space; there is no placeholder rule to change.

## Goals / Non-Goals

**Goals:**

- An entry that only Media RSS describes gets a body and a snippet in the row
  and in the pane.
- One place decides it: `finish_entry`, so a collector's entries behave the same
  way and the rule is testable without a parser.

**Non-Goals:**

- Repairing already-stored entries whose body was dropped at ingest before this
  change. The media metadata was never stored, so the text cannot be recovered
  from the row; a re-fetch repairs it (see Risks).
- Reading any other Media RSS field as body text: `media:title`,
  `media:keywords`, `media:credit`, `media:text`.
- Changing the cover rules, `rowdetail::declared_cover`, or the frontend.

## Decisions

**The fallback is a third element of the body chain, not a merge.** A body is
chosen as content, else summary, else media description — exactly one of them is
stored. Alternative rejected: appending the description to a summary, which
would double a summary that the publisher also wrote into the description, and
would change rows that render correctly today. This keeps the change strictly
additive: the only entries whose stored bytes move are the ones with an empty
body, which today have nothing to lose.

**It lives on `EntryParts`, not inside `parse_feed`.** `EntryParts` already is
"what an ingestion path knows before the shared rules run", so a new field
(`fallback_html`) is the natural home: `parse_feed` fills it from
`Entry::media`, collectors pass nothing, and `finish_entry`'s existing tests can
exercise the rule directly. The alternative — special-casing media inside
`finish_entry` from a `&Entry` — would drag `feed-rs` into the collector path and
make the collector variants of `EntryParts` unavailable to the tests.

**First non-empty description wins, in document order.** A feed can carry several
`MediaObject`s; `declared_cover` already resolves its own conflicts by taking the
first match in order, so the body follows the same rule instead of inventing a
precedence (longest, most-recent, largest image).

**The description goes through `sanitize::entry_html` like any other body.**
`feed-rs` types it as `text/plain`, but publishers routinely put escaped markup
or CDATA HTML in it. Sanitising is what a body gets; it also collapses a stray
`<` into a character reference rather than letting it break the pane, and lets a
description that genuinely holds paragraphs render as paragraphs. Alternative
rejected: converting to plain text first with `rowdetail::plain_text`, which
would flatten one publisher's `<p>` structure while the summary path keeps it.

**`media:title` is deliberately excluded.** For a photo or video item it captions
the enclosed media and usually repeats the entry `<title>`; using it as a body
would put a title in the pane as though it were content, and it would have to
compete with the entry title's own "(no title)" placeholder.

## Risks / Trade-offs

- **A description that is only a credit line** ("Photo: Reuters") becomes the
  whole body of that entry. It is still better than a blank pane, and it is what
  the publisher wrote; if a real feed turns out to carry such lines at scale, a
  length floor is the next step, not a different rule.
- **Some feeds repeat the summary in the description**, truncated. Never visible
  as a duplicate: the summary wins whenever it exists, so only entries with no
  summary reach the description.
- **Existing blank rows do not heal until their feed is fetched again.** Accepted
  rather than adding a migration: the text is not stored, and re-fetching is the
  only way to obtain it. Because `db::upsert_entry` overwrites `content_html`
  and `excerpt` on conflict, the next refresh of that feed repairs the rows
  in place, with identity, read state and stars intact — no new backfill flag,
  no renumbering of `created_at`.
- **Nothing else moves.** The column already exists and the sync document carries
  entry content only by reference to identity, so no format version changes and
  an older build reading a newer library sees a normal body.

## What the implementation learned

Measured against `feed-rs` 2.4.0 and the running dev build:

- **A `media:group` is one `MediaObject`, and its description is populated.**
  A fixture that wraps `media:content` and `media:description` in a `media:group`
  yields the description on `media[0]`, so "first non-empty in document order"
  is reachable in the shape publishers actually write, not only for loose
  `media:*` elements.
- **`MediaObject::description` is typed `text/plain` but routinely holds
  markup.** In the fixture, an escaped `<p>A <b>paragraph</b> & a tail.</p>` with
  a following `<script>` came out of the sanitiser as `<p>A <b>paragraph</b> &
  a tail.</p>` with the script gone — the opposite of what `plain_text` would
  have produced, which is why the body path and not the excerpt path was chosen
  for it. `content_type` on that field cannot be trusted as a signal.
- **The body chain is "first candidate carrying non-whitespace", literally.**
  `finish_entry` collects body, summary and fallback into one ordered list and
  takes the first non-blank, so a body of spaces or newlines falls through to
  the summary instead of being stored as the entry's text.
- **No existing subscription of the dev library changed.** Every feed with a
  body already had a `description` or `content:encoded`; the collectors pass no
  fallback at all. The rows that gain a body are the previously blank ones, and
  they gain it on their next fetch — verified in place: a row blanked by hand
  came back with its body and excerpt, `id`, `created_at`, `is_read` and
  `is_starred` unchanged, and `new_entries: 0`.
