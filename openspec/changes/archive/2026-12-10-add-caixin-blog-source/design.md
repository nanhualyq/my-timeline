## Context

`caixin` is already a built-in source: `timeline://caixin/news` collects two
lists from `gateway.caixin.com`, and its module header records why that source
asks for the payload rather than scraping markup, and why it never consults the
clock. This change adds a second path to the same source for the author blogs
that are today collected by a Next.js route on a Vercel deployment; see
proposal.md for the motivation.

Two facts about the current state matter to the shape of the work:

- The reader's library holds two subscriptions to that deployment
  (`…/caixin/blog/yashalong?token=…` and `…/caixin/blog/wuxiaobo?token=…`),
  whose entries carry `guid = https://<slug>.blog.caixin.com/archives/<id>` —
  the same address the publisher's own API returns as `guid`. Identity is
  therefore already compatible; only the two stored URL strings differ.
- The build already has every fetch primitive this needs: `fetch_bytes` for a
  GET with a caller-chosen user agent, and the shared ingest rules in
  `finish_entry`.

Everything below was measured against the live publisher on 2026-12-09, with
the app's own user agent (`my-timeline-rss/0.1`):

| Probe | Result |
| --- | --- |
| `GET https://dingjinkun.blog.caixin.com/` | 200; the page carries `window.authorId = 168199` and `window.authorName = "丁金坤"` |
| `GET https://thisauthordoesnotexist123.blog.caixin.com/` | 200 with a script redirect to the publisher's 404; **no** `window.authorId` |
| `POST blog.caixin.com/blog-api/post/posts` with a **JSON** body | 200, but every parameter is ignored — the answer is the site-wide index (10 items, mixed authors) |
| the same endpoint with form fields, or as a **GET with query parameters** | 200, filtered to the named author |
| `publishTime` | epoch **milliseconds** (`1796797272000` = `2026-12-09T06:21:12Z`) |
| `totalElements` / `totalPages` / `lastPage` | computed over the **whole platform** (5233 posts, 262 pages of 20) regardless of the author filter, while `data` itself is filtered |
| `brief` | always exactly 200 characters; `thumbnail` is a URL or `null`; every item is `postStatus: "publish"` |

## Goals / Non-Goals

**Goals:**

- One more subscribable path on the existing `caixin` source, collected with
  two GETs to the publisher's own hosts and no credential.
- Collection that fails loudly when it cannot read *this author*, rather than
  quietly collecting a different list.
- Entries that look, are dated, and are identified exactly like the `news`
  entries already stored, so one library does not hold two shapes of the same
  publisher's articles.

**Non-Goals:**

