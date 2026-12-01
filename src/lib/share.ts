import { invoke } from "@tauri-apps/api/core";
import { isAndroid } from "./platform";

/**
 * Handing the entry being read to another application.
 *
 * The web has one way to do this — `navigator.share` — and Android's WebView
 * does not implement it: Chromium keeps the share API out of WebView
 * (`not-webview-exposed.txt`, crbug.com/765923), and the emulator confirms it
 * (`typeof navigator.share` is `undefined` in the app's own webview). So the
 * share itself is a native command, and this module is everything between the
 * reader's choice and that command: what a share says, and whether there is a
 * share to offer at all.
 *
 * The two payload shapes are stated here rather than in Kotlin because they are
 * behavior — the `entry-sharing` spec says exactly what each carries — and
 * because a test can assert a string where it cannot assert an intent.
 */

/** Which of the two shares the reader chose. */
export type ShareKind = "link" | "article";

/** What a share is made of: the entry as the reading screen has it. */
export interface ShareSource {
  title: string;
  link: string | null;
  /** The article's rendered text — what the reader is looking at, or an empty
   *  string when the article renders no text. */
  text: string;
}

/** What reaches the platform: a subject a target may show, and the body. */
export type ShareRequest = {
  subject: string;
  text: string;
};

/**
 * Whether this platform can share.
 *
 * Android only, and by the same reading of the user agent the back action uses:
 * the native command is the only sharing interface the application has, and on
 * desktop it answers with an error rather than a sheet (see the plugin's stub).
 */
export function shareSupported(): boolean {
  return isAndroid();
}

/**
 * The payload for one kind of share, or null where that share cannot be made.
 *
 * - A link share is the URL and nothing else, so a chat application renders its
 *   own link card instead of a wall of article text. The title travels as the
 *   subject, which mail applications show and most targets ignore.
 * - An article share is the title, then the article's text, and nothing else:
 *   the URL is what the link share carries, and appending it here duplicates
 *   that action and ends a clean message on a bare URL. With no readable text
 *   the share is the title alone, rather than an empty message.
 *
 * `null` for a link share of an entry that has no link is what keeps the action
 * out of the menu: an offer that cannot be honoured is worse than no offer.
 */
export function sharePayload(
  kind: ShareKind,
  source: ShareSource,
): ShareRequest | null {
  if (kind === "link") {
    if (!source.link) return null;
    return { subject: source.title, text: source.link };
  }
  const body = source.text.trim();
  const parts = [source.title];
  if (body) parts.push(body);
  return { subject: source.title, text: parts.join("\n\n") };
}

/**
 * Hand a payload to the platform's own sharing interface.
 *
 * Resolves once the chooser has been started. Whether the reader picks a target
 * is the platform's business, and dismissing the sheet rejects nothing.
 */
export async function share(request: ShareRequest): Promise<void> {
  await invoke("plugin:share|share_text", request);
}
