## Why

`my-rsshub` exists to turn sites without a feed into XML for RSS readers, and it
now holds exactly five routes: `caixin`, `douban`, `dxy`, `lianhezaobao`, and
`x/home`. Four of the five have already been reimplemented in this reader as
sources compiled into the build (`sources/caixin.rs`, `douban.rs`, `dxy.rs`,
`lianhezaobao.rs`). `timeline://x.com/home` is the last one left, and it is the
one that costs the most to keep running:

- It needs three secrets in the deployment's environment (`X_BEARER_TOKEN`,
  `X_CSRF_TOKEN`, `X_COOKIE`, per its `.env.example`), so a token that expires
  takes the route down with no code change and no message the reader can act on.
- It is a `POST` to X's GraphQL `HomeLatestTimeline` with the query id
  `iCyHMXVutL66dZyvMtyChA` and forty feature flags written into the source, all
  of which rotate when X ships front-end code. The route has no way to notice;
  it answers `502 Failed to fetch timeline`.
- Its output reaches this reader only while a separate Next.js deployment is up,
  reachable, and holding current tokens.

Collecting the timeline where the entries are consumed removes that deployment
from the loop, gives the failure a message the reader can read in the refresh
panel, and lets the source own the two rules that matter for a timeline — what
identifies a tweet, and what the row shows — instead of encoding them in an RSS
document a third party parses.

## What Changes

- A new built-in source named `x.com` offering the single path `home`,
  addressable as `timeline://x.com/home`, collecting the reader's authenticated
  X home timeline: twenty tweets per collection, promoted content included, in
  the order X returns them.
- The source is authenticated. The reader pastes their cookie into a new
  settings section; it is stored in the library's database and read when a
  collection runs. With no cookie stored, the collection fails with a message
  naming what is missing rather than with an upstream status.
- One collection is one `POST` to `HomeLatestTimeline`. The query id and feature
  flags are compiled in; when X refuses the request because the query id is no
  longer one its endpoint knows, the source re-derives them from X's own
  JavaScript bundle once, uses the derived values for the retry, and remembers
  them for the rest of the run. A retry that also fails reports the upstream
  status, so the worst case is the behaviour of a hard-coded id with a message
  that says so.
- An entry's identity and link are the status address of the tweet the timeline
  item stands for: for a retweet, the original author's address and the original
  tweet's id, so an original and a retweet of it are one stored entry rather
  than two rows carrying the same text.
- An entry's title is the first eighty characters of the tweet's text. Its list
  snippet is the author line (`Name @handle`), because the body opens with
  media and an avatar and a snippet taken from the body would begin with the
  author instead of the text.
- The body is ordered media first, then the author row, then the text, then a
  quoted tweet. That order is what makes the entry's cover well defined: the
  first image in the body is the tweet's own picture when it has one and the
  avatar when it does not, so every row in the list has a thumbnail.
- The source appears among the add-feed input's autocomplete candidates through
  the existing suggestion mechanism, with no change to the input itself.
- Reader-visible consequence: an existing subscription to the route's
  `…/x/home?token=…` URL is untouched and keeps collecting — `my-rsshub` is not
  changed by this change — so the reader who migrates by hand holds two
  subscriptions until they remove the old one. The new subscription starts with
  the current timeline's entries unread.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `custom-sources`: X's home timeline is added as a provided source, with the
  one path it offers, the credentials it requires and the failure that says so
  when they are absent, the query-id rotation rule, the identity its entries
  carry, the title and snippet each entry shows, and the body order that
  determines its cover.
- `settings`: the Settings dialog hosts a section in which the reader stores the
  cookie the X source collects with, persisted on edit and reported inside the
  dialog, and staying in this library rather than in the sync document.

## Impact

- `src-tauri/src/sources/x.rs` (new): the request, the response read, the
  query-id re-derivation, and the entry rendering.
- `src-tauri/src/sources/mod.rs`: register the source (one static, one line in
  the source list) and add its name to the tests that state what this build
  provides.
- `src-tauri/src/fetch.rs`: a POST companion to `fetch_bytes_with` carrying the
  same timeout, user agent, and status-carrying refusal, so a source that posts
  fails the way every other ingest path fails.
- `src-tauri/src/db.rs`, `src-tauri/src/lib.rs`: load and save the stored cookie
  beside the other library settings, and keep the running build's copy of it up
  to date when it is saved.
- `src/components/SettingsDialog.vue`: the new section.
- `src-tauri/testdata/` (new): a captured timeline answer and a trimmed X
  bundle, as fixtures for the parse and for the re-derivation.
- `openspec/specs/custom-sources/spec.md`, `openspec/specs/settings/spec.md`:
  the requirements added above.
- `src-tauri/src/sync.rs`: no change. The cookie is a local setting like the
  WebDAV password, and the sync document's `settings` field stays reserved and
  unwritten.
- Nothing in `my-rsshub` is touched. Its `/x/home` route keeps serving whoever
  still subscribes to it; retiring it is a decision for after this source has
  been collecting for a while, not a consequence of this change.
