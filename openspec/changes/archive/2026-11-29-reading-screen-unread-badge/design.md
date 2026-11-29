## Context

See proposal.md — Why. Constraints that shape the approach, all observed in the current code:

- The narrow layout is driven by `src/lib/viewport.ts` (`NARROW_MAX_WIDTH = 800`, plus a coarse-pointer variant at 1024) and reaches components as the `narrow` prop. `ReadingPane.vue` currently renders `.back` (a `touch-target` button, `aria-label="Back to entry list"`) when `narrow` is true, and emits `close`.
- Desktop windows cannot reach the narrow layout today: `src-tauri/tauri.conf.json` sets `"minWidth": 900`, above the 800 breakpoint. The narrow layout in practice is Android (and the web build in a browser window), which is why a visible back control is the only route back there — the system back action already closes the reading screen through `src/lib/back-stack.ts`.
- Per-selection unread figures already exist in the frontend with no new IPC: `feeds[]` and `folders[]` carry `unread_count`, and `counts` (`EntryCounts`) carries the library-wide `unread_entries`. All of them are refreshed by `refreshCounts()`, which `applyRead`, `applyReadSilently`, `applyBatchRead` and `toggleStar` already call, so the figure drops as entries become read.
- The Starred selection has no unread concept: `EntryList` hides the "Unread" filter for it (`unreadFilterAvailable = selection.kind !== 'starred'`) and `activeView()` forces `all` for it.
- The Android predicate is currently inlined twice, as `/Android/i.test(navigator.userAgent)`, in `src/lib/opml-file.ts` and `src/lib/sync-file.ts`.
- jsdom tests report a non-Android user agent, and existing suites stub it with `vi.stubGlobal("navigator", { userAgent })`.

## Goals / Non-Goals

**Goals:**

- Give the reading screen's top-left corner information instead of a duplicated control, without adding a round trip.
- Keep the corner's contract honest: the badge always describes the selection behind the screen, and the back control appears exactly where no system back action exists.

**Non-Goals:**

- Changing how the system back action unwinds the narrow layout (`back-stack.ts`, `closeTopLayer` in `App.vue`).
- Adding an unread count for the Starred selection, or a backend `count_entries` variant per feed with a starred filter.
- Making the badge tappable, or turning it into a navigation affordance.
- Reworking the header's other controls (prev/next steps, star, open original, read toggle).

## Decisions

**Derive the figure in `App.vue`, not in the pane.** A `selectionUnread` computed maps the selection to the data already held: `feed` → that feed's `unread_count`, `folder` → that folder's aggregated `unread_count`, `all` → `counts.unread_entries`, `starred` → `null` (no figure). Alternatives: (a) call `countEntries("unread", scope)` on every open — an extra round trip per entry and a source of truth that can lag behind a mark-read write; (b) count unread among loaded rows — wrong as soon as the list is longer than one page, which is the normal case. The sidebar figure is also what the reader just looked at, so the badge confirms rather than contradicts it.

**Pass it down as props; the component keeps no platform knowledge.** `ReadingPane` gains `unread: number | null` and `hasSystemBack: boolean` (naming to be settled at implementation), beside the existing `narrow`/`touch`. The arrow renders on `narrow && !hasSystemBack`, keeping the component pure and every case reachable from a jsdom test. Alternative rejected: `ReadingPane` importing a platform check directly — it would make the component's rendering depend on the ambient user agent, which the existing prop-driven design deliberately avoids (and which would need `vi.stubGlobal` in every test that touches the pane).

**One shared Android predicate.** Add `src/lib/platform.ts` exporting `isAndroid(userAgent?: string)` and use it in `App.vue`, `opml-file.ts`, and `sync-file.ts`. Three copies of the same regex is how the three drift apart later; the predicate is pure, so the two existing picker suites (`opmlFile.spec.ts`, `syncFile.spec.ts`) already cover the behaviour it must preserve. Alternative considered: leave the duplicates and add a third in `App.vue` — cheaper now, but it makes the "does this platform have a back button" question a per-caller guess.

**Absent, not zero.** With nothing unread the badge is not rendered at all, matching how the sidebar hides its badges at zero and how the badge's absence means "nothing left to do". A visible `0 unread` would be permanent furniture on a fully-read library and would occupy the header space the arrow gave up.

**Plain text, no live region.** The badge is a `<span>`/`<p>` with a descriptive `aria-label` (e.g. `12 unread entries in this feed`), not a `role="status"`: the figure changes on every swipe, and a live region would announce each one over the article. It must not be a `<button>`, carry `tabindex`, or sit in a touch-target class, so the "not a control" requirement is structural rather than behavioural.

