# AGENTS.md

Notes for agents working in this repository.

## What this is

A Tauri 2 + Vue 3 + TypeScript RSS reader. The Rust side (`src-tauri/src`) owns
SQLite, fetching, sanitizing, and sync; the Vue side (`src`) owns layout, input,
and orchestration. Behavioral specs live in `openspec/specs`; changes are planned
in `openspec/changes`.

## Verifying behavior — do not verify by screenshot

Screenshots tell you a window rendered, nothing about what the app did. Both
targets can be driven at the DOM level instead. Prefer this over clicking
guessed pixel coordinates: a wrong guess looks exactly like a broken feature.

Shared CDP helper used below (Node 22+ ships a global `WebSocket`):

```js
// node eval.mjs <wsUrl> <expression>
const [wsUrl, expression] = process.argv.slice(2);
const ws = new WebSocket(wsUrl);
await new Promise((res, rej) => { ws.onopen = res; ws.onerror = rej; });
ws.send(JSON.stringify({
  id: 1,
  method: "Runtime.evaluate",
  params: { expression, returnByValue: true, awaitPromise: true },
}));
const reply = await new Promise((resolve) => {
  ws.onmessage = (e) => { const m = JSON.parse(e.data); if (m.id === 1) resolve(m); };
});
console.log(JSON.stringify(reply.result, null, 2));
```

### Android: emulator + adb + CDP (verified, primary route for behavior)

The frontend is shared with desktop, and debug builds expose the WebView to the
DevTools protocol, so this is the cheapest way to exercise real behavior —
including real touch gestures, which go through the browser's gesture
arbitration that jsdom does not simulate.

```bash
export ANDROID_HOME="$LOCALAPPDATA/Android/Sdk"
export NDK_HOME="$ANDROID_HOME/ndk/30.0.16248370"
export PATH="$ANDROID_HOME/platform-tools:$PATH"

npm run android:emulator        # start the AVD, fit its window, wait for boot (if none is running)
npx tauri android build --apk --debug        # debug allows cleartext, for local fixtures
adb install -r src-tauri/gen/android/app/build/outputs/apk/universal/debug/app-universal-debug.apk
adb shell am start -n com.mytimeline.app/.MainActivity

PID=$(adb shell pidof com.mytimeline.app | tr -d '\r')
adb forward tcp:9333 localabstract:webview_devtools_remote_$PID
curl -s http://127.0.0.1:9333/json     # -> webSocketDebuggerUrl

node eval.mjs "$WS" "document.querySelector('.list-header').innerText"
```

**The emulator window comes up half off-screen, title bar out of reach.** The
emulator writes `window.scale = -1` (auto) into its `emulator-user.ini` on exit,
and with auto scale this 1080x2400 AVD becomes a 425x949 window placed at
**y = -500** on the 1493x933 display: taller than the screen *and* above its top
edge, so it can neither be seen nor dragged. A numeric `window.scale` with an
explicit `window.x`/`window.y` is honoured, but a quickboot snapshot can restore
the old geometry regardless, so `scripts/emulator.sh` does both — writes the ini
from the primary screen's working area before launching, then clamps the live
window to that area with Win32 `SetWindowPos` once the device connects (it is
what prints the `window … -> …` line). For a window that is already off-screen
run `npm run android:emulator -- --fix`, or use Windows' own Alt+Space → Move.
The AVD folder is `~/.android/avd/Medium_Phone.avd` although the AVD is named
`Medium_Phone_API_37.0`: the emulator follows the `path=` entry in
`~/.android/avd/<name>.ini`, so anything reading or writing files inside the AVD
has to resolve it that way instead of assuming `<name>.avd`.

- `Runtime.evaluate` for assertions and for clicking known elements
  (`element.click()`); `Input.dispatchTouchEvent` / `dispatchMouseEvent` when the
  real input pipeline matters (touch gestures, scrolling, hover).
- Read coordinates from the DOM (`getBoundingClientRect()`) rather than from a
  screenshot; the viewport is in CSS pixels (411 x 914 on the default AVD).
