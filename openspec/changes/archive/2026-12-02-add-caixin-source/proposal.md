## Why

The reader's 财新 (Caixin) subscription is collected by the same Vercel RSS-hub
deployment `dxy` used to come from, and its dates are wrong — which in this app
silently breaks read-state sync. Measured against the reader's release library,
the deployed route, and caixin.com itself:

- 25 of the 123 stored entries of the `…/caixin?token=…` subscription carry a
  publication date a year in the past (`2025-11-30`, `2025-12-01`, `2025-12-02`),
  while their links (`…/2026-12-02/102511037.html`) and the article pages state
  2026. The same article exists under both years in one library: entry `1587`
  was first stored as `2026-12-01` and later overwritten as `2025-12-01`.
- The route (`my-rsshub`, `app/caixin/route.ts`) parses the homepage's
  `12月02日 18:08` with `new Date(year, month, day, hour, minute)` — server-local,
  and Vercel is UTC — then subtracts a year whenever the result lies in the
  future. At a collection made at `2026-12-02T11:43Z`, `11:56` becomes
  **2025**-12-02T11:56Z and `11:02` stays 2026-12-02T11:02Z: the split is exactly
  the collection's UTC clock reading, reproduced to the second against the
  stored rows. It also explains the flip: the same article is dated by whenever
  it happens to be collected.
- The app shares a read mark by `(feed URL, entry identifier)` but *bounds* it by
  the entry's ordering day: `read_horizon_day` is today − 7 days, and
  `db::record_read_mark` records nothing for an entry before it. So reading a
  2025-dated article on the phone left no `sync_marks` row at all, the document
  never carried it, and the desktop showed it unread — and the desktop's own
  read is equally unshareable. Verified on the exact entry the reader reported
  (`…/2026-12-02/102511037.html`, 王莉霞): no ledger row on either installation,
  and the last uploaded document's 1135 marks all fall inside the window.
- The route also shifts every time by eight hours (Beijing wall clock emitted as
  GMT): entries stored as `2026-12-02T11:02Z` were published at `03:02Z`.
- 财新 itself serves the same list as JSON — the payload its own homepage "load
  more" call uses — with a real Beijing timestamp, an abstract, and cover URLs.

## What Changes

- A new built-in custom source `caixin` offering the path `news`, e.g.
  `timeline://caixin/news`, collecting 财新网's homepage news list together with
  the photo-gallery list the same homepage draws from.
- One collection is two requests, one per list: up to 50 text items (about two
  days of news) and up to 10 photo-gallery items (which are published rarely, so
  ten span weeks). Both requests read the site's own JSON endpoint
  `gateway.caixin.com/api/extapi/homeInterface.jsp`, not page markup.
- An entry's identity and link are the article's own address exactly as the
  publisher lists it (`https://china.caixin.com/2026-12-02/102511037.html`).
  That is the address `douban` already uses as identity, and it is byte-identical
  to the `guid` the subscription being replaced stored, so entries collected
  before this change keep their meaning.
- An entry carries the publisher's title (`desc`), its abstract (`summ`) as the
  summary — the replaced feed carried none, so every 财新 row showed only a title
  — its first image as the cover, and the publication time the publisher states,
  read as Beijing time and stored as the absolute instant, so the day an entry is
  ordered by is the day it was published.
- Neither list's items are fetched: the source is a list collector, and article
  pages are one click away as they are for `dxy` and `douban`.
- A list that cannot be read fails the collection with a message naming which
  list it was and the response's status; a list that is read and empty is a
  successful collection carrying no entries. The source never reports a partial
  collection as a complete one.
- Reader-visible consequence: the `…vercel.app/caixin?token=…` subscription is
  replaced by hand, and the read and star state recorded against it does not
  carry over to the new subscription. That is accepted in this change, not an
  oversight; the affected entries are re-collected as unread.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `custom-sources`: 财新网's news and photo lists are added as a provided source,
  with the one path it offers, the identity and link its entries carry, its
  summary and cover, the rule that a stated publication time is Beijing time
  stored as an absolute instant, and the rule that a collection which reads no
  list fails visibly and names the list.

## Impact

- `src-tauri/src/sources/caixin.rs` (new): the two list reads, the per-item
  mapping, and the Beijing-to-UTC time conversion.
- `src-tauri/src/sources/mod.rs`: register the source (one static, one line in
  the source list) and add its name to the tests that state what this build
  provides.
- `src-tauri/testdata/caixin-news.json`, `src-tauri/testdata/caixin-photos.json`
  (new): captured responses, trimmed to the items the tests assert on.
- `openspec/specs/custom-sources/spec.md`: the requirement added above.
- `src-tauri/src/fetch.rs`, `db.rs`, `sync.rs`: no change. `fetch_bytes` already
  carries the timeout, the user agent, and the rule that a refusal arrives as a
  `FetchError` with its status; `finish_entry` already derives the snippet and
  cover; the sync document is untouched, so no format version moves.
- Nothing in `my-rsshub` is touched: its `/caixin` route can be retired once both
  installations collect the source instead.
