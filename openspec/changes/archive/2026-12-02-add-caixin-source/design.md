## Context

See `proposal.md` — Why for the year-off-by-one chain and the read-mark
consequence. What shapes the approach, measured against the live site, the live
deployment, the replaced route's source, and the reader's release library:

**The replaced route dates entries by when they are collected, on a UTC clock.**
`my-rsshub/app/caixin/route.ts` scrapes `https://www.caixin.com/?HOLDZH` and does:

```ts
const d = new Date(year, +月 - 1, +日, +时, +分)   // server-local; Vercel is UTC
if (d.getTime() > Date.now()) d.setFullYear(year - 1)
```

Replayed with `TZ=UTC` and a collection at `2026-12-02T11:43:05Z` (the reader's
own), the homepage's `12月02日 11:02` yields `2026-12-02T11:02:00Z` and
`12月02日 11:56` yields `2025-12-02T11:56:00Z`. The reader's library holds
exactly that split: entries stamped `11:56`–`18:44` are dated 2025, entries
stamped `06:53`–`11:02` are dated 2026. 25 of the subscription's 123 entries are
a year early; two of them (`1324`, `1587`) were first stored with a correct date
and overwritten later, because whether the guard fires depends on the clock
reading at collection time.

**The app cannot absorb that.** Read marks pair on `(feed_url, guid)` but are
windowed by the entry's ordering day: `db::record_read_mark` writes nothing when
`day < read_horizon_day` (today − 7), `sync::project` drops it, `prune_marks`
deletes it. On the reported entry the phone's read left no ledger row, so the
document never mentioned it and the desktop stored it unread. The library's
`read_horizon_day` was `2026-11-25`; the entry's day was `2025-12-02`.

**财新 serves the same list as JSON.** The homepage's own "load more" call:

```
GET https://gateway.caixin.com/api/extapi/homeInterface.jsp
      ?subject=100589266&start=1&count=50&type=2
→ { count, maxes: 1000, start, version: "20240115", datas: [ … ] }
```

Both subject ids are hardcoded in the homepage's `getMoreNewsForIndex` script:
`100589266` for the text list, `101117089` for the photo galleries. One item,
verbatim from today's response:

```
{ nid: 102511037, desc: "14年敛财1.44亿元 蒙古族女高官王莉霞一审被判无期",
  summ: "内蒙古…", link: "https://china.caixin.com/2026-12-02/102511037.html",
  time: "2026-12-02 18:08:52",
  pict: { imgs: [ { url: "https://img.caixin.com/2026-12-02/179620602592149.jpg" } ] },
  channelDesc: "要闻", audioUrl: "https://audio.caixin.com/…", … }
```

Measured on today's responses:

- `time` is a real Beijing timestamp to the second (`18:08:52` matches the
  article page), present on all 30 sampled items, in `%Y-%m-%d %H:%M:%S`.
- `desc` is the title, `summ` the abstract: present on all 30 items, plain text
  (no markup, no entities in the sample).
- `pict.imgs` is present on 27 of 30, holding full-size URLs; `picdim` is
  optional and omitting it changes neither the size nor the URLs.
- `link` is always `https://` and lands on six hosts (`www`, `china`, `finance`,
  `international`, `mini`, `photos`), and is byte-identical to the `guid` the
  replaced subscription already stored for the same articles.
- `count=30` reaches back to `2026-12-01 18:06`, `count=50` to `2026-11-30
  22:26`, `count=100` to `2026-11-27 21:14` — one request each, ~300 KB and
  ~600 KB. `nid` is unique within a response.
- The text list is not strictly ordered by `time` (ranked items break the
  descent), so nothing relies on the order; the store orders by `published_at`
  anyway.
- The photo list is sparse: eight galleries spanned `2026-12-01` to `2026-10-02`.
- A plain `User-Agent` is enough; no cookie, referer, or token is needed.
- No official RSS exists any more: `https://www.caixin.com/rss/` and
  `…/rss/all.xml` both redirect to `other.caixin.com/404/index.html`.

**What a source can rely on already:** `sources::resolve` canonicalises the URL
and refuses parameters; `Source::collect` returns a `ParsedFeed`;
`fetch::finish_entry` applies the sanitising, excerpt, cover, and snippet rules;
`fetch::fetch_bytes` carries the timeout, the user agent, and the rule that a
non-2xx arrives as a `FetchError` carrying its status. `chrono` is already a
dependency, so the time conversion needs no new crate.

## Goals / Non-Goals

**Goals:**

- `timeline://caixin/news` collects 财新's news and photo lists and behaves like
  any other subscription: refresh triggers, intervals, folders, sync, read and
  star state, OPML.
