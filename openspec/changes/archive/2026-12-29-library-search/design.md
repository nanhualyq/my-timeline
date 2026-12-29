## Context

See `proposal.md` for the motivation and `specs/library-search/spec.md` plus `specs/entry-list-empty-state/spec.md` for the behavior contract.

What the current code looks like and what constrains the approach:

- **One list pipeline, parameterised by scope and view.** `db::list_entries`, `db::list_window_from` and `db::count_entries` share `filter_conditions(view, scope)` (`src-tauri/src/db.rs`) and sort by `sort_key DESC, id DESC` with a keyset cursor. `EntryScope` is `{all, feed, folder, starred}` today. On the frontend `src/App.vue` holds `selection`, `view`, `entries`, `total`, `hasMore`, `after`, a `generation` guard for in-flight batches, and `startOver()`/`fetchWindow()`/`fetchWindowAnchored()`; `ScopeOf`/`activeView` translate `Selection` into what the commands take. Everything else — progress line, end-of-list sentinel, cursor and keyboard navigation, row menu, touch gestures, reading pane, batch mark, refresh scopes — is attached to that pipeline rather than to a scope.
- **The Starred view is the existing precedent for a list that is above the filter and returns somewhere.** It ignores `view`, never writes itself into `previousSelection`, and the Header hides the unread toggle (`unreadFilterAvailable`) while it is shown. `Sidebar.vue` compares `selection.kind`/`id` for its active row, so a selection kind it does not know highlights nothing.
- **The searched text is already stored, in plain text.** `feeds` has `url`, `title`, `site_url`, `custom_title` (display title is `COALESCE(custom_title, title)`, the expression `list_feeds` already orders by); `entries` has `title`, `title_zh`, and `excerpt`/`excerpt_zh` — the excerpt is `rowdetail::plain_text` of the body truncated to 200 characters, stored at ingest. The HTML body (`content_html`) stays out of scope. Translation display is gated by `translation_enabled(conn)` inside `list_rows`.
- **Scale and measured scan cost.** On the reference machine the library holds 41 feeds and ~5,400 entries with 4.4 MB of `content_html` in total (0.7 MB across the four searched columns). Measured on a copy of that database with the search predicate (`LIKE` over `title`/`excerpt`/`title_zh`/`excerpt_zh`, `COUNT(*)` and a 51-row page): ~25 ms per statement, so ~50 ms per keystroke-triggered search (count + page). The cost is the row scan, not the match: `instr(title,'the')`, `title GLOB '*the*'` and the same `LIKE` all measure ~18 ms, and a plain `WHERE length(content_html) >= 0` measures ~27 ms — every row read drags its inline `content_html` pages along. `libsqlite3-sys` is built with `SQLITE_ENABLE_FTS5`, so a full-text index is available if it is ever needed; it is not taken now (see Decisions).
- **The list column is a flex column whose narrow-layout header is the bottom bar** (`order: 3` inside `.entry-list`, `.list-body` flex:1). The header at 320px is already noted in the code as full; a search row has to be its own row, not another header control, and has to stay at the top on the narrow layout where the header moves to the bottom.
- **The empty state is a computed branch in `EntryList.vue`** (`emptyGlyph`/`emptyTitle`/`emptyHint`/`emptyAction`) with the comment that a message and its action must never disagree.

## Goals / Non-Goals

**Goals:**

- Add search by extending the existing list pipeline, without new paging, count, reload, or row-rendering paths.
- Keep the change free of schema, migration, backfill, and stored-data changes.
- Make the query logic live in one place (`db.rs`), testable at the SQLite level, and shared by the entry query and the feed query.

**Non-Goals:**

- Searching `content_html` or `link` (deliberately deferred; see proposal).
- Relevance ranking (bm25), match highlighting, search history, or persisted queries.
- A global keyboard shortcut to focus the query field (noted as an open question, not required by the specs).
- FTS5 indexes or a plain-text body column.
- Sending or receiving search state through sync/WebDAV.

## Decisions

### Search is a new `EntryScope` variant, not new list commands

`EntryScope` gains `Search { query: String }` (`{kind:"search", query}` on the wire) and `filter_conditions` adds the search predicates for it. `list_entries`, `list_window_from`, and `count_entries` keep their names and signatures; the frontend keeps using `listEntries`/`listWindowFrom`/`countEntries`.

- **Why:** paging, reload-after-refresh (`fetchWindowAnchored`), progress totals, and the `generation` guard all already take a scope. A separate `search_entries` command family would fork all of that in both languages.
- **Alternative considered:** a standalone search command returning the first N matches. Rejected because it cannot page, and the specs make the results an ordinary list.
- **Knock-on:** `EntryScope` currently derives `Copy`. A `String` payload removes `Copy`, so it derives `Clone` and the few by-value uses (`filter_conditions`, `count_entries`, the command wrappers) take a reference.

