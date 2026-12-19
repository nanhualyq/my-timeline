# Tasks: Refresh Unread Badge

## 1. Setting: device-local refresh-notification toggle

- [x] 1.1 Add `load_refresh_notification` / `save_refresh_notification` commands in `src-tauri/src/lib.rs` backed by an `app_meta` key defaulting to off, registered in both the `invoke_handler` and the permission allowlist — verify with a `cargo test` covering default-off, save-then-load roundtrip
- [x] 1.2 Expose `loadRefreshNotification()` / `saveRefreshNotification()` in `src/api.ts` — verify with `npm run check`
- [x] 1.3 Add the toggle section to `SettingsDialog.vue` following the retention section's pattern (immediate persist, report inside the dialog, rollback on failure) — verify with a vitest asserting default shown as off, toggle-on persists, toggle-off persists, and a failed save restores the previous value

## 2. Notification gate

- [x] 2.1 Load the setting into a ref in `App.vue` and gate `notifyRefreshComplete` in `onDone` on `setting && !looking && newEntries > 0` — verify with a vitest: default setting sends no notification, enabled setting sends one, enabled but looking sends none
- [x] 2.2 Move `requestNotificationPermission()` from startup to the moment the toggle is switched on — verify with a vitest asserting startup no longer calls it and enabling the toggle does
- [x] 2.3 Update `src/lib/notify.ts` doc comments to describe the setting gate — verify `npm run check` and `npm test` pass

## 3. Badge module

- [x] 3.1 Create `src/lib/badge.ts`: `setUnreadBadge(count)` dispatching per platform — Android/web no-op, Windows canvas-rendered PNG overlay via `Image.fromPngBytes` + `setOverlayIcon`, macOS/Linux `setBadgeCount(count || null)`, all rejections swallowed — verify with a vitest covering each branch (mocked window API): count, zero-clears, Android no-op, rejection does not throw
- [x] 3.2 Add `image-png` to the `tauri` crate features and `core:window:allow-set-badge-count` + `core:window:allow-set-overlay-icon` to `src-tauri/capabilities/default.json` — verify `cargo test` and a debug desktop build start without permission errors
- [x] 3.3 Watch `counts.unread_entries` in `App.vue` and call `setUnreadBadge` on every change — verify with a vitest: badge called with the same figure the sidebar renders, including at startup and when it drops to zero (clear call)

## 4. Verification on real targets

- [x] 4.1 Desktop CDP run (`WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222 npm run dev`): seed unread entries, assert via `Runtime.evaluate` that the badge call fired with the sidebar's figure after an automatic run and after marking read — record the observed call sequence
- [x] 4.2 Screenshot the Windows taskbar with a non-zero badge and confirm the number is legible at the real icon size; confirm it disappears at zero (the one check CDP cannot make)
- [x] 4.3 Android emulator run: with the default setting, finish a backgrounded run and confirm via CDP + `uiautomator dump` that no notification exists and no launcher dot appears; enable the setting and confirm the notification returns
- [x] 4.4 `npm run check`, `npm test`, `cd src-tauri && cargo test` all pass

## 5. Spec sync

- [x] 5.1 Confirm `openspec validate refresh-unread-badge` passes and the delta specs match implemented behavior — record anything learned (e.g. macOS badge API form, Windows overlay sizing) in `design.md` per AGENTS.md
