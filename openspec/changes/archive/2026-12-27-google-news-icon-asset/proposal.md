## Why

The default icon set on Google News subscriptions
(`gstatic.com/images/branding/searchlogo/ico/favicon.ico`) is Google Search's
multicolor G, not the Google News icon. Google News publishes its own favicon,
so the source should point at that.

## What Changes

- `ICON_URL` in `src-tauri/src/sources/google_news.rs` becomes Google News'
  own favicon, `https://ssl.gstatic.com/news-static/img/favicon.ico` (an ICO
  holding 16px and 32px renders).
- `openspec/specs/custom-sources/spec.md`: the Google News requirement names
  the new icon URL.

## Capabilities

### Modified Capabilities

- `custom-sources`: the default icon URL of the `google.com` source changes.

## Impact

- `src-tauri/src/sources/google_news.rs` (one constant and its tests).
- `openspec/specs/custom-sources/spec.md`.
- Existing subscriptions that picked up the previous default keep it until the
  reader clears the icon field (the store never displaces a set icon).
