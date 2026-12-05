import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import {
  notifyRefreshComplete,
  refreshNotification,
  requestNotificationPermission,
} from "../lib/notify";

/** The emulator's user agent: a Chrome-based Android WebView. */
const ANDROID_UA =
  "Mozilla/5.0 (Linux; Android 16; Medium_Phone_API_37.0) AppleWebKit/537.36 " +
  "(KHTML, like Gecko) Chrome/145.0.0.0 Mobile Safari/537.36";

/** A desktop webview: no runtime permission to ask for. */
const DESKTOP_UA =
  "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 " +
  "(KHTML, like Gecko) Chrome/145.0.0.0 Safari/537.36";

/** What `window.Notification` constructors recorded. */
interface Sent {
  title: string;
  options: Record<string, unknown>;
}

/**
 * Install the `window.Notification` the plugin's injected init script would
 * provide: a constructor that records what was posted, a `permission` state,
 * and a `requestPermission` that goes through the real IPC command — the same
 * shape the running application has.
 */
function installNotification(permission: "default" | "granted" | "denied"): Sent[] {
  const sent: Sent[] = [];
  const ctor = function (title: string, options?: Record<string, unknown>) {
    sent.push({ title, options: options ?? {} });
  } as unknown as { new (title: string, options?: Record<string, unknown>): unknown };
  (ctor as unknown as Record<string, unknown>).permission = permission;
  (ctor as unknown as Record<string, unknown>).requestPermission = () =>
    (window as unknown as { __TAURI_INTERNALS__: { invoke: (cmd: string) => unknown } })
      .__TAURI_INTERNALS__.invoke("plugin:notification|request_permission");
  vi.stubGlobal("Notification", ctor);
  return sent;
}

/** Every IPC command the test saw, by name. */
let commands: string[] = [];

beforeEach(() => {
  commands = [];
  mockIPC((cmd) => {
    commands.push(cmd);
    switch (cmd) {
      case "plugin:notification|is_permission_granted":
        return true;
      case "plugin:notification|request_permission":
        return "granted";
      default:
        return null;
    }
  });
});

afterEach(() => {
  clearMocks();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe("the refresh completion notification", () => {
  it("says how many entries the run added", () => {
    expect(refreshNotification(12)).toEqual({
      title: "Refresh complete",
      body: "12 new entries",
    });
  });

  it("counts a single entry as one", () => {
    expect(refreshNotification(1).body).toBe("1 new entry");
  });

  it("posts when the platform granted permission", async () => {
    const sent = installNotification("default");

    await notifyRefreshComplete(12);

    expect(sent).toHaveLength(1);
    expect(sent[0].title).toBe("Refresh complete");
    expect(sent[0].options).toMatchObject({ body: "12 new entries" });
  });

  it("stays silent when permission is refused", async () => {
    const sent = installNotification("default");
    mockIPC((cmd) => {
      commands.push(cmd);
      if (cmd === "plugin:notification|is_permission_granted") return false;
      return null;
    });

    await expect(notifyRefreshComplete(12)).resolves.toBeUndefined();

    expect(sent).toHaveLength(0);
  });

  it("stays silent when the platform has no notification layer", async () => {
    // jsdom has no `Notification`, which is the unavailable case: the plugin
    // reads its permission state and fails before anything is posted.
    vi.stubGlobal("Notification", undefined);

    await expect(notifyRefreshComplete(12)).resolves.toBeUndefined();
  });

  it("posts nothing when the bridge itself fails", async () => {
    installNotification("default");
    mockIPC(() => {
      throw new Error("bridge gone");
    });

    await expect(notifyRefreshComplete(12)).resolves.toBeUndefined();
  });
});

describe("the startup permission request", () => {
  it("asks on Android when permission is not yet granted", async () => {
    installNotification("default");
    mockIPC((cmd) => {
      commands.push(cmd);
      if (cmd === "plugin:notification|is_permission_granted") return null;
      if (cmd === "plugin:notification|request_permission") return "granted";
      return null;
    });
    vi.stubGlobal("navigator", { userAgent: ANDROID_UA });

    await requestNotificationPermission();

    expect(commands).toContain("plugin:notification|request_permission");
  });

  it("does not ask again when permission is already granted", async () => {
    installNotification("granted");
    vi.stubGlobal("navigator", { userAgent: ANDROID_UA });

    await requestNotificationPermission();

    expect(commands).not.toContain("plugin:notification|request_permission");
  });

  it("never asks on desktop", async () => {
    installNotification("default");
    vi.stubGlobal("navigator", { userAgent: DESKTOP_UA });

    await requestNotificationPermission();

    expect(commands).not.toContain("plugin:notification|request_permission");
    expect(commands).not.toContain("plugin:notification|is_permission_granted");
  });

  it("stays silent when the request fails", async () => {
    installNotification("default");
    mockIPC(() => {
      throw new Error("bridge gone");
    });
    vi.stubGlobal("navigator", { userAgent: ANDROID_UA });

    await expect(requestNotificationPermission()).resolves.toBeUndefined();
  });
});