**Same slot, not a new row.** The badge takes the back control's position at the start of `.pane-header`, before `.pane-steps`, which is the layout the reader's sketch assumed. No new wrapping rules are needed: `.narrow-header` already wraps and gives `.pane-meta` the flexible column, so the badge only needs to shrink and stay on one line (`flex-shrink: 0`, muted `0.85rem` text like `.pane-sub`).

## Risks / Trade-offs

- **A half-visible consequence of dropping the arrow:** a reader who does not know the back gesture exists loses their only cue. Mitigated by the platform button being present on every Android device (3-button, 2-button and gesture navigation all expose it) and by the reading screen's swipe-to-next-entry steps remaining, which is the movement the screen teaches.
- **The badge can briefly lag a mark-read write.** `refreshCounts()` is awaited after `setRead`, so the badge updates one round trip after the entry opens; a stale "12 unread" for a moment is acceptable, and the same lag already applies to the sidebar. If it proves visible, patch the figure optimistically in `applyRead` instead of adding a second data source.
- **`selectionUnread` returns 0 while `feeds`/`folders` are still loading**, which hides the badge on a cold start for a feed scope. Acceptable: the list itself is empty then, and the figure appears with the first `refresh_counts` reply.
- **`minWidth: 900` means the desktop branch of `hasSystemBack` is unreachable in shipping desktop builds.** It exists for the web build and for any future window sizing; it must not be mistaken for dead code and deleted, so the reason lives in a code comment.
- **Consolidating the Android predicate touches the OPML and sync pickers**, which are covered by their own tests but were previously independent. Low risk (pure refactor with identical semantics), verified by running both suites.

## Decision added during implementation: the Android back action gets a real bridge

The emulator run for task 4.2 disproved the premise this change borrows from `mobile-shell`: on Android the system back action finished the activity instead of closing a layer, for an open dialog, the drawer, and the reading screen alike. Two measurements locate it, and both are outside the frontend:

- `src-tauri/gen/android/.../generated/TauriActivity.kt` (auto-generated, not to be hand-edited) sets `override val handleBackNavigation: Boolean = false`, so Wry never registers the callback that would call `webView.goBack()`. Back therefore fell through to the Activity's default finish.
- Overriding that flag back to `true` from `MainActivity.kt` registered the callback, but its `canGoBack()` branch logged `canGoBack=false` while the page's `history.length` was 2 — this WebView (Chromium 141 on API 37) does not expose `pushState` entries to `canGoBack()`. Even a hash navigation left it false, and setting a hash reloaded the document. So `history`-based forwarding cannot work in this environment at all; the `popstate` half of `back-stack.ts` is correct and simply never fired.

The bridge that replaces it: `MainActivity` registers its own `OnBackPressedCallback`, calls `evaluateJavascript` into the page, and finishes only when the page says it had nothing to close. The page side (`src/lib/android-back.ts`, installed by `App.vue`) is the existing `openLayers`/`closeTopLayer` pair answering true or false. Alternatives rejected: patching the generated `TauriActivity.kt` (it is regenerated, and `handleBackNavigation=true` does not work anyway); a community back-button plugin (still needs the same page-side contract); making the reading screen push a real navigation entry (changes the URL the app is served from, and hash navigation reloads the page here).

Consequences worth knowing:

- `MainActivity.kt` walks the activity's view tree to find the WebView, because `WryActivity.setWebView` stores it privately with no getter. The walk finds exactly one WebView (verified on the emulator).
- The native side compares the JS result against the string `"true"`, so the bridge must return a JS boolean, not a truthy string — documented in `android-back.ts`.
- This fixes every layer, not only the reading screen, which is what the `mobile-shell` spec already requires ("Back navigation unwinds the narrow layout") and what this change's "return control follows the platform's back action" requirement assumes.

## What the emulator showed

Measured on the default AVD (411 x 914 CSS px, Chromium 141 / API 37), driven over CDP against a debug APK built from this change, with a local fixture feed served through `adb reverse`:

- **The arrow is gone and the figure took its place.** `.back` absent, `.pane-unread` present with `textContent` `"3 unread"` and `aria-label="3 unread entries in this list"`, element `<p>`, no `tabindex`.
- **It tracks reads.** Opening entries across a session moved it 12 → 11 → 10 → … and the sidebar's "Badge Fixture" badge then read the same number the screen had just shown (3), so the two sources agree by construction.
- **The header's first band is unchanged.** `.pane-unread` measured 60 x 44 at y=36 — the same box as `.pane-steps` (88 x 44 at y=36) — so the two share a centre line; `.pane-header` is still 144 px tall in the same three wrapped bands as before this change, and the figure does not wrap (a `min-height` of 44 px on the label is what makes its box match the step buttons; it is layout only, not a hit target).
- **Back unwinds one layer per press with the new bridge:** reading screen → list with the entry as its selected row (`active` row "Fix entry 2"), drawer → closed, settings dialog with the drawer behind it → dialog closed and drawer left open, and a further press at the top level left the app for the launcher.
