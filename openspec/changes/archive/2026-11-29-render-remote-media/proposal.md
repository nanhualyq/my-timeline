## Why

Entry media does not survive the trip to the reading pane: the sanitizer's default
allowlist drops `<video>` (so a feed's own trailer never appears), and feeds that
still point an `<img>` at plain `http` are invisible on Android, because a release
APK sets `usesCleartextTraffic="false"` and the platform refuses every cleartext
request the webview makes. A page whose screenshots are all `http` therefore reads
as a page with no screenshots on the phone and as normal on the desktop.

## What Changes

- Entry HTML is sanitized by one media-aware policy instead of ammonia's defaults:
  `video`, `audio`, `source`, `track` and `picture` become allowed tags with their
  own attribute allowlist, and `img` gains `srcset`/`sizes` so responsive images
  from a feed resolve instead of collapsing to a single `src`.
- Resource URLs (`img[src]`, `img[srcset]`, `source[src|srcset]`, `video[src|poster]`,
  `audio[src]`, `track[src]`) are upgraded from `http` to `https` when the host is a
  domain name reached on the default port. This is the same upgrade Chrome and
  Firefox already apply to mixed content, and it is what makes an `http` image host
  reachable from a release Android build at all. Link targets (`a[href]`) and
  non-media attributes are left as the feed wrote them.
- The same upgrade is applied to the derived row cover (`entries.image_url`), which
  is rendered outside the reading pane.
- Media elements are made usable where they are rendered: the reading pane gives
  every `video`/`audio` in an entry `controls`, `playsinline` and
  `preload="metadata"`, and clamps their width to the pane. Nothing autoplays: the
  sanitizer does not allow the `autoplay` attribute, so a trailer downloads only
  when the reader presses play.
- Entries stored before this change are repaired once, on the next open of the
  database: their stored HTML and cover URL are upgraded to `https`. The trailer of
  an entry stored earlier is not recoverable (the raw feed HTML was never kept), so
  video appears from the next refresh onwards.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `rss-reader`: the sanitization requirement gains a stated media allowlist and a
  stated URL policy (resource URLs are upgraded to `https`; links are not), and a
  new requirement states that a feed's video/audio renders in the reading pane,
  playable and without autoplaying, on every platform.

## Impact

- `src-tauri/src/sanitize.rs` (new) — the shared allowlist builder plus the
  `http`→`https` rule, so ingest and the one-time repair cannot drift.
- `src-tauri/src/fetch.rs` — entry HTML goes through `sanitize::entry_html` instead
  of `ammonia::clean`.
- `src-tauri/src/rowdetail.rs` — `resolve_url` returns the upgraded URL, covering
  `media:thumbnail`, `media:content`, enclosures and the first `<img>`.
- `src-tauri/src/db.rs` — one idempotent, `app_meta`-guarded pass upgrading stored
  `entries.content_html` and `entries.image_url`.
- `src/components/ReadingPane.vue` — media attributes and CSS for embedded media.
- Tests: `src-tauri/src/sanitize.rs` unit tests, `rowdetail` and `db` tests, and a
  reading-pane jsdom test.
- No new dependencies, no API change, no schema column change; existing databases
  are repaired in place.
