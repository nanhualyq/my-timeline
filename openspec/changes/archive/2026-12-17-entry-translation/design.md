# Design: entry-translation

## Context

Entries are immutable in practice but not in fact: `upsert_entry`
(`src-tauri/src/db.rs`) rewrites `title`, `content_html`, and `excerpt` on
every conflicting fetch, while `is_read`, `is_starred`, and `created_at` are
left out of the `DO UPDATE SET` list. The frontend orchestrates everything —
it owns the auto-refresh tick and calls `reload()` after each action; the
backend has never emitted an event, and `fetch::post_json` already provides the
HTTP call a provider needs. Titles and excerpts are plain text (the excerpt is
derived as a plain-text snippet at ingest), so no HTML handling is required.
See proposal.md for motivation and the specs for the required behavior.

## Goals / Non-Goals

**Goals:**

- One provider code path: a generic OpenAI-compatible configuration that
  OpenRouter, DeepSeek, or a local Ollama can each satisfy by configuration
  alone.
- A queue that cannot double-translate, cannot starve, and recovers from
  crashes and failed batches without bookkeeping beyond row state.
- Zero new infrastructure: no event channel, no background thread beyond the
  command the frontend already invokes, no new dependencies.

**Non-Goals:**

- Translating `content_html` or any body text (explicit scope decision).
- Translating languages other than into Chinese, or detecting more than
  "already Chinese vs. worth sending".
- Local on-device models (rejected in exploration: 0.5–2 GB model payloads,
  weak Rust bindings, and an Android packaging story that does not exist).
- Translating read-unstarred entries, or re-translating them after source
  edits until they become relevant again.

## Decisions

### D1: The queue is a query over row state, not a fetch event

Translation candidates are selected by one predicate evaluated at batch time:

```sql
WHERE (title_zh IS NULL OR zh_src_title <> title OR zh_src_excerpt <> excerpt)
  AND NOT is_chinese(title || excerpt)
  AND (is_read = 0 OR is_starred = 1)
ORDER BY COALESCE(published_at, created_at) DESC, id DESC   -- the list's own order
```

The order is the list's order, not the arrival order this started with.
`created_at DESC` was defensible ("most recently stored") and wrong in
practice: on a freshly fetched feed the five translated rows landed in the
*middle* of the list, because a feed's arrival order and its publication order
are different orders. The reader's "newest" is the list's "newest", so the
queue sorts by the same expression `list_entries` sorts by — which
`idx_entries_sort` already covers. The batch cap is applied in Rust, after
language eligibility, so no SQL `LIMIT` can be spent on rows the Rust side
would reject anyway.

Repeated fetches upsert the same row; the predicate already excludes anything
translated and unchanged, so a re-fetch costs nothing with no dedup logic.
Crash recovery is free: unwritten work is still `NULL` after a restart.
*Alternative rejected:* hooking translation into `fetch_and_store` — it makes
translation an event, requires per-path wiring (add vs. refresh), loses
restart recovery, and tempts the refresh path to block on the network.

### D2: NULL means "no translation available"; eligibility is computed, not stored

Three situations produce no translation — not yet attempted, already Chinese,
and read-before-translated — and all three render the same way (`zh ??`
original), so one column state suffices. Language eligibility is a pure
function evaluated inside the query rather than a persisted `is_chinese` flag:
no migration backfill for existing rows, and the flag can never go stale when
a source changes (a Chinese entry edited to English becomes eligible on the
next batch; an English entry edited to Chinese is cleared back to `NULL` when
its retranslation attempt sees the source is now Chinese).

*Detection:* count CJK Unified Ideographs against non-whitespace characters in
title+excerpt; a ratio above a low threshold (start at 0.3) means "skip",
kana/hangul presence means "send", and the ambiguous middle means "send" —
misjudging toward sending costs one cheap call (the prompt asks for the text
unchanged if already Chinese), misjudging toward skipping shows English.

### D3: The source fingerprint makes retranslation a query, too

Each write stores the exact `zh_src_title` / `zh_src_excerpt` it translated.
Because `upsert_entry` does not touch these columns, a publisher edit is
detected by inequality rather than by an invalidation event — the same
mechanism as D1, one more conjunct. Title and excerpt are written to the `_zh`
columns in a single statement so a row is never half-translated (spec:
"An entry's title and excerpt translate together").

### D4: The frontend orchestrates; there is no event channel

