# Proposal: starred-waiting-placeholders

## Why

A star synced from another installation is recorded in `sync_marks` before the entry it refers to has been fetched, so it is invisible: the Starred view queries `entries`, and no row exists yet. The reader on the receiving installation sees a star count that does not match the list, and the starred article stays unreachable until a refresh happens to return it — which for older articles may never happen. The sync document cannot fix this today because it carries no headline or link for an entry, and those cannot be re-acquired locally once the feed stops emitting the article.

## What Changes

- Star marks in the sync document gain the entry's headline and link (optional fields, backward compatible with documents and installations that lack them). Bodies, excerpts, cover images, and timestamps remain excluded.
- The local `sync_marks` table gains `title` and `link` columns so a mark stays self-contained even after its entry is gone; existing star marks are backfilled from the local entries.
- On import, a star mark whose entry does not exist locally materializes a placeholder entry row (headline, link, empty body, `is_starred` from the mark, read state from the same mark, `published_at` from the mark's day) instead of waiting invisibly.
- Placeholder rows are ordinary `entries` rows: they appear in the Starred view, All entries, their feed's list, and the sidebar counts with no query changes, and the existing `upsert_entry` conflict path upgrades a placeholder in place to the full entry when a later fetch returns it — no cleanup logic is needed.
- Waiting read-only marks (no star) do not materialize placeholders; they keep today's behavior of applying when the entry arrives.
- The `sync-document` specification is amended: the "no entry headlines" rule gains a carve-out for star marks, since the rule's rationale — content is re-acquired from the feed by every installation — does not hold for starred entries that a feed may never emit again.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `sync-document`: star marks may carry the entry's headline and link; a waiting star mark becomes a visible placeholder entry on import rather than remaining invisible until a fetch.
- `entry-starring`: the Starred view lists a starred entry as a placeholder as soon as the star arrives from sync, even before the entry itself has been fetched, and the placeholder becomes the real entry when it is fetched.

## Impact

- `src-tauri/src/db.rs`: `sync_marks` schema (+2 columns, migration), `record_star_mark` / `entry_mark_key` write title and link, backfill of existing star marks, placeholder materialization helper, `upsert_entry` clears nothing (no flag column is used).
- `src-tauri/src/sync.rs`: `MarkRecord` gains `title` / `link`; export reads them (coalescing the live entry), import materializes placeholders for unmatched star marks, merge resolves the new descriptive fields symmetrically.
- Specs: delta files for `sync-document` and `entry-starring`.
- Tests: Rust side (export/import/merge/placeholder/upsert-upgrade), frontend unaffected — no component or query changes are expected.
- No `doc_version` bump: optional fields with serde defaults follow the precedent of `settings`.
