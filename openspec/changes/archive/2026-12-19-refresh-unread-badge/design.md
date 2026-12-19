# Design: Refresh Unread Badge

## Context

`notifyRefreshComplete` fires whenever a run finishes un-focused with
`newEntries > 0` (`src/App.vue` `onDone`), gated only by permission; the
permission itself is requested at startup (`App.vue:2211`). The reader wants
the *result* visible without the interruption. The library-wide unread count
already exists end to end: `entry_counts` → `counts` in `App.vue`, refreshed
after every run (`refreshAfterAutomaticRun` → `refreshCounts`) and on every
read-state reload, and already rendered as the sidebar's "All entries" badge.

Platform facts (verified against Tauri 2 docs, not assumed):

- `Window::set_badge_count` — Linux and iOS support it; **Windows is
  explicitly unsupported** and the docs direct to `set_overlay_icon`; Android
  unsupported. `set_badge_label` (string) is the macOS-flavored sibling.
- `set_overlay_icon` takes an image; the JS `Image.fromPngBytes` path needs
  the `image-png` cargo feature on `tauri`.
- Both calls need capability permissions (`core:window:allow-set-badge-count`,
  `core:window:allow-set-overlay-icon`) — `core:default` does not include
  them (confirmed: `src-tauri/capabilities/default.json` grants only getters
  plus plugin defaults).
- Android has no per-app numeric badge API Tauri exposes; launcher dots come
  from notifications, which the chosen default (off) removes.

## Goals / Non-Goals

**Goals:**

- Default experience: zero notifications, one quiet number on the icon.
- Badge = library-wide unread count, always in step with the sidebar figure.
- Notification preserved as an opt-in setting, default off, no restart needed.
- Every badge/notification path fails silently — never an error dialog, never
  a broken refresh.

**Non-Goals:**

- No tray icon, no toast aggregation/cooldown logic (the notification is
  opt-in; frequency tuning for it is out of scope).
- No Android launcher badge (platform has none here); no per-feed badges.
- No change to what the in-app refresh panel reports.

## Decisions

**D1 — Badge number: the frontend watches `counts`, no new backend command.**
`App.vue` already owns `counts.value.unread_entries` and refreshes it after
runs, read toggles, mark-all-read, and sync apply. One `watch` on that value
drives the badge; a Rust-side emitter would have to hook every mutation path
and would duplicate a figure that is already correct in one place.
*Alternative considered:* Rust computes and pushes the badge on each
mutation — rejected: two sources of truth for one number.

**D2 — Platform dispatch in a new `src/lib/badge.ts`.**
- Android (and web/tests): no-op, guarded by the existing `isAndroid()`.
- Windows: render the number in a `<canvas>` (red disc + white digits,
  device-pixel-ratio-aware), `Image.fromPngBytes` → `setOverlayIcon`; `null`
  at zero. This needs `features = ["image-png"]` on the `tauri` crate.
- macOS / Linux: `setBadgeCount(count || null)`; **verify on a real macOS
  build** — if `set_badge_count` turns out to be a no-op there, fall back to
  `setBadgeLabel(String(count))` (same observable behavior: a number on the
  dock). The spec only promises the number, so this swap changes no
  requirement.
*Alternative considered:* render the overlay icon in Rust (ab_glyph etc.) —
rejected: pulls a font + rasterizer dependency for what canvas does in ten
lines, and the frontend already runs on every platform where the badge
exists.

**D3 — Notification gate: a device-local `app_meta` setting, mirroring
retention.** `load_refresh_notification` / `save_refresh_notification`
command pair, JSON-free (a `0`/`1` string), default off when absent —
same pattern as `load_retention`/`save_retention` and its `app_meta` key.
`App.vue` loads it at startup into a ref; `onDone` consults
`setting && !looking && newEntries > 0`. `requestNotificationPermission()`
moves from startup to the moment the toggle is switched on (the dialog is
focused then, which is exactly when a permission prompt is answerable).
*Alternative considered:* keep startup permission request — rejected: a
prompt at launch for a feature that is off by default is the very
interruption this change removes.

**D4 — Windows overlay icon content: number only, no app glyph.** The
overlay sits at the corner of the taskbar button; a bare number on a red
disc reads at 16–20 px, where anything else turns to mud. The overlay is
removed (`setOverlayIcon(null)`) whenever the badge clears, so a stale
number never lingers after everything is read.

**D5 — Settings UI: one toggle section in the existing dialog**, following
the retention section's pattern (immediate persist, report inside the
dialog, previous-value rollback on failure). The section states the default
plainly: off.

## Risks / Trade-offs

