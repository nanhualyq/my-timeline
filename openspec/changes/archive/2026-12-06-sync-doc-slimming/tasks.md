# Tasks: sync-doc-slimming

## 1. Fingerprint storage

- [x] 1.1 Add the `sha2` dependency to `src-tauri/Cargo.toml` and verify it builds (`cargo build`) with no other changes.
- [x] 1.2 Implement fingerprint helpers in `src-tauri/src/db.rs` for the `sync.uploaded` record: write 64 lowercase hex characters; on read, treat exactly-64-hex values as fingerprints and hash any other (legacy full-text) value — verify with `cargo test`: legacy JSON text yields the SHA-256 of that text, a stored fingerprint round-trips, and two equal texts yield equal fingerprints.

## 2. Sync cycle

- [x] 2.1 Store the fingerprint of `merged` instead of its full text in `store_remote_state` (`src-tauri/src/sync.rs`) — verify with `cargo test`: after a cycle the `app_meta` value is 64 hex characters and an unchanged library still reports "nothing changed" without a PUT (stub-server test).
- [x] 2.2 Gate the short-circuit on `!creating` so a missing document is always created — verify with `cargo test` for both sides: `Missing` + unchanged library → PUT + `created` outcome (the added spec scenario), `NotModified` + unchanged library → no PUT.
- [x] 2.3 Verify no redundant upload across the upgrade: seed a legacy full-text value, run a cycle with an unchanged library → no PUT occurs and the stored value becomes a fingerprint — verify with `cargo test`.

## 3. Retired-record cleanup

- [x] 3.1 Implement a cleanup helper in `src-tauri/src/db.rs`: load the `sync.`-prefixed keys, compare each key's URL part against the configured document URL in Rust (no `LIKE`), delete the mismatches — verify with `cargo test`: other-URL keys (including percent-encoded URLs and `sync.status.*`) are deleted, the configured URL's keys are kept.
- [x] 3.2 Run the cleanup after `save_sync_config` — verify with `cargo test`: saving a changed document URL deletes the old URL's records; saving the same server/document with different credentials keeps them; no server request is made (local-only assertion).
- [x] 3.3 Run the cleanup at application startup when a connection is configured — verify with `cargo test`: a polluted `app_meta` (dead URL records) is cleaned on setup, and an unconfigured library's records are left untouched.

## 4. Integration verification

- [x] 4.1 Full local suite green: `npm run check`, `npm test`, `cd src-tauri && cargo test`.
- [x] 4.2 Storage claim measured on a copy of the production database: after running the app once, `app_meta` holds no records for retired URLs and the uploaded record is 64 hex characters — verify with `sqlite3` queries (`SELECT key, length(value) FROM app_meta WHERE key LIKE 'sync.%'`) before and after.
