## Why

A `google.com` subscription collected from a topic page carries no icon, so the
reader has to type one into the edit dialog by hand. Google publishes a stable
favicon for its search/news branding
(`https://www.gstatic.com/images/branding/searchlogo/ico/favicon.ico`), and the
subscription should carry it without the reader doing anything.

## What Changes

- `src-tauri/src/sources/google_news.rs`: the Google News source declares that
  favicon as its default icon on every route (topic, subsection, search, top
  stories), instead of leaving it empty on the HTML route and using the
  channel logo on the RSS routes.
- `openspec/specs/custom-sources/spec.md`: the Google News requirement states
  the subscription's icon.

## Capabilities

### Modified Capabilities

- `custom-sources`: the `google.com` source's subscriptions carry a default
  icon.

## Impact

- `src-tauri/src/sources/google_news.rs`: `collect_topic` / `rss_feed` icon.
- `openspec/specs/custom-sources/spec.md`: Google News requirement text.
- Existing subscriptions with an empty icon slot pick the icon up on the next
  refresh (the store fills an empty slot, never displacing one that is set).
