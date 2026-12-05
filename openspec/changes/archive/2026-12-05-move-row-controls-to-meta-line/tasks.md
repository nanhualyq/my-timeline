## 1. Move the controls into the meta line

- [x] 1.1 In `src/components/EntryList.vue`, move the pointer-only `<button class="star">` and the `RowMenu` component from `.entry-surface` into `.entry-meta` (still inside the `v-if="!touch"` template), keeping their order star → menu, and verify `npm run check` passes and `npm test` still finds `.star` and `.row-menu-trigger` in every rendered row
- [x] 1.2 Add the right-alignment CSS (`margin-left: auto` on the star so the pair pins to the meta line's trailing edge, per design.md decision 2) and verify in a real browser that star and menu share the meta line's y-coordinate and the title's right edge now extends past the star's old x-position (headless Edge + CDP harness, 1600x1000, wide/pointer — jsdom does no layout)

## 2. Real-browser layout and interaction checks

- [x] 2.1 At the narrowest list column (900px window → 260px column) with a cover present, verify the meta line keeps the time label, star, and menu fully visible while `.entry-feed` ellipsizes (`scrollWidth > clientWidth`), and that nothing overflows the row's `overflow: hidden`
- [x] 2.2 Verify the reveal and menu behavior from the new position: hovering the row reveals the trigger, clicking it opens the panel fully inside the window for a row at the bottom of the list (the panel flips above the trigger), and Tab reaches star then menu after the body
- [x] 2.3 Verify the touch layout is untouched: at 411x914 coarse-pointer emulation, rows render no star or menu control and the meta line carries only feed, time, and the starred marker

## 3. Tests, checks, and spec sync

- [x] 3.1 Add a jsdom structure assertion in `src/__tests__/entryList.spec.ts` that `.star` and `.row-menu-trigger` are descendants of `.entry-meta` (position-independent of pixel layout), and verify `npm test` passes
- [x] 3.2 Run `npm test` and `npm run check` for the full suite, and record anything the real-browser pass learned that changes the design (a crowding behavior, a reveal quirk) in this change's `design.md`
- [x] 3.3 Verify `openspec validate move-row-controls-to-meta-line --strict` accepts the change with its spec delta
