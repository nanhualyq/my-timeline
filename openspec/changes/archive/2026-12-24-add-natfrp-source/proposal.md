## Why

SakuraFrp (natfrp) exposes account state only through an authenticated JSON API
whose docs are a Swagger page, not a feed: remaining account time, remaining
traffic, and which tunnels are online have to be read from three endpoints with
a personal access key. A built-in custom source turns that into an ordinary
subscription whose snapshots refresh, sync, and read like any other entry.

## What Changes

- A new built-in source `natfrp` offering the single path `status`, addressable
  as `timeline://natfrp/status`.
- Each collection reads the SakuraFrp v4 API — `GET /user/info` for the user
  group's expiry and the account's remaining traffic, `GET /user/data_plans`
  for the valid traffic plans and their expiry, and `GET /tunnels` for the
  tunnels that are online — and stores one snapshot entry per collection: one
  entry per refresh, identified and dated by the collection instant (UTC, to
  the second), titled with the days remaining, the remaining traffic, and the
  count of online tunnels, and carrying in its body the user group's expiry,
  each traffic plan's expiry and remaining amount, the traffic figures, and the
  list of online tunnels with their type and remote address.
- The access key (访问密钥 / UserToken) is stored by the reader in a new
  "SakuraFrp" section of the Settings dialog, device-local in the library's own
  storage and never written into the sync document; with no key stored the
  collection fails naming the missing key instead of sending a request, and a
  refusal from the API fails carrying the API's own `code`/`msg`.
- A banned-account answer (the API's freeze shape) is a readable collection
  reporting the freeze, its reason, and the unfreeze time, without inventing
  zeroes for the absent traffic and group fields.
- The source appears among the add-feed input's autocomplete candidates through
  the existing suggestion mechanism, with no frontend change beyond the settings
  section.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `custom-sources`: adds the requirement providing the `natfrp` source with its
  `status` path, its three reads, its snapshot entry shape, its identity rule
  (the collection instant), its banned-account shape, and its failure semantics;
  and the requirement that the source collects with an access key the reader
  stores, kept device-local and out of the sync document.
- `settings`: adds the requirement that the Settings dialog hosts a SakuraFrp
  credentials control in its sources section, mirroring the X credentials
  control.

## Impact

- `src-tauri/src/sources/` — new `natfrp.rs` plus one registration line in
  `mod.rs` (and its entry in the tests that enumerate source names); the module
  holds the token the way `x.rs` holds its cookie.
- `src-tauri/src/db.rs` — a new `meta` key holding the natfrp access key, with
  load/save helpers and tests, modelled on `x_cookie`.
- `src-tauri/src/lib.rs` — `load_natfrp_token` / `save_natfrp_token` commands,
  and the startup load into the source, modelled on the X cookie commands.
- `src/components/SettingsDialog.vue` and `src/api.ts` — the SakuraFrp section
  in the dialog's sources tab, and its bridge calls.
- `src-tauri/src/fetch.rs` — no change: the source returns the shared
  `ParsedFeed`, so storage, sanitising, and sync pairing are reused as-is.
- External dependency: `api.natfrp.com/v4` (SakuraFrp API v4, authenticated by
  the reader's own access key) becomes another upstream alongside the existing
  sources' publishers.
- No database schema change (one new `meta` row), no sync-document change.
