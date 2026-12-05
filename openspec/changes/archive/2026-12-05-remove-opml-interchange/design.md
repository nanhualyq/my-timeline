## Context

OPML interchange spans four layers: a Rust module (`src-tauri/src/opml.rs`, parse/render over `roxmltree`) exposed as two commands (`import_opml`, `export_opml`); thin API wrappers in `src/api.ts`; a platform file layer (`src/lib/opml-file.ts`, picker → read/write through the returned reference, desktop path vs. Android document reference); and an "OPML" section in `SettingsDialog.vue`. Its capability spec is `openspec/specs/opml-interchange/spec.md`, and `openspec/specs/settings/spec.md` names the OPML controls in two requirements.

Everything OPML touches is additive on top of ordinary folder/feed records: import creates rows, export reads them. The sync document (JSON, `src-tauri/src/sync.rs` + `src/lib/sync-file.ts`) independently reimplements the same picker→text→command pattern, so the platform half is not shared code — `opml-file.ts` and `sync-file.ts` are parallel files, not a common abstraction. See proposal.md for why the capability goes.

## Goals / Non-Goals

**Goals:**

- Remove the OPML capability from the UI, the IPC surface, and the Rust codebase with no dead references left behind (`npm run check`, `npm test`, `cargo test` all green).
- Remove the `opml-interchange` capability spec and update the `settings` spec so the spec set matches the app.
- Leave sync-document import/export, WebDAV sync, and all stored data untouched.

**Non-Goals:**

- No replacement import/export format; the sync document already covers exchange between installations of this app.
- No data migration (OPML never owned data — it only read/wrote ordinary records).
- No refactor of the sync-document file layer while removing its OPML look-alike.

## Decisions

**Delete whole files rather than strip them in place.** `src-tauri/src/opml.rs`, `src/lib/opml-file.ts`, and `src/__tests__/opmlFile.spec.ts` exist only for this capability, so they are removed outright. Only `SettingsDialog.vue`, `src/api.ts`, and `src-tauri/src/lib.rs` are edited in place, because they host the feature alongside others.

**Drop `roxmltree` from `src-tauri/Cargo.toml`.** Its only consumer is `opml.rs` (verified by search); keeping an unused XML parser in a release build with `panic = "abort"` and LTO is pure weight. The `tauri-plugin-fs` entry stays — sync document reads and writes picked files through it — but its comment, which credits OPML alone, is reworded to name sync document.

**Remove `sources::is_custom_url` and its unit test.** After the removal its only callers are gone; its doc comment states outright that OPML uses it to filter an export. Alternatives considered: keep it as a general helper (rejected — code whose sole documented rationale is a deleted feature is dead code; git history preserves it), or move it (rejected — nothing needs it).

**Reword, don't delete, the OPML mentions in comments that describe surviving behavior.** `sources/mod.rs`'s module doc says a source URL is "what OPML would carry if it could" (the sentence is about URL identity — reword to drop the OPML clause), and `export_sync_document`'s doc comment says the frontend writes text "exactly as it does for OPML" (reword to reference the sync-file helper). Deleting the sentences would lose the point they make.

**Spec deltas: remove the whole capability, rework `settings` around the validator's no-scenario-drop rule.** (Learned during apply: retiring `opml-interchange`'s main spec additionally requires `retire_capabilities: true` in the change's `.openspec.yaml` — the sync workflow refuses to delete a capability's spec without that marker, and the user approved adding it.) The `opml-interchange` delta lists all four requirements under `## REMOVED Requirements` with Reason/Migration (Migration points at the sync document and states honestly that no in-app path reads a foreign OPML file anymore). In `settings`, the sidebar requirement is a plain MODIFIED (no scenario dies with OPML), but "Settings dialog hosts infrequent subscription-management actions" must lose the scenario "Import summary is reported in the Settings dialog", and `openspec validate --strict` rejects a MODIFIED block that omits a scenario the current spec still has — archive refuses to drop scenarios through MODIFIED. The sanctioned route, used by the archived `per-feed-refresh-interval` change, is `## REMOVED Requirements` (old name, Reason/Migration pointing at the successor) plus `## ADDED Requirements` under a new name — "Settings dialog hosts subscription-management actions", the same requirement minus the word "infrequent" and minus OPML — carrying every surviving scenario plus a new "No OPML controls are offered" scenario so the absence is testable rather than incidental.

**Frontend test surface: `opmlFile.spec.ts` is deleted; no other test references OPML** (verified by search across `src/__tests__`). The settings/sync tests exercise the dialog sections that remain. Verification relies on type-checking plus the existing suites rather than a new "OPML is gone" test — the absence of controls is covered by the spec scenario and by `vue-tsc` failing if a dangling handler/import remains.

## Risks / Trade-offs

- [Dangling reference (import, handler, command registration, spec mention) breaks the build or leaves a ghost feature] → `rg -i opml` over `src`, `src-tauri/src`, and `openspec/specs` after the change must return nothing except historical `openspec/changes/archive/` entries; run `npm run check`, `npm test`, `cargo test`.
- [Removing `roxmltree` breaks an indirect use] → search shows `opml.rs` as its only user; `cargo test` confirms at compile time.
- [A user mid-workflow loses their export path with no warning] → accepted: the feature is being retired deliberately; the sync document remains, and stored subscriptions are unaffected.
- [`is_custom_url` removal surprises a future custom-source change] → it is a ten-line pure function with its test; reintroducing it alongside its consumer is trivial.
- [Native file dialogs cannot be driven over CDP: the desktop smoke test's sync round-trip needed a human to click Save and then pick the exported file] → future picker-dependent smoke tests must budget for a human in the loop, or exercise the text↔Rust boundary directly (`invoke("export_sync_document")` / `invoke("import_sync_document", …)`); the picker layer itself stays covered by the jsdom suites (`syncFile.spec.ts`).

## Migration Plan

None. No schema, stored data, or IPC contract survives beyond this app's own process: the two removed commands are internal, and folders/feeds created by past imports are ordinary rows. Rollback is a revert of the change.

## Open Questions

None.
