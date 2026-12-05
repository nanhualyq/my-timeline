## Why

The entry list's control row is at its width limit on both layouts, measured in a
real browser rather than estimated: on the wide layout the list column is a fixed
359px and its controls need 335.0px of the 335.0px available, so `Refresh all` and
`Mark N read` both render on two lines and the header is 58.6px tall where a single
row is 44.6px. On a narrow viewport there are 16px of slack at 360px and a full
extra row at 320px, where the bar grows from 61px to 111px. Reaching the Starred
shelf on a phone additionally costs two taps through the drawer, which covers the
list, because the bar has no control for it.

## What Changes

- Replace the All / Unread text tabs with a two-state icon filter toggle on **both**
  layouts. The filter's behaviour is unchanged; only its form changes.
- Add a Starred toggle to the entry list's control row on both layouts: one tap
  enters the Starred view, one tap returns to the selection it was left from
  (a feed, a folder, or a global view), so the drawer is not needed for it.
- Replace the `Mark N read` text button with an icon plus the same count (`✓12`).
  The count stays visible, and the full sentence stays as the control's accessible
  name and tooltip.
- Replace the wide layout's `Refresh all` text with an icon. Narrow keeps
  refreshing by pull, as it does today.
- The control row then holds one line at 320px on a narrow viewport and on the
  wide list column, and the wide header returns to a single 44.6px row.
- In the Starred view the unread filter control is not offered and no batch action
  is offered — the same behaviour as today, in the new form.
- Keyboard bindings keep their current effects: `v` flips the filter, `A` marks the
  rendered rows read, `r` refreshes, `g s` selects Starred.

## Capabilities

### New Capabilities

(none — every requirement lands in an existing capability)

### Modified Capabilities

- `openspec/specs/mobile-shell/spec.md`: add a requirement that the entry list's
  control row holds a single line on both layouts at their narrowest supported
  width, with every control still meeting the touch-target minimum.
- `openspec/specs/entry-starring/spec.md`: the Starred view becomes reachable from
  the entry list's control row in one tap on each layout, with the return landing
  on the selection it was left from; "no Unread tab is displayed" becomes "the
  unread filter control is not offered".
- `openspec/specs/rss-reader/spec.md`: the all-entries and unread-only filters are
  offered as a two-state toggle rather than as tabs; the two scenarios that name
  "the All tab" follow the new form.
- `openspec/specs/bulk-mark-read/spec.md`: two scenarios on triage lists name
  "the Unread tab" / "the All tab" and follow the new form.
- `openspec/specs/keyboard-navigation/spec.md`: the `v` binding and its scenario
  describe the filter toggle rather than the tabs.
- `openspec/specs/entry-list-pagination/spec.md`: "all/unread tab changes" becomes
  "all/unread filter changes".

## Impact

- Code: `src/components/EntryList.vue` (control row markup and styles),
  `src/App.vue` (the remembered selection behind the Starred toggle, the `setView`
  wiring it must respect), `src/components/SyncControl.vue` if the sync glyph is
  separated from the refresh glyph.
- Tests: `entryList.spec.ts` asserts the tab labels, `app.spec.ts` counts
  `.view-tabs button`, `touchGestures.spec.ts` clicks a tab by index; those move to
  the new control. Emit-driven tests (`setView`, `markRendered`) and the
  `.mark-rendered` / `.refresh-all` selectors are unaffected.
- Specs: six capabilities as listed above.
- No Rust, database, IPC, or sync-document changes; no new dependency.
