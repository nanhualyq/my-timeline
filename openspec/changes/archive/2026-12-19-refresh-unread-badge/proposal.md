# Refresh Unread Badge

## Why

Automatic refreshes report every run with a system notification, and with a
schedule running all day those notifications fire far too often to be worth
interrupting the reader — they only want to *see* whether something new
arrived, not be pinged about each arrival. The count deserves a channel the
reader consults on their own schedule: a number on the application icon, the
way WeChat badges its icon.

## What Changes

- **BREAKING** A finished refresh no longer notifies by default. The system
  notification becomes an opt-in setting ("refresh complete notification"),
  default off, persisted device-locally like the other dialog-owned settings.
- The desktop application shows the library-wide unread count as a badge on
  its taskbar / dock icon: `set_badge_count` on macOS and Linux, and a
  rendered number overlay (`set_overlay_icon`) on Windows, where the badge
  count API is unsupported. The badge mirrors the same figure as the
  sidebar's "All entries" badge, updates as entries arrive and are read, and
  clears at zero.
- Android shows no external badge (the platform and Tauri expose none here);
  with the notification setting at its default off, an Android run reports
  only through the in-app panel and the sidebar counts.
- The Settings dialog gains a section hosting the notification toggle.

## Capabilities

### New Capabilities

- `unread-badge`: the desktop shell surfaces the library-wide unread count
  as an icon badge on the window's taskbar entry / dock, kept in step with
  the library and cleared when it reaches zero; platforms without badge
  support report nothing outside the app.

### Modified Capabilities

- `feed-refresh`: the "run finishing while the reader is not looking"
  notification requirement gains a setting gate — default off, on-demand
  opt-in — instead of firing unconditionally.
- `settings`: the Settings dialog hosts the refresh-notification toggle,
  persisted immediately and reported inside the dialog.

## Impact

- `src/lib/notify.ts` — notification sending becomes conditional on the
  setting; permission request moves to the moment the setting is enabled.
- `src/App.vue` — badge updates alongside the existing global counts;
  notification call site gated.
- `src/components/SettingsDialog.vue` — new toggle section.
- `src/api.ts` + `src-tauri/src/lib.rs` + `src-tauri/src/db.rs` — load/save
  command pair for the device-local setting (`app_meta`).
- `src-tauri/capabilities` — `core:window:allow-set-badge-count` and
  `core:window:allow-set-overlay-icon` permissions.
- New `src/lib/badge.ts` — platform dispatch (count vs. overlay) and
  Windows number rendering.
- Specs: `openspec/specs/feed-refresh/spec.md`,
  `openspec/specs/settings/spec.md`, new `openspec/specs/unread-badge/spec.md`.
