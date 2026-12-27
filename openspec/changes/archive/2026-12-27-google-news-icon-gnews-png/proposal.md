## Why

The default icon currently points at a googleusercontent asset
(`lh3.googleusercontent.com/-DR60l-K8…=w48`), whose opaque id is an internal
identifier. news.google.com also declares `rel="icon"` PNGs under a readable,
stable-looking path — `https://www.gstatic.com/gnews/logo/google_news_<size>.png`
— the same blue Google News logo. The readable path is less likely to break.

## What Changes

- `ICON_URL` in `src-tauri/src/sources/google_news.rs` becomes
  `https://www.gstatic.com/gnews/logo/google_news_192.png`.
- `openspec/specs/custom-sources/spec.md`: the Google News requirement and its
  icon scenario name the new URL.

## Capabilities

### Modified Capabilities

- `custom-sources`: the default icon URL of the `google.com` source changes.

## Impact

- `src-tauri/src/sources/google_news.rs` (one constant and its test).
- `openspec/specs/custom-sources/spec.md`.
- No storage change; an icon slot already holding an older default keeps it
  until the reader clears the field.
