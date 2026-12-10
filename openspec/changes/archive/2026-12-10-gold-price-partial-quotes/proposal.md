## Why

The `gold-price` source collects two quotes from `api.gold-api.com` — one in
USD, one in CNY — and its rule today is that either request failing fails the
whole collection. That rule assumes both requests always succeed, and the
provider does not honour the assumption: measured on 2026-12-10, one burst of
requests to `/price/XAU` answered `404 {"error": "Symbol not found"}` seven
times out of eight, `/price/XAU/CNY` answered 404 eight times out of eight,
and the plain USD endpoint flipped between 200 and 404 within the same second.
The reader's egress address changes too, and the provider is known to answer
per-IP. The result is a subscription that reports `HTTP 404 Not Found` and
records no reading at all, even though one of the two quotes came back fine —
a half answer thrown away because the other half was refused.

## What Changes

- A gold-price collection succeeds when **at least one** of the two quotes
  answers with a price and an `updatedAt`. The refused or malformed quote no
  longer fails a collection that has a usable reading.
- The entry carries every figure its quotes support: with both quotes it is
  today's title (`$X/盎司` and `Y 元/克`); with only the USD quote it states the
  dollar figure alone; with only the CNY quote it states the gram price alone.
  The body follows the same rule, and the entry still has no image and links to
  the same public quote page.
- The entry's identity becomes **the `updatedAt` of the quote the reading was
  built from**, preferring the USD quote when both answered, so a full reading
  keeps exactly the identity it has today and a degraded one is keyed by the
  stamp that actually exists.
- A quote that answers but cannot be trusted — a refusal status, an
  unparseable body, a wrong currency, an unreadable stamp, a missing price —
  is treated as having answered nothing and contributes no figure. Only when
  **no** quote is usable does the collection fail, with a message naming what
  each request came back with (including the body the API sent with a
  refusal), and that failure is not recorded as a collection that found
  nothing.
- The failure message for a quote that refused now includes the response body
  the provider sent (`{"error": "Symbol not found"}`), because the bare status
  cannot distinguish "the provider is broken" from "our URL is wrong".

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `custom-sources`: the gold-price requirement's failure semantics (one quote
  suffices; both failing is still a named failure) and its title/identity rules
  (figures present are the figures stated; identity is the stamp of the quote
  used, USD preferred).

## Impact

- `src-tauri/src/sources/gold.rs` — `collect_from` keeps per-quote results
  instead of failing at the first error; `entry`/`feed` take an optional quote
  per currency; tests for the two degraded directions, for both-failed still
  failing, and for identity in each case.
- `src-tauri/src/fetch.rs` — `fetch_bytes` keeps the response body for a
  non-2xx status so the source can name what the provider said (small, additive;
  no other source's message changes shape).
- `openspec/specs/custom-sources/spec.md` — the gold-price requirement and its
  scenarios, amended by this change's delta.
- No frontend, database, or sync-schema change: a degraded entry is an ordinary
  entry, and its identity still comes from the upstream stamp alone.
- External dependency unchanged: `api.gold-api.com`, keyless, 6 requests/second.
