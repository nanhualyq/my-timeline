## Context

See `proposal.md` — Why for the 502 chain. What shapes the approach, measured
against the live site and the live deployment:

**The 502 is the route's own status, not a gateway failure.** Over a proxy, the
deployed route answers `502` with `Server: Vercel`, `X-Vercel-Cache: MISS` and
the 24-byte body `Failed to fetch articles`; every other route on the same
deployment (`/caixin`, `/lianhezaobao`, `/douban/hot_movie`, `/x/home`) answers
`200` from the same egress. Six probes twenty-five seconds apart gave
`502, 200, 200, 200, 200, 200`.

**dxy.com itself is reachable and unchanged.** `GET https://dxy.com/articles`
answers `200` (26 819 B) with `window.$$data={…}` carrying
`tdk`, `categoryList`, `tagId`, `list`, `breadMap`. From this machine and from a
foreign exit IP. The user agent is irrelevant: no `User-Agent` header, a
`python-requests` agent, and a Chrome agent all answered `200` with the same
bytes.

**The publisher enforces a per-IP request limit.** Forty back-to-back requests:
eight `200`, thirty-two `429` — a 564-byte nginx "Too Many Requests" page with no
`Retry-After`. Three rapid requests right after: `200`, `200`, `429`. The same
URL answered `200` twenty seconds later. So the budget is a small burst with a
refill measured in tens of seconds, and a shared datacenter egress competes for
it with its neighbours — which is why an hourly poll from Vercel fails now and
then and works the rest of the time.

**The page's shape, measured:**

```
window.$$data = { tdk, categoryList, tagId, list, breadMap }
                                |
                                v
list = { items_per_page: 10, page_index: 1, total_items: 20264,
         total_pages: 2027, items: [ { id, title, cover, cover_small,
                                       content_brief } … ] }
```

- `id` is a number the site assigns per article (`211431`), and the list page
  renders its links as `https://ask.dxy.com/article/<id>`. `GET
  https://dxy.com/article/<id>` and `GET https://ask.dxy.com/article/<id>` both
  answer `200` with the same article page and no redirect.
- `?page_index=2` is server-rendered (page 2 of 10 items, different ids);
  `?tag_id=<category>` is ignored — `tagId` in the payload stays `0` for every
  category id in `categoryList`. The categories are not addressable by URL.
- Every item carries exactly these five fields, measured on the live page:
  `id`, `title`, `cover`, `cover_small`, `content_brief`. `cover` and
  `cover_small` held the same URL in all ten items, so the second is a fallback
  the source keeps and does not need.
- No item carries a publication time. The cover path looks like one
  (`…/p/s22/2026/1112/…` = 2026-11-12) but the list is not ordered by it, and one
  entry on page 3 reuses a `2019/0919` cover — so it is an asset date, not an
  article date.

**What a source can rely on already:** `sources::resolve` canonicalises the URL
and refuses parameters; `Source::collect` returns a `ParsedFeed`;
`fetch::finish_entry` applies the sanitising, excerpt, and cover rules;
`fetch::fetch_bytes` carries the timeout, the user agent, and the rule that a
non-2xx arrives as a `FetchError` with its status.

**Measured again during verification**, nine minutes after the reader recorded
`HTTP 502 Bad Gateway` for it: the same `…/dxy?token=…` URL answered `200` and
collected two new entries. The failure is intermittent, exactly as a shared
per-IP budget predicts, and it is the reason this source exists.

## Goals / Non-Goals

**Goals:**

- `timeline://dxy/articles` collects the list in one request and behaves like any
  other subscription: interval, folders, sync, marks.
- A failure says what happened, including the status when the publisher sent
  one. A page it cannot read is never reported as a successful empty collection,
  and never as `502`.
- Entry identity is stable across collections and independent of the list's
  position or page.

**Non-Goals:**

- Deeper pages, backfill, or a "how many pages" path segment. See Decisions.
- Fetching article bodies. See the risk on the request budget.
- Category paths: the site does not address them, so neither does the source.
- Touching `my-rsshub`. Its `/dxy` route keeps serving other readers; the fixes
  it deserves are a separate change in a separate repository.

## Decisions

### One request, first page, ten items

`path = "articles"`, one `GET https://dxy.com/articles`, `list.items` as the
collection.

Alternatives considered and rejected:

| alternative | why not |
| --- | --- |
| three pages (~30 items) for first-collection backfill | three back-to-back requests sit inside the measured burst budget of eight, but a partially depleted bucket can refuse page 2 — which forces partial-failure handling into a source whose whole job is one request. Ten items per refresh is already far above the site's publishing rate. |
| ten pages (~100 items) | over the burst budget by construction, so it would routinely be refused mid-walk. |
| a trailing page-count path segment (`articles/3`) | the page count only matters on the first collection, and it would make two subscriptions of one source differ by a number that means nothing after the first refresh. |

Douban's source asks for 50 items in one request and is not a precedent here: the
cost there is one request, the cost here is one request *per page*.

### Identity is the article's address, built from its id

`guid = link = https://dxy.com/article/<id>`.

