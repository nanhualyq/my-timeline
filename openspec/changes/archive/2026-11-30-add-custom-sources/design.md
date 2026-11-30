## Context

See `proposal.md` for motivation. The constraints that shape the approach:

- **The pipeline is already source-agnostic below the fetch.** `reader::refresh_feed(feed_id)` reads
  `feeds.url`, calls `fetch::fetch_and_store(conn, feed_id, url)`, which fetches bytes, parses them,
  and hands a `ParsedFeed` to `store_feed`. Everything the reader sees — sanitising, snippets,
  covers, ordering, the unread counts, the refresh panel, the sync document — sits at or below that
  seam. The scheduler never sees a URL: the frontend schedules `refresh_feed(feed_id)` calls.
- **`feeds.url` is not a display field.** It is the cross-device identity: `sync_marks` is keyed by
  `(feed_url, guid)`, a feed tombstone stores the URL, and `sync::FeedRecord.url` carries it. It is
  also OPML's `xmlUrl`. Whatever identifies a subscription has to be one stable string that two
  installations derive identically.
- **Ingest derivations are load-bearing.** `parse_feed` sanitises entry HTML with `ammonia`
  (allowlist, `http`→`https` upgrade a release Android build needs), derives the list snippet from
  the publisher's summary, and picks a cover image (`rowdetail::cover_from_entry`, which also scans
  the body HTML). A second ingestion path that skips any of these would produce entries that render
  differently for no visible reason.
- **The BBC Chinese feed cannot supply identity.** Measured in this repository's two databases:

  ```
  feed url  https://feeds.bbci.co.uk/zhongwen/trad/rss.xml
    release db   120 entry rows / 60 articles, all read, no stars
    dev db       129 entry rows / 81 articles, 10 read, no stars

  one article, three rows (identical published_at and body length):
    …/articles/c6rmgvkp322xo/trad#0    created 2026-11-25
    …/articles/c6rmgvkp322xo/trad#3    created 2026-11-28
    …/articles/c6rmgvkp322xo/trad#2    created 2026-11-29
    link: …/articles/c6rmgvkp322xo/trad?at_medium=RSS&at_campaign=rss
  ```

  The suffix takes exactly the values `0`–`8` while a single fetch carries dozens of articles, so it
  is a positional marker, not an identity. Each article's real address is the guid without the
  fragment, which is also the link without its query. Because read and star marks pair on
  `(feed_url, guid)`, this is what makes the same article read on one device arrive unread on the
  other.

## Goals / Non-Goals

**Goals:**

- A second ingestion path that returns the same `ParsedFeed` the feed parser returns, so no reader
  behaviour below the seam changes and no rule has to be duplicated.
- An identity for a custom subscription that survives sync, OPML round-trips within this app, and a
  reader re-subscribing after an uninstall — without a schema change.
- A first built-in source that removes a real, measured defect.

**Non-Goals:**

- No user-authored collectors: no selectors, no JSON paths, no scripts. Sources are code.
- No migration of the existing BBC subscription (see the decision below), and no in-place rewrite of
  `feeds.url`.
- No per-subscription options for a custom source in this change, and no discovery surface: the URL
  is typed and an unknown one is refused with the list of what this build provides.
- No change to the sync document version, the database schema, or the refresh pipeline.

## Decisions

### The URL is the identity, and it carries no parameters

`timeline://<source>/<path>` — for example `timeline://bbc/zhongwen/trad`.

Alternatives and why they lose:

| Alternative | Why not |
| --- | --- |
| A `type` column plus a JSON parameters column | Still needs a unique string for `feeds.url`, because sync, tombstones, and OPML all key on it — so it adds a schema migration *and* an identity string. The parameters would also be invisible to OPML and meaningless to another device until a new sync field with its own conflict counter existed. |
| A real `https://` URL under a reserved host | Every other reader would try to resolve it, so the "this is not a network resource" property becomes a hidden special case in the fetcher rather than a visible one in the scheme. |
| An external bridge the reader hosts | Already possible today and worth keeping possible, but it moves the maintenance of every source onto the reader, which is the problem being solved. |

Because the string is compared across instructions, the source owns its canonical form: the URL is
passed through the claiming source's own normalisation and *that* string is stored, so
`timeline://BBC/Zhongwen/Trad` and `timeline://bbc/zhongwen/trad` are one subscription rather than
two halves of one subscription's read state.

A query string or fragment is **rejected, not stripped**. `timeline://bbc/zhongwen/trad?limit=10`
silently dropping `?limit=10` would look exactly like a setting that took effect. A variant of a
source is a path (`…/zhongwen/simp`, `…/zhongwen/trad`), which keeps the identity grammar to one
axis and makes each variant a subscription in its own right, with its own interval and its own
unread count.

Consequence accepted: with no parameters, changing a collection's size or shape means editing a
constant in the collector and rebuilding. If per-subscription policy becomes a real need, the escape
hatch is a new `feeds.source_options` column plus an optional `sync::FeedRecord` field — additive on
both sides, since the sync document's records use `#[serde(default)]` and serde ignores unknown
fields, so `DOC_VERSION` does not have to move. This change deliberately does not build it.

