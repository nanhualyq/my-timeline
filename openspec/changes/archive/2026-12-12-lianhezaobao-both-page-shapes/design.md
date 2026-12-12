## Context

See `proposal.md` — Why the reader needs one subscription to survive two page
shapes. What shapes the approach, measured from the two pages the user saved
from `https://www.zaobao.com.sg/news/china` on the same day from two different
access IPs (`1.html` and `2.html`, now the basis of this change's fixtures):

**The publisher serves two mutually exclusive page shapes for one URL, chosen
by the egress that asks.**

| | `1.html` (IP-A) | `2.html` (IP-B) |
| --- | --- | --- |
| shape | React Router streaming payload: `<div hidden id="S:0"><script>window.__reactRouterContext.streamController.enqueue("…")` | Astro v7.4.0, list under `data-testid="article-list"` |
| `S:0` / `enqueue(` | 1 / 1 | 0 / 0 |
| `article-list` / `<article>` | 0 / 0 — the page carries **no article markup at all** (`article-link` occurs 0 times) | 1 / 27 cards |
| address behaviour | **served directly, no redirect**: `og:url` is `…com.sg`, no `<link rel="canonical">` | `<link rel="canonical">` and `og:url` are `https://www.zaobao.com/news/china`, i.e. the `.com.sg` URL 302'd here |
| articles | 24, all inside the payload | 27 cards |
| fields per article | `id, title, timestamp` (epoch seconds), `thumbnail`, `category_label`, `summary`, `item_type`, `href`, `altText`, `thumbnail_caption` | title, relative `href`, one time label, optional image; **no summary** |

**The articles are the same articles.** All 24 legacy `href`s occur among the
27 Astro hrefs (24/24 overlap; the Astro list holds 3 newer cards), every href
in both shapes is the relative `/news/china/storyYYYYMMDD-<id>` form. The
timestamp of the first legacy article (`1797059077`) is `2026-12-12 15:04:37`
at UTC+8, the same day its address states. So one identity rule covers both
shapes, and a subscription whose egress flips between them keeps one row per
article.

**Today's source fails on the legacy shape.** `parse_list` looks for
`[data-testid="article-list"]`, which occurs 0 times in `1.html`, so an
installation whose fetch lands there gets the named failure `no article list` —
correctly visible, but a subscription that could collect does not. The
replaced `my-rsshub` route is the mirror image: it reads `$('[id="S:0"]
script')` → `enqueue("…")` → an index map into `articles`, and returns `502`
on the Astro shape.

**Addresses.** From this machine `www.zaobao.com.sg` CloudFront-302s to
`www.zaobao.com` (ESA), and every probe of both hosts — two user agents, two
`Accept-Language` values, an independent egress — answered the Astro shape;
`S:0`/`enqueue(` never occurred. The legacy shape has been observed only on
`www.zaobao.com.sg` itself, answered `200` without a redirect. So `.com.sg` is
the address that has demonstrably produced *both* shapes, and `.com` only one.

**What the source already has:** `fetch::fetch_bytes` (timeout, UA, non-2xx →
`FetchError`, follows redirects and returns the final URL), `scraper`,
`serde_json` (both already dependencies), `fetch::finish_entry` (sanitising,
excerpt, cover rules), and the entry upsert whose `published_at =
COALESCE(excluded, stored)` rule decides what happens when the two shapes state
different precisions for the same article.

## Goals / Non-Goals

**Goals:**

- One collection of `timeline://lianhezaobao/china` succeeds on whichever
  shape the fetch lands on, and fails naming what came back only when the page
  is neither shape.
- The same article is the same stored entry whether it was collected from the
  legacy payload or the Astro list — no second row when an egress flips.
- The legacy shape's richer statements (exact timestamp, summary, thumbnail)
  are used when they are present; the Astro shape keeps today's behaviour.
- The two shapes are covered by tests that reach the network by no means —
  one real capture each.

**Non-Goals:**

- Changing `my-rsshub` or retiring it. It keeps working while its egress sees
  the legacy shape; this change depends on neither.
- The other nav sections (`world`, `singapore`, `sea`) — unchanged, still one
  path.
- Pagination or the list's signed load-more endpoint (see the archived
  `add-lianhezaobao-source` change: signature-gated, 204 to unsigned requests).
