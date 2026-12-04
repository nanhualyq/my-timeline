# Design: starred-waiting-placeholders

## Context

A star travels as a `MarkRecord` (`feed`, `guid`, `day`, `read`/`star` + counters) keyed by copyable identity, so it can be recorded before the entry exists — `sync_marks` is explicitly designed for that. But the Starred view is `SELECT … FROM entries WHERE is_starred = 1`, so a waiting star is invisible until a fetch materializes the entry, which for an article the feed no longer emits never happens. Two facts shape the approach:

- The document carries no headline or link, and `guid` is not a reliable URL source (it falls back to the link only when the feed omits an id; real feeds carry ids like `post-1`).
- `upsert_entry` is `ON CONFLICT(feed_id, guid) DO UPDATE` over title/link/content and does not touch `is_starred`; imports add missing feeds from the same document, so `feed_id` always resolves for a mark that arrived in that document.

The `sync-document` spec forbids entry headlines in the document — rationale: "re-acquired from each feed by every installation". This change deliberately amends that rule for star marks (see proposal.md), because a starred entry is exactly the case where re-acquisition may be impossible.

## Goals / Non-Goals

**Goals:**

- A star synced from another installation is visible immediately — headline, clickable link — with no fetch.
- The placeholder upgrades in place to the full entry when a fetch eventually returns it; no duplicate rows, no cleanup pass.
- Backward and forward compatible documents in both directions; no `doc_version` bump.
- Zero changes to list/count/pagination queries: placeholders are ordinary `entries` rows.

**Non-Goals:**

- Placeholders for read-only marks (no star).
- Any special UI for placeholders — the reading pane shows an empty body and the normal "open original" affordance.
- Deleting a placeholder when it is unstarring before any fetch has returned the entry (the accepted cost of decision [1] in exploration: the row may linger as a bodyless row until a fetch replaces it).
- Fetching a feed eagerly when a waiting star arrives.

## Decisions

### D1: Enrich the document instead of guessing or fetching

