## Why

A Google News subscription in this app shows no covers, because Google's RSS
carries no per-article images at all — while the Google News page the reader
sees in a browser does. Those covers, and the real publisher addresses, are in
the page's own HTML and reachable by plain HTTP, so no browser is needed; but
Google News has no parameterless address. A topic is a 100-character id, a
search is a query, and every variant carries an edition (`hl`, `gl`, `ceid`).
The custom-source contract refuses any URL that carries parameters, and a
hand-written path per topic would not cover the subscriptions a reader actually
has.

## What Changes

- A built-in source may declare and own parameters on its subscription URL. A
  source that declares none keeps today's refusal; one that declares parameters
  validates them, and the canonical URL the source writes — parameters
  included — is what is stored and synced, so two spellings of one source stay
  one subscription.
- Add the source `google.com` with the path `news`, subscribed as
  `timeline://google.com/news?url=<a Google News address copied from a browser>`.
  The source parses that address into the variant it names — a topic, a search,
  or top stories — and the edition, all three of `hl`, `gl`, `ceid` required.
- A topic is collected from Google's topic page HTML, the only route that
  carries covers and real publisher links; a search and top stories are
  collected from RSS, because Google answers its `/search` HTML with a 429
  interstitial.
- An entry's identity is Google's own article token, so the same article seen
  through the HTML page and through RSS is one row, and a topic's covers never
  create duplicates.
- Sources can offer subscription URLs that carry parameters, and the refusals
  that show the shape of a source's address show a parameter-carrying form.

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `custom-sources`: the requirement that a custom-source URL carries no
  parameters becomes "carries no parameters unless the source declares them";
  the suggestion requirement admits sources whose accepted URLs carry
  parameters; one new requirement adds the `google.com` source and its
  variants.

## Impact

- `src-tauri/src/sources/mod.rs`: `Source` gains the two methods a
  parameter-carrying source needs; `resolve` and `suggestions` use them. The
  ten existing sources inherit the current behaviour with no edit.
- `src-tauri/src/sources/google_news.rs` (new): URL parsing and
  canonicalisation, the topic-page collector, the two RSS collectors.
- `src-tauri/src/lib.rs`: register the source.
- `openspec/specs/custom-sources/spec.md`: requirements above, via this
  change's delta.
- No schema, sync-document, refresh, or frontend change: the subscription URL
  is stored, synced and shown as any other, and the add-feed candidate list is
  already derived from the registry.
