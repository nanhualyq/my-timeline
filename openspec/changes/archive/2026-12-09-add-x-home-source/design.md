## Context

The route being migrated is `my-rsshub/app/x/home/route.ts` (295 lines): a
`POST` to `https://x.com/i/api/graphql/iCyHMXVutL66dZyvMtyChA/HomeLatestTimeline`
carrying a compiled-in `queryId`, a forty-key `features` object, and three
secrets from the environment (`X_BEARER_TOKEN`, `X_CSRF_TOKEN`, `X_COOKIE`), then
a walk of `data.home.home_timeline_urt.instructions` into RSS items. Motivation
is in proposal.md; what follows is only what shapes the implementation.

Measured against this codebase while planning:

- **`Source::collect(&self, canonical)` carries no context.** Both call sites
  (`reader.rs` on add, `fetch.rs::parsed_from` on refresh) pass the URL and
  nothing else — no `Connection`, no `AppHandle`. Anything a collector needs
  beyond the URL has to reach it some other way.
- **`fetch_bytes_with` only performs GET**, with the timeout, the user agent and
  the status-carrying refusal that every ingest path shares. There is no POST
  helper; `webdav.rs` builds its own requests for its own protocol.
- **`sanitize::entry_html` strips every `style` attribute** (ammonia's generic
  attributes are `lang` and `title`) and drops `valign`, while keeping `table`,
  `td`, `blockquote`, and `img`'s `src`/`width`/`height`/`alt`. The route's
  header table, quote box and images survive; its colors, borders and rounded
  corners do not. `ReadingPane` already constrains images to `max-width: 100%`,
  so the lost inline `max-width` costs nothing.
- **`rowdetail::cover_from_html` takes the first `img[src]` in the body**, and
  `EntryList` renders that as an `object-fit: cover` square. Body order is
  therefore a list-design decision, not a cosmetic one.
- **`ReadingPane.bodyHasMedia`** suppresses the lead cover whenever the body
  holds any `img`, so a body that always carries an avatar never produces a
  second, larger copy of it at reading size.
- **`db::upsert_entry` against `UNIQUE(feed_id, guid)`** means a duplicate guid
  inside one batch overwrites rather than inserts: an original tweet and a
  retweet of it collapse into one row, and the row that survives is the later
  one in iteration order (the timeline is newest-first, so the original).
- **`fetch::finish_entry` prefers `summary_html` for the excerpt and
  `body_html` for the content**, which is what lets the snippet be chosen
  independently of what the body opens with.
- The project's stated stance on secrets (`db.rs`, `sync_config`): the database
  already holds the reading history in plain text, and a keychain would add a
  platform-specific dependency to protect one secret sitting beside far more of
  them.

## Goals / Non-Goals

**Goals:**

- `timeline://x.com/home` collecting twenty tweets per refresh, with the entry
  identity, title, snippet, cover and failure messages the specs require.
- A cookie the reader can store, clear, and find again after a restart, on
  desktop and on Android alike.
- Surviving an X front-end release without shipping an application update, and
  degrading to a clear failure when it cannot.
- Fixtures that let `cargo test` prove the parse and the re-derivation without
  the network.

**Non-Goals:**

- Touching `my-rsshub`, its `/x/home` route, or its `.env.example`.
- Any path but `home`: no user timelines, no notifications, no search, no lists.
- Changing `Source`, `sanitize`, `cover_from_html`, or the reading pane for this
  source's benefit.
- Persisting the derived query id across application runs.
- Raising avatar resolution above what X serves by default.

## Decisions

### D1. The cookie lives in the library's database, read through a snapshot the source holds

**Chosen:** a new settings section writes the cookie to the `meta` table beside
`refresh_settings`; the running build keeps a copy of it in a process-wide
snapshot that `sources/x.rs` reads when it collects. The load happens at startup
and again from the save command, so a saved cookie applies to the next collection
without a restart.

