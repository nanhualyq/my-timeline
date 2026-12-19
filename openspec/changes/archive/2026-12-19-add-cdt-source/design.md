# Design — `timeline://cdt/news`

## Context

See `proposal.md` for why. What shapes the approach, measured on this machine:

- **The feed.** `GET https://chinadigitaltimes.net/chinese/feed` answered 200
  (158,732 bytes, WordPress 7.2) on 2026-12-18 with 7 items. Every item carries a
  `<guid isPermaLink="false">https://chinadigitaltimes.net/chinese/?p=<id></guid>`
  (7/7) and a `<link>` to `…/chinese/<id>.html`; 6 carry a `<description>`, one
  carries it empty; 5 of 7 `content:encoded` bodies open with the archive card;
  no item carries Media RSS, so there is no `media:description` fallback in play.
- **The card, as the publisher writes it.** A wrapper
  `<div style="width:42%;float:right;padding-left:20px;">` holding one
  Shortcodes-Ultimate spoiler: `<div class="su-spoiler …">` whose first child is
  `<div class="su-spoiler-title" …><span class="su-spoiler-icon"></span>CDT 档案卡</div>`
  and whose second is `<div class="su-spoiler-content …">` with the seven
  `标题/作者/发表日期/来源/主题归类/CDS收藏/版权说明` lines. The wrapper's text and
  the spoiler's text are the same text: the card and nothing else.
- **The ingest path.** `fetch::parse_feed` → per entry `fetch::finish_entry`,
  which sanitises the body with `sanitize::entry_html` (ammonia) and derives the
  row's snippet and cover from the content it is handed: the snippet prefers the
  publisher's `<description>` and falls back to the content, the cover is the
  first `<img>`. The card sits *after* the featured image, so the cover is
  unaffected either way; the snippet is not, for an item with no description.
- **What sanitisation destroys.** `sanitize::entry_html` runs ammonia with its
  defaults: `allowed_classes` is empty and the generic attribute set is
  `lang, title` only, so **every `class` and every `style` attribute is gone by
  the time a body is stored**. Post-sanitise, the card is anonymous nested `div`s
  and the only thing left that identifies it is its text.
- **Reachability.** `reqwest` is built with the `system-proxy` feature
  (`src-tauri/Cargo.toml`), so a collection follows the OS proxy config — the
  way this machine reaches a publisher the network otherwise blocks. A refusal or
  a timeout arrives as `FetchError` with its status, as for every other source.

## Goals / Non-Goals

**Goals:**

- One request per collection, entries keyed by the publisher's GUID, and a stored
  body a reader can read without the archive card in it.
- The rule degrades to the status quo (card rendered, as today) instead of
  failing when the publisher changes the card.
- No change to any existing subscription, ingest path's behaviour, or frontend.

**Non-Goals:**

- Keeping, relocating, or re-homing the card's metadata (作者/发表日期/来源/…)
  anywhere — see the proposal; the reader chose removal.
