## Context

See proposal.md. The icon URLs come from news.google.com's own `<head>`
(probed 2026-12-27): `rel="shortcut icon"` at
`lh3.googleusercontent.com/-DR60l-K8…=w{16,24,32,48}` and `rel="icon"` PNGs at
`gstatic.com/gnews/logo/google_news_{40,58,60,80,87,120,152,167,180,192,512,1024}.png`.
Both are the blue Google News logo; both answer 200 with
`Cross-Origin-Resource-Policy: cross-origin`.

## Decisions

### D1: the declared shortcut icon at w48

`ICON_URL = "https://lh3.googleusercontent.com/-DR60l-K8vnyi99NZovm9HlXyZwQ85GMDxiwJWzoasZYCUrPuUM_P_4Rb7ei03j-0nRs0c4F=w48"`
— the largest `rel="shortcut icon"` render Google declares, 48px PNG, which
covers a sidebar row at 1x and 2x. `=w16` is the tab icon; using `=w48` keeps
a crisp asset while remaining the same picture. The gnews logo PNGs
(`google_news_40.png` etc.) are the same design and were the second choice.

## Risks / Trade-offs

- The googleusercontent asset id is opaque; if Google retires it the icon fails
  to load as any broken icon does. The `gnews/logo/google_news_40.png` path is
  an easy alternative in the same commit's spirit.
- Subscriptions that already stored the grey icon are not rewritten (the store
  only fills an empty slot); clearing the field in the edit dialog picks this
  up on the next refresh.
