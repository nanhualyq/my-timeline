import {
  isPermissionGranted,
  requestPermission,
  sendNotification,
} from "@tauri-apps/plugin-notification";
import { isAndroid } from "./platform";

/**
 * The refresh summary's out-of-window channel — and only when the reader has
 * asked for it.
 *
 * The refresh-notification setting (device-local, default off) gates this
 * module: with it off, the in-app panel and the icon badge are the whole
 * report and nothing here runs. The setting is the reader's trade between
 * being informed and being interrupted, so this channel must never fire
 * uninvited.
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
 * Ask for the permission once, at the moment the setting is switched on,
 * while the reader is looking.
 *
 * The Settings dialog calls this with its toggle: a prompt at startup would
 * ask for a feature that is off by default, and asking at the first run that
 * finishes unfocused would put the dialog in front of an application the
 * reader has already left, where the platform drops it. Android only: below
 * Android 13 the permission is granted at install and the plugin's own
 * command resolves without prompting, and on desktop there is no runtime
 * permission to ask for at all.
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
