# Tasks: settings-tabs

## 1. Tab bar and panel visibility

- [x] 1.1 Add an `activeTab` ref (default `"feeds"`) and a four-button tab bar (Feeds / Sync / Behavior / Sources) to `SettingsDialog.vue` between the title/notice and the sections; verify with `npm run check` that the component compiles.
- [x] 1.2 Bind each of the seven `<section>` elements with `v-show` to its owning tab (feeds: add feed + new folder; sync: sync document + WebDAV; behavior: refresh + retention; sources: X cookie); verify a mounted dialog still contains all seven sections in the DOM.
- [x] 1.3 Style the tab bar (single-line flex, small font, visible active state) to fit a 411 px viewport without wrapping; verified via CDP `getBoundingClientRect()` on the emulator: 411 px viewport, 379 px dialog, all four tabs on one line (y=348), 83x44 px each, inside the dialog.

## 2. Behavior wiring

- [x] 2.1 Keep `dialog-notice` above the tab bar and confirm no section-local error is produced while its owning tab is inactive; verified on the emulator by producing a dialog-level notice on the Sync tab ("Sync connection saved") and switching tabs — the notice stayed visible. The import wording in this task was exercised via the save path instead, because the native file picker is not reachable over CDP (AGENTS.md); the import summary is the same `notice` value and is covered by the unit test in 3.1.
- [x] 2.2 Confirm Escape and overlay click close the dialog from a non-default tab and that switching tabs changes no data; verify with the tests in section 3.

## 3. Tests

- [x] 3.1 Add `src/__tests__/settingsTabs.spec.ts` asserting the dialog opens on the Feeds tab showing only its sections, clicking each other tab shows its sections and hides the rest, and filled values survive a tab round-trip; verify `npm test` passes.
- [x] 3.2 Run `npm test` and `npm run check` and confirm the seven existing dialog specs pass unchanged — the regression check for the `v-show` decision; fix nothing unless a test genuinely asserts cross-tab visibility.
- [x] 3.3 Add the tab buttons to `touchTargets.spec.ts`'s checked controls with a ≥44 px assertion (per design.md D5); verify `npm test` passes.

## 4. Verification against the specs

- [x] 4.1 Verify the ADDED requirement scenarios on the emulator via CDP: default tab (Feeds, only its sections visible), tab switching replaces sections (Sync/Behavior/Sources each showed exactly their own), state survives a round-trip (typed URL intact), notice visible across tabs, Escape and overlay click each close the dialog from a non-default tab, reopening lands on Feeds again.
- [x] 4.2 Verify the four MODIFIED scenarios' new wording against the running dialog (open shows the tab bar + feed URL + folder inputs; sync controls, refresh, retention, and X sections each reachable via their tab), then run `openspec validate settings-tabs --strict` — passes.
- [x] 4.3 Update these checkboxes as work lands and record any implementation-learned design change in design.md (per AGENTS.md) — four verification findings recorded in design.md's "Implementation notes".
