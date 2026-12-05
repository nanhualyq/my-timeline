## Context

Every refresh trigger reaches one runner in `src/lib/refresh.ts`; its `onDone`
summary is handled in `App.vue`, which opens the in-app `RefreshPanel`. The
panel is the only report channel today. Two situations put the completion out
of the reader's sight: a run that crosses a focus loss (the reader switches
away mid-run; `onVisibilityChange` stops the timer but never cancels an
in-flight run), and a desktop window that is visible but covered (the timer's
guard is `document.visibilityState`, which stays `"visible"`, so runs keep
starting and finishing in an unfocused window).

The schedule still only runs while visible — background fetching is explicitly
out of scope (see proposal.md). No notification code or dependency exists in
the repository: `tauri-plugin-notification` must be added to `Cargo.toml`,
`package.json`, and `src-tauri/capabilities/default.json`.

## Goals / Non-Goals

**Goals:**

- A run that finishes unfocused reports its added-entry count through the OS
  notification layer on desktop and Android.
- Zero behavior change when the focused panel is the report.
- Permission refusal degrades to today's behavior without an error path.

**Non-Goals:**

- Background fetching, or fetching on return to focus (unchanged;
  `feed-refresh`'s visibility requirement stands).
- Notifying about failures, skips, or empty runs.
- A settings toggle for notifications.
- Clicking the notification to navigate to specific entries.

## Decisions

**Hook the notification in `onDone`, next to the existing panel logic.**
The runner's `onDone` is the single point every trigger's run passes through;
a separate hook per trigger would drift. The focus check and the
`newEntries > 0` gate live in that one handler.

**Focus test: `document.hasFocus()`, not `visibilityState`.**
They answer different questions and the spec needs "focused": a covered
desktop window is `visible` but not focused, and that is precisely the case
the panel cannot serve. `document.hasFocus()` is false for a backgrounded
Android activity too, so one predicate covers both platforms. On Android the
WebView may report focus while the activity is being backgrounded; the
in-flight completion case is not timing-critical (a notification a moment
late is still correct), so no extra activity-level signal is needed.

**Dependency: official `tauri-plugin-notification`, not a hand-rolled plugin.**
Unlike the share plugin (which exists because Android has no
`navigator.share`), OS notifications are exactly what this plugin provides on
all four platforms, including the Android `POST_NOTIFICATIONS` runtime request
and macOS notification-center integration. A hand-rolled Rust implementation
would be three platform-specific codepaths for no gain.

**Permission request timing: on application start, while focused.**
Requesting at the moment of a background completion would ask a question of an
application the reader is not looking at — on Android the request would be
silently suppressed or deferred. Requesting once at startup (Android 13+
only; the plugin no-ops elsewhere) puts the dialog in front of a focused
reader. If refused, every later notification call is skipped: the plugin's
permission check gates the call, so no error path is exercised.

**Notification content: title + added count only.**
e.g. title "Refresh complete", body "12 new entries". Failures stay in the
panel (they already keep it on screen until dismissed). Coalescing duplicate
notifications is left to the OS.

**No notification ID reuse / no interaction handling.**
Each completion posts a fresh notification; tapping it uses the platform
default (Android opens the app, desktop does nothing in scope). Entry-level
deep links are a separate feature.

## Risks / Trade-offs

- [Android OEMs (MIUI, etc.) suppress or delay notifications] → Acceptable:
  worst case is today's behavior. No mitigation.
- [Startup permission prompt may annoy] → It is one prompt, standard on
  Android 13+; refusing degrades quietly and permanently until the reader
  re-enables it in system settings.
- [`document.hasFocus()` timing edge while alt-tabbing exactly at completion]
  → Either answer (notify or not) is defensible for a boundary race; no
  mitigation needed.
- [Desktop needs a notification backend (macOS authorization, Windows toast
  activation)] → The plugin handles both; verify on a real desktop run in
  tasks rather than assuming.

## Open Questions

- None blocking. Whether the desktop window should also flash/raise on
  notification click is deferred until someone misses it.

## What Implementation Learned

Recorded per AGENTS.md: the measurements below changed the design after it was
written — specifically the focus predicate in `App.vue`'s `onDone`.

**"Not focused" cannot be one predicate on both platforms — measured on the
running apps, not assumed:**

| State | Desktop (WebView2) | Android (WebView) |
|---|---|---|
| Covered by other windows | `visible`, `hasFocus()=false` | n/a |
| Pressed to background (Home) | `hidden`, `hasFocus()=false` | `hidden`, **`hasFocus()=true`** |
| Freshly opened, before first tap | focused | `visible`, **`hasFocus()=false`** |

- A focus-only gate misses the Android background case outright: the first
  emulator run completed with `hasFocus()=true, visibilityState="hidden"` and
  would have notified nobody — the exact case the feature exists for.
- A visibility-only gate misses the desktop covered-window case: it stays
  `visible` while unfocused.
- On Android, `hasFocus()` flips to `true` only after the first tap, so reading
  focus on a visible Android window would notify a reader who is looking at
  the app.

The shipped gate is therefore platform-aware: `looking = visible &&
(isAndroid() || hasFocus())`, with the reasoning kept in a comment at the call
site. Both Android halves are covered by tests in `app.spec.ts` ("notifies on
Android in the background even though hasFocus stays true", "stays silent on
Android while visible but not yet focused").

**Verification notes (not design, but what the evidence cost):**

- `window.__TAURI_INTERNALS__.invoke` is non-writable and non-configurable in
  a Tauri webview — it cannot be wrapped for test instrumentation. Hook
  `window.Notification` instead (the plugin's injected init script defines it,
  and `sendNotification` constructs it).
- Windows toasts from the unpackaged dev build were confirmed by the user
  seeing them repeatedly; the OS-side evidence on Android is
  `adb shell dumpsys notification --noredact` (`pkg=com.mytimeline.app`,
  `android.title=Refresh complete`, `android.text=1 new entry`) plus the shade
  screenshot.
- The Android permission dialog appears at startup as designed
  (`GrantPermissionsActivity`), and the grant persists across `adb install -r`.
  `pm revoke` + a background run confirms the denied path: helper exits at the
  permission check, zero notifications, no error surfaced.
