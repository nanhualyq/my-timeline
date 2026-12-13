# Proposal: reading-screen-header-and-star-fab

## Why

On a narrow viewport the reading screen's chrome is split in two: the title opens the
scrolling article while the feed, publication time, star and menu sit in a bar fixed at
the foot of the screen. The line that says *what* the reader is looking at therefore
scrolls away from the controls that act on it, and the block reads as two unrelated
fragments rather than one header.

Putting the whole bar back at the top would re-create the problem `bottom-action-bars`
solved — the top of a phone is the region a thumb reaches last, and the star is the one
article action a reader takes without leaving the article. So the star needs a home of
its own in the thumb's arc instead of riding along with the header.

## What Changes

- On a narrow viewport the reading screen regains a **fixed top header**: the entry's
  title as the link to the original article on the first line, and the muted feed and
  publication time beside the action-menu control and the return control or unread
  figure on the second. The title no longer opens the scrolling article, and scrolling
  the article no longer moves it.
- The star **leaves the header on a narrow viewport** and becomes a persistent,
  semi-transparent floating control at the bottom-right of the reading screen: one
  activation toggles the entry's star, a long press opens the reading pane's action
  menu — the same menu the header's control opens. The star stays inline on every
  layout (it is never an item of the menu) and keeps a target of at least 44 × 44 CSS
  pixels on a touch layout.
- The reading pane's action menu gains **"Back to top"**, which returns the article to
  its beginning. The menu's item list stays the same on both layouts, so the item is
  offered on a wide layout too.
- The entry list's bottom bar, the wide layout's header, the row gestures, the entry
  swipe, and the menu's other items are unchanged. The list screen keeps its controls
  at the foot; only the reading screen moves.
- Transient bottom overlays (undo bar, notice stack) keep clear of the floating control
  on the reading screen, where there is no longer a foot bar to publish an offset from.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `rss-reader`: the reading pane header requirement's narrow branch — a fixed header
  carrying the title, the muted meta line and the menu control, with the title no
  longer scrolling with the article and the star no longer among the header's toggles.
- `mobile-shell`: the reading screen's structure on a narrow viewport (fixed header
  instead of a foot bar), where its star and menu control live (floating control plus
  the header's menu control), the long press that opens the menu, the menu's new
  "Back to top" item, and the touch-target and system-inset requirements that point at
  the reading screen's controls.

## Impact

- `src/components/ReadingPane.vue` — the narrow branch of the header keeps the title
  (one copy, no longer duplicated inside the scroll content), the star button is
  removed from it, a floating star control is added, and `scrollToTop` joins the
  exposed methods.
- `src/App.vue` — `paneMenuItems` gains "Back to top" with its handler; the
  touch-target enforcement selectors and the bottom-overlay offset for the reading
  screen are re-pointed, since that screen publishes no foot-bar height any more.
- `src/lib/gestures.ts` — if the floating control reuses the pane's drag hook, the
  long-press must not also fire the control's click, and a drag beginning on the
  control must still reach the entry swipe.
- Tests: `narrowLayout`, `touchTargets`, `touchGestures`, `leadCover`,
  `articleMedia`, `app` all assert parts of the current narrow reading screen.
- No backend, database, or IPC changes.
