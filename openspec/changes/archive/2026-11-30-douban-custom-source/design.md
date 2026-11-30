## Context

The custom-source mechanism already exists and this change only adds a source
to it. What it provides, measured in this repository:

- `sources::resolve` accepts `timeline://<source>/<path>`, refuses a query
  string or fragment, and returns the source's canonical form of the URL, which
  is what `feeds.url` stores and what read/star marks pair on.
- `Source::collect` returns a `ParsedFeed`, so a source can build entries
  directly: `fetch::finish_entry` applies the shared ingest rules (sanitising,
  excerpt, cover extraction) exactly as for a parsed feed.
- `Source::paths` is a static list and the "unknown path" error joins it, which
  is honest only while a source's paths are finite.
- `fetch::fetch_bytes` sets the timeout and a fixed user agent and sends no
  other header.

The upstream, measured from this machine against the live endpoints:

| list | collection | items returned | `total` | max rating | rated ≥ 8 |
| --- | --- | --- | --- | --- | --- |
| hot movies | `movie_hot` | 30 | 30 | 8.7 | 9 |
| hot TV | `tv_hot` | 50 | 201 | 9.1 | 10 |
| now showing | `movie_showing` | 50 | 57 | 9.3 | 16 |

- `GET https://m.douban.com/rexxar/api/v2/subject_collection/<collection>/items?start=0&count=50`
  answers `400 invalid_request_1284` without `Referer: https://m.douban.com/movie/`,
  and `200` with it. The user agent makes no difference: curl's default, this
  app's agent, and a mobile Chrome agent all answered `200` with the referer and
  `400` without it.
- `movie_hot` and `movie_showing` items carry `cover.url`, `info`, `directors`,
  `actors`, `release_date`, `rating`. `tv_hot` items carry none of those: they
  have `pic.large`, `card_subtitle`, `episodes_info`, `rating`, `year`.
- No item on any of the three lists carries a publication time; `release_date`
  is `09.06`, a month and day with no year.

## Goals / Non-Goals

**Goals:**

- One source, three lists, one optional minimum rating, addressed by URL alone.
- A collection that fails only when Douban actually refuses; an empty result is
  a result.
- Each entry carries the poster Douban publishes for its subject, in
  `image_url` — whether it can be *rendered* is a separate layer, and does not
  work; see the risk below.

**Non-Goals:**

- Paging past the first 50 items. The replaced deployment did not, and the
  lists are "hot" lists, not archives.
- Reusing or improving the `my-rsshub` deployment. It keeps serving other
  readers, and this change does not touch it.
- Preserving read/star state across the move from the old subscription URLs.
  See the proposal — the marks pair on `(feed_url, guid)`, so a different feed
  URL is a different subscription by construction.

## Decisions

### A path is `<collection>` or `<collection>/<min>`, never a query string

The custom-source contract forbids a query string on purpose: a query that is
silently dropped looks exactly like a setting that took effect. So the minimum
rating becomes a path segment:

```
timeline://douban/movie_hot          all 30 items
timeline://douban/movie_hot/8        rated >= 8.0
timeline://douban/movie_hot/8.5      rated >= 8.5
```

Accepted values: `0`–`10`, at most one decimal place. Canonicalisation is what
keeps "one constraint written two ways stays one subscription":

| written | canonical | why |
| --- | --- | --- |
| `8`, `08`, `8.0`, `8.000` | `8` | one number, one spelling |
| `8.50` | `8.5` | trailing zeros are not a second value |
| `0`, `0.0` | *(no segment)* | a zero minimum constrains nothing |
| `11`, `8.55`, `8.05`, `recent`, `-1`, `+8`, `8.` | refused | outside the grammar, and said so in the error |

The shape is checked character by character rather than left to `f64`, which
would also accept `inf`, `1e3` and `+8` — each of which would then become a
subscription of its own. A fraction is accepted when at most one non-zero digit
survives stripping trailing zeros, which is what makes `8.50` one value and
`8.55` (and `8.05`, which is not a value this grammar can represent) a refusal
rather than a rounding.

Alternatives considered:

- **Closed set of thresholds** (`/7`, `/7.5`, `/8`, `/8.5`, `/9`) keeps
  `paths()` enumerable and needs no spec change, but it is arbitrary — a reader
  asking for 8.2 gets "not offered" with no better reason than the code's
  authoring convenience. Rejected.
- **No threshold at all**, which is the purest reading of "a variant is a
  path": a threshold is data, not a variant. Rejected because filtering is the
  whole reason the replaced feed was subscribed with `?min=9`.
