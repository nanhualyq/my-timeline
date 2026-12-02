## 1. The gesture machine learns that a direction can be absent

- [x] 1.1 In `src/lib/gestures.ts`, make `CommitThresholds.left` and `.right` `number | null` and let `beginDrag`'s `commit` option answer `null` for a direction the surface has no action in; `armed()` and `releaseDrag()` return `null` for it. Verify: `npx vitest run src/__tests__/gestures.spec.ts` covers a surface passing `{ right: null }` — never armed at any distance, and `releaseDrag` returns `null` for a rightward release past any travel.
- [x] 1.2 Clamp `useHorizontalDrag`'s reported offset to `0` for a direction without an action, so the surface never travels into space that reveals nothing. Verify: a test drives a rightward pointer sequence on such a surface and asserts `offset` stays `0` while the raw travel grows, and that `dragging` still reports the claimed drag.
- [x] 1.3 Point `EntryList.vue` at `commit: () => ({ right: null })`, leaving the left at `COMMIT_LABEL_MIN`. Verify: `npx vitest run src/__tests__/touchGestures.spec.ts` — the rightward-drag cases assert no batch mark and no row transform.

## 2. One menu shell that is never clipped and never off-screen

- [x] 2.1 In `src/components/RowMenu.vue`, teleport the panel to `body` and position it `fixed` from the trigger's `getBoundingClientRect()`, flipping it above the trigger when there is no room below and clamping it inside the viewport. Verify: a jsdom test asserts the panel's `top`/`left` style is derived from the trigger rect, and a test on a trigger at the bottom edge asserts the panel is placed above it.
- [x] 2.2 Close the panel when any scroll port scrolls, and on window resize, in addition to the existing outside-click and Escape. Verify: tests dispatching `scroll` and `resize` assert the panel is gone.
- [x] 2.3 Expose `openAt(x, y)` so a right-click can open the panel at the pointer with no trigger click, and make the outside-click check accept both the trigger root and the teleported panel. Verify: a test opens the menu through `openAt`, chooses an item, and asserts both that the action ran and that the panel closed.
- [x] 2.4 Repoint the sidebar's `RowMenu` usage at the teleported panel and update `src/__tests__/sidebar.spec.ts` to query `document.body` instead of the component wrapper. Verify: `npx vitest run src/__tests__/sidebar.spec.ts` passes, including a new case for a feed row at the bottom of a long collapsed-folder list.

## 3. The row's action list, built once

- [x] 3.1 In `src/App.vue`, extend `menuItems` to the full row list — star toggle, the batch mark (absent when the list is not a triage list or nothing above is unread), edit the entry's feed, delete the entry's feed as a destructive item — resolving the feed from `feeds` by the row entry's `feed_id`. Verify: `src/__tests__/app.spec.ts` covers a triage list with unread entries above, a row with nothing above, and the Starred view (no batch item, feed items still present).
- [x] 3.2 Route the two new keys in `chooseRowMenu`: edit opens `FeedEditDialog` for that row's feed through `startEdit`, delete calls `doRemove` with that feed's id, and both close the menu first. Verify: `app.spec.ts` asserts the dialog is labelled with the row's feed title, and that delete invokes `removeFeed` with the row's feed id.
- [x] 3.3 Omit both feed items when the row's feed is no longer in `feeds`, so a stale row cannot offer an action whose subject is gone. Verify: a unit test renders the items with a row whose `feed_id` matches no feed and asserts only the star item remains.

## 4. The row presents the menu on a pointer layout

- [x] 4.1 In `src/components/EntryList.vue`, render a `RowMenu` beside the star control on rows where `touch` is false, fed by the items from `App.vue` through a prop and emitting the chosen key upward; render nothing on touch rows. Verify: `src/__tests__/entryList.spec.ts` asserts one trigger per pointer row, none on a touch row, and that choosing an item emits its key.
- [x] 4.2 Bind `contextmenu` on the pointer row to open that row's menu at the pointer, preventing the browser's own menu. Verify: a test dispatches `contextmenu` on a row and asserts the menu opens with that row's items and that the event's default was prevented.
- [x] 4.3 Reveal the trigger by CSS on `.entry:hover`, `.entry.active`, `.entry:focus-within`, and while its menu is open, using `:focus-within` rather than `:focus-visible`. Verify: `getComputedStyle(...).opacity` over CDP on the dev build for the cursor row without a pointer, and for a row after tabbing into its trigger — jsdom computes no layout, so this one is measured in the real webview per `AGENTS.md`.
- [x] 4.4 Remove the `.mark-above` chip, its styles, and `markAboveLabel` from `EntryList.vue`, keeping `plural` where other labels still use it. Verify: `npx vitest run src/__tests__/touchTargets.spec.ts src/__tests__/entryList.spec.ts` passes with no `.mark-above` in the rendered DOM.

## 5. Removing a rightward drag from the list

- [x] 5.1 Delete the leading swipe panel, `dragIntentFor`'s rightward branch, and their styles from `EntryList.vue`, so only the trailing "Star"/"Unstar" panel and the leftward intent remain. Verify: `touchGestures.spec.ts` asserts no revealed text while dragging rightward, and the trailing panel still appears when dragging left.
- [x] 5.2 Update the tests that exercised the rightward drag as a batch path: `src/__tests__/touchGestures.spec.ts` (drag cases) and `src/__tests__/undo.spec.ts` (the "undo covers the gesture path" case now drives the row menu). Verify: `npx vitest run src/__tests__/touchGestures.spec.ts src/__tests__/undo.spec.ts` passes, and no test still claims a drag marks entries read.

## 6. One confirmation for removing a feed

- [x] 6.1 Move the confirmation into `App.vue`'s `doRemove`, resolving the feed title from `feeds`, and drop `confirmRemove` and the `plugin-dialog` import from `src/components/Sidebar.vue` so that row emits `remove` directly. Verify: `src/__tests__/sidebar.spec.ts` asserts choosing Remove emits `remove` without a dialog, and `app.spec.ts` asserts the dialog is asked once and that declining leaves `removeFeed` uncalled.
- [x] 6.2 Assert the consequences of removal still hold on the new path — the list falls back to All entries when it was scoped to that feed, an open entry of that feed closes, and the undo bar from an earlier batch mark is unaffected. Verify: `app.spec.ts` covers all three.

## 7. Verification across the layers

- [x] 7.1 `npm run check` and `npm test` are green. Verify: both commands exit zero.
- [x] 7.2 `cd src-tauri && cargo test` stays green — this change touches no Rust, so any failure is a regression from an earlier session. Verify: the command exits zero.
- [x] 7.3 Drive the desktop dev build over CDP as `AGENTS.md` describes: open a row's menu from its control and by right-clicking, choose each of the four items and observe the effect, and open the menu on a row near the bottom of the list to confirm the panel is drawn inside the window. Verify: `document.querySelector` and `Runtime.evaluate` assertions on the real webview, not a screenshot.
- [x] 7.4 On the Android emulator over CDP, confirm a long press opens the same four items, a rightward drag leaves the row and the read states untouched, and a leftward drag still toggles the star. Verify: `Input.dispatchTouchEvent` sequences from the DOM's own coordinates, with the reported state read back from the list.
