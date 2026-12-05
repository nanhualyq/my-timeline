## Context

The entry list's control row is laid out by one flex row in
`src/components/EntryList.vue` (`.list-header`, reordered to the foot of the list
by `.narrow-header` on a narrow layout), holding `.view-tabs` (All / Unread),
`.list-actions` (`Refresh all` wide only, `Mark N read`, `SyncControl`), and — on a
narrow layout — the drawer toggle.

Measured in headless Edge against the running app (see proposal.md for why), the
row's budget is:

| Layout | Content today | Available | Slack | Today's symptom |
| --- | --- | --- | --- | --- |
| Wide list column (fixed 359px) | 335.0px | 335.0px | **0.0px** | `Refresh all` and `Mark N read` both render on **two lines**; header 58.6px instead of 44.6px |
| Narrow 411px | 319px | 386px | 67px | one row, 61px tall |
| Narrow 360px | 319px | 335px | 16px | one row, at the edge |
| Narrow 320px | 319px | 295px | **−24px** | wraps to two rows, 111px tall |

**After the change**, measured the same way in headless Edge against the running
app (task 5.3): the control row's content is 246.8px on a narrow layout and
202.1px on wide, so it holds one line at every width — 61px tall at 320, 360 and
411 CSS pixels, and **45.6px** at 900 and 1200 (the figure the task expected to
be 44.6px: the batch-mark control is 1px taller than its neighbours). Every
touch-layout control measured 44×44 CSS pixels.

The narrow bar cannot get shorter than one row of 44px controls plus 16px padding
= 61px: the 44×44 touch-target minimum is a requirement of `mobile-shell`, and the
existing `:root[data-input="touch"] .list-header button` rule in `App.vue` is what
enforces it. **The gain from this change is horizontal** — room for the Starred
control, no wrap at 320px, and the wide header's two-line labels gone — not height.

Constraints that shape the approach:

- The 44×44 minimum applies to every control in the row on a touch layout, and the
  wide layout keeps its compact controls where the pointer is fine.
- `mobile-shell` requires that no control's purpose be conveyed by a tooltip alone
  on a touch layout, so icon-only controls need accessible names.
- `rss-reader` already reserves the eye glyphs for the reading pane's read *state*
  (open eye = read, struck eye = unread).
- The list column is `minmax(260px, 360px)` but resolves to 359px at every desktop
  window width the shell allows (minimum 900px), so the wide budget is 335px and
  does not vary.

## Goals / Non-Goals

**Goals:**

- One line for the control row at 320px on a narrow layout and in the smallest
  desktop window, with no label wrapped inside a control.
- Reach the Starred view and come back in one activation each, without the drawer.
- Keep every control's touch target, accessible name, and keyboard binding.
- Keep the change inside the Vue layer: no Rust, IPC, database, or sync-document
  change.

**Non-Goals:**

- Making the narrow bar shorter than 61px (blocked by the touch-target minimum).
- Changing what the filters, the batch mark, refresh, or sync *do*.
- Persisting the selection the Starred toggle returns to across restarts.
- Restyling the sidebar, the reading screen, or the row menus.

## Decisions

**1. Two independent icon toggles, not a three-in-one `select`.**
The reader proposed a single `<select>` holding Unread / All / Starred. Measured:
it is 89.2px wide against 88px for the two icon toggles — no space is gained — and
it costs a second activation for the most frequent action (All ↔ Unread goes from
one tap to two), while on Android a native `<select>` opens the system picker as a
modal over the list whose appearance cannot be verified off-device. Its height is
30.6px, below the 44px floor, and the floor rule targets `button`, so it would need
the rule extended. A three-segment control (`Unread | All | ★`, 147.7px) keeps one
activation and readable text, but it wraps at 320px (295px available) and overruns
the wide budget (343.8px against 335px unless `Refresh all` is iconified too).
The two icon toggles are 44px each, fit every measured width with room to spare,
and leave `Refresh all` free to stay text on wide — which the final decision to
compress wide anyway supersedes, but confirms the budget is comfortable.

