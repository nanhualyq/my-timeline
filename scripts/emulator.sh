#!/usr/bin/env bash
# Start the Android emulator with a window that actually fits the screen — or
# rescue one that came up off-screen.
#
#   ./scripts/emulator.sh          # start the AVD, fit its window, wait for boot
#   ./scripts/emulator.sh --fix    # move/resize the running window back on screen
#
# Why this exists: the emulator writes `window.scale = -1` (auto) to
# `emulator-user.ini` when it exits, and on this host (1493x933 logical screen at
# 150% scaling) auto scale for the 1080x2400 AVD yields a 425x949 window at
# y = -500 — taller than the display and above its top edge, so the title bar is
# unreachable and the window cannot be dragged back. A numeric `window.scale`
# plus an explicit origin is written before launch, and the live window is then
# clamped to the work area, because a quickboot snapshot can restore the old
# geometry regardless of the ini. See the Android section of AGENTS.md.
set -euo pipefail

# These scripts drive the Windows SDK (LOCALAPPDATA, cygpath, junctions, Win32
# window calls), so WSL's bash cannot run them — `npm run …` goes through
# scripts/run-bash.mjs for exactly that reason. Say so instead of letting `set -u`
# report `LOCALAPPDATA: unbound variable`.
if [ -z "${LOCALAPPDATA:-}" ]; then
  echo "LOCALAPPDATA is unset: run this from Git Bash on Windows (or npm run …, which finds it for you)" >&2
  exit 1
fi

avd="${AVD_NAME:-Medium_Phone_API_37.0}"
script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
sdk="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$LOCALAPPDATA/Android/Sdk}}"
# The AVD directory is not always `<name>.avd`: the emulator follows the `path=`
# entry of `<name>.ini`, which is what makes the folder renameable.
avd_dir="$(sed -n 's/^path=//p' "$HOME/.android/avd/$avd.ini" | tr -d '\r' | tr '\\' '/')"
if [ ! -d "$avd_dir" ]; then
  avd_dir="$HOME/.android/avd/$avd.avd"
fi
ini="$avd_dir/emulator-user.ini"
config="$avd_dir/config.ini"
adb="$sdk/platform-tools/adb.exe"
log="${TMPDIR:-/tmp}/my-timeline-emulator.log"

if [ "${1:-}" = "--fix" ]; then
  powershell -NoProfile -ExecutionPolicy Bypass -File "$script_dir/emulator-window.ps1"
  exit 0
fi

if "$adb" devices | awk '$1 ~ /^emulator-/ && $2 == "device" { found = 1 } END { exit !found }'; then
  echo "an emulator is already running (off-screen window? $0 --fix)"
  exit 0
fi

dev_w="$(sed -n 's/^hw\.lcd\.width=//p' "$config" 2>/dev/null | tr -d '\r')"
dev_h="$(sed -n 's/^hw\.lcd\.height=//p' "$config" 2>/dev/null | tr -d '\r')"
dev_w="${dev_w:-1080}"
dev_h="${dev_h:-2400}"
read -r work_w work_h < <(powershell -NoProfile -Command \
  'Add-Type -AssemblyName System.Windows.Forms; $a = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea; "$($a.Width) $($a.Height)"' | tr -d '\r')

# Fit both axes, leaving room for the emulator's own chrome and the taskbar.
scale=$(awk -v w="$work_w" -v h="$work_h" -v dw="$dev_w" -v dh="$dev_h" \
  'BEGIN { s = (w - 80) / dw; t = (h - 60) / dh; if (t < s) s = t; if (s > 1) s = 1; printf "%.2f", s }')

mkdir -p "$avd_dir"
printf 'window.x = 40\nwindow.y = 40\nwindow.scale = %s\n' "$scale" > "$ini"

echo "starting $avd at scale $scale ($dev_w x $dev_h device px on a ${work_w}x${work_h} screen)"
"$sdk/emulator/emulator" -avd "$avd" -read-only > "$log" 2>&1 &
echo "emulator log: $log"

"$adb" wait-for-device

# A restored quickboot snapshot keeps the geometry the window was last saved
# with, so clamp the live window rather than trusting the ini alone.
for _ in $(seq 1 30); do
  if out="$(powershell -NoProfile -ExecutionPolicy Bypass -File "$script_dir/emulator-window.ps1" 2>&1)"; then
    echo "$out"
    break
  fi
  sleep 1
done

for _ in $(seq 1 60); do
  if [ "$("$adb" shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = "1" ]; then
    echo "emulator-5554 booted"
    exit 0
  fi
  sleep 2
done
echo "emulator-5554 is connected but never reported boot_completed=1; see $log" >&2
exit 1
