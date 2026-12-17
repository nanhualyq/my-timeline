# Tasks: fitgirl-skip-repack-updated

## 1. The FitGirl source skips repack-update notices

- [x] 1.1 Add a `NOTICE_TITLE_SUFFIX` constant (`Repack Updated`) beside
      `DIGEST_CATEGORY` in `src-tauri/src/sources/fitgirl.rs`, documented with
      the evidence from design.md (ten notices 2016 → 2026 all end with it;
      `Uncategorized` is shared with `Upcoming Repacks`, so the category cannot
      decide; the slug misses `woff-woff-woff`; the body phrase misses 2 of the
      5 stored rows), and extend the `retain` in `from_bytes` to drop entries
      whose `title` ends with it, beside the digest predicate and before the
      Screenshots relocation.
      Verify: `cd src-tauri && cargo test fitgirl` compiles and the suite
      runs.
- [x] 1.2 Add a notice item to the `fitgirl.rs` fixture — title
      `Wartales Repack Updated`, link
      `https://fitgirl-repacks.site/wartales-repack-updated-7/`, GUID
      `?p=84620`, category `Uncategorized`, body the publisher's notice
      sentence — and add tests asserting: the notice item is not stored while
      the game post and `Upcoming Repacks` are; a feed whose items are all
      notices parses successfully to zero entries (not an error); and a game
      post whose title contains `Updated` but does not end with
      `Repack Updated` (`Wartales: The Mercenaries Edition – Updated v1.0.49836
      + 10 DLCs/Bonuses`) is stored.
      Verify: `cd src-tauri && cargo test fitgirl`.
- [x] 1.3 Adjust the tests the fixture change touches — the kept-item counts
      in `entries_carry_the_publishers_identity_and_time` and
      `a_digest_post_is_not_stored_and_the_others_are`, plus any title list —
      and keep `a_feed_of_only_digest_posts_is_an_empty_collection_not_a_failure`
      alongside a new all-notices case.
      Verify: `cd src-tauri && cargo test fitgirl` is green.

## 2. Live evidence (kept out of the default run)

- [x] 2.1 Extend the `#[ignore]`d `fitgirl_live` test with the wording
      tripwire — no stored entry's title ends with `Repack Updated` — beside
      the existing digest category/title assertions, so a reworded notice is
      visible on demand without failing the default suite. Note the limit
      recorded in design.md: the five recent notices are 404 at the publisher,
      so this asserts only against whatever the live feed happens to carry.
      Verify: `cd src-tauri && cargo test fitgirl_live -- --ignored`.

## 3. Verification

- [x] 3.1 Full Rust suite green: `cd src-tauri && cargo test`.
- [x] 3.2 Frontend gates green (nothing there changed, they are the repo's
      standing gates): `npm run check` and `npm test`.
- [x] 3.3 Spec scenarios mapped: every `#### Scenario` in
      `openspec/changes/fitgirl-skip-repack-updated/specs/custom-sources/spec.md`
      has a test named below (all under `cd src-tauri && cargo test`).

  | Scenario | Test |
  | --- | --- |
  | Adding the feed | `sources::tests::a_fitgirl_feed_resolves_to_its_canonical_form`, `sources::tests::the_fitgirl_offer_is_the_url_it_resolves_to` |
  | A digest post is not stored | `sources::fitgirl::tests::a_digest_post_is_not_stored_and_the_others_are` |
  | A repack-update notice is not stored | `sources::fitgirl::tests::a_notice_is_skipped_for_its_title_ending_not_for_its_category` |
  | The title's ending decides, not the words it contains | `sources::fitgirl::tests::the_title_s_ending_decides_not_the_words_it_contains` |
  | Posts of other categories are collected as today | `sources::fitgirl::tests::the_category_decides_whether_an_item_is_stored_not_its_title`, plus the fixture's `Upcoming Repacks` item |
  | A feed of only digest posts is an empty collection, not a failure | `sources::fitgirl::tests::a_feed_of_only_digest_posts_is_an_empty_collection_not_a_failure` |
  | A feed of only repack-update notices is an empty collection, not a failure | `sources::fitgirl::tests::a_feed_of_only_repack_update_notices_is_an_empty_collection_not_a_failure` |
  | The Screenshots section sits above the download mirrors | `sources::fitgirl::tests::the_screenshots_section_moves_below_the_opening_section` |
  | The relocation leaves the row's snippet and thumbnail alone | `sources::fitgirl::tests::the_relocation_leaves_excerpt_and_cover_as_the_body_leads_with` |
  | A body with no Screenshots section is stored unchanged | `sources::fitgirl::tests::a_body_without_a_screenshots_section_is_unchanged` |
  | Collecting again adds nothing | `tests::store_reports_only_the_entries_it_added` (`fetch.rs` — identity is the publisher's GUID, unchanged by this change) |
  | A feed that cannot be read fails visibly | `sources::fitgirl::tests::non_feed_bytes_fail_with_a_message_naming_it`, `reader::tests::refresh_reports_a_failure_without_failing_the_call` |
  | The source is named among those this build provides | `sources::tests::the_unknown_source_error_names_every_source_this_build_has` |

- [x] 3.4 Real-app check over CDP on the desktop dev build
      (`WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222`):
      refresh `timeline://fitgirl/feed` and confirm the list gains only game
      posts — no `Updates Digest`, no `… Repack Updated`, no error — and that
      the five already-stored notice rows are still there, untouched (this
      change filters new collections only). The live feed currently carries no
      notice item, so the skip itself is proven by the fixture tests, not by
      this check.

      Verified 2026-12-17: `add_feed(timeline://fitgirl/feed)` on the dev
      build stored 8 entries (the feed carried 10 items: 7 game posts +
      `Upcoming Repacks`, with the two `Updates Digest` roundups skipped, no
      notice present); `refresh_feed` then reported `error: null`,
      `new_entries: 0`, `http_status: null`; the five stored notice rows in
      the release `reader.db` were read back unchanged afterwards. The dev
      process tree was stopped and the fitgirl feed removed from the dev
      `reader.db` again.
