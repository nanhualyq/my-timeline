## Context

See `proposal.md` for why. What shapes the approach is the state of the two menu surfaces that already exist:

- `src/lib/menu.ts` defines `MenuItem` (`key`, `label`, `danger`, `disabled`) and nothing else, deliberately: two presentations consume it.
- `RowMenu.vue` is a trigger button plus an **absolutely positioned** panel, used by every sidebar row. It works there by luck of short menus, not by design: `.feed-list` is the scroll port, so a panel opened on one of the bottom rows is clipped.
- `TouchMenu.vue` is a bottom sheet in a fixed overlay, opened by a long press that only exists on the touch layout, and it owns the keyboard while it is open (`blockKeyboard`).
- The entry list cannot host an absolutely positioned panel at all: `.entry` is a fixed `7.5rem` box with `overflow: hidden` (the backstop for row height), inside `.entries`, which is `overflow-y: auto`. A panel drawn inside a row is clipped twice.
- The row's gesture machine (`src/lib/gestures.ts`) is direction-symmetric by construction: `CommitThresholds` has a required `left` and `right`, `beginDrag` fills both from `commitDistance(width)`, and `armed()`/`releaseDrag()` are written as "whichever direction's threshold was reached".
- `App.vue` already owns the row menu's contents (`menuRow`, `menuItems`, `chooseRowMenu`) and the two feed actions it is about to gain (`startEdit(feed)`, `doRemove(feedId)`, which already resets the selection and closes the open entry when they belong to the removed feed). The confirmation those need lives in `Sidebar.vue:confirmRemove` and nowhere else.

## Goals / Non-Goals

**Goals:**

- One item list for a row, built once, rendered by both presentations, so the phone and the desktop cannot drift.
- A menu control on every pointer row that is reachable without a right-click, and a right-click that opens the same thing.
- A panel that is never clipped by the row or the list, and never drawn outside the window.
- A gesture machine that can say "this surface has no action in that direction" without pretending the direction is merely far away.
- One confirmation for removing a feed, whichever surface asked.

**Non-Goals:**

- No keyboard shortcut bound to opening the row menu (`Shift+F10`-style). The control is focusable, which is what this change guarantees; a dedicated key changes the keyboard grammar and belongs in its own change.
- No undo for removing a feed. The proposal keeps removal confirmed-but-final, matching the sidebar.
- No change to the reading pane's action menu, the sidebar's menus' item sets, or the sync/refresh surfaces.

## Decisions

### The item list is built in one place and rendered by two shells

`App.vue` keeps a single `computed` for the row's items, keyed on `{ entry, index }` rather than on the menu being open, so both shells read the same array. The `RowMenu` on the row receives it as a prop exactly as the sidebar ones do.

Alternative considered: let each shell compose its own list from the row. Rejected — that is how the two presentations would drift, which is the failure mode `src/lib/menu.ts` was written to avoid.

### `RowMenu` grows up rather than a third menu component existing

The panel is teleported to `body` and positioned `fixed` from the trigger's `getBoundingClientRect()`, flipping above the trigger when there is not enough room below and clamping to the viewport. The same component then serves the sidebar (fixing its latent clipping) and the row. It gains `openAt(x, y)` on its exposed API so a right-click can open it at the pointer without a trigger.

Alternatives considered: (a) leave `RowMenu` alone and write an anchor-positioned `RowContextMenu` for rows only — two implementations of one problem, and the sidebar keeps its clipping bug; (b) drop `overflow: hidden` from `.entry` so an inline absolute panel escapes the row — that gives up the fixed-height backstop and lets long titles paint over the next row, and the list's own `overflow-y` would still clip.

The panel closes on: item chosen, Escape, a click outside both the trigger and the panel, `scroll` of any ancestor scroll port (captured on `window`), and a window resize. Closing on scroll is a requirement, not a nicety: a panel anchored to a scrolled-away row is a menu pointing at nothing.

### A direction can have no action

`CommitThresholds.left` and `.right` become `number | null`, and `beginDrag`'s `commit` option may return `null` for a direction to mean "this surface has no such action". `armed()` and `releaseDrag()` return `null` for it, and `useHorizontalDrag` clamps the reported offset to `0` for a direction without an action, so the row does not travel into a space that reveals nothing.

