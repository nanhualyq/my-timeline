# Tasks: add-fitgirl-source

## 1. Source skeleton and registration

- [x] 1.1 Create `src-tauri/src/sources/fitgirl.rs` with the `Source` impl —
      `name() = "fitgirl"`, `paths() = ["feed"]`, case-folding/trimming
      `canonical_path` — and register it in `SOURCES` in `sources/mod.rs`;
      verify with the existing `sources` tests plus a new test asserting
      `resolve("timeline://FITGIRL/Feed")` canonicalises to
      `timeline://fitgirl/feed` and `suggestions()` contains exactly
      `timeline://fitgirl/feed`
      (`cd src-tauri && cargo test sources::`).

## 2. Collection and the Screenshots relocation

- [x] 2.1 Implement `collect()` as fetch (`fetch::fetch_bytes`, no custom
      headers) plus a byte-level `from_bytes(&[u8]) -> Result<ParsedFeed,
      FetchError>` that maps `parse_feed`'s error through `FetchError::plain`;
      verify with an offline test that a fixture feed parses to entries with
      the publisher GUID as identity, and that non-feed bytes fail with a
      message naming the failure (no test reaches the network)
      (`cd src-tauri && cargo test fitgirl`).
- [x] 2.2 Implement the relocation (scraper: first heading starting with
      `Screenshots`, section bounded by the next same-or-higher-level heading,
      moved to the end of the body's opening section; no heading → unchanged)
      and verify with fixture tests covering: the section sits directly after
      the opening section and before `Download Mirrors (Direct Links)`;
      `Repack Features` and later sections keep their order; a body with no
      Screenshots heading (digest/upcoming shape) is byte-for-byte unchanged;
      and the finished entry's excerpt and cover equal those derived from the
      unreordered body (`cd src-tauri && cargo test fitgirl`).

## 3. Registry-wide expectations

- [x] 3.1 Extend `the_unknown_source_error_names_every_source_this_build_has`
      in `sources/mod.rs` to assert `fitgirl` is named, and confirm the
      registry-derived tests (offers resolve unchanged, one offer per path,
      offers match the names this build provides) pass with the new source
      (`cd src-tauri && cargo test sources::`).

## 4. Verification

- [x] 4.1 Full Rust suite green: `cd src-tauri && cargo test`.
- [x] 4.2 Live smoke test against the real feed, kept out of the default run as
      an `#[ignore]`d test that collects `https://fitgirl-repacks.site/feed/`
      once and asserts entries came back with a Screenshots section positioned
      before the download mirrors; verify by running
      `cargo test fitgirl_live -- --ignored --nocapture` explicitly.
