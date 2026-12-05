## Why

OPML import/export is no longer wanted: the app's portable exchange format is the sync document, and maintaining a second interchange path (file pickers, merge logic, source-omission rules, tests) costs code and spec surface without serving a user need.

## What Changes

- **BREAKING**: Remove the OPML section (Import OPML / Export OPML) from the Settings dialog; the capability's entry point disappears from the UI.
- Remove the frontend OPML layer: `src/lib/opml-file.ts` (picker/read/write helpers) and its test `src/__tests__/opmlFile.spec.ts`.
- Remove the `importOpml` / `exportOpml` API functions and their `ImportOutcome` / `ExportOutcome` types from `src/api.ts`.
- Remove the Rust side: `src-tauri/src/opml.rs`, the `import_opml` / `export_opml` commands and their registration in `src-tauri/src/lib.rs`, and the now-unused `roxmltree` dependency.
- Retire the `opml-interchange` capability: its spec is removed entirely.
- Update the `settings` capability: the dialog contents and sidebar requirements no longer name OPML.
- Keep everything OPML removal does *not* touch: sync-document import/export, WebDAV sync, and the `tauri-plugin-fs` dependency (the sync-document flow still reads and writes picked files through it).

## Capabilities

### New Capabilities

<!-- none -->

### Modified Capabilities

- `opml-interchange`: the entire capability is removed — every requirement (import, merge-only behavior, no-fetch guarantee, export) is retired.
- `settings`: the Settings dialog no longer offers OPML import/export; requirement text and scenarios that name OPML controls are updated accordingly.

## Impact

- **Frontend**: `src/components/SettingsDialog.vue` (OPML section, handlers, error state, styles), `src/lib/opml-file.ts`, `src/api.ts`, `src/__tests__/opmlFile.spec.ts`.
- **Rust**: `src-tauri/src/opml.rs` (deleted), `src-tauri/src/lib.rs` (module, two commands, registration), `src-tauri/Cargo.toml` (`roxmltree` dropped; the `tauri-plugin-fs` comment is reworded since sync document also relies on it).
- **Specs**: `openspec/specs/opml-interchange/spec.md` removed on sync; `openspec/specs/settings/spec.md` edited on sync.
- **Data**: no migration — OPML only ever read/wrote the same folder and feed records the app already stores; deleting the feature leaves stored subscriptions untouched.
