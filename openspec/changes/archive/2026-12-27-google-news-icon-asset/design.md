## Context

See proposal.md. Google News' favicon is served from its own static path
(`https://ssl.gstatic.com/news-static/img/favicon.ico`, an ICO with 16px and
32px entries, probed 200). Google Search's icon was used by mistake.

## Decisions

### D1: Google News' favicon as the single default

`ICON_URL = "https://ssl.gstatic.com/news-static/img/favicon.ico"`. It is the
icon news.google.com itself serves (a 16px and a 32px render in one file, so the
sidebar and larger rows both get a native size), and it replaces the search
logo on every route.

## Risks / Trade-offs

- The URL is Google's asset on a static host; if it moves the icon fails to load
  as any broken icon would.
- Subscriptions that already stored the search-logo icon are not rewritten: the
  store only fills an empty icon slot. A reader can clear the field in the edit
  dialog to pick the new default up on the next refresh.
