## Why

A subscription is currently only an RSS/Atom URL, so a source with no feed — or with a feed whose
identity fields are unusable — cannot be subscribed to at all. The concrete case is BBC Chinese
(`https://feeds.bbci.co.uk/zhongwen/trad/rss.xml`): its `<guid>` carries a per-fetch positional
suffix (`…/articles/c6rmgvkp322xo/trad#0` … `#8`), which the application stores as the entry's
identity. The release database holds 120 rows for 60 articles and the dev database 129 rows for 81,
and because read/star marks pair across devices on `(feed_url, guid)`, the same article read on one
device arrives unread on the other.

Collecting a source in code — and deciding there what an entry's identity is — addresses both
halves of that: a site with no feed becomes subscribable, and a feed whose publisher fields are
unstable can be normalised without inventing global heuristics that would have to guess for every
other feed.

## What Changes

- A subscription may be identified by a `timeline://<source>/<path>` URL. Such a subscription is
  created through the existing "add by URL" input and, from then on, behaves exactly like a feed:
  refreshed, scheduled, paged, marked read, starred, filed in folders, and merged across devices
  by the sync document.
- A built-in source registry (Rust, compiled in) resolves that URL to a collector that returns the
  same parsed-feed structure a feed parser returns, so entry sanitising, snippets, covers, storage,
  and identity pairing stay in one place.
- The URL is the whole identity. It carries no query string or fragment: a `timeline://` URL with
  either is rejected with a message pointing at path segments instead, and per-subscription options
  are left to a future column rather than to the identity.
- The first built-in source is BBC Chinese (`timeline://bbc/zhongwen/simp` and
  `timeline://bbc/zhongwen/trad`). It reads the publisher's own feed and derives each entry's
  identity from the canonical article URL, so repeated fetches of one article remain one row.
- Custom sources are not exported to OPML, and an OPML import ignores a `timeline://` URL that no
  built-in source claims. The WebDAV sync document, not OPML, is how a custom source reaches another
  installation.
- **Non-goal:** no migration of the existing BBC subscription. Its rows, its read marks, and its
  duplicates are removed by the reader, who subscribes again under the new URL; the change ships no
  row-merging routine and no in-place rewrite of `feeds.url`.
- **Non-goal:** no user-authored collectors (CSS selectors, JSON paths, scripts). Every source is a
  file in the repository.
- **Non-goal:** no discovery surface. The URL is typed, and the error for an unknown source names
  the sources this build knows.

## Capabilities

### New Capabilities

- `custom-sources`: subscriptions whose entries are collected by built-in code rather than read from
  a publisher feed, identified by a `timeline://` URL, and stored, refreshed, and synced like any
  other subscription.

### Modified Capabilities

- `rss-reader`: "User can add a feed by URL" also accepts a custom-source URL, and rejects a
  malformed one with an error naming the known sources.
- `opml-interchange`: export omits custom sources and reports how many it omitted; import ignores a
  custom-source URL that no built-in source claims instead of storing a subscription that can never
  be fetched.

## Impact

- `src-tauri/src/sources/` (new): the source registry, the canonical-URL rules, and the BBC
  collector.
- `src-tauri/src/reader.rs`: `add_feed` dispatches a `timeline://` URL to a source instead of the
  feed fetch, and rejects an unknown source with the known list.
- `src-tauri/src/fetch.rs`: `fetch_and_store` dispatches on the URL scheme; the raw-HTML-to-entry
  derivation currently inside `parse_feed` becomes a shared helper the collectors reuse.
- `src-tauri/src/opml.rs`: export skips custom sources and counts them; import ignores unclaimed
  `timeline://` URLs.
- `src/api.ts`, `src/components/SettingsDialog.vue`: the export summary names the omitted count.
- No database schema change, no sync document version change (a custom source is an ordinary
  `feeds.url`), no new dependency (`scraper`, `serde_json`, and `reqwest` are already used).
