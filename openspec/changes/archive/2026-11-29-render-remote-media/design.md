## Context

The reading pane renders `entries.content_html` (sanitized at ingest) plus
`entries.image_url` (derived at ingest) with `v-html`, inside a webview whose origin
is `http://tauri.localhost` on Windows and on Android (`tauri.conf.json` leaves
`useHttpsScheme` at its default `false`, and wry honours it on Android too). The
mobile shell already documents that a release APK forbids cleartext; this change is
the first time entry content depended on that being allowed.

## What the investigation showed

Verified against the page and the feed that exposed the problem
(`fitgirl-repacks.site/appulse`), its RSS `content:encoded`, ammonia 4, and the
generated Android project:

- The five screenshots in that post are the only `http://` resources on the page:
  `http://s01.riotpixels.net/data/…jpg.240p.jpg`. Every other image — including the
  one cover that did render — is `https://`. So "only the first image is visible"
  is exactly "only the `https` image is visible".
- `http://s01.riotpixels.net/…` answers `301` to the `https` URL, and the `https`
  URL returns `200 image/jpeg`. Upgrading the scheme loses nothing.
- `src-tauri/gen/android/app/build.gradle.kts` sets the manifest placeholder
  `usesCleartextTraffic` to `false` in `defaultConfig` and to `true` only for
  `debug`. A release webview therefore fails every cleartext request
  (`ERR_CLEARTEXT_NOT_PERMITTED`) before any negotiation, independent of WebView
  version; the desktop webview has no such policy, which is why the same stored row
  renders on the desktop.
- The same post carries its trailer as
  `<video muted preload="auto" loop autoplay><source src="…webm" type="video/webm">`.
  Ammonia's default allowlist has no `video`, `source`, `audio` or `picture` tag at
  all, so the element and its source were dropped at ingest for *every* platform —
  the mobile report was the first time anyone looked. Its `img` allowlist is
  `align, alt, height, src, width`, so `srcset` was dropped too, and its only
  generic attributes are `lang` and `title`.
- Every item in that feed's ten most recent posts carries exactly one such
  `video` + `source` pair, so this is the publisher's normal shape, not an outlier.

## Decisions

**Upgrade the scheme in the stored HTML, not the Android network policy.** A
`network_security_config` could permit cleartext per host, but it needs a new host
entry per publisher, is invisible to the desktop build, and would not help a
webview loaded from an `https` origin (mixed content). Upgrading to `https` is what
Chrome and Firefox already do for mixed-content images and is what the publisher
itself redirects to, so the app matches the platform default instead of opting out
of it.

**Upgrade the URL resource attributes only.** `img[src]`, `img[srcset]`,
`source[src|srcset]`, `video[src|poster]`, `audio[src]`, `track[src]`, and the
derived cover URL. Link targets stay as written: opening a link leaves the app for
another program that has its own policy, and rewriting what a publisher's link
points at is not this application's business.

**Skip the upgrade where TLS cannot be assumed**: an explicit port
(`http://host:8080`), an IP-literal host, or `localhost` (local fixture servers, per
`AGENTS.md`). Those are read through the same rule in one place so ingest, the
cover derivation and the repair cannot drift.

**Accept the one regression this implies.** A host that serves images only over
`http` now renders a broken image on the desktop too, where it used to work. That is
what browsers already do to such pages, and the reverse — a plaintext retry after a
failed `https` load — cannot rescue the Android case that motivated the change while
leaking requests; so no fallback layer is added.

**Add media attributes in the pane, not in Rust.** Ammonia can only filter the
attributes a feed wrote; it cannot add `controls` (which that trailer lacks, leaving
an unplayable element) or `playsinline`. The alternative — parse and reserialize in
Rust — was rejected: `scraper` without its `deterministic` feature holds attributes
in a `HashMap`, so serialized attribute order would vary between runs and between
processes, making stored bytes and tests unstable. The pane already owns presentation
of the content it renders, so the attributes are set on the rendered elements there.
`preload="metadata"` is set there too: `autoplay` is simply not in the allowlist, and
`preload` is deliberately left out of it as well, so a trailer never starts
downloading on its own.