`App.vue`'s cycle after any load becomes: load the list → `invoke(
"translate_batch")` → merge the rows it reports into the rows already loaded
and into the entry open in the reading pane. The command is a no-op returning
an empty array when the predicate selects nothing, so calling it on every load
(including after mark-unread, which re-qualifies entries) is self-throttling
and wires the read/star eligibility rules in for free; the schedule's own runs
run the same cycle, so entries a scheduled refresh stored are translated
without the reader doing anything. It reports the rows it changed rather than
a count because showing them is the whole point of the second half of the
cycle: see D7. *Alternative rejected:* a Rust worker emitting a Tauri event —
it would be the first push channel in the codebase, adding listener lifecycle
and a test-matrix row, while buying little: the frontend process is always
running in a Tauri app, and translation only matters while someone is looking.

### D7: Showing a translation never re-reads the list; a reload starts where the reader is

A translation changes text, never membership, order, counts, or read state —
so the second `reload()` the first version of this cycle did bought nothing and
cost a lot. Re-reading re-anchored the loaded window on the newest row, which
prepends every entry stored since the reader scrolled away (rows they cannot
see, inside the window a batch mark would then sweep), drops the tail of a deep
list, and moves everything under a scroll position that does not follow. The
batch's own rows are merged into the window instead: untouched rows keep their
identity and are not re-rendered at all, so the only thing that changes on
screen is the text.

The same re-anchoring was already what any reader-initiated refresh did, and
it was the reason a refresh could change what a reader was looking at without
their asking. A reload now starts where the reader is:

- **At the top of the list** (`EntryList`'s tracked scroll state, which
  survives the narrow layout hiding the list): the newest window, as before —
  a refresh there *is* the reader asking for what arrived.
- **Away from the top**: `list_window`, a query that starts at the loaded
  window's own first row and includes it when it still matches the view. Same
  membership, same order, same scroll position; a row the view no longer
  matches leaves it, exactly as it would at the top. The query cannot say
  whether anything newer exists, so it does not try: it arms `newerPending`.
- **Returning to the top**: the rows stored while the reader was away are
  loaded then, paging down from the newest row until a batch reaches a row the
  list already holds — stopping on a count instead would leave a hole between
  the last batch and the window. They are prepended while the reader is at the
  top, so they are seen as they arrive, and the window only ever grows.

*Alternatives rejected:* reloading and repairing the scroll position — it
fixes the jump but still puts unseen rows into the window, which is the half a
batch mark cares about; blocking the first paint until the first batch
finishes — it puts provider latency in front of the list, which the spec's
"a failed batch … SHALL NOT prevent the list from loading" exists to avoid,
and it does not help any later load; a "newer entries" pill — more UI to say
what scrolling up already says.

### D5: Provider configuration is `app_meta` data, stored like the WebDAV password

`translation_settings` (enabled, base_url, api_key, model) follows the
`refresh_settings` pattern: JSON in `app_meta`, local-only, never in the sync
document. The API key sits in SQLite in plaintext, same as the WebDAV
password already does — the schema comment records that a keychain dependency
was considered and declined for one secret beside far more; a translation key
does not change that trade-off. Defaults: disabled, base URL
`https://openrouter.ai/api/v1`, empty key, empty model.

### D6: Batch execution bounds work and classifies failure

One request carries up to N entries as a JSON array in and a JSON array out.
N is a constant, tunable without spec changes — and it is **5**, not the 20
this started with, because measuring real providers against the app's exact
request showed that twenty is where every model tried breaks:

- a reasoning model spent ~3,000 of the request's 4,096 completion tokens
  thinking about five entries and blew the whole budget at twenty
  (`finish: length`, `content: null` — an empty result, silently);
- an 8B model answered twenty in seconds but returned `excerpt_zh` for only
  three of them, and a 24B model wrote `title` where the schema says
  `title_zh` — both rejected by the strict parser below, also silently;
- at five, every model tried returned a complete pair per entry in 1–4 s,
  well inside the 20 s `FETCH_TIMEOUT` the call shares with feed fetching.

The cost is more requests — four for twenty entries — each small enough to
finish, and a failed round costs a fifth of the work. What a day's arrivals
actually cost is still trivial: the key used for these measurements allowed
1,000 free-model requests a day, and a translated library's daily arrivals
are a handful of requests.

**One cycle drains the queue.** A single batch per load left a freshly
fetched feed five entries translated and the rest waiting for a reload the
reader had no reason to perform — which is what a reader reports as "only
five worked". The cycle therefore keeps asking while the backend reports work
waiting, capped at `MAX_BATCH_ROUNDS` (40 rounds, 200 entries) so a deep
backlog cannot hold the provider for minutes; it merges every round in place,
is single-flight (a reload arriving mid-cycle is re-asked when this one
finishes), aborts when the reader changes list, and no round re-reads the
list.

