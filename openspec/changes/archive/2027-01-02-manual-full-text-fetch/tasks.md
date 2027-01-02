## 1. Storage and sanitization foundations

- [x] 1.1 In `src-tauri/src/db.rs`, add the nullable `entries.full_text_html`
  migration to `COLUMN_MIGRATIONS`, make `get_entry` select
  `COALESCE(full_text_html, content_html)` as the returned body, add a
  `set_entry_full_text` writer and an entry-link lookup, and extend the
  `upgrade_stored_media_urls` repair pass to cover `full_text_html`. Verify
  with `cd src-tauri && cargo test`: an entry without full text returns its
  feed body; setting full text returns the override; a refresh overwriting the
  feed body leaves the override; a sync placeholder upgraded by a later fetch
  keeps an existing override.
- [x] 1.2 In `src-tauri/src/sanitize.rs`, add a base-aware entry sanitizer
  (`entry_html_resolved`) that uses an attribute filter to resolve relative and
  protocol-relative `a[href]`, media `src`/`poster`, and `srcset` candidates
  against a base URL, keeps only `http(s)` targets, and then applies the
  existing entry policy. Verify with `cargo test` in `sanitize`: relative,
  protocol-relative, and absolute URLs resolve/upgrade correctly; `javascript:`
  and `data:` targets are dropped; `entry_html` behavior is unchanged.
- [x] 1.3 Add `encoding_rs` as a direct dependency in `src-tauri/Cargo.toml`
  (already in the tree) and a `fetch::fetch_page` helper sharing the client
  timeout, user agent, redirect, and status rules while returning the final URL,
  content type, and body bytes capped at 5 MiB. Verify with `cargo test` using
  the existing local stub-server pattern: final URL after redirect, non-2xx as a
  `FetchError` with status, and oversized body rejected.

## 2. Extraction and command

- [x] 2.1 Create `src-tauri/src/fulltext.rs` with the page decoder (BOM,
  content-type charset, meta charset in the first 1024 bytes, UTF-8 lossy) and
  the extractor over `scraper`'s mutable tree: prune non-content/hidden nodes,
  score candidate containers, serialize the chosen element's inner HTML, run
  `sanitize::entry_html_resolved` against the page base, and reject when the
  visible text falls below the minimum. Verify with unit tests: a semantic
  `<article>` page drops nav/sidebar/footer/comments/share/scripts/styles; a
  generic div-based page picks the densest prose block; a redirected page's
  relative links and media become absolute; media survives; non-HTML and
  text-less HTML fail.
- [x] 2.2 Implement `fulltext::fetch_and_store` and the
  `fetch_entry_full_text` Tauri command (read link under the lock, fetch and
  extract without holding it, store and return the effective `EntryDto`; errors
  for unknown entry, missing/non-http link, fetch/decoding/extraction failure),
  register the command in `lib.rs`, and verify with `cargo test`: success stores
  full text and returns it; a later feed refresh keeps it; a second fetch
  replaces it; failures leave the stored body and other entry fields unchanged;
  duplicate/unknown cases error cleanly. Confirm the sync export contains no
  entry body.
- [x] 2.3 Add `fetchFullText(entryId): Promise<Entry>` to `src/api.ts` using
  plain `invoke` (not `shared()`), with a comment explaining why it does not
  mark sync state. Verify with `npm run check` and a frontend test asserting the
  sync control does not become dirty after a successful fetch.

## 3. Frontend menus, notices, and state

- [x] 3.1 Create `src/components/FullTextNotice.vue` with running
  ("Fetching full text…", no auto-withdraw), success ("Full text fetched",
  auto-withdraw after `NOTICE_LINGER_MS`, fresh object re-arms the window), and
  failure (reason text, dismiss control, stays until dismissed) states; mount
  it in `NoticeStack` in `App.vue`. Verify with a new
  `src/__tests__/fullTextNotice.spec.ts` covering each state, auto-withdrawal,
  and re-arming.
- [x] 3.2 In `src/App.vue`, add the `fullTextPending` state and
  `runFullTextFetch(entryId)`: guard one fetch at a time, show the running
  notice, call `fetchFullText`, replace `selectedEntry` when the returned entry
  is the open one, then show success or the failure reason while leaving the
  body/read/star/list unchanged on failure. Extend `rowItemsFor` (star,
  full-text fetch, batch mark, edit feed, delete feed) and `paneMenuItems`
  (share actions, full-text fetch, read toggle, previous, next, back to top)
  with the item offered only for an `http(s)` link, disabled and labelled
  "Fetching full text…" while pending, and wire both menu handlers to
  `runFullTextFetch`. Verify with `app.spec.ts` / row-menu and touch-menu
  tests: item order and labels in both menus, absent without an http link,
  disabled while in flight, activation updates an open entry without
  reopening, a row-menu fetch does not open/select a different entry, success
  and failure notices, and no second request while pending.
- [x] 3.3 Update the existing frontend test fixtures and assertions that
  enumerate menu items or notice-stack contents (`fakeBackend.ts` gains
  `fetch_entry_full_text` with success/failure/gate support;
  `app.spec.ts`, `entryList.spec.ts`, `touchGestures.spec.ts`,
  `narrowLayout.spec.ts`, `keyboard.spec.ts` and any menu/notice tests
  affected). Verify each touched spec with `npx vitest run <file>`.

## 4. Integration verification

- [x] 4.1 Run `npm run check`, `npm test`, and `cd src-tauri && cargo test` and
  confirm all pass.
- [x] 4.2 Spot-check the desktop dev app over CDP with a local HTML fixture
  served from the host: fetch full text from the reading pane menu and from a
  row menu (menu content, in-flight notice/item, success notice withdrawal, open
  pane update), confirm a feed refresh and a restart keep the fetched body, and
  confirm a failing link (404 or no article content) keeps the existing body and
  shows a dismissible reason.