**Why not environment variables** (what the route does): nothing in this
application reads the environment today, and an Android build has no
environment for a reader to set — the source would be permanently broken on
one of the app's two targets, and the spec would have to say so. Setting a
Windows variable that a Start-menu launch actually inherits is a support
conversation of its own.

**Why not extending `Source::collect` with a settings parameter:** it is the
cleanest shape, but it changes seven sources and two call sites to serve one
source's need, and every future source that needs nothing would carry a
parameter it ignores. The snapshot is local to `x.rs`, so the trait and its
other seven implementations do not move.

**Consequences accepted:** the snapshot is hidden state, so it must be refreshed
by exactly one place — the save command — or a saved cookie looks like it did
not take. The cookie sits in plain text in the database, which is the stance
`sync_config` already takes and the settings spec requires (it must not reach
the sync document).

### D2. Two of the three credentials are derived, not stored

The route asks for a bearer token, a CSRF token and a cookie. Only the cookie is
the reader's to produce: X's web bearer is a published constant of the public
web client, and the CSRF token X checks is the `ct0` value inside the cookie
itself. The source therefore stores one field, reads `ct0` out of it, and fails
with a message naming `ct0` when the pasted cookie does not carry one.

**Rejected:** storing all three. It duplicates a value the reader cannot
meaningfully obtain on their own (the bearer), invites a mismatch between two
fields that must agree (bearer and cookie), and turns "X answered 403" into a
diagnosis of which of three inputs was wrong.

### D3. The request is hard-coded first and re-derived only after a refusal

`queryId` and `features` are compiled in. On a refusal that says the query id is
unknown — a `404` from the endpoint, or a body that names the id it could not
find — the source fetches X's own page, takes the script addresses it lists,
search those bundles for `HomeLatestTimeline`, and retries the collection once
with the derived id. The derived id is kept in memory for the rest of the run;
a later refusal discards it and re-derives. **The feature flags are not
derived** — see "Measured during implementation" below.

**Why not derive on every refresh:** the bundles are megabytes, and the
hard-coded id is right most of the time. **Why not derive only after a fixed
age:** X's release schedule is not this application's to know, and a refusal is
the signal that costs nothing to wait for.

**Trigger choice:** a `403` is *not* a rotation signal — it is the credential
failure D2 reports — so deriving on it would download megabytes to reach the
same answer. The trigger is the id being unknown, read from status or body.

**Rejected:** persisting the derived id in `meta`. It would survive restarts,
but it also survives its own expiry, and the cost of not persisting is one
bundle fetch per run after a rotation — an event measured in weeks.

### D4. `fetch.rs` gains a POST companion, not a second HTTP path

`post_json(url, headers, body)` mirrors `fetch_bytes_with`: same client, same
timeout, same user agent, same rule that a non-2xx arrives as a `FetchError`
carrying its status. `reqwest` here is built without the `json` feature, so the
helper takes an already-serialized body and sets the content type itself.

**Rejected:** building the request inside `x.rs` with `reqwest` directly, as
`webdav.rs` does — that protocol owns its own transport because it is a protocol.
A collector that posts would then have a second way to fail with a different
timeout and no status on the error.

### D5. Body order: pictures, then the author, then the text

```
[ picture / video poster ]   <- first img: the row's thumbnail
[ avatar  Name @handle ]     <- thumbnail when there is no picture
[ tweet text ]
[ quoted tweet, attributed ]
```

This is the order that makes the cover unambiguous: `cover_from_html` takes the
first image, so the tweet's own picture wins when it has one and the avatar
stands in when it does not — every row gets a thumbnail either way, which is
what the reader asked for.

