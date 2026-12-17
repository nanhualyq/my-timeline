# Proposal: entry-translation

## Why

Most of the reader's sources publish in English, while the reader reads in
Chinese: titles and excerpts are scanned in the list on every visit, and an
untranslated list makes the library slower to triage than it needs to be.
Translating only those two short plain-text fields is cheap enough — with a
batched OpenAI-compatible call it costs cents per year — that the reader can
offer it without a service to operate.

## What Changes

- Entries gain a translation of their title and excerpt, stored locally beside
  the original. A row shows the translation where one exists and falls back to
  the original when none does; the reading pane keeps the publisher's title in
  its header and heads the article with the translation — translated title,
  translated excerpt, original excerpt beneath — so a translation can be
  judged against what the publisher wrote.
- A translation queue selects work from state, not from fetch events: an entry
  is a candidate when it has no translation (or its source text changed since
  the last one), its text is not already Chinese, and it is unread unless
  starred. Candidates are translated newest-first in batches, so a repeated
  fetch of an already-translated entry costs nothing.
- Translation runs through one generic OpenAI-compatible provider setting
  (base URL, API key, model), configured in the Settings dialog and off by
  default; OpenRouter is the reference configuration. No provider is bundled
  or hard-coded.
- Translation failures never block fetching, storage, or reading: a failed
  batch is simply re-selected on the next cycle.
- Translations are derived local data: they are not written to, and not read
  from, the sync document.
- No new backend-to-frontend event channel: the list orchestrates translation
  by calling a batch command after its normal reload and reloading again when
  the batch reports writes.

## Capabilities

### New Capabilities

- `entry-translation`: Selecting entries for translation (queue predicate,
  language detection, source-fingerprint retranslation), the OpenAI-compatible
  provider configuration, batch execution and failure isolation, translated
  display — a row falling back to the original, the reading pane heading the
  article with the pair — and the local-only nature of translations.

### Modified Capabilities

- `entry-row-presentation`: A row shows the translated title and excerpt when
  a translation exists, and the original otherwise.
- `settings`: The Settings dialog hosts the translation configuration control,
  following the pattern of the other hosted sections.

## Impact

- **Rust backend** (`src-tauri/src`): two new columns on `entries`
  (`title_zh`, `excerpt_zh` plus a source-fingerprint column) via the existing
  column-migration mechanism; a `translate_batch` command that runs the queue
  query, calls the provider, and writes results; provider settings persisted in
  `app_meta` alongside the existing local-only settings.
- **Frontend** (`src`): `App.vue`'s reload cycle runs the translation queue
  and merges what it reports into the rows already loaded; `EntryList.vue`
  reads the translated fields with an original-text fallback, while the
  reading pane keeps the publisher's title above an article headed by the
  pair — which is why the full entry carries the original excerpt as well;
  `SettingsDialog.vue` gains a translation section.
- **Sync**: no change to the sync document — translations stay device-local by
  requirement, so the WebDAV merge needs no new handling.
- **Dependencies**: none added; the provider call reuses the existing HTTP
  helper (`fetch::post_json`).
