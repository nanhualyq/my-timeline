# Design: settings-tabs

## Context

`src/components/SettingsDialog.vue` (~760 lines) renders seven sections in one
scrollable column inside a `min(26rem, 100vw - 2rem)` dialog that already
scrolls internally by design (mobile-shell requires it). All section state
(`config`, `schedule`, `retention`, `xCookie`, …) lives in the component's
`setup` — sections are presentational — and every `load*` call runs in
`onMounted` regardless of visibility. Seven spec files mount the component and
locate sections by text or class (`.find(s => s.text().includes("X timeline"))`,
`.dialog-status`, `.schedule-switch`). See proposal.md for motivation and
`specs/settings/spec.md` for the behavior contract.

## Goals / Non-Goals

**Goals:**

- Group the seven sections into four tabs without changing any section's
  behavior, state, or loaded data.
- Keep the existing test suite green with no edits (hidden panels stay
  mounted).
- Fit the tab bar on a 411 px-wide phone viewport on one line.

**Non-Goals:**

- No `role="tablist"` / roving tabindex / arrow-key navigation (explicit
  decision: plain buttons).
- No persistence of the last-selected tab.
- No lazy-loading of section state; no change to what loads on dialog open.
- No restructuring of sections across tabs beyond the four groups decided in
  exploration.

## Decisions

**D1: Four tabs — Feeds / Sync / Behavior / Sources.**
Mapping: Feeds = add feed + new folder; Sync = sync-document import/export +
WebDAV; Behavior = refresh switch + retention; Sources = X cookie. "Sources" is
deliberately named as a home for future source credentials rather than "X",
which would need renaming when a second source gets a credential section.

**D2: `v-show` for inactive panels, not `v-if`.**
Alternatives considered: (a) `v-if` — cleaner DOM, but unmounts sections so
~7 spec files need `switchTab(...)` steps before their assertions, and any
future test must know tab ownership; (b) `v-show` — hidden panels stay
mounted, tests pass untouched, tab switches are instant, and state already
lives in the parent so nothing is lost. Hidden inputs are `display: none`,
which removes them from layout and the accessibility tree. The duplicate
`name="retention"` radio group concern does not arise: only one radio group
exists, it is merely hidden.

**D3: `activeTab` ref, default `"feeds"`, reset in `onMounted` (or on open).**
The dialog component is mounted fresh per open (it is conditionally rendered
by `App.vue`), so a plain `ref("feeds")` already resets every open; no extra
reset logic unless the component turns out to be kept alive. Plain `<button>`
elements with a `.active` class (and `aria-pressed` if trivially added) — no
tab roles, per decision.

**D4: Notice stays above the tab bar.**
`dialog-notice` (sync-import summary) is dialog-level and renders between the
title and the tabs, so it is visible from every tab — no
jump-to-owning-tab machinery. Section-local errors (`addError`, `syncError`,
`statusLine`) are only produced while the owning tab is active, so they are
visible by construction.

**D5: Tab bar styling.**
Horizontal flex row, one line, small font (consistent with the dialog's
0.7–0.85 rem scale), buttons with a visible active state (border/background
change). Hit area ≥ the touch-target size `touchTargets.spec.ts` enforces; the
tab buttons join that spec's checked set (task 3.3).

## Risks / Trade-offs

- [Tab bar wraps or overflows at 411 px] → keep labels short ("Feeds", "Sync",
  "Behavior", "Sources"), `flex-wrap: nowrap` with small padding/font; verify
  on the emulator via CDP `getBoundingClientRect()`, not a screenshot.
- [`v-show` leaves hidden inputs in the DOM] → `display: none` excludes them
  from layout, tab order, and a11y tree; risk is limited to code that queries
  the DOM globally (none found — tests scope queries to the wrapper).
- [Spec scenarios weakened by tab indirection] → the delta rewords only the
  four scenarios that assumed "open dialog ⇒ everything visible"; all other
  scenarios keep their original wording.
- [Tests asserting on `.dialog-error` visibility could match a hidden
  section's error] → errors are only set from the active tab and cleared with
  the same flows as today; if a cross-tab assertion turns out flaky, the fix
  is asserting on the owning section, not changing visibility semantics.

## Migration Plan

Single-PR UI change; no data, API, or schema migration. Rollback = revert the
commit; no persisted format is introduced (the last-tab decision was explicitly
rejected, so nothing is stored).

## Open Questions

None. The one deferrable item — whether tab buttons join
`touchTargets.spec.ts`'s checked set — is resolved as **yes** (task 3.3).

## Implementation notes (learned during verification)

1. **`test-utils`' `isVisible()` cannot see `v-show` in this suite.** Vitest's
   default `mount` target is detached from the document (`element.isConnected`
   is `false`), and jsdom's `getComputedStyle` answers `""` for detached
   elements — so `isVisible()` never reports a `v-show`-hidden panel as hidden.
   The suite never noticed before because everything else hides with `v-if`
   (a comment node, which it does detect). `settingsTabs.spec.ts` therefore
   asserts the inline `display: none` that `v-show` writes, in a helper with
   the reason documented. (Attaching with `attachTo: document.body` would also
   fix it, but that would change how every dialog test mounts.)
2. **The emulator build needs `ANDROID_SDK_ROOT` unset.** This machine has
   `ANDROID_SDK_ROOT` set at the *Machine* level to the real SDK while
   `scripts/android-dev.sh` exports `ANDROID_HOME` to the shadow SDK; Gradle
   refuses two different SDK paths (`Could not determine the dependencies of
   task ':app:compileX86_64DebugJavaWithJavac'`). The verification runs used
   `env -u ANDROID_SDK_ROOT npm run android:dev:shim`. Unrelated to this
   change's code — a candidate fix belongs in the script, not here.
3. **CDP expressions that use `setTimeout` hang while another activity covers
   the app.** A system permission dialog (`GrantPermissionsActivity`) left
   MainActivity paused pauses WebView timers, so an awaited expression never
   settles and the debug call times out with no reply. Dismissing the overlay
   activity (`adb shell input keyevent KEYCODE_BACK`) restores timers.
   Synchronous evaluations are unaffected.
4. **Task 2.1's import-based check was exercised via the save path.** The
   sync-import summary needs the native file picker, which is not reachable
   over CDP (AGENTS.md); "Sync connection saved" is the same dialog-level
   `notice` value and was verified across tabs on the emulator, while the
   import summary itself is covered by the unit test in `settingsTabs.spec.ts`.
