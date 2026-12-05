import {
  isPermissionGranted,
  requestPermission,
  sendNotification,
} from "@tauri-apps/plugin-notification";
import { isAndroid } from "./platform";

/**
 * The refresh summary's out-of-window channel.
 *
 * The in-app panel is the report for a reader sitting in the window; a run
 * that finishes after they switched away opens it into a window nobody is
 * looking at, and it withdraws on its own. This module is what reaches them
 * instead — and what deliberately does nothing when it cannot: a refused
 * permission or a platform without a notification layer degrades to today's
 * behavior (the panel only), because the count is a courtesy, not the record.
 *
 * What it says is the added-entry count and nothing else. Failures and skips
 * stay in the panel, which keeps them on screen until dismissed; a toast that
 * expires with the reason for a broken feed would report less than the reader
 * needs.
 */

/** What one finished run says, as a system notification. */
export function refreshNotification(newEntries: number): {
  title: string;
  body: string;
} {
  const entries = `${newEntries} new ${newEntries === 1 ? "entry" : "entries"}`;
  return { title: "Refresh complete", body: entries };
}

/**
 * Report a finished run's added entries, if this installation may.
 *
 * Silently a no-op when permission is refused, when the platform has no
 * notification layer to reach, or when the bridge fails: none of those is the
 * reader's problem, and none of them may turn a completed refresh into an
 * error.
 */
export async function notifyRefreshComplete(newEntries: number): Promise<void> {
  try {
    if (!(await isPermissionGranted())) return;
    sendNotification(refreshNotification(newEntries));
  } catch {
    // No notification layer here (or no permission to use it): the panel
    // remains the only report, which is the behavior without this module.
  }
}

/**
 * Ask for the permission once, at startup, while the reader is looking.
 *
 * Asking later — at the first run that finishes unfocused — would put the
 * dialog in front of an application the reader has already left, where the
 * platform drops it. Android only: below Android 13 the permission is granted
 * at install and the plugin's own command resolves without prompting, and on
 * desktop there is no runtime permission to ask for at all.
 */
export async function requestNotificationPermission(): Promise<void> {
  if (!isAndroid()) return;
  try {
    if (await isPermissionGranted()) return;
    await requestPermission();
  } catch {
    // Same silence as above: a refused or missing permission leaves the
    // panel as the report.
  }
}