- The emulator has network access; a host-side `python -m http.server` is the
  deterministic source of a feed.
- **`http://10.0.2.2:<port>` is not reliable here: prefer `adb reverse`.**
  Verified against the default AVD on this machine (`android-37.0` x86_64): the
  host had `python -m http.server 8899` bound to `0.0.0.0` and serving the
  fixture (`curl` from the host returned it), `adb shell ip route` showed the
  expected `10.0.2.0/24 dev eth0`, yet `add_feed` against
  `http://10.0.2.2:8899/rss.xml` failed with
  `error sending request ... operation timed out`. Instead, forward the
  emulator's own loopback to the host and address it as `127.0.0.1`:

  ```bash
  cd <fixture-dir> && python -m http.server 8899 &
  adb reverse tcp:8899 tcp:8899     # device:8899 -> host:8899
  # then feed the app http://127.0.0.1:8899/rss.xml
  ```

  A debug build permits cleartext; release APKs forbid it, so verify before
  relying on a local fixture in a release build. Note that a `fetch` from the
  WebView to a bare `http.server` reports `TypeError: Failed to fetch` even when
  the connection succeeded, because the server sends no CORS headers — the
  application's own fetcher (an `invoke`) is the honest test of reachability.
- `--target x86_64` on the build above yields a ~230 MB APK instead of the
  ~820 MB universal one, which is the difference between a tolerable and a
  painful install loop. Verified only in part on this machine: the flag does
  restrict the Rust build to `x86_64-linux-android`, but tauri-cli 2.13 still
  reported `Finished 1 APK at … /apk/universal/debug/app-universal-debug.apk`
  (~433 MB). That installed over adb in ~25 s, so the loop is workable either
  way; re-measure before quoting a size.

