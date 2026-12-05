## 1. Dependency and permission wiring

- [x] 1.1 Add `tauri-plugin-notification` (Rust) and `@tauri-apps/plugin-notification` (JS) and verify `cargo check` passes in `src-tauri`
- [x] 1.2 Add the `notification:default` permission to `src-tauri/capabilities/default.json` and verify `cargo check` still passes (capability schema errors surface there)
- [x] 1.3 Confirm the Android manifest declares `POST_NOTIFICATIONS` after the first `npx tauri android build --debug` regenerates `gen/android` and verify the merged manifest contains it

## 2. Notification path

- [x] 2.1 Add a small frontend helper (`src/lib/notify.ts` or similar) that checks permission, skips silently when refused/unavailable, and posts "Refresh complete / N new entries"; verify it with a vitest unit test using `mockIPC` (`@tauri-apps/api/mocks`) covering granted, refused, and unavailable cases
- [x] 2.2 Request notification permission once at application startup (Android 13+ only, while focused) and verify no request fires on desktop and no error path exists when refused
- [x] 2.3 Call the helper from the refresh runner's `onDone` in `src/App.vue`, gated on `!document.hasFocus()` and `summary.newEntries > 0`, and verify with a vitest test that a focused run and a zero-entry run never call it while an unfocused non-empty run does

## 3. Verification on real apps

- [x] 3.1 Desktop: run `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222 npm run dev`, start a refresh, alt-tab away before it finishes, and verify a toast appears with the added count (and that a focused completion shows no toast)
- [x] 3.2 Android: build/install on the emulator, start a refresh, press Home before it finishes, and verify a system notification appears; deny the permission on a fresh install and verify no notification and no error
- [x] 3.3 Run `npm run check`, `npm test`, and `cd src-tauri && cargo test` and verify all three pass

## 4. Bookkeeping

- [x] 4.1 Update this change's `design.md` with anything the implementation learned (focus timing quirks, OEM behavior) and tick the boxes above as work lands
