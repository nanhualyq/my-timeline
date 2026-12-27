## Why

Google News topic pages expose subsections through addresses like
`/topics/<topic-id>/sections/<section-id>`. A reader who copies such an address
from a browser and pastes it into `timeline://google.com/news?url=…` currently
gets a refusal naming only topics, searches, and top stories. The subsection
page's HTML carries the same item structure as a topic page (article tokens,
covers, publisher addresses, publication instants), so supporting it requires
no new collection route — only accepting one more path shape.

## What Changes

- `src-tauri/src/sources/google_news.rs`: `read_address` accepts path segments
  `/topics/<id>/sections/<section-id>` in addition to the existing variants.
  The canonical URL keeps the `sections/<section-id>` segment so two spellings
  of one subsection stay one subscription. No new collector is needed: the
  subsection page parses with the same block/topic_entry logic as a topic page.
- `openspec/specs/custom-sources/spec.md`: the Google News requirement's
  accepted-variants sentence and the corresponding refusal scenario mention
  sections paths.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `custom-sources`: the `google.com` source accepts subsection (`/topics/<id>/sections/<section-id>`)
  addresses in addition to topics, searches, and top stories.

## Impact

- `src-tauri/src/sources/google_news.rs`: path classification in `read_address`.
- `openspec/specs/custom-sources/spec.md`: Google News requirement text.
- No schema, sync, refresh, or frontend change.