Alternative considered: pass a huge threshold for the rightward direction. Rejected — the row would still follow the finger, the reveal would still fire, and `armed()` would be computing a threshold nobody can reach instead of a fact about the surface.

The entry list passes `{ right: null }`. `gestures.ts` keeps both directions as a concept because the reading pane's swipe still uses two.

### The menu control's visibility is a union of three states

`.row-menu-trigger` is revealed by `.entry:hover`, `.entry.active` (the cursor row, which is the row the keyboard is on) and `.entry:focus-within` (which is what a tab stop needs), plus while the menu is open. `:focus-within`, not `:focus-visible`: a tab stop the reader cannot see is worse than no tab stop.

The trigger is not rendered at all when `props.touch` is true, matching how the star control and the swipe panels already fork on that prop. A touch layout reaches the menu by long press, as before.

### Confirmation moves from the sidebar to the removal itself

`doRemove(feedId)` in `App.vue` asks for confirmation before calling `removeFeed`, looking the feed up in `feeds` for its title; `Sidebar.vue` drops `confirmRemove` and emits `remove` directly. One dialog, one wording, and the guard travels with the action instead of with one of its two entry points.

Alternative considered: a shared helper module both callers await. Rejected as more surface for the same guarantee — the guard belongs where the destructive call is made.

### Nothing new is written to the backend

The menu calls the commands that already exist: `setRead`/`markReadMany` via the existing `markAboveRead`, `setFeedTitle`/`moveFeedToFolder`/`setFeedInterval` via the existing `FeedEditDialog`, `removeFeed` via the existing `doRemove`. Item enablement, the batch item's count, and its absence when nothing above is unread are the same expressions the code already computes.

## Risks / Trade-offs

- **The at-a-glance "how many unread above" count disappears from the row.** The `↑N` chip stated it on hover; now it is only in the menu item and in the header's "Mark N read". Accepted: the count of a rare action was never the row's business, and the row gets that corner back.
- **Row width on the pointer layout.** The star control stays and the trigger adds roughly an icon's width. Mitigated by the removed chip occupying the same corner, and the trigger being icon-sized.
- **A hybrid device with a fine pointer that reports `touch`.** The trigger is not rendered, so only right-click reaches the menu. Accepted: `touch` is decided by the primary pointer, and the right-click route exists on exactly these layouts.
- **Teleport breaks naive test queries.** Existing sidebar tests find `.row-menu-panel` under the component; after the change the panel is under `document.body`. Mitigation: assert through `document.body.querySelector` in the affected tests rather than `wrapper.find`.
- **Click-outside ordering.** The panel is outside the trigger's root, so the outside-click check must compare against both elements, and item clicks must keep `stopPropagation`; otherwise choosing an item would close the menu before it acts. Covered by a test that chooses an item on the row and asserts both the action and the closed state.
- **Undo of a batch mark whose feed was deleted while the undo bar was live.** `undoBatchRead` calls `setRead` per id; a deleted entry's id is an update that matches no row, and `patchEntry` finds no row to patch. No change needed, but the case is worth a test because two new destructive paths now exist beside it.

## What was learned while verifying

- **CDP input injection is discarded while the emulator window is not focused.** JS evaluation keeps working, so the failure looks like a broken application: `Input.dispatchTouchEvent` returns `{}` and nothing happens. Raising the emulator window with `SetForegroundWindow` before dispatching is what made taps, drags and long presses take effect. Worth knowing before diagnosing a gesture as broken.
- **Touch state belongs to the CDP session, not to the page.** A gesture split across two WebSocket connections fails at the second message with `Must send a TouchStart first to start a new touch`; the first one had already been silently ignored in earlier attempts. A drag has to be dispatched as one sequence on one connection.
- **A long press followed by a release dispatches a click at the release point.** In the CDP-injected sequence that click landed on the bottom sheet, i.e. on whichever item sits under the finger. The row's long press does not suppress the synthesised click, and this change does not touch that path — but it is the touch layout's only route to the menu, so it is recorded here rather than left unexplained. Whether a real finger produces the same click (Chrome suppresses it for some long presses) was not established.

## Migration Plan

Single-app change, no stored data touched, nothing to roll back beyond the commit itself. The steps are ordered so the application is never in a state where a row action is unreachable: the menu surfaces and their items land first, then the batch chip and the rightward drag are removed.
