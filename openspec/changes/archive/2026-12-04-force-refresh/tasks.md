## 1. Menu surface (`src/components/Sidebar.vue`)

- [x] 1.1 Add the force items to the three menu arrays — "Force refresh" after
      "Refresh" in `feedMenuItems`, "Force refresh folder" after "Refresh
      folder" in `folderMenuItems`, "Force refresh all" in `globalMenuItems` —
      and verify with `sidebar.spec.ts` menu-item assertions that each list
      contains them in the intended position.
- [x] 1.2 Carry a `force: boolean` on the `refreshOne` and `refreshFolder`
      emits (trailing argument) and dispatch it from `onFeedMenu`,
      `onFolderMenu`, and the new global-menu key, verifying in
      `sidebar.spec.ts` that choosing "Refresh" emits `false` and "Force
      refresh" emits `true`.
- [x] 1.3 Remove the `v-if="unreadCount > 0"` on the All entries `RowMenu` and
      its obsolete comment, verifying in `sidebar.spec.ts` that the menu is
      offered when the library holds no unread entries while the "Mark all as
      read" item is still absent from it.

## 2. Refresh wiring (`src/App.vue`)

- [x] 2.1 Give `doRefreshOne` a `force` parameter and stop passing
      `gate: false` unconditionally, so the ordinary row-menu refresh is gated
      and only the force item lifts the gate; verify with the rewritten
      single-feed cases in `refreshInterval.spec.ts`.
- [x] 2.2 Add the force branches: `doRefreshFolder(folderId, force)` and a
      whole-library force that calls `refreshScope({ kind: "all" }, {
      gate: false })`, wired to the new sidebar events; verify in
      `refreshInterval.spec.ts` that a forced folder refresh fetches a feed
      inside its interval and that a forced library refresh reports no feeds
      skipped.
- [x] 2.3 Confirm no other caller gained force: `doRefreshAll`, the pull
      gesture, the keyboard action, and `scheduledCheck` still reach
      `refreshScope` without `gate: false`; verify by reading the call sites
      and by the timer cases in `refreshInterval.spec.ts` still passing
      unchanged.

## 3. Tests that follow the behaviour change

- [x] 3.1 Rewrite `refreshInterval.spec.ts`'s "fetches a feed whose own
      refresh names it, interval or not" into the gated-normal case ("A single
      feed refreshed normally from its row menu is gated") and add its force
      sibling, verifying both assertions against the panel's skipped/fetched
      report.
- [x] 3.2 Update the menu-item list expectations in `sidebar.spec.ts` and
      `touchGestures.spec.ts` (the pointer dropdown and the touch sheet show
      the same list) for the new items, and verify both suites pass.
- [x] 3.3 Run `npm run check` (vue-tsc) and `npm test` (vitest) and verify
      both exit clean.
- [x] 3.4 Run `cd src-tauri && cargo test` and verify it passes unchanged,
      confirming the frontend-only claim in design.md (no Rust code was
      touched).

## 4. Spec consistency

- [x] 4.1 Run `openspec validate force-refresh` and verify the
      change validates, then re-read the three deltas against the final menu
      labels in `Sidebar.vue` so the quoted labels match the code.
