## Context

See `proposal.md` — Why, and the delta specs for required behavior. Current
state that shapes the approach:

- `entries` stores one body per row (`content_html`) plus the feed-derived
  `excerpt`, `image_url`, and author fields. `db::get_entry` returns
  `content_html` to the reading pane; `EntryListItem` carries no body. Feed
  bodies are never part of the sync document — only read/star marks and
  subscription settings are shared — and `db::upsert_entry` overwrites
  `content_html` on every refresh (placeholder entries are upgraded the same
  way).
- `fetch.rs` owns the shared HTTP client policy: 20-second timeout, the
  `my-timeline-rss/0.1` user agent, redirect following, and non-2xx answers
  turned into a `FetchError` carrying status plus body detail.
- `sanitize::entry_html` (ammonia 4) is the single ingestion HTML policy:
  media tags (`video`/`audio`/`source`/`track`/`picture`) plus `srcset` are
  allowed, and `http` resource URLs are upgraded to `https` where TLS can be
  assumed. `rowdetail::resolve_url` already resolves relative references to
  absolute `http(s)` URLs with that same upgrade, and rejects other schemes.
- `scraper` 0.20 is already a dependency; its `Html.tree` is an
  `ego_tree::Tree` whose nodes can be detached, so non-content markup can be
  pruned before serialization without adding an HTML-extraction crate.
- The reading pane renders `entry.content_html` with `v-html`; its media
  preparation and lead-cover logic react to `content_html` changing, but it
  scroll-resets only when the entry id changes.
- Both action menus are assembled in `App.vue`: `rowItemsFor` for the row menu
  (pointer dropdown, context menu, touch sheet) and `paneMenuItems` for the
  reading pane; `MenuItem` carries `key`, `label`, `danger`, `disabled`.
  `NoticeStack` hosts transient reports and defines the 4-second
  `NOTICE_LINGER_MS`; `TranslationNotice` is the pattern for a failure that
  waits for dismissal. `api.ts`'s `shared()` wrapper marks shared state dirty
  and must not wrap device-local work.

## Goals / Non-Goals

**Goals:**

- Fetch and extract an article page on explicit request only, store it as a
  separate per-entry override, and keep feed refreshes updating the feed body
  without touching the override.
- Reuse the existing HTTP, URL-resolution, sanitization, menu, and notice
  mechanisms rather than introducing parallel ones.
- Keep the reading pane and both menus responsive to one in-flight fetch, with
  a clear success withdrawal and a dismissible failure reason.

**Non-Goals:**

- Batch fetch, automatic fetching, reader-mode settings, or prefetching.
- Executing page JavaScript, handling paywalls/logins, or archiving images.
- Changing list excerpts, covers, translation, search fields, refresh logs, or
  the sync document.
- Supporting extraction from entries without an `http(s)` link.

## Decisions

### 1. Store the fetched body in its own column, not in `content_html`

Add a nullable `entries.full_text_html TEXT` column in `COLUMN_MIGRATIONS`
(additive, no backfill: NULL means no fetched full text). `db::get_entry`
selects `COALESCE(full_text_html, content_html)` as the returned
`content_html`, so `EntryDto`, the reading pane, sharing, and translation stay
on their existing shape. A new `db::set_entry_full_text(conn, entry_id, html)`
writes only that column, and a lookup for the entry's link lets the command
fetch without holding the connection lock.

`upsert_entry` is left untouched: refreshes and sync placeholder upgrades keep
writing the feed's `content_html`, and `full_text_html` survives them
automatically. A second fetch overwrites `full_text_html`.

*Alternative considered:* overwriting `content_html` and flagging the row so
`upsert_entry` skips the body update. Rejected: it couples refresh SQL to an
override state, loses the feed's own body, and complicates placeholder
upgrade and migration; a second column makes "feed body updates" and "fetched
override displays" independent.

Sync needs no schema change: entry bodies are already excluded from the sync
document, and the new column is device-local. The API binding must call plain
`invoke`, not `api.ts::shared()`, so the sync control does not claim an
unsynced change. The one-time `upgrade_stored_media_urls` repair pass is
extended to cover `full_text_html` as well as `content_html`, so stored full
text follows any future sanitizer policy upgrade.

### 2. Add a page-fetch helper in `fetch.rs` with a size cap and charset decoding

`fetch::fetch_page(url)` reuses the same client rules as `fetch_bytes` (timeout,
user agent, redirects, status handling) but returns the final URL, the
response's `Content-Type`, and the body bytes, capped at 5 MiB while streaming
so an unexpectedly huge response cannot exhaust memory. `fulltext.rs` rejects
non-HTML content types (`text/html`, `application/xhtml+xml`, or a missing
type), then decodes the bytes in priority order: BOM, `Content-Type` charset,
`<meta charset>` / `http-equiv` charset in the first 1024 bytes, UTF-8 lossy.
Decoding uses `encoding_rs`, already in the dependency tree through reqwest;
declare it directly in `Cargo.toml`.

*Alternative considered:* `String::from_utf8_lossy` only, as feed discovery
does. Rejected: Chinese/Japanese sites still serve GBK/Big5/Shift_JIS with a
meta-charset declaration, and mojibake would make every extracted Chinese
article useless.

### 3. Extraction stays in-house on top of `scraper`, with shared sanitization

New `src-tauri/src/fulltext.rs`:

1. Parse the page document with `scraper::Html::parse_document`.
2. Determine the base URL: the document's `<base href>` resolved against the
   final response URL, otherwise the final URL.
