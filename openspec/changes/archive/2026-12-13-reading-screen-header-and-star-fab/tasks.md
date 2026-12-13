# Tasks: reading-screen-header-and-star-fab

## 1. Fixed header on the narrow reading screen

- [x] 1.1 Render the entry title in `.pane-header` on the narrow layout and delete the `v-if="props.narrow"` copy inside `.content`, so exactly one title link exists in the DOM on every layout; verify with a jsdom test that narrow renders one title link and it lives in the header while wide is unchanged, both emitting `openLink` (`npm test`)
- [x] 1.2 Drop the narrow-only repositioning of the header (`order: 2`, `border-top`, compact padding) so the header is the first child of `.reading-pane` with `border-bottom` on both layouts; verify `npm run check` passes and that a CDP pass with `getBoundingClientRect()` shows the header above the article on a narrow viewport — jsdom cannot see CSS, so position is asserted only there (per AGENTS.md) — **done on the emulator: header 24–111 px, article from 111 px, at 411 px and at 320 px**
- [x] 1.3 Stop drawing the star in the header on a narrow viewport (the same `v-if="!props.narrow"` branch the read toggle already uses), keeping the header's second line to meta, menu control, and the return control or unread figure; verify with a jsdom test that the header holds no star on narrow and still holds star + read toggle on wide (`npm test`)
- [x] 1.4 Update the tests that pin today's foot bar — `narrowLayout.spec.ts`'s "reading screen foot bar" and "foot bar height for the floating notices" blocks, plus the title assertions in `leadCover` / `articleMedia` / `app` — to the header layout, and verify `npm test` is green with no assertion left describing a bar at the foot of the reading screen

## 2. The floating star control

- [x] 2.1 Render the floating control on the narrow layout only, with `aria-pressed`, an accessible name, and a click that emits `toggleStar`; verify with a jsdom test that it exists on narrow, is absent on wide, emits `toggleStar` on activation, and reflects the entry's star state (`npm test`)
- [x] 2.2 Give it a long press (`LONG_PRESS_MS`, cancelled past `DRAG_SLOP`) that emits `openMenu` without toggling the star, using an explicit "the menu owns this press" flag consumed by the next click and cleared on pointer cancel and on menu close — do not rely on the modal sheet covering the control; verify with a jsdom test that press → hold → release opens the menu and emits no `toggleStar`, and that the following plain tap still emits `toggleStar` (`npm test`)
- [x] 2.3 Keep the control clear of the notice column and the system gesture area by offsetting its bottom with `calc(1.5rem + var(--notice-stack-h, 0px))` — **not** the planned `calc(env(...) + 0.75rem + …)`: `.layout` already applies the safe-area inset to the pane, so `env()` there would count it twice (see design.md, "What implementation found"). jsdom injects no stylesheet, so the offset is asserted on the emulator instead: 48 px above the viewport bottom at rest, 132 px with an 84 px report on screen, twelve pixels clear of the report's top edge
- [x] 2.4 Make `NoticeStack` publish its own height as `--notice-stack-h` while it holds a report and remove the property when empty, mirroring the existing `--action-bar-h` mechanism; verify with a jsdom test that the property tracks the stack and that the floating control's offset follows it (`npm test`)

## 3. The action menu

- [x] 3.1 Add "Back to top" as the last item of `paneMenuItems` and handle it by calling a new `scrollToTop()` on the pane's exposed methods; verify with a jsdom test that the item is offered on narrow and wide, that choosing it scrolls the article to its first element, and that the entry, its star, and its read state are unchanged (`npm test`)
- [x] 3.2 Confirm the menu's other items are untouched — read toggle, previous/next disabled at the ends, share items only where the platform shares; verify against the existing reading-pane menu tests (`npm test`)

## 4. Offsets, targets, and cleanup

- [x] 4.1 Stop `syncActionBar` from measuring `.pane-header.narrow-header` on the reading screen, so the reading screen publishes no `--action-bar-h` and the list's bar keeps publishing; verify with a jsdom test that with the reading screen open the property is absent, that it is still published while the list is shown, and that `NoticeStack`'s offset reads the notice height instead (`npm test`)
- [x] 4.2 Add the floating control to the touch-target enforcement in `App.vue` (or give it `.touch-target`) so it presents at least 44 × 44 CSS pixels on a touch layout; verify with `touchTargets.spec.ts` and `npm run check` (`npm test`, `npm run check`)
- [x] 4.3 Remove the dead narrow-header rules and rewrite the comments that describe the reading screen's foot bar, the split title, and the `--action-bar-h` selector; verify `grep -rn "foot bar\|narrow-header" src` returns only the entry list's bar (`grep`)

## 5. Verification and bookkeeping

- [x] 5.1 Run the default set — `npm run check`, `npm test`, `cd src-tauri && cargo test` (no backend change expected) — and confirm all green
- [x] 5.2 Measure the real geometry on the emulator over CDP: header above the article, title absent from the scroll content, the floating control at least 44 × 44 at the bottom-right, clear of the notice column and the gesture inset, the header's two lines holding at 320 px, and a swipe begun outside the control still switching entries (per AGENTS.md's Android route) — **all six measured; the 320 px check found and fixed the three-line wrap (132 px → 108 px), and `Emulation.setDeviceMetricsOverride` turned out to be a no-op in Android WebView, so the widths came from `adb shell wm size`**
- [x] 5.3 Confirm the wide layout is untouched — three-column layout, header star and read toggle and previous/next steps inline, menu with the same items; verify with the existing wide-layout tests plus a CDP check on a wide window — **jsdom wide tests green; on the emulator at 1024 × 576 CSS: 260/360/404 px columns, header star + read toggle + steps + menu present, no floating control, one title in the header**
- [x] 5.4 Run `openspec validate reading-screen-header-and-star-fab --strict`, and record anything implementation learns that changes the design (the notice offset, the long-press suppression, the 320 px header) in design.md before checking this off — **valid, and all three recorded under "What implementation found"**
