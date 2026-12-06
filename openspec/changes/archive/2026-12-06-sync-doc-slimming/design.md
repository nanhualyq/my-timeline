# Design: sync-doc-slimming

## Context

See proposal.md for motivation. The mechanics this design builds on:

- `cycle()` in `src-tauri/src/sync.rs` reads `sync.uploaded.<document_url>` at entry, and after rendering `merged` (the canonical JSON of the current library) decides `unchanged = (merged == remote) || (merged == uploaded)`. `unchanged` skips the PUT; either way `store_remote_state` writes etag + baseline counter + the **full merged text** back into `app_meta`.
- The full text is needed because the baseline counter alone cannot decide "nothing to send": `project()` advances the read horizon and prunes marks *without* raising the counter, so the render changes while the counter does not. The spec pins this ("rendering the same shared state produces the same text") precisely to make the text comparison exact.
- Measured on the production library: `app_meta` = 549 KB of the 8.1 MB file (7%), of which `sync.uploaded.…/timeline/…` = 424 KB (live) and `sync.uploaded.…/lyq/…` = 110 KB (dead: last status 403 on 2026-11-28, connection since re-pointed). Three `sync.status.*` keys exist, one for a `http://0.0.0.123` test URL. Keys are `sync.{etag,baseline,uploaded,status}.<document_url>` — per-URL by design ("a reader who points the settings at a different document must not inherit the previous one's version"), but nothing ever deletes an old URL's keys.
- The document itself grows monotonically: the 7-day window currently holds 1394 marks, and starred marks (67 rows ever starred vs 5 currently starred) never leave the document.
- The missing-document hole: `GetOutcome::Missing` yields `remote = None, creating = true`. If the library is unchanged since the last upload, `merged == uploaded` holds, the short-circuit fires, `etag = None` is stored, and the cycle reports "nothing changed" **while the server holds nothing**. It self-heals only when the render next differs — a library edit, or the UTC-day rollover that advances the read horizon — so the worst case is roughly a day of a document the server does not have.

## Goals / Non-Goals

**Goals:**

- The last-uploaded cache is O(1) in the document's size (32 bytes), permanently.
- Zero redundant uploads across the upgrade (legacy text is usable as-is for comparison).
- No local records survive for a document URL the reader is no longer configured for.
- A missing remote document is recreated on the very next cycle, whatever the library's state.

**Non-Goals:**

- Changing when syncs run (manual-only stays, per "A sync runs only when the reader asks for one").
- Changing the document format, the sync-document spec, or any other installation's behavior — the fingerprint lives only in local `app_meta`.
- Replacing the text comparison with the counter/baseline (rejected in D1).
- Reclaiming the freed space: no VACUUM; freed pages go to the freelist, consistent with entry-retention's non-goal.

## Decisions

### D1: SHA-256 fingerprint of the last uploaded text, via `sha2`

Alternatives considered:

- **Keep storing the text** — the status quo, the problem itself.
- **Compare counters instead** (baseline vs `current_counter`) — rejected: the render changes without a counter change (horizon advance prunes marks), so a counter match does not imply identical text; suppressing that upload would leave the server holding unpruned marks indefinitely. The spec's byte-identical-render requirement exists to make a *text* comparison exact; a fingerprint preserves that contract.
- **Fast non-crypto hash (xxhash, `DefaultHasher`)** — rejected on direction of failure: a collision suppresses a *needed* upload, which is the direction the codebase treats as losing work ("being wrong in that direction loses work"). `DefaultHasher` is also unspecified across Rust releases. Accidental collision probability is negligible either way; the principled choice is the one whose failure mode is "at most one redundant upload".
- **Store the etag the server returned for our PUT** — rejected: it fingerprints the *old* upload but cannot be compared against a *freshly rendered* document; the whole point is comparing a new render to the last upload.

`sha2` is a new dependency: pure Rust, no system libraries, widely used. The fingerprint is stored as 64 lowercase hex characters.

### D2: Legacy values migrate in place — no migration pass, no redundant upload

