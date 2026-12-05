## Context

Two row actions in `src/App.vue` end with a full list reload even though the backend write has already landed and the client already knows which rows changed:

- `applyBatchRead(ids)` calls `startOver()` whenever `activeView() === "unread"`. Both batch paths reach it: `markRenderedRead` (the header/keyboard action) and `markAboveRead` (the row menu action).
- `toggleStar(entry)` calls `await reload()` whenever `selection.kind === "starred"`.

`startOver()` empties `entries` and refetches the newest batch; `reload()` refetches the whole loaded window (`fetchWindow(max(entries.length, PAGE_SIZE))`) plus the selected entry. Both discard scroll position or visibly replace rows.

`total` (the footer's "… entries viewed" denominator) is only ever assigned inside `fetchWindow` via `countEntries`. Any path that stops refetching must keep it correct locally. `refreshCounts()` (sidebar badges) is a separate call and already runs on both paths.

The list-level batch action (`markRenderedRead` / keyboard `A`) keeps its reload: it marks every unread row it reaches, so in an unread view those rows all leave the filter and the page must be refilled. See proposal.md for motivation; specs/ for the resulting contract.

## Goals / Non-Goals

**Goals:**

- Mark-above and unstar update only row state; no row is added, removed, moved, or re-fetched, and scroll position is untouched.
- `total` and the sidebar badges stay correct without a refetch.
- Undo refills only when the batch's rows actually left the list (the mark-rendered case); otherwise it flips state in place.
- The mark-rendered path behaves exactly as it does today.

**Non-Goals:**

- No scroll compensation or anchoring code — nothing moves, so there is nothing to compensate.
- No backend (`src-tauri`) changes; `mark_read_many` and `set_starred` already commit before the UI decides whether to refetch.
- No change to when a natural reload happens (view/scope change, sync, refresh) — that is what eventually filters the lingering rows out.
- No visual treatment for rows whose state no longer matches the view's filter; they already render with their read/unread styling.

## Decisions

**1. Parameterize `applyBatchRead` instead of splitting the function.**

Add a `refill: boolean` parameter: `markRenderedRead` passes `true`, `markAboveRead` passes `false`. `startOver()` runs only when `refill && activeView() === "unread"`.

-Why not move `startOver()` into `markRenderedRead`? The current order is patch → `startOver` → `refreshCounts` → `armUndo`, with `armUndo` deliberately last ("the offer appears only once the write has landed"). Moving the refill out would reorder that path for no benefit; a flag preserves the mark-rendered sequence byte-for-byte.
- Why not two functions? The shared body (write, patch, counts, undo arming) is the part that must stay identical between the two actions; only the refill differs.

**2. Decrement `total` locally on the no-refill paths.**

- In `applyBatchRead` with `refill === false`: `if (activeView() === "unread") total.value -= ids.length`. Guarded by the unread view because there `total` is the unread count and every id in `ids` was unread (the caller filters `!e.is_read`); in a list that shows read entries the total counts all of them and marking read does not change it. Decrement after `await markReadMany` succeeds, so the number never moves ahead of the database.
- In `toggleStar`: `if (selection.value.kind === "starred") total.value += next ? 1 : -1`. The Starred view's total is the starred count; the adjustment applies to both directions because a reader can unstar and re-star a row that lingered in the list. In every other view starring does not affect the total, so nothing is touched — matching today, where non-Starred toggles never refetched.

**3. Make `undoBatchRead` refill conditionally, keyed on row presence.**

After writing and patching the pending ids back to unread, check whether every pending id is still in `entries`:

- All present → the rows never left (mark-above case, or mark-rendered in a list that shows read entries): adjust `total` back (`if (activeView() === "unread") total.value += pending.ids.length`), `await refreshCounts()`, done. No reload.
- Any missing → the batch's rows left the list (mark-rendered in an unread view): `startOver()` and return, exactly as today — `reload()` inside it recomputes `total` and the counts.

The `startOver()` branch stays gated on `activeView() === "unread"` as it is now, so undo after a feed deletion in a read-showing list keeps its current "no error, counts refresh" behavior (pinned by the existing undo tests).

Why presence rather than recording which action armed the undo: `pendingUndo` holds only `ids`, the two actions share one undo slot, and a natural reload between mark and undo can remove the rows regardless of which action ran. Presence answers the only question that matters — are the rows still there to be seen coming back?

**4. `toggleStar` drops the reload entirely in the Starred view.**

`patchEntry` already writes the star to both the list row and `selectedEntry`, so the reading pane updates without `getEntry`; `refreshCounts()` (already called after the reload today) updates the starred badge. Removing `reload()` also removes the duplicate `refreshCounts()` it performed internally. Row, pane, badge, and total all converge on the same backend state with zero refetches.

## Risks / Trade-offs

- [Rows linger that no longer match the view's filter — read rows in the unread view, unstarred rows in the Starred view — until the next natural reload, which removes them then, all at once.] → Accepted and stated in the proposal; the batch's undo window is 3s, and any reload (view change, sync, refresh) reconciles the list. The alternative — refetching on the action — is exactly the behavior this change removes.
- [A Starred view can end up showing a page of unstarred rows with more starred rows below the fold, so `loadMore` appends starred rows under unstarred ones.] → Transient (ends at the next reload) and consistent with how the list already mixes read and unread rows; no spec forbids it.
- [Local `total` arithmetic can drift if a path forgets to adjust it.] → Both adjustments sit in the same two functions that skip the refetch, guarded by the view that owns the count; `fetchWindow` still overwrites `total` from `countEntries` on every reload, so drift self-corrects at the next natural reload rather than accumulating.
- [Undo's presence check runs against a list that may have been replaced by a sync mid-window.] → Conservative: any missing id falls into the `startOver()` branch, which is today's behavior — a worst case that degrades to the status quo, never to a wrong in-place patch.