- Collecting *both* shapes in one collection (two requests, merged windows).
  One request answers with one shape; the two captures show they are served
  exclusively, not blended.
- Fetching article pages for anything the page itself does not state.

## Decisions

### One request, two parsers, in a fixed order

`collect()` stays one `GET`. The bytes go through one entry point that tries,
in order:

1. **the Astro list** — `[data-testid="article-list"]` present → parse
   `article` cards exactly as today;
2. **the legacy payload** — otherwise, a script inside `[id="S:0"]` carrying
   `enqueue("` → decode it and walk the index map;
3. otherwise → the existing named failure, with the message now naming *both*
   shapes it looked for (`no article list and no S:0/enqueue payload`), because
   "what came back" is now two possibilities and a message naming one of them
   would misdirect whoever reads it.

Order matters only as a tiebreaker that can never fire (measured: the shapes
are exclusive in both captures: 0 overlap), so it is chosen for cheapness —
the list hook is one selector over the document, the payload path decodes a
JSON string. Alternative considered and rejected: detecting the shape by
`<meta name="generator">` first — it is a third condition on a document we
have already parsed for the real one, and the legacy page has no generator tag
at all, so it would still fall through to the same two checks.

### The payload walk is my-rsshub's walk, ported

The legacy shape is not markup; it is the framework's own serialization, and
the only proven reader of it is `my-rsshub/app/lianhezaobao/route.ts`. Port it
faithfully rather than re-deriving:

- select the script under `[id="S:0"]` with `scraper` (the same element
  `$('[id="S:0"] script')` takes);
- find `enqueue("`, scan to the closing quote honouring `\\` escapes, and
  JSON-parse the literal to get the inner JSON text;
- `serde_json::from_str` that text into a `Value::Array` (214 elements in the
  capture);
- `data.indexOf("articles")` → the next element is the list of indices into
  that array; each indexed element is an object whose keys are `_N` (key =
  `data[N]`) and whose values are indices (value = `data[v]`); keep objects
  that yield both an `id` and a `title`.

This is an index map, not a schema: the array mixes strings, numbers, objects
and lists, and the walk treats it the way the route that works in production
does. Alternatives considered and rejected:

| alternative | why not |
| --- | --- |
| regex for `enqueue("…")` | the argument is a JSON string with escaped quotes; a regex that gets nesting/escaping right is the same scan, minus the testability. |
| evaluate the page's JS | no JS runtime in the source, and the payload is data the page already embedded as text. |
| read `dailyList` instead | that script belongs to the *Astro* page (2 occurrences in `2.html`, 0 in `1.html`); the legacy page's payload is its only article data. |

### The fetch address becomes `.com.sg`; identity stays `.com`

- `LIST` (what is fetched) → `https://www.zaobao.com.sg/news/china`. That is
  the address both captures came from, the address the replaced subscription
  and `my-rsshub` fetch, and the only one where the legacy shape has been
  observed answering `200` directly. `fetch_bytes` follows redirects, so the
  Astro case simply keeps landing on `.com` as it does today (the 302 is
  CloudFront-edge cached: `Age: 519` when measured).
- `ORIGIN` (guid/link) and `site_url` stay `https://www.zaobao.com/...` —
  the host the article pages and the Astro page declare canonical, and the
  form every stored entry already uses, so switching the fetch address changes
  no stored identity.

Alternatives considered: keeping `.com` (the legacy shape has never been
observed there; the compat feature could be dead on arrival for the egresses
that need it); trying `.com` then falling back to `.com.sg` (a second request
and a second error path for a redirect that costs one edge-cached hop).

### One identity rule, two time sources, fields taken where stated

