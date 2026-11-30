## 1. Shared ingest seam

- [x] 1.1 Lift the raw-HTML-to-entry derivation out of `parse_feed` in `src-tauri/src/fetch.rs` into a helper both ingestion paths call (sanitising, summary-preferred snippet, cover), leaving `parse_feed`'s output identical; verify `cd src-tauri && cargo test fetch::` passes with the existing fixture tests unchanged
- [x] 1.2 Give collectors a way to build an entry from raw parts (title, link, published time, raw HTML, source-chosen identity) through that helper, falling back to a placeholder title when the site offers none; verify a unit test covers an entry with no title, no published time, and a cover found in the body HTML

## 2. Source registry and URL grammar

- [x] 2.1 Add `src-tauri/src/sources/mod.rs` with a `Source` description (name, offered paths, canonicalisation, collection), a static registry, and a resolver; verify unit tests for: a claimed URL resolves, a `?query` is rejected with the parameters message, a `#fragment` is rejected, and two spellings of one source canonicalise to the same string
- [x] 2.2 Dispatch a `timeline://` URL in `reader::add_feed` before any feed fetch, so a claimed URL becomes a subscription whose first collection is stored; verify reader tests for a new subscription, for an already-subscribed source being refreshed instead of duplicated under a second spelling, and for an unknown source being refused with the error naming the sources this build provides
- [x] 2.3 Dispatch on the scheme in `fetch::fetch_and_store` so a collection takes the same path as a fetch: outcome recorded on the feed row, new-entry count returned, failures surfaced as `FetchError`; verify tests that a successful collection stores entries and reports the count, and that a failing collection writes `feeds.last_error` and returns the failure instead of a command error
- [x] 2.4 Make an unknown source a permanent, distinct failure: a subscription naming a source this build does not provide fails its refresh with a message saying the source is unknown (naming what this build provides), keeps the subscription, and does not affect the other subscriptions in the run; verify a test asserting the message for a synced `timeline://unknown/…` row and a per-feed refresh that still succeeds for a feed beside it

## 3. BBC Chinese source

- [x] 3.1 Add `src-tauri/src/sources/bbc.rs` for `timeline://bbc/zhongwen/simp` and `timeline://bbc/zhongwen/trad`: fetch the publisher's own feed for the path's variant, run it through `parse_feed`, and replace each entry's identity with the article's own address (guid without its fragment, else the link's origin and path); verify fixture tests built from the rows measured in this repository's databases — suffixes `#0`/`#2`/`#3` of one article collapse to one entry, tracking parameters on the link do not change the identity, and one collection carrying an article twice stores it once
- [x] 3.2 Verify identity stability across collections: re-collect a fixture whose positional markers have shifted for the same articles and assert zero added entries and unchanged read/star state
- [x] 3.3 Verify against the live feed through the application's own fetcher on a machine with network access: add `timeline://bbc/zhongwen/trad`, refresh twice, and assert from the database that entry rows equal distinct article addresses and that the second refresh added nothing (`AGENTS.md`: drive the real app over CDP and read SQLite; a screenshot proves nothing here)

## 4. OPML interchange

- [x] 4.1 Make `opml::export_opml` skip custom-source subscriptions, count them, and apply the filter before the empty-folder check so a folder holding only custom sources writes no outline; verify opml tests for "two feeds plus one custom source exports two feeds and reports one omitted" and "a folder holding only a custom source writes no outline"
- [x] 4.2 Make `opml::import_opml` create a subscription for a `timeline://` URL this build claims and count an unclaimed one as skipped without creating a row; verify tests for the claimed case and for a mixed file where the ordinary feeds are still imported
- [x] 4.3 Carry the omitted count to the UI: extend the export outcome in `src/api.ts` and name it in the export notice in `src/components/SettingsDialog.vue`; verify `npm test` covers the notice text and `npm run check` is clean

## 5. Record and verify

- [x] 5.1 Write into `design.md` whatever the implementation learned that changes it — including how `url` treats a non-special scheme's host (case, percent-encoding) and what that means for canonicalisation, and any collector behaviour that differs from this design; verify the note is in the change's `design.md`, not only in a code comment
- [x] 5.2 Run the full local verification and on the real application drive the reader's path end to end: add the BBC source, refresh, remove the old BBC subscription, and confirm the sidebar, entry list, and unread counts agree; verify with `cargo test`, `npm test`, `npm run check`, and a CDP session against the debug desktop build
