## Why

An entry list with no rows answers with a single italic line — "No entries." —
that says nothing about *which* emptiness the reader is looking at or what
would change it, so a fresh installation, a library that has been read
through, and a scope with nothing in it all look like the same dead end. The
one-pane layout refreshes by pulling the list, and the list snapped back to
rest the moment the finger left: a reader who pulled got no answer at all
unless a refresh panel happened to open, which it does not when nothing was
due.

## What Changes

- The empty list states which of the empties it is — no subscriptions, a
  subscription that has produced no articles, an unread view with nothing
  left unread, a scope with no rows, or a Starred view nobody has starred
  into — and offers at most one action that would change that state: add a
  feed (opening Settings, where the subscription form lives), show all
  entries, or check for new articles. A Starred view with nothing in it
  offers no action, because it has none to offer.
- The pull reports itself while the finger is down: the list follows the
  finger and the gap it opens carries the words "Pull to refresh", turning to
  "Release to refresh" at the distance that commits.
- Releasing past the threshold no longer snaps the list back. It holds the
  list open on "Refreshing…" until the refresh the gesture asked for settles,
  and shows the same answer for a short, bounded time when the gesture found
  nothing to fetch — a pull that starts no run still gets an answer.
- **BREAKING**: none. The refresh panel keeps reporting the run exactly as it
  does for every other trigger; the list's own indicator is additive.

## Capabilities

### New Capabilities

- `entry-list-empty-state`: what an entry list holding no rows says about why
  it is empty, and the single action it offers to change that.

### Modified Capabilities

- `touch-gestures`: the pull requirement that today states the pull "needs no
  indicator of its own" now requires the pull to carry its own indicator, from
  the moment the gesture is claimed until the refresh it asked for settles.

## Impact

- `src/components/EntryList.vue` — the empty state's markup and styles, the
  slot behind the list that carries the pull's feedback, and the new `hasFeeds`
  / `librarySize` / `pullRefreshing` props and `openSettings` emit.
- `src/App.vue` — `pullRefreshing` state with its acknowledgement timer, the
  two library facts the empty state reads, and the touch-target rule for the
  empty state's action.
- Tests: `entryList.spec.ts`, `touchGestures.spec.ts`, `app.spec.ts`.
- Specs: `touch-gestures` (one requirement reworded), `entry-list-empty-state`
  (new).
