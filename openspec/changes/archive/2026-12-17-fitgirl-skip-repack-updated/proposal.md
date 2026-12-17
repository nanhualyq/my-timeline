# Proposal: fitgirl-skip-repack-updated

## Why

The FitGirl subscription is still diluted by a second kind of post the
`Updates Digest` rule does not catch: the publisher's `… Repack Updated`
notices, short "this is just a notice for my subscribers about freshly
updated X repack" posts that duplicate a game post already in the list.
Measured on this installation (2026-12-17): five of them are stored from
collections of 2026-12-12 → 2026-12-15, each sitting beside the real game
post it announces (`Wartales Repack Updated` next to `Wartales: The
Mercenaries Edition – v1.0.49836 + 10 DLCs/Bonuses`). The digest skip is live
and working — no `Updates Digest` row has been stored since 2026-12-12 — so
these slipped through a different rule, and the reader keeps meeting them.

## What Changes

- The FitGirl source also drops feed items whose title ends with
  `Repack Updated` at collection time: never stored, never counted, never in
  any list, and never reported as a failure or as a collection that found
  nothing.
- Game posts, the `Upcoming Repacks` list, and `Updates Digest` roundups
  behave exactly as they do today; the digest rule is untouched.
- Notice posts already stored stay stored: this change filters new
  collections only — no backfill, no deletion of existing rows (the five rows
  this installation already holds are left alone, and they are read).
- Accepted consequence: an installation running an older build still stores
  these notices; only read/star marks travel through sync, so a filtered
  installation is never un-filtered by a sync peer.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `custom-sources`: the FitGirl source requirement gains the collection-time
  skip rule for items whose title ends with `Repack Updated` — which items a
  collection stores, what a feed consisting only of such items reports, and
  that other posts (the upcoming list included) are unaffected.

## Impact

- `src-tauri/src/sources/fitgirl.rs` — one more predicate in the `retain` in
  `from_bytes`, fixture tests (the fixture gains a notice item), and the
  `#[ignore]`d live test's tripwire.
- No `ParsedEntry` / `fetch.rs` change: the title is already carried, so this
  rule needs no new plumbing.
- No database schema change, no UI change, no change to refresh, retention,
  or sync: the filter runs before storage, on one source only.
- Tests: Rust unit tests in `fitgirl.rs`; `cargo test` and `npm test` stay
  green.
