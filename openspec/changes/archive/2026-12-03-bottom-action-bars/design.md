# Design: bottom-action-bars

## Context

On the narrow (one-pane) layout both screens keep their controls at the top of the display: the entry list's header (drawer toggle, All/Unread tabs, batch mark-read, sync) and the reading screen's header, whose second line holds the unread figure or return control, feed and publication time, star, and action-menu control. The narrow reading header is already a two-line grid whose own comments warn that "a fifth button would leave the feed-and-date line unreadable", and the narrow list header already wraps (`flex-wrap: wrap`) to keep its actions reachable. The top of a phone screen is also the hardest region to hit one-handed.

Decisions made in exploration (see proposal.md for why):

- **Everything** on the list screen moves down — not just the action buttons. The list starts at the top of the viewport with no header row.
- On the reading screen the **whole second line** moves down; the title stays "at the top" only in the sense that it opens the scrolling article — it is not fixed.
- The title **scrolls with the article** (user choice over a sticky title bar).
- The narrow list's progress footer ("N / M entries viewed") is **dropped** (user choice over merging it into the bar).
- Scope is the **narrow layout only**; wide layout behavior is untouched everywhere.

## Goals / Non-Goals

**Goals:**

- Every narrow-layout control sits in a bar at the foot of its screen, within thumb reach one-handed.
- Wide layout, desktop behavior, gestures (swipe, pull-to-refresh, long-press), and menu contents are unchanged.
- Touch-target (44 px) and safe-area rules keep holding for the relocated controls.
- The floating bottom overlays (undo bar, notices) remain usable alongside the new bars.

**Non-Goals:**

- No new controls: no promoted prev/next buttons, no share button, no bottom navigation for the sidebar (the drawer toggle simply relocates).
- No change to menu contents, gestures, sync/refresh behavior, or any backend code.
- No change to the wide layout, even on coarse-pointer devices.
- Not restoring the dropped progress line anywhere.

## Decisions

### D1: One markup block per screen, repositioned — not duplicated controls

- **List:** the existing `<header class="list-header">` block keeps exactly its current controls and moves to the end of the `.entry-list` flex/grid column on narrow (CSS `order` or an equivalent reposition), so wide and narrow share one set of controls and one event wiring. The footer progress line is hidden on narrow (`v-if`), keeping it for wide.
- **Reading screen:** the header must *split* — the title joins the scroll content while the rest becomes the foot bar — so this one is markup, not CSS. The title link is rendered once per layout (`v-if="narrow"` vs. wide branch) so only one copy exists in the DOM at a time (no duplicate links for assistive technology), both branches emitting the same `openLink`.
- **Alternative considered:** CSS-only reposition for the reading screen too (e.g. `display: contents` + grid areas). Rejected: the title has to *leave* the fixed box and enter the scroll port, which no reordering can do across a scroll boundary.

### D2: The foot bars are in-flow, not fixed overlays

Each screen's section becomes a flex column where the scrolling body takes the remaining space and the bar is the last child. The bar therefore occupies real layout height (exactly as the header did), the list/article scrolls between the viewport top and the bar, and safe-area padding already applied by `.layout` covers the bottom inset. The bars are not `position: fixed`, so they cannot be scrolled away and need no z-index negotiation with the drawer or dialogs.

### D3: The bar wraps the way the header did — and that is fine

At phone width (411 CSS px on the reference AVD) the list's controls already wrapped onto a second line as a header; they will wrap the same way as a footer. Net vertical cost is unchanged — the same rows were always reserved, just at the top. The reading screen's bar is literally the header's current second line, so it fits by construction.

### D4: Floating overlays ride above the bars

`UndoBar` and `NoticeStack` position themselves at `viewport bottom + safe-area-inset-bottom`, which now lands on top of the bars. They will offset by the active bar's height, published as a CSS custom property (e.g. `--action-bar-h`) by a `ResizeObserver` on the bar in `App.vue`, since the wrapped height is not a fixed value. `TouchMenu` is a modal bottom sheet and deliberately covers the bar; the on-screen keyboard simply occludes it while typing (existing inset handling applies).

