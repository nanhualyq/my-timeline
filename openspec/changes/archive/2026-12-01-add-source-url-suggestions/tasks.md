## 1. Registry publishes its URLs

- [x] 1.1 Add `suggestions() -> Vec<String>` to `src-tauri/src/sources/mod.rs`, built from `SOURCES` as `{SCHEME}://{name}/{path}` over each source's `paths()`, with a doc comment stating why only `paths()` is offered (it is the set `canonical_path` accepts with no further segment). Verify: `cargo test` compiles and the new tests below pass.
- [x] 1.2 Test that every suggestion resolves to itself: for each URL from `suggestions()`, `resolve(url)` succeeds and returns that exact URL as its canonical form. Verify: `cd src-tauri && cargo test sources::` green.
- [x] 1.3 Test that the offers name exactly the build's sources and no path outside a source's own list: the set of hosts in `suggestions()` equals the set of `SOURCES` names, and every suggestion's path is in the offering source's `paths()`. Verify: same `cargo test` run.

## 2. Command and IPC wrapper

- [x] 2.1 Add the `list_source_urls` command to `src-tauri/src/lib.rs` (no `State`/`AppHandle` argument, no database access) and register it in `invoke_handler`. Verify: `cd src-tauri && cargo test` builds; grep shows the command in the handler list.
- [x] 2.2 Add `listSourceUrls(): Promise<string[]>` to `src/api.ts` invoking `list_source_urls` with no arguments. Verify: `npm run check` (vue-tsc) passes.

## 3. Input becomes input + datalist

- [x] 3.1 In `src/components/SettingsDialog.vue`, add a `sourceUrls` ref loaded when the dialog mounts, with a `.catch` that leaves the list empty and reports nothing, so a failed suggestion call cannot look like a broken add-feed action. Verify: `npm run check` passes.
- [x] 3.2 Put `list="add-feed-urls"` on the add-feed input, keep `type="url"`, add the `<datalist id="add-feed-urls">` with one `<option :value="url">` per candidate, and change the placeholder to `Feed or timeline:// URL…`. Verify: `npm test` green.
- [x] 3.3 Add a vitest case that mounts the dialog with the command mocked (via `mockIPC` so the real serialization is exercised) and asserts the datalist holds one option per returned URL, that the input's `list` attribute matches the datalist's id, and that an empty answer renders no options. Verify: `npm test -- settings` (or the containing spec) green.

## 4. Real-browser verification

- [x] 4.1 Against the dev desktop build over CDP, confirm the focused input offers the six candidate URLs and that picking one fills the input; confirm `timeline://bbc/zhongwen/trad` passes `type="url"` constraint validation (`input.checkValidity() === true`). Record the outcome in `design.md` under Risks / Trade-offs. Verify: CDP `Runtime.evaluate` output pasted into the change's notes.
- [x] 4.2 If an emulator is running, confirm the datalist opens on the Android WebView the same way; otherwise record that it was not checked. Verify: note in `design.md`.

## 5. Docs and wrap-up

- [x] 5.1 Run the full set: `npm run check`, `npm test`, `cd src-tauri && cargo test`. Verify: all green.
- [x] 5.2 Update this change's task checkboxes as work lands and record anything learned that changes the design in `design.md`.
