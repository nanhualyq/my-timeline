# Design: reading-screen-header-and-star-fab

## Context

See proposal.md for why. The parts of the current code that shape the approach:

- `ReadingPane.vue` renders **two title copies** today: wide puts it in `.pane-header`,
  narrow puts it at the top of the scroll content (`.content > .pane-title`), with a
  comment requiring the two branches to stay in step. The narrow header is the same
  header element repositioned by CSS — `.narrow-header { order: 2; border-top; … }`
  inside the flex column `.reading-pane`.
- The star button is one element in `.pane-actions`, rendered on every layout; on
  narrow it lands in the foot bar. The read toggle and the previous/next steps are
  `v-if="!props.narrow"` and live only in the menu on narrow.
- `App.vue` publishes the active foot bar's height as `--action-bar-h` from a
  `ResizeObserver` keyed on `.pane-header.narrow-header` / `.list-header.narrow-header`,
  and `NoticeStack` reads it to ride above the bar. `UndoBar` is rendered *inside*
  `NoticeStack`, so that one component owns the whole bottom overlay column.
- `gestures.ts` already holds `LONG_PRESS_MS`, `DRAG_SLOP`, the drag state machine, and
  a capture-phase click suppressor used so a drag never also fires a tap. The row menu
  gets its "long press does not also open the row" behavior **emergently**: the modal
  sheet covers the row before the finger lifts, so the synthesised click lands on the
  common ancestor instead of the row.
- Specs that pin today's narrow reading screen: `rss-reader`'s "The reading pane
  header is a compact single block", and four `mobile-shell` requirements (separate
  screen, actions in one menu, touch targets, system insets).

## Goals / Non-Goals

**Goals:**

- One cohesive fixed header on the narrow reading screen: title, muted meta line, menu
  control, return control or unread figure.
- The star reachable with the thumb that is already reading the article, through a
  visible control with no gesture to discover.
- Wide layout, entry list, row gestures, entry swipe, menu contents (plus the new
  item), and back-navigation unwinding unchanged.

**Non-Goals:**

- No new gesture vocabulary: no double tap, no circle, no multi-finger tap anywhere.
- No change to the entry list's bottom bar, and no floating control on the wide
  layout.
- No promoted previous/next or share controls, and no second menu.
- No change to the share payload's title handling, the sanitizer, or any backend code.

## Decisions

### D1: The header keeps one title copy, and the scroll content loses its own

The narrow branch of `.pane-header` renders the title again and the `v-if="props.narrow"`
copy inside `.content` is **deleted**, not hidden. Only one title exists in the DOM on
every layout, which retires the "two copies must stay in step" hazard the previous
change introduced rather than adding a third. `articleText()` reads `.content-html`, so
the share payload is untouched — and the title now travels outside the scroll port on
narrow too, exactly as it already does on wide.

*Alternative considered:* keep the narrow copy inside the article and drop it from the
header with CSS. Rejected: `display:none` still leaves duplicate links for assistive
technology, and the whole point is that the title belongs to the header.

### D2: The header stays in-flow; nothing is `position: fixed`

`.reading-pane` is already a flex column: header (`flex-shrink: 0`) then `.pane-body`
(`flex: 1`). Narrow simply stops applying `order: 2`, `border-top`, and the compact
padding, and restores `border-bottom` — the header is the first child exactly as on
wide. The article's height becomes viewport minus header height.

**Recorded cost:** because the title no longer scrolls away, the article keeps roughly
two lines less height than today for its whole length. Accepted: the header's cohesion
is what this change buys, and a sticky title was the choice the reader made before
`bottom-action-bars` moved it into the text.

### D3: The floating control is gated on `narrow`, not on `touch`

A narrow desktop window has no star in its header either, so it gets the floating
control; a wide tablet keeps the header star it has always had (the `touch`
affordances follow pointer coarseness, the column count follows width — this control
follows the header that hosts its sibling). Long press works for a held mouse button as
well as a finger, so no second route is needed for a fine pointer.

### D4: One control, two activations — and the long press must not leak a click