| | legacy payload | Astro card |
| --- | --- | --- |
| guid / link | `https://www.zaobao.com` + `href` | unchanged (same rule) |
| `published_at` | `timestamp` epoch seconds → RFC3339 UTC (exact, e.g. `2026-12-12T07:04:37+00:00`) | unchanged: label rule (clock/age/day) |
| excerpt | `summary` (present on 24/24 captured articles) | none — the list states none |
| cover | `thumbnail` (all on `cassette.sphdigital.com.sg`, which serves with any Referer) | unchanged (`dss0.zbstatic5.com`, `no-referrer`) |
| dropped fields | `id`, `category_label`, `item_type`, `altText`, `thumbnail_caption` — none is an address, a time, a summary or a cover | — |

- **Both shapes' hrefs are relative and identical in form**, so the existing
  `absolute()` rule yields byte-identical guids across shapes — verified
  24/24 overlap between the captures. This is what makes an egress flip
  invisible to the store.
- **`item_type` is not a filter.** The payload's 24 articles include `video`
  items; every one has a `/news/china/story…` address and is a china-channel
  item the reader would want, which is what `my-rsshub` ships too. Filtering on
  it would silently drop articles the replaced feed carried.
- **Precision can move under `COALESCE`.** An article first collected from the
  legacy payload stores `15:04:37`; an Astro re-collection states `15:04`, and
  the upsert's `published_at = COALESCE(excluded, stored)` takes the
  newer, less precise value — a ≤59 s shift on the same ordering day, and an
  age-labelled re-collection (`NULL`) keeps the exact stored time. Accepted:
  identity is the address, and the day is the address's day in every branch.
  The reverse order (arrival-dated first, exact timestamp later) *gains*
  precision, which is the upsert behaviour the archived change already
  verified.
- **The summary goes through `finish_entry`** like every other source's
  (`caixin`, `dxy` already feed it HTML/text there), so sanitising, excerpt
  derivation and the empty-body rules are inherited, not re-implemented. The
  spec's "the list states no abstract" sentence becomes "carries the summary
  the page states, when it states one".

### Fixtures: one real capture per shape

- `src-tauri/testdata/lianhezaobao-china-legacy.html` — `1.html` trimmed the
  way the Astro fixture is trimmed: the `<div hidden id="S:0">…</div>` payload
  and enough shell to select it, dropping ad/analytics markup (161 KB → the
  payload is ~9.4 KB of inner JSON).
- `src-tauri/testdata/lianhezaobao-china.html` — stays the captured list; the
  user's `2.html` matches its shape (27 cards, same hooks), so it is not
  replaced, only cross-checked while implementing.
- Tests pin: both shapes parse; both yield entries with the *same* guid for
  the same href (the cross-shape identity test); the legacy branch maps
  timestamp/summary/thumbnail; a page that is neither shape fails with a
  message naming both; the payload's index-map walk is exercised against the
  real capture, not a hand-built array.
- The existing `#[ignore]`d live test keeps reaching the network only on
  demand; which shape it answers is the egress's business and is asserted only
  as "entries exist, all on the canonical host".

## Risks / Trade-offs

- **The legacy shape is a migration leftover, not a contract.** The publisher
  may drop it the day the rollout finishes — or the Astro shape may disappear
  somewhere else entirely. → Mitigation: this is exactly the failure mode the
  dual parser removes; each branch is independently tested against a real
  capture, and a page that is neither shape fails visibly rather than
  collecting nothing. The change ages gracefully whichever way the migration
  lands.
- **The index map is framework serialization.** Its array layout can change
  with a framework upgrade even if `enqueue(` survives. → Mitigation: the walk
  is ported from the route that demonstrably works against this exact capture,
  every step is tested against the capture, and a layout change surfaces as a
  named payload failure, not as a silent empty collection.
- **`.com.sg` may one day redirect to something that serves neither shape, or
  serve a third thing.** → Mitigation: one redirect hop today (`Age`-cached),
  and any unrecognised answer takes the same named-failure path; the final URL
  `fetch_bytes` already returns is available for that message if it proves
  useful.
