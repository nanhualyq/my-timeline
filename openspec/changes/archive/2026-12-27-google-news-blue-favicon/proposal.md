## Why

`https://ssl.gstatic.com/news-static/img/favicon.ico` is a grey-backed legacy
icon; the browser tab for news.google.com shows a blue icon. The page itself
declares its icons: `<link rel="shortcut icon"
href="https://lh3.googleusercontent.com/-DR60l-K8vnyi99NZovm9HlXyZwQ85GMDxiwJWzoasZYCUrPuUM_P_4Rb7ei03j-0nRs0c4F=w48">`
(plus w16/w24/w32) and `rel="icon"` PNGs under
`https://www.gstatic.com/gnews/logo/`. The source's default icon should be the
blue one readers see in a browser.

## What Changes

- `ICON_URL` in `src-tauri/src/sources/google_news.rs` becomes
  `https://lh3.googleusercontent.com/-DR60l-K8vnyi99NZovm9HlXyZwQ85GMDxiwJWzoasZYCUrPuUM_P_4Rb7ei03j-0nRs0c4F=w48`.
- `openspec/specs/custom-sources/spec.md`: the Google News requirement and its
  icon scenario name the new URL.

## Capabilities

### Modified Capabilities

- `custom-sources`: the default icon URL of the `google.com` source changes.

## Impact

- `src-tauri/src/sources/google_news.rs` (one constant and its test).
- `openspec/specs/custom-sources/spec.md`.
- No storage change; a subscription whose icon slot already holds the older
  default keeps it until the reader clears the field.