**`npm run android:dev` hangs on this emulator — after the Gradle build, before
`adb install`, printing nothing — unless `adb` is wrapped (workaround at the end
of this note).** Don't read the `Error The "beforeDevCommand" terminated with a
non-zero status code` (or `Port 1420 is already in use`) as the cause — the first
is only the vite child being killed when you interrupt the hang, the second is a
stale dev server still holding 1420/1421 (`taskkill` it). The real cause is
`cargo_mobile2::android::Device::run_with_application_id_suffix`, which for any
serial starting with `emulator` calls `wait_device_boot` before `install_apk`:

```rust
cmd.args(["shell", "getprop", "init.svc.bootanim"]);
if stdout.trim() == "stopped" { break; }   // only exit
sleep(Duration::from_secs(2));
```

This AVD (`android-37.0` `google_apis_playstore` x86_64) has
`debug.sf.nobootanimation=1`, so `init.svc.bootanim` is **empty** and the loop is
infinite. Verified against the running command: an `adb` client spawns every 2 s
and a short-lived `getprop` shows up on the device, but no `pm install`/
`am start` ever runs and the CLI never reaches its `Watching … for changes…`
line (printed only after `run()` returns). cargo-mobile2 0.23.0 / tauri-cli
2.13.0 still have the identical check, so upgrading does not help.

Consequences: `npm run android:build` is unaffected (no device step), which is
why the build + `adb install` + `am start` route above works at all — but a
`build` embeds `dist` instead of loading `devUrl`, so frontend edits need a
rebuild and reinstall, not a hot reload. A physical device (serial not starting
with `emulator`) skips the wait entirely. The wait only needs *some* answer other
than empty, so the fix is to wrap `adb` for this one query:

```bash
npm run android:dev:shim            # one command: emulator + shadow SDK + tauri android dev
```

That script (`scripts/android-dev.sh`) starts the emulator if no device is
connected, sets up/refreshes the shadow SDK, exports `ANDROID_HOME` to it and
`NDK_HOME` to the newest `$LOCALAPPDATA/Android/Sdk/ndk/*` (the NDK is read from
`NDK_HOME` only), then execs `tauri android dev` with any extra args forwarded
(`npm run android:dev:shim -- --no-watch`). Plain `npm run android:dev` stays the
bare CLI, so it still hangs here — and would let the CLI launch the emulator
itself, with the auto-scaled off-screen window described above.

Both npm entries go through `scripts/run-bash.mjs`, which resolves *Git* Bash by
absolute path. npm runs scripts with `cmd.exe`, so a bare `bash` is whatever PATH
says: `C:\Windows\System32\bash.exe` is the WSL launcher, and when System32
precedes Git's `bin` the script runs as Linux bash, where `LOCALAPPDATA`,
`cygpath` and Win32 junctions do not exist (`LOCALAPPDATA: unbound variable`).
Set `GIT_BASH` to point at another `bash.exe`, `RUN_BASH_VERBOSE=1` to see which
one is used.

`scripts/android-sdk-shim.sh` compiles `scripts/adb-shim` (a Rust `adb` wrapper)
and lays out that shadow SDK: `platform-tools` is a real directory holding the
real binary as `adb-real.exe` plus the shim as `adb.exe`, and every other
entry (`ndk`, `platforms`, `build-tools`, `emulator`, `system-images`, …) is a
directory junction to the real SDK. The shim intercepts only
`[shell, getprop, init.svc.bootanim]` — answering `stopped` when the real adb
prints nothing, passing a non-empty answer through — and forwards every other
invocation verbatim, stdio and exit code included, so install, logcat and the
shared adb server behave exactly as before. Re-run the script after an SDK
update (that is what refreshes the copied `adb-real.exe`); it deliberately never
deletes an existing junction, because on Windows that is how you end up deleting
the real SDK's contents.

Verified with that setup: `Performing Streamed Install` → `Starting: Intent` →
`Watching … for changes…` (from a run of `npm run android:dev:shim` alone, with
no environment exports beforehand), the WebView loads the vite dev server
(`http://tauri.localhost/@vite/client` in the document, a `<style>` edit showed
up in the running app within seconds), and touching `src-tauri/src/lib.rs` ran
the whole build → reinstall → restart cycle. The npm wrapper's napi binary stays
untouched, so this needs no rebuild of the CLI. Note that a dev install points
the WebView at the dev server, so after stopping `android dev` that app is blank
until you rerun it or reinstall a `build` APK. A locally patched `tauri-cli`
(`cargo install tauri-cli --config 'patch.crates-io.cargo-mobile2.path=…'`, then
`cargo-tauri android dev`) also works but is more work; the proper fix is
upstream: treat an empty value as booted, or check `sys.boot_completed`.

**One Android library in this repo is ours: `src-tauri/plugins/share`.** It is a
Tauri mobile plugin (a Kotlin `@Command` building `Intent.ACTION_SEND`, plus a
Rust stub for every non-Android target), and it exists because Android's WebView
has no `navigator.share` — measured here, `typeof navigator.share` is
`undefined` in the app's own webview. It needs no hand edits under
`src-tauri/gen/android`: the CLI rebuilds `gen/android/tauri.settings.gradle`
from the dependency graph (that file is gitignored), so the workspace member in
`src-tauri/Cargo.toml` is what puts `include ':tauri-plugin-share'` there. The
first `tauri android build` after adding or changing it is a Gradle sync on top
of the Rust cross-build, so it takes a couple of minutes longer than an APK
rebuild with the plugin already in place. Its `android/build.gradle.kts` pins
`compileSdk 37` / `minSdk 24` to the app module on purpose: a mismatch fails in
Gradle, not in Rust, which is a much less obvious error.

### Desktop: `npm run dev`, driven by hand or by CDP

```bash
npm run dev        # debug build, own data dirs (runs beside a release install)
```

The dev webview keeps WebView2's own DevTools (F12 / right-click → Inspect). It
can also be driven over CDP like the Android build — point WebView2 at a port and
read `webSocketDebuggerUrl` from `/json/list`:

```bash
WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222 npm run dev
curl -s http://127.0.0.1:9222/json/list   # -> webSocketDebuggerUrl, then eval.mjs above
```

This works while a release install is running, because debug desktop builds
override their app directories (`$DATA/com.mytimeline.app-dev`,
`$LOCALAPPDATA/com.mytimeline.app-dev`) in `src-tauri/src/lib.rs`.

A debug desktop window also says so on screen: its icon is the icon the build
ships with the hue rotated to orange, and its title reads `my-timeline (dev)`.
Both come from `src-tauri/src/devicon.rs`, gated on the same
`debug_assertions`-and-desktop predicate that selects those directories, and
neither adds an asset file — the source image is the icon already embedded in
the executable. Deliberate, so do not "fix" the difference, and do not read a
debug screenshot as a release one. Windows draws the taskbar button from the
small icon, which is the one tauri sets, so the button is orange too; the window
icon on macOS is not a thing that can be set, so only the title applies there.

**`0x8007139F` (`ERROR_INVALID_STATE`) when creating the webview means two
instances shared one WebView2 user data folder with different browser
arguments.** WebView2 keys one browser process per user data folder and treats
`AdditionalBrowserArguments` as global state for it, so a second environment
whose arguments differ — adding `--remote-debugging-port` is enough — fails
outright instead of opening a port. Before the directory override existed, dev
and release both resolved the folder to `%LOCALAPPDATA%\com.mytimeline.app`
(derived from the bundle identifier, which `tauri dev` does not change), so this
happened whenever the production app was left running. If it reappears, the
culprit is a live `msedgewebview2` browser process on the same folder, not the
port itself: quit the other instance, or give this one a separate folder with
`WEBVIEW2_USER_DATA_FOLDER`.

Notes for this app:

- `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS` is *appended to* (and wins over) the
  arguments wry sets via `additionalBrowserArgs`, so the environment variable is
  the less invasive way to add the flag. The config route works too, but it
  replaces wry's defaults — include
  `--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection` yourself.
- `dataDirectory` in `app.windows[]` is ignored in tauri 2.12: the
  `From<&WindowConfig> for WebviewAttributes` conversion never maps it. Use
  `appDirectoriesOverride` (as this app does), `WEBVIEW2_USER_DATA_FOLDER`, or
  `WebviewWindowBuilder::data_directory`.
- Two webview instances with *identical* arguments (plain `npm run dev` next to a
  release install) coexist fine; only differing arguments fail.

**Stopping the dev build by image name stops the reader's release install too.**
The debug executable is `src-tauri/target/debug/my-timeline.exe` and the packaged
one is `my-timeline.exe`: same image name, different path, so
`taskkill /IM my-timeline.exe /F` — or `pkill -f my-timeline`, or
`Stop-Process -Name my-timeline` — ends every copy on the machine, including a
release install someone is using. Stop it through the CLI instead: Ctrl-C in the
`npm run dev` terminal ends `tauri dev`, its `cargo run` child, and vite together.
If the window has to go on its own, close it, or pick the PID by path:

```powershell
Get-Process my-timeline | Select-Object Id, Path            # which one is which
Get-Process my-timeline | Where-Object { $_.Path -like '*\target\debug\*' } | Stop-Process
```

Killing only the window is also half a stop in the other direction: `tauri dev`,
its `cargo run` child, and vite are three processes, so the window going away
leaves the CLI and the dev server running and the terminal still busy. The same
name-matching hazard applies to `node.exe` (vite) and `msedgewebview2.exe` (the
webview every WebView2 application on the machine shares).

### Picking the layer — all rows verified against WebView2 runtime 158.0.4370.45

Each tool only proves its own layer: a green jsdom test says nothing about
WebView2, and CDP says nothing about the native shell or a release build.

| Tool | Proves | Cost | Platform |
| --- | --- | --- | --- |
| `cargo test` | db/fetch/sync logic on real SQLite (`db::open_memory`) | none | all |
| `npm test` (jsdom + `vi.mock("@tauri-apps/api/core")`) | component logic and events | none | all |
| `mockIPC` (`@tauri-apps/api/mocks`) | the real `invoke` → `__TAURI_INTERNALS__` path, argument serialization | none | all |
| Vite + headless Edge + injected `__TAURI_INTERNALS__` | real Chromium layout, CSS, media queries, hit testing | Edge installed | all |
| CDP (`--remote-debugging-port`) | real app, real backend, whole protocol | none | desktop, per app |
| tauri-driver + msedgedriver | real app through W3C WebDriver (elements, clicks, `execute`) | driver version must equal the WebView2 runtime | Win/Linux |
| adb + CDP / `uiautomator dump` | Android, real touch / native layer | emulator | Android |

Default set: `cargo test`, `npm test`, and CDP on the real app. Add tauri-driver
only when a WebDriver client or a platform matrix is wanted.

- Use jsdom for components and CDP for behavior. Reach for a real browser only
  when layout is what you are checking: jsdom performs no layout, so
  `getBoundingClientRect()` and `matchMedia` results there are fiction.
- Prefer `mockIPC` over `vi.mock("@tauri-apps/api/core")` when the command name
  or the argument shape is what could be wrong — it goes through the real
  serialization. Neither sees Rust-side serde, which only the two real-app rows do.
- tauri-driver (installed as `~/.cargo/bin/tauri-driver.exe`; `msedgedriver.exe`
  must match the WebView2 runtime version, from
  `https://msedgedriver.microsoft.com/<version>/edgedriver_win64.zip`). It takes
  `tauri:options.application`, then plain W3C calls work:

  ```bash
  tauri-driver --native-driver %TEMP%/wd/msedgedriver.exe --port 4444
  # POST /session   {"capabilities":{"alwaysMatch":{"tauri:options":{"application":"…/target/debug/my-timeline.exe"}}}}
  # POST /session/{id}/execute/sync  {"script":"return document.querySelector('.list-header').innerText","args":[]}
  # POST /session/{id}/element      {"using":"css selector","value":".list-header"}  then GET …/text
  # DELETE /session/{id}
  ```

  Build the target with `npx tauri build --debug --no-bundle` (it embeds the
  frontend, so the driver can launch it without a dev server). Only webview
  content is reachable — native menus and file dialogs are not. macOS has no
  WebDriver path.
- The web build in a real browser is the cheapest layout harness: run
  `npm run dev:web`, launch
  `msedge --headless=new --remote-debugging-port=9333 --user-data-dir=<temp>` on
  `http://localhost:1420`, then inject a stub before the app boots:

  ```js
  // CDP: Page.addScriptToEvaluateOnNewDocument, then Page.reload
  window.__TAURI_INTERNALS__ = {
    invoke: (cmd, args) => Promise.resolve({ list_feeds: [], list_entries: [], … }[cmd] ?? null),
    transformCallback: (cb) => cb,
  };
  ```

- Do not build on `tauri::test` (`mock_builder`/`get_ipc_response`) yet. It needs
  `tauri = { features = ["test"] }` in `[dev-dependencies]`, and every command
  and helper taking `tauri::AppHandle` must become generic over `R: Runtime`
  first (`AppHandle` defaults to `Wry`, whose `CommandArg` does not apply to
  `MockRuntime`) — that part works. But even a bare
  `mock_builder().build(mock_context(noop_assets()))` makes the test binary fail
  to load with `STATUS_ENTRYPOINT_NOT_FOUND (0xc0000139)` on Windows, before any
  test runs, and it survives `cargo clean -p my-timeline`. Unexplained; revisit
  before trusting command-level tests.

### Builds

```bash
npm run check                  # vue-tsc
npm test                       # vitest
cd src-tauri && cargo test     # Rust
npm run build:app              # desktop bundles (msi + nsis)
npm run android:build          # release APK
npm run android:dev:shim       # Android dev on the emulator (see the Android section)
```

## When a change is implemented

Update the change's task checkboxes as work lands, and record anything the
implementation learned that changes the design (a browser behavior, a platform
limit) in that change's `design.md` — not only in the code comment.
