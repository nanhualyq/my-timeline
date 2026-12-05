## Context

`.entry-surface` in `src/components/EntryList.vue` lays its children out as a
row: cover, `.entry-body` (title, excerpt, `.entry-meta`), the `.star` button,
and the `RowMenu` trigger. Because the two controls are siblings of the body,
their width is subtracted from the body on **all** its lines while the space
under them on lines 2 and 3 stays empty. Measured in headless Edge at
1600x1000 (wide/pointer): star 19x18 and menu 15x21, both at y=54 — the title
line — with the body 267px wide where the surface minus cover minus gaps offers
about 312px.

The meta line (`.entry-meta`) packs left: the feed label is the only shrinkable
item, the time label is fixed, and there is no trailing-edge anchor. Touch rows
already render the starred state as a `★` marker in this line, and the spec
never pinned where a pointer layout's controls live (see proposal.md).

## Goals / Non-Goals

**Goals:**

- Title and excerpt use the full row width on a pointer layout.
- Star and menu controls live in the meta line, right-aligned, in the order
  star → menu.
- No change to hit targets, reveal rules, tab order, menu behavior, row height,
  or the touch layout.

**Non-Goals:**

- Redesigning the row (covers, line clamps, fixed height stay as they are).
- Changing what the menu offers or the keyboard bindings (`s`, `m`, …).
- Making the menu trigger always visible (its reveal rules are spec'd and
  untouched).

## Decisions

**1. Move the controls into `.entry-meta` rather than re-flowing the surface.**
The DOM order inside the body already ends with `.entry-meta`, so moving the
`<button class="star">` and `<RowMenu>` into that line keeps tab order
(body → star → menu) and needs no CSS grid. Alternative considered: keep the
controls as surface children and align them to the meta line with
`position: absolute` / negative margins — rejected, because it keeps their width
out of the meta line's flow and would let a long feed label overlap them.

**2. Right-align with `margin-left: auto` on the star, menu after it.** The meta
line packs left today, so appending the controls after the time label would
leave them mid-line whenever the feed name is short. `margin-left: auto` on the
first control pins the pair to the trailing edge with no wrapper element.
Alternative: a wrapper `<span>` around the two controls with `margin-left:auto`
and `display:inline-flex` — equivalent, chosen only if the two controls need a
shared gap the meta line's `gap` does not already provide.

**3. The feed label absorbs the width; nothing else shrinks.** The time label
and the controls are fixed-width; the feed label is the meta line's only
shrinkable item, so it ellipsizes. Worst case measured in the real browser
after implementation: the wide layout's list column never goes below 360px —
the grid's `minmax` mins are already reached at an 801px window (sidebar 260,
list 360), so the 260px figure this design first assumed is unreachable in the
wide layout. At 360px with an 84px cover the body is 226px, and a long feed
name ellipsizes there while the time label, star, and menu stay fully visible.
The label is absent entirely in a single-feed view. Accepted trade-off: the
title/excerpt gain ~45px, the feed label loses it.

**4. Reveal rules are selectors on `.entry`, so they follow the controls.**
`.entry:hover / .active / :focus-within / [aria-expanded="true"]` reveal the
trigger via `:deep(.row-menu-trigger)` regardless of where the trigger sits;
moving it changes no selector. `RowMenu.place()` measures the trigger's rect
and flips the panel above it when the window's bottom is near — with the
trigger now at the row's bottom, that flip fires more often, and it already
handles it.

**5. The pointer row's star replaces the touch marker in the same line, still
without duplication.** `showsStarMark()` gates the `★` marker on `touch`, and
the spec requires a pointer row not to duplicate the starred state as a second
marker — the star *control* now sits in the meta line carrying that state, so
the line holds exactly one star element on either layout.

## Risks / Trade-offs

- [A crowded meta line at the narrowest column: the feed label shrinks.]
  → Verified in headless Edge: at 360px/801px the long feed name ellipsizes
  (`scrollWidth > clientWidth`) while time, star, and menu all stay inside the
  meta line and the row's `overflow: hidden` clips nothing. jsdom does no
  layout, so `npm test` cannot see this.
- [The controls are taller than the meta line's text: the line grew from ~14px
  to 21px, eating into the row's fixed 120px budget alongside a 2-line title
  and 2-line excerpt.] → Measured at the worst case (cover + both clamps):
  body scrollHeight 104 == clientHeight 104, so nothing is clipped; the title
  and excerpt absorb any pressure. Re-check this budget if the row height or
  the control sizing ever changes.
- [The menu trigger among grey meta text has less contrast than on the title
  line.] → It keeps its own `#666` color and hover background; the hover pass
  showed opacity 0 → 1 and `pointer-events: auto` from the new position.
- [The trigger at the row's bottom opens panels that flip above more often.]
  → Verified: for a row at the list's bottom the panel opened fully inside the
  window (bottom 706 ≤ viewport 800) and flipped above the trigger.
- [A regression that puts the controls back beside the title.] → The spec delta
  pins their position; the jsdom test asserts both controls are descendants of
  `.entry-meta` in star-then-menu order, and the real-browser pass asserted the
  rects (star/menu sharing the meta line's y, title extending past the star's
  old x).

## Migration Plan

Frontend-only, no data or API changes: one commit touching
`EntryList.vue` (template + scoped CSS), the spec delta, and tests. Rollback is
reverting the commit.

## Open Questions

None — the position (trailing end of the meta line), the order (star then
menu), and the width trade-off (feed label absorbs it) were settled with the
user before this change was scaffolded.