- No rewrite of stored URLs: the two Vercel subscriptions are unsubscribed and
  re-subscribed by hand, giving up their read state (decided; the alternative
  — a one-time `feeds.url` / `sync_marks.feed_url` rewrite in `db` — was
  rejected as coupling the core schema layer to a third party's URL shape).
- No retirement of, or change to, the `my-rsshub` deployment.
- No pagination beyond the first page, and no collection of the posts
  themselves.
- No change to `timeline://caixin/news`, to suggestions, or to the Vue side.

## Decisions

**One source, a second path — not a second source.**
The site is one publisher, the name `caixin` is already permanent in every
installed library, and `mod.rs` states that adding a *site* is one file and one
line. A second source name (`caixin-blog`) would be a second host in the
subscription input, a second entry in every "sources this build provides" error,
and a second static, for a path of the same site. So `impl Source for Caixin`
gains a branch: `news` collects as today, `blog/<slug>` collects an author.

**Query parameters on a GET, not a POST.**
`fetch::post_json` sets `Content-Type: application/json`, and the measured
behaviour is that a JSON body is *ignored*: the endpoint answers the site-wide
index, which is a successful-looking response carrying somebody else's posts.
Form fields work, and so do query parameters on a GET — so the GET wins, because
it needs no new fetch primitive and no new failure shape. The alternative,
teaching `fetch` a form-POST helper, buys nothing that the GET does not already
give.

**The author id still comes from the author's own page.**
There is no slug → id lookup: `blog-api/post/authors` searches by display name
and answers nothing for a slug, and the post endpoint accepts no slug-shaped
parameter (measured: every alternative parameter name is ignored). So the
collection reads `https://<slug>.blog.caixin.com/` and takes `window.authorId`
from it. That is the markup dependency this source's header warns about, and it
is accepted deliberately for three reasons: it is one inline script variable on
the page the reader would open anyway, it is the same fact the site's own front
end needs to render that page, and — most importantly — **its absence is
detectable**: a page without an author id fails the collection. The failure mode
is the reason this is safe, because the same endpoint without an `authorId`
answers the *site-wide* index rather than an error.

**Slug canonicalisation folds case; validation is a domain label.**
`resolve` already folds the host, and a blog slug is a DNS label, so
`BLOG/Wuxiaobo` and `blog/wuxiaobo` are one hostname and must be one
subscription. This is the opposite of the caution in `mod.rs` about not folding
a free-text path — a search term is not case-insensitive, a hostname is. The
accepted shape is `[a-z0-9]([a-z0-9-]*[a-z0-9])?`, checked character by
character like douban's rating, because parsing alone would accept things a
reader did not type on purpose. Shape is checked offline; *existence* cannot be
(the spec requires the accepted shape to be enforceable without asking the
network), so a typo surfaces at the first refresh as a named failure.

**`paths()` keeps listing `news` only; `path_help()` says the rest.**
`suggestions()` is derived from `paths()`, and every offered URL must resolve
unchanged — but `timeline://caixin/blog` is not a subscription this build can
collect, so it cannot be offered. `paths()` therefore stays `["news"]`, and the
override of `path_help()` becomes `news, blog/<author-slug>`, which is what the
"no path … it provides" error shows. Douban's `movie_hot[/<min>]` is the
precedent for the override; the difference is that douban's plain form *is*
subscribable and caixin's is not, which is why douban still offers its paths and
caixin offers no blog URL at all.

**One request, twenty items, pagination fields ignored.**
The replaced route fetched page 1 of 20 and so does this. The pagination
metadata cannot be used to go further: `lastPage`/`totalPages`/`totalElements`
describe the platform, so a collector that trusted them would either stop after
one page anyway or run 262 requests. Twenty posts is days of most authors'
output, and `caixin/news` sets the precedent that one collection is one request
per list.

**Identity is the post's address; time is the post's instant.**
`guid` is `https://<slug>.blog.caixin.com/archives/<id>` — the publisher's own
canonical address, position-independent, and byte-identical to the `guid` the
Vercel route stored, so the entries already in the library are the same entries
a future URL rewrite would pair with. `publishTime` is epoch milliseconds, an
absolute instant, so it converts to RFC3339 directly with no wall clock and no
comparison against the collection's own time — the defect the `news` header
records as having dated 25 of 123 entries a year early.

**Three outcomes, not two.** A page with no author id and a payload with no
item list are failures (naming the slug, naming the payload); a payload whose
list is empty is a success with no entries. This mirrors `parse_list` in the
same file and is what keeps "an author who stopped posting" from looking like
"an author that does not exist".

**Feed title.** `{authorName}的财新博客`, taking `authorName` from the author
page, falling back to the first post's `displayName`, then to the slug. `store`
updates the stored title on every collection, so a rename by the publisher
follows without a migration. Site URL is `https://<slug>.blog.caixin.com/`.

## Risks / Trade-offs

- [The inline `window.authorId` script is markup and can change] → The
  collection fails with a message naming the slug instead of collecting
  anything, which is visible in the refresh panel on the next run; the fixture
  test fails only if the fixture is recaptured, so the live behaviour is
  checked by the failure being loud rather than by a test.
- [A slug that does not exist is accepted at add time and fails at refresh] →
  Accepted: offline validation can only check the shape (the spec says so), and
  the failure message names the slug, so the reader knows which input was
  wrong. The alternative — validating existence at add time — would put a
  network round trip in the subscription input.
- [Read and star marks recorded under the Vercel URLs are lost] → Accepted and
  recorded in the proposal: 26 entries' read state and 5 sync marks for two
  blogs. The orphaned `sync_marks` rows remain in the library, keyed by a feed
  URL no subscription carries; they are inert, and pruning them is not part of
  this change.
- [Two installations hold the old URLs until both are updated by hand] → The
  rewrite that would have avoided this was rejected; the mitigation is that the
  old deployment keeps working, so an un-migrated installation keeps collecting
  until it is migrated, and the two never share a feed URL so they never
  conflict.
- [`totalElements` looks like a page count and is not] → Documented here and in
  the module header; the collector reads `data` and nothing else from the
  payload.
- [The replaced `news` test's read-mark assertion expired with the clock] →
  Found while verifying this change, not caused by it: it asserted a
  `sync_marks` row for an entry captured on 2026-12-02, while
  `record_read_mark` skips entries outside the seven-day window, so it broke on
  2026-12-10 on an untouched tree (reproduced with the changes stashed). The
  assertion is now the half that cannot expire — a mark, when present, carries
  the publisher's own day — and its absence is checked against the window
  instead of being taken as a failure. Scope added to this change by the
  reader's choice; recorded as task 4.0.

## Migration Plan

1. Ship the build with the new path; nothing changes for existing subscribers.
2. On each installation: unsubscribe the two `…/caixin/blog/<slug>?token=…`
   feeds, subscribe `timeline://caixin/blog/yashalong` and
   `timeline://caixin/blog/wuxiaobo`.
3. Rollback is the reverse — unsubscribe the `timeline://` URLs and resubscribe
   the deployment's — with the caveat that entries collected in between are
   dropped with their subscription, since no URL rewriting exists in either
   direction.
4. The `my-rsshub` route can be retired afterwards; that is outside this
   repository and not a task of this change.

## Open Questions

- Whether the `caixin/blog` route in `my-rsshub` should be deleted once both
  subscriptions are replaced. Deferrable: it changes neither the specs nor the
  tasks here, and the deployment is free to keep serving the old URLs.