**Rejected — avatar first** (the route's order): every thumbnail would be the
avatar, so the list would never show what the tweets were about.
**Rejected — no avatar in the body:** text-only tweets would have no image at
all, and the list's coverless rows would be the majority.
**Rejected — avatar as `declared_cover`:** a text-only tweet's body would hold
no media, `bodyHasMedia` would be false, and the reading pane would promote the
avatar to a lead cover at up to 45vh.

The `style` attributes the route used for the avatar and the quote box are
stripped by the sanitizer (Context above); the header table and the blockquote
remain, rendered without their colors and borders. Accepted rather than
worked around: the alternative is widening the sanitizer's attribute policy for
every source.

### D6. Title is the text; the snippet is the author

`finish_entry` takes the excerpt from `summary_html` when it is non-empty, so
the author line goes there and the tweet's text goes in `title` (eighty
characters, as the route truncates it). Taking the excerpt from the body instead
would begin it with `Name @handle`, because the body opens with pictures and the
author row — the author would eat the snippet's budget and the text would be cut
short in the one place the reader decides whether to open the entry.

The reading pane shows `title` above the body, so the text appears twice for a
tweet whose body starts with it. Accepted: the alternative (author in the title)
was put to the reader and declined.

### D7. Identity is the status address of the tweet the item stands for

`guid` and `link` are `https://x.com/<author>/status/<id>`, with the *original*
author and id for a retweet, as the route has it. Two consequences, both
intended: a tweet and a retweet of it are one row (`upsert_entry` collapses
them, Context above), and the "retweeted by" line appears only when the original
is not itself in the timeline — which is exactly when it carries information.

**Rejected — the timeline item's own id:** it makes one item one row and keeps
the retweet's own read state, but it shows the same text twice in a list whose
whole purpose is reading, and puts "retweeted by" in front of every such row.
Identity is frozen by the custom-sources spec (changing it re-stores every entry
and drops its read state), so this is decided now rather than later.

### D8. An answer with no item is a failure

The route answers `502 No tweets found` for it, and this source does the same:
a home timeline that parses to nothing means the answer's shape is one this
build cannot read, and recording it as a successful empty refresh would hide
that behind "no new entries".

**Known edge:** a reader whose account follows nobody would fail every
collection with that message. Accepted; the message says what was read.

## Risks / Trade-offs

- **The re-derivation is itself brittle** — X can move the operation into a
  different bundle, or behind markup the search does not read. → The search
  walks every script address the page lists, stopping at the first hit, with a
  cap; a miss leaves the compiled id in place and the failure carries the
  endpoint's status, which is the behaviour of D3 without the derivation.
- **A bundle fetch is megabytes.** → It happens only after a refusal, never on a
  healthy refresh, and at most once per run.
- **The cookie expires without telling this application.** → The refusal's
  status is the message; the reader re-pastes it in Settings. Nothing is
  retried, so an expired cookie cannot turn into a rate-limit problem.
- **X throttles.** → One request per collection, no retry except D3's single
  derivation retry, and the per-subscription interval already governs how often
  that happens. A `429` fails with its status.
- **Plain-text cookie in the database.** → The documented stance of
  `sync_config`, and the settings spec forbids it reaching the sync document.
- **Avatars are served at `_normal` (about 48px)** and render slightly soft in
  the row's square thumbnail. → Accepted for now; see Open Questions.
- **The route keeps running beside this source.** → Two subscriptions can hold
  the same tweets under different identities (a route URL and
  `timeline://x.com/home`), so read state does not transfer between them.
  Noted in the proposal as a reader-visible consequence, not a defect.

## Migration Plan

1. Land the source, the POST helper, the settings section and the fixtures
   together; `cargo test`, `npm test` and `npm run check` are the gate, with the
   real app exercised over CDP as AGENTS.md prescribes.
2. Subscribe `timeline://x.com/home` once by hand and refresh it: entries, covers
   and the failure message with no cookie are all observable there.
3. The reader retires the `…/x/home?token=…` subscription themselves, whenever
   they are satisfied with the new one. `my-rsshub` is not touched (proposal.md).
4. **Rollback:** before release, revert. After release, the registry rule
   applies — a source that must stop keeps its name and returns a fixed failure,
   because subscriptions and their read state are named by it; deleting the
   entry would leave those subscriptions saying "unknown source".

## Measured during implementation