- An entry's day is the day it was published, on every installation, at every
  collection time.
- The reader gets the abstract and the cover the publisher already publishes —
  the replaced subscription carried neither.
- A collection that could not read a list says so, naming the list.

**Non-Goals:**

- Fetching article pages, handling the paywall, or extracting article bodies.
- Audio and video items (`audioUrl`, `video`): the item is a news entry; its
  audio edition is not a second entry.
- Migrating the read and star state of the subscription being replaced. Accepted
  in this change (see Migration Plan).
- Fixing `my-rsshub`. Its route keeps its dates until it is retired.
- Sorting-by-collection or de-duplicating across lists beyond identity: the
  store already does both.

## Decisions

### The site's JSON endpoint, not the homepage markup

`GET gateway.caixin.com/api/extapi/homeInterface.jsp?subject=<list>&start=1&count=<n>&type=2`,
one collection per subject. The payload is what the site's own front end
consumes, so it is a contract 财新 has to keep for its homepage to work; the
`.news_list > dl` / `.news_list > .news_img_box` classes the replaced route
scraped are styling that changes without notice. This is the same judgement
`dxy` records for `window.$$data` over card classes.

Alternatives considered and rejected:

| alternative | why not |
| --- | --- |
| scrape the homepage markup, as the replaced route does | the class names are presentation, the list is truncated to what the first paint shows, and the time text is a year-less `12月02日 18:08` — the exact string whose parsing went wrong. |
| keep consuming the Vercel route and only ask for a date fix | the fix is in another repository, and every collection still crosses a shared datacenter egress with a token in the URL. The route is to be retired; this source is why it can be. |
| collect the photos through a second path (`/photos`) | the reader's old subscription carried both (the scrape walked both selectors), and one subscription that refreshes both keeps the sidebar as it was. A second path is still available later without breaking this one. |

### Beijing time in, absolute instant out

The list states `%Y-%m-%d %H:%M:%S` with no offset and no zone — it is Beijing
wall clock. The source parses it naive, attaches `+08:00`, and stores the UTC
instant (`2026-12-02T10:08:52+00:00`), which is the representation `feed-rs`
already produces for every other publisher in the library, so no consumer sees a
second format.

The rule that makes this robust is negative: **a wall clock is never compared
with the collection's clock**. The replaced route's guard did exactly that, and
on a UTC runtime it dated every item whose clock time lay later in the day than
the collection as last year. Nothing here inspects "now" except the fallback for
an unreadable time, and that fallback is "no time at all".

An unreadable or absent `time` yields `published_at: None`, so the store dates
the entry by first collection — `douban`'s and `dxy`'s rule. Substituting the
collection time, as the replaced route did for unmatched text, makes an invented
date indistinguishable from a stated one.

### Identity and link are the publisher's own address

`guid = link` exactly as the list gives it, e.g.
`https://china.caixin.com/2026-12-02/102511037.html` — `douban`'s rule.

Why not the publisher's numeric id (`nid`): it is stabler in theory but is not an
address, so the source would have to invent a key (`caixin:102511037`) that no
publisher page ever shows, while the address has to be kept anyway for the entry
to be openable. Matching, for free, the `guid` the subscription being replaced
already stored for the same articles is the tie-breaker: 123 stored entries and
their links agree byte for byte, across six hosts.

Risk accepted: if 财新 ever re-lists an existing article under a different host,
the same article is stored twice. Measured over three days of two collections a
day, host and path were stable per `nid`.

### Both lists are required

The text list is the subscription; the photo list is folded in because the
replaced subscription carried it. A failure in either fails the collection with a
message naming the list (`caixin's photo list: …`).

Rejected: treating the photo list as best-effort and reporting success when it
fails. That is the shape the `dxy` change removed — a collection that answers
"fine" about items it never received. The photo list is small (36 KB) and comes
from the same gateway, so its failures are the same failures as the text list's.

### 50 text items, 10 photo items

`count=50` reaches back about two days, which is far more than the ~25 articles a
day the list carries; `count=100` reaches five days at twice the bytes
(~600 KB), which a phone on a metered connection pays for every refresh. Ten
photo items span weeks, because galleries are published every few days.

This is a knob, not a contract: raising it changes how far back the first
collection reaches and how much a refresh costs, and nothing else.

Two lists means at most two requests per collection, and identity decides what
enters the store: the items are de-duplicated by identity and handed to the store
unsorted, which orders them by `published_at` regardless of the order it receives
them in.

### The abstract is the summary, not the body