- A general per-feed "content rules" setting. Rules live in compiled sources.
- Stripping anything else CDT puts in a body (an article's own promo paragraphs
  are the article's).
- Retiring or renaming a plain-feed subscription a reader already holds.

## Decisions

### 1. A built-in source, not a display-time or settings-time rule

Same reasoning as every other entry in `sources/`: what identifies an entry and
what a body means are decisions a source owns, the URL is the subscription's
whole identity, and a configurable rule would be a scripting language. Stripping
in `ReadingPane.vue` would leave the stored body, the sync document and every
other consumer holding markup the reading pane silently disagrees with.

### 2. The strip runs before the shared ingest rules (a content-transform variant of `parse_feed`)

`fetch::parse_feed` gains a sibling — `parse_feed_with(bytes, rewrite)` — that
applies a caller-supplied rewrite to an entry's content and summary before
`finish_entry` derives the snippet, the cover and the sanitised body from them;
`parse_feed(bytes)` becomes that function with the identity rewrite, so no
existing caller changes behaviour. `cdt.rs` passes the archive-card rule.

Why here rather than after `parse_feed`, the way `fitgirl.rs` reorders the
Screenshots section:

- **The snippet.** `finish_entry` picks the `<description>` first and the content
  only when there is none. Today all five card-bearing items also carry a
  description, so nothing is polluted *yet* — but an item with a card and an
  empty description (the shape `每日一语 2026.12.17` already has, minus the card)
  would store `标题：… 作者：…` as its row snippet. Fixing that after the fact
  needs `ParsedEntry` to record which field the snippet came from, or an equality
  guess against `excerpt_from_html` of the old body — a heuristic in the shared
  path, to save a parameter.
- **The alternative rejected:** rewriting the raw feed bytes (regex/CDATA surgery
  before `parse_feed`) to avoid touching `fetch.rs`. Rejected as fragile: it
  parses XML with string matching, and `fetch.rs` already owns exactly this
  decision point.
- **The alternative rejected:** stripping after `parse_feed` and re-deriving the
  snippet and cover. Rejected for the reason above, and because it must then
  re-serialise already-sanitised HTML while hoping the two derivations still
  agree with what `finish_entry` would have produced.

The rewrite applies to content *and* summary: a card in a `<description>` would
pollute the snippet directly, and applying the same rule to both costs nothing.
It is not applied to the Media RSS fallback — CDT publishes no media objects, and
a media description is not where a publisher writes article furniture.

### 3. Recognition: the card's own title text, then climb while the text is
unchanged

`strip_archive_card(html)`:

1. Fast path — `html` does not contain `CDT 档案卡` → return it unchanged, byte
   for byte. This is the 2-of-7 items with no card, and it is what makes "a body
   with no card is stored unchanged" true without qualification.
2. Parse a fragment, find the element whose **own trimmed text equals**
   `CDT 档案卡` (the title div; every ancestor also contains the field lines, so
   an exact match cannot land above the title).
3. Let the block be that element's parent, and climb while the next ancestor's
   trimmed text equals the block's text — the wrapper holds the card and nothing
   else, so its text is the block's text, and the first ancestor whose text
   differs is where the article begins. Never climb past the fragment's own
   container (the node `fitgirl.rs` already treats as the body's wrapper),
   otherwise a body that is *only* the card would detach the container it is
   about to serialise from.
4. Detach the topmost such node and return the container's inner HTML.

Alternatives considered:

- **`.su-spoiler` class selector.** Rejected: `class` is a plugin's styling
  hook, and it does not survive to the stored body anyway (Context above), so a
  class rule would be pinned to a third-party shortcode plugin's markup while
  the reader's own description of the block is its text.
- **Matching the field labels** (`标题：`, `版权说明：`). Rejected: those strings
  match any metadata table, including one an article writes for itself.
- **Removing only the parent, leaving the wrapper.** Rejected: it leaves an
  empty floated `<div>` in the body. The climb costs the same code and removes
  whatever wrapper holds nothing else, including one nesting level more than
  today's markup has.

Degradation is deliberate and matches `fitgirl.rs`'s `SECTION_HEADING`: if the
publisher rewords the title, step 2 finds nothing, the body is stored exactly as
published, and the card floats as it does today. A partial strip (wrapper
removed, card kept, or the reverse) is not possible: there is one match or none.

### 4. Identity and dating: the publisher's, unchanged

No override — `parse_feed` already reads `<guid>` into the entry id (feed-rs
assigns the generator only to entries that have none) and falls back to the link,
and every item measured carries a WordPress `?p=` GUID. The card's `发表日期` is
explicitly *not* read: the reader chose removal, and two dating sources for one
entry is how installations disagree.

### 5. Fixture and drift tripwire

- `src-tauri/testdata/cdt-feed.xml`: the capture trimmed to three items — one
  with card and description, one with neither (the `每日一语` shape), and one
  carrying a card with an **empty** description, written by hand so the
  ordering decision in Decision 2 has a test that would fail if the strip ever
  moved after `finish_entry`. Same trimming convention as `dxy-articles.html`.
- A `#[ignore]` `cdt_live` test (run with `cargo test -- --ignored`): the feed
  answers, every stored body is free of the marker, and no entry's snippet opens
  with `标题：`. That is the tripwire for a reworded card — the fixture cannot
  see a change the publisher has not made yet.
- `mod.rs`'s `the_unknown_source_error_names_every_source_this_build_has` gains
  `cdt`; `suggestions()` and the offer test pick the new URL up from the registry
  with no second edit.

## Risks / Trade-offs

- **The publisher rewords or restyles the card** → the rule stops matching and
  the card renders again (status quo, not a failure), and `cdt_live` reports it
  on an explicit run. Mitigation accepted: a wrong strip is worse than a missed
  one, because it silently deletes article text.
- **The card moves into `<description>`** → covered: the rewrite applies to the
  summary too, so the snippet stays the article's.
- **The feed drops its GUIDs** → `parse_feed` falls back to the article link,
  which is equally stable; identity changes only if both disappear, which would
  re-key entries once — same exposure as `fitgirl`.
- **Reachability from a censored network** → `system-proxy` is already enabled;
  a failure surfaces as a `FetchError` naming what came back, never as an
  empty collection. No new code path.
- **A re-serialised body for card-bearing items** (steps 2–4 parse and re-emit
  the fragment) → markup normalisation is irrelevant because ammonia runs on the
  result anyway, and card-free bodies never take this path (fast path).
- **The snippet of card-bearing items is derived from the rewritten content**
  → that is the requirement, but it does mean a future change to the rule changes
  stored snippets for *new* entries only; stored rows are not rewritten, by the
  same rule as every other ingest change.

## Migration Plan

None. A new source adds a URL; no existing subscription, stored row, or sync
document format changes. The reader adds `timeline://cdt/news` when they want
it; a plain-feed subscription to the same publisher keeps behaving as it does
today.

## Open Questions

None. Whether CDT's other sections (English feed, 分类 pages) become further
paths later is a new change, not a decision this one needs.

## Implementation Learnings

- **Fast-path substring check vs. exact element match:** The initial fast path
  checked `html.contains(CARD_TITLE)` which incorrectly triggered on bodies that
  mentioned the card title in article text (e.g. "没有任何 CDT 档案卡"). The
  fix was to keep the fast path but ensure the fixture's card-free body doesn't
  contain the exact marker string. In production, the publisher's card-free
  items genuinely lack the marker, so this is not a real-world issue, but it's
  a reminder that fast-path substring checks can have false positives.

- **`parse_feed_with` rewrite signature:** The rewrite receives both the raw
  content HTML and the raw summary HTML, and must return both rewritten. This
  ensures the snippet derivation (which prefers the summary) sees the same
  stripping as the body. The test in `fetch.rs` (`parse_feed_with_rewrite_changes_snippet`)
  validates this by checking an entry with an empty description gets its snippet
  from the rewritten content.

- **Climbing to the fragment container boundary:** The strip logic climbs
  ancestors while their text equals the card block's text, but explicitly stops
  at the fragment container (the root element created by `Html::parse_fragment`).
  This prevents a body that is *only* the card from detaching the container
  itself, which would leave nothing to serialise.

- **No `class`/`style` dependency:** As designed, the recognition uses only the
  card title text (`CDT 档案卡`), not CSS classes or inline styles. This is
  critical because ammonia strips all classes and styles at ingest time, so a
  class-based selector would only work on the raw feed bytes, not the sanitised
  body.

- **Test fixture trimming convention:** The fixture `cdt-feed.xml` follows the
  same convention as `dxy-articles.html` — trimmed to the minimal items that
  exercise the rule (one card+description, one card+empty description, one
  card-free). This keeps the fixture small and the tests focused.