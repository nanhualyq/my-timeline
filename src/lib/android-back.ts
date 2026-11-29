/**
 * The page side of the Android back action.
 *
 * Android's back button reaches the Activity, not the page: unlike a browser,
 * the WebView does not route it into the document's history here — measured on
 * the emulator, `canGoBack()` reports false while `history.length` is 2, so the
 * `popstate` handler in `back-stack.ts` never fires. The Activity therefore
 * asks the page a direct question instead: "did you close something?", and
 * finishes the app only when the answer is no.
 *
 * The contract is one JS boolean, returned synchronously. The native side reads
 * `evaluateJavascript`'s result as JSON, so a truthy string such as "1" would
 * arrive as `"1"` and be treated as false — return `true`, never a value that
 * merely looks true.
 */

/** Where the Activity looks for the handler, in `MainActivity.kt`. */
export const BACK_HANDLER = "__closeTopLayer" as const;

/** The subset of `window` this module touches, so it can be tested without one. */
export interface BackBridgeTarget {
  set(handler: () => boolean): void;
  clear(): void;
}

type BackWindow = Record<string, unknown>;

export function browserBackBridge(
  target: BackWindow | undefined = typeof window === "undefined"
    ? undefined
    : (window as unknown as BackWindow),
): BackBridgeTarget {
  return {
    set(handler) {
      if (target) target[BACK_HANDLER] = handler;
    },
    clear() {
      if (target) delete target[BACK_HANDLER];
    },
  };
}

/**
 * Publish `handler` for the Activity and return the matching release. The
 * handler answers true when it closed a layer and false when the app had
 * nothing open — the Activity's only reason to consult it.
 */
export function installBackHandler(
  handler: () => boolean,
  bridge: BackBridgeTarget = browserBackBridge(),
): () => void {
  bridge.set(handler);
  return () => bridge.clear();
}
