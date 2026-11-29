## Context

See `proposal.md` - Why. What matters for the design is where an icon can come
from without shipping another one, and what the operating system actually honours
at runtime.

The desktop build already embeds a window icon, and it does so twice over for
different purposes. `src-tauri/icons/icon.ico` is compiled into the executable's
resource table by `tauri-build` (the generated `.rc` carries
`32512 ICON ".../icons/icon.ico"`), and `tauri::generate_context!` additionally
gives the app a `default_window_icon`: on Windows it is loaded back out of that
same resource at the system's large-icon size via `LoadImageW`; on other desktop
platforms it is the first PNG in `bundle.icon`, decoded at build time into raw
RGBA. Either way `AppHandle::default_window_icon` yields owned RGBA bytes at
runtime, and `WebviewWindow::set_icon` re-sets what the window advertises.

That closes the loop the proposal asks for: the recoloured icon never has to be
an asset, only a pixel transform of an icon that is already in the binary.

Constraints worth stating up front, because they bound what the marker can be:

- Windows: `set_icon` reaches tao's `set_window_icon`, which sends `WM_SETICON`
  with `ICON_SMALL` only. The title-bar icon is ours for certain; the taskbar
  button and Alt+Tab follow the shell's own rules.
- macOS: tao's `set_window_icon` is a no-op. A window there has no icon to set.
- Linux: the window icon is forwarded to X11/Wayland normally.
- Android: no window icon exists; the launcher icon comes from the manifest.

## Goals / Non-Goals

**Goals:**

- One debug desktop window that a person can identify from the taskbar, the
  title bar, or the window switcher, with the release install open beside it.
- Zero new assets, zero new crates, and a release build that is bit-for-bit the
  same product as today.
- A transform that is a pure function of pixels, so it can be unit-tested
  without opening a window.

**Non-Goals:**

- Making Windows treat the two builds as different applications (separate
  AppUserModelID, separate pinned shortcuts). That is a shell-registration
  question, not a drawing one, and it would change how the debug build is
  installed and launched.
- Window decorations of our own, or a splash/watermark inside the webview (the
  frontend's `import.meta.env.DEV` already covers "am I in dev" *inside* the
  window; it cannot help when the window is behind another).
- A way to turn the marker off for a debug build that wants to look like
  production.

## Decisions

### Recolour a runtime copy of the embedded icon, rather than ship a second icon set

The alternatives were a `icons/*-dev` set selected by configuration, or an
`include_bytes!` of one extra file into the Rust binary. Both violate the
"no extra assets" constraint for the same benefit, and both need a second
source of truth that can drift from `app-icon.svg`. Reading the icon back from
the executable (`default_window_icon`) also guarantees the marker starts from
exactly the icon the shell is already showing, including whatever the packaging
step did to it.

Cost of this choice: on Windows the source is the large-icon size the system
asks for (32x32 at 96 DPI, larger at higher DPI), not the 1024px master. That is
the right size for a window icon — pre-shrinking a master would only add
allocation and an `image` crate dependency.

### Hue rotation of the brand pixels, computed as a 3x3 matrix

The icon is a purple gradient panel with white shapes on top. Rotating hue by
+120 degrees maps that gradient to orange while leaving every achromatic pixel
exactly where it was, because each row of the standard hue-rotation matrix sums
to 1:

```text
#5B52F2 (gradient start) --> #F2451C
#6D28D9 (gradient end)   --> #D93900
#FFFFFF (white shapes)   --> #FFFFFF
```

No luminance test, no saturation threshold, no HSV round-trip: the same matrix
CSS exposes as `filter: hue-rotate()`, applied per pixel over `Image::rgba()`.

The plain matrix is not enough on its own, though. Rotation is linear, so the
dark end of a gradient can darken further: `#6D28D9` maps to `#B02E00` by the
matrix alone, which is muddy at 16-24 px. The transform therefore rescales each
pixel so its largest channel matches the input's, restoring the original value
while keeping the rotated hue. That is two extra lines and it is what makes the
result read as "the same icon, orange" instead of "a darker icon".

