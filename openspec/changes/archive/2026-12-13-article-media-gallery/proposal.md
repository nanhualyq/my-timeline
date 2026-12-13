## Why

Images and videos embedded in an article can only be viewed at the size the
publisher's markup gives them: a small inline `<img>` cannot be enlarged, so a
reader who wants to see a picture or a frame clearly has to leave the app and
open the original article in a browser. Videos already carry inline controls,
but images have no affordance at all.

## What Changes

- Tapping an image in the reading pane (body images and the lead cover) opens
  a full-screen gallery showing that image fit to the viewport.
- The gallery holds every image and video of the open entry in document order,
  with a position count (e.g. `3 / 12`) and a close control.
- A vertical swipe switches between items — up for the next, down for the
  previous — bouncing at the ends. A tap on an enlarged image closes the
  gallery; a tap on the backdrop or the close control does too.
- Video items in the gallery keep the reading pane's policy: playback controls
  enabled, `preload="metadata"`, nothing starts on its own; tapping a video
  operates its controls and does not close the gallery.
- The gallery is a layer above the reading screen: the system back action and
  `Escape` close it first, leaving the entry underneath unchanged; on a
  hardware keyboard the arrow keys switch items while it is open.
- Inline playback of media in the article is unchanged; the gallery is an
  additional surface, not a replacement.

## Capabilities

### New Capabilities

- `media-gallery`: Opening the gallery from an article image, its contents and
  layout, switching and closing interactions (touch and pointer), video policy
  inside the gallery, and its position in the application's layer stack.

### Modified Capabilities

- `mobile-shell`: "Back navigation unwinds the narrow layout" must name the
  gallery — the system back action closes it before the reading screen, since
  it opens on top of one.
- `keyboard-navigation`: "Keystrokes are suppressed while typing or while a
  dialog is open" must treat the open gallery as a suppressed state of its own,
  with `Escape` closing it and the arrow keys switching items instead of the
  list bindings acting.

## Impact

- `src/components/ReadingPane.vue`: tap handling on rendered images and the
  lead cover; collecting the entry's media list.
- New component for the gallery overlay (likely `src/components/MediaGallery.vue`).
- `src/App.vue`: gallery state, registration in `openLayers` / `closeTopLayer`,
  keyboard handling while open.
- `src/lib/gestures.ts`: a vertical drag counterpart to `useHorizontalDrag`
  (direction lock and commit distances are reusable; the existing hook is
  horizontal-only).
- Tests: new jsdom specs for opening, switching, closing, and the layer
  behaviour; `articleMedia.spec.ts` conventions for media policy.
- Specs: one new capability, two delta specs on existing capabilities.