The floating control toggles the star on click and opens the pane's action menu on a
long press (`LONG_PRESS_MS`, cancelled past `DRAG_SLOP`, matching the row's rule).

It does **not** join the pane's swipe state machine. A drag that begins on a control
whose entire job is a reliable single tap would have to resolve "tap or swipe" on a
10 px jitter, and `suppressClick` would swallow the star whenever it lost. The cost is
that a swipe starting on the control does not turn the page — a blind spot of one
control's worth of the corner, accepted over a star that sometimes does nothing.

The long press sets an explicit "the menu owns this press" flag, and the click
that follows a hold is swallowed **once, at capture on the window** — not on the
control. The row menu gets the equivalent effect emergently, from the modal sheet
happening to cover the row before the finger lifts; measured on the device, that
geometry works against this control instead: the sheet appears *under the finger
while the hold is still in progress*, so the release's click lands on the sheet.
At this control's bottom-right position that is the sheet's **Cancel button**, and
the menu dismissed itself the moment it opened (mounted at 669 ms, gone at
999 ms). Capture on the window is the only place that sees the click before the
element it lands on, and it covers both outcomes — the sheet's Cancel here, the
control's own star there. The flag lives until the next press, the next click, or
a cancel: a click always implies a press first, so a deliberate tap that follows
can never be the one eaten.

### D5: `--action-bar-h` stops covering the reading screen; notices publish their own height

With no foot bar on the reading screen, `syncActionBar`'s `.pane-header.narrow-header`
selector must go — otherwise the reading screen would publish its *header* height and
push the notices up from the bottom for no reason. The list keeps publishing as it
does; on the reading screen the property is removed and the notice column returns to
`safe-area-inset-bottom + 0.75rem`, which is exactly where the floating control sits.

So `NoticeStack` publishes its own height as `--notice-stack-h` (removed when empty),
and the control's bottom offset reads `calc(env(safe-area-inset-bottom) + 0.75rem +
var(--notice-stack-h, 0px))`. This mirrors the mechanism already in place in the
opposite direction.

*Alternative considered:* let a notice cover the control while it lasts. Rejected for
the same reason the archived `bottom-action-bars` design rejected it — `NoticeStack`
reports refresh and sync outcomes that can outlive a glance, and a control that
disappears under a report is a control the reader stops trusting.

### D6: The menu gains "Back to top" as its last item, always available

The item list is deliberately identical on both layouts, so the item appears on wide as
well; wide has `pane-scroll-up`/`pane-scroll-down` bindings but no command that returns
to the beginning, so it is not redundant there. It is placed after *next entry*, keeping
the share/read/navigation grouping intact.

It is **enabled even at the top of the article**, which is a deliberate exception to
"present but unavailable": that rule exists for the ends of the list, where the reader
can see a direction that will not move. "Nothing to scroll to yet" is not visibly
different from "already there", and tracking scroll position would mean the pane
publishing state to `App.vue` for no observable gain. The pane's existing
`scrollTop = 0` on entry change makes the common case a no-op anyway.

Implementation is a `scrollToTop()` alongside `scrollByScreens()` in the pane's exposed
methods, called from `choosePaneMenu`.

### D7: Legibility over content

The control is semi-transparent by choice, so its glyph carries the state (☆ / ★ with
`aria-pressed`, the same vocabulary the row and header star use) on a translucent
scrim, and its pressed state raises the background the way `.icon-toggle:active` does.
Opacity is tuned against a real cover image on the emulator, not against a white
background — a star that reads on paper and vanishes on a photograph is not done.

### D8: Touch-target enforcement gains the new control

The `:root[data-input="touch"]` block in `App.vue` is written so that a control added
to a header, pane, or dialog cannot quietly end up too small; the floating control is
added to it (or carries `.touch-target`) rather than being exempt as "not a header
button". Its 44 × 44 minimum is asserted with the rest.

### D9: The inverted scenario forces a requirement to be retired and re-added

A delta may not drop a scenario the current spec still has: `openspec validate`
(and the archive step behind it) compares scenario names exactly, and the only
delta operation that discards them is `REMOVED`. "The title scrolls with the
article" is not a name that survives the header coming back, so that one
requirement is retired as `REMOVED` — with the reason and the migration spelled
out — and re-added as **"The reading screen is a separate screen on narrow
viewports"**, which keeps every scenario of the original that still holds and
replaces the inverted one with "The title stays with the header". `ADDED` and
`REMOVED` cannot name the same requirement (the CLI rejects it as a cross-section
conflict), which is why the name moves from *pane* to *screen* — the term the
requirement's own scenarios already use. The other three requirements are plain
`MODIFIED` blocks that keep their scenario names verbatim, with "The star stays
inline" and "Bottom bars clear of the navigation area" kept as names even though
their content now points at the floating control.

## Risks / Trade-offs

- **The header eats article height permanently** → accepted and recorded in D2; the
  alternative (a sticky title that scrolls away under a fixed control row) was the
  choice `bottom-action-bars` reversed and is not being reopened here.
- **A long title wraps in the header on narrow**, which can push it past two lines at
  320 px → free wrapping, matching the wide header's existing rule; the meta line keeps
  its ellipsis so the controls never leave the second line. Re-measure at 320 px on the
  emulator before calling it done.
- **jsdom proves nothing about position** → per AGENTS.md, `npm test` asserts structure
  and class contracts (title in the header, no title in the scroll content, control
  present, menu item present), while `order`, "header at the foot", and the control's
  real geometry are asserted only by a CDP pass with `getBoundingClientRect()` on the
  emulator.
- **The long-press flag could eat a legitimate tap** if it were never cleared → it is
  consumed by the very next click and cleared on pointer cancel and on menu close, and
  a test drives press → hold → release → tap in sequence.
- **Spec cross-references** in `keyboard-navigation` describe the cursor-row `s` key,
  not the pane's star, and are unaffected; `bulk-mark-read` and `entry-starring`
  refer to the *list's* bottom bar and are unaffected.

## What implementation found

Four things the build and the device pass settled that the planning pass could not,
each of which changed the code or the plan:

1. **The narrow header wrapped to three lines at 320 px.** Flexbox breaks lines on
   an item's *hypothetical* main size — its `flex-basis` — and the meta line is
   `white-space: nowrap`, so at 320 px its own content width alone exceeded the
   header and pushed the controls onto a third line (measured: 132 px of header).
   `flex: 1 1 0` gives it a zero base so it always shares the second line and grows
   into what the controls leave (measured: 108 px, figure and controls centred on
   the same line). The 411 px reference AVD never showed this: there the line
   happened to fit.
2. **The planned offset double-counted the safe-area inset.** `.layout` already
   carries `padding-bottom: env(safe-area-inset-bottom)` and the pane sits inside
   it, so adding `env()` again in `.star-fab` would have lifted the control by a
   second inset. The expression is `calc(1.5rem + var(--notice-stack-h, 0px))`:
   measured at rest, 48 px above the viewport bottom — 24 px of inset + 24 px of
   offset — and with an 84 px report on screen, 132 px, twelve pixels clear of the
   report's top edge. The notice column keeps its own `env()` because it is
   `position: fixed` and therefore laid out against the viewport rather than inside
   the padded box.
3. **jsdom cannot verify any of that.** It never injects a component's stylesheet,
   so the offset expression, the header's position, and the 44 px target are
   asserted only by the emulator pass (CDP `getBoundingClientRect`), exactly as the
   archived `bottom-action-bars` design warned. Task 2.3's jsdom half was dropped
   for that reason and its measurement done on the device; jsdom instead asserts
   the structure, and the hold test dispatches the release click on the sheet where
   the device found it.
4. **`Emulation.setDeviceMetricsOverride` is a no-op in Android WebView.** The
   command answers `{}` and `innerWidth` never changes, so the device-toolbar route
   to a 320 px viewport does not exist here. What works is the display itself:
   `adb shell wm size <width*dpr>x<height*dpr>` with the density left alone (420 →
   2.625 CSS px per device px, so 840×2100 is 320×800 CSS and 2688×1512 is
   1024×576), reverted with `wm size reset`. That is how both the 320 px header and
   the wide three-column check were measured.

## Migration Plan

Frontend-only, one release, no data or IPC changes. Rollback is a plain revert. Wide
layout users see no change at any point; narrow users get the header back and the star
in the corner.

## Open Questions

None blocking. Deferred by decision, not skipped: whether the control should fade while
the article is scrolling (it is permanent by the reader's choice; a fade would be a
follow-up), and whether it should also appear on a wide coarse-pointer device.
