import { afterEach, describe, expect, it, vi } from "vitest";
import { isAndroid } from "../lib/platform";

/** The user agent a Chrome-based Android WebView reports, trimmed to the part
 *  that matters: the platform token the predicate looks for. */
const ANDROID_UA =
  "Mozilla/5.0 (Linux; Android 16; Medium_Phone_API_37.0) AppleWebKit/537.36 " +
  "(KHTML, like Gecko) Chrome/141.0.0.0 Mobile Safari/537.36";

const DESKTOP_UA =
  "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 " +
  "(KHTML, like Gecko) Chrome/141.0.0.0 Safari/537.36 Edg/141.0.0.0";

afterEach(() => {
  vi.unstubAllGlobals();
  vi.unstubAllEnvs();
});

describe("isAndroid", () => {
  it("recognises an Android webview", () => {
    expect(isAndroid(ANDROID_UA)).toBe(true);
  });

  it("does not mistake a desktop webview for Android", () => {
    expect(isAndroid(DESKTOP_UA)).toBe(false);
  });

  it("reads the ambient user agent when none is given", () => {
    vi.stubGlobal("navigator", { userAgent: ANDROID_UA });
    expect(isAndroid()).toBe(true);
  });

  it("reports false for a non-Android ambient user agent", () => {
    vi.stubGlobal("navigator", { userAgent: DESKTOP_UA });
    expect(isAndroid()).toBe(false);
  });

  it("reports false where there is no navigator at all", () => {
    vi.stubGlobal("navigator", undefined);
    expect(isAndroid()).toBe(false);
  });

  it("reports false for an empty user agent", () => {
    expect(isAndroid("")).toBe(false);
  });
});
