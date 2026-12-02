## Why

Two things are reachable only through mechanisms that cost more than the actions do. First, "mark the entries above this row read" is a rare, position-dependent action, yet it carries the most elaborate machinery in the list: on a pointer layout a chip that floats over the hovered row, on a touch layout a rightward drag with its own reveal panel and its own longer commit distance, plus a spec rule that spends three paragraphs explaining why two thresholds can share one axis. Second, the two actions a reader most plausibly wants from a row's feed — edit the subscription, remove it — have no entry point on the row at all: they live only in the sidebar's feed menu, which cannot even be reached while that feed's folder is collapsed, and which on the desktop may be scrolled out of sight in a separate column.

The pointer layout also has no row menu of any kind. Anything that moves into "the context menu" today would be reachable by a finger alone, because the only existing route is the touch layout's long-press sheet.

## What Changes

- Add **row actions menu** reachable on a pointer layout by a control on the row and by right-clicking the row, and on a touch layout by the existing long-press sheet. Both presentations render the same item list and differ only in how they are opened and where they are drawn.
- The item list becomes: star/unstar the entry, mark the rendered entries above it read (absent when nothing above is unread), edit the entry's feed, delete the entry's feed (destructive).
- **BREAKING** for `touch-gestures`: remove the **rightward row drag** and its reveal panel. A rightward drag on a row commits nothing and the row returns to its resting position. The leftward drag (star) is unchanged.
- Remove the pointer layout's hover-revealed `↑N` chip; its action moves into the menu.
- A drag direction may now be **absent** on a surface rather than merely far away; a surface that has no action in a direction must not let the row travel in it.
- Editing and deleting a feed from a row menu reuse the existing edit dialog and the existing removal semantics: a confirmation before removal, the feed's entries removed with it, and the selection and open entry reset exactly as the sidebar path does.
- Row menu items keep their order and their presence between the two presentations, so opening the menu on a phone and on the desktop shows the same actions in the same order.

## Capabilities

### New Capabilities

None. The menu is a new route to actions that existing capabilities already own, and it belongs to the row presentation those capabilities already describe.

### Modified Capabilities

- `touch-gestures`: the rightward row drag is removed, so the horizontal row vocabulary is the leftward star drag plus tapping; the long-press menu is no longer the second route to a gesture, it is the only route to the row's non-star actions.
- `bulk-mark-read`: the per-row batch action is activated through the row menu on every layout instead of by a visible hover-revealed control on a pointer layout and a rightward drag or long-press menu on a touch layout.
- `entry-row-presentation`: a pointer row's controls are the star control and the row-menu control; the hover-revealed batch chip is gone, and the menu control is shown for the row the reader points at, the row the cursor is on, and the row holding keyboard focus.
- `rss-reader`: removing a subscription, and editing a subscription's title, folder, and interval, are reachable from an entry row's menu as well as from the sidebar's feed row menu.

## Impact

- Frontend: `src/lib/gestures.ts` (a direction that has no action), `src/components/EntryList.vue` (row menu control, right-click, drop the leading swipe panel and the batch chip), `src/components/RowMenu.vue` (an anchor-positioned panel that is not clipped by the row or the list), `src/App.vue` (menu items for the row, feed edit and removal from that menu, and the one removal confirmation shared with the sidebar), `src/components/Sidebar.vue` (use the shared confirmation).
- Tests: `touchGestures.spec.ts`, `entryList.spec.ts`, `touchTargets.spec.ts`, `narrowLayout.spec.ts`, `app.spec.ts`, `sidebar.spec.ts`, `gestures.spec.ts`.
- No backend, Tauri command, storage, or sync-format change. No new runtime dependency; the removal confirmation keeps using `tauri-plugin-dialog`.
