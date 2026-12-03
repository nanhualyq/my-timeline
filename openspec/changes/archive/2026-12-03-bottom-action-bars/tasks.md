# Tasks: bottom-action-bars

## 1. Entry list bottom bar (narrow)

- [x] 1.1 Move the list header block (drawer toggle, All/Unread tabs, batch mark-read, sync control) to the foot of `.entry-list` on the narrow layout, leaving the list flush to the top; verify with a jsdom test that on narrow all four controls render inside the bottom bar and no header row precedes the list, while the wide layout is unchanged (`npm test`)
- [x] 1.2 Hide the progress footer ("N / M entries viewed") on narrow while keeping it on wide; verify with a jsdom test asserting the footer is absent on narrow and present on wide (`npm test`)
- [x] 1.3 Confirm pull-to-refresh still fires when the list starts at the top (handlers are on the list element, not the header); verify by an existing touch-gesture test still passing and, if coverage is missing, a component test that a pull gesture on the list emits the refresh intent (`npm test`)

## 2. Reading screen split (narrow)

- [x] 2.1 Render the entry title as the first element of the scrolling article on narrow (single DOM copy via layout branch, both branches emitting `openLink`); verify with a jsdom test that narrow renders exactly one title link inside the scroll content and wide renders it in the header, each activating `openLink` (`npm test`)
- [x] 2.2 Turn the header's remaining second line (unread figure or return control, feed and publication time, star, action-menu control) into the fixed foot bar on narrow; verify with a jsdom test that those controls render in the bar on narrow, that no fixed header precedes the article, and that the wide header still holds title + meta + toggles (`npm test`)
- [x] 2.3 Verify menu contents are unchanged: the ⋮ menu still offers read toggle, previous/next, and share actions, with unavailable ends disabled; verify against the existing reading-pane menu tests (`npm test`)

## 3. Floating overlays clear the bars

- [x] 3.1 Publish the active bar's height as a CSS custom property from a `ResizeObserver` in `App.vue` and offset `UndoBar` and `NoticeStack` above it; verify with a jsdom test that the overlays' bottom offset includes the published bar height and falls back to today's value when the property is unset (`npm test`)
- [x] 3.2 Confirm `TouchMenu` still covers the bars as a modal and the system-back unwinding order is unchanged; verify by the existing back-navigation tests passing (`npm test`)

## 4. Touch targets and style cleanup

- [x] 4.1 Re-point the touch-target enforcement selectors in `App.vue` (currently `.list-header button, .pane-header button`) at the new bar classes and remove the narrow-header grid/wrap rules replaced by bar layout; verify `npm run check` passes and no stale `.narrow-header` rules remain (`npm run check`, `grep`)
- [x] 4.2 Measure real geometry on the emulator: every bar control ≥ 44×44 CSS px, list flush to the top, title scrolling with the article, bar fixed while the article scrolls, overlays above the bar, safe-area insets honored; verify via CDP `getBoundingClientRect()` queries against a debug build (per AGENTS.md Android route)

## 5. Verification and bookkeeping

- [x] 5.1 Run the default verification set — `cargo test` (no backend change expected), `npm test`, `npm run check` — and confirm all green
- [x] 5.2 Re-check the wide layout is untouched: three-column layout, header controls, sticky reading header; verify with the existing wide-layout tests plus a CDP check on a wide window if available
- [x] 5.3 Run `openspec validate bottom-action-bars --strict` and confirm the change validates; record any implementation-learned design changes in design.md before checking this off
