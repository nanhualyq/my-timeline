# Design: add-fitgirl-source

## Context

See proposal.md for motivation. The parts that shape this design:

- A source is one struct implementing `sources::Source` (`name`, `paths`,
  `canonical_path`, `collect`) registered in `SOURCES` in
  `sources/mod.rs`. Suggestions, resolution, the unknown-source error, and OPML
  export exclusion are all derived from that registry — one line adds the source
  everywhere.
- Every ingest path funnels through `fetch::parse_feed` → `finish_entry`, which
  sanitises the body (ammonia), derives the excerpt and the cover, and freezes
  identity. The doc on `EntryParts` states the invariant: everything that decides
  how an entry *looks* happens in `finish_entry`, so a second ingestion path
  cannot produce a row that renders differently.
- Measured on the live feed (2026-12): `https://fitgirl-repacks.site/feed/`
  answers `200` to the app's own user agent with no redirect; standard WordPress
  RSS with `content:encoded`; GUIDs are stable permalinks (`?p=68049`); item
  `<description>` is empty, so excerpts fall back to the content's beginning.
  Every game post is the same h3 ladder: post heading → info block (featured
  image) → `Download Mirrors (Direct Links)` → `Download Mirrors (Torrent)` →
  `Screenshots (Click to enlarge)` → `Repack Features` → … . Non-game items
  (digest, upcoming list) carry no Screenshots heading.
- `scraper` is already a dependency (`rowdetail.rs` parses fragments with it).
- Spec conflict: `rss-reader`'s "stored body SHALL be the feed's own content"
  reads as covering every stored entry. Resolved additively (user decision): the
  new `custom-sources` requirement states the relocation for this source, and
  every scenario `rss-reader` guards still holds because the relocation happens
  after `finish_entry` and leaves the body's opening section in place.

## Goals / Non-Goals

**Goals:**

- One file (`sources/fitgirl.rs`) owning all FitGirl-specific behavior:
  fetching, parsing through the shared path, and the Screenshots relocation.
- Rows whose snippet and thumbnail are exactly what the feed's content leads
  with, regardless of the relocation.
- Failure reporting identical to every other ingest path (status travels with
  the error).

**Non-Goals:**

- No render-time (Vue) reordering; site knowledge stays in Rust.
- No generic "hoist Screenshots" rule for ordinary feed subscriptions.
- No OPML export for this subscription — inherent to the `timeline://` route and
  accepted in the proposal.
- No new dependencies, no schema change.

## Decisions

### 1. Collect-time relocation, after `parse_feed`

`collect()` runs `fetch_bytes` → `parse_feed` → relocate → return. The
relocation rewrites `content_html` on the already-finished `ParsedEntry` values,
so `excerpt` and `image_url` — computed inside `finish_entry` from the content
*as published* — are untouched by construction. That is what makes the spec's
"relocation SHALL NOT change the entry's excerpt or cover" true without a second
derivation pass.

Alternatives considered:

- *Render-time in `ReadingPane.vue`* — keeps stored bytes identical to the feed
  and needs no spec delta, but splits site knowledge across Rust and Vue, applies
  only where the frontend renders, and was rejected by decision (explore
  session).
- *Inside `finish_entry`, keyed by host* — would honor the "one policy for every
  ingest path" invariant literally, but `finish_entry` has no host knowledge
  today, threading it in would apply a site rule to every feed's ingest, and a
  source supplying its own body is already an accepted shape (DXY, Caixin build
  bodies themselves).

### 2. The relocation is a pure DOM move on sanitised output

The body has already been through ammonia when the relocation runs, so the move
operates on a document whose active content is already gone; reordering
sanitised nodes introduces nothing the allowlist would have refused.

Algorithm (site file, not shared code):

1. Parse `content_html` with `scraper::Html::parse_fragment`.
2. Find the first heading element (h1–h6) whose text starts with `Screenshots`
   (the feed writes `Screenshots (Click to enlarge)`). None → return the body
   unchanged.
3. The section to move = that heading plus following siblings up to, not
   including, the next heading of the same or higher level.
4. Insertion point = end of the body's opening section = the first heading of
   the body plus its siblings up to the next heading of the same or higher
   level. If the body does not start with a heading, insert at the top.
5. Move the nodes (detach + insert). If the section already sits at the
   insertion point the move is a no-op.

The rule is level-relative rather than `h3`-specific, so the site switching to
`h4` headings does not silently disable it, and it never crosses a section
boundary: `Repack Features` and everything after stay in place.

Alternative considered: string-level surgery on the HTML (find the literal
`<h3>Screenshots…</h3>` and splice) — fragile against attribute quoting and
whitespace, and it would run on markup whose sanitisation output we do not
control.

**Learned during implementation:** html5ever's fragment parser wraps the body
in a root `html` element (scraper's own doctest pins this —
`root_element().child_elements()` reads the content, not the fragment root).
The move therefore has to run on that wrapper's children and serialise with
`inner_html()`; serialising the fragment root would emit `<html>…</html>`
around every stored body. The first version of the relocation silently found no
headings at the fragment's top level and changed nothing — a no-op that looked
like a working rule until a test asserted the heading order. Also measured:
feed-rs recognises `content:encoded` only by the canonical namespace URI *with*
its trailing slash (`…/modules/content/`), and a fixture missing it yields
entries with an empty body rather than an error.

### 3. Identity is the publisher's GUID

`parse_feed` already prefers the entry GUID with a link fallback, and FitGirl's
GUIDs are stable permalinks. No custom identity rule — the shared one applies,
which satisfies "A source decides what identifies its entries" with the least
code. Re-collection therefore upserts (`ON CONFLICT(feed_id, guid) DO UPDATE`)
and read/star state survives.

### 4. Failure mapping stays in the shared helpers

`fetch_bytes` returns `FetchError` with the response status attached;
`parse_feed` returns a message naming what failed. `collect()` maps the parse
error through `FetchError::plain`, so a refusal surfaces as `HTTP <status>` and
a non-feed payload as a parse failure — exactly the semantics the spec's
failure scenario requires, with no source-specific error type.

### 5. Path `feed`, named after the site's own path

Follows the `dxy` convention (`/articles` → `timeline://dxy/articles`):
`fitgirl-repacks.site/feed/` → `timeline://fitgirl/feed`. One path, no open-ended
value, so `paths() = ["feed"]` and the default `path_help` suffice.

## Risks / Trade-offs

- [The publisher renames the Screenshots heading] → The rule silently no-ops
  and screenshots stay buried; nothing else breaks (the body is stored as
  published, which is the status quo). Mitigation: match on the heading's text
  prefix only, keep the rule in one function, and pin the behavior with a
  fixture-derived test so a wording change is visible in review.
- [`rss-reader`'s "feed's own content" sentence vs. the stored rewrite] →
  Resolved additively: the new requirement owns source-collected bodies, and the
  rss-reader scenarios (excerpt from the beginning, cover from the first image)
  are all still met because the opening section is not moved. Recorded per the
  user's decision; no existing spec file is edited.
- [OPML export omits this subscription] → Accepted in the proposal; sync is
  unaffected (custom URLs pair by URL like any other).
- [A future rule change would not reach stored rows] → Not applicable here: every
  collection re-derives `content_html` from fresh feed bytes and upserts it, so
  a rule change takes effect on the next refresh of existing entries.

## Migration Plan

None: no schema change, no backfill. Existing installations gain the source on
upgrade; the subscription is created only when the reader adds it.

## Open Questions

None — placement (directly after the opening section), layer (collect-time), and
the spec conflict (additive) were decided during exploration.