The angle is one constant. 150 degrees lands on amber (`#F27700 -> #D99100`) and
240 on green; nothing else in the transform changes.

Alternatives considered: desaturating to greyscale (a plainer "debug" signal,
but a dark grey and the dark purple are hard to tell apart at taskbar size) and
overlaying a coloured badge in a corner (semantically nicest, but a badge that
fits a 32 px icon is 3-4 blurry pixels once Windows scales it to 16 px).

### Mark on the same predicate that already separates debug from release, and also change the title

`src-tauri/src/lib.rs` already computes `desktop_debug`
(`cfg!(debug_assertions) && !mobile`) to point the build at `…-dev` data
directories. The marker reuses that value rather than inventing a second notion
of "am I a debug build", so the icon, the title and the data directories can
never disagree.

The title gets the marker too, because of the Windows `ICON_SMALL` limitation
above: a title suffix is rendered by the shell in the title bar and the taskbar
tooltip and listed by the window switcher regardless of which icon slot the
shell consulted. One line, and it covers the case the icon might not.

### Apply it in `setup()`, after the window exists

`setup` runs on the main thread with the window already created, which is where
`set_icon` and `set_title` are cheapest and safe. The transform is ~32x32
pixels, so it costs microseconds and no thread is needed. Failures are logged and
ignored: a build that cannot recolour its icon must still start.

## Risks / Trade-offs

- **`ICON_SMALL` only on Windows** — the window icon is set through one
  `WM_SETICON` with `ICON_SMALL`, so the title bar is ours for certain and the
  taskbar button was the open question. Measured on Windows 11 (this machine,
  both builds running): the taskbar **does** follow the recoloured icon, and the
  two windows get **separate** buttons rather than being grouped — the release's
  pinned shortcut carries the app id `com.mytimeline.app`, the debug executable
  derives its own from its path (`…\target\debug\my-timeline.exe`, read out of
  each button's automation id). The window switcher asks for the big icon, which
  tao never sets, so it probably still draws the shipped one: the title marker is
  what covers that, which is why it is not optional.
- **The shell's button label is the app name, not the window title** — the
  taskbar button for the debug window reads `my-timeline` in accessibility tools,
  not `my-timeline (dev)`. The suffix shows up in the title bar and in the hover
  preview / switcher, so the icon carries the taskbar and the title carries the
  rest.
- **macOS gets nothing** — a window there has no icon, so only the title marker
  applies. Accepted: the coexistence scenario this change is about is a Windows
  desktop one, and a dock icon would need `NSApplication` access that tauri does
  not expose.
- **Clipping at the bright end** — value restoration can push a channel past
  255 on very saturated pastels. The icon's colours have headroom (the rotated
  start channel peaks at 245 of 255), and the per-channel clamp is the same one
  the matrix needs anyway.
- **The marker depends on the logo staying a gradient on a light ground** — if
  the icon is ever redrawn as, say, an orange mark, +120 degrees would collide
  with it. The constant lives in one place and the unit test asserts the shipped
  colours, so a redraw fails a test rather than shipping two similar icons.

## Migration Plan

None: the marker is compiled into the debug build only, and a release build is
unchanged. Rollback is deleting the call site.

## Open Questions

- Whether the window switcher (Alt+Tab) draws the recoloured icon. It asks for
  the large icon, `tao` only ever sets the small one, so the expectation is no.
  It changes nothing: the separate taskbar buttons and the title suffix already
  identify the build, and reaching the big icon would mean a raw `WM_SETICON`
  call outside tauri's API.

## Verification notes

Measured while implementing, on Windows 11 with a release install (pinned) and
`npm run dev` side by side:

- title bar: `my-timeline (dev)` next to an orange icon, `my-timeline` next to
  the purple one (captured with `PrintWindow`, both windows unobscured by a
  third-party application);
- taskbar: two separate buttons, the debug one's icon orange, the release one's
  purple (bounding rectangles from UI Automation, then screen-captured);
- the executable's own icon resource is untouched: only the running window is
  recoloured, so `icons/icon.ico` and both builds' resources stay identical.