Everything below was learned by building and running it, and each entry either
confirms a decision above or qualifies it.

- **The capture settled the item-count question.** One real answer carried 108
  entries — 78 tweets, 19 promoted slots, 9 conversation modules, 2 cursors —
  where the request asked for twenty. The reader chose not to cap, and the
  installed source stored exactly those 78; a cap of twenty would have dropped
  58 items X had sent.
- **A retweet's time is the tweet it retweets' time.** The route stamped an
  entry with the *outer* item's `created_at` while identifying it by the inner
  tweet's address, so the stored time of one guid depended on where the two
  items fell in the batch. Using the target's own stamp makes identity and time
  agree and the upsert order-independent. This is a deliberate divergence from
  the route, justified by the identity rule rather than by taste.
- **`post_json` carries the refusal's body; `fetch_bytes_with` does not.** A
  feed endpoint answers a refusal with a status and nothing to read; X answers
  with a sentence naming the id it could not find. That sentence is both what
  the reader is shown and what tells the rotation logic which kind of refusal
  it is, so `FetchError.message` for this source is `HTTP 404: {…}` where every
  other source says `HTTP 404`.
- **The request carries a browser's user agent**, as the route's did. Whether
  X's edge treats `my-timeline-rss/0.1` differently is unmeasured; parity with
  the request that is known to work was the side to take.
- **The feature flags stay compiled in.** The bundle does not carry them as a
  value this program can read: they are a JavaScript object literal, and what
  sits beside the operation (`metadata:{featureSwitches:[…]}`) is not the
  request's `features` at all. Deriving them would mean parsing JavaScript. If
  a rotation ever fails because of the flags rather than the id, that is the
  refinement to make — it does not change the specification.
- **The page and bundle fixtures are synthetic, by the reader's choice.** A
  real page of that shape is behind the reader's login, so what they prove is
  that the extraction runs against the shape it expects, not that X writes that
  shape. The timeline fixture (`x-home.json`) *is* a real capture, trimmed from
  the reader's download.
- **The derivation's own search needed a fix the fixture forced out.**
  Anchoring on the first occurrence of the operation's name paired it with an
  unrelated id — the fixture's own comment mentions the name. The search now
  considers every mention, takes the query id nearest to each, and keeps the
  closest pair within 512 bytes, which also handles both orders X writes an
  operation in.
- **The derivation has never fired in production.** As of this build the
  compiled-in id is still accepted, so the self-heal path is proven only
  against the fixture server: it is verified that it *can* run and that it
  degrades correctly, while needing it is X's schedule rather than ours.
- **A new section must not reuse a class a test selects on.** Giving the X form
  `.sync-connection` made `syncSettings.spec.ts`'s `.sync-connection input`
  find the cookie field first, and three WebDAV tests failed. The form uses
  `.row` now; sharing an existing section's class silently changes what those
  selectors mean.
- **Android can store the credential but could not collect here.** The section,
  the offer, the real `save_x_cookie` command (1226 characters, read back) and
  the no-cookie message were all verified on the emulator. A collection could
  not be: `x.com` times out from the emulator on this network while
  `example.com` and `baidu.com` answer, because the egress needs a proxy. The
  desktop build gets one from the Windows registry (reqwest's `system-proxy`),
  Android has no equivalent source, `settings put global http_proxy` is not
  honoured by reqwest, and the playstore image refuses `adb root`. The
  credential path — the reason this source does not read environment variables
  — is proven; the network path is the same code that collected 78 entries on
  the desktop. **Known gap: one successful collection on Android.**

## Open Questions

- **Avatar resolution.** Replacing `_normal` with `_400x400` in the avatar URL
  is a string substitution that needs no new request. Deferred: it changes no
  requirement (the specs say an entry carries a cover, not how large it is) and
  can be done later without touching identity or state.
- **One successful collection on Android.** Deferred until the network the
  emulator runs on can reach `x.com`, or until this application has a way to
  give the Android build a proxy. Everything except that is verified there;
  see "Measured during implementation".
