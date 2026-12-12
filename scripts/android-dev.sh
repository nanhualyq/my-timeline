#!/usr/bin/env bash
# `tauri android dev` on this emulator, one command.
#
# cargo-mobile2 waits for `adb shell getprop init.svc.bootanim` to print
# `stopped`, and this AVD reports it empty, so plain `tauri android dev` hangs
# after the Gradle build (see the Android section of AGENTS.md). This wraps adb
# through a shadow SDK, then runs the CLI with any extra args forwarded:
#
#   npm run android:dev:shim            # or: ./scripts/android-dev.sh --no-watch
set -euo pipefail

# These scripts drive the Windows SDK (LOCALAPPDATA, cygpath, junctions, Win32
# window calls), so WSL's bash cannot run them — `npm run …` goes through
# scripts/run-bash.mjs for exactly that reason. Say so instead of letting `set -u`
# report `LOCALAPPDATA: unbound variable`.
if [ -z "${LOCALAPPDATA:-}" ]; then
  echo "LOCALAPPDATA is unset: run this from Git Bash on Windows (or npm run …, which finds it for you)" >&2
  exit 1
fi

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
shadow="${ANDROID_SDK_SHIM:-$LOCALAPPDATA/android-sdk-shim}"

"$here/android-sdk-shim.sh" "$shadow" >/dev/null

adb="$shadow/platform-tools/adb.exe"
if ! "$adb" devices | awk '$2 == "device" { found = 1 } END { exit !found }'; then
  "$here/emulator.sh"
fi

# NDK is read from NDK_HOME only; pick the newest one in the real SDK.
if [ -z "${NDK_HOME:-}" ]; then
  real_sdk="$LOCALAPPDATA/Android/Sdk"
  NDK_HOME="$(ls -d "$real_sdk"/ndk/*/ 2>/dev/null | sort -V | tail -1)"
  NDK_HOME="${NDK_HOME%/}"
  if [ -z "$NDK_HOME" ]; then
    echo "no NDK under $real_sdk/ndk — set NDK_HOME" >&2
    exit 1
  fi
  export NDK_HOME
fi

export ANDROID_HOME="$shadow"
# A Machine-level ANDROID_SDK_ROOT still points at the real SDK, and Gradle
# refuses to run when the two name different paths ("use only one way to
# inject the SDK location"). Everything after this line wants the shadow —
# the shim build above already ran and read the real path, so drop it here.
unset ANDROID_SDK_ROOT
cd "$here/.."
exec npx tauri android dev "$@"
