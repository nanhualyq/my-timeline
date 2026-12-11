# Proposal: fitgirl-skip-updates-digest

## Why

The FitGirl subscription is diluted by the site's `Updates Digest` posts:
daily roundups of game-update download links that carry no value to the
reader, yet occupy unread slots in the list every time they are published.
The publisher files them under its own WordPress category `Updates Digest`
(the archive lives at `category/updates-digest/`), so the source can drop
them where they are collected instead of the reader marking them away by
hand.

## What Changes

- The FitGirl source drops feed items whose WordPress category includes
  `Updates Digest` at collection time: they are never stored, never counted,
  and never appear in any list. Items of any other category — including the
  `Upcoming Repacks` post, which is `Uncategorized` — are collected as today.
- `ParsedEntry` gains a `categories` field carrying the `<category>` terms
  the feed parser already reads (verified against the live feed with feed-rs
  2), so a source can decide on the publisher's own taxonomy. The field is
  additive: every other source constructs entries with no categories and is
  behaviourally unchanged.
- Digest posts already stored stay stored: this change filters new
  collections only, with no backfill and no deletion of existing rows.
- Accepted consequence: an installation running an older build still stores
  digests locally; only read/star marks travel through sync, so a filtered
  installation is never un-filtered by a sync peer.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `custom-sources`: the FitGirl source requirement gains the collection-time
  skip rule for `Updates Digest`-category items — which items a collection
  stores, what a feed consisting only of such items reports, and that other
  posts (the upcoming list included) are unaffected.

## Impact

- `src-tauri/src/sources/fitgirl.rs` — filter in `from_bytes`, plus fixture
  tests (the fixture already carries a digest item).
- `src-tauri/src/fetch.rs` — `ParsedEntry.categories` populated by
  `parse_feed`; construction sites in `finish_entry`, `douban.rs`, `dxy.rs`,
  `gold.rs`, and the `fetch.rs` / `sync.rs` test fixtures gain an empty
  categories list.
- No database schema change, no UI change, no change to refresh, retention,
  or sync: the filter runs before storage, on one source only.
- Tests: Rust unit tests in `fitgirl.rs` and `fetch.rs`; `cargo test` and
  `npm test` stay green.
