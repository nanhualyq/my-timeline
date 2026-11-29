/**
 * Which platform the frontend is running on.
 *
 * Two independent questions are asked of it, and they look alike but are not
 * the same. The document pickers need to know whether extensions or MIME types
 * are the way to name a file type; the reading screen needs to know whether the
 * platform offers a back action of its own. Both are properties of the platform
 * rather than of the viewport, so neither belongs in `viewport.ts`, whose
 * decisions can all change while the app keeps running in one window.
 *
 * The user agent is the only signal the webview gives, and it is read once per
 * call rather than cached: a test stubs `navigator` before mounting, and a
 * cached answer would survive the stub.
 */

/**
 * True on Android, where the system provides a back button or back gesture,
 * filters files by MIME type, and hands the app content references instead of
 * filesystem paths.
 */
export function isAndroid(userAgent?: string): boolean {
  const ua =
    userAgent ??
    (typeof navigator === "undefined" ? "" : (navigator.userAgent ?? ""));
  return /Android/i.test(ua);
}
