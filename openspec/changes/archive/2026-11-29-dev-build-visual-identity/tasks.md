## 1. Icon transform

- [x] 1.1 Add a hue-rotation transform in `src-tauri/src/lib.rs` (or a small
      sibling module) that takes the app's default window icon and returns an
      owned copy whose chromatic pixels are rotated by 120 degrees with their
      max channel restored to the input's value, leaving alpha untouched.
      Verify: `cargo build` succeeds and `git diff --stat src-tauri/Cargo.lock`
      is empty (no crate added).
- [x] 1.2 Unit-test the transform on hand-built `Image`s: pure white maps to
      pure white, the gradient start `#5B52F2` maps to `#F2451C` +-1, the
      gradient end `#6D28D9` maps to `#D93900` +-1, and alpha and dimensions come
      through unchanged. Verify: `cd src-tauri && cargo test dev_icon` passes.

## 2. Startup wiring

- [x] 2.1 In `setup()`, gated on the existing `desktop_debug` value, set the
      window icon to the rotated image and append the `(dev)` marker to the
      title; log and continue when the icon or the window is unavailable instead
      of failing startup. Verify: `npm run dev` opens a window whose title bar
      shows an orange icon and a `my-timeline (dev)` title.
- [x] 2.2 Confirm the failure path cannot abort startup — with the icon lookup
      returning `None` the build must still open its window. Verify by reading
      the call site: both lookups are `if let`/`Option`, and the only fallible
      call (`set_icon`/`set_title`) only logs on `Err`.

## 3. Cross-build verification

- [x] 3.1 `cd src-tauri && cargo test` and `npm test` pass, and `npm run check`
      reports no type errors — the marker touches no frontend code.
- [x] 3.2 With a release install running, start `npm run dev` next to it and look
      at both: title bar, taskbar button, taskbar tooltip, and the window
      switcher must let a person tell them apart without hovering for a tooltip.
      Record in `design.md` what the Windows taskbar actually did (the Open
      Question), including whether the button follows the recoloured small icon.
- [x] 3.3 A packaged build stays unmarked: the release window keeps the shipped
      icon and the bare `my-timeline` title. Verify against an existing install,
      or `npm run build:app` + launch if none is at hand.
- [x] 3.4 The Android build still starts and shows the reader (the marker is not
      attempted there). Verify with `npm run android:dev:shim`, or `npm run
      android:build` + `adb install` + `am start` when a dev server cannot run.

## 4. Notes for future work

- [x] 4.1 Add a line to `AGENTS.md` where debug and release side by side is
      already described: a debug desktop window is orange and titled
      `my-timeline (dev)` on purpose, so nobody "fixes" the difference or
      mistakes a dev screenshot for a release one. Verify the note sits next to
      the existing app-directory-override paragraph.
