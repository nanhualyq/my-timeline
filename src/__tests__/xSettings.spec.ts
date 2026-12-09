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
 *  its sections on mount. `stored` is what the library holds for X. */
function xBackend(stored: string | null) {
  backendWith({
    load_retention: () => "days365",
    load_x_cookie: () => stored,
    sync_state: () => ({ configured: false, pending: false, last: null }),
  });
}

function mountDialog() {
  return mount(SettingsDialog, {
    props: { busy: false, lastCheck: null },
    global: { stubs: { teleport: true } },
  });
}

function xSection(wrapper: ReturnType<typeof mountDialog>) {
  const section = wrapper
    .findAll(".section")
    .find((s) => s.text().includes("X timeline"));
  if (!section) throw new Error("the dialog has no X timeline section");
  return section;
}

function cookieInput(wrapper: ReturnType<typeof mountDialog>) {
  const input = xSection(wrapper).find('input[type="password"]');
  if (!input) throw new Error("the X section has no cookie field");
  return input;
}

async function submitCookie(wrapper: ReturnType<typeof mountDialog>, value: string) {
  await cookieInput(wrapper).setValue(value);
  await xSection(wrapper).find("form").trigger("submit");
  await flush();
}

beforeEach(() => {
  vi.clearAllMocks();
});

afterEach(() => {
  vi.restoreAllMocks();
});

describe("X timeline section", () => {
  it("reports that none is stored and says where the source reads it from", async () => {
    xBackend(null);

    const wrapper = mountDialog();
    await flush();

    const text = xSection(wrapper).text();
    expect(text).toContain("No cookie is stored yet.");
    expect(text).toContain(
      "timeline://x.com/home collects with the cookie stored here",
    );
    expect((cookieInput(wrapper).element as HTMLInputElement).value).toBe("");
  });

  it("stores a pasted cookie and reports it", async () => {
    xBackend(null);

    const wrapper = mountDialog();
    await flush();
    await submitCookie(wrapper, "  auth_token=abc; ct0=xyz  ");

    expect(harness.invoke).toHaveBeenCalledWith("save_x_cookie", {
      cookie: "auth_token=abc; ct0=xyz",
    });
    expect(xSection(wrapper).text()).toContain("A cookie is stored.");
  });

  it("still shows the stored cookie after a restart", async () => {
    xBackend("auth_token=abc; ct0=xyz");

    const wrapper = mountDialog();
    await flush();

    expect((cookieInput(wrapper).element as HTMLInputElement).value).toBe(
      "auth_token=abc; ct0=xyz",
    );
    expect(xSection(wrapper).text()).toContain("A cookie is stored.");
    expect(
      harness.invoke.mock.calls.some((call) => call[0] === "load_x_cookie"),
    ).toBe(true);
  });

  it("reports none stored after the field is cleared", async () => {
    xBackend("auth_token=abc; ct0=xyz");

    const wrapper = mountDialog();
    await flush();
    await submitCookie(wrapper, "   ");

    expect(harness.invoke).toHaveBeenCalledWith("save_x_cookie", { cookie: "" });
    expect(xSection(wrapper).text()).toContain("No cookie is stored yet.");
  });

  it("keeps reporting the stored cookie when the save is refused", async () => {
    harness.invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "load_x_cookie") return "auth_token=abc; ct0=xyz";
      if (cmd === "load_retention") return "days365";
      if (cmd === "save_x_cookie") throw new Error("database is locked");
      if (cmd === "sync_state") {
        return { configured: false, pending: false, last: null };
      }
      return null;
    });

    const wrapper = mountDialog();
    await flush();
    await submitCookie(wrapper, "auth_token=other");

    expect(xSection(wrapper).text()).toContain("database is locked");
    // The reader's edit stays in the field so it can be saved again.
    expect((cookieInput(wrapper).element as HTMLInputElement).value).toBe(
      "auth_token=other",
    );
  });
});
