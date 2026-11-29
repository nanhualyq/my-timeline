## Why

The reading pane spends a whole header row on three text-labelled buttons. "Open original" duplicates something a title can do by itself, and "Mark read"/"Mark unread" is a permanent sentence for an action whose state is one glyph wide — so the header is tall on the one-pane layout and eats width from the title on every layout, while the article below it is the only thing the reader actually wants the space for.

## What Changes

- The entry's title becomes the link to the original article: activating it opens the article in the external browser, exactly as the "Open original" control did. The "Open original" control is removed. An entry with no link keeps a plain, non-interactive title.
- The read/unread toggle becomes an icon-only control, in the same visual family as the star: an eye glyph (`eye` when the entry is read, `eye` with a slash when it is unread), no visible label, an accessible name that says "Mark entry read" / "Mark entry unread", and the same hit area it has today (44×44 CSS px on a touch layout).
- Both pane controls render without button borders or background — only the glyph, with a soft background on hover and press — matching how the entry rows already draw their star.
- The header is re-laid out as one compact block rather than a meta column plus an action row: the title (as a link) takes the header's first line with the controls right-aligned beside it, the feed title and publication time sit on a single muted line beneath, and on a narrow viewport the controls may share that second line instead of wrapping into a third. The header stays fixed above the article as it is today; it does not scroll away.
- Nothing else changes: the star toggle, the narrow back control, the unread figure, the touch prev/next steps, and every keyboard binding (`m`, `s`, `o`, `J`/`K`) keep their current behavior.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `rss-reader`: the reading pane's requirement gains a compact header specification — the title is the link to the original article, the read toggle is an icon control whose purpose is carried by its accessible name, and the pane presents no text-labelled action control.
- `mobile-shell`: the narrow reading screen's action set is restated in the same terms — the original article is reachable through the title, the read and star toggles are icon controls, and the header does not grow an extra row for text buttons.

## Impact

- `src/components/ReadingPane.vue` — title rendered as an anchor that emits `openLink`; the "Open original" anchor removed; the read toggle redrawn as an icon control with an inline SVG eye pair; header markup and styles reworked (one meta line, controls right-aligned, narrow wrap rules, ghost icon styling).
- `src/App.vue` — no wiring change is expected: the pane already emits `openLink`, `toggleRead`, and `toggleStar`. Verify the touch-sizing rule that covers `.pane-header button` still gives the icon controls a 44 px target now that they carry no box.
- Tests: `src/__tests__/touchGestures.spec.ts` (two cases assert the pane's text contains "Mark unread"), plus new cases for the title link and the icon-only read toggle in `src/__tests__/touchGestures.spec.ts` / `src/__tests__/app.spec.ts`; `src/__tests__/touchTargets.spec.ts` gains coverage that the borderless icons still meet the touch minimum.
- No API, backend, database, or dependency changes. No new dependencies for the icons: the SVGs are inline in the component.