Secrets follow from the same rule: **identity never carries a credential**. (The library already
holds six RSSHub subscriptions whose URLs carry `?token=…`, and those strings travel into the sync
document as plain text. That is a pre-existing property of URL-as-identity, and the reason not to
repeat it in a scheme this app controls.)

### The compatibility seam is `ParsedFeed`, not RSS

A collector returns a `ParsedFeed`. It does not render RSS for `parse_feed` to read back.

Emitting XML would need a writer (`feed-rs` has only a parser), CDATA escaping of entry bodies,
date round-tripping, and a way to carry covers — and it would turn a collector bug into "parse
failed", which is the least informative error the app can produce. Returning the structure keeps one
sanitising rule, one snippet rule, and one cover rule. The preparation is to lift the
raw-HTML-to-entry derivation out of `parse_feed` into a helper both paths call, so a collector
supplies raw HTML, a title, a link, a published time, and its own identity; the helper does the rest.

### Dispatch happens in exactly two places

```
add_feed(url)                        refresh_feed(feed_id)
   |  scheme                            |  db::feed_url_by_id
   +-- http(s)  -> feed fetch + discovery
   +-- timeline -> sources::resolve         |  fetch_and_store(conn, feed_id, url)
   |                 +-- claimed -> collect           |  scheme
   |                 +-- no      -> error             +-- timeline -> collect
   +-- other     -> rejected                          +-- http(s)  -> fetch + parse
                                                        -> ParsedFeed -> store_feed
```

Nothing else learns about schemes: the scheduler, the single-flight refresh runner, the refresh
panel, the unread counts, the entry list, and the sync projection all work on `feed_id` and rows.
`fetch_and_store` keeps its contract — record the outcome on the feed row, return the number of new
entries, surface failures as `FetchError` — so a failed collection appears in the refresh panel
exactly like a failed fetch.

### Sources are compiled in, and a source name is a compatibility contract

A `Source` describes its name, its paths, how it canonicalises a URL, and how it collects. A static
list is the registry; adding a site is one file plus one line.

Because the vocabulary is closed and versioned with the binary, three things become contracts and
are recorded in code comments where the collector lives:

- **A published name and path are never renamed or removed.** An existing subscription names it. A
  source that must stop is kept, returning a fixed "no longer supported" failure, rather than
  deleted from the registry.
- **An unknown source is a permanent failure, and must read as one.** `timeline://x/y` that this
  build does not know is not a network problem: the refresh must say the source is unknown to this
  build (naming what this build provides), must not be retried as if it were transient, and must not
  remove the subscription. This is the shape a newer build's subscription takes when it arrives
  through sync on an older one.
- **Identity derivation is frozen.** Changing how a collector derives an entry's identity
  re-ingests the whole subscription as new entries and drops its read state on every device. It is
  changed only with a migration story.

Errors are classified in the collector, not inferred later: transport/status failures come from the
shared fetch helper as they do today; a source whose page no longer yields entries reports that the
layout changed (with the count it matched) so a broken selector does not look like a network outage;
an unknown source is reported as unknown. This split is the only operations surface a hardcoded
collector has, so it is part of the design rather than a nicety.

### The BBC source wraps the publisher's feed and replaces only the identity

`sources/bbc.rs` fetches the publisher's own RSS for the path's variant, runs it through the ordinary
`parse_feed`, and rewrites each entry's identity to the article's own address.

Why not scrape the site: nothing about the site is broken. The titles, links, publication times, and
bodies in the feed are all correct; only the publisher's identity field is unusable. Wrapping the
feed keeps the collector's fragility at zero and still exercises the whole mechanism (registry,
canonicalisation, dispatch, error taxonomy, fixtures) with the first source.

The identity rule: take the entry's guid and drop its query and fragment; if that leaves nothing, do
the same to the link. Both derivations agree on today's data (the guid's base *is* the link's path),
which is what makes the rule checkable against the measured rows rather than a guess. The fragment
is droppable precisely because its nine values are reused across dozens of genuinely distinct
articles in a single fetch — the evidence above is what licenses the transform. The query goes too,
because the same publisher puts `at_medium=RSS&at_campaign=rss` there and an entry that falls back to
its link would otherwise carry tracking parameters into its identity.

Two entries of one fetch that reduce to the same address are one article; `store_feed`'s upsert on
`(feed_id, guid)` already collapses them, so no dedupe pass is needed.

### No migration: the old subscription is removed, not merged

The measured cost of not migrating is ten read rows in the dev database and nothing in stars; the
measured benefit of migrating is deleting a merge routine of roughly a hundred and fifty lines with
three genuinely awkward cases (only the old row exists, both rows exist, neither). Re-subscribing is
cheaper than the routine.

Per device, in this order — the reverse order leaves a window with no BBC source at all:

```
1. upgrade to a build that provides sources::bbc
2. add  timeline://bbc/zhongwen/trad
3. remove  https://feeds.bbci.co.uk/zhongwen/trad/rss.xml
```

The removal writes a feed tombstone, so the old subscription disappears on the other installation at
its next sync — which is the intended outcome, not a side effect to suppress.