**Repair stored rows once, and say what cannot be repaired.** Rows stored before this
change can only have their URLs upgraded, because the raw feed HTML was never kept —
a trailer that ammonia already stripped is gone. The repair therefore runs one pass
guarded by an `app_meta` key, rewrites only rows whose HTML still contains
`http://`, and writes back only when an attribute actually changed. Video appears from
the next refresh of a feed onwards.

**Not in scope**: `iframe` (an arbitrary third-party document inside the pane — the
publisher's case is covered by `video`), proxying media through Rust, and any
autoplay.

## Risks

- The repair pass parses each affected row's HTML with `scraper` and reserializes it,
  so those rows are normalized once (attribute quoting, self-closing tags). Rows that
  need no upgrade are not rewritten at all.
- A relative `srcset` entry is upgraded through the same rule as `src` and left
  relative if it was relative, so the resolution the browser already did is unchanged.
- `video` without `controls` in a feed is now playable only because the pane adds
  them; if the pane's hook ever stops running, media becomes inert rather than
  breaking layout.

## What the verification showed

`cargo test` (165), `npm test` (455) and `npm run check` are green.

The pane was then rendered in real Chromium — the `npm run dev:web` + headless Edge +
injected `__TAURI_INTERNALS__` harness from `AGENTS.md`, driven over CDP at a 411x914
phone viewport with an entry carrying the trailer and a 534px-wide screenshot. The
rendered element came out as

```html
<video muted="" loop="" controls="" preload="metadata" playsinline="">
  <source src="https://video.fastly.steamstatic.com/…/microtrailer.webm" type="video/webm">
</video>
```

with a 371 x 209 layout box and `.content` at `clientWidth == scrollWidth == 411`, i.e.
the media is playable, nothing autoplays, and the article does not scroll sideways.

Harness note for whoever repeats this: `Page.addScriptToEvaluateOnNewDocument` is
scoped to the CDP session and only applies when `Page.enable` was sent on that same
session, so injecting the stub, reloading and evaluating have to happen in one
connection — otherwise the app boots without `__TAURI_INTERNALS__` and renders its
global error instead of the entry list.

## What the emulator run showed

Task 4.2 was run on the `Medium_Phone_API_37.0` emulator. A real CDP assertion needs a
debug build (a release APK exposes no devtools), while the behaviour under test is
the debug build's *opposite*, so the debug `usesCleartextTraffic` placeholder was
temporarily set to `false` for the strict run and left at its normal `true` for the
control. Same code, same database, one manifest bit apart.

The fixture feed was served from the host through `adb reverse` and added through the
real command path (`add_feed` → reqwest → ingest → `get_entry`), so the HTML under
test is the HTML the app actually stored. The stored content came back as

```html
<img src="http://10.0.2.15:8792/img.png">                       <!-- explicit port: left alone -->
<img src="https://i1.imageban.ru/…/d114d29474c4d1f8f44f499ec378483f.jpg">
<img src="https://s01.riotpixels.net/data/99/7e/…jpg.240p.jpg">  <!-- was http in the feed -->
<video muted="" loop=""><source src="https://video.fastly.steamstatic.com/…webm" type="video/webm"></video>
```

and the rendered pane reported:

| `usesCleartextTraffic` | `http://10.0.2.15:8792/img.png` | `https://i1.imageban.ru/…` | `https://s01.riotpixels.net/…` (upgraded) |
| --- | --- | --- | --- |
| `false` (what a release APK ships) | `naturalWidth: 0` | 375 | 427 |
| `true` (what a debug APK ships) | `naturalWidth: 64` | 375 | 427 |

with `video` carrying `controls`, `preload="metadata"`, `playsinline` and
`readyState: 4` on the same device.

Two things this run taught that the tests could not:

- **Loopback is exempt from the cleartext policy.** The first attempt served the
  control image at `http://127.0.0.1:8791/…` through `adb reverse` and it loaded
  fine under `usesCleartextTraffic=false` — which reads as "the hypothesis is wrong".
  The control case has to be a non-loopback host (`10.0.2.15`, the emulator's own
  address, with a `toybox nc` loop serving the file), and it has to be an explicit
  port or an IP literal, or the ingest upgrade would remove the cleartext request
  before it could be observed.
- The app's own origin is `http://tauri.localhost` on the device, so mixed content
  plays no part here: the cleartext policy alone is what refused the request.
