import { mount } from "@vue/test-utils";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { flush } from "./fakeBackend";
import type { TranslationSettings } from "../api";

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

type Wrapper = ReturnType<typeof mountDialog>;

/** The dialog loads every section on mount, so every test answers the
 *  queries the other sections make; `stored` is what the library holds for
 *  translation, or null when nothing was ever saved. */
function backend(stored: TranslationSettings | null) {
  harness.invoke.mockImplementation(async (cmd: string) => {
    if (cmd === "load_translation_settings") return stored;
    if (cmd === "sync_state") {
      return { configured: false, pending: false, last: null };
    }
    if (cmd === "load_retention") return "days365";
    return null;
  });
}

function mountDialog() {
  return mount(SettingsDialog, {
    props: { busy: false, lastCheck: null },
    global: { stubs: { teleport: true } },
  });
}

function translationSection(wrapper: Wrapper) {
  const found = wrapper.findAll(".section").find(
    (s) => s.find(".section-title").text() === "Translation",
  );
  if (!found) throw new Error("the dialog has no Translation section");
  return found;
}

function enableInput(wrapper: Wrapper) {
  const input = translationSection(wrapper).find('input[type="checkbox"]');
  if (!input) throw new Error("the translation section has no switch");
  return input;
}

function fieldInputs(wrapper: Wrapper) {
  const section = translationSection(wrapper);
  return {
    baseUrl: section.get('input[type="url"]'),
    apiKey: section.get('input[type="password"]'),
    model: section.get('input[type="text"]'),
  };
}

async function fillAndSave(
  wrapper: Wrapper,
  values: { baseUrl: string; apiKey: string; model: string },
) {
  await enableInput(wrapper).setValue(true);
  const fields = fieldInputs(wrapper);
  await fields.baseUrl.setValue(values.baseUrl);
  await fields.apiKey.setValue(values.apiKey);
  await fields.model.setValue(values.model);
  await translationSection(wrapper).find("form").trigger("submit");
  await flush();
}

beforeEach(() => {
  vi.clearAllMocks();
});

afterEach(() => {
  vi.restoreAllMocks();
});

describe("translation section", () => {
  it("shows the feature off with empty provider fields on a fresh library", async () => {
    backend(null);

    const wrapper = mountDialog();
    await flush();

    expect((enableInput(wrapper).element as HTMLInputElement).checked).toBe(
      false,
    );
    const fields = fieldInputs(wrapper);
    expect((fields.baseUrl.element as HTMLInputElement).value).toBe("");
    expect((fields.apiKey.element as HTMLInputElement).value).toBe("");
    expect((fields.model.element as HTMLInputElement).value).toBe("");
    expect(
      harness.invoke.mock.calls.some(
        (call) => call[0] === "load_translation_settings",
      ),
    ).toBe(true);
  });

  it("stacks its fields instead of squeezing them onto one line", async () => {
    backend(null);

    const wrapper = mountDialog();
    await flush();

    // `.row` is one line of controls: four fields in it share a row none of
    // them fits, which is how the tab's inputs ended up as slivers. What
    // stacks them is this class, and jsdom lays nothing out — the geometry
    // itself was measured in a real browser, where each field gets its own
    // line at the dialog's full width.
    const form = translationSection(wrapper).get("form");
    expect(form.classes()).toContain("fields");
    expect(form.classes()).not.toContain("row");
  });

  it("saves a provider configuration and keeps the values on screen", async () => {
    backend(null);

    const wrapper = mountDialog();
    await flush();
    await fillAndSave(wrapper, {
      baseUrl: "https://openrouter.ai/api/v1",
      apiKey: "sk-or-test",
      model: "deepseek/deepseek-chat-v3",
    });

    expect(harness.invoke).toHaveBeenCalledWith("save_translation_settings", {
      settings: {
        enabled: true,
        base_url: "https://openrouter.ai/api/v1",
        api_key: "sk-or-test",
        model: "deepseek/deepseek-chat-v3",
      },
    });
    expect(wrapper.get(".dialog-notice").text()).toContain(
      "Translation configuration saved",
    );
    // The values stay on screen rather than clearing after a save.
    const fields = fieldInputs(wrapper);
    expect((fields.baseUrl.element as HTMLInputElement).value).toBe(
      "https://openrouter.ai/api/v1",
    );
    expect((fields.model.element as HTMLInputElement).value).toBe(
      "deepseek/deepseek-chat-v3",
    );
  });

  it("shows a stored configuration after a restart", async () => {
    backend({
      enabled: true,
      base_url: "https://openrouter.ai/api/v1",
      api_key: "sk-or-stored",
      model: "qwen/qwen3-4b",
    });

    const wrapper = mountDialog();
    await flush();

    expect((enableInput(wrapper).element as HTMLInputElement).checked).toBe(
      true,
    );
    const fields = fieldInputs(wrapper);
    expect((fields.apiKey.element as HTMLInputElement).value).toBe(
      "sk-or-stored",
    );
    expect((fields.model.element as HTMLInputElement).value).toBe(
      "qwen/qwen3-4b",
    );
  });

  it("reports an incomplete configuration inside the section", async () => {
    backend(null);
    harness.invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "load_translation_settings") return null;
      if (cmd === "save_translation_settings") {
        throw new Error(
          "Translation needs a model before it can be enabled.",
        );
      }
      if (cmd === "sync_state") {
        return { configured: false, pending: false, last: null };
      }
      if (cmd === "load_retention") return "days365";
      return null;
    });

    const wrapper = mountDialog();
    await flush();
    await fillAndSave(wrapper, {
      baseUrl: "https://openrouter.ai/api/v1",
      apiKey: "sk-or-test",
      model: "",
    });

    const error = translationSection(wrapper).find(".dialog-error");
    expect(error.exists()).toBe(true);
    expect(error.text()).toContain("model");
    // The refused save clears no notice above the tab bar: it is an error
    // owned by this section, shown where the reader can fix it.
    expect(wrapper.find(".dialog-notice").exists()).toBe(false);
  });
});
