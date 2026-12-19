import { mount } from "@vue/test-utils";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { flush } from "./fakeBackend";

/** Only the IPC bridge is mocked; the dialog's own logic is the subject. */
const harness = vi.hoisted(() => ({
  invoke: vi.fn(),
  requestPermission: vi.fn(),
  isGranted: vi.fn(),
  android: false,
}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args?: Record<string, unknown>) =>
    harness.invoke(cmd, args),
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  message: async () => undefined,
  confirm: async () => true,
  open: async () => null,
  save: async () => null,
}));

vi.mock("@tauri-apps/plugin-fs", () => ({
  readTextFile: async () => "",
  writeTextFile: async () => undefined,
}));

/** The permission ask is the dialog's own response to enabling the toggle. */
vi.mock("@tauri-apps/plugin-notification", () => ({
  isPermissionGranted: () => harness.isGranted(),
  requestPermission: () => harness.requestPermission(),
  sendNotification: () => undefined,
}));

vi.mock("../lib/platform", () => ({
  isAndroid: () => harness.android,
  isDesktop: () => !harness.android,
}));

import SettingsDialog from "../components/SettingsDialog.vue";

/** Answers the dialog's commands; anything unlisted answers null. */
function backendWith(handlers: Record<string, () => unknown>) {
  harness.invoke.mockImplementation(async (cmd: string) =>
    cmd in handlers ? handlers[cmd]() : null,
  );
}

/** Every test needs the other sections' answers too — the dialog loads all
 *  of its sections on mount. */
function notificationBackend(saved: boolean | null) {
  backendWith({
    load_refresh_notification: () => saved,
    load_retention: () => "days365",
    sync_state: () => ({ configured: false, pending: false, last: null }),
  });
}

function mountDialog() {
  return mount(SettingsDialog, {
    props: { busy: false, lastCheck: null },
    global: { stubs: { teleport: true } },
  });
}

function notificationSection(wrapper: ReturnType<typeof mountDialog>) {
  const section = wrapper
    .findAll(".section")
    .find((s) => s.text().includes("Refresh notification"));
  if (!section) throw new Error("the dialog has no notification section");
  return section;
}

function toggle(wrapper: ReturnType<typeof mountDialog>) {
  const input = notificationSection(wrapper).find("input[type=checkbox]");
  if (!input) throw new Error("the section has no toggle");
  return input;
}

beforeEach(() => {
  vi.clearAllMocks();
  harness.android = false;
  harness.isGranted.mockResolvedValue(false);
  harness.requestPermission.mockResolvedValue("granted");
});

afterEach(() => {
  vi.restoreAllMocks();
});

describe("refresh-notification section", () => {
  it("shows off before any choice is saved", async () => {
    notificationBackend(null);

    const wrapper = mountDialog();
    await flush();

    expect((toggle(wrapper).element as HTMLInputElement).checked).toBe(false);
  });

  it("shows the stored choice", async () => {
    notificationBackend(true);

    const wrapper = mountDialog();
    await flush();

    expect((toggle(wrapper).element as HTMLInputElement).checked).toBe(true);
  });

  it("asks for the notification permission when enabling on a platform that needs one", async () => {
    // Desktop has no runtime permission to ask for; Android does, and that
    // ask belongs here — with the dialog open — rather than at startup.
    harness.android = true;
    notificationBackend(false);

    const wrapper = mountDialog();
    await flush();
    (toggle(wrapper).element as HTMLInputElement).checked = true;
    await toggle(wrapper).trigger("change");
    await flush();

    expect(harness.invoke).toHaveBeenCalledWith("save_refresh_notification", {
      enabled: true,
    });
    expect(harness.requestPermission).toHaveBeenCalledTimes(1);
    expect((toggle(wrapper).element as HTMLInputElement).checked).toBe(true);
  });

  it("saves the toggle on without a permission ask on desktop", async () => {
    notificationBackend(false);

    const wrapper = mountDialog();
    await flush();
    (toggle(wrapper).element as HTMLInputElement).checked = true;
    await toggle(wrapper).trigger("change");
    await flush();

    expect(harness.invoke).toHaveBeenCalledWith("save_refresh_notification", {
      enabled: true,
    });
    expect(harness.requestPermission).not.toHaveBeenCalled();
    expect((toggle(wrapper).element as HTMLInputElement).checked).toBe(true);
  });

  it("saves the toggle off without asking for anything", async () => {
    notificationBackend(true);

    const wrapper = mountDialog();
    await flush();
    (toggle(wrapper).element as HTMLInputElement).checked = false;
    await toggle(wrapper).trigger("change");
    await flush();

    expect(harness.invoke).toHaveBeenCalledWith("save_refresh_notification", {
      enabled: false,
    });
    expect(harness.requestPermission).not.toHaveBeenCalled();
    expect((toggle(wrapper).element as HTMLInputElement).checked).toBe(false);
  });

  it("keeps showing the stored choice when the save is refused", async () => {
    harness.invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "load_refresh_notification") return false;
      if (cmd === "save_refresh_notification") {
        throw new Error("database is locked");
      }
      if (cmd === "load_retention") return "days365";
      if (cmd === "sync_state") {
        return { configured: false, pending: false, last: null };
      }
      return null;
    });

    const wrapper = mountDialog();
    await flush();
    (toggle(wrapper).element as HTMLInputElement).checked = true;
    await toggle(wrapper).trigger("change");
    await flush();

    expect((toggle(wrapper).element as HTMLInputElement).checked).toBe(false);
    expect(notificationSection(wrapper).text()).toContain("database is locked");
    expect(harness.requestPermission).not.toHaveBeenCalled();
  });
});
