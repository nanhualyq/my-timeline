# Proposal: bottom-action-bars

## Why

On a small screen the top of the display is the hardest region for a thumb to reach, yet on the narrow layout every control lives there: the entry list header (drawer toggle, All/Unread tabs, batch mark-read, sync) and the reading screen's second header line (unread figure or back, feed and date, star, action menu). A reader holding a phone one-handed has to shift grip or use a second hand for every action. Moving the controls to the bottom puts them in the thumb's natural arc on both screens.

## What Changes

- On the narrow layout, the entry list's entire header becomes a bottom bar: the drawer toggle, the All/Unread tabs, the batch mark-read control, and the sync control all move to the bottom of the list. The list starts at the top of the screen with no header row.
- On the narrow layout, the reading screen keeps no fixed top chrome. The entry's title becomes the first element of the scrolling article, and the whole of the header's second line — unread figure or back control, feed and publication time, star, and action-menu control — becomes a fixed bottom bar.
- The narrow entry list's progress footer ("N / M entries viewed") is dropped; the bottom bar carries only controls.
- The floating bottom elements (undo bar, notice stack) ride above the new bottom bars instead of at the viewport edge.
- The wide layout, in any window or on any device, is unchanged: headers stay where they are and keep every control they hold today.
- The reading screen's title no longer stays fixed above the article on a narrow layout; it scrolls with the article while the bottom bar stays fixed.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `mobile-shell`: the drawer toggle, batch mark-read, and sync controls move from the entry list header to a bottom bar on narrow viewports; the reading screen's star and action-menu control (and its unread figure/return control) move from the header to a bottom bar, with the title scrolling as part of the article; touch-target and inset requirements re-point at the bottom bars; the narrow header layout requirements are replaced by bottom-bar requirements.
- `rss-reader`: the reading pane header requirement's narrow-layout scenarios and its fixed-above-the-article requirement change — on a narrow viewport the title scrolls with the article and a fixed bottom bar carries the meta line and icon toggles; the one-pane refresh scenario no longer describes a header row.
- `bulk-mark-read`: the header batch action's location requirement becomes location-dependent — still in the entry list header on a wide layout, in the entry list's bottom bar on a narrow one.

## Impact

- `src/components/EntryList.vue` — header markup and styles become a bottom bar on narrow; footer progress line dropped on narrow; narrow-row/list layout adjustments (list now starts at the viewport top).
- `src/components/ReadingPane.vue` — narrow header splits: title moves into the scroll content, the meta/actions line becomes a bottom bar; styles for `.narrow-header` grid replaced.
- `src/App.vue` — touch-target selectors (`:root[data-input="touch"] .list-header button, .pane-header button`) re-point at the new bar classes; `UndoBar` / `NoticeStack` stacking offsets above the new bars; narrow layout safe-area padding for the bottom bars.
- No backend, database, or IPC changes. Wide layout, desktop behavior, gestures (swipe, pull-to-refresh, long-press), and the action menus themselves are unaffected.
