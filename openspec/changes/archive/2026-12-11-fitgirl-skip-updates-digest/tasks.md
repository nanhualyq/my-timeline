# Tasks: fitgirl-skip-updates-digest

## 1. Carry the publisher's categories through the shared parse

- [x] 1.1 Add `categories: Vec<String>` to `ParsedEntry` in
      `src-tauri/src/fetch.rs`, initialise it empty in `finish_entry`, and
      populate it in `parse_feed` from feed-rs's `Entry.categories` terms
      (trimmed, empty terms dropped); update the two remaining struct literals
      (`fetch.rs` test, `sync.rs` test) with `categories: Vec::new()`.
      Verify: `cd src-tauri && cargo test` compiles and the existing suite is
      green — `EntryParts`/`finish_entry` callers (`caixin`, `douban`, `dxy`,
      `gold`) are untouched and keep empty lists by construction.
- [x] 1.2 Add a `parse_feed` fixture test asserting a feed whose item carries
      `<category><![CDATA[Updates Digest]]></category>` plus a genre category
      parses to an entry whose `categories` are those two terms, and that an
      item with no `<category>` parses to an empty list.
      Verify: `cd src-tauri && cargo test parse_` (or the enclosing module's
      test name) passes.

## 2. The FitGirl source skips `Updates Digest` items

- [x] 2.1 Rework the `fitgirl.rs` fixture to mirror the live feed: keep the
      game post, give the digest item the
      `<category><![CDATA[Updates Digest]]></category>` term, and add an
      `Upcoming Repacks` item (`Uncategorized`, no Screenshots section).
      Adjust the tests the shape change touches —
      `entries_carry_the_publishers_identity_and_time` (kept-item count) and
      `a_body_with_no_screenshots_section_is_unchanged` (now the
      upcoming-list item, still byte-for-byte as sanitised).
      Verify: `cd src-tauri && cargo test fitgirl` passes with the filter not
      yet written (the fixture is honest about what the publisher serves).
- [x] 2.2 Implement the skip in `from_bytes`: retain only entries whose
      categories do not contain the exact term `Updates Digest`, before the
      Screenshots relocation runs. Add tests asserting: the digest item's GUID
      is absent from the parsed result while the game and upcoming items are
      present; a feed whose items are all digest-category parses successfully
      to zero entries (not an error); and the kept items still get the
      relocation, excerpt and cover treatment unchanged.
      Verify: `cd src-tauri && cargo test fitgirl`.

## 3. Live evidence (kept out of the default run)

- [x] 3.1 Extend the `#[ignore]`d `fitgirl_live` test to assert that no
      collected entry carries the `Updates Digest` category while the feed
      still returns items, so taxonomy drift is visible on demand without
      failing the default suite.
      Verify: `cd src-tauri && cargo test fitgirl_live -- --ignored`.

## 4. Verification

- [x] 4.1 Full Rust suite green: `cd src-tauri && cargo test`.
- [x] 4.2 Frontend gates green (nothing there changed, they are the repo's
      standing gates): `npm run check` and `npm test`.
- [x] 4.3 Spec scenarios mapped: every `#### Scenario` in
      `openspec/changes/fitgirl-skip-updates-digest/specs/custom-sources/spec.md`
      has a test named below (all under `cd src-tauri && cargo test`).

  | Scenario | Test |
  | --- | --- |
  | Adding the feed | `sources::tests::a_fitgirl_feed_resolves_to_its_canonical_form`, `sources::tests::the_fitgirl_offer_is_the_url_it_resolves_to` |
  | A digest post is not stored | `sources::fitgirl::tests::a_digest_post_is_not_stored_and_the_others_are` |
  | Posts of other categories are collected as today | `sources::fitgirl::tests::a_digest_post_is_not_stored_and_the_others_are` (game + upcoming list kept), `sources::fitgirl::tests::the_category_decides_whether_an_item_is_stored_not_its_title` |
  | A feed of only digest posts is an empty collection, not a failure | `sources::fitgirl::tests::a_feed_of_only_digest_posts_is_an_empty_collection_not_a_failure` |
  | The Screenshots section sits above the download mirrors | `sources::fitgirl::tests::the_screenshots_section_moves_below_the_opening_section` |
  | The relocation leaves the row's snippet and thumbnail alone | `sources::fitgirl::tests::the_relocation_leaves_excerpt_and_cover_as_the_body_leads_with` |
  | A body with no Screenshots section is stored unchanged | `sources::fitgirl::tests::a_body_without_a_screenshots_section_is_unchanged` |
  | Collecting again adds nothing | `tests::store_reports_only_the_entries_it_added` (`fetch.rs` — identity is the publisher's GUID, unchanged by this change) |
  | A feed that cannot be read fails visibly | `sources::fitgirl::tests::non_feed_bytes_fail_with_a_message_naming_it`, `reader::tests::refresh_reports_a_failure_without_failing_the_call` |
  | The source is named among those this build provides | `sources::tests::the_unknown_source_error_names_every_source_this_build_has` |

  Beyond the default run, `sources::fitgirl::tests::fitgirl_live` (`--ignored`)
  exercises the add, relocation and skip scenarios against the publisher,
  carrying the category-rename tripwire recorded in design.md.

- [x] 4.4 Real-app verification over CDP (desktop dev build,
      `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222`),
      against the live feed, which carried 10 items including
      `Updates Digest for December 10, 2026`:
      `add_feed(timeline://fitgirl/feed)` reported `unread_count: 9`;
      `list_entries` for that feed returned 9 titles — the 8 game posts plus
      `Upcoming Repacks`, no digest; the rendered DOM (`.entry-title` after
      selecting the feed in the sidebar) showed the same 9 rows with the
      header count `9` and no digest row; `refresh_feed` then reported
      `new_entries: 0` with no error and the digest still absent. The dev
      process tree was stopped afterwards and the dev `reader.db` removed.
