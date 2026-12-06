# Design: entry-retention

## Context

`entries` is the only unbounded table: rows are upserted per `(feed_id, guid)` on every fetch and deleted only when their feed is removed (cascade). `sync_marks` already has retention (7-day read horizon, starred rows forever) and `sync_tombstones` keeps 90 days — retention here completes the picture.

Measured on the production library (~10 days old, 38 feeds): 2171 entries, 8.1 MB file, ~200 entries/day arriving, ~0.8 MB/day file growth (~290 MB/year at that rate), 72% of the file inside `entries`, body average 1.2 KB / max 263 KB. Age spread: 86% within 30 days, 152 rows (7%) beyond 90 days, 55 rows (2.5%) beyond 1 year — the older rows are feed backfill from subscriptions. Only 1 unread, 5 starred entries (8 `star=1` marks, 64 `star=0` marks).

Constraints found in the code that shape this design:

- The DB connection is a single `Mutex<Connection>` shared with every UI command — long deletes stall the reader.
- `sync_now` is **manual only** (list control / `y` key) and only exists for configured WebDAV users, so cleanup cannot hang off the sync cycle the way `prune_marks`/`prune_tombstones` do.
- `upsert_entry` inserts when the row is absent: an entry deleted locally and still present in the feed payload comes back on the next refresh.
- Starred rows are protected twice: `prune_marks` keeps `star IS NOT NULL` marks forever, and `materialize_waiting_stars` (`WHERE m.star = 1`) re-creates a missing starred entry as an empty placeholder on every import/open.
- The list's keyset ordering already ages entries with `coalesce(published_at, created_at)`; 35 rows have NULL `published_at`.
- The frontend already tolerates a missing selected entry (`selectedEntry` is loaded through `getEntry` and every consumer null-checks).

## Goals / Non-Goals

**Goals:**

- Turn unbounded `entries` growth into a predictable steady state (at current rates: ~40 MB with 90 days, ~150 MB with 1 year).
- One rule the reader can reason about: age-based window, starred exempt, unread included, default 1 year.
- Enforcement on both sides (store-time floor + periodic prune) so the window is stable, not aspirational.
- No schema migration; the setting lives in `app_meta` like `refresh_settings`.

**Non-Goals:**

- VACUUM / `auto_vacuum` / reclaiming disk. The file stops at its high-water mark and freed pages are reused; shrinking is a separate, deliberate follow-up.
- Per-feed row caps, size-budget triggers, or stripping `content_html` while keeping rows.
- Fixing guid churn (feeds that re-issue guids duplicate articles regardless of retention).
- Any sync-document change: entries are not part of the document, and marks already tolerate a missing entry.

## Decisions

### D1: Age window, not size budget or per-feed cap

Growth is linear and measurable (0.8 MB/day), so an age window converts it into arithmetic: window × arrival rate. A size budget (e.g. "trim when > 500 MB") has an arbitrary threshold, fires only after the library is already large, and makes behavior invisible to the reader. A per-feed cap ignores age semantics (an old article stays until a newer one pushes it out) and does not bound high-volume feeds' totals.

### D2: Choices and default — 90 days / 1 year / Never, default 1 year

Decided with the reader: default-on with a generous window, because a data-deleting feature that defaults off does not solve the growth problem, and 1 year deletes only 2.5% of the measured library (backfill older than a year). "Never" is the opt-out; the default is computed on load when no choice is saved (same pattern as `RefreshSettings::default`).

### D3: Unread shares the window

One rule, testable in one path. The measured library has 1 unread row, so exempting unread would buy almost nothing while adding a second age rule; old unread entries are abandoned, not pending. The sidebar badge follows automatically because counts read the same table.

### D4: Starred entries are never deleted — hard constraint, both sides