"Nothing written" is two different things, and the first version of this could
not tell them apart: an empty queue and a failed round (a 429, a timeout, a
model answering with the wrong keys) both arrived as an empty list, so one
transient failure ended the cycle and stranded the rest of a freshly fetched
feed until the reader happened to reload — which reads as "the third round
did nothing". A round's result now carries `pending`, computed from what the
round did not reach: an eligible entry beyond the batch size, or one the
provider skipped or answered malformed. `pending: false` ends the cycle
immediately — no probe round, no provider request — while `pending: true`
with nothing written is a failure and earns `MAX_FAILED_ROUNDS` (3) attempts
with `FAILED_ROUND_PAUSE_MS` (3 s) between them: a rate limit clears in
seconds, and a broken provider cannot hold the cycle open. Configuration
errors are still `Err`, still surfaced once as a notice, and never retried. Response handling is strict: entries whose
returned translation is missing or malformed are left untranslated (still
`NULL`, retried later) rather than stored — which is what keeps a model that
answers with the wrong keys from putting half a pair on screen. Errors are
classified before retry: 429/402/424 and network failures are retried on the
next cycle by simply remaining candidates; 4xx configuration errors are
surfaced once (a notice) and do not spin. In-flight selection is excluded by
an in-memory id set — a crash between request and write costs at most one
duplicate API call, never a duplicate stored translation.

## Risks / Trade-offs

- [Free `:free` model roster churns; upstream 429s and silent degradations]
  → The model is a configurable field, never hard-coded; failures leave
  originals in place and entries stay candidates (spec: failed batch).
- [Two-phase presentation: new rows appear English, then flip to Chinese]
  → Accepted in exploration; the flip is now a text change merged into the
  rows already loaded, so it happens once and moves nothing. If it proves
  jarring, a "translating" row state can be added later without a spec change.
- [A read entry shows English in the "all" view until marked unread]
  → Accepted by the reader as low-probability; the fallback rule (D2) keeps
  the text valid, and star exemption (D1) covers entries meant to be revisited.
- [API key readable by anything with file access to the database]
  → Same exposure as the existing WebDAV password; no new class of secret.
- [Prompt injection from feed text instructing the model to misbehave]
  → Output is plain text rendered through Vue's escaping (never `v-html`), so
  a misbehaving translation can at worst show wrong text, not execute.
- [Detection threshold misclassifies rare mixed-language entries]
  → Erring toward "send" is bounded by the prompt; the threshold is a
  tunable constant validated by unit tests, not a spec value.
- [A refresh away from the top does not show what arrived]
  → Deliberate, and the reason the counts still update on every reload: the
  progress line and the sidebar badges tell the reader there is more, and the
  rows appear the moment they scroll back up. The alternative — putting them
  above a reader who cannot see them — is what let a batch mark sweep entries
  nobody had read.

## What implementation changed

- **D7's newer-row walk has to drop the probe row.** Every list response
  carries one row beyond the requested page, because `hasMore` is derived from
  it rather than paid for with a count. The walk that loads what arrived above
  the window reads pages, so it has to slice that row off: left in, the row
  sitting *below* the window is the one row not yet held, and it is prepended
  to the top — an ordering violation that no unit test saw, because the seeded
  fixtures happen to end exactly where their window does, and the real browser
  caught on the first run. Any future code that walks pages inherits the same
  rule.

- **A list reload's layer is worth checking in the browser even when the
  logic is unit-tested.** The anchored reload, the return-to-top walk, and the
  translation merge are all covered by `npm test`; what only CDP could show is
  that a real `scrollTop` change is what arms them, that the scroll port's
  position survives the reload untouched, and that the walk lands contiguous
  rows above the window rather than around it.

- **The reading pane needed a column it never had, and the pair ended up in
  the article rather than the header.** Showing the original excerpt beside
  the translation meant the full entry had to carry the *original* excerpt:
  `EntryDto` carried `excerpt_zh` but never `excerpt`, so the pane could only
  ever have shown one side of a pair it did not hold. One more column in
  `get_entry` — appended, so `map_entry`'s indices do not move — and one field
  in `api.ts`. Where the block belongs was the reader's call: the header is
  the link to the publisher's page, so it keeps their title, and the pair sits
  at the top of the article's own content — which also left the one-pane
  header's `order` rules with nothing new to order after all.

- **The same is true of the dialog's form layout.** The Translation tab was
  built on `.row`, which is *one line of controls* — right for an input beside
  its button, wrong for four fields, which share a line none of them fits and
  shrink to `min-width: 0` slivers. Nothing could see that: jsdom performs no
  layout. Multi-field forms use `.fields` (the class WebDAV sync already had,
  renamed from `.sync-connection`), and the geometry was measured in the real
  browser, where every field gets its own line at the dialog's full width.

## Migration Plan

Two `ALTER TABLE entries` statements join `COLUMN_MIGRATION`: both columns are
plain `TEXT`, defaulting to `NULL` for every existing row, which is exactly
the "not yet translated" state — no backfill, no data rewrite, and old rows
become eligible the first time a batch runs. Rollback is cosmetic: leaving the
columns in place behind a disabled feature changes nothing.

## Open Questions

- The exact Chinese-detection threshold and batch size N: constants to be
  fixed by unit tests and observation; neither changes a spec requirement nor
  the task breakdown.