- **Threshold hard-coded** (everything ≥ 8) hides the setting where the reader
  cannot see it, and a rating cut-off is exactly the kind of number a reader
  wants to change. Rejected.

### `Source::path_help`, with a default that is today's error message

`paths()` cannot enumerate `movie_hot/8`, `movie_hot/8.1`, `movie_hot/8.2`, …
Adding a trait method with a default keeps every other source untouched:

```rust
fn path_help(&self) -> String { self.paths().join(", ") }
```

`douban` overrides it with `movie_hot[/<min>], tv_hot[/<min>], movie_showing[/<min>]`
and the resolver uses it in place of the joined list. Alternatives: change
`paths()`'s return type to carry a description (touches every source and every
test for a message), or let the error under-report what the source accepts
(lies to the reader about how to write a threshold). Both rejected.

### `fetch_bytes_with(url, headers)` rather than a client per source

A second `reqwest::Client` inside `sources/douban.rs` would duplicate the
20-second timeout, the user agent, and the "status becomes a `FetchError` that
carries the status" rule — three things that must stay identical across every
ingest path. Instead `fetch_bytes` delegates to a variant that takes extra
headers, and each call site keeps its current behaviour:

```rust
pub async fn fetch_bytes(url: &str) -> Result<(Vec<u8>, String), FetchError>
pub async fn fetch_bytes_with(url: &str, headers: &[(&str, &str)]) -> Result<(Vec<u8>, String), FetchError>
```

The source sends `Referer: https://m.douban.com/movie/` and `Accept: application/json`.
It does **not** impersonate a mobile browser: the measurement above shows the
referer alone decides, and a user agent that claims to be Chrome while fetching
from a `reqwest` client is a lie that only costs clarity.

### One subject struct with optional fields and fallbacks

`movie_hot`/`movie_showing` and `tv_hot` disagree about field names but agree
about meaning, so one `serde` struct models both and the fallbacks live in one
place per concept:

```
cover  = cover.url  |  pic.large
info   = info       |  card_subtitle      (one "region / genre / director / cast" line)
episodes = episodes_info                    (TV only: "26集全")
rated  = rating.value, absent -> unrated
```

`id` is the only field the parse requires; everything else is optional, because
the two shapes disagree about which fields exist and a subject Douban has not
rated carries no rating at all. `tv_hot`'s `card_subtitle` repeats the year, so a
series body shows the year twice — once on its own line, once at the head of the
info line. That is the shape Douban publishes, and splitting the string would be
guessing at what its separators mean.

Alternatives: two structs and a `match` on the collection (duplicates the entry
builder), or an untagged enum (serde reports an unhelpful error for the one
field that is missing). A single struct with `Option` fields plus explicit
fallbacks is the version where adding a fourth list costs one path and no
parsing.

### An entry's identity is the subject page, and its time is when it was collected

- `guid` and `link` are both `https://movie.douban.com/subject/<id>/`. Douban's
  `id` is stable for the subject's life, which satisfies the existing
  requirement that a source decide what identifies its entries; the replaced
  deployment already did exactly this, so entries that survive the migration
  keep their identity within the new subscription.
- `published_at` stays `None`. The lists carry no publication time and
  `release_date` (`09.06`) has no year, so any date built from it would be
  invented, and around New Year it would sort a 2027 release below a 2026 one.
  The store already falls back to `COALESCE(published_at, created_at)`, so an
  entry is dated by the day it was first collected: new items surface at the top
  on the day they appear, older ones stay where they were read. This matches
  what the replaced RSS produced (no `pubDate` at all), so the reader's
  experience of the list does not change with the migration.
- Body: the cover `<img>` followed by one line each for rating, director, cast,
  year, the info line, episodes and release date — the same shape the replaced
  route emitted, so nothing about how an entry looks changes. `finish_entry`
  sanitises it and derives the list thumbnail from the image.
- No `style` on the image. The replaced route wrote
  `style="max-width:200px;float:left;…"`, and the sanitizer dropped it at ingest
  then as now, so the float never reached the reading pane. Writing it would only
  describe a layout that does not exist; the body carries plain `<img src alt>`.

### Titles mirror the replaced feed

`豆瓣电影 - 最近热门电影`, `豆瓣电影 - 最近热门电视剧`, `豆瓣电影 - 正在热映`,
each with `（评分 ≥ 8）` appended when a minimum was given. The reader shows the
collected title, so mirroring it makes the migration invisible in the sidebar
and keeps a custom title, if the reader set one, meaningful.

### A collection that leaves nothing is a success

