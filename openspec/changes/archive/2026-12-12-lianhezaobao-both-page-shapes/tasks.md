## 1. Fixtures

- [x] 1.1 Create `src-tauri/testdata/lianhezaobao-china-legacy.html` by trimming the user's saved `1.html` to the `<div hidden id="S:0">…</div>` payload plus the minimal shell needed to select it (ad/analytics markup dropped); verify it contains exactly one `id="S:0"` and one `enqueue(`, and that its inner JSON still decodes to the 24-article array (a scratch parse or the first test of group 2)
- [x] 1.2 Cross-check `2.html` against the existing `src-tauri/testdata/lianhezaobao-china.html` (same shape: `data-testid="article-list"`, 27 cards, no `enqueue(`) and keep the existing fixture; verify `grep` shows `2.html` adds no shape the tests do not already cover
- [x] 1.3 Remove the two working copies `1.html` and `2.html` from the repo root once the fixture is extracted; verify `git status` shows them as untracked/absent and the fixture in `src-tauri/testdata/` as the only new capture

## 2. The legacy payload parser

- [x] 2.1 Implement payload extraction — select the script under `[id="S:0"]`, find `enqueue("`, scan to the closing quote honouring `\\` escapes, JSON-parse the literal to the inner text, `serde_json`-parse it to an array; verify with a test against the fixture that the array has 214 elements and a decoded first-article `href` of `/news/china/story20261212-10144278`
- [x] 2.2 Implement the index-map walk (find `articles`, its next element lists the article object indices, keys are `_N` → `data[N]`, values are indices → `data[v]`, keep objects with both `id` and `title`); verify with a test that the fixture yields 24 articles including an `item_type: "video"` one, and that a malformed array yields a named payload failure rather than a panic
- [x] 2.3 Map payload articles to entries — guid/link = `https://www.zaobao.com` + relative href, `published_at` from the epoch `timestamp`, excerpt from `summary`, cover from `thumbnail`, fields not stated omitted; verify with a test asserting the first entry's guid, its `2026-12-12T07:04:37+00:00` publication time, a non-empty summary, and a `cassette.sphdigital.com.sg` cover

## 3. One collection, two shapes

- [x] 3.1 Give `from_bytes` a fixed order — article-list cards, else the `S:0`/`enqueue` payload, else the existing named failure with its message now naming both shapes; verify with three tests: the Astro fixture still parses to 27 cards, the legacy fixture parses to 24 entries, and a page carrying neither fails with a message containing both shape names (and no status, as today)
- [x] 3.2 Switch the fetched address to `https://www.zaobao.com.sg/news/china` while keeping guid/link/`site_url` on `https://www.zaobao.com/news/china`; verify by updating and running `the_upstream_url_is_the_published_one` and `the_channel_is_named_as_the_replaced_subscription_named_it`, confirming redirects are followed (`fetch::fetch_bytes` returns the final URL — note in a comment why the address changed)
- [x] 3.3 Add the cross-shape identity test: the same relative href present in both fixtures produces byte-identical guids from both branches, so a shape flip cannot create a second row; verify the test fails if either branch changes its host or path rule

## 4. Verification

- [x] 4.1 `cd src-tauri && cargo test` passes with the whole suite green (no test reaches the network)
- [x] 4.2 Run the live test on demand — `cargo test lianhezaobao_live -- --ignored` — and record which shape this egress answered with, asserting only "entries exist, all on the canonical host"
- [x] 4.3 Verify in the real app per AGENTS.md (dev build + CDP): add `timeline://lianhezaobao/china`, refresh once, and confirm the subscription collects with no error and rows carry cover/summary according to the shape collected
- [x] 4.4 Record anything implementation learned that changes the design (a payload quirk, a redirect behaviour) in this change's `design.md` under a "Measured during implementation" section, per AGENTS.md
