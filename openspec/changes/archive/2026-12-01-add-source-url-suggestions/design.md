## Context

See `proposal.md` — Why.

The relevant current state:

- `src/components/SettingsDialog.vue` holds the add-feed form: `<input type="url" placeholder="Feed URL…">` inside a `<form @submit.prevent="submitAdd">`, and `submitAdd` calls `addFeed(url)` with whatever is typed. `type="url"` means the browser already refuses a value that is not an absolute URL before the command is sent.
- `src-tauri/src/sources/mod.rs` owns the registry: `SOURCES: &[&dyn Source]`, and each `Source` reports `name()`, `paths()` (the finite, canonical path list), `path_help()` (the human wording used in rejection errors) and `canonical_path()`. The registry is already the only place that decides which URLs `resolve()` accepts, and `SOURCES` is `#[cfg(test)]`-extended with a fixture source.
- Commands are declared once in `src-tauri/src/lib.rs` (`invoke_handler`) and wrapped once in `src/api.ts`. Nothing in the frontend knows about source names today.
- Tests: `cargo test` for the registry, `npm test` (vitest + jsdom, `vi.mock`/`mockIPC`) for dialogs. Per `AGENTS.md`, jsdom performs no layout and no browser UI, so a datalist picker cannot be exercised there.

## Goals / Non-Goals

**Goals:**

- One place decides what is offered and what is accepted: the Rust registry.
- Zero new dependencies, no stored state, no schema change.
- The suggestion mechanism fails silently: a build with no sources, or a failed suggestion call, leaves the input exactly as usable as it is today.

**Non-Goals:**

- Not a general URL autocomplete (history, recently used feeds, OPML-imported URLs). The candidate list is the build's own sources only.
- Not a picker UI of our own (a custom dropdown, per-source grouping, descriptions). The native datalist is enough for six to twelve URLs.
- Not documenting the open-ended rating form (`douban/movie_hot/<min>`) in the dropdown; that stays in the rejection error's `path_help()` wording.
- Not changing `add_feed`, `resolve()`, or any error message.

## Decisions

**Decision: the candidates come over IPC from the registry, not from a constant in the frontend.**
A frontend list would be a second statement of the same fact and would drift silently — the failure mode is a suggestion the application then rejects, which is worse than no suggestion. The cost is one command. Alternatives considered: a frontend array (rejected, drifts); deriving candidates from `path_help()` text (rejected, it is prose for an error message).

**Decision: one command returning `Vec<String>` of complete URLs.**
The input needs values, not a source/path tree — structured data would only be re-flattened in the dialog. `list_source_urls` follows the existing naming (`starred_feed_ids`, `entry_counts`) and reads no database, so it needs no `State`/`AppHandle` argument and no connection. Built as `{SCHEME}://{name}/{path}` from the same `name()`/`paths()` the resolver agrees on, so `resolve(suggestion)` returns the suggestion as its own canonical form.

**Decision: only `paths()` is offered, never a template for a value after a path.**
`paths()` is by construction the set `canonical_path` accepts without a further segment, so every candidate subscribes. A `movie_hot/<min>` entry in a datalist would hand the reader a string that `add_feed` rejects.

**Decision: load the candidates when the dialog opens, ignore a failure.**
The call is cheap and has no side effects; loading on mount means the list is already populated when the input is focused, with no race against the picker opening. Load-on-focus was considered and rejected for exactly that race. A rejected call leaves an empty list and no error line: a suggestion service that is down must not read as "adding a feed is broken".

**Decision: keep `type="url"` and put `list` on the same element.**
`timeline://bbc/zhongwen/trad` is an absolute URL with a scheme, so HTML URL validation accepts it; dropping to `type="text"` would remove the browser's existing check on publisher URLs to gain nothing. `type="url"` does not disable datalist filtering in Chromium. The placeholder becomes `Feed or timeline:// URL…` so the source route is visible without opening the dropdown.

**Decision: the Android/desktop difference is none.**
The frontend is shared; the command is registered for both targets and reads the same compiled-in registry.

## Risks / Trade-offs

- **The datalist picker is invisible to jsdom** → the test asserts the `<option>` elements the component renders (values, count, that the list id matches the input's `list` attribute); the real picker, and `type="url"` accepting a `timeline://` value, are checked once with CDP against the dev desktop build, per the layer table in `AGENTS.md`.
- **WebView datalist support varies by version** → the input degrades to a plain text field by definition (the attribute is advisory); nothing about submitting depends on the dropdown.
- **Candidates come from the same list that is offered in error messages, so a path that cannot actually be collected would be suggested** → only test-only sources or a source whose collection is broken at runtime could do this; the failure still surfaces per-subscription in the refresh panel, and the alternative (probing the network before offering a URL) is unacceptable.
- **The list grows with sources** → six candidates today; prefix filtering in the input handles growth, and past a few dozen the dropdown would need grouping, which is explicitly out of scope.

### Measured in the real app

Checked over CDP against the dev desktop build (`WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222 npm run dev`, WebView2 runtime installed on this machine), Settings dialog opened from the sidebar:

- `list_source_urls` answered with exactly the six registry URLs — `bbc/zhongwen/{simp,trad}`, `douban/{movie_hot,tv_hot,movie_showing}`, `dxy/articles` — so the offers are the compiled-in sources, not a copy.
- The `<datalist id="add-feed-urls">` holds six `<option>`s and `input.list` resolves to that same element: the association is real, not a dangling id.
- `input.checkValidity()` is `true` with an empty `validationMessage` for `timeline://bbc/zhongwen/trad`, so `type="url"` accepts the custom scheme and the form's submit path is not blocked by constraint validation. Setting the value through an `input` event leaves Add enabled once the render settles (the `disabled` attribute read in the same tick as the event is the pre-render one, not a rejection).
- **Not verified by this route:** the native popup itself. Chromium opens a datalist picker only in response to a real gesture, so no script can observe it opening; what a script can prove is that the list is populated and correctly associated, which is what the CDP check above does. Opening the dialog by hand remains the way to see the dropdown.
- **Android not checked:** no device or emulator was attached when this landed (`adb devices` empty), so whether the Android WebView renders the same picker is still open. The input works without it either way.
