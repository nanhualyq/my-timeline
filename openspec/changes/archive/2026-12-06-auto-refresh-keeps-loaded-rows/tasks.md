## 1. Run origin plumbing

- [x] 1.1 Add an `origin` option to `refreshScope()` in `src/App.vue` (default
      reader-initiated) and have `dueRefresh()` pass the automatic origin, with
      a per-run `runManualTouched` flag that resets when a fresh run starts and
      ORs when a trigger extends a run in flight — verify with new vitest cases
      covering: automatic fresh run keeps the flag clear, reader-initiated fresh
      run sets it, a reader trigger extending an automatic run sets it, and an
      automatic trigger extending a reader run leaves it set
      (`src/__tests__/app.spec.ts`, `npm test`).

## 2. Counts-only completion path

- [x] 2.1 Branch the refresh runner's `onDone` in `src/App.vue`: when no
      reader-initiated trigger touched the run, run `refreshCounts()` plus
      `countEntries(activeView(), scopeOf(selection.value))` into `total` and
      set `loadError` on failure — verify with a test asserting that an
      automatic run leaves `entries`, `after`, `hasMore`, and the open
      `selectedEntry` untouched while the sidebar counts and the total
      update (`npm test`).
- [x] 2.2 Implement the empty-list exception: when `entries.value.length === 0`
      the automatic path calls `loadFirstBatch()` — verify with a test where an
      automatic run stores the scope's first entries and the first batch loads
      (`npm test`).
- [x] 2.3 Verify the reader-initiated paths are unchanged: a manual refresh
      still reloads the whole window (including dropping now-read rows in the
      unread view), and a manual trigger completing an automatic run reloads —
      tests in `src/__tests__/app.spec.ts` (`npm test`).

## 3. Validation

- [x] 3.1 `npm run check` and `npm test` pass with no regressions in the
      existing refresh, entry-list, and panel specs.
- [x] 3.2 On the running dev app over CDP (see AGENTS.md), with automatic
      updating on and a fixture feed that stores new entries: capture the list's
      rendered rows and `scrollTop` before and after a scheduled check, and
      confirm the rows (read ones included in the unread view) and the scroll
      position are byte-identical while the sidebar badge and the header total
      advanced; then confirm a manual refresh still replaces the list.
- [x] 3.3 `cd src-tauri && cargo test` still passes (no Rust changes, kept as
      part of the default verification set).