- **The two shapes report different item counts (24 vs 27) and different
  field precision**, so what a collection yields depends on where it lands.
  → Mitigation: both are "the items the list holds when it is collected" —
  the window semantics the spec already states; identity and ordering day are
  identical across shapes, so the difference is coverage, not correctness.
- **The summary arrives only from one shape**, so the excerpt a reader sees
  can appear or vanish with the egress. → Mitigation: stated in the spec
  ("when the page states one") rather than implied; the row already renders
  title and cover with no excerpt, so absence is the shape it was designed
  for. Note the upsert sets `excerpt = excluded.excerpt` (no `COALESCE`), so a
  re-collection from the Astro shape — which states no summary — does erase an
  excerpt the legacy shape had stored. Accepted: the excerpt is a statement of the page just read, not
  cumulative state; read/star state is untouched either way.
- **No test reaches the network**, so the third thing the publisher could
  serve is caught by the first real collection, not by `cargo test`. →
  Mitigation: unchanged policy of this repo; the named failure is the signal.

## Measured during implementation

**This egress answers the Astro shape, through the redirect, with the app's
own fetcher.** `cargo test lianhezaobao_live -- --ignored` passed, and a
probe with the `my-timeline-rss/0.1` user agent against the new fetch address
(`www.zaobao.com.sg`) answered `302` → `https://www.zaobao.com/news/china`,
which carried `data-testid="article-list"` and zero `enqueue(`. The legacy
shape remains observed only as a direct `200` from `.com.sg` (capture
`1.html`, `og:url` still `…com.sg`), so the redirect-following path is the one
exercised live here and the direct path by the fixture.

**`scraper`'s `ElementRef::text()` does include a `<script>` element's own
text**, so the `enqueue("…")` extraction needs no raw-HTML substring scan:
`Selector::parse("[id=\"S:0\"] script")` reaches the payload, and the literal
scan runs on the script's text. Verified by the fixture tests, which decode
all 214 array elements through that path.

**The two captures share no href** — they were saved on different days
(existing fixture `story20261207…`, legacy capture `story20261212…`) — so the
cross-shape identity test could not compare an address present in both files.
It instead builds an Astro card for the payload's first address from the
capture's own card markup with only the address string swapped (the same
technique the `DAY_CARD` const uses), and asserts both branches produce
`https://www.zaobao.com/news/china/story20261212-10144278`. The task's
wording ("present in both fixtures") is what this replaces.

**Real-app run over CDP (dev build, WebView2), 2026-12-12:** adding
`timeline://lianhezaobao/china` created `联合早报 - 中国新闻` with no error and
collected 27 entries on submit; an explicit "Refresh all feeds" kept 27
entries with no error text anywhere, 20 row covers loaded (`naturalWidth > 0`)
and 0 broken, **no excerpt on any row** — correct for this egress, whose page
is the Astro shape and states no summary — and the reading pane's link was
`https://www.zaobao.com/news/china/story20261212-10144201`, on the canonical
host. The release install was running beside the dev build throughout; they
keep separate WebView2 user data folders, and only the `target\\debug` process
tree was stopped afterwards, by PID.

## Migration Plan

1. No schema change, no sync-document version bump, no feed URL change:
   `timeline://lianhezaobao/china` resolves as it does today, and the only
   stored difference is that legacy-shaped collections now contribute entries
   instead of failing.
2. Existing entries keep their guids (same canonical-host rule), so a
   subscription that was collecting the Astro shape continues into the same
   rows when a fetch lands on the legacy shape; marks pair by
   `(feed_url, guid)` and need no migration.
3. Rollback is a code revert: nothing persistent was written in the new shape.
4. `my-rsshub` needs nothing from this change; it can be retired whenever the
   reader no longer uses it.

## Open Questions

None. The two captures answer the questions that would have changed the
approach: which address carries both shapes (`.com.sg`), whether the shapes
share articles (24/24), and what the legacy payload states that the Astro list
does not (timestamp, summary, thumbnail).
