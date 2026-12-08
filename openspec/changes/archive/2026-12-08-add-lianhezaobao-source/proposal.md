## Why

The reader's 联合早报 subscription is collected by `my-rsshub/app/lianhezaobao/route.ts`,
which parses its publisher's Next.js flight payload: `$('[id="S:0"] script')`, then
`enqueue("…")`, then an index map into `articles`. The publisher is migrating to
Astro, and both sides of that migration are visible at once:

- The page served to this machine is already Astro (`<meta name="generator"
  content="Astro v7.4.0">`) and carries **zero** occurrences of `S:0` and of
  `enqueue(` — 6 of 6 probes of `https://www.zaobao.com.sg/news/china` from the
  route's own user agent.
- A **fresh** render of the route from Vercel's egress still finds them:
  `X-Vercel-Cache: MISS`, `200`, 24 items, at 14:09 on 2026-12-07.

So the route's survival is a property of CDN and rollout state rather than of its
code, and it has no fallback: `extractEnqueueArg` returns `null`,
`fetchArticles` returns `[]`, and the route answers `502 Failed to fetch
articles`. The day its egress sees the new page, the subscription the reader's
release library holds (feed 14, 266 entries from `2026-11-28`) goes from
collecting to failing with nothing in between — the failure this change exists to
avoid, arriving whenever the rollout reaches it.

The list itself does not depend on any of that. `GET
https://www.zaobao.com/news/china` answers `200` (~156 KB; `www.zaobao.com.sg`
302s to that host, and the app's own `my-timeline-rss/0.1` user agent gets the
same page Chrome does) with 27 `<article>` cards under
`data-testid="article-list"`. Each card states a title, an address, an image when
it has one, and at most a clock time — no abstract, which exists only on the
article page.

A source compiled into the reader therefore survives the rollout, and drops what
the route costs: a token in the URL, a third-party deployment to operate, and an
identity on a host that 302s away.

## What Changes

- A new built-in source `lianhezaobao` offering the path `china`, addressable as
  `timeline://lianhezaobao/china`, collecting the china channel's article list.
- One collection is one request: the list page and nothing else. The articles
  themselves are not fetched, so no abstract reaches the entry — the reader sees
  title, cover, and time, and opens the article for its text.
- An entry's identity and link are the article's own address in the publisher's
  canonical form (`https://www.zaobao.com/news/china/story20261207-10118391`,
  matching the page's own `<link rel="canonical">`), so the same article collected
  again — at another position on the list — remains the same stored entry.
- An entry carries the card's image as its cover when the card has one; a card
  without an image is still collected, without one.
- An entry's date comes from the address (`story20261207-…` states the
  publication day) and its clock time from the card's label when the label states
  one, read as the publisher's local time (UTC+8, no daylight saving) and stored
  as an absolute instant. A card labelled with an age (`28分钟前`) states no clock
  time and is dated by first collection; a card labelled with a day (`12月4日`) is
  dated to that day, so an article days old never sorts above today's.
- A page carrying no article list fails the collection with a message naming what
  came back, including the response's status when the publisher sent one; a list
  read and found carrying no items is a successful collection with no entries.
- The source appears among the add-feed input's autocomplete candidates through
  the existing suggestion mechanism, with no change to the input itself.
- The app's two cover images gain `referrerpolicy="no-referrer"`: the publisher's
  current image host (`dss0.zbstatic5.com`) answers `403` to every Referer the
  app's own origin can send, so without it no cover from this source — and none
  from any future publisher that hotlink-protects — would render.
- Reader-visible consequence: the `…vercel.app/lianhezaobao?token=…` subscription
  is replaced by hand, and its 266 entries — all read, none starred — go with it.
  The new subscription starts with the current list's entries unread. Accepted in
  this change, not an oversight.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `custom-sources`: 联合早报's china article list is added as a provided source,
  with the one path it offers, the identity and link its entries carry, the rule
  that the address states the day and the card's label at most a clock time read
  as publisher-local time, the rule that an entry carries no body because the list
  states none, and the rules that a list which cannot be read fails visibly and a
  list with no items is not a failure.

## Impact

- `src-tauri/src/sources/lianhezaobao.rs` (new): the list read, the card
  extraction, and the address-plus-label time rule.
- `src-tauri/src/sources/mod.rs`: register the source (one static, one line in
  the source list) and add its name to the tests that state what this build
  provides.
- `src-tauri/testdata/lianhezaobao-china.html` (new): the captured page trimmed
  to the list, as `dxy-articles.html` is.
- `zaobao-china.tmp.html` (removed): the untrimmed capture at the repository
  root, measurement only, superseded by the trimmed fixture.
- `openspec/specs/custom-sources/spec.md`: the requirement added above.
- `src/components/EntryList.vue`, `src/components/ReadingPane.vue`: the row cover
  and the reading pane's lead cover carry `referrerpolicy="no-referrer"`, so a
  publisher's image host that refuses hotlinking still serves them.
- `src-tauri/src/fetch.rs`, `db.rs`, `sync.rs`: no change. `fetch_bytes` already
  carries the timeout, the user agent, and the rule that a non-2xx arrives as a
  `FetchError` with its status; `finish_entry` already derives the excerpt and
  cover; the entry upsert already fills a late-arriving `published_at` in without
  touching read or star state; the sync document is untouched, so no format
  version moves.
- Nothing in `my-rsshub` is touched. Its `/lianhezaobao` route keeps working for
  as long as its egress sees the legacy payload; retiring it is a decision for
  after both installations collect this source, not a consequence of this change.
