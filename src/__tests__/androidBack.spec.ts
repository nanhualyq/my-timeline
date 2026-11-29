import { describe, expect, it, vi } from "vitest";
import {
  BACK_HANDLER,
  browserBackBridge,
  installBackHandler,
  type BackBridgeTarget,
} from "../lib/android-back";

/** A stand-in for `window`, recording what the bridge writes. */
function fakeWindow(): Record<string, unknown> {
  return {};
}

/** A bridge that only counts calls, for the install/release contract. */
function countingBridge(): BackBridgeTarget & {
  installed: number;
  cleared: number;
  handler: (() => boolean) | null;
} {
  return {
    installed: 0,
    cleared: 0,
    handler: null,
    set(handler) {
      this.installed += 1;
      this.handler = handler;
    },
    clear() {
      this.cleared += 1;
      this.handler = null;
    },
  };
}

describe("android back bridge", () => {
  it("publishes the handler where the Activity looks for it", () => {
    const target = fakeWindow();
    const bridge = browserBackBridge(target);
    const handler = () => true;

    installBackHandler(handler, bridge);

    expect(target[BACK_HANDLER]).toBe(handler);
    expect((target[BACK_HANDLER] as () => boolean)()).toBe(true);
  });

  it("passes the handler's answer straight through", () => {
    const target = fakeWindow();
    installBackHandler(() => false, browserBackBridge(target));

    expect((target[BACK_HANDLER] as () => boolean)()).toBe(false);
  });

  it("removes the handler on release", () => {
    const target = fakeWindow();
    const release = installBackHandler(() => true, browserBackBridge(target));

    release();

    expect(BACK_HANDLER in target).toBe(false);
  });

  it("does nothing without a window", () => {
    const release = installBackHandler(() => true, browserBackBridge(undefined));

    expect(() => release()).not.toThrow();
  });

  it("installs once and clears once", () => {
    const bridge = countingBridge();
    const release = installBackHandler(() => true, bridge);

    expect(bridge.installed).toBe(1);
    expect(bridge.cleared).toBe(0);

    release();

    expect(bridge.cleared).toBe(1);
    expect(bridge.handler).toBeNull();
  });

  it("leaves no handler behind when installed twice and released once", () => {
    // The Activity asks whichever handler is current, so a second install must
    // replace the first rather than stack behind it.
    const target = fakeWindow();
    const first = vi.fn(() => true);
    const second = vi.fn(() => false);

    installBackHandler(first, browserBackBridge(target));
    const release = installBackHandler(second, browserBackBridge(target));

    expect((target[BACK_HANDLER] as () => boolean)()).toBe(false);
    release();
    expect(first).not.toHaveBeenCalled();
  });
});
