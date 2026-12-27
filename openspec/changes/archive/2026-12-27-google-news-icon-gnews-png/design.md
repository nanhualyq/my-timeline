## Context

See proposal.md. news.google.com declares both `rel="shortcut icon"` at
`lh3.googleusercontent.com/-DR60l-K8…=w{16,24,32,48}` and `rel="icon"` at
`https://www.gstatic.com/gnews/logo/google_news_{40,58,60,80,87,120,152,167,180,192,512,1024}.png`.
Both are the same blue logo and both answer 200 with
`Cross-Origin-Resource-Policy: cross-origin`.

## Decisions

### D1: the gnews PNG path at 192px

`ICON_URL = "https://www.gstatic.com/gnews/logo/google_news_192.png"` — a
meaningful path rather than an opaque asset id, and 192px so a sidebar row and
its 2x/3x render are crisp from one URL. `google_news_40.png` is the same image
at 40px; picking 192 costs 13 KB vs 1.9 KB and removes any need to swap sizes.

## Risks / Trade-offs

- Any remote icon can move; if it does the icon fails to load as any broken
  icon would. The `google_news_<size>.png` size list is a documented set (it is
  what the page links), so a missing size is the likeliest breakage, not a
  moved path.
- Icons already stored (grey legacy icon, or the googleusercontent URL) are not
  rewritten: the store only fills an empty slot.
