# Proposal: In-place row state updates

## Why

Two row actions reload the whole entry list instead of flipping the state of the rows they touched, and the reload is visible: marking the entries above a row read in the unread view clears the list and refills it from the newest batch (scroll jumps to the top, loaded depth is discarded), and unstarring inside the Starred view refetches the entire loaded window just to drop one row. The reader loses their place on an action that only changes row state.

## What Changes

- **Mark-above read stops reloading.** In a list filtered to unread, the row action "Mark N entries above read" marks the rows and leaves them in place, rendered as read, at their current scroll position. The rows stay until the next natural reload (view change, sync, refresh) filters them out.
- **Unstar inside the Starred view stops reloading.** Toggling a star from a row, the reading pane, a gesture, or the keyboard clears the star in place; the row keeps its position until the next natural reload.
- **The list total stays correct without a reload.** The footer's "entries viewed" figure is decremented locally (by the marked count for mark-above, by one for unstar) instead of being recomputed by a refetch.
- **Undo becomes conditional.** Undoing a batch only refills the list when the batch's rows actually left it (the mark-rendered case); when the rows are still present it just flips their read state back, without a reload.
- **Unchanged: the list-level batch action (mark-rendered / keyboard "A").** It still refills an unread list after marking the whole rendered page, because every unread row it reaches leaves the filter. This change deliberately does not touch it.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `bulk-mark-read`: The "list is restored after a batch mark" requirement currently demands that a batch mark in an unread list be replaced by the next unread entries. That refill is narrowed to the list-level action; the row action now keeps its rows in place, rendered as read.
- `entry-starring`: Unstarring inside the Starred view no longer removes the row from the list immediately (the placeholder scenario "it disappears from the Starred view" is softened to "the star is removed and the row remains until the next reload"); the row's star state still updates in place and the sidebar badge still decrements.

## Impact

- `src/App.vue`: `applyBatchRead` (drop `startOver()` for the row action, decrement `total` locally), `markAboveRead`, `toggleStar` (drop `reload()` in the Starred view, decrement `total`), `undoBatchRead` (refill only when the batch's rows are gone from `entries`).
- `src/__tests__/app.spec.ts`, `src/__tests__/undo.spec.ts`, `src/__tests__/keyboard.spec.ts`: existing refill assertions all exercise mark-rendered and stay green; new cases pin the in-place behavior for mark-above and unstar-in-Starred.
- No backend (`src-tauri`) changes: the writes (`mark_read_many`, `set_starred`) already land before the UI decides whether to refetch.
- Trade-off accepted: rows whose state no longer matches the view's filter linger until the next natural reload, at which point they disappear then — the jump moves to a moment the reader did not trigger with a row action.
