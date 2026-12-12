# Proposal: settings-tabs

## Why

The Settings dialog has grown to seven sections (add feed, new folder, sync
document, refresh, retention, X cookie, WebDAV) in a single scrollable column.
Sections below the fold are hidden behind scrolling on both desktop and phone,
and the dialog's own spec scenarios assume everything is visible at once — an
assumption that already strains. Grouping the sections into tabs keeps every
action one click away without a long scroll.

## What Changes

- The Settings dialog presents its sections as four tabs: **Feeds** (add feed,
  new folder), **Sync** (sync document import/export, WebDAV sync), **Behavior**
  (refresh switch, retention window), and **Sources** (X timeline cookie).
- The dialog opens on the **Feeds** tab every time (stateless; no memory of the
  last tab).
- Inactive tab panels are hidden with `v-show`, so all sections remain mounted
  and every section's state continues to load when the dialog opens.
- The dialog-level notice (e.g. the sync-import summary) stays rendered above
  the tab bar, visible from every tab. Section-local errors remain inside their
  sections and are produced only from the tab that owns them.
- The tab bar uses plain buttons with a visible active state — no
  `role="tablist"` pattern and no arrow-key navigation. Escape and overlay
  click keep closing the dialog exactly as before.
- Existing spec scenarios that say "opening the Settings dialog reveals / shows
  a section" are reworded to name the tab the section now lives on.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `settings`: The dialog's contents requirement changes — opening the dialog
  reveals the tab bar and the Feeds tab rather than all sections at once, and
  the refresh, retention, and X-credential scenarios gain a "switch to the
  Behavior / Sources tab" step. A new requirement governs the tab structure
  itself: the four tabs, the default tab, tab switching, and the visibility of
  the dialog-level notice from every tab.

## Impact

- `src/components/SettingsDialog.vue` — template gains a tab bar and
  `v-show` bindings per section; script gains a `activeTab` ref; styles gain
  tab-bar rules sized to fit a 411 px viewport.
- `src/__tests__/` — existing specs are expected to pass unchanged (hidden
  panels stay mounted); new assertions for default tab and tab switching, with
  a decision pending on whether tab buttons join `touchTargets.spec.ts`.
- `openspec/specs/settings/spec.md` — receives the delta from this change when
  synced.
- No Rust, database, API, or sync-document changes.
