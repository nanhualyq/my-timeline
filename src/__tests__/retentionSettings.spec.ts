import { mount } from "@vue/test-utils";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { flush } from "./fakeBackend";

/** Only the IPC bridge is mocked; the dialog's own logic is the subject. */
const harness = vi.hoisted(() => ({ invoke: vi.fn() }));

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

import SettingsDialog from "../components/SettingsDialog.vue";

type Handlers = Record<string, () => unknown>;

/** Answers the dialog's commands; anything unlisted answers null. */
function backendWith(handlers: Handlers) {
  harness.invoke.mockImplementation(async (cmd: string) =>
    cmd in handlers ? handlers[cmd]() : null,
  );
}

/** Every test needs the sync section's answers too — the dialog loads all of
 *  its sections on mount. */
function retentionBackend(saved: string | null) {
  backendWith({
    load_retention: () => saved,
    sync_state: () => ({ configured: false, pending: false, last: null }),
  });
}

function mountDialog() {
  return mount(SettingsDialog, {
    props: { busy: false, lastCheck: null },
    global: { stubs: { teleport: true } },
  });
}

function retentionInputs(wrapper: ReturnType<typeof mountDialog>) {
  return wrapper.findAll('input[name="retention"]');
}

function checkedChoice(wrapper: ReturnType<typeof mountDialog>) {
  const checked = retentionInputs(wrapper).find(
    (input) => (input.element as HTMLInputElement).checked,
  );
  if (!checked) throw new Error("no retention choice is checked");
  return checked.element as HTMLInputElement;
}

function retentionSection(wrapper: ReturnType<typeof mountDialog>) {
  const section = wrapper
    .findAll(".section")
    .find((s) => s.text().includes("Retention"));
  if (!section) throw new Error("the dialog has no retention section");
  return section;
}

beforeEach(() => {
  vi.clearAllMocks();
});

afterEach(() => {
  vi.restoreAllMocks();
});

describe("retention section", () => {
  it("shows one year before any choice is saved", async () => {
    retentionBackend(null);

    const wrapper = mountDialog();
    await flush();

    expect(retentionInputs(wrapper)).toHaveLength(3);
    expect(checkedChoice(wrapper).value).toBe("days365");
    expect(retentionSection(wrapper).text()).toContain(
      "Starred entries are never removed.",
    );
  });

  it("saves 90 days the moment it is chosen and reports it", async () => {
    retentionBackend("days365");

    const wrapper = mountDialog();
    await flush();
    const ninety = retentionInputs(wrapper).find(
      (input) => (input.element as HTMLInputElement).value === "days90",
    )!;
    (ninety.element as HTMLInputElement).checked = true;
    await ninety.trigger("change");
    await flush();

    expect(harness.invoke).toHaveBeenCalledWith("save_retention", {
      setting: "days90",
    });
    expect(checkedChoice(wrapper).value).toBe("days90");
  });

  it("saves Never the moment it is chosen", async () => {
    retentionBackend("days365");

    const wrapper = mountDialog();
    await flush();
    const never = retentionInputs(wrapper).find(
      (input) => (input.element as HTMLInputElement).value === "never",
    )!;
    (never.element as HTMLInputElement).checked = true;
    await never.trigger("change");
    await flush();

    expect(harness.invoke).toHaveBeenCalledWith("save_retention", {
      setting: "never",
    });
    expect(checkedChoice(wrapper).value).toBe("never");
  });

  it("keeps showing the stored choice when the save is refused", async () => {
    retentionBackend("days90");
    harness.invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "load_retention") return "days90";
      if (cmd === "save_retention") throw new Error("database is locked");
      if (cmd === "sync_state") {
        return { configured: false, pending: false, last: null };
      }
      return null;
    });

    const wrapper = mountDialog();
    await flush();
    const never = retentionInputs(wrapper).find(
      (input) => (input.element as HTMLInputElement).value === "never",
    )!;
    (never.element as HTMLInputElement).checked = true;
    await never.trigger("change");
    await flush();

    expect(checkedChoice(wrapper).value).toBe("days90");
    expect(retentionSection(wrapper).text()).toContain("database is locked");
  });
});
