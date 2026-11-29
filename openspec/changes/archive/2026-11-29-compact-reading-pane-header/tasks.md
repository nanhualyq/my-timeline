## 1. Reading pane markup

- [x] 1.1 In `src/components/ReadingPane.vue`, wrap the lead slot (narrow back control / unread figure) in a `.pane-lead` element and record in that wrapper's comment that it is the header's first grid cell on a narrow layout; verify with `npm test` that `src/__tests__/touchTargets.spec.ts` (`.back`, `.pane-unread`) and `src/__tests__/narrowLayout.spec.ts` still pass unchanged.
- [x] 1.2 Render `.pane-title` as `<a :href="entry.link" target="_blank" rel="noopener noreferrer" @click.prevent="emit('openLink', entry.link)">` when `entry.link` is set, and as plain text otherwise; delete the `Open original` anchor; verify with a new `src/__tests__/touchGestures.spec.ts` case that activating the title calls the mocked `openUrl` with the entry's link and leaves the pane on that entry.
- [x] 1.3 Replace the `Mark read`/`Mark unread` button with `<button class="icon-toggle read-toggle" :class="{ 'touch-target': props.touch }" :aria-label="entry.is_read ? 'Mark entry unread' : 'Mark entry read'">` holding the inline `eye` (read) or `eye-off` (unread) SVG, marked `aria-hidden="true"`, with `fill="none"` and `stroke="currentColor"`; verify with a new case that the accessible name flips and the entry's read state toggles through `toggleRead`.
- [x] 1.4 Give the star the same `icon-toggle` treatment (no border/background) while keeping `.star-toggle`'s gold accent when starred; verify with the existing `src/__tests__/touchGestures.spec.ts` star cases plus a check that both pane controls still carry the `touch-target` class on a touch layout (`npm test`).

## 2. Header layout and styling

- [x] 2.1 Restyle `.pane-header` for the wide layout as a single flex row: `.pane-lead` (auto), `.pane-meta` (`flex: 1; min-width: 0`), `.pane-actions` (auto), and give the title link the pane's text colour with an underline only on hover/focus so it still reads as a heading; verify in a real Chromium (`npm run dev:web` + headless Edge, or CDP) that the title and both icons share the first line and no text-labelled control remains.
- [x] 2.2 Replace `.narrow-header`'s wrap rules with the three-column grid from `design.md` (`.pane-meta { display: contents }`, title spanning row 1, lead/`.pane-sub`/`.pane-actions` on row 2, `.pane-sub` truncated with an ellipsis), and delete the superseded `.narrow-header .pane-meta` flex rule; verify at a 411 px viewport that the header is at most two text lines tall with the icons on the meta line.
- [x] 2.3 Add the `.icon-toggle` styles (borderless, small padding, hover/active background, `:focus-visible` ring, SVG sized to the star's optical weight) and drop the now-dead `.btn` styling that only the removed controls used; verify by checking both toggles render at the star's visual weight in the same Chromium session and that the keyboard focus ring is visible on Tab.
- [x] 2.4 Drop the `.pane-actions .btn` selector from the unscoped touch-sizing rule in `src/App.vue` and confirm `.pane-header button` still sizes both toggles; verify on the emulator (`npm run android:dev:shim`, or build + `adb install`) that each icon's tappable area is at least 44 by 44 CSS px, read from the DOM via CDP rather than from a screenshot.

## 3. Test updates

- [x] 3.1 Update the two `src/__tests__/touchGestures.spec.ts` cases that assert the pane's text contains "Mark unread" to assert the read toggle's `aria-label` instead; verify `npm test` passes.
- [x] 3.2 Add cases covering the title link (link present with the entry's URL, plain text for an entry without one, activating it opens externally and stays on the entry) and the pane containing no control labelled "Open original", "Mark read", or "Mark unread"; verify `npm test`.
- [x] 3.3 Add a `src/__tests__/touchTargets.spec.ts` case asserting both pane toggles carry `touch-target` on a touch layout and that the read toggle's accessible name states its action; verify `npm test`.

## 4. Verification and records

- [x] 4.1 Run `npm run check` and `npm test`; verify both are clean.
- [x] 4.2 Check the layout at a phone width and a desktop width in a real Chromium, confirming the narrow header is two lines, the wide header is one row plus the meta line, and the article starts higher than before (compare the header's `getBoundingClientRect().height` before and after); record the measured numbers in `design.md`.
- [x] 4.3 Confirm the keyboard paths are unaffected (`m`, `s`, `o`, `J`/`K`) by running the existing keyboard suites, and that `o` opens the same URL the title now carries; verify `npm test`.
