## Why

A `timeline://` subscription is only reachable if the reader already knows one exact
URL: the add-feed input is a plain text box whose placeholder mentions feed URLs only,
and the paths a source offers (and the rating form `movie_hot/<min>`) are stated
nowhere but in an error message after a rejected attempt. The sources are compiled
into the build, so the application knows every URL it would accept — the reader
should not have to discover them by failing.

## What Changes

- The add-feed input in the Settings dialog becomes an `input` + `datalist` pair:
  focusing it offers every custom-source URL this build provides, and typing filters
  them by prefix. Free-form entry keeps working exactly as before, so a publisher feed
  URL (or a source URL variant with a rating) can still be typed.
- The candidate list comes from the Rust source registry through one new read-only
  command, not from a copy maintained in the frontend: a source added to (or removed
  from) the build changes the suggestions with no second edit.
- Open-ended path spaces are offered in their base, acceptable form
  (`timeline://douban/movie_hot`, not a `movie_hot/<min>` template) — a suggestion this
  build would reject is worse than no suggestion.
- The input's placeholder mentions that a `timeline://` source is also accepted, so the
  affordance is visible before the dropdown is opened.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `settings`: the add-feed input gains autocomplete over the custom-source URLs this
  build provides, and its placeholder names the `timeline://` form.
- `custom-sources`: the registry makes its own subscription URLs available for
  suggestion, and every suggested URL is one the resolver accepts.

## Impact

- `src-tauri/src/sources/mod.rs` — a `suggestions()` function over the `SOURCES`
  registry, and a unit test that every suggestion resolves.
- `src-tauri/src/lib.rs` — one new command (`list_source_urls`), registered in
  `invoke_handler`; read-only, no database access.
- `src/api.ts` — one wrapper (`listSourceUrls`).
- `src/components/SettingsDialog.vue` — `list`/`datalist` markup on the add-feed input,
  placeholder text, and the suggestion list loaded when the dialog opens.
- `src/__tests__/` — a test that the suggestions reach the datalist, over `mockIPC` so
  the command name and argument shape are exercised through real serialization.
- No schema, sync-document, OPML, or data migration changes: nothing is stored.
