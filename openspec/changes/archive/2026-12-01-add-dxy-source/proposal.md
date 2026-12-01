## Why

The reader's 丁香医生 (DXY) subscription is collected by the same Vercel RSS-hub
deployment the Douban lists used to come from, and it fails with a message that
points at the wrong culprit. Measured against the live deployment and against
dxy.com itself:

- The reader stored `last_error = HTTP 502 Bad Gateway` for
  `…/dxy?token=…`. Reproduced over a proxy (the `*.vercel.app` domain is
  DNS-poisoned from this machine without one), the response is
  `502` with `Server: Vercel`, `X-Vercel-Cache: MISS`, and the 24-byte body
  `Failed to fetch articles` — the route's own body. Vercel delivered a
  response; the route chose the status.
- Every other route on the same deployment answers `200` from the same egress
  (`/caixin`, `/lianhezaobao`, `/douban/hot_movie`, `/x/home`), so the
  deployment and its network are fine and the failure is DXY-specific.
- dxy.com itself answers `200` with `window.$$data` and ten items, from this
  machine and from a foreign exit IP. Nothing about the page changed, and it is
  not geo-blocked.
- DXY's nginx enforces a per-IP request limit: forty back-to-back requests gave
  eight `200` (26 819 B) and thirty-two `429` (564 B, nginx's own 429 page),
  three rapid requests after that gave `200`, `200`, `429`, and the same URL
  answered `200` again twenty seconds later.
- Six probes of the deployed route twenty-five seconds apart gave
  `502, 200, 200, 200, 200, 200`. The subscription's entries landed on 11-28,
  11-29 and 11-30 and stopped today.

So the 502 is DXY's `429` wearing the route's 502 mask: the route never checks
`res.ok`, a 429 page has no `window.$$data`, "no data" becomes "no articles",
and "no articles" is answered `502`. Because a Vercel function shares its
egress address, the reader's hourly poll competes for one per-IP budget with
everything else that leaves that address, which is why the failure comes and
goes.

The fix for the reporting is three lines in another repository. The fix for the
failure is to stop routing a one-request collection through a shared datacenter
IP at all: collecting DXY on the reader's own machine removes the proxy, the
shared budget, the token in the URL, and the `502`-as-everything layer, and does
it in a place the app already has — custom sources.

## What Changes

- A new built-in custom source `dxy` offering the path `articles`, e.g.
  `timeline://dxy/articles`, collecting the articles list dxy.com serves at
  `https://dxy.com/articles`.
- One collection is one request for the list's first page: the ten newest items.
  The list's deeper pages (`?page_index=2` … , server-rendered, ten items each)
  exist but are not collected, because ten items per refresh is far more than
  the site publishes per interval and every extra request spends a per-IP
  budget that refills in tens of seconds, not minutes.
- An entry's identity is the article's own address,
  `https://dxy.com/article/<id>`, built from the id the list carries. It is
  independent of the page the article was collected from and of anything the
  publisher attaches to it, so collecting again adds nothing.
- An entry carries the list's title, its cover art as the entry's image, and its
  brief as the body. No publication time: the list carries none, and the date
  visible in cover paths (`…/2026/1112/…`) disagrees with the list's own order
  and is reused by older items, so a date built from it would be invented.
- Article bodies are not fetched. Ten article pages per collection would be
  refused by the same per-IP limit that causes the current failure, so the
  source is a list collector by construction, not by choice.
- A page that carries no article list is a failed collection with a message
  saying what came back — including the response status, which the Vercel route
  discarded. A list that is genuinely empty is a successful collection with no
  entries. The source never answers `502`, and never reports a collection as
  successful for a page it could not read.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `custom-sources`: 丁香医生's article list is added as a provided source, with
  the one path it offers, the identity its entries carry, the list-only
  collection, and the rule that a collection which reads no list fails visibly
  rather than silently.

## Impact

- `src-tauri/src/sources/dxy.rs` (new): the HTML-to-entries collection — locate
  the `window.$$data=` assignment, scan it to its matching brace with string and
  escape awareness, and map `list.items` to entries.
- `src-tauri/src/sources/mod.rs`: register the source (one static, one line in
  the source list) and add its canonical URL to the tests that name what this
  build provides.
- `src-tauri/src/fetch.rs`: no change — `fetch_bytes` already carries the
  timeout, the user agent, and the rule that a refusal arrives as a
  `FetchError` carrying its status.
- `openspec/specs/custom-sources/spec.md`: the requirement added above.
- Nothing in `my-rsshub` is touched by this change. Its `/dxy` route stays as it
  is for other readers; the fix it deserves (pass `res.ok` through, answer an
  empty channel instead of `502`, cache for five minutes) is a separate
  repository and is not part of this change.
