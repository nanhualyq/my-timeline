## Context

See `proposal.md` — Why for the dead route. What shapes the approach, measured
against the live page, the replaced route's source, the article pages, and the
reader's release library:

**The replaced route parses a payload its publisher is migrating away from, and
its survival is a property of where the fetch lands.**
`my-rsshub/app/lianhezaobao/route.ts` does `$('[id="S:0"] script').text()`, then
`extractEnqueueArg` looks for `enqueue("`, JSON-parses the escaped string, and
walks an index map into `articles`. Measured on 2026-12-07, both sides of the
publisher's Astro migration are visible at once:

- six consecutive probes of `https://www.zaobao.com.sg/news/china` from this
  machine — the route's own user agent, following the same 302 — each returned
  the Astro page (`<meta name="generator" content="Astro v7.4.0">`, 146 929
  bytes) with `S:0` occurring **0** times and `enqueue(` **0** times;
- a render of the route from Vercel's egress returned `200` with 24 items and
  `X-Vercel-Cache: MISS` (so the function executed rather than serving a cached
  answer), and the same URL seconds later was `Age: 4`, `X-Vercel-Cache: HIT`.

So the route still works, and the page its code requires is already gone from
the copy this machine gets: the difference is the egress, not the clock. When the
rollout reaches that egress the route answers `502 Failed to fetch articles` —
`extractEnqueueArg` returns `null`, `fetchArticles` returns `[]` — with no
degraded mode in between. Nothing in this change depends on which of those two
states holds; it depends on the list, which both of them still serve.

**The list is server-rendered markup.** `GET https://www.zaobao.com/news/china`
answers `200`, 156 332 bytes (`www.zaobao.com.sg` 302s to that host, `Cache-Control:
max-age=600`), and the app's own `my-timeline-rss/0.1` user agent receives the same
page Chrome does. The list lives under one hook:

```
<div data-testid="article-list">
  <article>
    <a class="article-link" title="T"
       href="/news/china/story20261207-10118391">
      <img src="https://dss0.zbstatic5.com/image/zaobao/…">      <- 18 of 27
    </a>
    <a class="article-link" title="T" href="…"><div>T</div></a>
    <div><span>18:11</span></div>                                <- the only time
  </article> … × 27
```

Measured on the china page: 27 cards, 27 unique addresses, every one of them
`/news/china/story…`, newest first, 9 cards without an image. The four nav
sections (`china`, `world`, `singapore`, `sea`) each serve the same hook with 27
cards; `?page=2` is ignored (the same 27 come back) and `/news/china/2` answers
`404`.

**The label has exactly three forms.** Surveyed over all 108 cards of the four
sections — 74 clock, 11 age, 23 day, no other form, and every card carries a span:

| label | meaning | cards |
| --- | --- | --- |
| `18:11` | clock time, publisher-local | 74 |
| `28分钟前`, `1小时前` | an age, under an hour old | 11 |
| `12月4日` | a day, days back | 23 |

**The address states the day, and the label agrees with it every time.** Each
address is `storyYYYYMMDD-<id>`; parsed against the label:

- age labels: address date is the collection day on **11 of 11** cards;
- clock labels: address date is the collection day on **74 of 74** cards;
- day labels: address month/day equals the label's month/day on **23 of 23**
  cards, **0 mismatches**.

The clock is confirmed against two independent statements of the same instant:
the article page's JSON-LD carries `"datePublished":"2026-12-07T18:11:37+08:00"`
for the card labelled `18:11`, and the page's own `const dailyList = […]` script
carries full `publicationDate` strings for 10 items, 4 of which are also in the
list — `14:19:08`↔`14:19`, `11:35:51`↔`11:35`, `10:27:49`↔`10:27`,
`13:04:48`↔`13:04`. So the label is UTC+8, truncated to the minute, and the
address date is the publication date.

**There is no reachable richer payload.** The list's own load-more is an
`<astro-island>` with `queryCode "8"` posting to
`https://zbapi.zbstatic5.com/more/sitemap/8`, which answers `204 No Content` —
and so does every other path tried on that host (`portalApi/realtime/reflash`,
`more/keywords/…`). The client signs each request with `x-amz-date` and `x-auth`
= `x64.hash128` of a key derived from the site's own bundle, so the endpoint is
not available to a collector without reimplementing the site's signing. The
`dailyList` script is the only other in-page data: 10 items, mixed sections
(it names `/news/world` items too), 4 of them overlapping the list.

