## Why

A debug desktop build is designed to run beside a release install: it uses its
own data and WebView2 directories so the two never collide. That separation
exists so a release install can be left running, being used, while the same
machine runs a `npm run dev` window next to it — and once both windows are open,
nothing on screen tells them apart. Identical titles, identical taskbar icons,
identical everything except the content of the database underneath.

The cost is real and recurring: closing, restarting, or poking at the wrong one
of the two, and never being sure which window a screenshot came from. The two
also cannot be distinguished in the Alt+Tab strip or the taskbar tooltip, which
is exactly where a decision about which one to touch gets made.

## What Changes

- A debug desktop build SHALL declare itself in the window it opens, using
  signals the operating system already renders: a recoloured window icon and a
  title that carries the build's kind.
- The recolouring happens at runtime, in-process. The source image is the
  application icon the executable already carries — no second icon set, no extra
  asset files, no new dependency, so a release build and a debug build keep
  shipping exactly the same icon on disk.
- The recolour is a hue rotation of the brand-coloured pixels only. White
  shapes and the gradient's shading survive it, so both builds are recognisably
  the same logo; only the palette differs.
- A release build is unchanged: same icon, same title.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `dev-build-workflow`: gains a requirement that a debug desktop build is
  visually distinguishable from a release install at the operating-system level,
  which no requirement covers today — the existing ones describe the commands
  and the artifacts they emit, not what a running debug build looks like beside
  a release one.

## Impact

- `src-tauri/src/lib.rs`: a pixel-transform helper plus a few lines in `setup()`,
  gated on the same `debug_assertions`-and-not-mobile predicate that already
  selects the debug data directories.
- No frontend change, no data model change, no new crate, no new icon asset.
  The icon is read back from the executable's own embedded resource on Windows
  and from the embedded PNG elsewhere.
- Platform reach is uneven and out of our control: Windows and Linux accept a
  runtime window icon, macOS ignores one, and Android has no window icon at all
  (and cannot host two installs of the same package anyway). Verify on Windows
  by looking, not by asserting through the DOM.