`MarkRecord` gains optional `title` and `link` (`#[serde(default, skip_serializing_if = "Option::is_none")]`). Alternatives rejected: deriving a URL from `guid` (non-URL guids are common — `fetch.rs` tests assert `guid = "post-1"`); triggering a refresh on arrival (old articles are usually no longer in the feed's output, and offline it fails outright). The spec amendment for headlines was user-approved; `link` was never on the forbidden list.

Compatibility: serde ignores unknown fields by default, so old builds read new documents (fields dropped) and new builds read old documents (fields default to `None`) — the same precedent as `Document.settings`, hence no `doc_version` bump.

### D2: Placeholders are real `entries` rows, not synthesized union rows

Rejected alternative: a `UNION` of synthetic rows in the Starred query only. Synthetic ids would break detail-by-id in the reading pane, star-toggle-by-id, and the keyset cursor (`ORDER BY COALESCE(published_at, created_at) DESC, id DESC`); every count would need its own union. As real rows, list queries, counts, pagination, sharing, and the reading pane work untouched, and the existing conflict path does the upgrade for free.

### D3: No `is_stub` flag column (exploration decision [1])

Because there is no flag, unstar does not delete the row, and no query filters anything. The accepted cost: an unstarring of a placeholder whose entry is never fetched leaves a bodyless row in that feed's list forever. This is bounded — it requires both an early unstar and a feed that never re-emits the article — and the row still carries a working headline and link.

### D4: Only star marks materialize placeholders

Read-only marks for absent entries keep today's "recorded for later" behavior; otherwise a batch "mark read" on one installation would conjure rows on another. The placeholder's `is_read` comes from the same mark (a starred mark may also carry read state), so no information is dropped.

### D5: `sync_marks` gains `title` and `link` columns

The mark must stay self-contained: entries can be cascade-deleted (feed removal), and only the mark survives by design ("A row that ever carried a star is kept forever"). Writing both at star time (`entry_mark_key` already selects from `entries`; extend it) plus a backfill `UPDATE … FROM entries` for existing star marks makes old stars export with URLs too. Export coalesces the live entry over the stored columns (a LEFT JOIN) so a re-titled entry exports fresh values; stored columns cover the placeholder/export case where no entry exists.

### D6: Merge semantics for the descriptive fields

Reuse `pick_field` with `(Option<String>, star_ctr)`: a present value beats an absent one regardless of counters (absence only means "written by an older build" — never lose information), two present values resolve by `star_ctr` with the lexicographic tie-break `pick_field` already applies, keeping merge symmetric and order-independent like every other field. `title`/`link` carry no counter of their own.

### D7: Placeholder row shape

- `title` = mark's headline; `link` = mark's link; `content_html` = `''` (NOT NULL column); `excerpt`/`image_url` = NULL.
- `published_at` = the mark's `day` (`YYYY-MM-DD`), so keyset ordering places it on the right day; when the real entry arrives, `published_at = COALESCE(excluded.published_at, entries.published_at)` upgrades it to precise time.
- `created_at` = `datetime('now')` on insert (set-once semantics preserved; the placeholder's position is anchored by `published_at` anyway).
- `is_starred` = 1, `is_read` = the mark's read value.

Materialization is idempotent (`INSERT … WHERE NOT EXISTS (entry)` / `ON CONFLICT DO NOTHING`) and runs after import; a pass after schema migration covers stars already waiting before this feature shipped. The steady-state query — waiting star marks with no entry — returns zero rows, so running it on every import is cheap.

### D8: Import summary bucketing

A star that materializes a placeholder is counted in `stars_applied` (the reader can see it now); only read-only waiting marks and stars whose feed is absent stay in `marks_recorded_for_later`. The existing "mark(s) waiting for their feed" wording of the summary remains accurate for what is left.

## Risks / Trade-offs

- [Document grows by headline + link per star] → Bounded by the star count; stars are already kept forever in the document. No bodies/excerpts/images are added.
- [Placeholder unread counts inflate feed and sidebar badges until refresh] → Inflated by exactly the entries the other device could see; they become real rows on the next refresh, and this is the visibility the change asks for.
- [Bodyless row lingers after early unstar] → Accepted in exploration decision [1]; bounded as described in D3.
- [Old document, no headline/link: placeholder has neither] → Display falls back to `guid`; the row is still listed and unstar-able. New exports always carry both (D5 backfill).
- [Merge of headline/link could break byte-identical rendering] → `marks_all` stays ordered by `(feed_url, guid)`; the fields are ordinary columns in that rendering, so determinism is unchanged. Covered by the existing "Rendering the same shared state produces the same text" requirement.
- [Placeholder's `is_read` vs later local edits] → No new interaction: `apply_marks_to_entries` after fetch and `set_starred`/read toggles already resolve through counters exactly as for real rows.
- [Star mark for a feed removed on this device] → No `feed_id`, no placeholder; mark waits as today. If the feed returns (higher-creation-counter wins over the tombstone), the next import materializes it.

## Migration Plan

1. Add `title`/`link` columns to `sync_marks` via the existing tolerant `COLUMN_MIGRATIONS` pattern (duplicate-column errors are ignored on re-run).
2. Backfill: `UPDATE sync_marks SET title/link FROM entries` for star marks whose entry exists.
3. Materialize placeholders for star marks already waiting at first open after the upgrade (idempotent, same helper as import).
4. Rollback: an older build simply ignores the two columns and the extra `MarkRecord` fields; placeholder rows are ordinary entries it can list and unstar (it just cannot re-export their headline/link).

## Open Questions

None — the spec conflicts (headline prohibition), placeholder visibility scope, and unstar behavior were resolved with the user during exploration; see proposal.md and the delta specs.

## What implementation confirmed

- **Export gating landed as `COALESCE(CASE WHEN star = 1 THEN <live entry> END, <stored copy>)`.** The live entry is preferred only while the mark currently says starred; the stored copy is exported whenever it exists, including on an unstarred mark. That last part matters: `merge` carries a present headline onto a record whose star was cleared (present beats absent, per the spec delta), and if export dropped it there, "a merged document and an exported document agree" would break for that case. Read-only marks have nothing stored, so they still export neither.
- **A refresh reports `new_entries: 0` when it upgrades a placeholder** — the row already existed, so the arrival is not counted as new. Verified live in the end-to-end run; this is correct (the entry was already listed) but is a visible difference from a first-time fetch.
- The old contract's test (`the_document_keys_by_copyable_identity_and_carries_no_content`) asserted "entry headlines are not shared" blanket-wide; it now asserts bodies are still never shared and that the headline travels on the star mark — the spec delta's carve-out, at test level.