**The reader's library already holds the subscription being replaced.** Release
`reader.db`, feed 14: `https://my-rsshub-dun-one.vercel.app/lianhezaobao?token=…`,
title `联合早报 - 中国新闻`, 266 entries from `2026-11-28` to `2026-12-07`, **all
266 read, none starred**, guids on the `www.zaobao.com.sg` host, `published_at`
to the second (the old payload carried a real timestamp).

**What a source can rely on already:** `sources::resolve` canonicalises the URL
and refuses parameters; `Source::collect` returns a `ParsedFeed`;
`fetch::finish_entry` applies the sanitising, excerpt, and cover rules;
`fetch::fetch_bytes` carries the timeout, the user agent, and the rule that a
non-2xx arrives as a `FetchError` carrying its status; `scraper` is already a
dependency; the entry upsert sets `published_at = COALESCE(excluded, stored)` and
touches neither `is_read`, `is_starred`, nor `created_at`.

## Goals / Non-Goals

**Goals:**

- `timeline://lianhezaobao/china` collects the list in one request and behaves
  like any other subscription: refresh triggers, intervals, folders, sync, read
  and star state.
- An entry's day is the day the publisher published it, on every installation,
  at every collection time, without consulting the collection clock.
- A page it cannot read is never reported as a successful empty collection, and
  never as `502`.
- Entry identity is stable across collections and independent of the list's
  position.

**Non-Goals:**

- The other three nav sections (`world`, `singapore`, `sea`). The extraction is
  section-agnostic, so a later change can add them as paths without touching
  this one; one path keeps this change's spec to one list.
- Pagination, backfill, or a "how many pages" path segment. See Decisions.
- Fetching article pages for their abstracts or bodies.
- Migrating the read and star state of the subscription being replaced. Accepted
  in this change (see Migration Plan).
- Fixing `my-rsshub`. Its route keeps working for as long as its egress sees the
  legacy payload; this change does not depend on when that ends.

## Decisions

### The list markup, not a JSON payload

One `GET` of the section page, parsed with `scraper` for
`[data-testid="article-list"] article`. This is the opposite judgement from
`caixin` and `dxy`, which both read a JSON payload because one was available and
it is the contract the site's own front end consumes — and here none is: the
only list endpoint the page itself calls is signature-gated (204 to every
unsigned request). Markup is the strongest thing available, and the hook that
matters is a `data-testid`, which exists to be selected by, rather than a
class name that restyles with the design.

Alternatives considered and rejected:

| alternative | why not |
| --- | --- |
| sign the load-more request | the key is derived inside the site's JS bundle; reimplementing it is an arms race against a redesign, for pagination this source does not need. |
| fold in `dailyList` for older items | 10 items, mixed sections, a different editorial selection, and only 4 of them overlap the list — it is not the china list, and folding it in would make the subscription mean something the sidebar does not say. |
| keep consuming the Vercel route | every collection would still cross a shared datacenter egress with a token in the URL, and would still parse a framework payload the publisher is replacing — the route works today only because of where its fetch lands. |

### Identity is the canonical address

`guid = link = https://www.zaobao.com/news/china/story20261207-10118391` — the
relative `href` resolved against the host the article page itself declares in
`<link rel="canonical">` and `og:url`. `douban` and `caixin` already use the
address as identity; the address is also the only field that carries the
publication date, so identity and date come from one place.

The replaced feed stored the same path on `www.zaobao.com.sg` (which 302s to
`.com`). Not matching it is deliberate and costs nothing: marks pair by
`(feed_url, guid)`, so guids from the old feed URL would not pair with the new
subscription's marks even if they were byte-identical, and the old entries are
all read with none starred, so there is no state worth carrying across.

### The time rule: date from the address, clock from the label

The label never states a date, and the address never states a clock time, so
each supplies what only it can:

| label form | published_at | evidence |
| --- | --- | --- |
| `18:11` | address date + `18:11` as `+08:00` | 74/74 address dates are that day; JSON-LD agrees to the second |
| `28分钟前` | `None` — store dates by arrival | 11/11 are the collection day, and the label states no clock time |
| `12月4日` | address date at `00:00` `+08:00` | 23/23 month/days equal the address's |
| absent / unrecognised | `None` — store dates by arrival | no statement to read |

