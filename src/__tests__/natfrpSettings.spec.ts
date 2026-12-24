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

/** Every test needs the other sections' answers too — the dialog loads all of
 *  its sections on mount. `stored` is what the library holds for SakuraFrp. */
function natfrpBackend(stored: string | null) {
  backendWith({
    load_retention: () => "days365",
    load_natfrp_token: () => stored,
    sync_state: () => ({ configured: false, pending: false, last: null }),
  });
}

function mountDialog() {
  return mount(SettingsDialog, {
    props: { busy: false, lastCheck: null },
    global: { stubs: { teleport: true } },
  });
}

function sakuraSection(wrapper: ReturnType<typeof mountDialog>) {
  const section = wrapper
    .findAll(".section")
    .find((s) => s.text().includes("SakuraFrp"));
  if (!section) throw new Error("the dialog has no SakuraFrp section");
  return section;
}

function tokenInput(wrapper: ReturnType<typeof mountDialog>) {
  const input = sakuraSection(wrapper).find('input[type="password"]');
  if (!input) throw new Error("the SakuraFrp section has no access-key field");
  return input;
}

async function submitToken(wrapper: ReturnType<typeof mountDialog>, value: string) {
  await tokenInput(wrapper).setValue(value);
  await sakuraSection(wrapper).find("form").trigger("submit");
  await flush();
}

beforeEach(() => {
  vi.clearAllMocks();
});

afterEach(() => {
  vi.restoreAllMocks();
});

describe("SakuraFrp section", () => {
  it("reports that none is stored and says where the source reads it from", async () => {
    natfrpBackend(null);

    const wrapper = mountDialog();
    await flush();

    const text = sakuraSection(wrapper).text();
    expect(text).toContain("No access key is stored yet.");
    expect(text).toContain(
      "timeline://natfrp/status collects with the access key stored here",
    );
    expect((tokenInput(wrapper).element as HTMLInputElement).value).toBe("");
  });

  it("stores a pasted access key and reports it", async () => {
    natfrpBackend(null);

    const wrapper = mountDialog();
    await flush();
    await submitToken(wrapper, "  wdnmdtoken666666  ");

    expect(harness.invoke).toHaveBeenCalledWith("save_natfrp_token", {
      token: "wdnmdtoken666666",
    });
    expect(sakuraSection(wrapper).text()).toContain("An access key is stored.");
  });

  it("still shows the stored key after a restart", async () => {
    natfrpBackend("wdnmdtoken666666");

    const wrapper = mountDialog();
    await flush();

    expect((tokenInput(wrapper).element as HTMLInputElement).value).toBe(
      "wdnmdtoken666666",
    );
    expect(sakuraSection(wrapper).text()).toContain("An access key is stored.");
    expect(
      harness.invoke.mock.calls.some((call) => call[0] === "load_natfrp_token"),
    ).toBe(true);
  });

  it("reports none stored after the field is cleared", async () => {
    natfrpBackend("wdnmdtoken666666");

    const wrapper = mountDialog();
    await flush();
    await submitToken(wrapper, "   ");

    expect(harness.invoke).toHaveBeenCalledWith("save_natfrp_token", {
      token: "",
    });
    expect(sakuraSection(wrapper).text()).toContain("No access key is stored yet.");
  });

  it("keeps reporting the stored key when the save is refused", async () => {
    harness.invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "load_natfrp_token") return "wdnmdtoken666666";
      if (cmd === "load_retention") return "days365";
      if (cmd === "save_natfrp_token") throw new Error("database is locked");
      if (cmd === "sync_state") {
        return { configured: false, pending: false, last: null };
      }
      return null;
    });

    const wrapper = mountDialog();
    await flush();
    await submitToken(wrapper, "other-key");

    expect(sakuraSection(wrapper).text()).toContain("database is locked");
    // The reader's edit stays in the field so it can be saved again.
    expect((tokenInput(wrapper).element as HTMLInputElement).value).toBe(
      "other-key",
    );
  });
});
