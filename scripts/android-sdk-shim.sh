#!/usr/bin/env bash
# Lay out a shadow Android SDK whose `platform-tools/adb.exe` is the shim from
# `scripts/adb-shim`, so `tauri android dev` gets past cargo-mobile2's
# boot-animation wait on emulators where `init.svc.bootanim` is empty.
#
#   ./scripts/android-sdk-shim.sh                      # build + create the shadow SDK
#   ANDROID_HOME="$LOCALAPPDATA/android-sdk-shim" npm run android:dev
#
# Usually you want `npm run android:dev:shim` instead, which runs this and then
# the CLI. Everything except `platform-tools` is a directory junction to the real
# SDK, so SDK updates need no rerun; the copied real adb does, which is why this
# refreshes it. See the Android section of AGENTS.md.
set -euo pipefail

repo="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
shadow="${1:-${ANDROID_SDK_SHIM:-$LOCALAPPDATA/android-sdk-shim}}"
default_sdk="$LOCALAPPDATA/Android/Sdk"
sdk="${ANDROID_SDK_ROOT:-${ANDROID_HOME:-$default_sdk}}"

# Never build the shadow out of itself: an ANDROID_HOME already pointing at it
# would otherwise copy the shim in as the "real" adb.
if [ "$(cd "$sdk" 2>/dev/null && pwd)" = "$(cd "$shadow" 2>/dev/null && pwd)" ]; then
  sdk="$default_sdk"
fi
if [ ! -d "$sdk/platform-tools" ]; then
  echo "no Android SDK at $sdk — set ANDROID_HOME/ANDROID_SDK_ROOT" >&2
  exit 1
fi

cargo build --release --manifest-path "$repo/scripts/adb-shim/Cargo.toml"
shim_exe="$repo/scripts/adb-shim/target/release/adb-shim.exe"

mkdir -p "$shadow"
for entry in "$sdk"/*; do
  name="$(basename "$entry")"
  [ "$name" = platform-tools ] && continue
  # Never replace an existing junction: removing one is how you end up deleting
  # the real SDK's contents.
  if [ -e "$shadow/$name" ]; then
    continue
  fi
  powershell -NoProfile -Command \
    "New-Item -ItemType Junction -Path '$(cygpath -w "$shadow/$name")' -Target '$(cygpath -w "$entry")' | Out-Null"
done

tools="$shadow/platform-tools"
mkdir -p "$tools"
# Refresh the copied real binary only when the SDK's own adb is newer, so the
# every-run cost stays a single file comparison.
if [ ! -f "$tools/adb-real.exe" ] || [ "$sdk/platform-tools/adb.exe" -nt "$tools/adb-real.exe" ]; then
  cp "$sdk/platform-tools/adb.exe" "$tools/adb-real.exe"
  for file in "$sdk"/platform-tools/*; do
    name="$(basename "$file")"
    [ "$name" = adb.exe ] && continue
    [ "$name" = adb-real.exe ] && continue
    cp -r "$file" "$tools/$name"
  done
fi
cp "$shim_exe" "$tools/adb.exe"

echo "shadow SDK: $shadow"
echo "run: ANDROID_HOME='$shadow' npm run android:dev"