Two properties make this safe. The address supplies the date, so — unlike the
replaced `caixin` route — nothing here ever asks whether a constructed date lies
in the future, and there is no guard that could subtract a year. And an
age-labelled card is by construction the newest card on the page (they are the
first cards, all under an hour old), so dating it by arrival puts it where the
publisher's own ordering puts it, within one refresh interval of the truth.

A day-labelled card is the opposite case: it is days old, so arrival would put it
above today's articles, which is why that branch states a day instead.

The clock is minute-precision while the publisher's own `datePublished` has
seconds (`18:11` vs `18:11:37`), so a stored instant can be up to 59 s early.
Accepted: identity is the address, not the time, and two cards sharing a minute
(observed: both `15:16`) fall back to the store's insertion-order tiebreak.

### An entry carries no body

`summary_html = ""`, `body_html = ""`, `declared_cover = <card image>`. The list
states no abstract — the card is title, time, and an optional image — so an
excerpt would require reading 27 article pages per collection (~5.8 MB, each
partly paywalled), which is the cost this choice exists to avoid. The row shows
title and cover; the reading pane leads with the cover, which is what it already
does for an entry whose body carries no media.

The replaced feed did carry a summary (the old payload had one), so this is a
loss against the subscription being replaced, stated in the spec rather than left
to be discovered.

### One request, and the list is a window

No pagination and no backfill. Coverage follows volume: on the day of
measurement the china list reached back to `09:29` on a page fetched at `19:44`
— about ten hours — while the low-volume `sea` list reached back three days. The
reader's library averaged ~30 china articles a day (266 entries over 9 days), so
a collection interval longer than roughly half a day can miss articles that
scroll off the list before the next collection. The app's defaults are inside
that: `feeds.min_interval_minutes` defaults to 60 and the global refresh to 30.

### Absence of a list is a failure; an empty list is not

No `[data-testid="article-list"]` — a refusal page, a redesign, a challenge page
— is a named failure carrying the response's status when the publisher sent one.
A list present with zero cards is a successful collection with no entries. This
is the distinction `dxy` and `caixin` already draw, and the one the replaced
route collapsed into `502`.

### The channel

Title `联合早报 - 中国新闻` — verified as the string the reader's release library
already shows for feed 14, so the sidebar does not rename itself — and
`site_url = https://www.zaobao.com/news/china`.

### The fixture

`src-tauri/testdata/lianhezaobao-china.html`, the captured page trimmed to the
list, as `dxy-articles.html` is. The china page carries only clock labels, so the
other two label forms are covered the way `dxy` covers a shape its capture lacks:
a small inline const built from real card markup, plus direct tests of the label
rule on the three observed strings (`18:11`, `28分钟前`, `12月4日`).

## Measured during implementation

Built and driven in the dev app over CDP on 2026-12-07, as `AGENTS.md` describes.
Three things the build taught that the planning did not know:

**The publisher's image host refuses every Referer the app can send, so covers
needed a renderer fix.** The rows came back with `image_url` stored on 19 of 27
entries and rendered **zero** covers: `dss0.zbstatic5.com` answers `403` to a
Referer of `http://localhost:1420/` (dev) and of `http://tauri.localhost/` (release,
the origin `render-remote-media`'s design records), and `200` only when no Referer
is sent at all. The replaced feed's covers came from
`cassette.sphdigital.com.sg`, which serves the same path with any Referer — that
is why the old subscription's 195 covers rendered and these did not, and why the
difference looks like a regression in this source rather than in the app. Fixed
where the Referer is sent: `referrerpolicy="no-referrer"` on the row cover and on
the reading pane's lead cover, verified in the running webview (`naturalWidth=480`,
0 broken) rather than by reasoning about it. Every cover host reachable for
measurement serves without a Referer (`img.caixin.com`, `jellyfin.org`,
`blog.codingnow.com`), so the policy regresses nothing that was working.

**The store's "day" is the UTC date of the stored string, and nothing in the UI
groups by it.** The spec as first written said a day-labelled card's *ordering day*
is the day its address states. `db.rs` derives that day as
`substr(COALESCE(published_at, created_at), 1, 10)` and orders by the same string,
so midnight in the publisher's zone (`2026-12-04T00:00:00+08:00`) stores as
`2026-12-03T16:00:00+00:00` and reads back as `2026-12-03`. Satisfying the sentence
literally would have meant storing midnight *UTC* instead — an invented 08:00
clock time that then sorts above articles published between 00:00 and 08:00 that
morning. What decided it: the reading pane renders `toLocaleString()` and rows
render relative time, both from the absolute instant in the reader's own time zone,
and no component groups by that day string at all — its only consumer is
`sync_marks.day`, the seven-day read-mark window, where a one-day shift changes
nothing. So the instant is what the reader sees and the scenario was amended
(verified with the user) to claim the dated-to-the-address-day behaviour the store
can deliver, while midnight in the publisher's zone keeps the ordering right
against that day's own articles.

