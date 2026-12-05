## 1. Row action stops reloading the list

- [x] 1.1 Add a `refill` parameter to `applyBatchRead` in `src/App.vue`: `markRenderedRead` passes `true`, `markAboveRead` passes `false`, and `startOver()` runs only when `refill && activeView() === "unread"` — verify with a new test that mark-above in the unread view keeps the same row ids in the same order and emits no `list_entries` call (`backend.countCalls("list_entries")` unchanged)
- [x] 1.2 Decrement `total` locally on the no-refill path (`if (activeView() === "unread") total.value -= ids.length`, after `markReadMany` resolves) — verify with a test that the footer total drops by the marked count while `viewedCount` stays put
- [x] 1.3 Verify the mark-rendered path is untouched: `npm test` passes for the existing refill cases (`app.spec.ts` "refills the unread page…", `keyboard.spec.ts` "marks the rendered page read and refills an unread list")

## 2. Unstar stops reloading the Starred view

- [x] 2.1 Remove `await reload()` from `toggleStar` in `src/App.vue` (keep `patchEntry` and `refreshCounts`) and adjust `total` by `next ? 1 : -1` when `selection.kind === "starred"` — verify with a new test that unstarring inside the Starred view keeps the row ids in place, changes only that row's `is_starred`, and issues no `list_entries` call
- [x] 2.2 Add the companion case for re-starring a lingering row (total goes back up, still no refetch) — verify by test

## 3. Undo refills only when the rows left

- [x] 3.1 In `undoBatchRead`, after patching the pending ids back to unread: when every id is present in `entries`, adjust `total` back (`if (activeView() === "unread") total.value += pending.ids.length`) and `await refreshCounts()`; when any id is missing, `startOver()` and return as today — verify with a test that undo after mark-above flips the rows back in place with no `list_entries` call, and that undo after mark-rendered still refills (existing `undo.spec.ts` "brings the restored rows back into an unread list" stays green)

## 4. Regression sweep

- [x] 4.1 Run `npm run check` (vue-tsc) and `npm test` — verify no type errors and the full suite passes, including the untouched mark-rendered, feed-deleted-during-undo, and unread-count badge cases
- [x] 4.2 Run `cd src-tauri && cargo test` — verify the Rust side is unaffected (no backend changes in this change)
- [x] 4.3 Verify the two new spec scenarios by hand against the running app (`npm run dev`, CDP per AGENTS.md): mark-above in the unread view leaves rows in place with scroll intact; unstar in the Starred view clears the star without the list re-rendering
