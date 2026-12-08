## 1. The `lianhezaobao` source's URL space

- [x] 1.1 Add `src-tauri/src/sources/lianhezaobao.rs` with `struct Lianhezaobao`
  implementing `name() = "lianhezaobao"`, `paths() = ["china"]`, and a
  `canonical_path` that trims slashes, folds case, and accepts only `china`.
  Verify: `cd src-tauri && cargo test sources` shows `timeline://lianhezaobao/china`
  resolving to itself, `timeline://LIANHEZAOBAO/China` resolving to the same
  `Resolved.url`, and `timeline://lianhezaobao/world` refused with a message
  naming `china`.
- [x] 1.2 Register the source in `sources::SOURCES` next to `GOLD` and add
  `lianhezaobao` to the tests in `sources/mod.rs` that name what this build
  provides (the unknown-source message test enumerates names by hand).
  Verify: `cargo test sources` passes, `suggestions()` contains
  `timeline://lianhezaobao/china`, and `resolve` on that offered URL leaves it
  unchanged.

## 2. Reading the list

- [x] 2.1 Capture `https://www.zaobao.com/news/china` and trim it to the article
  list — the head, nav, and foot around `data-testid="article-list"` are weight
  without meaning — into `src-tauri/testdata/lianhezaobao-china.html`, and delete
  the untrimmed `zaobao-china.tmp.html` at the repository root.
  Verify: the trimmed file still holds every `<article>` the capture had (27 at
  capture time), including at least one card with an `<img>` and one without, and
  `git status` no longer lists the root file.
- [x] 2.2 Write `parse_list(html: &str) -> Result<Vec<Card>, String>` selecting
  `[data-testid="article-list"] article` with `scraper`, mapping each card's
  `href`, `title`, image URL, and label, and distinguishing the three outcomes: no
  hook → `Err` naming what came back, a hook with no cards → an empty `Vec`, cards
  → the collection. Verify: the fixture yields the expected first address and
  title and a card without an image maps with no image; a refusal page (a `<h1>404`
  body) yields an `Err`; `<div data-testid="article-list"></div>` yields an empty
  `Vec`, not an `Err`.
- [x] 2.3 Add the upstream URL as a pure function `list_url()` so a wrong URL is
  catchable without the network. Verify: a test asserts
  `https://www.zaobao.com/news/china` verbatim.

## 3. The time rule

- [x] 3.1 Write `published_at(label: &str, address: &str) -> Option<String>`:
  the day comes from the address's `storyYYYYMMDD`; an `HH:MM` label adds that
  clock time as `+08:00` and formats RFC3339; a `M月D日` label yields the address
  day at `00:00` `+08:00`; an age label (`N分钟前`, `N小时前`), an absent label, or
  anything unrecognised yields `None`. Verify: `("18:11", "…story20261207-…")`
  gives `2026-12-07T10:11:00+00:00`, `("12月4日", "…story20261204-…")` gives
  `2026-12-04T00:00:00+00:00`, `("28分钟前", …)` gives `None`, and a test proves
  no argument makes the function consult the current clock — the same inputs at
  two different "now"s give one answer.
- [x] 3.2 Return `None` when the address carries no `storyYYYYMMDD` date, whatever
  the label says, so no date is ever invented from a clock time alone.
  Verify: `published_at("18:11", "https://www.zaobao.com/news/china/latest")` is
  `None`.

## 4. Mapping cards to entries

- [x] 4.1 Build entries through `fetch::finish_entry` with `guid` and `link` both
  the card's address resolved against `https://www.zaobao.com`, `title` from the
  card, `summary_html`, `body_html`, and `fallback_html` all empty, `declared_cover`
  from the card's image when it has one, and `published_at` from 3.1.
  Verify: a test asserts guid, link, title, `image_url == Some(the image)` for an
  image-bearing card, `image_url == None` and an empty excerpt for one without,
  and an empty `content_html`; a card taken from an inline const whose label is an
  age yields `published_at == None` end to end.
- [x] 4.2 Drop a card with no `href` rather than storing an entry with no
  identity. Verify: a fixture card without an `href` is absent from the
  collection while the rest survive.
- [x] 4.3 Title the collection `联合早报 - 中国新闻` and set `site_url` to
  `https://www.zaobao.com/news/china`. Verify: a test asserts both.

## 5. Collecting

- [x] 5.1 Implement `collect` as one `fetch::fetch_bytes` of `list_url()` followed
  by 2.2 and 4.1, so a failure names what came back and carries the response's
  status when the publisher sent one. Verify: `cargo test lianhezaobao` passes and
  `grep -n "502" src/sources/lianhezaobao.rs` returns nothing — a status is passed
  through, never replaced.
- [x] 5.2 Keep the "no list" and "empty list" outcomes distinguishable in
  `collect` itself, not only in the parser. Verify: a test over a page without the
  hook asserts the collection errors, and one over a hook with no cards asserts
  `Ok` with zero entries.

## 6. Verification in the real app

- [x] 6.1 Run both suites. Verify: `cd src-tauri && cargo test` and
  `npm run check` are green.
- [x] 6.2 In the running dev app, driven over CDP as described in `AGENTS.md`, add
  `timeline://lianhezaobao/china` and read the DOM back. Verify: the sidebar gains
  `联合早报 - 中国新闻`, the list holds the live articles, cover-bearing rows show
  their cover, and no error notice appears.
- [x] 6.3 Check the stored dates of that run. Verify:
  `select published_at, substr(COALESCE(published_at, created_at),1,10) from entries
  where feed_id = <the new feed>` shows clock-timed entries as
  `…T…+00:00` on the day their address states, and any entry whose card stated an
  age carries `published_at` of `NULL` rather than a time invented from the
  collection clock.
- [x] 6.4 In the same session, collect twice and diff the entry rows. Verify: the
  second collection adds no rows, a read mark set after the first survives the
  second, and the refresh summary reports the subscription fetched rather than
  failed.
- [x] 6.5 Open one collected article. Verify: the reading pane shows the title and
  the cover with no body text, and the row in the list shows no excerpt — the
  behavior the spec states for a list that carries no abstract.
- [x] 6.6 Remove the `https://my-rsshub-dun-one.vercel.app/lianhezaobao?token=…`
  subscription by hand and refresh. Verify: the sidebar has one 联合早报 row, the
  refresh summary names no failure, and the old subscription's 266 entries are
  gone with it.
- [x] 6.7 Re-read `design.md` against what was actually built and record anything
  the implementation learned that changes it — the real card shape, whether a
  label form outside the three observed ones appears, how a refusal reads.
  Verify: `design.md`'s Decisions and Risks agree with the code, and a change to
  the shipped behavior is written there and not only in a code comment.
