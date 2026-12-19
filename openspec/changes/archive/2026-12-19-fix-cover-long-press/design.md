## Context

The long press is one timer in `src/lib/gestures.ts`: `useHorizontalDrag` arms a `setTimeout(LONG_PRESS_MS = 500)` in `onPointerDown` and clears it in `reset()`, which every path reaches — a `pointermove` beyond `DRAG_SLOP` (8 px), `pointerup`, `pointercancel`, and a fresh `pointerdown`. The listener is bound on `li.entry` (`@pointerdown` in `src/components/EntryList.vue`), so a press that lands on any child bubbles to it.

The cover is `<img class="entry-cover">`, a 5.25 rem-wide decorative thumbnail (`alt=""`, `loading="lazy"`) inside `.entry-surface`. The row sets `touch-action: pan-y`, and `.entry.touch-row` sets `user-select: none` and `-webkit-touch-callout: none` — the latter is iOS-only and does nothing for Chromium on Android.

Observed (reported on device): a long press over the text of a row opens the menu; a long press landing on the cover produces nothing at all — no app menu, no native UI, no error.

Hypothesised mechanism, now measured — see **Measured below**, which replaces this paragraph's speculation with the event sequences actually recorded on the emulator. In short: with trusted input Chromium fires `contextmenu` at ~505–520 ms after touch-down and then `pointercancel`, racing the app's own 500 ms timer; over the cover the native context menu targets the image itself. The cancel lands on the window listener, `finish(false)` runs, `reset()` clears the timer, and the menu never opens — which is the reported "nothing appears". The same stack is documented as the root cause of a nearly identical bug in ZoneMinder/zmNinjaNg#152 (Android WebView, works on iOS where `-webkit-touch-callout: none` suppresses the native gesture), and `w3c/pointerevents#503` records Chrome firing `contextmenu` then `pointercancel` on a long tap of an `<img>`.

## Measured on the emulator (task 1)

Setup: the installed debug build already held a feed whose three rows all render loaded `.entry-cover` images (`naturalWidth` 800), so the baseline measurement ran on those rows; the local fixture feed (`adb reverse tcp:8899`) was added later, through the app's own `add_feed` invoke, to give the behavior pass a deterministic six-row feed of its own. Viewport 411×914 CSS px; cover of row 1 at x 12–96, y 33–135.

Two input routes behave differently, and only one exercises Chromium's own long-press recognition:

- **CDP `Input.dispatchTouchEvent`** (the route AGENTS.md normally recommends): no `contextmenu` and no `pointercancel` ever fire, on the cover *or* on the title. The app's menu opens at ~500 ms in both cases, and the release then synthesises a `click` on `.touch-menu-overlay` that closes it again — so this route shows no cover/title difference at all, and cannot reproduce the report. Synthesised touch skips the browser's long-press → context-menu path.
- **Trusted input** (`adb shell input swipe x y x y 700`, a real `MotionEvent` through the full pipeline): Chromium fires `contextmenu` at ~505–520 ms after touch-down and `pointercancel`/`touchcancel` shortly after, on every press. Measured sequences (ms from `pointerdown`):

  | run | target of `contextmenu` | app `MENU-OPEN` | `contextmenu` | `pointercancel` | menu after release |
  | --- | --- | --- | --- | --- | --- |
  | cover 1 | overlay (menu had just opened) | 504 | 509 | 547 (43 ms after menu) | open |
  | cover 2 | overlay (menu had just opened) | 506 | 514 | 600 (94 ms after menu) | open |
  | cover 3 | **`entry-cover`, before the app's menu** | 521 | 517 | 612 (91 ms after contextmenu) | open |
  | title (control) | overlay (menu had just opened) | 505 | 507 | 557 (52 ms after menu) | open |

  Run 3 is the predicted race in the open: Chromium's image-targeted `contextmenu` beat the app's timer by 4 ms, and only the ~91 ms lag before the cancel let the menu open anyway. The emulator's timing therefore *reproduces the mechanism* but not the failure — every press still opened the menu, whereas the reporter's device loses the race outright. The difference is timing- and build-dependent, which is exactly why the fix must remove the cause (an image under the finger) rather than depend on winning a few milliseconds.

  Also learned: the WebView fires `contextmenu` on a long press regardless of node type (a plain `div` produced one), so suppressing the browser's default on the row (decision 2) is a real guard, not a formality; and because the app's menu opens *before* Chromium's context menu fires, a `pointercancel` after that point is harmless — only a cancel before ~500 ms kills the gesture.