### Matching is escaped `LIKE` over lowercased columns, one OR-group per term

Each term from the whitespace-split query becomes `(field1 LIKE ? ESCAPE '\' OR field2 LIKE ? ESCAPE '\' OR ...)`, with every field's pattern `%term%` after escaping `\`, `%`, `_`; terms are ANDed. SQLite's `LIKE` is case-insensitive for ASCII and leaves other code points alone, which is exactly the specified semantics, and its wildcard matching handles UTF-8 CJK substrings without any tokenizer.

- **Why:** zero schema cost, one code path for English and Chinese, and ~50 ms per query at the measured scale, below a frame's worth of friction once the 150 ms debounce has settled. The query is read-only and commutes with the retention cleanup.
- **No index is created, and a B-tree index would not help.** `%term%` has a leading wildcard, so SQLite cannot use an index on the searched columns for it; only a prefix pattern (`term%`) could, and that would change the substring semantics the specs promise. The three measured alternatives on the same database:

  | Approach | Per query | Cost to build / keep | Semantic price |
  | --- | --- | --- | --- |
  | `LIKE` on `entries` (chosen) | ~25 ms per statement (~50 ms with count) | none | none |
  | B-tree index on `entries` columns | no change | — | index unusable for `%term%` |
  | Narrow projection table (`id, title, excerpt, title_zh, excerpt_zh`) | ~2.7 ms | 36 ms one-off backfill; must be maintained on ingest and retention delete | none |
  | FTS5 `trigram` over the projection | ~0.1-0.3 ms | 350 ms rebuild; database grew 13.9 MB -> 22 MB | queries shorter than 3 characters return **0 hits silently** |

  The trigram result is the decisive one: `MATCH '"美国"'` returned 0 rows without an error while the same term matched 486 rows through `LIKE`, and two-character words are exactly what Chinese queries mostly are. Using it would mean a `LIKE` fallback for anything under three characters plus an external-content table and its sync triggers — a set of stateful moving parts bought to turn 50 ms into 1 ms.
- **Alternative considered:** FTS5 `unicode61` — treats a whole CJK run as one token, so a two-character Chinese word never matches. FTS5 `trigram` — see the table above. Rejected for a 5k-entry library; the `EntryScope` shape leaves room to swap the predicate later without touching the frontend or the specs.
- **Translated fields:** the `title_zh`/`excerpt_zh` clauses are added only when `translation_enabled(conn)` is true — the same rule `list_rows` already applies when deciding what to display, evaluated once per query.

### Feeds are matched by a separate small command

`db::search_feeds(conn, query)` returns `Vec<FeedDto>` — same row shape and display-title expression `list_feeds` uses, filtered by the same term rule over `COALESCE(custom_title, title)`, `title`, `url`, `site_url`, ordered by display title. Exposed as the `search_feeds` command and `searchFeeds(query)` in `api.ts`.

- **Why:** entry and feed hits have different shapes (feeds have unread counts and no cursor) and feed hits do not paginate — the library has tens of feeds. Bending them into one response would couple the two.
- **Term splitting and escaping** live in one shared helper in `db.rs` used by both queries, so the two cannot drift.

### A search ignores the unread filter, in both layers

`filter_conditions` does not add `is_read = 0` for the `Search` scope even when the caller passes `view: "unread"`; on the frontend `activeView()` returns `"all"` for a search selection and `EntryList` gets `unreadFilterAvailable = false`.

- **Why:** the app's default view is *unread*, so without this a search would silently skip every article the reader had already read — the one kind they are most likely to look for. This is the Starred shelf's rule ("never combines with the filter"), applied for the same reason.
- **Alternative considered:** searching only the unread view and letting the toggle switch. Rejected: the default would hide hits, and the results the reader expects are "everything I ever stored".

### Frontend: a `search` selection plus a query ref

`Selection` gains `{kind: "search"}`; the query text lives in a `searchQuery` ref in `App.vue`.

