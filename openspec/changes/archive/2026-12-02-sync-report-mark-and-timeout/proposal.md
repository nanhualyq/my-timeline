## Why

The transient sync report stays on screen until it is dismissed, whether it succeeded or failed. A successful sync is the common case and its sentence ("Sync: uploaded local changes") has nothing left to act on, so it parks itself over the bottom of the entry list until the reader takes a hand off the keyboard or off the feed to click it away — and the report gives no mark at a glance, so telling "it worked" from "it failed" on a phone means reading the sentence. A failure is the report worth keeping, and it is exactly the one the current behavior treats like the successes.

## What Changes

- The report carries an outcome mark: a green check for an outcome that did not fail (`synced`, `created`, `nothing_changed`) and a red cross for `failed`. The mark is a filled status badge, not a bare glyph, so it does not read as a second dismiss control beside the existing `×` button.
- A successful report retires on its own after 4 seconds — the same window the refresh panel's summary already lingers for — so it never needs a click to get out of the way.
- A failed report keeps its current behavior: it stays until it is dismissed, because the reason it names is the one thing here worth reading twice.
- The dismiss button stays where it is and keeps its glyph; the badge is decorative for assistive technology, since the sentence still says "Sync:" or "Sync failed:".
- The same rules apply to both entry points, because the list control and the `y` key already share one notice: no change to what a sync does, what it reports, or how the view refreshes after it.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `webdav-sync`: the transient report of a sync's outcome gains a mark that states its outcome at a glance and a lifetime that depends on that outcome — a success retires by itself, a failure waits to be dismissed.

## Impact

- `src/components/SyncNotice.vue`: renders the outcome badge and owns the retirement timer for a non-failed status; the component's doc comment (which currently explains why it never times out) is rewritten.
- `src/App.vue`: nothing new — `syncReport` is replaced by a second sync exactly as today, so a re-armed timer has to live in the component whose prop changes, not in a second timer beside the undo offer's.
- `src/__tests__/app.spec.ts` and `src/__tests__/keyboard.spec.ts`: the existing sync-report assertions keep passing on the reported text; new specs cover the badge per outcome and the success-only retirement.
- No Rust, API, or storage change: the notice is rendered from the status the frontend already has.