## Goals / Non-Goals

**Goals:**

- A long press that lands on a row's cover opens the row's actions menu, identically to a press on the title.
- No browser-native image menu or drag is ever offered over a row on a touch layout.
- Nothing else about the row's gestures changes: tap opens, vertical scroll scrolls, the pull pulls, a motionless press elsewhere still cancels on movement, the leftward drag still stars.
- The claim is verified by driving the real app on the emulator and asserting the event sequence — never by screenshot (AGENTS.md).

**Non-Goals:**

- Images outside the list rows: the reading pane's lead image, the media gallery, and article body images keep their current native behavior (the user chose row covers only).
- Changing `LONG_PRESS_MS`, `DRAG_SLOP`, the drag/pull machines, or anything on a pointer layout.
- iOS-specific work beyond what already exists (`-webkit-touch-callout: none` on the row).

## Decisions

### 1. Take the cover out of the browser's hit test: `pointer-events: none` on `.entry-cover`

The cover carries no interaction of its own — it is decorative, its `alt` is empty, and every gesture that starts on it should belong to the row anyway. Making it transparent to hit testing means the node under the finger is `.entry-surface`/`li.entry`, never an image, so Chromium has no image to run its context-menu/drag long-press on and nothing to cancel the pointer stream for. The `@error` handler and lazy loading are unaffected: neither depends on hit testing.

Alternatives considered:

- `draggable="false"` / `-webkit-user-drag: none`: removes the drag half only; the node stays hit-testable, so the context-menu half can still start and still cancel the stream.
- `preventDefault()` on `contextmenu` alone: Chromium fires `pointercancel` after `contextmenu` regardless of whether the default was prevented (Chromium issue 41456307 shows the cancel on desktop right-click with the menu suppressed), so preventing the menu does not reliably keep the pointer alive.

### 2. Stop returning early in the row's `contextmenu` handler on a touch layout

`onRowContextMenu` currently does nothing when `props.touch` is true, which leaves the browser free to act on the event. On a touch layout it should `preventDefault()` and stop: the row's own menu is the only menu a row offers there. This is belt-and-braces under decision 1 — it costs nothing, and it covers any other node Chromium might one day treat as a long-press target inside a row.

### 3. Contingent fallback: do not let a browser-initiated cancel swallow an armed, motionless press

**Not adopted — measured unnecessary.** After decisions 1 and 2, four trusted-input long presses (three on covers, one on the title) produced no `pointercancel` at all before the menu opened, so there was no cancel to tolerate. Left as an unimplemented option with its trigger condition recorded: if a future WebView cancels an inert, motionless press before ~500 ms, this is the lever.

### 4. Verification: trusted input on the emulator, simulated events in jsdom

- **Emulator (authoritative):** build/install the debug APK, add a fixture feed whose entries have covers (`adb reverse`, per AGENTS.md), then hold a **trusted** press — `adb shell input swipe <dx> <dy> <dx> <dy> 700`, device px = CSS × dpr — at the centre of `.entry-cover`, with a temporary listener recording `contextmenu`/`pointercancel`/`pointerdown` and a `MutationObserver` marking when `.touch-menu` appears, and assert through `Runtime.evaluate` that the menu is open after release and that the entry did not open. Trusted input rather than CDP `Input.dispatchTouchEvent`: measured below, CDP-held presses never reach Chromium's long-press → `contextmenu` path at all. Also re-check a plain-text long press, a scroll, a tap, a leftward drag, a flick, and the pull on the same build.
- **jsdom (regression pinning):** jsdom cannot reproduce Chromium's native image gesture, so it pins only what is ours: a `pointerdown` dispatched on the element inside `.entry-cover` bubbles to the row handler and opens the menu after the timer; `contextmenu` on a touch row is default-prevented; a press that moves beyond the slop still opens nothing.

