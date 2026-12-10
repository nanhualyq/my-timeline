## 1. Refusal messages carry what the endpoint said

- [x] 1.1 In `src-tauri/src/fetch.rs`, make `fetch_bytes` append the response
      body to a non-2xx message (whitespace-collapsed, first 200 characters,
      exactly as `post_json` does) and add a test asserting the message still
      starts with `HTTP 404` and contains the body text — verify with
      `cd src-tauri && cargo test fetch`.
- [x] 1.2 Confirm no other source's assertions broke from the longer message —
      verify with `cd src-tauri && cargo test` (the one exact-equality message
      assertion lives on `post_json` with an empty body and must stay green).

## 2. One usable quote is a reading

- [x] 2.1 In `src-tauri/src/sources/gold.rs`, change `collect_from` to fetch
      both quotes into their own results — attempting the second request even
      when the first refused — and to succeed when at least one quote is
      usable; verify with a new test where the USD route 404s and the CNY
      route answers, asserting one entry is stored and no error is returned.
- [x] 2.2 Add the mirror test where the CNY route refuses and the USD route
      answers, asserting one entry is stored with only the dollar figure —
      verify with `cargo test gold`.
- [x] 2.3 Compose `entry`/`feed` from optional quotes so each figure appears
      only when its quote exists, both-quotes output staying byte-identical to
      today's title and body — verify with the existing title/body tests plus
      new USD-only (`金价 $3781.38/盎司`) and CNY-only (`金价 815.8 元/克`)
      assertions.
- [x] 2.4 Treat an answered-but-unusable quote (wrong currency, unreadable
      stamp, missing price, body that is not an answer) as answered nothing:
      add a test where one route returns a quote in the wrong currency and the
      other answers, asserting the entry carries only the good quote's figure —
      verify with `cargo test gold`.
- [x] 2.5 Keep a total failure loud: when both routes refuse, assert the
      failure message names what each request came back with, including the
      provider's body (`Symbol not found`), and that no collection row is
      recorded — verify with `cargo test gold`.

## 3. Identity follows the quote the reading came from

- [x] 3.1 Key a degraded entry by the answering quote's `updatedAt`, USD
      preferred when both answer: add tests asserting
      `timeline://gold-price/new/<stamp>` for the USD-only and the CNY-only
      direction — verify with `cargo test gold`.
- [x] 3.2 Add the fill-in test: an entry stored from the USD quote alone at
      `08:41:48Z`, then collected again with both quotes at the same stamp,
      gains the gram figure in place with read state preserved and no second
      row — verify with `cargo test gold`.

## 4. Documentation and verification

- [x] 4.1 Rewrite the `gold.rs` module docs, which today state that two
      requests are both required and that a half answer is a failure, so they
      describe the per-quote rule and why the provider warranted it (measured
      2026-12-10) — verify by reading the file.
- [x] 4.2 Run the full suite — `cd src-tauri && cargo test`, `npm run check`,
      `npm test` — and confirm all three are green.
- [x] 4.3 Run the live contract check explicitly —
      `cd src-tauri && cargo test gold_live -- --ignored` — and record in this
      change's `design.md` anything it learns that differs from the plan.
- [x] 4.4 Check the change's task checkboxes off as work lands, per AGENTS.md.
