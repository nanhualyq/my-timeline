import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const windowApi = vi.hoisted(() => ({
  setBadgeCount: vi.fn(async (_count?: number) => undefined),
  setOverlayIcon: vi.fn(async (_icon?: Uint8Array) => undefined),
}));

/** What `getCurrentWindow` answers; a test can make it throw to stand in for
 *  a plain web build with no Tauri bridge. */
const bridge = vi.hoisted(() => ({
  getWindow: (): unknown => windowApi,
}));

vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => bridge.getWindow(),
}));

import { setUnreadBadge } from "../lib/badge";

const DESKTOP_UA =
  "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 " +
  "(KHTML, like Gecko) Chrome/145.0.0.0 Safari/537.36";
const LINUX_UA =
  "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 " +
  "(KHTML, like Gecko) Chrome/145.0.0.0 Safari/537.36";
const ANDROID_UA =
  "Mozilla/5.0 (Linux; Android 16; Medium_Phone_API_37.0) AppleWebKit/537.36 " +
  "(KHTML, like Gecko) Chrome/145.0.0.0 Mobile Safari/537.36";

/** jsdom has no canvas: the Windows branch draws one, so the drawing surface
 *  is faked here with just what the renderer touches. A data URL of one
 *  transparent pixel keeps the base64 round-trip real. */
function installCanvas() {
  const ctx = {
    beginPath: vi.fn(),
    arc: vi.fn(),
    fill: vi.fn(),
    fillText: vi.fn(),
    font: "",
    fillStyle: "",
    textAlign: "",
    textBaseline: "",
  };
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue(
    ctx as unknown as CanvasRenderingContext2D,
  );
  vi.spyOn(HTMLCanvasElement.prototype, "toDataURL").mockReturnValue(
    "data:image/png;base64,iVBORw0KGgo=",
  );
  return ctx;
}

function usePlatform(userAgent: string) {
  vi.stubGlobal("navigator", { userAgent });
}

beforeEach(() => {
  windowApi.setBadgeCount.mockClear();
  windowApi.setOverlayIcon.mockClear();
  bridge.getWindow = () => windowApi;
});

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe("the icon badge", () => {
  it("passes the count straight through on a count-taking platform", () => {
    usePlatform(LINUX_UA);

    setUnreadBadge(12);

    expect(windowApi.setBadgeCount).toHaveBeenCalledWith(12);
    expect(windowApi.setOverlayIcon).not.toHaveBeenCalled();
  });

  it("clears the badge at zero", () => {
    usePlatform(LINUX_UA);

    setUnreadBadge(0);

    expect(windowApi.setBadgeCount).toHaveBeenCalledWith(undefined);
  });

  it("draws a number overlay on Windows, where counts are unsupported", () => {
    usePlatform(DESKTOP_UA);
    const ctx = installCanvas();

    setUnreadBadge(7);

    expect(windowApi.setBadgeCount).not.toHaveBeenCalled();
    expect(windowApi.setOverlayIcon).toHaveBeenCalledTimes(1);
    const icon = windowApi.setOverlayIcon.mock.calls[0][0];
    expect(icon).toBeInstanceOf(Uint8Array);
    expect((icon as Uint8Array).length).toBeGreaterThan(0);
    expect(ctx.fillText).toHaveBeenCalledWith("7", expect.any(Number), expect.any(Number));
  });

  it("collapses a hundred-plus count to 99+ on the overlay", () => {
    usePlatform(DESKTOP_UA);
    const ctx = installCanvas();

    setUnreadBadge(1234);

    expect(ctx.fillText).toHaveBeenCalledWith(
      "99+",
      expect.any(Number),
      expect.any(Number),
    );
  });

  it("clears the Windows overlay at zero", () => {
    usePlatform(DESKTOP_UA);

    setUnreadBadge(0);

    expect(windowApi.setOverlayIcon).toHaveBeenCalledWith(undefined);
    expect(windowApi.setBadgeCount).not.toHaveBeenCalled();
  });

  it("shows nothing at all on Android", () => {
    // The platform has no badge surface here; a notification must not be
    // invented to fill the gap (the refresh-notification setting governs
    // that channel on its own).
    usePlatform(ANDROID_UA);
    installCanvas();

    setUnreadBadge(9);

    expect(windowApi.setBadgeCount).not.toHaveBeenCalled();
    expect(windowApi.setOverlayIcon).not.toHaveBeenCalled();
  });

  it("swallows a rejected badge call", async () => {
    usePlatform(LINUX_UA);
    windowApi.setBadgeCount.mockRejectedValue(new Error("permission denied"));

    expect(() => setUnreadBadge(5)).not.toThrow();
    await new Promise((resolve) => setTimeout(resolve, 0));
  });

  it("stays quiet where there is no Tauri bridge at all", () => {
    usePlatform(DESKTOP_UA);
    // A plain web build: fetching the window throws before any call.
    bridge.getWindow = () => {
      throw new Error("no bridge");
    };

    expect(() => setUnreadBadge(3)).not.toThrow();
    expect(windowApi.setBadgeCount).not.toHaveBeenCalled();
    expect(windowApi.setOverlayIcon).not.toHaveBeenCalled();
  });
});