## Risks / Trade-offs

- [`pointer-events: none` silently changes something we have not thought of] → The cover has no hover, cursor, or selection behaviour of its own; the existing cover tests (render, broken-cover drop, lazy attribute) run unchanged and would catch a rendering regression. The emulator pass re-checks that a broken cover still collapses the row identically.
- [Decision 3, if adopted, opens a menu after a scroll that cancels without prior movement] → Only adopt it if measurement shows it is needed; if adopted, the scroll case is verified on the emulator specifically (a flick started on a cover must not leave a menu behind).
- [The inferred mechanism is wrong and the real cause is something else] → Task 1 records the actual event sequence before any fix is written; the design's decisions are then re-checked against what was measured, and the change's `design.md` updated with the finding (AGENTS.md: record what implementation learns).
- [Fixing only the cover leaves the next decorative image in a row to reintroduce the bug] → Decision 2 suppresses the browser's menu over the whole row regardless of node, so a future image added to a row inherits the protection.

## Measured after the fix (tasks 2.3, 4.1, 4.2)

Decisions 1 and 2 in place, rebuilt and reinstalled, same trusted-input procedure:

| run | target of `pointerdown` | `contextmenu` target | `pointercancel` | menu after release |
| --- | --- | --- | --- | --- |
| cover, row 1 | `entry-surface` (not the image) | `entry-surface` | none | open |
| cover, row 2 | `entry-surface` | `entry-surface` | none | open |
| cover, row 3 | `entry-surface` | overlay (menu had just opened) | none | open |
| title (control) | `entry-title` | `entry-title` | none | open |

What changed: the hit test under the finger is the row's surface, never an image; Chromium's `contextmenu` still fires at ~500 ms but now lands on a node whose default the row suppresses, so the pointer stream is never cancelled and the release neither closes the menu nor opens the entry (`active` row null, reading screen not visible). Decision 3 was therefore not needed.

Behavior pass, all with trusted input and asserted through `Runtime.evaluate`, not screenshots:

- A press on a cover that moves past the slop → `pointercancel` from the browser's scroll claim at 176 ms, no menu, list scrolled to `scrollTop` 173.
- A fast flick from a cover → same, `scrollTop` 95, no menu.
- A tap on a cover → the entry opens (reading screen visible, row active); system back closes it again.
- A leftward drag starting on the cover (90 px, past the 72 px commit) → the row starred; the same drag again → unstarred.
- A downward pull at the top starting on a cover → the pull follows the finger (`translateY` 33 → 88 px, hint reading "Release to refresh"), no menu, list back at rest on release.
- A held press on the title → menu opens, unchanged from before the fix.

### What implementation learned (recorded per AGENTS.md)

- **CDP `Input.dispatchTouchEvent` does not exercise Chromium's long-press recognition on this WebView.** Every CDP-held press (cover and title alike) produced no `contextmenu` and no `pointercancel`, and the release synthesised a `click` on `.touch-menu-overlay` that closed the menu again — a sequence trusted input never produces, because a real long press consumes the tap and no `click` follows. Long-press behavior must therefore be measured with `adb shell input swipe x y x y <ms>` (a trusted `MotionEvent`); CDP touch remains fine for JS-driven gestures (drags, taps, pulls), which it drove correctly throughout the pass above.
- The WebView fires `contextmenu` on any held press — over an image *and* over plain text — so suppressing the row's default (decision 2) is what keeps the browser from taking the touch, not merely the removal of the image from the hit test.
- Pressing system back while no menu is open closes the activity (the process exits), which looks like an app crash in logcat (`exited cleanly (0)`); harnesses should close a menu through its cancel control instead.

## Migration Plan

None: a single-release behavior fix, no data, schema, IPC, or API changes, no rollout ordering. Rollback is reverting the commit.

## Open Questions

None. The mechanism question is settled empirically by task 1 rather than deferred, since its answer selects between decision 1+2 alone and decision 1+2+3.