- [Windows overlay icon sizing/DPI looks wrong at some scales] → render the
  canvas at the taskbar's small-icon size × device pixel ratio; verify on
  the actual machine via a desktop screenshot of the taskbar (the one thing
  CDP cannot see).
- [macOS `set_badge_count` is a no-op] → D2 fallback to `setBadgeLabel`;
  caught by the macOS verification task.
- [Linux DEs ignore badges (GNOME historically)] → silent no-op is the
  specified behavior; the sidebar count remains the dependable report.
- [Capability permission missing → runtime reject] → add both permissions
  to `default.json`; the badge module swallows rejections anyway.
- [Badge and sidebar disagree] → both read the same `counts` ref; a test
  asserts the badge module is called with the same figure the sidebar
  renders.
- [Users who liked the old always-on notification lose it by default] →
  deliberate (that is the request); one toggle restores it, and the spec
  change documents the new default.

## Migration Plan

Behavior-only change, no schema migration: the setting key is created on
first save. Rollout: implement badge + gate + toggle together, since
shipping the default-off gate without the badge would leave desktop readers
with nothing. Existing installs simply stop notifying after upgrade —
information they can opt back into via Settings.

## Open Questions

- None that change the specs, approach, or task breakdown. The macOS badge
  API form (D2) is a verification item, not a decision: either way the dock
  shows the number the spec requires.

## What Verification Learned (desktop, CDP on the real app)

Recorded per AGENTS.md: things the implementation taught that the plan did
not know.

- **The Tauri bridge cannot be hooked from CDP.** `window.__TAURI_INTERNALS__`
  is defined by Tauri's own init script — which runs *before*
  `Page.addScriptToEvaluateOnNewDocument` sources — as a non-configurable,
  non-writable property, and `invoke` inside it is non-writable too.
  Assignments fail silently and `Object.defineProperty` throws
  `TypeError: Cannot redefine property`. What works instead: observing the
  *effects* of the call. The Windows badge path necessarily draws a canvas,
  so hooking `HTMLCanvasElement.prototype.getContext`/`toDataURL` and the
  2d-context `fillText` records exactly what the badge rendered, in order.
- **`add_feed` invoked from CDP does not reach the frontend's feed list.**
  The scheduler's `dueRefresh` iterates the loaded `feeds` ref, so a feed
  added out-of-band is invisible to it until the page reloads — an
  automatic-run test must add the feed through the UI (or reload after
  adding) or it will wait forever for a run that cannot see its target.
- **Observed badge sequence on the real app** (Windows, taskbar): initial
  `fillText "2"` → scheduler run adds an entry → `fillText "3"` → mark all
  read → *no* draw (the clear path passes `undefined` and never renders),
  sidebar figure `3` matched the drawn `3` throughout; user confirmed the
  red taskbar overlay shows `3`.
- **The taskbar is not screenshot-able while a fullscreen window covers
  it**: `CopyFromScreen` at the taskbar's rect returns the covering window's
  pixels, `PrintWindow(Shell_TrayWnd)` returns stale content, and
  `SetWindowPos(HWND_TOPMOST)` on the tray did not lift it above the
  fullscreen window in this session. The reliable check here was the human
  eye ("红色图标上有数值，3"); do not spend another loop on pixel capture
  for this machine's layout.

## What Verification Learned (Android emulator, CDP + adb)

- **The default-off scenario holds end to end**: a backgrounded
  force-refresh added two entries (9 → 11) and `dumpsys notification`
  recorded nothing for `com.mytimeline.app` — only wellbeing/systemui
  records exist on the device.
- **The permission prompt really does ride the toggle.** With the setting
  reset to off, flipping the checkbox in the Settings dialog raised
  `GrantPermissionsActivity` immediately (`mCurrentFocus` proves it); before
  that, `plugin:notification|is_permission_granted` answered `null`.
  Tapping allow made `is_permission_granted` answer `true` and
  `POST_NOTIFICATIONS: granted=true`. This is the one behavior the jsdom
  tests cannot see, and it is why task 2.2 moved the request out of startup.
- **Setting on + granted + backgrounded → the notification appears**: the
  record is `pkg=com.mytimeline.app channel=default importance=3`, title
  length 16 ("Refresh complete") and text length 11 ("1 new entry"),
  matching the run that added exactly one entry. The channel carries
  `mShowBadge=true`, so the launcher dot exists exactly when a notification
  does — none by default, which is the spec's Android scenario.
- **Out-of-band `invoke` from CDP bypasses frontend state** (same lesson as
  desktop): `save_refresh_notification` written directly is read correctly
  by the backend, but a run started out-of-band still gates on the ref the
  frontend loaded — drive the UI for gate tests, the bridge for fixtures.
