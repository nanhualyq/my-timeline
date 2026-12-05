## 1. Filter control

- [x] 1.1 Replace the All / Unread text buttons in `src/components/EntryList.vue` with one two-state toggle button — `aria-pressed`, a glyph that shows the state, `title` and `aria-label` naming the action — emitting the existing `setView` event, and update `src/__tests__/entryList.spec.ts` (which asserts the tab labels `["All", "Unread"]`) to assert the new control; verify with `npx vitest run src/__tests__/entryList.spec.ts`.
- [x] 1.2 Keep the toggle absent wherever `unreadFilterAvailable` is false (the Starred view), replacing the current "hide the Unread button" behaviour, and update `src/__tests__/app.spec.ts` where it counts `.view-tabs button`; verify with `npx vitest run src/__tests__/app.spec.ts`.
- [x] 1.3 Keep `v` on the same handler and confirm it still flips the filter and reloads from the newest row; verify with `npx vitest run src/__tests__/keyboard.spec.ts src/__tests__/keymap.spec.ts`.

## 2. Starred toggle

- [x] 2.1 Add the remembered selection beside `selection` in `src/App.vue`, written whenever a non-Starred selection is chosen, and make the Starred control return to it with the filter it had; verify with a new test in `src/__tests__/app.spec.ts`: select a feed, activate the Starred control, activate it again, and the same feed and filter are back.
- [x] 2.2 Validate the remembered selection on return — a feed or folder removed while Starred was open falls back to "All entries", reusing the check `reload()` already does for a vanished folder; verify with a test that removes the feed while Starred is shown.
- [x] 2.3 Render the Starred toggle in the control row on both layouts with a state-dependent accessible name ("Switch to Starred" / "Return to News") and `aria-pressed`; verify with `npx vitest run src/__tests__/entryList.spec.ts`.
- [x] 2.4 Confirm the row composition per view — `[☰] [★] [sync]` narrow and `[★] [sync]` wide in Starred, the drawer toggle still opening the drawer from the bottom bar, and a selection chosen from the drawer leaving the toggle ready to return to it; verify with `npx vitest run src/__tests__/narrowLayout.spec.ts src/__tests__/sidebar.spec.ts`.

## 3. Batch mark icon

- [x] 3.1 Replace the `Mark N read` label with the count beside a check glyph, keeping `renderedUnread` as the number, `disabled` at zero, and the full sentence as `title` and `aria-label`; update the assertion that reads `"Mark 3 read"` in `src/__tests__/entryList.spec.ts` to assert the visible count and the accessible name; verify with `npx vitest run src/__tests__/entryList.spec.ts src/__tests__/undo.spec.ts`.

## 4. Wide layout compression

- [x] 4.1 Replace the `Refresh all` label with an icon and move its busy state off the label onto `aria-busy`, a rotation while `busy` is set, and `title="Refreshing…"`, keeping `disabled` and the `r` binding unchanged; verify with `npx vitest run src/__tests__/refreshInterval.spec.ts src/__tests__/keyboard.spec.ts`.
- [x] 4.2 Separate the two rotation glyphs — refresh `⟳`, sync `⇅` — so the wide row does not carry two matching arrows; verify with `npx vitest run src/__tests__/syncControl.spec.ts src/__tests__/entryList.spec.ts`.

## 5. Verification

- [x] 5.1 `npm run check` passes (no new `vue-tsc` errors).
- [x] 5.2 `npm test` passes in full, including the touch-target suite `src/__tests__/touchTargets.spec.ts`.
- [x] 5.3 Measure the control row in a real browser the way the exploration did — headless Edge with a stubbed `__TAURI_INTERNALS__`, at 320 / 360 / 411 CSS pixels with a coarse pointer and at 900 / 1200 with a fine one — and confirm every case is a single line with heights of 61px (narrow) and about 44.6px (wide); record the numbers in `design.md` if any of them differs from the table there.
- [x] 5.4 On the emulator, with a debug APK installed over `adb`, confirm the glyphs render as intended (the check mark not an emoji fallback), every control in the bar still measures at least 44 by 44 CSS pixels, and the bar stays on one line at the device's width; verify by reading the geometry from the DOM over CDP rather than from a screenshot.
