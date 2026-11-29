## 1. Filter-aware badge source

- [x] 1.1 In `src/App.vue`, derive the "All entries" badge figure from the filter already held in state (`view === "unread" ? counts.unread_entries : counts.all_entries`) and pass it to the sidebar, replacing the unconditional `counts.all_entries`; verify with `npm run check`.
- [x] 1.2 Rename the sidebar prop `allCount` to `allBadgeCount` in `src/App.vue` and `src/components/Sidebar.vue`, with a doc comment stating it is the count the row shows under the current filter; keep the markup and the hide-at-zero rule unchanged. Verify `npm run check` passes and `grep -rn "allCount" src` finds nothing.
- [x] 1.3 Update the `unread_entries` doc comments (`src-tauri/src/db.rs` `EntryCountsDto`, `src/api.ts` `EntryCounts`) to say the figure also feeds the "All entries" badge under the unread filter; verify with `cd src-tauri && cargo test` (doc comments only) and `npm run check`.

## 2. Tests

- [x] 2.1 Update the render helper in `src/__tests__/sidebar.spec.ts` to the renamed prop, and add a case asserting the row renders exactly the figure passed and shows no badge at 0; verify with `npx vitest run src/__tests__/sidebar.spec.ts`.
- [x] 2.2 In `src/__tests__/app.spec.ts`, add a case seeding a library with stored and unread entries: the default unread filter shows the unread figure on the "All entries" row and it equals the entry list's reported total, switching to the all-entries tab shows the stored total, and marking the last unread entry read leaves the row with no badge. Verify with `npx vitest run src/__tests__/app.spec.ts`.
- [x] 2.3 In `src/__tests__/app.spec.ts`, add a case asserting the badge keeps the retained unread figure while the Starred view is selected and after returning to "All entries"; verify with `npx vitest run src/__tests__/app.spec.ts`.

## 3. End-to-end verification

- [x] 3.1 Run `npm test` and confirm the whole suite (not only the touched files) is green.
- [x] 3.2 Drive the real app over CDP (`WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222 npm run dev`): read the "All entries" badge and the list's total under the unread filter, switch to the all-entries tab, and re-read both; confirm the badge equals the list total in each filter and that the unread figure is smaller. Then select Starred and return to "All entries" and confirm the badge keeps the retained unread figure. (The zero-unread state is covered by 2.1 and 2.2 rather than on a real installation, because emptying a real library is destructive and its read marks sync to WebDAV — see `design.md`, Verification notes.)
- [x] 3.3 Record in `design.md` anything verification contradicted (a stale prop name, a count that did not agree with the list, a data-dir override that did not isolate the library), and tick the checkboxes of the tasks above.
