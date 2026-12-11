## Context

See proposal.md for why. The pieces that shape the approach:

- `fitgirl.rs::from_bytes` already runs `fetch::parse_feed` and then rewrites
  each entry's `content_html` — it is the natural place for a source-level
  decision about which items become entries, before anything is stored.
- `ParsedEntry` (`fetch.rs`) carries `guid`, `title`, `link`, `content_html`,
  `excerpt`, `image_url`, `published_at` — **no categories**. The parser
  behind `parse_feed` is feed-rs 2, whose `Entry.categories` exposes each
  `<category>` term as a `String`.
- Measured on the live feed (2026-12-11): the main feed carried 10 items —
  8 game posts, `Upcoming Repacks` (`Uncategorized`), and `Updates Digest for
  December 10, 2026` (`Updates Digest`). The digest archive
  (`category/updates-digest/feed/`) showed the last 10 digests (Nov 30 → Dec
  10) with category `Updates Digest` on 10/10, title prefix `Updates Digest
  for …` on 10/10, and slug `updates-digest-for-…` on 10/10. A probe outside
  this repo parsed that archive with feed-rs 2 and printed
  `cats=["Updates Digest"]` for every item, CDATA included.
- The sync document carries folders, feeds, read/star marks, tombstones and
  settings — **not entry content** (`sync.rs::Document`). A filtered
  installation cannot be un-filtered by a peer, and a peer on an older build
  stores its own copy without affecting this one.

## Goals / Non-Goals

**Goals:**

- Drop `Updates Digest`-category items from a FitGirl collection before they
  are stored, so they never reach a list, a count, or an unread slot.
- Give sources access to the publisher's categories with the smallest possible
  change to the shared ingest path, and prove the change is behaviourally
  inert for every source that ignores it.

**Non-Goals:**

- Filtering any other post type (`Upcoming Repacks` stays — decided).
- A user-configurable rule system (keyword lists, per-feed rules, hide
  rules) — decided in favour of a built-in source rule.
- Hiding, deleting, or auto-marking digest entries already stored, and
  backfilling anything if the rule stops matching — decided: filter new
  collections only.

## Decisions

**1. The rule is the WordPress category `Updates Digest`, matched as an exact
term on a trimmed category string.**

Alternatives considered:

- *Title prefix `Updates Digest`* — no plumbing at all (the title is already
  carried), and 10/10 stable in the archive. Rejected because it keys on the
  publisher's display wording rather than their taxonomy; the category is what
  the site's own archive URL is built from, so it is the grouping the
  publisher maintains rather than a string they happen to write.
- *Link slug prefix `/updates-digest-`* — same cost and risk class as the
  title; no advantage over it.
- *Body shape (no `Screenshots` section)* — rejected: the `Upcoming Repacks`
  post has no Screenshots section either, and a game post that changed shape
  would be silently dropped.
- *Substring matching on categories* — rejected: the term is a label the
  publisher sets exactly; exact equality after trimming is simpler to reason
  about and cannot accidentally match a longer category name.

Degradation is deliberate and matches the `SECTION_HEADING` precedent in this
file: if the publisher renames or removes the category, the rule stops
matching and digests are stored again — the status quo, not a failure.

**2. Categories ride on `ParsedEntry` as `categories: Vec<String>`, populated
in `parse_feed`, empty everywhere else.**

- `parse_feed` sets the field on the entry `finish_entry` returned, so
  `EntryParts`/`finish_entry` — the shared ingest constructor used by
  `caixin`, `douban`, `dxy`, `gold` and tests — is untouched, and those paths
  keep producing empty category lists by construction.
- Only three `ParsedEntry { … }` literals exist (`finish_entry` itself, one
  `fetch.rs` test, one `sync.rs` test); each gains
  `categories: Vec::new()`. Compile errors list them — no behavioural risk.

Alternatives considered:

- *A second feed-rs parse inside `fitgirl.rs` to read categories from the same
  bytes* — works, but parses every feed twice, gives this source its own error
  surface for the same payload, and leaves the shared path blind to
  categories for the next source that needs them.
- *Parsing the RSS as HTML with `scraper` in `fitgirl.rs`* — avoids touching
  shared code but treats XML as markup soup; rejected as fragile for no gain.
- *Only a fitgirl-specific side channel (e.g. a `HashSet` returned alongside
  `ParsedFeed`)* — uglier than a field, and still a shared-path signature
  change.

**3. The filter runs in `from_bytes`, before the Screenshots relocation.**

`feed.entries.retain(…)` on the parsed feed: dropped items pay no relocation
work, and everything downstream (relocation, excerpt/cover assertions, store,
counts) sees only kept items. Identity and dedup are unaffected — a digest
stored by an older build stays one row and is simply never re-offered.

## Risks / Trade-offs

- [The publisher renames or removes the `Updates Digest` category] → digests
  are stored again, silently. Accepted: the degradation is the status quo,
  and an `#[ignore]`d live test (task 3.1) makes the drift visible on demand.
  *Learned during implementation:* that live test cannot be an assertion on
  the category alone — after the skip runs, no stored entry carries the
  category by construction, so such an assertion is vacuous. The tripwire that
  actually sees a rename is the title: the archive showed `Updates Digest
  for …` on 10/10 items, so the live test asserts no stored entry's title
  starts with `Updates Digest`, alongside the category assertion the task
  asked for.
- [A future feed-rs upgrade changes category parsing] → the fixture test in
  `fetch.rs` (CDATA `<category>` in a feed) fails first, before any FitGirl
  behaviour changes. The probe that confirmed current behaviour ran against
  feed-rs 2 exactly as this repo pins it.
- [Peers on older builds keep storing digests] → accepted: only read/star
  marks sync, so this installation's list stays filtered regardless.
- [Adding a field to a struct every source constructs] → mechanical: three
  literals, compile-checked, `cargo test` green is the gate.

## Migration Plan

None: no schema, no stored data, no UI, no sync format change. Rollback is a
revert; nothing persisted needs undoing.

## Open Questions

None — the rule choice, the scope (FitGirl only, `Updates Digest` only), and
the keep-existing-entries decision were all settled before this change was
written.