**2. The Starred toggle remembers the selection it was left from.**
State: a `previousSelection` held next to `selection` in `App.vue`, written whenever
a non-Starred selection is chosen and read when the toggle is activated while
Starred is shown. Alternatives: a fixed All ↔ Starred toggle (rejected — from a
feed it would drop the reader into "All entries" and require the drawer to get
back), or offering the control only on global views (rejected — the feed is where
the drawer is most expensive). The remembered selection is validated on return: a
feed or folder that no longer exists falls back to "All entries", reusing the
check `reload()` already performs for a vanished folder. It is in-memory only; a
restart starts from the default selection, so nothing is persisted.

**3. The filter toggle is not offered in the Starred view.**
Same behaviour as today, where the Unread tab is hidden there; the whole toggle is
hidden rather than disabled, so the row never carries a control that does nothing.
`batchActionsAvailable` is already false there, so the Starred row is
`[★] [sync]` on wide and `[☰] [★] [sync]` on narrow.

**4. `✓` plus the count for the batch mark, not an eye.**
The visible count stays exactly what `renderedUnread` computes today, and the full
sentence stays as `title` and `aria-label`, so `bulk-mark-read`'s "display the
number" requirement and its scenario hold unchanged. The eye was rejected because
`rss-reader` already gives the eye glyphs to the reading pane's read state, where
the meaning is the opposite direction.

**5. `Refresh all` becomes an icon; its busy state moves off the label.**
Today the label itself carries the state (`Refreshing…`). An icon cannot, so the
state moves to `aria-busy`, a rotation while `busy` is set, and `title`, with the
existing `disabled` behaviour unchanged. Narrow keeps pull-to-refresh and no
refresh control, as `rss-reader`'s three-pane requirement already specifies.

**6. Refresh and sync must not look alike.**
Once `Refresh all` is an icon, the wide row would carry two circular arrows about
90px apart. Sync keeps its meaning in `title`/`aria-label` already, so its glyph is
free to change: refresh `⟳`, sync `⇅`. `syncControl.spec.ts` asserts the corner
badge (`•`, `!`), not the arrow, so nothing it checks moves.

**7. One component, both layouts.**
`EntryList.vue` keeps a single control row; `narrow` continues to decide only the
drawer toggle and the refresh control. The toggles, the batch mark, and sync are
the same markup and the same handlers on both layouts, so there is one visual
language and one set of tests. The wide layout's compression is therefore a
consequence of the same markup, not a second implementation.

## Risks / Trade-offs

- **Icon-only controls are less discoverable on a wide layout** → every control
  keeps a `title`, an `aria-label`, and its keyboard binding (`v`, `A`, `r`,
  `g s`); the pressed state is shown by `aria-pressed` and by the glyph's fill.
  `mobile-shell` already accepts a tooltip on a pointer layout as long as a touch
  layout gets an accessible name.
- **A glyph that renders differently per platform** (`✓` U+2713, `★`, `⟳`, `⇅`
  are text, not emoji) → verified on the emulator rather than assumed: drawn to a
  canvas at the device's own font stack, all four came back with zero coloured
  pixels while `✅` as a control came back fully coloured, so none of them falls
  back to an emoji presentation. If a later platform does fall back, use a
  CSS-drawn mark instead of changing the requirement, which only demands a visible
  number.
- **The row is one flex line with no slack to spare on a long count** → the widest
  plausible count was measured (six digits still fits), and the 320px measurement
  is part of the verification tasks below rather than an assumption.
- **Hidden controls reflow the row when the view changes** → accepted; the same
  happens today when the Unread tab appears and disappears, and the Starred row is
  the only case.
- **Tests that address the tabs by text or index** (`entryList.spec.ts` asserts
  `["All", "Unread"]`, `app.spec.ts` counts `.view-tabs button`,
  `touchGestures.spec.ts` clicks index 1) → they move to the new control's
  accessible names; emit-driven tests and the `.mark-rendered` / `.refresh-all`
  selectors are untouched.

## Migration Plan

None. The change is presentational with in-memory state only; there is no stored
format, no schema, and no rollback beyond reverting the component. A reader with
the app open during an upgrade sees the new row on the next launch.

## Open Questions

None that would change the specs, the approach, or the task breakdown. The glyph
set in decisions 4–6 is settled here and only needs to be confirmed visually on
the emulator during implementation.
