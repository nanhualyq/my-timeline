# Tasks: empty-list-and-pull-feedback

## 1. The empty list's message

- [x] 1.1 Give `EntryList` the two library facts the four empties need — `hasFeeds` and `librarySize` — passed from `App.vue` as `feeds.length > 0` and `counts.all_entries`, which `refreshCounts()` sets in the same `Promise.all` as the feed list so the two cannot disagree; verify with `npm run check` that both props are required and typed
- [x] 1.2 Replace the bare "No entries." line with a centred block — glyph badge, title, hint — whose title, hint and glyph come from one set of conditions (no subscriptions / no articles at all / caught up / nothing in this scope / nothing starred), and hide the end-of-list marker while the list is empty as it already does; verify with the empty-state cases in `entryList.spec.ts` that each condition renders its own words and that rows suppress the message (`npm test`)
- [x] 1.3 Make the unread view say "You're all caught up" only when the library actually holds articles, so a subscription that has produced nothing is not described as read; verify with the `librarySize: 0` case in `entryList.spec.ts` (`npm test`)

## 2. The empty list's action

- [x] 2.1 Offer exactly one action from the same conditions that chose the words — "Add a feed" emitting a new `openSettings`, "Show all entries" emitting `setView("all")`, "Check for new articles" emitting `refreshAll`, and none for the Starred view — and disable it while `busy`; verify with the four action cases in `entryList.spec.ts`, including that the caught-up case emits no `refreshAll` and the empty-library case emits no `setView` (`npm test`)
- [x] 2.2 Wire the new emit in `App.vue` to the existing `openSettings()`, and add `.empty-action` to the touch-target rule in `App.vue` so it is at least 44 px tall where the primary pointer is a finger; verify with `npm run check` and by measuring the button in Chromium at a 1400 px window (102 x 32 px on a pointer layout, 44 px minimum under `[data-input="touch"]`)
- [x] 2.3 Cover the wiring from the container, not only the component: an app with no feeds shows "No subscriptions yet" and its action opens the settings dialog, and an app with feeds but no articles asks for a check that issues `refresh_feed`; verify with the new `the empty list` block in `app.spec.ts` (`npm test`)

## 3. The pull's own indicator

- [x] 3.1 Add the slot behind the list — an absolutely positioned box inside a new `.list-body` wrapper — and drive its height and the list's `translateY` from one computed value, so the box is exactly the gap the pull opens; verify from the `style` attribute in `entryList.spec.ts` that a 40 px drag puts 20 px of list and 20 px of box on screen together (`npm test`)
- [x] 3.2 Say what the gesture is doing: "Pull to refresh" below the commit distance, "Release to refresh" at it, with a glyph that rotates with the travel, and fade the words in with the distance; verify with the pull cases in `entryList.spec.ts` that the words change at the same distance the gesture commits at (`npm test`)
- [x] 3.3 Keep the slot behind the rows — `.entries` gets `position: relative`, `z-index: 1` and an opaque background, since an absolutely positioned sibling paints above a non-positioned block — and give both halves the same 200 ms travel, disabled by a `following` class while the finger owns them; verify in Chromium with `elementsFromPoint`: `.entries` precedes `.pull-hint` over the slot at rest, and the words sit above `.list-body` in the gap

## 4. The refresh's own answer

- [x] 4.1 Add `pullRefreshing` to `App.vue`, set it when the pull commits, and clear it in the runner's `onDone`; verify with the "holds the refresh on screen until the run settles" case in `touchGestures.spec.ts`, which holds `refresh_feed` open and asserts the words and the list's 56 px position (`npm test`)
- [x] 4.2 Bound the case where no run starts — clear it after 600 ms when `refreshScope` returns false, so a pull that found nothing due still answers; verify with the acknowledgement case in `touchGestures.spec.ts` (`npm test`)
- [x] 4.3 Close the path where the runner reuses a finished run and fires neither `onStart` nor `onDone`: return early only when `started && refreshRunner.isRunning()`, otherwise fall through to the acknowledgement; verify by reading `createRefreshRunner().start()` in `src/lib/refresh.ts` against the check, and note it in design.md
- [x] 4.4 Let the finger take the slot back while a refresh is still running, without the box collapsing under it (`max(pull, hold)`); verify with the third case in `entryList.spec.ts`'s pull block (`npm test`)

## 5. Verification and bookkeeping

- [x] 5.1 Run the default set — `npm run check`, `npm test`, `cd src-tauri && cargo test` (no backend change) — and confirm all green
- [x] 5.2 Measure the real geometry and the real gesture in Chromium over CDP, per AGENTS.md's "picking the layer" row for layout: the empty block centred in the scroll port (delta 0 px) with its badge, title and button on both a 1400 px window and 411 x 914, and a full touch drag on the narrow layout — 20 px at a short pull, 70 px and "Release to refresh" past the threshold, the 96 px cap, "Refreshing…" on release, and the slot closed 600 ms later when no feed was due
- [x] 5.3 Confirm the wide layout and the refresh panel are untouched: the header's refresh button still spins on `busy`, the panel still reports every run, and no indicator appears where the pull does not exist; verify with the existing wide-layout and refresh-panel tests (`npm test`)
- [x] 5.4 Run `openspec validate empty-list-and-pull-feedback --strict`, and record what implementation found (the finished-run reuse, the fake-timer ordering, the paint-order check) in design.md before checking this off