- Entering search from the header control (or its toggle) sets `selection` to `{kind:"search"}` without writing `previousSelection`; whitespace-only text keeps the plain "not searching" list showing (spec) — the selection enters `search` only once a term exists, and reverting the text to empty ends it.
- Typing bumps `startOver()` (bumps `generation`) so in-flight batches from an older query are discarded exactly like a scope change. Requests are debounced by ~150 ms; an empty/whitespace query issues none.
- Ending the search (clear control, clearing the text, the search toggle, or any `select()` from the sidebar) restores the selection captured when the search began — in a `searchReturn` slot of its own rather than `previousSelection`. Learned while implementing: `previousSelection` deliberately never holds Starred, so returning through it would lose a search started from the Starred view; `searchReturn` may hold any selection, and both paths share the vanished-feed/folder check (`validSelection()`). `view` was never modified, so the previous unread filter resumes on its own.
- Feed hits live in a `feedMatches` ref filled from `searchFeeds` and cleared when the search ends; `EntryList` renders them as buttons above the rows and emits `selectFeed(id)`, which App turns into ending the search plus `select({kind:"feed", id})`.
- Every `switch (sel.kind)` / `selection.kind === ...` site in `App.vue` — `scopeOf`, `selectionUnread` (returns `null`, like Starred), `batchActionsAvailable` (false: a search is not a triage queue), `targetsFor` for refresh, `showEntryFeedLabel` (true), `setView` (ignored, like Starred), `tab`/keymap guards — gets an explicit arm; the compiler will point at the exhaustive switches.
- A search refreshes like the library list, not like nothing: `targetsFor` gives the `search` arm every feed, so the touch pull-to-refresh and any scope-driven refresh during a search fetch the whole library. (The first draft left it empty; the pull gesture going dead during a search read as a bug, and the search's scope *is* the library.)

### Search row is its own row in the list column

`EntryList.vue` gains a `search` prop block (`query`, `active`, `feedMatches`) and emits (`toggleSearch`, `searchQuery`, `clearSearch`, `selectFeed`). The control is a button in the existing header (sized and placed like its icon-only neighbours); the query field renders in its own row after the header in DOM order. On the narrow layout the header is the bottom bar, so that row is given `order: 0` (with `.pull-hint`/`.entries` after it) and sits at the top of the screen, where a text field is not fighting the on-screen keyboard.

- **Why:** the header cannot take an input at 320px, and on Android a text field directly above the keyboard's bottom bar would be covered by it.
- **Alternative considered:** an overlay/modal search. Rejected because the reading pane, row menu, gestures, and paging all belong to the list; a modal would have to reimplement them.

### Empty search message is a branch ahead of the existing ones

`EntryList` gains an `activeQuery: string` prop, empty unless a search is active. When it is non-empty and `entries.length === 0`, `emptyTitle`/`emptyHint` name the query, the glyph is a magnifier and the action is `null` — evaluated ahead of `starredActive`/`caughtUp`, but *after* the empty-library branch (`!hasFeeds`), per the modified empty-state spec: a library holding no subscriptions keeps its own message. A feed-hit section with no entry hits shows both the subscriptions and the no-match message.

## Risks / Trade-offs

- **[Full scan grows with the library]** → Measured at 5,400 entries: ~25 ms per statement, ~50 ms per query including the count, against a 150 ms debounce. The scan is linear in stored rows (and their inline `content_html`), so a library an order of magnitude larger lands around 0.5 s per query. When that day comes the upgrade order is by cost: first the **narrow projection table** (~10x faster for a table the ingest and retention paths must keep in step; no semantic change), then **FTS5 trigram with a `LIKE` fallback under three characters** (sub-millisecond, but the index plus its sync state). Both swap in behind the same `EntryScope::Search` predicate and command names, so no frontend or spec change is needed.
- **[User-typed `%`/`_`/`\`]** → every pattern is escaped and `ESCAPE '\'` is spelled out; a dedicated test asserts that a lone `%` matches only rows containing `%`.
- **[Query changes while a batch is in flight]** → `startOver()` bumps `generation`, and both `fetchWindow` and the load-more path already discard responses from an older generation; changing the debounce timing or the query must keep going through `startOver()`.
- **[Feed hits serve while entry hits or the sidebar refresh]** → `feedMatches` is only read while a search is active and is cleared on end; a stale response from an older query is dropped by the same query-string check as the entry batches.
- **[The narrow search row and the pull-to-refresh gesture overlap]** → the query row sits above `.list-body`, outside the pull area, so a drag inside the query field never arms a refresh.
- **[Refreshing during a search fetches the whole library]** → the search's scope is the library, so `targetsFor` covers every feed; the specs do not require more, and the header's refresh-all action and the touch pull gesture both work while a search is active.

## Migration Plan

None: no schema, column, index, or stored-data change. `EntryScope::Search` is a deserialization-time addition; older databases open unchanged. Rollback is the revert of the code change; no cleanup of user data is required.

## Open Questions

- A keyboard shortcut to focus the query field (the app's keymap has `g`-prefixed `go-*` actions; `/` or `Ctrl/Cmd+F` would be the candidates). Deferred: not required by the specs and can be added later without touching the query layer.
- Highlighting the matched term inside rows. Row rendering change only; deferred.