`collect` returns the entries it built, empty or not. `store_feed` stores a feed
row with no entries and `add_source` reports the subscription as added. This is
the structural fix for the reported `502`: the old route answered with an HTTP
status, so "nothing matched" had to be expressed as a failure, and `502` was the
only vocabulary available. Here there is no response to give a status to.

### Tests reach no network

`douban.rs` splits into `upstream_url(collection)` (pure), `parse(bytes, collection)`
(pure, fixture JSON), `entries(...)` (pure), and `collect` (the only part that
fetches). The fixtures are two trimmed Douban payloads, one of each item shape,
which is what makes the `tv_hot` assertions possible without the network, and
the path grammar is tested as a table over the canonicalisation in the decision
above.

## Risks / Trade-offs

- **A threshold is part of the identity, so changing it creates a second
  subscription.** A reader who moves from `/8` to `/8.5` gets a new subscription
  and leaves the old one's read marks behind → the error and the edit dialog
  already show the URL, so the choice is visible; the lists rotate anyway, so
  the loss is bounded by what is currently on the list.
- **Douban may throttle or change the endpoint.** The `rexxar` API is used by
  Douban's own mobile site and requires a `Referer`, which is a hint that it is
  private and can move. → the upstream URL and headers are one function each, a
  non-2xx arrives as a `FetchError` carrying the status (so the refresh panel
  reports the status rather than a generic failure), and the fixtures pin the
  parsing independently of the endpoint.
- **Only the first page is collected** (`start=0&count=50`), so `tv_hot`'s 201
  items arrive as 50 and `movie_showing`'s 57 as 50. → deliberate: it matches
  the behaviour being replaced and the lists are ranked, not exhaustive. A
  future change can page without touching this source's URL space.
- **A minimum rating excludes new, unrated titles.** Three of the 30 hot movies
  currently have no rating at all, so `/8` hides them. → stated in the spec as a
  scenario; a reader who wants them subscribes without a threshold.
- **Migration loses read/star marks on the three old subscriptions.** → accepted
  and stated in the proposal; undo is re-subscribing the old URL.
- **The poster cannot be rendered in the webview, whichever layer asks for it.**
  Measured against Douban's image CDN with three referers, four times over:

  | referer on the image request | answer |
  | --- | --- |
  | `https://movie.douban.com/` | `200 image/jpeg` |
  | the page's own origin (`http://localhost:1420`, `http://tauri.localhost`) | `403 text/html` |
  | none at all | `418` |

  The 403 is answered with `text/html`, so Chromium refuses it before the `<img>`
  sees a byte: the DevTools protocol reports `net::ERR_BLOCKED_BY_ORB` for six of
  the nine posters of `movie_hot/8`, and those rows drop their cover through the
  list's existing `@error` handling. The three that appeared in the same session
  were WebView2 disk-cache hits from the feed this change replaces, whose entries
  pointed at the same posters — they survived a reload and no others did. A
  plain `<img>` can only send the page's own origin as its referer, so this is
  not fixable from the entry HTML, the collector, or the sanitizer.

  Decided for this change: the entry keeps the poster in `image_url` and in its
  body (so nothing about the stored data is lossy), the list hides what it cannot
  load, and the reading pane shows a broken image until an image proxy exists.
  Rendering it needs a Rust-side fetcher that sends a Douban referer, caches what
  it fetched, and serves it back under its own scheme — a capability of its own,
  not a detail of this source.
- **A changed field type on Douban's side fails the whole collection.** `id` is
  parsed as a string because it is one on all three lists today; if it ever
  arrives as a number the parse fails and the subscription reports a message
  saying the answer was not a list. A silent coercion would be worse — a
  corrected identity rule re-stores every entry as new on every device — so the
  failure is left visible.
- **`min=9` now yields an empty subscription rather than an error**, which is
  quieter than before: a reader who keeps a threshold nothing reaches sees an
  empty list and no message. → the sidebar's unread count and the refresh
  summary both report the subscription honestly; an empty hot list is a true
  statement about Douban, not a failure to hide.

## Migration Plan

1. Land the source; `timeline://douban/<collection>[/<min>]` becomes addable.
2. In the running app, add the three subscriptions with the thresholds actually
   wanted (`movie_hot/8`, `tv_hot/9`, `movie_showing` — the values measured to
   yield entries), then unsubscribe the `my-rsshub` URLs.
3. No database migration and no sync change: the new subscriptions are ordinary
   custom-source rows. Rollback is unsubscribing them and re-adding the old
   URLs; nothing stored by this change has to be undone.

## Open Questions

- Whether to keep the `my-rsshub` deployment running for other readers after
  this lands. It is outside this change either way.
