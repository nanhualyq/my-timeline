## Why

Many feeds publish only a short summary or a truncated body and leave the
article itself on the linked web page, so the reading pane cannot show the full
text the reader subscribed for. The application already owns feed fetching,
sanitising, and persistent per-entry storage, but it has no way to fetch an
article's own page on demand — and doing it automatically would contradict the
manual, reader-initiated model the app follows.

## What Changes

- **A full-text fetch action for one entry.** The reader can explicitly ask to
  fetch the full text of an entry from the reading pane's action menu and from
  every entry-row menu (pointer dropdown, context menu, touch long-press sheet).
  The action is offered only when the entry has an `http(s)` link; there is no
  batch action and nothing is fetched automatically on refresh or on opening an
  entry.
- **Article extraction in the backend.** A new command fetches the entry's link,
  extracts the page's main article content — dropping navigation, sidebars,
  headers/footers, comments, sharing controls, scripts, and styles — resolves
  relative links/media to absolute URLs, and passes the fragment through the
  existing HTML sanitiser so the stored full text keeps the same media and URL
  policy as feed content.
- **Persistent, refresh-safe storage.** The extracted HTML is stored on the
  entry as its displayed body for this installation, alongside (not instead of)
  the feed's own body: later feed refreshes keep updating the feed body, while
  the fetched full text remains what the reading pane shows. A second fetch
  replaces the previous full text. Like every entry body it stays out of the
  sync document and does not mark shared state as unsynced.
- **Visible progress and outcome.** One full-text fetch runs at a time: while it
  runs the menu item is shown unavailable and a notice says the full text is
  being fetched; success reports a self-withdrawing notice and updates an open
  reading pane immediately; failure leaves the current body untouched and shows
  the reason until dismissed.
- **Menu specs updated.** The row-menu item order and the reading-pane menu item
  list in the existing specs gain the new action.

## Capabilities

### New Capabilities

- `full-text-fetch`: explicit per-entry fetching of the linked article page,
  extraction and sanitisation of its main content, persistence of the fetched
  body beside the feed's own body, and the progress/failure reporting around
  it.

### Modified Capabilities

- `entry-row-presentation`: the single row actions menu gains the full-text
  fetch item and its order/availability rule.
- `mobile-shell`: the reading pane's action menu gains the full-text fetch item
  alongside the existing entry actions.

## Impact

- Rust: new `src-tauri/src/fulltext.rs` (page fetch + extraction + URL
  resolution), a new `fetch_text`-style helper in `fetch.rs`, `db.rs` column &
  queries for the stored full text, `sanitize.rs` base-relative attribute
  resolution, and a `fetch_entry_full_text` command registered in `lib.rs`.
- Frontend: `src/api.ts` binding, `App.vue` menu items/in-flight state/notices,
  new notice component (mounted in `NoticeStack`), and `EntryList`/`ReadingPane`
  reactive updates where needed.
- Tests: Rust unit/integration tests for extraction, URL resolution, storage and
  refresh preservation; frontend tests for both menus, notices, update of the
  open pane, and failure handling.
- No new sync-document fields, no new user setting, no background fetching.
