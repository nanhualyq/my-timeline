## Context

See `proposal.md` — Why. What shapes the approach:

- Covers are derived once at ingest (`fetch::finish_entry`) from either the
  feed's own metadata (`media:thumbnail`, an image `media:content`, an image
  enclosure) or the first `<img>` in the body, and stored in
  `entries.image_url`. `content_html` is stored separately, sanitized, and is
  the feed's own markup.
- The reading pane (`src/components/ReadingPane.vue`) renders `entry.content_html`
  with `v-html` into `article.content`, which is the pane's scroll port. The
  pane currently receives an `Entry` that carries no cover.
- The list's rows already render `image_url`, so a reader has seen the cover
  once, at thumbnail size, before opening the entry.
- The bundled collectors (`douban`, `caixin`, `dxy`) write the cover into the
  body themselves, so this change is mostly about plain RSS entries whose cover
  arrives as metadata.

## Goals / Non-Goals

**Goals:**

- A text-only entry with a cover opens to an article that shows that cover, at a
  size that reads as the article's lead image.
- No body that already carries media changes appearance in any way.
- Stored data keeps meaning what the `rss-reader` spec says it means: the stored
  body is the feed's own content.

**Non-Goals:**

- Fixing cover *derivation* (which image is chosen). The lead image shows
  whatever `image_url` holds, the same URL the row shows.
- Re-fetching, re-writing or backfilling stored bodies.
- Lazy loading, lightbox, zoom, or making the lead image clickable.
- Detecting an image that is too small, a tracking pixel, or one that fails
  inside the body: a body image counts as media whatever its size or fate.

## Decisions

**Render the lead image at read time instead of embedding it into the stored
body at ingest.** The alternative — appending `<img src="{cover}">` to
`content_html` when ingest finds no image — would need no pane change, but it
contradicts the existing requirement that the stored body is the feed's own
content, would be invisible to bodies written before this change, and could not
avoid duplication for a feed that later puts the same picture in its body. It
also makes the sanitizer's job less honest: the pane would be rendering markup
that no publisher wrote.

**The cover travels with the entry.** `db::EntryDto` and its
`SELECT`/`map_entry` pair gain `image_url`, and `src/api.ts`'s `Entry` gains it,
so the pane renders from what it fetched. The alternative — passing the
selected list row's `image_url` from `App.vue` as a prop — was rejected: the
list row is a separate response that paging, refresh or a sync pull can replace
or drop while the entry stays open, and the pane would then show a cover that
belongs to no entry it is displaying. One field on the payload is cheaper than
prop plumbing through three layouts, and the entry is the only thing the pane
knows about.

**Decide "the body carries media" on the client, over the same HTML the pane
renders.** A memoized computed sets `content_html` on an inert
`document.createElement("template")` and queries `img, picture, video, audio`.
A template's content is inert: no request is issued and nothing executes, which
is why `innerHTML` on a detached `<template>` is safe for untrusted markup, and
jsdom supports it so the rule is testable in the existing `npm test` layer. The
alternative — returning a `body_has_media` boolean from Rust — was rejected:
it puts stored-HTML internals on the wire and can disagree with what the pane
actually renders if the two ever diverge. Using `DOMParser` instead of a
template would work too, but a template cannot be persuaded to load anything.

**A body whose only image is broken still counts as carrying media.** The pane
cannot know an image failed until it has tried, and second-guessing it would
mean the lead image appears late or not at all depending on the network. The
same choice is already baked into cover derivation, which takes the body's
*first* image without judging it.

**The lead image is drawn inside the article, above the body markup.** The
scroll port is `article.content`, so a figure outside it would either not scroll
or push the article into a smaller box; drawing it inside keeps the header
fixed and lets the cover scroll away with the text, as the mock in the request
shows. The body's `v-html` therefore moves from `article.content` onto a child
`div.content-html`, with the figure a sibling before it. `.content :deep(img)`
and the other descendant rules keep applying, and the swipe handler stays on the
article so the figure is part of the article's drag area. The figure contributes
no text, so `articleText()` — which `innerText`-reads the article for sharing —
is unaffected.

**Sizing: fit the width, cap the height, never crop.** `max-width: 100%` with
`max-height: 45vh` and `object-fit: contain`, centred with a bottom margin. A
fixed-height crop (`cover`) would cut a poster's title off; an uncapped
`max-width: 100%` lets a 2:3 poster take the whole window before any text
appears. 45vh is the same fraction of the viewport the entry list's own two-line
row already trades away, and it leaves the article's first paragraph on screen.

**A failed cover is remembered per entry, not globally.** The pane is reused for
the next entry, so the "this cover failed" flag stores the entry id it belongs
to and is compared against `entry.id`; a 404 on one entry's cover must not hide
the next entry's. This mirrors how the list keeps `brokenCovers` by entry id.

**Alt text is the entry's title**, matching what the collectors write into the
body image they generate, so a screen reader hears the entry named once rather
than a bare illustration.

## Risks / Trade-offs

- [A `media:content` cover that is actually one frame of a photo series now
  leads the article] → height cap and `contain` keep it subordinate to the text,
  and it is what the list row already treated as the entry's picture.
- [The lead image needs one request the entry may not have made before] → the
  list row already requested the same URL, so the webview usually serves it from
  cache; where it does not, it is one image on a deliberate open, and a failure
  is silent.
- [Text shifts down when the cover finishes loading, since no aspect ratio is
  reserved] → only the top of a freshly opened article moves, and the pane
  resets its scroll position on entry change; reserving a fixed aspect box would
  instead leave an empty band for every cover whose ratio differs.
- [A body whose first image is a tracking pixel suppresses the lead image] →
  accepted; the cover derivation makes the same assumption, and guessing at
  image size would need the image fetched first.

## Verification notes

Measured on the desktop debug build over CDP, at a 1200x800 window (580 px wide
article), against a fixture feed whose entries cover each case:

- A 600x1200 poster cover renders 180x360 — the 45vh cap, aspect preserved — and
  a 1600x400 banner renders 540x135 — the pane's width, not the cap. Neither adds
  horizontal scrolling (`scrollWidth === clientWidth`).
- An entry whose body carries its own `<img>` gets no `.lead-cover`, and the body
  image still renders.
- A cover that 404s is removed by the `error` handler: no figure, no placeholder,
  body intact, and the list row hides the same broken cover on its own.
- `article.innerText` equals `.content-html.innerText` in every case, so the
  shared article text is unchanged — the lead image contributes no characters.

## Migration Plan

None. `image_url` is already a column on `entries`; the change only reads it in
one more query. No ingest, backfill, sync-document or storage change, so old and
new installs render existing entries identically except that text-only entries
with covers now show them.
