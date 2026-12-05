## Why

On a pointer layout each entry row draws its star control and its actions-menu
trigger on the title line, at the row's trailing edge. Their width (~45px
measured) is subtracted from the body on every line of the row while the column
below them stays empty, so the title and excerpt lose width to two small controls
that only one line could ever meet, and the row's trailing edge is visually
occupied by controls that belong with the row's metadata.

## What Changes

- Move the pointer layout's star control and actions-menu trigger off the title
  line and into the row's meta line (the third line: feed label · time),
  right-aligned: star first, menu trigger after it, both pinned to the row's
  trailing edge.
- The title and excerpt then extend to the row's trailing edge on a pointer
  layout, as they already do on a touch layout; only the feed label on the meta
  line yields width to the controls, and it ellipsizes (and is absent entirely
  in a single-feed view).
- Nothing else changes: hover/focus reveal of the menu trigger, the menu's
  viewport-anchored panel, keyboard tab order (star then menu, after the body),
  the touch layout (no controls; star by drag, actions by long press), row
  height, and the menu's item list are all as they are.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `entry-row-presentation`: records where a pointer layout's star control and
  actions control sit — the trailing end of the meta line — and that the title
  and excerpt therefore extend to the row's trailing edge without yielding
  width to them.

## Impact

- `src/components/EntryList.vue`: template (move the `.star` button and the
  `RowMenu` component into `.entry-meta`) and scoped CSS (right-align the pair,
  keep the existing hover-reveal rules working from `.entry-meta`).
- `openspec/specs/entry-row-presentation/spec.md`: delta only, via this
  change's `specs/`.
- Tests: `src/__tests__/entryList.spec.ts` selects `.star` and
  `.row-menu-trigger` by selector, not by position, so no assertion is expected
  to break; layout crowding on the meta line is invisible to jsdom and must be
  checked in a real browser (headless Edge + CDP per AGENTS.md).
- No Rust, API, sync, or keyboard-binding changes.
