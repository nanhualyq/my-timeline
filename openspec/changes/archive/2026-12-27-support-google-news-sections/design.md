## Context

See proposal.md for why. The change is small: the Google News source's
`read_address` currently matches path segments `["topics", id]` and rejects
everything else, but Google News subsection addresses use
`/topics/<id>/sections/<section-id>`. Probing showed a sections page returns
HTTP 200 with the same item structure as a topic page: `jslog="95014; 5:"`
bounded item blocks, article tokens in `href="./read/<token>"`, publisher
addresses in the marker's base64 payload, covers in `<figure img
src="/api/attachments/…">`, titles in `a[data-n-tid="29"]`, publishers in
`div.vr1PYe`, instants in `time[datetime]`. No new collector is needed.

## Goals / Non-Goals

**Goals:**

- Accept Google News subsection addresses in `url=`.
- Canonical URL keeps the `sections/<section-id>` segment.
- Reuse the existing topic-page collector and parsers unchanged.

**Non-Goals:**

- No new collection route or parser.
- No change to search or top-stories routes.
- No change to the registry, resolver, suggestions, or sync document.

## Decisions

### D1: Accept `/topics/<id>/sections/<section-id>` as a variant

In `read_address`, the path match for `["topics", id]` is extended to also
accept `["topics", id, "sections", section_id]`. The `Address::Kind::Topic`
carries an optional `section: Option<String>`. When present, the canonical
address is rebuilt as `/topics/<id>/sections/<section-id>?ceid=…&gl=…&hl=…`.
The refusal message for unsupported variants now names "topics, subsections,
searches, and top stories".

### D2: No new collector

The sections page uses the same markup as a topic page (verified by probing),
so `collect_topic` handles it unchanged. `Kind::Topic(section)` feeds into the
same `address.canonical()` and `address.article_address()` helpers.

### D3: Identity unchanged

The entry `guid` remains Google's article token. A subsection's articles are
distinct from its parent topic's articles (different token set), so no
deduplication conflict arises.

## Risks / Trade-offs

- The sections page markup is Google's and undocumented; if it changes, the
  existing topic-page failure path (D7 in the parent change) applies: the
  collection fails loudly rather than storing empty rows.
- A subsection address is a different subscription from its parent topic even
  if they list overlapping articles, because identity is per-article token and
  the canonical URLs differ.
