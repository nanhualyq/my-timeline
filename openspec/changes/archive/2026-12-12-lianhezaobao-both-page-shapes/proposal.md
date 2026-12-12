## Why

联合早报 serves **two mutually exclusive page shapes for one URL, chosen by
the access IP**: an Astro server-rendered list under
`data-testid="article-list"`, and a React Router streaming payload
(`[id="S:0"]` → `enqueue("…")`) carrying no article markup at all. The reader's
source parses only the first, so an installation whose fetch lands on the
legacy shape fails with `no article list` — visibly, but needlessly, when the
same articles are sitting in the payload. Two pages saved from the same URL on
the same day from two different IPs confirm both shapes are live and that they
carry the same articles (24 of 24 legacy hrefs occur among the 27 Astro cards).

## What Changes

- The `lianhezaobao` source's one collection request reads **whichever shape
  the page answers with**: the Astro list first (today's parser, unchanged),
  otherwise the legacy `S:0`/`enqueue` payload (the walk `my-rsshub`'s
  production route performs, ported to Rust), otherwise a named failure whose
  message now names both shapes it looked for.
- The fetched address becomes `https://www.zaobao.com.sg/news/china` — the
  address both captures came from and the only one where the legacy shape has
  been observed answering `200` directly; its redirect to `.com` is followed as
  today. Stored identity (guid, link, `site_url`) stays on the canonical
  `https://www.zaobao.com/…` host, so no existing entry changes.
- Entries collected from the legacy payload use what that payload states: the
  exact `timestamp` as their publication time, the `summary` as their excerpt,
  and the `thumbnail` as their cover. The Astro branch keeps today's label rule
  and carries no excerpt. The spec's "the list states no abstract" becomes
  "carries the summary the page states, when it states one".
- One identity rule across both shapes: guid = canonical address built from the
  relative href, which is byte-identical for the same article in either shape
  (verified 24/24), so an egress flip creates no second row.
- Fixtures: a second real capture, `src-tauri/testdata/lianhezaobao-china-legacy.html`
  (the legacy payload, trimmed like the existing capture), plus tests pinning
  both shapes, the cross-shape identity, the payload's field mapping, and the
  both-shapes-absent failure.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `custom-sources`: the `lianhezaobao` requirement changes from "one list
  shape, no abstract ever, one fetch address" to "one of two page shapes per
  collection, the summary the page states when it states one, fetched from the
  address that has served both" — with new scenarios for the legacy payload,
  cross-shape identity, and a failure naming both shapes.

## Impact

- `src-tauri/src/sources/lianhezaobao.rs` — fetch address, dual-shape
  parsing, legacy field mapping, failure message, tests.
- `src-tauri/testdata/` — one new fixture; existing Astro fixture unchanged.
- `src-tauri/src/fetch.rs`, `db.rs` — unchanged; `serde_json` and `scraper`
  are already dependencies and `finish_entry`/the entry upsert already provide
  sanitising, excerpt, cover and `COALESCE(published_at)` behaviour.
- No schema change, no sync-document version bump, no feed URL change:
  `timeline://lianhezaobao/china` resolves exactly as today.
- `my-rsshub` is untouched; it keeps working while its egress sees the legacy
  shape.
