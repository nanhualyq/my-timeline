/**
 * The library's unread count on the application's icon — the out-of-window
 * report the refresh notification used to be, on the reader's schedule
 * instead of the application's.
 *
 * One figure in, three platform answers out:
 *
 * - Windows has no badge-count API (`setBadgeCount` is documented as
 *   unsupported there), so the number is drawn into a small PNG and handed to
 *   `setOverlayIcon`, which the taskbar paints over the window's icon.
 * - macOS and Linux take the count directly (`setBadgeCount`), which the dock
 *   / launcher renders as a number.
 * - Android has no badge surface for this application at all, so it returns
 *   silently: the in-app panel and the sidebar counts are the report there,
 *   and this module must never invent a notification to fill the gap.
 *
 * Every path here fails silently. A missing permission, a shell that ignores
 * badges, a web build with no Tauri bridge — none of those is the reader's
 * problem, and none may turn a finished refresh into an error. The badge is a
 * courtesy; the sidebar's count is the record.
 */
import { getCurrentWindow } from "@tauri-apps/api/window";
import { isAndroid } from "./platform";

/** The overlay is scaled by the shell; drawn at 2x the 16px small-icon size
 *  so it stays crisp on a scaled taskbar. */
const OVERLAY_SIZE = 32;

/** Counts above this collapse to "99+", the way every badge does: a three
 *  digit number stops fitting on the icon and stops being readable anyway. */
const MAX_SHOWN = 99;

/** True where the taskbar takes an overlay icon instead of a badge count.
 *  Read per call, the way `isAndroid` reads its user agent, so a test can
 *  stub the platform before mounting. */
function isWindows(): boolean {
  const ua = typeof navigator === "undefined" ? "" : (navigator.userAgent ?? "");
  return /Windows/i.test(ua);
}

/**
 * Draw the count into a PNG: a red disc with the number on it, the shape
 * every messenger badge uses. Returns `null` where there is no canvas to
 * draw on (a headless or test environment), which the caller treats as
 * "nothing to show" rather than an error.
 */
function renderOverlay(count: number): Uint8Array | null {
  const canvas = document.createElement("canvas");
  canvas.width = OVERLAY_SIZE;
  canvas.height = OVERLAY_SIZE;
  const ctx = canvas.getContext("2d");
  if (!ctx) return null;

  ctx.beginPath();
  ctx.arc(
    OVERLAY_SIZE / 2,
    OVERLAY_SIZE / 2,
    OVERLAY_SIZE / 2,
    0,
    Math.PI * 2,
  );
  ctx.fillStyle = "#e5342a";
  ctx.fill();

  const label = count > MAX_SHOWN ? `${MAX_SHOWN}+` : String(count);
  ctx.fillStyle = "#ffffff";
  // The label shrinks as it grows so two and three digit numbers both stay
  // inside the disc instead of being clipped by it.
  ctx.font = `bold ${label.length > 2 ? 15 : 18}px sans-serif`;
  ctx.textAlign = "center";
  ctx.textBaseline = "middle";
  ctx.fillText(label, OVERLAY_SIZE / 2, OVERLAY_SIZE / 2 + 1);

  const dataUrl = canvas.toDataURL("image/png");
  const base64 = dataUrl.slice(dataUrl.indexOf(",") + 1);
  const binary = atob(base64);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i);
  return bytes;
}

/**
 * Show the library-wide unread count on the icon; `0` (or anything below 1)
 * clears it. Called with the same figure the sidebar's "All entries" badge
 * renders — this module owns no arithmetic, only presentation.
 */
export function setUnreadBadge(count: number): void {
  try {
    // No badge surface on Android, and no bridge in a plain web build:
    // both are "nothing to show", not a failure.
    if (isAndroid()) return;
    const window = getCurrentWindow();
    if (count < 1) {
      if (isWindows()) void window.setOverlayIcon(undefined).catch(ignore);
      else void window.setBadgeCount(undefined).catch(ignore);
      return;
    }
    if (isWindows()) {
      const bytes = renderOverlay(count);
      if (bytes) void window.setOverlayIcon(bytes).catch(ignore);
      return;
    }
    void window.setBadgeCount(count).catch(ignore);
  } catch {
    // No Tauri bridge here (or no window to badge): the sidebar count is
    // the whole report, which is the behavior without this module.
  }
}

/** A rejected badge call is never the reader's problem. */
function ignore(): void {
  // Deliberately empty.
}
