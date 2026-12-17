## Context

See proposal.md for why. The pieces that shape the approach:

- `fitgirl.rs::from_bytes` already runs `fetch::parse_feed` and then drops the
  publisher's `Updates Digest`-category items with one `retain` before the
  Screenshots relocation — a second predicate belongs in the same place, on the
  same terms.
- `ParsedEntry` carries `title` and `link`; the title is all this rule needs,
  so unlike the digest rule this change needs no plumbing in `fetch.rs`.
- Measured on this installation (2026-12-17, release DB
  `%APPDATA%/com.mytimeline.app/reader.db`, feed 48): five notice rows are
  stored from collections of 2026-12-12 → 2026-12-15 — `Surviving Mars:
  Relaunched Repack Updated`, `Persona 4 Golden Repack Updated`, `Wartales
  Repack Updated`, `Warhammer 40,000: Rogue Trader Repack Updated`,
  `Castlevania: Belmont's Curse Repack Updated` — each in the same collection
  as the real game post it announces. All five titles end with
  `Repack Updated`; their slugs are `…-repack-updated(-N)?`. The digest skip is
  demonstrably live in that build: no `Updates Digest` row has been stored
  since 2026-12-12, while the feed has carried digests on 12-13, 12-15 and
  12-16 since. So this is a second, uncovered kind of post, not a broken rule.
- Measured against the live site (2026-12-17, WordPress REST API
  `wp-json/wp/v2/posts?search="Repack Updated"`): five older notices still
  published, 2016 → 2021, every one titled `<game> Repack Updated`, every one
  filed under `categories: [1]` = `Uncategorized`. Their slugs are mostly
  `<game>-repack-updated`, but `World of Final Fantasy Repack Updated` has the
  slug `woff-woff-woff`. The category list has ten entries, of which
  `Uncategorized` (195 posts) also holds `Upcoming Repacks`, `A Call for
  Donations` and `September 3rd`.
- The five recent notices are **404 at the publisher now** (both the permalink
  and `?p=84620` answer a WordPress `Page not found`, and
  `posts?slug=…` returns `[]`): they were collected from the feed while live
  and have since been removed or hidden. The 2016–2021 notices are still
  reachable, so the wording is a long-standing publisher habit, not a
  one-week experiment — but a fresh notice cannot be fetched on demand today.

## Goals / Non-Goals

**Goals:**

- Drop `<game> Repack Updated` notice items from a FitGirl collection before
  they are stored, so they never reach a list, a count, or an unread slot.
- Keep every other item on exactly the terms it is collected today —
  game posts, the `Upcoming Repacks` list, and the digest rule unchanged.

**Non-Goals:**

- Hiding, deleting, or auto-marking notice entries already stored — decided:
  the five rows this installation holds stay (they are read), and the change
  filters new collections only, matching the digest change.
- Filtering any other post type (`A Call for Donations`, `September 3rd`,
  genre-tagged game posts) — decided: only the two known nuisance kinds are
  skipped.
- A user-configurable rule system — decided, again in favour of a built-in
  source rule.
- Making the notice posts fetchable or restoring the publisher's deleted
  pages: not this app's business.

## Decisions

**1. The rule is the title ending `Repack Updated`, matched as an exact
suffix.**

Alternatives considered:

- *WordPress category `Uncategorized`* — the notices are filed under it (REST
  probe, 5/5), and it needs no wording at all. Rejected because the site's own
  `Upcoming Repacks` post, `A Call for Donations` and `September 3rd` are
  `Uncategorized` too, and `Upcoming Repacks` is explicitly required to keep
  being collected; the category cannot separate the two without a second rule,
  at which point it buys nothing over the title.
- *Link slug containing `-repack-updated`* — matches all five stored rows and
  most of the publisher's notices, but `woff-woff-woff` proves the slug is not
  reliable (WordPress keeps a slug the publisher once chose), so it would miss
  real notices while adding a second string to maintain.
- *Body opening `This is just a notice for my subscribers`* — present on three
  of the five stored rows; `Castlevania: Belmont's Curse Repack Updated`
  carries a full game-post body and `Warhammer 40,000: Rogue Trader Repack
  Updated` an empty one, so the phrase alone misses 2/5 of the observed
  population. Rejected as incomplete.
- *Substring `Repack Updated` anywhere in the title* — rejected as strictly
  wider than the ending for no observed gain: every notice sampled (2016 →
  2026, 10 posts) ends with it, and a game title ending in it would be the
  publisher reusing the notice format for a game post, which is the thing we
  want to skip anyway. The ending is the tighter, still-complete match.

Degradation is deliberate and follows `SECTION_HEADING` in the same file: if
the publisher rewords the notices (`Repack updated`, `Repack Updated #2`),
the rule stops matching and they are stored again — the status quo, not a
failure.

**2. The rule runs beside the digest rule, in the same `retain`, before the
Screenshots relocation.**

One predicate appended to the existing `feed.entries.retain(…)`: a skipped
item pays no relocation work, and everything downstream — relocation,
excerpt/cover derivation, the store, the counts — sees only kept items. The
title is already on `ParsedEntry`, so nothing in `fetch.rs`, no other source,
and no schema changes.

**3. Already-stored notices are left alone.**

The digest change settled this (filter new collections only, no backfill) and
the user confirmed it here: the five rows are read, they carry no unread slot,
and a rule that deletes stored rows would be a new, persistent side effect the
sync document cannot represent — only read/star marks travel to peers. A peer
on an older build keeps storing notices, exactly as it keeps storing digests.

## Risks / Trade-offs

- [The publisher rewords the notices so the title no longer ends with
  `Repack Updated`] → they are stored again, silently. Accepted: the
  degradation is the status quo, and the `#[ignore]`d live test becomes the
  tripwire (task 3.2). The wording has held since 2016 across ten sampled
  posts, and the site's own Telegram channel repeats the identical sentence,
  which is the same habit on a second surface.
- [A game post's title genuinely ends with `Repack Updated`] → it would be
  skipped. Not observed in ten sampled notices or in the current feed's game
  posts, which are titled `<game> – <version> + <DLCs>`; accepted as the cost
  of a wording rule with no taxonomy to lean on.
- [The live tripwire cannot see a *fresh* notice today] → the five recent
  notices are 404 at the publisher, so a live test can only assert that no
  stored entry ends with `Repack Updated` (vacuous when the filter runs) plus
  the wording tripwire against whatever the feed carries. The fixture tests are
  what actually prove the rule; the live test only reports taxonomy/wording
  drift when a notice happens to be in the feed.
  *Learned during implementation:* the dev build's own collection of the live
  feed (2026-12-17, `add_feed` + `refresh_feed` over CDP) stored 8 of the feed's
  10 items — the two `Updates Digest` roundups skipped, no notice present, so
  the notice tripwire stayed vacuous exactly as predicted — with `error: null`
  and `new_entries: 0` on the second refresh. The fixture, not the live feed,
  is where this rule is exercised.
- [Peers on older builds keep storing notices] → accepted: only read/star
  marks sync, so this installation's list stays filtered regardless.

## Migration Plan

None: no schema, no stored data, no UI, no sync format change, and the rows
already stored are deliberately kept. Rollback is a revert; nothing persisted
needs undoing.

## Open Questions

None — the rule (title ending), the scope (FitGirl only, notices + digests),
and the keep-existing-entries decision were settled with the user before this
change was written.
