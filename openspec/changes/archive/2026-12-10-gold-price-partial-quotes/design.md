## Context

`src-tauri/src/sources/gold.rs` collects two quotes from
`api.gold-api.com` — `/price/XAU` (USD) and `/price/XAU/CNY` — through
`fetch::fetch_bytes`, and `collect_from` chains them with `?`, so the first
refusal aborts the collection. `fetch::fetch_bytes` turns any non-2xx into
`FetchError { message: "HTTP {status}", status: Some(status) }` and drops the
body, which is why the subscription shows a bare `HTTP 404 Not Found`.

The provider does not hold up its side of the "both requests succeed"
assumption. Measured 2026-12-10 against the live API: `/price/XAU` answered
404 with `{"error": "Symbol not found"}` seven times in a burst of eight
requests, `/price/XAU/CNY` answered 404 eight times out of eight, and in an
earlier burst the same plain endpoint flipped between 200 and 404 within one
second. The 404s are the API's own JSON, not nginx's page, and they do not
correlate with the user agent; the reader's egress address also changes, and
the provider answers per IP. The spec currently requires both quotes, so every
such burst fails the whole subscription and records no reading even when one
quote came back clean.

See proposal.md for why this is worth changing; see
`openspec/specs/custom-sources/spec.md`'s gold-price requirements for the
behaviour this change amends.

## Goals / Non-Goals

**Goals:**

- One usable quote is enough for a reading: a refused or untrustworthy quote
  costs the figures it would have carried, not the whole collection.
- No figure that failed a check ever reaches an entry — degradation is about a
  quote being *absent*, never about presenting a wrong number as fact.
- A total failure stays loud: both quotes unusable still fails with a message
  that says what each request came back with.
- Identity stays purely upstream: an entry is keyed by the `updatedAt` of the
  quote it was built from, so sync pairing across installations is unchanged.

**Non-Goals:**

- Retries, backoff, or a second/fallback price provider. A domestic-source
  swap is a separate change, deliberately not started here.
- Any change to the other five sources' behaviour beyond the shared refusal
  message now carrying the response body (see Decisions).
- Frontend, database, sync-schema, or row-presentation changes: a degraded
  entry is an ordinary entry.
- Marking degraded entries visually as partial in the list.

## Decisions

### 1. Collect both quotes into per-quote results instead of failing fast

`collect_from` fetches USD and CNY each into its own `Result`, attempts the
second even when the first failed (today's `?` would hide the second request's
answer from the message), and then picks usable quotes. A quote is usable when
it parsed, carried a non-blank `updatedAt` readable as an RFC 3339 instant,
and was quoted in the currency that endpoint promises.

*Alternative considered:* keep failing on the first error and only tolerate a
CNY refusal — rejected because the measured failures hit the USD endpoint too,
so it would leave the frequent case broken.

### 2. Identity is the stamp of the quote the reading was built from, USD preferred

Both directions produce the same guid shape,
`timeline://gold-price/new/<stamp>`: a USD-only reading at `08:41:48Z` and a
complete reading at `08:41:48Z` are the *same* entry, so a later collection
that gets both quotes fills the missing figure in place through the existing
in-place refresh, with read/star state preserved. That property is what makes
a suffix such as `/partial` unnecessary.

*Alternative considered:* a guid suffix marking degraded readings — rejected
because it splits one reading into two identities depending on which burst of
requests happened to succeed, which is exactly the cross-installation pairing
the identity rule exists to protect.

### 3. `fetch_bytes` keeps the refusal body, truncated like `post_json`

`post_json` already appends the response body after the status for exactly
this reason ("a JSON endpoint answers a refusal with a body saying *why*");
`fetch_bytes` did not, which is why gold's failure message could not name
`{"error": "Symbol not found"}`. The change mirrors `post_json`: body
whitespace-collapsed, first 200 characters, appended after `HTTP {status}`.
Message shape stays `HTTP 404 Not Found: …`, so the existing
`starts_with("HTTP 404")` assertions and every `contains(...)` assertion in
the other sources keep passing; only `gold`'s tests assert on the new tail.

*Alternative considered:* a gold-only HTTP path — rejected because it would
duplicate the client, timeout, and user-agent rules that `fetch_bytes` owns.

### 4. Title and body are composed from whichever quotes exist

Each figure is emitted only when its quote exists, and every emitted figure
keeps its unit: both quotes → today's title verbatim; USD only →
`金价 $3781.38/盎司`; CNY only → `金价 815.8 元/克`. The body follows the same
rule, sentence fragments dropped along with their figures. Both quotes present
must produce byte-identical output to today's format, which the existing
title/body tests pin.

### 5. Tests stay offline

The local `serve()` fixture in `gold.rs` already answers any route with a
chosen status and body, so both degraded directions, the wrong-currency quote
beside a good one, the both-unusable failure, and the identity cases are all
exercised without the network. The `#[ignore]`d live test keeps asserting that
the contract with the provider still holds when run explicitly.

## Risks / Trade-offs

- [A straddling collection can produce two entries for one moment: USD
  refused at stamp S₁ while CNY answered S₁, then both answered at a later
  stamp S₂] → Identity remains the provider's own stamp, so the two entries
  are two readings by the provider's clock, not a duplicate of one; the
  pre-existing rule already tolerates the two stamps differing within one
  collection.
- [A provider that is down for a long stretch now records readings only when
  a quote answers, so gaps look like quiet periods rather than errors] → A
  total outage still fails visibly with both answers named, so a gap is never
  silent when *nothing* answered; only half-answer gaps are absorbed.
- [Appending the refusal body to `fetch_bytes` messages makes errors longer
  for all six sources] → Body is truncated to 200 characters and
  whitespace-collapsed, matching `post_json`; assertions elsewhere use
  `starts_with`/`contains`.
- [A wrong-currency or unparseable answer beside a good one is now silently
  dropped rather than failing the collection] → The dropped quote contributes
  no figure, so nothing false is published; the failure case where it matters
  (both unusable) still reports both answers.

## Measured while implementing (2026-12-10)

- The live API refused **both** quotes when the live check was run: the
  failure message came back as
  `gold-price's USD answer: HTTP 404 Not Found: {"error": "Symbol not found"}; its CNY answer: HTTP 404 Not Found: {"error": "Symbol not found"}`
  with `status: Some(404)` — i.e. the new message shape works, and the status
  still reaches the refresh run for its rate-limit/retry decision. Earlier in
  the same session the same URLs answered `200` between refusals, confirming
  the burst-shaped, per-IP pattern the module docs describe.
- Consequence for the live check: `gold_live` still asserted the pre-change
  contract (a title carrying *both* figures), so it reported the provider's
  health rather than this build's contract whenever a quote was refused. It
  now asserts the spec's contract instead — at least one figure, and every
  unit paired with the figure its quote carried — decided with the reader on
  2026-12-10. Three consecutive runs after the rewrite still failed, every one
  with *both* quotes refused, so the live check currently reports a provider
  that answers nothing from this address; the offline suite is what proves the
  new behaviour.

## Migration Plan

None: no schema, no sync-document change, no stored-entry rewrite. Existing
entries keep their identities; only later collections behave differently.

## Open Questions

The separately-deferred work — replacing `api.gold-api.com` with a domestic
source — is a new change with its own proposal, and is out of scope here.
