## Why

The reader's three Douban lists (hot movies, hot TV, now-showing films) are
collected by a Next.js app deployed on Vercel (`my-rsshub-dun-one.vercel.app`),
and that deployment fails often enough to be unusable as a subscription source.
Measured against the live deployment:

- `GET /douban/hot_movie?min=9` returns `502` **every time**. The route answers
  `502` when the rating filter leaves nothing, and the hot-movie list currently
  tops out at 8.7, so the threshold can never be met.
- Any upstream failure is also `502`: the route maps every non-2xx from Douban
  onto a gateway error, so a wrong parameter, a throttled caller and a real
  outage are indistinguishable to the reader.
- The route omits `s-maxage`, so Vercel never caches it (`X-Vercel-Cache: MISS`
  on every request). A reader polling on a schedule is therefore a stream of
  fresh requests to a Chinese site from a US datacenter IP, which is exactly the
  traffic shape Vercel's mitigation challenges: 15 sequential requests answered
  `200`, the next 40 answered `403` with `X-Vercel-Mitigated: challenge`, and the
  challenge page still answered after two minutes because it requires JavaScript
  no feed fetcher runs.

The collection itself is trivial — one JSON endpoint, thirty to fifty items —
and the app already has a place for code like this: custom sources. Collecting
Douban on the reader's own machine removes the proxy, the challenge layer, the
cached-vs-not question, and the token in the URL, and fetches from a residential
IP instead of a datacenter one.

## What Changes

- A new built-in custom source `douban` offering the paths `movie_hot`,
  `tv_hot`, and `movie_showing`, e.g. `timeline://douban/tv_hot`.
- A path MAY carry one trailing numeric segment constraining the list to a
  minimum Douban rating: `timeline://douban/movie_hot/8`, `…/8.5`. The value is
  zero to ten with at most one decimal, and it is canonicalised (`8.0` → `8`,
  `08` → `8`, `0` → no segment) so one constraint is one subscription.
- The empty-filter case stops being an error: a threshold nothing reaches yields
  an empty subscription, not a failed refresh, because there is no HTTP response
  standing between the reader and its own storage.
- Fetching grows a header-carrying variant (`fetch_bytes_with`) so a source can
  send Douban's required `Referer`. Douban answers `400 invalid_request_1284`
  without it; the user agent is irrelevant.
- The `tv_hot` list is mapped from its real field shape (`pic`, `card_subtitle`,
  `episodes_info`) rather than the movie shape the current route assumes, which
  is why the existing TV feed shows no cover art at all.
- **Migration**: the Vercel subscriptions are replaced by new custom-source
  subscriptions. Read and star marks pair on `(feed_url, guid)`, so the marks on
  the old ones are not carried over. The lists rotate, so this is accepted.

Not a breaking change to stored data or to any existing subscription: the scheme
adds a source, and the only trait change is additive (`Source::path_help` with a
default implementation).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `custom-sources`: a source MAY offer paths with a trailing numeric segment,
  which makes its path space unbounded; the "unknown path" error therefore
  states how its paths are written instead of enumerating every one. Douban's
  three lists are added as provided sources, with the collection and threshold
  behaviour and the field mapping that fixes the TV cover.

## Impact

- `src-tauri/src/fetch.rs`: `fetch_bytes_with(url, headers)`, with `fetch_bytes`
  delegating to it — one place keeps the timeout, user agent, and status-to-
  `FetchError` rule.
- `src-tauri/src/sources/douban.rs` (new): path grammar, collection, JSON
  mapping, entry construction.
- `src-tauri/src/sources/mod.rs`: trait gains `path_help` (default: the joined
  path list) and registers the new source.
- `src-tauri/src/reader.rs`: no change — custom sources already reach storage
  through `add_source`.
- `openspec/specs/custom-sources/spec.md`: the modified requirements above.
- Nothing under `my-rsshub` is touched by this change; that deployment keeps
  working for other readers.