The list renders the same article as `https://ask.dxy.com/article/<id>`, and both
hosts answer `200` with identical content. Building the address from the id
rather than copying the list's `href` means the source owns the string: if the
publisher moves the list's links to another host or appends a marker, no stored
entry changes identity, which is the rule `sources/mod.rs` states for every
source (`bbc` exists because BBC's own GUID does exactly that).

### No publication time

`published_at: None`, so the store dates an entry by when it was first collected —
the same call as `douban`. The two date-shaped things the page offers are both
worse than no date:

- the cover path's `2026/1112` disagrees with the list's own ordering and is
  reused across articles (`2019/0919` on page 3), so it dates the asset;
- `page_index` is a position, not a time, and the order it encodes is not
  chronological.

Two installations therefore date the same article by their own first collection.
Synced state is marks, not dates, so this shows as a different order on two
devices until each has collected once — accepted, and already true for `douban`.

### The brief is the body, not an abstract

`body_html = <img src=cover alt=title> + <p>brief</p>`, `summary_html = ""`, and
`declared_cover = cover`. This is `douban`'s pattern exactly: there is no
separate abstract, and `finish_entry` derives the list snippet from the body
when no summary is offered. The brief arrives truncated mid-sentence
(`…感觉脑子好像不`), which is what the publisher publishes; the article itself is
one click away and is not fetched.

### Locate the payload by scanning, not by pattern

The list is inside a `<script>` as `window.$$data={…}`. Extraction is: find that
assignment, then scan forward tracking brace depth, string state, and backslash
escapes, and hand the slice to `serde_json`.

Alternatives considered:

- **a regex for the object** — the RSS-hub route's own notes record why this
  fails: a non-greedy match stops at the first `}`.
- **the deployment's depth counter, as written** — it does not track strings.
  Today's page happens to contain balanced braces inside strings, so the naive
  scan lands on the same byte as a string-aware one (verified: both resolve to
  offset 14 … 5106). The payload is arbitrary Chinese prose, so this is luck, not
  a contract.
- **parsing the rendered HTML markup instead** — the card classes are a styling
  detail and change without notice; the embedded payload is what the site's own
  client reads.

### Absence of the list is a failure; an empty list is not

- Status ≥ 400 → `FetchError` from `fetch_bytes`, carrying the status. The reader
  shows `HTTP 429 Too Many Requests`, which is the truth the current feed hides.
- `200` but no `window.$$data` (or no `list.items`) → `Err` naming what came
  back, e.g. `dxy answered a page with no article list (…)`. This is the case a
  WAF challenge page, a rewritten page, or an HTML error page takes, and it must
  never look like "collected nothing".
- `200` with `list.items: []` → `Ok(ParsedFeed { entries: vec![] })`, a
  successful collection with no entries.

This is the same rule the `douban` source was created under, and the same
anti-pattern the old `/dxy` route keeps repeating: zero items is not `502`.

### The channel

`title = "丁香医生 - 科普文章"` — the string the replaced feed's channel already
carried, so the sidebar does not rename itself for no reason. `site_url =
https://dxy.com/articles`.

## Risks / Trade-offs

- **The page changes and the source stops finding the list** → the failure is
  loud and specific (`no article list`), not a silent empty collection, and the
  fix is one function. Tests use a captured page fixture, so a change in the real
  page cannot pass unnoticed as a passing test.
- **The reader now shares the per-IP limit with its browser** → one request per
  collection against a burst of eight means a refresh never approaches the limit;
  a human opening dxy.com in the same browser at the same moment still can. The
  interval floor (60 minutes by default) is what keeps this true.
- **A manually triggered refresh loop** (the reader pressing refresh repeatedly)
  → each attempt is one request, so a handful is still inside the budget; the
  tenth in a minute would come back `429` and be reported as `429`, which is
  honest and self-limiting.
- **Scraping rot is real but bounded here** → the payload is the site's own
  server-rendered state for the list; there is no authenticated API behind it
  (`/app/i/columns/article/list` answers `{"error":{"code":101,
  "message":"暂无数据"}}` without a column id, and every `/view/i/article/...`
  guess answered `404`). If a public JSON list endpoint appears later, it
  replaces the extraction function and nothing else.
- **No dates means ordering by collection time** → accepted above; the trade-off
  is that an article first seen a day late sorts as if published then.
- **The `Remove` flow cannot be driven over CDP** → it asks the native dialog
  plugin to confirm, and `window.__TAURI_INTERNALS__` (and its `invoke`) is
  defined non-writable and non-configurable, so the dialog cannot be stubbed from
  the page the way a web confirm can. The verification removed the old
  subscription with `remove_feed`, the command the confirmation leads to; any
  future flow behind a native dialog has the same obstacle.

## Migration Plan

1. Add the source; `timeline://dxy/articles` becomes acceptable in the add box.
2. The reader adds it and deletes the Vercel `/dxy` subscription. Read and star
   marks pair on `(feed_url, guid)`, so the old feed's marks do not carry over;
   the old feed's entries are dropped with it. Accepted: the list rotates, and
   the move is what removes the 502.
3. Rollback is deleting the subscription and re-adding the Vercel URL; nothing in
   the schema or the sync document changes.
