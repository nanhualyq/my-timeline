## 1. Frontend removal

- [x] 1.1 Remove the OPML section from `src/components/SettingsDialog.vue` — the `<section class="section">` with the OPML heading and both buttons, the `doImport` / `doExport` handlers, the `opmlError` ref, the `pickOpmlText` / `pickOpmlDestination` / `writeOpmlText` / `importOpml` / `exportOpml` imports, and the `.row.opml` CSS — leaving the sync-document section and the shared `notice` untouched; verify with `npm run check` that no dangling reference remains
- [x] 1.2 Delete `src/lib/opml-file.ts` and `src/__tests__/opmlFile.spec.ts`; verify with `npm run check` that nothing still imports them
- [x] 1.3 Remove `importOpml`, `exportOpml`, and the `ImportOutcome` / `ExportOutcome` interfaces from `src/api.ts` (the sync-document types `SyncImportSummary` / `SyncExportOutcome` stay); verify with `npm run check` and `npm test` that both pass with no OPML test file

## 2. Rust removal

- [x] 2.1 Delete `src-tauri/src/opml.rs`; in `src-tauri/src/lib.rs` remove `mod opml;`, the `import_opml` and `export_opml` commands with their doc comments, and their entries in the handler list, and reword the `export_sync_document` doc comment so it no longer references OPML; verify with `cargo test` in `src-tauri/` that it compiles and passes
- [x] 2.2 In `src-tauri/Cargo.toml` drop the `roxmltree` dependency and reword the `tauri-plugin-fs` comment to credit the sync-document flow; verify with `cargo test` in `src-tauri/` that the build succeeds
- [x] 2.3 Remove `sources::is_custom_url` and its unit test from `src-tauri/src/sources/mod.rs`, and reword the module-doc sentence "what OPML would carry if it could" so the URL-identity point survives without OPML; verify with `cargo test` in `src-tauri/`

## 3. Verification

- [x] 3.1 Run `rg -i opml src src-tauri/src openspec/specs` and verify the only hits are none (the archive under `openspec/changes/archive/` is history and stays); any remaining hit in live code or specs is a task to fix, not to waive. NOTE: after the sync, `src/` and `src-tauri/src/` are fully clean; `openspec/specs/settings/spec.md` retains three lines that name OPML only to forbid it ("The dialog SHALL NOT offer OPML import or export" and the delta-mandated "No OPML controls are offered" scenario) — they cannot be removed without deleting the specified behavior the delta requires
- [x] 3.2 Run the full gate — `npm run check`, `npm test`, `cd src-tauri && cargo test` — and verify all three pass
- [x] 3.3 Smoke-test the real app over CDP (desktop `npm run dev` with `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222`, or the Android route from AGENTS.md): open the Settings dialog, verify it shows the feed input, folder input, sync-document controls, and sync section with no OPML heading or buttons, and that import/export sync document still works end to end
- [x] 3.4 Run `openspec validate remove-opml-interchange --strict` and verify the change validates