`summary_html = summ`, `body_html = <img src=cover alt=title> + <p>summ</p>`,
`declared_cover = pict.imgs[0].url`. `finish_entry` prefers a summary for the
row snippet, so the list now shows the publisher's own abstract; the replaced
subscription had no description at all, so every 财新 row was a title alone.

Photo galleries carry several images; the first is the cover and the body names
it, exactly as `dxy` handles a card whose cover is the only picture it has. The
gallery's other frames are not fetched — they are on the gallery page.

### Absence of a list is a failure; an empty list is not

`datas` missing, a body that is not JSON, and a non-2xx status are three named
failures; `datas: []` is a successful collection with no entries. The distinction
is what lets the reader tell "财新 has published nothing" from "the collection
did not run", which is the failure mode the replaced route hid behind its own
`502`.

### The channel

Title `财新网 - 首页新闻` — the string the subscription being replaced already
carries, so the sidebar row does not rename itself — and
`site_url = https://www.caixin.com/`.

## Measured during implementation

Built and driven in the dev app on 2026-12-02, over CDP as `AGENTS.md` describes:

- Adding `timeline://caixin/news` collected immediately — the add path fetches,
  so the sidebar showed `财新网 - 首页新闻` with **60** unread entries without a
  separate refresh: 50 news items and 10 galleries, and the de-duplication
  removed nothing because the two lists are disjoint in practice.
- The reported entry stored as `published_at = 2026-12-02T10:08:52+00:00`, its
  ordering day `2026-12-02`, and its row rendered `12/2/2026, 6:08:52 PM` — the
  publisher's own time, not a date a year early and not eight hours late.
- Its row carried the publisher's abstract as the snippet and its cover, which
  the replaced subscription had neither of.
- Opening it wrote `sync_marks(feed_url = timeline://caixin/news,
  guid = …/102511037.html, day = 2026-12-02, read = 1)` — inside
  `read_horizon_day = 2026-11-25`, which is the fact the bug report was about.
  Two further collections added no rows, changed no counter, and left the mark.
- The three items without `pict` in today's news list are ordinary articles: a
  cover-less entry is a text-only body, not a reason to drop the item.

## Risks / Trade-offs

- **The endpoint is undocumented.** It is the site's own front end's contract,
  which is the strongest thing available without an official feed (`/rss/` is
  gone). If its subject ids or field names change, every collection fails
  visibly rather than returning an empty channel, so the reader learns.
- **Two requests per collection** double the chances of a refusal compared with
  one, and a photo-list outage blocks the news list. Accepted over reporting a
  partial collection as a success.
- **50 items is a window, not an archive.** An installation not opened for more
  than ~2 days misses the older posts, as with any list feed; the count is the
  knob.
- **No test reaches the network**, so an upstream shape change is caught by the
  first real collection in the app, not by `cargo test`. The captured fixtures
  pin today's field set and the timezone rule; a new field is not a failure.
- **The reported bug's read state is gone.** The marks for the 25 misdated
  entries were never recorded — not on the phone, not on the desktop, not in any
  document — so this change cannot restore them. Reading them again on the new
  subscription records marks that do sync.
- **Galleries stay in the list for weeks**, so their `published_at` is old and
  their read marks fall outside the 7-day sharing window: reading a gallery on
  one device stays per-device. Unchanged behavior for any old entry, and a
  separate question about the window's shape.
- **A change to the publisher's time format is silent.** `time` is accepted only
  in the one shape 财新 states it (`%Y-%m-%d %H:%M:%S`); anything else becomes
  `None`, so every entry would be dated by arrival — rows would still sort and
  read marks would still sync (the arrival day is inside the window), but the
  order would stop matching the publisher's, and no message would say why. A
  tolerant parser would instead guess a year, which is the failure this source
  exists to remove.
- **`audioUrl` and `video` are ignored.** 财新's audio editions of the same
  articles exist for some items; they are the same article, not a second entry.

## Migration Plan

1. Add `timeline://caixin/news` in the app and refresh once. Entries are new rows
   under a new feed URL; nothing else changes. No schema change, no sync-document
   version bump, so an installation that has not upgraded simply keeps collecting
   the old feed URL.
2. Remove the `https://my-rsshub…/caixin?token=…` subscription by hand. Its
   entries cascade away with it.
3. Read and star state is **not** migrated (a decision made in this change's
   request): the affected articles are re-collected as unread on the new
   subscription. Because the identity rule matches the old `guid` exactly, a
   migration could be added later as a one-off that copies entry flags between
   the two feed rows and writes ledger rows; it is deliberately not part of this
   change.
4. `my-rsshub`'s `/caixin` route can be retired once both installations collect
   the source. Until then it keeps answering, with its dates still wrong.
