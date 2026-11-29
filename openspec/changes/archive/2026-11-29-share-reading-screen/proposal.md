## Why

The reading screen has no way to pass an entry on: a reader who finds something worth keeping can open it in the browser but cannot hand it to another app, and Android's share sheet is the expected route for that. The webview does not implement `navigator.share` (Chromium excludes the share API from Android WebView, crbug.com/765923), so the application has to reach the platform's own `Intent.ACTION_SEND` to offer it at all.

Adding a fifth control beside the four the one-pane header already carries would squeeze the feed-and-date line to about 75 px on a 411 px phone, so the share action arrives together with the decision the compact header left open: the reading screen keeps only the star inline and moves its remaining actions into one menu.

## What Changes

- The reading screen gains a share action on Android, offering two payloads: **Share link** (the entry's URL alone, so chat apps render their link card) and **Share article text** (the entry's title, the rendered text of the article, and the URL).
- Sharing reaches the platform through a small Tauri mobile plugin owned by this repository (an Android `@Command` that builds `Intent.ACTION_SEND` and starts `Intent.createChooser`). It is the only part of the application written in Kotlin outside the generated Activity.
- The reading screen's actions become one menu: a `…` control in the header opens the application's existing bottom sheet with Share link, Share article text, Mark entry read/unread, Previous entry, and Next entry. On a narrow viewport the inline read toggle and the previous/next steps are removed — the menu is where they live now. On a wide viewport those inline controls stay as shortcuts and the `…` control offers the same menu, so a tablet in landscape can reach sharing too.
- The **BREAKING** part is presentational only: on a narrow viewport, marking an entry read or moving to the previous/next entry costs one tap more than it did. The star stays inline on every layout, and the article's own title stays the link to the original page.
- The share items appear only where the platform can share; elsewhere the menu carries the reading actions alone and nothing in the header pretends to be able to share.
- The sheet is a layer for the platform's back action: back closes it before it closes the reading screen, as back already does for a row's long-press menu.
- Article text is read from the rendered article (`innerText`) rather than re-derived from stored HTML, so what is shared is what the reader saw: paragraph breaks, code blocks, and quoted text keep their shape, and hidden markup contributes nothing.

## Capabilities

### New Capabilities

- `entry-sharing`: sharing the open entry from the reading screen — the two payloads and their exact contents, where the action is offered, and what it does *not* do (no network call, no mark-read, no state change beyond opening the platform's sheet).

### Modified Capabilities

- `mobile-shell`: the narrow reading screen's action set is restated — the star stays an inline icon control while the read toggle, the previous/next steps, and sharing are reached through one action menu in the header, with the same 44 px touch minimum, and the action menu counts as a layer the system back action closes.

## Impact

- `src-tauri/plugins/share/` (new) — a Tauri mobile plugin: `Cargo.toml`, `build.rs`, `src/lib.rs`, `permissions/default.toml`, `android/build.gradle.kts`, and `android/src/main/java/com/mytimeline/share/SharePlugin.kt` (the `ACTION_SEND` command). Added to the `src-tauri` workspace and registered in `src-tauri/src/lib.rs`; the Android project picks the module up through the generated `tauri.settings.gradle`, so nothing under `src-tauri/gen/android` is edited by hand.
- `src-tauri/capabilities/default.json` — the plugin's `share:default` permission.
- `src/lib/share.ts` (new) — the typed frontend wrapper (one `invoke`, plus the payload assembly and the platform gate), and `src/lib/platform.ts` if the availability predicate belongs beside `isAndroid`.
- `src/components/ReadingPane.vue` — the `…` control in the header, the narrow header losing the read toggle and the steps while keeping the star, the menu's event surface, and reading the article's text for the payload.
- `src/components/TouchMenu.vue` — a label prop instead of the hard-coded "Entry actions", and items that can be unavailable at either end of the list.
- `src/App.vue` — the pane menu's state, its item list and handlers, and its place in `openLayers` so the back action closes it first.
- Tests: `narrowLayout.spec.ts`, `touchTargets.spec.ts`, `app.spec.ts`, `androidBack.spec.ts` (the new layer) and a new `share.spec.ts` for the payload contents and the platform gate; the extraction of article text is verified in a real Chromium (headless Edge or the emulator), because jsdom does not implement `innerText`.
- No API, database, or sync changes. One new crate dependency in the workspace (the plugin itself), nothing from a registry.
