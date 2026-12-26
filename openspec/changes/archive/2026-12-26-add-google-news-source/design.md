## Context

See `proposal.md` for why, and the delta spec for what the reader observes. This
document records what was measured about Google News and how the custom-source
machinery is extended to carry it.

**The machinery today** (`src-tauri/src/sources/mod.rs`): a `Source` is
`name()`, `paths()`, `canonical_path(path)`, `path_help()` and
`collect(canonical)`. `resolve()` parses the input, refuses a query string or
fragment *before* it looks at the host, then asks the named source for the
canonical path and stores `timeline://<name>/<canonical_path>`. `suggestions()`
is derived from `paths()`. `collect` receives only the canonical URL string, so
a source that needs to know the variant has to read it back out of that string.
`fetch::fetch_bytes_with` adds the app's own user agent (`my-timeline-rss/0.1`)
and turns a non-2xx into `FetchError { message, status }` carrying the status
and 200 characters of body. `fetch::finish_entry` derives the excerpt and, when
no declared cover is given, the cover from the body.

**Google News, probed on 2026-12-26** (plain `curl`, no JavaScript, no cookies;
both the app's user agent and a Chrome one answer identically):

| endpoint | status | size | items | covers | publisher addresses |
| --- | --- | --- | --- | --- | --- |
| `/topics/<id>?hl=en-US&gl=US&ceid=US:en` (HTML) | 200 | 3.5 MB | 193 | 69–70 | 193 |
| `/rss/topics/<id>?…` | 200 | 167 KB | 70 | 0 | 0 |
| `/rss?hl=en-US&gl=US&ceid=US:en` | 200 | 116 KB | 38 | 0 | 0 |
| `/rss/search?q=openai+when:7d&…` | 200 | 133 KB | 100 | 0 | 0 |
| `/search?q=…&hl=en-US&gl=US&ceid=US:en` (HTML) | **302 → 429** at `www.google.com/sorry` | — | — | — | — |
| `/` → 302 → `/home?hl=…` (HTML) | 200 | 1.7 MB | 10 | 4 | 10 |

- **RSS carries no images at all.** No `<enclosure>`, no `media:*`, no `<img>`
  in any item; the only `googleusercontent` URL in the document is the
  channel's `<image>` (the Google News logo). An RSS item is a cluster: its
  `description` is an `<ol>` of links to related articles, its `<guid>` is
  Google's article token, and its `<link>` is
  `https://news.google.com/rss/articles/<token>?oc=5`.
- **The new token is opaque.** Base64-decoding the `/rss/articles/<token>`
  payload yields a protobuf holding an `AU_yqL…` opaque string — no publisher
  address inside. Resolving it means a GET of a ~600 KB wrapper page to scrape
  `data-n-a-id`/`-ts`/`-sg`, then a POST to `/_/DotsSplashUi/data/batchexecute`
  (measured 1.5–1.9 s for the two hops), then a third request for the publisher
  page — which answered 403 for AP News. Not viable per article at ingest.
- **The topic page's HTML has everything.** It is server-rendered (`c-wiz`): an
  item block is bounded by `jslog="95014; 5:<base64>; track:click,vis"` and
  carries
  - the article token in `href="./read/<token>?hl=…&gl=…&ceid=…"` (also in
    `jsdata="oM6qxc;<token>;4"`),
  - the **publisher address**: the base64 is a JSON array ending in an `http...`
    string (`…/articles/apple-stock-iphone-tech-ai-consumer-329d0bd1`),
  - the **cover** in `<figure class="K0q4G P22Vib"><img src="/api/attachments/CC8iL0…-w280-h168-p-df-rw">`
    (69–70 blocks of 193; the rest of Google's own page shows no image either),
  - the title as the inner text of `<a class="gPFEn" href="./read/<token>…">`,
    the publisher in `<div class="vr1PYe" data-n-tid="9">`, the instant in
    `<time class="hvbAAd" datetime="2026-12-25T11:31:02Z">`.
- **The cover URL is embeddable as-is.** `https://news.google.com/api/attachments/…`
  answers 302 → `https://encrypted-tbn2.gstatic.com/images?q=tbn=…`, 200,
  `image/webp`, 280×167, 6.2 KB, `Access-Control-Allow-Origin: *`,
  `Cross-Origin-Resource-Policy: cross-origin`, `Cache-Control: public,
  max-age=31536000`; the gstatic URL answers the same with no referer and no
  cookie.
- **The two routes share identity.** 69 of 70 `<guid>`s in `/rss/topics/<id>`
  appear as `./read/<token>` links on the topic page (the RSS is a subset), so
  joining by token is exact.
- **Google's own page names the variant**: the topic page's `<title>` is
  `Google News - Technology - Latest`; the `<link rel="alternate"
  type="application/rss+xml">` on it points at
  `/rss/topics/<id>?hl=…&gl=…&ceid=…&oc=11` — the `oc=11` being the kind of
  tracking parameter Google adds on its own.
- **`/search` HTML is refused, RSS is not**: two attempts ~20 s apart both
  landed on `google.com/sorry` (429). The search *page* is therefore not a
  route; `/rss/search` answered 200 with 100 items.
- **`/home` is mostly a shell**: 1.7 MB to server-render 10 items (4 covers).

## Goals / Non-Goals

**Goals:**

- Let a source own parameters on its URL without changing what any of the ten
  existing sources accepts.
- One source, one path, one parameter: `timeline://google.com/news?url=…`,
  covering topics, searches, and top stories through one code path.
- A canonical URL built by the source from what it read, so two spellings of one
  subscription are one subscription on every installation.
- Covers and publisher addresses where Google publishes them (topics), and a
  clean, cover-less collection where it does not (search, top stories).
- No change to storage, sync, refresh, `fetch.rs` or the frontend.

**Non-Goals:**

- No headless browser, and no rendering of Google's client-side shell.
- No decoding of Google's redirect tokens (`batchexecute`), so a search or
  top-stories entry links to Google's address and has no cover.
- No auto-conversion of a pasted `news.google.com/…` address into this source:
  the add-feed path still discovers the plain RSS from it. (The reader who
  wants covers pastes the address into the `url=` parameter.)
- No `/publications/<id>`, no `/stories/<id>` (neither probed); both are refused
  with the variants the source does collect named.
- No cover backfill for entries already stored by a plain Google News RSS
  subscription.

## Decisions

### D1: parameters are the source's to own

`Source` gains two methods, both with a default that preserves today's
behaviour:

```rust
/// The canonical form of a subscription URL that carries parameters, or the
/// message refusing it. The default refuses every parameter — the rule that
/// held before any source took one.
fn canonical_query(&self, path: &str, query: &str) -> Result<String, String>;

/// Every URL this build will subscribe to as this source, for the add input to
/// offer. The default is the `paths()`-derived list.
fn offers(&self) -> Vec<String>;
```

`resolve()` moves the query/fragment check to *after* the host lookup: a
fragment stays refused for every source; a query goes to
`source.canonical_query(path, query)`, and its answer is the canonical URL that
is stored. `suggestions()` reads `offers()`. The alternative — a generic
pass-through of any query for any source — was rejected: a typo would be
accepted silently, and identity would then include whatever tracking parameter a
link happened to carry. Ten sources keep their behaviour with no edit.

### D2: `url=` carries the whole Google News address, and a raw paste is accepted

The one accepted parameter is `url`, whose value is the address the reader
copied from a browser. Two spellings have to work: percent-encoded (as the
canonical form writes it) and pasted raw, which is what a reader will actually
do — `…/news?url=https://news.google.com/topics/X?hl=en-US&gl=US&ceid=US:en`
has `&`s that a strict pair parser would read as outer parameters. One rule
covers both: the query must begin with `url=`, and everything after it,
percent-decoded once, must parse as a Google News address. Anything else is
refused with the shape. The canonical URL always writes it fully encoded
(single `url=` pair), so `ceid=US:en` and any other `&` in the address cannot
leak out of the field.

### D3: the canonical URL is rebuilt from the variant and the edition

The inner address is parsed with `url::Url`; `hl`, `gl` and `ceid` are read from
it and all three are required. The variant is read from its path:
`/topics/<id>`, `/search` (requiring `q`), `/` or `/home`. The canonical inner
address is rebuilt as
`https://news.google.com<path>?ceid=…&gl=…&hl=…` (with `&q=…` for a search)
using `query_pairs_mut()`, dropping every other parameter — Google's own `oc=11`
included — and the outer URL is written as
`timeline://google.com/news?url=<percent-encoded inner>`. Values are kept as
given (the reader's source of truth is Google's own address); what is normalised
is parameter order, encoding, and the dropped extras, which is what varies
between a browser's address bar, a shared link, and the alternate-feed link.
`offers()` for this source is `timeline://google.com/news?url=` + the canonical
top-stories address for `US`/`en-US`/`US:en` — a concrete URL the resolver
accepts, not a template.

### D4: one `Kind`, three routes

`collect` re-derives the `Kind` from the canonical URL it was handed (that is
all it receives) and picks the route:

The topic page renders two card layouts whose headline anchors carry different
class names (`gPFEn` on a big card, `JtKRv` on a compact one) but the same node
ID — so one selector, `a[data-n-tid="29"]`, reads both layouts. About 64% of
item blocks carry a headline; blocks without one are skipped rather than failing
the whole collection.

| variant | fetched | entries | cover | link |
| --- | --- | --- | --- | --- |
| topic | the topic page itself (HTML) | 193 | Google's, when shown (70) | publisher |
| search | `/rss/search?q=…` | 100, token = `<guid>` | none | Google's |
| top | `/rss?…` | 38, token = `<guid>` | none | Google's |

The topic HTML is parsed by walking the three markers verified above rather
than by class name: the `jslog="95014; 5:` marker bounds a block and carries the
publisher address, `href="./read/<token>` gives the token, `<figure…><img
src="/api/attachments/…">` gives the cover. Title, publisher and instant come
from `a.gPFEn`, `div.vr1PYe` and `time[datetime]` inside the block; those three
are the only class names relied on, and a block whose parts are missing is
skipped rather than failing the whole collection. Blocks are cut out of the
page text by those markers rather than by building a DOM over 3.5 MB, and the
four fields are then read out of the block's own small HTML with `scraper`,
which is already a dependency.

RSS variants go through `fetch::parse_feed` and their entries are rebuilt with
`fetch::finish_entry`, with the cluster `<ol>` description **dropped**: it is
Google's list of other articles, not an abstract, and passing it as a body
would render a list of links as the entry's text. Titles from both routes read
alike — Google's RSS title is already `Title - Publisher`, and the HTML route
appends ` - <publisher>` to match, so the two routes produce the same row for
one article.

### D5: identity is Google's token, and it is the same on both routes

`guid` is the `<token>`: the `<guid>` of an RSS item, the `<token>` of
`./read/<token>` on the page (measured to join 69 of 70). Consequently the HTML
route and the RSS route store the same article as one row, a topic collected
again adds nothing, and read/star state survives. `published_at` is
`datetime` from `<time>` (HTML) or `pubDate` (RSS); `link` is the publisher
address when the block carried one, else Google's address; `author` is always
empty — Google's `vr1PYe` is the publisher, not a person.

### D6: the cover is the attachment address, left to redirect

`declared_cover` is `https://news.google.com` + the `src` of the figure's
`<img>` (`/api/attachments/CC8i…-w280-h168-p-df-rw`). The 302 to
`encrypted-tbn*.gstatic.com` is followed by the webview when it renders the
row: it is `cross-origin` and `ACAO: *`, so it loads from the app's origin with
no referer and no cookie. Resolving the redirect at collect time was rejected —
it is one extra request per covered entry (≈70 per topic refresh) to save a 302
that the webview caches anyway. The attachment hop is `private, max-age=600`;
the gstatic hop is public for a year.

### D7: an unreadable page is a failed collection, not an empty one

A topic answer with no item block at all is not "a topic listing nothing" — it
is Google having changed the page, and reporting it as collected-with-nothing
would hide that silently. So the HTML route fails with a message naming what it
could not read; the RSS routes pass through `parse_feed`, where an answer with
no `<item>` is a legitimate empty collection. A refusal (429 from
`google.com/sorry` included) arrives as `FetchError` with the status, as every
other source's does.

### D8: no header spoofing

Google answered the topic page 200 to the app's own `my-timeline-rss/0.1` user
agent exactly as it did to a Chrome one (193 blocks, 69 covers, both), so the
collector passes no headers and calls `fetch::fetch_bytes`. Only the `/search`
*page* is refused, and it is not a route this source uses.

## Risks / Trade-offs

- **The topic page's markup is Google's, undocumented, and changes.** The
  `jslog="95014; 5:"` marker is a telemetry attribute; `gPFEn`, `vr1PYe`,
  `hvbAAd` are generated class names; searxng recorded a Google News frontend
  overhaul in March 2026 that broke its Google News engine. → When the markers
  move, the HTML route fails loudly (D7) instead of storing empty rows; the fix
  is a small edit in one parser.
- **3.5 MB per topic refresh** for 193 entries, against 167 KB for the RSS
  subset of 70. → Accepted: the RSS route cannot produce covers at all, and the
  topic refresh is the one the reader asked for; the collection interval is the
  reader's to lengthen.
- **Covers are Google's, not the publisher's**: a 280×167 webp transcode, absent
  for ~64% of the items on Google's own page. → Documented by the spec ("when
  Google shows one"); the reader sees the same set a browser shows.
- **Only 69–70 covers over 193 items**, and `figure`-less items are still
  entries. → By design; a cover is not part of identity.
- **Publisher links come from a telemetry attribute** (`jslog`); if Google
  stops embedding the address there, the block still yields token, title, time
  and cover, and the link falls back to Google's own — the entry stays, its link
  gets worse.
- **Google may start answering the topic page with a consent or verification
  page** (as it already does for `/search`). → `FetchError` with the status is
  shown on the subscription; no silent empty.
- **Two spellings of the edition stay two subscriptions** (`hl=en-us` vs
  `hl=en-US`) because values are taken as given. → Accepted: readers paste
  Google's own address; folding case would risk folding something Google treats
  as distinct.

## Migration Plan

No stored data changes: the source is new, the trait's two methods have
defaults that keep every existing source's behaviour, and `feeds.url` holds one
more kind of string that the same code paths already store, sync and display.
Rollback is removing the source from the registry: a subscription created in the
meantime stays in the library and fails its refresh as an unknown source, which
is the behaviour the spec already requires.