A legacy `sync.uploaded` value *is* the exact text that was last uploaded, so `sha256(legacy_text)` equals `sha256(merged)` whenever the library is unchanged. Rule: if the stored value parses as exactly 64 hex characters it is a fingerprint; otherwise it is legacy text and becomes a fingerprint. The rewrite happens in the configured prune that runs at application startup and on every settings save — not at the next sync's read, because sync never runs on its own ("A sync runs only when the reader asks for one"), so waiting for a read would leave the 424 KB in place for a reader who does not sync. Either path is self-terminating, needs no one-shot migration, and costs no redundant upload. (A legacy value that happens to be 64 hex chars would be misread as a fingerprint — the consequence is one redundant upload, the safe direction.)

### D3: The comparison itself does not change

`unchanged = (merged == remote_text) || (fingerprint(merged) == stored_fingerprint)`. The remote side stays a full-text comparison: it arrives from the network within the cycle and is never stored. Only the stored side shrinks. Every outcome of "A sync does no work when nothing changed" is preserved: identical texts produce identical fingerprints.

### D4: The missing document never short-circuits

The `unchanged` branch becomes `!creating && (...)`. `Missing` (`creating = true`) therefore always falls through to `put_document(..., etag = None)` and reports `created`. `NotModified` (`creating = false`) keeps short-circuiting as before — the server demonstrably holds our document there. Alternative considered: skipping the comparison earlier for `creating`; equivalent, but folding it into `unchanged` keeps one decision point. This is what makes the added spec scenario pass: "nothing changed" is no longer reportable while the server holds nothing.

### D5: Retired-record cleanup is read-and-filter in Rust, at save and startup

- Trigger 1: `save_sync_config` — after a save, delete `sync.*` keys whose URL part differs from the now-configured document URL. Saving the same coordinates (credentials change) deletes nothing, preserving status and pending state (spec scenario).
- Trigger 2: application startup when a connection is configured — catches pollution already present (the measured library's dead 110 KB URL) without waiting for the reader to re-save.
- No cleanup while unconfigured: a temporarily disabled connection keeps its records, so re-pointing at the same URL later resumes its status and pending state instead of claiming "never synced".
- Matching is done by loading the handful of `sync.`-prefixed keys and comparing the URL suffix **in Rust**, not with `LIKE` — document URLs may contain `%` (percent-encoding) and `_`, which are LIKE metacharacters; a pattern built from a user-controlled URL would be wrong or unsafe. Rows are few (one per URL ever configured), so loading them is free.
- The cleanup is local-only: no request to the server, so it does not violate "Saving the connection does not sync".

### D6: Status rows for retired URLs go with the rest

`last_status` already reads only the configured URL's status, so deleting other URLs' status rows changes no visible statement; the fresh URL correctly reads as "never synced" (existing requirement). The `http://0.0.0.123`-style leftovers are removed by the same filter.

## Risks / Trade-offs

- [Fingerprint mismatch causes a redundant upload] → Bounded to one PUT: mismatch → upload → store the new fingerprint. Sources of mismatch are covered: legacy values (D2), algorithm stability (sha2 is fixed), concurrent edits mid-upload (conservative by design, per the baseline comment).
- [A collision would suppress a needed upload] → SHA-256; treated as negligible. The design deliberately did not choose a weaker hash whose failure direction is losing work.
- [Switching back to an abandoned URL starts fresh] → Full GET (no etag), pending reads as "never synced", one upload on first cycle. Accepted: correctness and storage hygiene over resuming stale state; the spec's never-synced scenario pins the display.
- [Deleting status of a URL the reader might re-enter] → Status is only ever shown for the configured URL; nothing visible is lost while configured elsewhere.
- [Freed `app_meta` pages do not shrink the file] → Consistent with the no-VACUUM stance; the pages are reused by subsequent writes, so the file stops growing.

## Migration Plan

No schema change. On first run after upgrade: startup cleanup removes the dead URL's records (−110 KB in the measured library) and rewrites the configured URL's legacy uploaded text as its fingerprint (−424 KB), both before any window opens. Rollback is a downgrade to the old build, which would read the stored fingerprint as text once and re-upload — harmless, since the fingerprint comparison simply fails and the document is rewritten.

## Open Questions

None. The batch/trigger placement is fixed by the spec scenarios; hash choice and migration path are decided above.