**A later collection rewrites the time it already stored.** The entry upsert sets
`published_at = COALESCE(excluded, stored)`, so a card first collected as `19分钟前`
(`NULL`, dated by arrival) and re-collected as `18:11` gains the exact instant, and
one re-collected as `12月4日` is moved to midnight of its address day. Read and star
columns are not in that update list, so marks survive — confirmed in the library:
two marks at `day = 2026-12-07` with counters `62`/`63` unchanged across a forced
re-collection that reported `1 feed · 0 new`.

**What the run showed:** the add path collected 27 entries on submit with no error;
26 carry a clock time and all 26 store on their address's UTC date (0 mismatches),
the age-labelled one carries `NULL`; 19 rows show a cover, `0` are broken; the
reading pane shows title, cover, and an empty `content-html`; no row has an
excerpt; the forced second collection added no rows and reported the subscription
fetched rather than failed; and removing the replaced subscription left one
`联合早报 - 中国新闻` row with no failure.

## Risks / Trade-offs

- **The markup is presentation, not a contract.** `caixin` and `dxy` read
  payloads the site's own front end needs; this source reads styling that can be
  renamed without notice. → Mitigation: a redesign fails the collection visibly
  (no list → named failure with the status), which is the outcome the reader can
  act on, and `data-testid` is a hook the publisher added to be selected by.
- **The list is a window, not an archive.** A collection interval longer than
  the list's reach (~10 hours for china at current volume) misses articles
  silently. → Mitigation: recorded here and in the spec's wording ("the items
  the list holds when it is collected"); the defaults are inside the window; the
  count is not a knob this source exposes.
- **A label form never observed would be dated by arrival.** The survey found
  exactly three forms in 108 cards, but a form such as `3天前` would take the age
  branch and order an old article high. → Mitigation: the day branch exists for
  cards older than today, and any such change is visible as wrong ordering rather
  than as a failure, which is the weaker of the two signals — accepted.
- **Day-labelled cards from the same day tie.** Both get `00:00` of that day and
  fall back to insertion order, which may reverse the publisher's own order (two
  `12月4日` cards were observed side by side). Cosmetic, both days old.
- **UTC+8 is assumed permanent.** The offset comes from the publisher's own
  `datePublished`; Singapore does not observe daylight saving, so the stored day
  cannot drift. If the publisher ever changed its stated offset, every stored day
  would shift with it.
- **No test reaches the network**, so an upstream change is caught by the first
  real collection in the app, not by `cargo test`. The captured fixture pins
  today's card shape and the three label forms; a new field is not a failure.
- **`no-referrer` is a policy on both cover elements, not per host.** A publisher
  whose image host *required* a Referer would stop serving its thumbnail. →
  Mitigation: every host reachable for measurement serves without one, and a
  cover that fails is already dropped by the existing `@error` handlers, so the
  worst case is the missing thumbnail this change started from — not a broken
  row or a failed collection.
- **266 already-read entries are lost with the old subscription.** They are all
  read and none starred, so nothing readable is lost; the 27 new entries start
  unread and can be marked read in one action.

## Migration Plan

1. Add `timeline://lianhezaobao/china` in the app and refresh once. Entries are
   new rows under a new feed URL; no schema change and no sync-document version
   bump, so an installation that has not upgraded simply keeps collecting the old
   feed URL.
2. Remove the `https://my-rsshub-dun-one.vercel.app/lianhezaobao?token=…`
   subscription by hand. Its 266 entries cascade away with it.
3. Read and star state is **not** migrated: marks pair by `(feed_url, guid)`, so
   they cannot pair across two different feed URLs, and the old entries are all
   read with none starred. Because the identity rule differs only in the host, a
   one-off copy of entry flags between the two feed rows remains possible later;
   it is deliberately not part of this change.
4. `my-rsshub`'s `/lianhezaobao` route can be retired once both installations
   collect the source. Until then it keeps working — or starts failing, whenever
   the rollout reaches its egress; this change depends on neither.

## Open Questions

None. Whether to offer the other three sections is a later change with its own
path and its own spec, not a decision this one depends on.
