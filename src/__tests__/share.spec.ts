import { describe, expect, it, vi, beforeEach, afterEach } from "vitest";

const harness = vi.hoisted(() => ({
  invoke: vi.fn(async (_cmd: string, _args?: Record<string, unknown>) => null),
}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args?: Record<string, unknown>) => harness.invoke(cmd, args),
}));

import { share, sharePayload, shareSupported, type ShareSource } from "../lib/share";

/** The emulator's user agent: a Chrome-based Android WebView. */
const ANDROID_UA =
  "Mozilla/5.0 (Linux; Android 16; Medium_Phone_API_37.0) AppleWebKit/537.36 " +
  "(KHTML, like Gecko) Chrome/145.0.0.0 Mobile Safari/537.36";

/** A desktop webview: the platform with no sharing interface to reach. */
const DESKTOP_UA =
  "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 " +
  "(KHTML, like Gecko) Chrome/145.0.0.0 Safari/537.36";

function source(overrides: Partial<ShareSource> = {}): ShareSource {
  return {
    title: "A title",
    link: "https://example.test/1",
    text: "First paragraph.\n\nSecond paragraph.",
    ...overrides,
  };
}

beforeEach(() => {
  harness.invoke.mockClear();
});

afterEach(() => {
  vi.unstubAllGlobals();
});

describe("share payloads", () => {
  it("shares a link as the URL alone", () => {
    expect(sharePayload("link", source())).toEqual({
      subject: "A title",
      text: "https://example.test/1",
    });
  });

  it("offers no link share for an entry that has no link", () => {
    expect(sharePayload("link", source({ link: null }))).toBeNull();
  });

  it("puts the title first and the URL last in an article share", () => {
    const payload = sharePayload("article", source());

    expect(payload).not.toBeNull();
    const lines = payload!.text.split("\n\n");
    expect(lines[0]).toBe("A title");
    expect(lines[lines.length - 1]).toBe("https://example.test/1");
  });

  it("keeps the article's paragraphs apart", () => {
    const payload = sharePayload("article", source());

    // The payload is a transport for the pane's text, not a formatter for it:
    // it neither collapses the breaks nor adds any of its own inside the body.
    expect(payload!.text).toContain("First paragraph.\n\nSecond paragraph.");
  });

  it("still shares an entry without a link", () => {
    const payload = sharePayload("article", source({ link: null }));

    expect(payload).toEqual({
      subject: "A title",
      text: "A title\n\nFirst paragraph.\n\nSecond paragraph.",
    });
  });

  it("falls back to the title and URL when the article renders no text", () => {
    const payload = sharePayload("article", source({ text: "   " }));

    expect(payload).toEqual({
      subject: "A title",
      text: "A title\n\nhttps://example.test/1",
    });
  });

  it("does not present an empty message for a bare entry", () => {
    // Neither text nor link: the title is all there is, which is still a share.
    const payload = sharePayload("article", source({ text: "", link: null }));

    expect(payload).toEqual({ subject: "A title", text: "A title" });
  });
});

describe("share availability", () => {
  it("is available on Android", () => {
    vi.stubGlobal("navigator", { userAgent: ANDROID_UA });
    expect(shareSupported()).toBe(true);
  });

  it("is not available on a desktop webview", () => {
    vi.stubGlobal("navigator", { userAgent: DESKTOP_UA });
    expect(shareSupported()).toBe(false);
  });
});

describe("the platform call", () => {
  it("hands the payload to the plugin command", async () => {
    await share({ subject: "A title", text: "https://example.test/1" });

    expect(harness.invoke).toHaveBeenCalledWith("plugin:share|share_text", {
      subject: "A title",
      text: "https://example.test/1",
    });
  });
});
