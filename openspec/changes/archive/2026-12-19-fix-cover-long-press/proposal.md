# fix-cover-long-press

## Why

On a touch layout, a long press anywhere on an entry row opens the row's actions menu — except over the row's cover thumbnail, where nothing happens at all. The cover is a real part of the row a reader's finger lands on (a 5.25rem-wide strip), so a whole region of every covered row silently refuses the gesture the spec promises. Nothing native takes its place either: no menu, no drag ghost, just a dead press.

## What Changes

- The cover thumbnail stops being a target of the browser's own image long-press handling, so a press that begins on it is treated exactly like a press anywhere else on the row: it reaches the row's long-press timer and opens the row's actions menu.
- The row's `contextmenu` handling, which today returns early on a touch layout without suppressing the browser's default, stops letting the browser own that event over a row — a native menu must never be offered where the row's own menu is the answer.
- The gesture layer stops letting a browser-initiated `pointercancel` on an otherwise motionless press silently swallow an armed long press.
- Verification of the fix is done by driving the real app on the emulator and asserting the event sequence, not by screenshot.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `touch-gestures`: The long-press requirement gains the guarantee that the gesture works over every part of the row, cover included, and that the browser's native image/context-menu handling never preempts it; a new scenario pins the cover region specifically.

## Impact

- `src/components/EntryList.vue` — `.entry-cover` styling/markup and the row's `contextmenu` handler.
- `src/lib/gestures.ts` — `useHorizontalDrag`'s long-press timer and its `pointercancel` path.
- `src/__tests__/touchGestures.spec.ts` — coverage for the new behavior.
- `openspec/specs/touch-gestures/spec.md` — delta only; the main spec is updated by sync after implementation.
- No backend, IPC, schema, or dependency changes.
