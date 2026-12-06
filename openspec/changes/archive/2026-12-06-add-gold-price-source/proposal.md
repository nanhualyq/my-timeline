## Why

The reader wants the current gold price as a subscription, but gold has no
publisher feed: Google's "gold price" result panel is JS-rendered and refuses
plain HTTP, and the market-data sites that would work instead each need their
own fetching tricks. A built-in source that reads a key-free JSON API gives the
reader a `timeline://` subscription that refreshes, syncs, and reads like every
other one — and, because each collected reading is its own entry, the
subscription grows a price history over time.

## What Changes

- A new built-in source `gold-price` offering the path `new`, addressable as
  `timeline://gold-price/new`.
- Each collection reads the current spot gold price from `api.gold-api.com`
  (two requests: `XAU` in USD and `XAU` in CNY; no API key) and stores one
  entry per reading, titled with the USD price and its gram-converted CNY
  price, dated by the API's own `updatedAt`, linking to a public quote page.
- The entry's identity is the reading's `updatedAt` timestamp from the API —
  not the local collection clock and not a calendar date — so two installations
  collecting the same reading pair their read/star marks through sync, and the
  granularity of the timeline follows the subscription's refresh interval
  without re-keying existing entries when the interval changes later.
- The source appears among the add-feed input's autocomplete candidates through
  the existing suggestion mechanism, with no frontend change.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `custom-sources`: adds the requirement providing the `gold-price` source with
  its `new` path, its entry identity rule (the API reading timestamp), its
  title/link/date shape, and its failure semantics for a missing or refused
  price answer.

## Impact

- `src-tauri/src/sources/` — new `gold.rs` plus one registration line in
  `mod.rs` (and its entry in the tests that enumerate source names).
- `src-tauri/src/sources/mod.rs` — no trait or resolver change; the new source
  is picked up by the registry, so suggestions and error messages follow.
- `src-tauri/src/fetch.rs` — no change: the source returns the shared
  `ParsedFeed`, so storage, sanitising, and identity pairing are reused as-is.
- External dependency: `api.gold-api.com` (free, no key, 6 requests/second)
  becomes a second upstream alongside the existing five sources' publishers.
- No frontend, database, or sync-schema change.
