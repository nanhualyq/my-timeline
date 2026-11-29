## Context

See `proposal.md` — Why. The relevant current state:

- `src/components/ReadingPane.vue` renders a three-part header: a lead slot (narrow-layout back control, or the selection's unread figure), `.pane-meta` holding `.pane-title`/`.pane-sub`, and `.pane-actions` holding three text-labelled controls — `.star-toggle` (`★`/`☆`, already icon-only), an `Open original` anchor, and a `Mark read`/`Mark unread` button.
- The pane talks to the application only through events: `openLink(url)`, `toggleRead`, `toggleStar`, `close`, `previous`, `next`. `App.vue` already routes `openLink` through `@tauri-apps/plugin-opener`'s `openUrl`, which is also what the keyboard binding `o` uses.
- Touch sizing is a single unscoped rule in `src/App.vue` (`:root[data-input="touch"] .pane-header button, … .pane-actions .btn { min-width/min-height: 44px }`), and the star additionally carries a `touch-target` class so tests can assert the intent. Anything that stays a `<button>` inside `.pane-header` keeps the 44 px minimum for free.
- `.narrow-header` currently "wraps instead of squeezing the title", i.e. the action group moves to a line of its own — the row this change exists to reclaim.
- jsdom performs no layout, so the layout half of this change cannot be asserted in `npm test`; it has to be checked in a real Chromium (Vite + headless Edge, or CDP against `npm run dev`) at both widths.

## Goals / Non-Goals

**Goals:**

- Remove the two text-labelled pane controls and give the width they occupied back to the title and the article.
- Keep every capability those controls had: opening the original article, and toggling read state — with the same accessible names, the same touch target size, and the same effect on the list, the counts, and the keyboard bindings.
- Make the narrow header two text lines at most, with the icon controls sharing the meta line.

**Non-Goals:**

- No change to the lead slot's contents (back control vs. unread figure), to the touch prev/next steps, or to the fixed-header behavior.
- No new icon set / icon library / dependency; no theming work; no change to the star's own glyph or color.
- No change to `App.vue`'s command surface, to the backend, or to persistence.

## Decisions

### The title is the link, reusing the existing anchor pattern

The title renders as `<h2 class="pane-title"><a :href="entry.link" target="_blank" rel="noopener noreferrer" @click.prevent="emit('openLink', entry.link)">{{ entry.title }}</a></h2>` when the entry has a link, and as bare text otherwise. This is exactly the markup the removed `Open original` anchor used, so:

- the handler path is unchanged (`openLink` → `openUrl`), which keeps the title, the `o` key, and the row menu's "Open original" item on one code path;
- the `href` stays real, so the platform's own link affordances (copy link address, follow from a context menu) work on the title, which a button never offered;
- keeping `@click.prevent` preserves today's behavior in the plain-browser build (`npm run dev:web`), where `openUrl` is unavailable — the link is inert there, exactly as the removed control was.

Alternative considered: a button that emits `openLink` without an anchor. Rejected — it would lose the URL affordances and would make the title look non-interactive to platform assistive technology.

### The read toggle is an icon control; its glyph shows the current state

Two inline SVGs, `eye` (read) and `eye-off` (unread), stroked with `currentColor`, sized for the star's visual weight, `aria-hidden="true"`, inside a `<button class="icon-toggle read-toggle">` whose `aria-label` is the action ("Mark entry unread" / "Mark entry read").

- Eye rather than a dot or a check: "have I seen this" is what the read state means, and it is the metaphor the reader already knows from password fields and mail clients.
- Inline SVG rather than a Unicode glyph: the next best Unicode candidate is `👁` (an emoji, so it renders in color at whatever size the emoji font decides, differently in WebView2 and Android), and no monochrome "eye with a slash" exists in plain text. Inline SVG also inherits `currentColor`, so it takes the same hover/focus/disabled colors as the star for free.
- Glyph shows state, not action, so it reads the same way as `★`/`☆` beside it. A state-neutral glyph that only described the action would make the two controls in the same corner behave differently for no reader benefit.
- No `aria-pressed` (the star has one): the accessible name already names the action, so a pressed state would produce "Mark entry unread, pressed" — two contradictory readings of the same control.
- `title` stays for the desktop pointer tooltip, matching the star; the accessible name, not the tooltip, carries the purpose, so the mobile-shell "no tooltip-only labels" rule still holds.

### Both toggles are drawn without a box

`.icon-toggle` drops border and background, keeps a small padding, and gets a soft rounded background on `:hover`, a stronger one on `:active`, and a visible `:focus-visible` ring. The star keeps its gold accent when starred.

- This is how the entry rows already draw their star, so the pane stops looking like a form.
- The 44 px touch minimum does not depend on the border: the unscoped rule in `App.vue` sizes every `.pane-header button`, and both toggles also carry `touch-target`, so the hit area is unchanged while the painted area shrinks. `.pane-actions .btn` in that rule becomes dead once the pane holds no `.btn` icons and can be dropped from the selector list along with the `Open original` anchor's `.btn` usage.

### Header layout: flex on wide, a two-row grid on narrow

Wide keeps a single flex row — lead slot, `.pane-meta` (`flex: 1; min-width: 0`), `.pane-actions` — which is today's structure with a much smaller action group, so the title gains the width the two text buttons used to take.

Narrow needs the title to own a full-width line while the controls ride along the meta line. Rather than reorder the DOM, `.narrow-header` becomes a three-column grid and `.pane-meta` becomes `display: contents`, so the title and the sub-line can be placed independently:

```css
.narrow-header { display: grid; grid-template-columns: auto minmax(0,1fr) auto;
                 align-items: center; column-gap: .5rem; row-gap: .15rem; }
.narrow-header .pane-meta   { display: contents; }
.narrow-header .pane-title  { grid-row: 1; grid-column: 1 / -1; }
.narrow-header .pane-lead   { grid-row: 2; grid-column: 1; }
.narrow-header .pane-sub    { grid-row: 2; grid-column: 2; min-width: 0;
                              overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.narrow-header .pane-actions{ grid-row: 2; grid-column: 3; }
```

`.pane-meta` is a plain `div` with no role, so `display: contents` costs no accessibility semantics; the DOM order (lead, title, sub, actions) still reads in a sensible order. Alternatives considered: keeping `flex-wrap` and letting the small icon group fall to a third line (does not reclaim the row); putting the title inside the meta column and shrinking it to ~190 px on a 411 px viewport (unreadable for long titles).

The lead slot needed its own wrapper (`.pane-lead`): the back control and the unread figure are the same cell, and the grid places cells, not "whichever element happens to be first". It renders only when it holds something, so an empty cell cannot open a gap.

### Measured, after the fact (headless Edge 1400x900 / 411x914 with coarse pointer, and the Android WebView on the emulator)

| Layout | Header height before → after | Action group | Content top |
| --- | --- | --- | --- |
| Wide, short title | 66 → 65.2 px | 254 → 68 px wide | 66 → 65.2 px |
| Narrow, short title | 145.6 → 85.2 px | 260 x 57.2 (wrapped) → 188 x 44 | 145.6 → 85.2 px |
| Narrow, long title | 208.6 → 107 px | 260 x 57.2 → 188 x 44 | 208.6 → 107 px |
| Android WebView, narrow | 106.8 px (24 px status bar inset above it) | 188 x 44 | 130.8 px |

Wide gains width rather than height — its header was already one row, and the title's box grew from 229 to 664 px. Narrow gains 60 px of article on a short title and 100 px on a long one. The toggles measure 32 x 32 px with a pointer (glyph 18 x 18) and 44 x 44 px on touch, in both engines, with `display: contents` laying out as intended in the Android WebView. The long title wraps to two lines and the controls stay on the meta row, as designed.

## Risks / Trade-offs

- **A wrapped title on a narrow viewport exceeds the two-line header** → the title is the one element allowed to grow; the grid keeps the controls anchored to the meta row regardless, so nothing pushes the toggles off-screen or out of reach. Verified by hand at 411 px with a deliberately long title.
- **The inline SVGs render at the wrong weight next to `★`/`☆`** → the eye is sized and stroked to the star's optical size rather than its font size, checked on the emulator and in the desktop webview before the change is called done; the glyphs are one-line edits to adjust.
- **Losing the visible "Mark read" text makes the toggle undiscoverable** → mitigated by the familiar eye metaphor, the neighbouring star in the same style, the desktop tooltip, and the accessible name; the `m` binding and the row menu remain unchanged.
- **jsdom cannot prove the layout** → the row-count and width claims are checked in a real Chromium (Vite + headless Edge or CDP) at phone and desktop widths; the tests cover behavior (link target, emitted events, accessible names, `touch-target` presence) only.
- **`display: contents` interacts with the existing `.narrow-header .pane-meta { flex: 1 1 12rem }` rule** → that rule is replaced by the grid placement, not stacked on top of it; leaving both would silently keep the old basis.
- **Dropping `.pane-actions .btn` from the touch rule could have shrunk the step buttons** → it did not: the step buttons are still `.btn` *and* still `<button>` inside `.pane-header`, so the surviving `.pane-header button` clause sizes them. Verified by measurement (44 x 44 px) rather than by reading the selector list. For the same reason `.btn` itself stays in the component: the back control and the two step buttons still use it, so only the touch-rule selector was dead, not the class.

## Migration Plan

Not applicable: a rendering change with no stored data, no API, and no settings. Rollback is reverting the component change.
