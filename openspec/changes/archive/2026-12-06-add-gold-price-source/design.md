## Context

The change adds one file plus one registry line to
`src-tauri/src/sources/`, reusing everything behind the `Source` trait: the
resolver, suggestions, `fetch_bytes`, `ParsedFeed`/`store_feed`, sanitising,
and sync all stay untouched. See proposal.md for why. What shapes this design
is that gold price is the first source that is not a list of articles: it is a
single value that changes over time, so "what identifies an entry" and "what
the timeline means" have to be decided deliberately rather than inherited from
a publisher's GUID.

Measured facts this design rests on (probed 2026-12-06):

- `https://api.gold-api.com/price/XAU` and `.../XAU/CNY` answer `200` with
  JSON, no key, no special headers; the docs state a limit of 6 requests per
  second. The CNY quote is per troy ounce (25373.99 CNY at 3795.15 USD).
- The API's `updatedAt` advances even while `price` is unchanged (observed
  `08:34:18Z` → `08:35:18Z` → `08:41:48Z` with price constant), so it is a
  server tick, not a price-change event — every collection has a timestamp to
  key on.
- Google's search result panel for "gold price" cannot be fetched over plain
  HTTP (JS-rendered, anti-bot) — the problem this API route avoids.
- `finance.sina.com.cn/futures/quotes/GC.shtml` answers `200` (human quote
  page, Chinese, with chart context).
- The add-feed input's suggestions and the unknown-source error both derive
  from the registry, so registering the source is sufficient for both.

## Goals / Non-Goals

**Goals:**

- A `timeline://gold-price/new` subscription that behaves exactly like the
  five existing sources in refresh, sync, read/star, and failure reporting.
- A timeline whose entries are individual readings, with identities stable
  across collections and across installations.
- Clean failure semantics: a refused or malformed answer is a named failure,
  never a silent "collected nothing".

**Non-Goals:**

- No price alerts, thresholds, or change detection (the douban-style path
  parameter pattern is not used; the path space is exactly `new`).
- No chart images, sparklines, or historical endpoints — one reading per
  collection.
- No other metals (silver etc.), no other currencies beyond USD and CNY, no
  configurable units.
- No caching or coalescing layer between refreshes: whatever the API says at
  collection time is what is stored.

## Decisions

### D1: The entry's identity is the API's `updatedAt`, not a date and not the local clock

Alternatives considered:

- **Calendar date in the guid** (`.../new/2026-12-06`): rejected by the user
  for a good reason — the refresh interval is editable (down to one minute),
  so "one row per day" is wrong the moment the reader collects twice a day,
  and a date would collapse several readings into one row that overwrites
  itself.
- **Local collection clock**: gives unique guids per collection, but two
  installations collecting the same reading would derive different guids, so
  read/star marks would never pair through sync — the mark-pairing rule that
  `custom-sources` exists to guarantee.
- **Chosen: the API's `updatedAt`**: the same reading has the same stamp on
  every installation, so marks pair; re-collecting within the same stamp
  refreshes the row in place (price is live, the row shows the latest value);
  a later stamp is a new row. Granularity follows the refresh interval
  naturally, and changing the interval later re-keys nothing — old rows keep
  their identities.

Consequence accepted: because `updatedAt` ticks while the price is static, a
day with an unchanged price still produces one row per reading. This is
fidelity, not noise — the timeline records readings, and the reader asked for
interval flexibility.

### D2: Two requests (`XAU` + `XAU/CNY`), both required

- **Two requests (chosen)**: each field comes from the quote that publishes
  it; the only conversion is dividing the CNY ounce quote by 31.1034768
  grams/troy-oz for display. Both requests must succeed, matching the existing
  sources' rule (caixin's two lists) that a partial answer is a named failure,
  not a half-entry.
- **One request + client-side FX**: rejected — the exchange rate would come
  from a second upstream with its own failure modes, to save one call against
  a 6 req/s budget we use two calls of.

Both requests are plain `fetch::fetch_bytes` GETs; no headers are needed
(unlike douban's `Referer`), and a refusal arrives as `FetchError` with its
status, which is the failure message the spec requires.

### D3: Path `new`, offered as-is

The registry requires a finite path set; `new` is the only path, so the
suggestion is `timeline://gold-price/new` and resolves unchanged. The name was
chosen by the user (from `today`, rejected because entries are not per-day).
Path permanence applies: once shipped, `new` cannot be renamed without
breaking stored subscriptions and sync marks.

### D4: Title carries both units; link goes to a public quote page

- Title: `金价 $3795.15/盎司 (815.8 元/克)` — the dollar spot price is the
  internationally quoted number, the gram price is what a CNY reader actually
  thinks in; both in the title so the list row is readable without opening the
  entry. Each figure carries its own unit in the title — per troy ounce and per
  gram — because a bare `$3795.15` next to `815.8 元/克` invites reading the
  two as the same unit. Exact formatting (rounding, symbol order) is an
  implementation detail the scenarios only pin down as "states both currencies'
  units".
- Link: `https://finance.sina.com.cn/futures/quotes/GC.shtml` (HTTP 200
  verified) — Chinese-language quote page with chart context, matching the
  reader of a CNY-titled entry. Alternatives: `gold-api.com` (302 redirect,
  no human content) and kitco (English-only). The link is cosmetic —
  `ReadingPane` renders it only when present — so changing it later is
  non-breaking.
- `published_at` = `updatedAt` (an absolute instant with `Z`), so ordering,
  the read window's day, and retention all work as they do for caixin's
  absolute instants.

### D5: Failure messages follow the dxy/caixin shape

A non-2xx status already travels as `FetchError { message: "HTTP …", status }`.
The new failure modes unique to this source are a missing `price` or a missing
`updatedAt` in an otherwise-200 answer — each becomes a plain message naming
what was absent, e.g. `gold-price answer carried no updatedAt`. This mirrors
dxy's "page with no article list" rule: a 200 that is not a reading is a
failure, not an empty collection.

## Risks / Trade-offs

- **[Upstream availability] `api.gold-api.com` is a free third-party service
  with no SLA.** → It fails the way every other source fails: `FetchError`
  with the status, subscription stays, refresh reports it. The alternative
  (a paid key-based API) adds secret management to a local-first app for no
  behavioral gain. Fallback to sina's `hf_XAU` text feed (probed working,
  needs only a `Referer`) is possible later without touching the spec — the
  spec fixes observable behavior, not which host is polled.
- **[Row volume] A one-minute interval produces up to 1440 rows/day.** →
  Retention (existing feature) prunes by age; the default interval is 60
  minutes; read/star state is per-row and unaffected. Documented, accepted.
- **[Guid stability across API changes] If the API ever alters `updatedAt`
  format or omits it.** → Missing field is a named failure (D5); a format
  change that stays parseable as an instant would keep guids unique per
  reading. A format change that breaks parsing fails visibly rather than
  re-keying anything, because no stored guid is ever rewritten.
- **[Sina link rots] The GC page URL may move.** → Cosmetic only; entries
  already store the link string, and updating the constant affects new
  readings alone.

## Migration Plan

None: a new source with no existing subscriptions, no schema change, no
frontend change. Rollback is removing the registry line, which leaves any
created subscription in the library failing as an unknown source — the
existing, spec-defined behavior for a source a build does not provide.

## Open Questions

None — the path name, identity rule, source host, units, and link target were
all decided during exploration and are reflected in the specs.
