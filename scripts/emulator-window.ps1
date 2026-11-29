# Move an already-running emulator window back onto the primary screen, and
# shrink it if it is taller/wider than the work area. Called by
# `scripts/emulator.sh --fix`; see the Android section of AGENTS.md for why the
# window ends up at a negative Y in the first place.
Add-Type @'
using System;
using System.Runtime.InteropServices;
public class EmuWindow {
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int cx, int cy, uint flags);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
  public static RECT Rect(IntPtr handle) { RECT r; GetWindowRect(handle, out r); return r; }
}
'@
Add-Type -AssemblyName System.Windows.Forms

$proc = Get-Process -Name 'qemu-system-*' -ErrorAction SilentlyContinue |
  Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
if (-not $proc) { Write-Output 'no emulator window is open'; exit 1 }

$handle = $proc.MainWindowHandle
$area = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea
$before = [EmuWindow]::Rect($handle)
$width = [Math]::Min($before.Right - $before.Left, $area.Width - 8)
$height = [Math]::Min($before.Bottom - $before.Top, $area.Height - 8)

# 0x0040 = SWP_SHOWWINDOW, in case the window was left hidden.
[EmuWindow]::SetWindowPos($handle, [IntPtr]::Zero, $area.X + 4, $area.Y + 4, $width, $height, 0x0040) | Out-Null

$after = [EmuWindow]::Rect($handle)
'window {0},{1} {2}x{3} -> {4},{5} {6}x{7}' -f $before.Left, $before.Top, ($before.Right - $before.Left), ($before.Bottom - $before.Top),
  $after.Left, $after.Top, ($after.Right - $after.Left), ($after.Bottom - $after.Top)
