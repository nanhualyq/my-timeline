# Proposal: sync-doc-slimming

## Why

The library stores the full text of the document it last uploaded in `app_meta` so a cycle can tell "nothing to send" from "must upload" — in the production library that cache is 534 KB, 7% of the whole database file, and it grows with the sync document itself, which never shrinks (starred marks are exempt from the read window and stay in the document forever). Two smaller defects surfaced while tracing it: per-document records for abandoned document URLs are never deleted (110 KB of the 534 KB is a dead URL's cache), and the "nothing to send" short-circuit also fires when the server has *lost* the document, so a missing document is not recreated until the library next changes.

## What Changes

- Store a SHA-256 fingerprint of the last uploaded document instead of its full text. The comparison semantics do not change — one comparison site in the sync cycle — but the cache becomes 32 bytes instead of the document's size. Legacy full-text values are fingerprinted on first read, so no redundant upload happens after the upgrade.
- Discard local per-document sync records (etag, baseline, uploaded fingerprint, status) for document URLs the reader is no longer configured to use, when the connection is saved and at startup. Switching documents starts fresh instead of accumulating a dead URL's records forever.
- A missing remote document is always recreated, even when the library has not changed since the last upload: the "nothing to send" short-circuit applies only when the server actually holds the document. Today that case reports "nothing changed" while the server holds nothing, until a library edit or the daily read-horizon advance changes the render.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `webdav-sync`: "A sync merges before it overwrites" gains a scenario pinning that a missing document is created even when the library is unchanged since the last upload; a new requirement states that records for retired document URLs are not kept locally.

## Impact

- **Code**: `src-tauri/src/sync.rs` (`cycle`'s unchanged branch, `store_remote_state`), `src-tauri/src/db.rs` (`remote_*` helpers switch from text to fingerprint), `db::save_sync_config` path plus a startup hook for record cleanup, new dependency `sha2`.
- **Storage**: the measured production library sheds ~534 KB immediately (the live fingerprint plus the dead URL's records); the cache no longer grows with the document.
- **No format change**: the document on the server, the sync-document specification, and other installations are untouched; the hash lives only in local `app_meta`.
- **Behavior preserved**: "A sync does no work when nothing changed" keeps working — the same texts still compare equal, now through fingerprints; a hash mismatch can only cause at most one redundant upload, never a missed one (a missing document is no longer short-circuited).
- **Non-goals**: the 404-then-recreate fix does not cover a server that returns errors mid-cycle (already reported as failure); no change to when syncs run (manual-only stays).
