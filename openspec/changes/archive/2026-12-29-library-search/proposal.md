## Why

A library of thousands of stored entries is only browsable by date and unread state: there is no way to find a subscription by its address or title, or an article by a word in its title or summary. The reader has to remember when something was published and scroll to it.

## What Changes

- A search control in the entry list header opens a query input; while a query is active the list shows **library-wide** matches (the current feed, folder or Starred selection is replaced by the search, and clearing the search returns to the previous selection).
- Feed matches (display title, original title, feed URL, site URL) are listed above the entry rows; choosing one selects that feed and ends the search.
- Entry matches come from the fields already stored as plain text: `title`, the translated `title_zh` (only while translation is displayed), `excerpt`, and the translated `excerpt_zh` under the same rule. The HTML body (`content_html`) and `link` are deliberately NOT searched in this change — full-body search is deferred until there is a demonstrated need.
- Query semantics: the query is split on whitespace into terms; a row matches when **every** term occurs as a case-insensitive (ASCII-folded) substring in **any** searched field. `%` and `_` in a term are literal characters.
- Matching entry rows use the existing list pipeline unchanged: same ordering (`sort_key DESC, id DESC`), same keyset pagination, progress total, row presentation, row menu, keyboard navigation, gestures, and reading pane. Like the Starred shelf, a search sits above the unread filter: it always covers read and unread entries alike and the filter toggle is not offered while it is active.
- No schema change, no migration, no backfill and no search index: every searched field already exists in `feeds` and `entries`.
- The empty list gains the search-specific emptiness: "no matches for this query", distinct from "no subscriptions" and "nothing left unread".

## Capabilities

### New Capabilities
- `library-search`: searching feeds and entries across the whole library from the entry list, with the query semantics, result presentation and clearing/returning behavior it requires.

### Modified Capabilities
- `entry-list-empty-state`: adds the search emptiness — a query with no matching rows says so, naming the query, instead of reusing the library/scope/coverage messages.

## Impact

- Rust: `src-tauri/src/db.rs` (`EntryScope`, `filter_conditions` / `list_rows` / `count_entries`, a new feed-search query) and `src-tauri/src/lib.rs` (command signatures).
- Frontend: `src/api.ts` (scope type and new search command), `src/App.vue` (search state, selection/return behavior, batch generation), `src/components/EntryList.vue` (search toggle, query input, feed-match section, empty state), `src/components/Sidebar.vue` only if feed matches are rendered outside the list (they are not, under this design).
- No dependency changes; no stored-data changes; sync document and WebDAV paths unaffected.
