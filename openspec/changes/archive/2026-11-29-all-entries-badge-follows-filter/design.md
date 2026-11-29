## Context

See `proposal.md` for motivation and `specs/rss-reader/spec.md` for the required
behavior.

Current state that shapes the approach:

- `src/App.vue` owns the list filter in a `view` ref (`"unread"` by default,
  `"all"` optional). `activeView()` returns `"all"` whenever the Starred view is
  selected, because the starred list has no unread filter. `view` itself keeps
  its value across a Starred visit so "All entries" returns to the filter it had
  (spec: `entry-starring`, "Returning to All entries keeps its filter").
- `counts` holds `EntryCounts` (`all_entries`, `starred_entries`,
  `unread_entries`), refreshed by `refreshCounts()` from `reload()` — so on every
  selection, filter change, read toggle, star toggle, refresh, and batch mark.
  `entry_counts` returns all three figures from a single SQL statement.
- The sidebar receives the figures as `allCount` (the badge), `starredCount`,
  and `unreadCount` (the "All entries" row menu's presence and its "mark all as
  read" label — not a badge). The badge is rendered by `v-if="allCount > 0"`,
  so a zero figure already means "no badge".
- `counts.unread_entries` is `COUNT(*) WHERE is_read = 0` and the list's total
  for the unread filter at library scope is `count_entries("unread", {kind:
  "all"})`, whose SQL is `COUNT(*) WHERE is_read = 0` as well (`filter_conditions`
  adds no condition for the library scope). The two figures are the same query,
  so a filter-aware badge cannot disagree with the header's progress line.
- Feed and folder rows carry only `unread_count` from the backend
  (`db::list_feeds`, `db::list_folders`); the Starred badge counts every starred
  entry and the Starred list ignores the filter, so it already matches its list.

Constraints: no schema, IPC, or persisted-state change is warranted for a single
badge, and the sidebar must keep working on the one-pane layout where it is an
overlay drawer.

## Goals / Non-Goals

**Goals:**

- The badge on "All entries" always names the count the list would show, at the
  library scope, under the filter the row will open with.
- One place decides what the badge means, so a later filter (a "read" view, a
  date range) inherits the rule instead of adding a second one.
- No extra IPC round trip when the reader switches filters.

**Non-Goals:**

- Making feed and folder badges filter-aware (they keep showing unread counts;
  the backend does not carry their totals).
- Changing the Starred badge, the header progress line, or the list's own total.
- Changing what the "Mark all as read" menu item says or covers.

## Decisions

### Decision: derive the badge in `App.vue` and pass it down as one number

`App.vue` already owns both inputs (`view` and `counts`), so the rule lives
there: the badge prop is `view === "unread" ? counts.unread_entries :
counts.all_entries`. `Sidebar.vue` stays a renderer whose prop means "the count
this row shows".

Alternative considered: pass `view` (or an `unread` boolean) into the sidebar and
let it pick between `allCount` and `unreadCount`. Rejected because the sidebar
would then interpret the filter, and every other consumer of the rule (the
progress line, a future header badge) would have to repeat it.

The prop is renamed from `allCount` to `allBadgeCount`: the old name read as
"the library's total", which is exactly the meaning being removed, and a
comfortable-but-wrong assumption is what caused the issue.

### Decision: use `view`, not `activeView()`

While the Starred view is selected, `activeView()` reports `"all"` — that is the
Starred list's own (unfiltered) view, not the filter the "All entries" row will
resume. Using it would flip the badge to the stored total the moment the reader
selects Starred, then flip back on return, contradicting the retained-filter
behavior the specs already require. `view` answers "what will this row show when
it is selected", which is what the badge is for.

### Decision: reuse `counts.unread_entries` rather than counting again

The figure is already fetched beside `all_entries`, and the two come from one
statement, so they cannot disagree with each other. Calling `count_entries`
again would add an IPC round trip on every filter change and introduce a window
where the badge and the header disagree; the sidebar's unread figure stays live
through the same `refreshCounts()` calls the badge already depends on.

Consequence: switching filters needs no reload for the badge — the value
recomputes from state in the same tick, and the `reload()` that `startOver()`
anyway performs re-fetches both numbers to confirm them.

### Decision: keep the hide-at-zero rule as it is

`v-if` on a positive count is the existing rule and now reads as "no badge when
nothing matches the filter". A fully read library therefore shows no badge on
the unread filter — intentional: the row's job is to say how much is waiting,
and `0` is better said with an absent badge than with a `0`. The all-entries
filter still shows the stored total, so the library's size stays discoverable.

### Decision: leave feed, folder, and Starred badges alone

A feed's and a folder's badge counting unread entries is a different claim ("what
is new here"), the specs name them as unread badges, and the backend does not
return their totals. The Starred row needs no change either: the Starred list
ignores the filter, so the count of every starred entry is already the count its
list shows.

## Risks / Trade-offs

- [A reader expecting the row to report library size loses that figure on the
  unread filter] → The all-entries filter still shows it, and the row now agrees
  with the list it belongs to. This is the reported problem, so the trade is
  intended.
- [The badge and the header total drift if either side changes its scope later]
  → Both figures come from the unread/scope SQL that `filter_conditions` builds
  for the same view and scope, and the sidebar test asserts the badge against
  the list total in the same fake-backend state, so a divergence fails a test.
- [Renaming the prop misses a caller] → `vue-tsc` (`npm run check`) fails on the
  stale prop name; the change is mechanical.

## Verification notes

Checked on the real app over CDP (`WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222
npm run dev`, dev data directory) against a library of 1,597 stored entries,
1,441 unread: the "All entries" badge read `1441` beside the list's
`50 / 1441 entries viewed` under the unread filter, and `1597` beside
`50 / 1597 entries viewed` under the all-entries filter. Selecting Starred (list
total 3) left the badge at `1441`, and returning to "All entries" restored the
unread tab with the badge unchanged — the retained-filter decision above, seen
in the running app rather than only in jsdom.

The zero-badge state was verified only in the jsdom suites, not on a real
installation: emptying a 1,600-entry library is destructive, and its read marks
propagate through WebDAV sync. A throwaway library would need the debug build's
data directory overridden, and overriding `APPDATA`/`LOCALAPPDATA` for the
process does not do it — the debug app still opened the real
`$APPDATA\com.mytimeline.app-dev\reader.db`, because it resolves that path
through the OS known-folder API rather than those environment variables.
`WEBVIEW2_USER_DATA_FOLDER` moves only the WebView2 profile, not the database.
Isolating the library therefore needs an explicit data-directory override in the
binary, which is out of scope here.
