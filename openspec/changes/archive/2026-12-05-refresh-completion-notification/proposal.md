## Why

A refresh run reports its outcome only through the in-app panel. When the run
finishes while the application is not focused — the reader switched away
mid-run, or the desktop window is visible but covered — the summary opens into
a window nobody is looking at and withdraws on its own, so the reader never
learns that new entries arrived.

## What Changes

- When a refresh run finishes while the application is not focused, report it
  as a system notification instead of (not in addition to) relying on the
  in-app panel being seen.
- The notification reports only the number of entries added by the run. A run
  that added nothing stays silent.
- Both platforms are in scope: desktop and Android. Android 13+ requests the
  notification permission at runtime; a refusal degrades to today's behavior
  (the in-app panel only).
- The in-app panel keeps working exactly as it does now; the notification is
  an additional channel for the case the panel cannot reach the reader.
- Background fetching is explicitly out of scope: the schedule still runs only
  while the application is visible (see `feed-refresh`). This change only
  covers runs that are already in flight when focus is lost.

## Capabilities

### New Capabilities

<!-- none -->

### Modified Capabilities

- `feed-refresh`: the run summary requirement gains a channel — a run that
  finishes while the application is unfocused SHALL surface its added-entry
  count as a system notification, and SHALL NOT notify when the run added no
  entries.

## Impact

- `src/App.vue`: `onDone` of the refresh runner gains a focus check
  (`document.hasFocus()` / visibility) and a notification call.
- `src-tauri/Cargo.toml`, `package.json`: new dependency on
  `tauri-plugin-notification` (official plugin, desktop + Android).
- `src-tauri/capabilities/default.json`: new `notification` permission.
- Android: runtime permission request for `POST_NOTIFICATIONS` (API 33+);
  no manifest change is needed beyond what the plugin declares.
- `openspec/specs/feed-refresh/spec.md`: delta requirement after implementation
  lands.
