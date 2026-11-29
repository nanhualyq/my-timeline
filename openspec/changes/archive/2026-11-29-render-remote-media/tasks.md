## 1. One sanitizer for entry HTML

- [x] 1.1 Add `src-tauri/src/sanitize.rs`: an ammonia builder allowing `video`, `audio`, `source`, `track` and `picture` with the per-tag attribute lists from the spec, plus `srcset`/`sizes` on `img`; expose `entry_html(raw)` and the `http`→`https` rule (domain host, default port, not `localhost`) for both plain strings and `srcset` candidate lists; verify with unit tests covering: a video with a `source` child survives, `autoplay` is dropped, `javascript:` and `data:` sources are removed, `srcset` survives, an `http` image/poster/source becomes `https`, an explicit port and an IP-literal host are untouched, an `http` link target is untouched, and sanitizing twice changes nothing.
- [x] 1.2 Register the module in `src-tauri/src/lib.rs` and switch `fetch.rs`'s ingest from `ammonia::clean(&raw)` to `sanitize::entry_html(&raw)`; verify the existing `fetch` fixture test still passes and a new assertion shows a fixture video reaching the stored `content_html`.
- [x] 1.3 Route `rowdetail::resolve_url` through the same upgrade so `media:thumbnail`, `media:content`, image enclosures and the first `<img>` cover all come out `https`; verify with a `rowdetail` test asserting an `http` thumbnail and an `http` cover both come back `https`.

## 2. Repair stored rows once

- [x] 2.1 Add an idempotent pass in `src-tauri/src/db.rs`, guarded by an `app_meta` key, that rewrites `entries.content_html` and `entries.image_url` for the rows still carrying an upgradable `http` resource URL, writing a row back only when an attribute changed; call it from `init_schema`; verify with a test that a row stored with an `http` image and cover is upgraded, a second call changes nothing, a link target in the same row is left alone, and read/star state survives.
- [x] 2.2 Confirm the pass does not touch a row whose HTML carries no `http://` (no parse, no rewrite) and that it survives being run on a database created by the current schema; verify by asserting the stored bytes are identical after a second open.

## 3. Media in the reading pane

- [x] 3.1 In `src/components/ReadingPane.vue`, set `controls`, `playsinline` and `preload="metadata"` on every `video`/`audio` rendered from `content_html`, on mount and whenever the content changes; verify with a jsdom test that mounts the pane with an entry containing a `video` element and asserts the three attributes, and that they are absent from an entry without media.
- [x] 3.2 Clamp embedded media to the pane: `max-width: 100%` (and `height: auto`) for `img`, `video`, `audio` and `picture` inside `.content`; verify in real Chromium that a 534px-wide video inside a phone-width pane does not push the article into horizontal scrolling (`document.querySelector('.content').scrollWidth <= clientWidth`).

## 4. Verification

- [x] 4.1 `cd src-tauri && cargo test` and `npm test` and `npm run check` all pass.
- [x] 4.2 Verify on the Android emulator over CDP (`adb` + `evaluate`, per `AGENTS.md`) with a local fixture feed: a release-mode webview renders an `http` image only when the stored HTML carries the upgraded URL, and an entry whose content carries a `video` shows a playable element; record what the run showed in this change's `design.md`.