- **Alternative considered:** let transient overlays temporarily cover the bar. Rejected for `NoticeStack`, which can persist; acceptable only as a fallback if the observer proves fragile.

### D5: Touch-target and inset selectors follow the controls

`App.vue`'s enforcement block (`:root[data-input="touch"] .list-header button, .pane-header button, …` — added because header buttons measured 28 CSS px tall on the emulator) re-points at the new bar classes. The `.narrow-header` grid rules in `ReadingPane.vue` and the wrap rules in `EntryList.vue` are replaced by bar layout rules; the wide `.list-header` / `.pane-header` styles stay as they are.

### D6: Existing rules keep their meaning, only their location changes

- The platform-back rule is untouched: Android shows the unread figure in the bar; platforms without a back action show the return control in the bar.
- Pull-to-refresh is wired to the list element, not the header, so a list flush to the top still pulls to refresh.
- `bulk-mark-read` terminology: the control previously called the "header batch action" is renamed the **list batch action** across its requirements, because on narrow it is no longer in a header. The row and sidebar actions are unaffected.
- The share payload's article text is read from the body element (`.content-html`), not from the whole scroll port: putting the title inside the port (D1) would otherwise make the title travel twice — once as the payload's heading and once as rendered text — where `entry-sharing` requires it exactly once, ahead of the text. The body element is the stored markup on every layout, so the answer cannot differ between them.

### D7: What implementation forced into D4's observer

Two facts found while building the overlay offset, both now part of the design:

- **The lookup is scoped to the instance's own root** (a `ref` on `<main class="layout">`), not `document.querySelector`. Tests leave earlier mounts in the document, and a document-wide query measured a stale application's bar instead of this one's — publishing another instance's height.
- **`selectedEntry` is a watch source alongside `narrow` and `readerOpen`.** `selectEntry` opens the reading screen *before* fetching the full entry, so the pane's bar exists one turn after `readerOpen` flips; watching only the screen flags measured a placeholder and cleared the property. The bar of a screen that has no bar yet correctly publishes nothing.

## Risks / Trade-offs

- **Two title renderings drift apart** (narrow vs. wide branch) → both branches share the same anchor markup and emit the same `openLink`; a test asserts each layout renders exactly one title link.
- **Overlay offset depends on a measured bar height** → `ResizeObserver` with a `0` fallback degrades to today's behavior (overlay at the viewport bottom) if it never fires; re-measure on the emulator after wrap changes.
- **Bar height varies with label state** ("Mark 12 read" vs. "Refreshing…") → the observer tracks the live height; nothing hard-codes a row count.
- **jsdom proves nothing about layout** → per AGENTS.md, verification is `cargo test`, `npm test`, and DOM measurement (`getBoundingClientRect`) over CDP on the emulator; the 44 px assertion runs against real geometry. This change leans on that split harder than most: jsdom never sees the stylesheet (Vitest does not inject component CSS), so *position* — `order`, the bar at the foot, the title inside the scroll port — is asserted only by the CDP pass, while jsdom asserts structure and class contracts. The on-device pass also needs `Page.enable` before `Page.addScriptToEvaluateOnNewDocument` for any injected script to run, and every CDP command of one session must share one WebSocket: scripts added in one session vanish when it closes.
- **Spec cross-references go stale in one place:** `keyboard-navigation`'s scenario says "as if the list header's batch control had been clicked". Behavior is unchanged (the key marks the same entries wherever the control lives), but the noun is location-specific. Left out of this change's deltas to keep scope as approved; a one-line rewording is offered as an optional follow-up.
- **`rss-reader`'s lead-image requirement says the cover renders "below the pane's header"** — vacuous on narrow now (there is no header) but still true on wide, and the cover still sits at the top of the article and scrolls with it. Deliberately not modified; if the title-above-cover ordering on narrow ever needs pinning down, that is a separate delta.

## Migration Plan

No data, schema, or IPC changes — a single frontend release. Rollback is a plain revert: no cleanup or downgrade step. Wide-layout users see no change at any point.

## Open Questions

None blocking. Deferred by decision, not skipped: promoting prev/next step buttons out of the ⋮ menu into the bar was considered and explicitly excluded (user chose star + menu + meta line only).