**Do not rewrite `feeds.url` in place as a shortcut.** A renamed row is a new feed to the other
installation: it still holds the old URL until it syncs, its tombstone and counter bookkeeping refer
to a feed that no longer exists locally, and each side ends up carrying half the read state. The
rename that looks tidy locally is the migration this change decided not to write.

### OPML stays an interop format

Custom sources are skipped on export and counted, so the file never silently shrinks; the filter is
applied *before* the "is this folder empty" test, or a folder holding only a custom source would
produce an empty outline — which import cannot restore, the same reason empty folders are already
omitted. On import a `timeline://` URL is accepted only when this build claims it, and counted as
skipped otherwise, so a hand-edited file cannot leave behind a subscription that can never be
fetched. Carrying a custom source between installations is the sync document's job.

## Implementation Notes

What building it changed or made concrete, kept here rather than only in code comments:

- **`url` keeps a non-special scheme's host as written.** `timeline://BBC/…` arrives with the host
  still `BBC` and the path still `Zhongwen/Trad`; only a special scheme's host is folded. So
  canonicalisation lowercases the source name itself and leaves the path to the source
  (`Source::canonical_path`), which is also what lets a future source whose path is free text keep
  its case. Two spellings collapsing to one URL is a test, not an assumption.
- **Building the publisher URL is the fragile part of a wrapping source, and it fails quietly.** The
  first version took the path's last segment and produced
  `https://feeds.bbci.co.uk/zhongwen/zhongwen/trad/rss.xml`, which answers `404` — indistinguishable
  from a publisher that withdrew the feed. Found by the live run, not by the fixture tests. It is
  now its own function with its own test, and the lesson generalises: a collector's URL construction
  is what needs a test, because the network only ever says "not found".
- **Identity drops the query, not just the fragment** (see the decision above). Measured on today's
  live feed: 42 items, guids ending `#0`/`#1`, every link carrying
  `?at_medium=RSS&at_campaign=rss`. After collection the stored guids are 42 article addresses with
  neither suffix nor parameters, and a second collection adds nothing.
- **The tests need a source that is not network-backed**, so the registry carries one more entry in
  the test build only (`sources::fixture`, `#[cfg(test)]`). That is what lets add, refresh, duplicate
  detection, and the failure paths be tested through the real dispatch instead of a mock.
- **OPML import creates a subscription without collecting it.** The import requirement says it
  performs no fetching, so a hand-written `timeline://` outline yields a row whose title comes from
  the outline and whose entries arrive on the next refresh — the first collection then replaces that
  title with the source's own. The delta's scenario was worded as if import behaved exactly like the
  add field; it now says what it does.
- **Live verification** (debug desktop build over CDP, real network through this machine's system
  proxy): `timeline://bbc/zhongwen/trad` collected 42 entries; `list_entries` and the rendered list
  agreed on 42 rows and the same titles; the sidebar badge matched `entry_counts`; removing the old
  subscription left exactly one BBC row. The databases were restored afterwards, so the reader's own
  BBC subscription is untouched and the migration steps above are still theirs to do.

## Risks / Trade-offs

- **OPML interop gets worse in one direction** → documented; the export summary states the omitted
  count, and the sync document carries the subscription.
- **An older build in the same sync tree** sees `timeline://…` as a feed it cannot fetch and reports
  a scheme error on every refresh → accepted; upgrading resolves it, and no data is lost because the
  subscription's rows live on the device that can collect it.
- **Hardcoded collectors rot** when a site changes → each collector's failure text distinguishes a
  layout change from a transport failure, and the publisher-feed-wrapping source (BBC) avoids the
  class of failure entirely.
- **A source that needs `http`, custom headers, or POST** is not expressible yet: the shared fetch
  helper is a GET with one user agent, and a release Android build refuses cleartext. A collector may
  build its own request, sharing only the timeout and the default user agent; sources must be
  `https`.
- **The BBC source is unverified against the live feed from this machine** (no outbound network in
  this environment; even a control URL fails). It must be verified through the application's own
  fetcher — a host with the app is the honest test, per `AGENTS.md` — and by a fixture built from the
  rows measured above.
- **The BBC subscription's existing duplicates stay in place** until the reader removes it, and its
  ten read rows are lost once. Accepted explicitly.
- **Identity drift remains unsolved in general.** This change fixes one feed by deciding its identity
  in code; a feed with drifting identity that nobody writes a source for keeps the old defect. The
  alias-table model discussed earlier subsumes this patch and can land later without conflicting with
  it — at which point `sources/bbc.rs` becomes redundant rather than wrong.

## Migration Plan

No schema migration, no sync document version change, no data rewrite. Deployment is the per-device
sequence above; rollback is unsubscribing the custom source (the old subscription can be re-added at
any time, at the cost of its stored read state).

## Open Questions

- Whether collectors should share the per-host request pacing the refresh runner applies to feeds is
  deferred until a collector makes more than one request per collection.
- The second source — the first one that must scrape HTML rather than wrap a feed — is deliberately
  out of scope, so the collector interface is validated here against the easy class first.