Not only does the prune `WHERE` exclude `is_starred = 1`; it must, because deleting a starred entry is self-defeating: the star mark survives (`prune_marks` keeps `star IS NOT NULL` forever — required so another installation's older star record cannot reinstate a star the reader removed) and `materialize_waiting_stars` re-creates the row as an empty-body placeholder on the next import or open. The reader would see the entry flash back, emptied. The starred capability ("Starred view always shows all starred entries") depends on this too.

### D5: Age = `coalesce(published_at, created_at)`, with a plausibility floor

Same expression as the keyset ordering, so "what the timeline shows as old" is "what retention removes". A `published_at` before 2000-01-01 counts as absent (age from `created_at`): feeds that ship epoch-era dates would otherwise have every entry instantly over-age — refused at write time and/or pruned in a churn loop, leaving the feed permanently empty.

**Rejected: age from `created_at` alone.** Arrival time would make the floor useless against archive-shaped feeds: a pruned item re-inserted gets a fresh `created_at` and survives another full window, repeating forever. It also ages backfill by subscription date, which disagrees with the published ordering the reader sees.

The floor and the prune MUST use the identical age expression; any divergence re-creates the delete/insert churn the floor exists to prevent.

### D6: Dual-side enforcement

- **Floor** (write time): `store_feed` skips parsed entries whose age exceeds the window — the `record_read_mark` pattern already in the codebase ("left out at write time rather than pruned later"). The refresh's `new_entries` count is computed before/after stored rows, so refused entries simply report nothing.
- **Prune** (periodic): deletes existing over-age, non-starred rows.

Without the floor, an archive feed still carrying a removed item re-inserts it on the very next refresh and cleanup becomes a treadmill. With only the floor, an existing library never shrinks — hence both.

### D7: Hook — application startup and the refresh scheduler tick, not sync

`prune_marks` runs inside the sync cycle, but sync is manual and optional; relying on it would mean most installations never clean up. Cleanup runs from the Rust setup hook (covers every launch) and piggybacks on the frontend's existing minute-level scheduler tick that looks for due feeds (covers long-running sessions). The sync cycle is NOT a required trigger, though nothing prevents it from also pruning opportunistically.

### D8: Batched deletes on the shared connection

The first cleanup on an old library could remove tens of thousands of rows (a 3-year library at 200 rows/day ≈ 70k). Deleting in one transaction holds the `Mutex` the UI waits on for the whole run. Prune selects a bounded batch of ids (a few hundred to ~1000 per transaction), deletes them, releases the lock, and continues until the batch comes back empty. Tests assert eventual completeness, not batch shape.

### D9: Setting storage — `app_meta` JSON, `load`/`save` pair

Mirrors `refresh_settings`: one `app_meta` key, serde struct with `#[serde(default)]` on fields, unknown fields ignored so a future build adding options stays compatible. Options are stored as an enum (`days90` / `days365` / `never`), not a raw number, so the UI offers exactly the three spec choices.

## Risks / Trade-offs

- [Deleting data by default is irreversible] → Default window is 1 year (2.5% of the measured library on first run), starred are exempt, "Never" is one choice away, and the first cleanup's scope is documented in the change. Rollback after the fact only stops future deletion; that is inherent to the feature.
- [Feeds with wrong-but-plausible dates (e.g. 2005) have every item refused] → The pre-2000 guard covers the common epoch case. A feed shipping plausible-wrong dates looks empty after cleanup; accepted as a known limitation — the alternative (trusting dates) is the churn loop. Revisit only with evidence.
- [First cleanup jank on an old library] → Batched deletes (D8); spec requires the list and counts to stay usable, and the task list includes a test with thousands of rows.
- [An entry open in the reading pane is pruned underneath] → `selectedEntry` consumers are already null-tolerant; the pane closes/empties on next load. No crash path found; noted so the test covers it.
- [A star arriving from another installation for a pruned entry] → The placeholder materializes (empty body, title/link from the mark). This is the starred capability working as specified, not a retention failure.
- [Freelist growth means the file never shrinks] → Accepted and documented: the goal is stopping growth, not reclaiming. `PRAGMA freelist_count` behavior means freed pages are reused by subsequent fetches.

## Migration Plan

No schema change. On first run after upgrade: no saved setting → default 1 year → the prune runs its first batches at startup. Existing libraries are unaffected until that prune. Choosing "Never" immediately stops all deletion. The floor applies from the moment the build ships, so no backfill or one-shot conversion is needed.

## Open Questions

None. Batch size and tick cadence are tuning values for implementation, not design choices.