3. Prune non-content nodes from the tree before scoring: scripts, styles,
   `noscript`, `template`, `svg`, `canvas`, `iframe`, forms and controls,
   `nav`, `header`, `footer`, `aside`, and elements marked hidden
   (`hidden`, `aria-hidden="true"`, inline `display:none`/`visibility:hidden`)
   or whose class/id carries clearly non-content tokens (comment, share,
   social, related, sidebar, menu, nav, advert/ad-, promo, subscribe,
   newsletter, cookie, banner, widget, breadcrumb).
4. Score candidate containers (`article`, `main`, `section`, `div`, `td`) from
   their paragraph text — length, sentence punctuation, and link density —
   with a preference for `article`/`main` and positive class/id tokens
   (article, content, entry, post, story, main, body, text). Pick the highest
   scorer; fall back to `article`/`main` with text, then `body`.
5. Serialize the chosen element's inner HTML.
6. Resolve and sanitize in one pass through an extension of `sanitize.rs`
   (`entry_html_resolved(raw, base)`): an ammonia attribute filter resolves
   relative/protocol-relative `a[href]`, media `src`/`poster`, and every
   `srcset` candidate against the base via `rowdetail::resolve_url`, keeps only
   `http(s)` targets, and then applies the existing entry policy (tags,
   `srcset`, `http`→`https` upgrade, dropping executable/hidden content).
   A `srcset` candidate starting with `data:` is rejoined with the chunk after
   its comma before being rejected: the data URL's own comma must not split it
   into a fake relative candidate.
7. Reject the result when `rowdetail::plain_text` of the sanitized fragment has
   fewer than 20 non-whitespace characters — this catches JS shells and error
   pages while keeping short news briefs — reporting that no article content
   was found.

*Alternative considered:* a readability crate. Rejected: adds a dependency and
build/download cost for behavior we can test with the existing `scraper` tree;
the heuristic is intentionally modest and a wrong pick is bounded by the
failure/retry path and the original-page link.

### 4. One command, lock-free across the network wait

`#[tauri::command] async fn fetch_entry_full_text(app, entry_id) ->
Result<db::EntryDto, String>` delegates to `fulltext::fetch_and_store`:

- Lock the connection to read the entry's link (unknown entry, missing link, or
  non-`http(s)` link is an error), then drop the guard.
- `fetch_page`, decode, extract, sanitize.
- Lock again, `set_entry_full_text`, then `db::get_entry` to return the
  effective entry (with the translation display rule applied). The returned
  DTO lets the frontend replace `selectedEntry` without a second IPC call.

`api.ts` exposes `fetchFullText(entryId): Promise<Entry>` via plain `invoke`.
No refresh-log entry is written.

### 5. Frontend: one in-flight fetch, shared menu item, notice component

- `App.vue` holds `fullTextPending` (boolean, one fetch at a time) and
  `fullTextNotice` (a fresh `{ kind, message }` object per state change, so a
  repeated notice re-arms its timer). It mounts a new `FullTextNotice.vue`
  inside `NoticeStack`: `running` shows "Fetching full text…" with no
  auto-withdraw, `success` shows "Full text fetched" and withdraws after
  `NOTICE_LINGER_MS`, `failure` shows the backend's reason and waits for the
  reader to dismiss it.
- `runFullTextFetch(entryId)` guards on `fullTextPending`, sets the running
  notice, awaits `fetchFullText`, replaces `selectedEntry` when the returned
  entry is the open one, and sets the success or failure notice. The pane's
  existing `content_html` watcher prepares media; scroll position is left
  alone. Failure changes nothing else on the entry or list.
- Both menus get the item when `entry.link` is an `http(s)` URL:
  - Row menu order: star, `fetch-full-text`, batch mark, edit feed, delete feed.
  - Pane menu order: share actions (where supported), `fetch-full-text`, read
    toggle, previous, next, back to top.
  While `fullTextPending`, the item is present but `disabled` and labelled
  "Fetching full text…"; choosing it does nothing. The same label/disabled
  state is computed for both menus so they cannot drift, mirroring how
  `rowItemsFor` and `paneMenuItems` already share `MenuItem`.
- No reading-pane prop or list-row change is needed: the list renders no body,
  and the reading pane reacts to the replaced `selectedEntry`.

## Risks / Trade-offs

- **Heuristic extraction picks the wrong container or misses JS-rendered
  articles** → the command fails with a clear reason or stores a suboptimal
  body; the reader can refetch after site changes and still has the original
  page link. Unit tests cover semantic, generic, chrome-heavy, and
  no-content pages.
- **A "successful" extraction can be shorter than the feed's own body** (e.g.
  a teaser page) → accepted: the action is an explicit reader choice, and the
  separate column means a later refresh still has the feed body available; a
  second fetch replaces the override.
- **Page size / memory** → 5 MiB streaming cap plus the shared 20-second
  timeout bounds one request.
- **One fetch at a time** → a reader cannot fetch a second entry while the
  first runs; this is acceptable for a manual action and keeps the notice and
  menu state single-valued.
- **Device-local storage** → another installation does not receive the fetched
  full text, consistent with entry bodies never entering the sync document.
- **Charset mis-detection on exotic pages** → priority order covers BOM,
  header, and meta declarations before lossy UTF-8; worst case is imperfect
  text, not a crash.
- **Security** → extracted page markup goes through the same ammonia policy;
  the resolver accepts only `http(s)` URLs, so `javascript:`/`data:` targets
  cannot enter stored bodies.

## Migration Plan

Additive migration only: the nullable `full_text_html` column is created by the
existing `COLUMN_MIGRATIONS` list on the next open; rows without it behave
exactly as before (`COALESCE` returns the feed body). No backfill, no data
conversion. Rollback is a code revert plus an unused nullable column. Verify
with `cd src-tauri && cargo test`, `npm test`, `npm run check`, and a CDP
spot-check against a local HTML fixture served from the host (fetch from both
menus, refresh the feed and confirm the full text stays, restart the app and
reopen the entry).
