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

type Wrapper = ReturnType<typeof mountDialog>;

/** The dialog loads every section on mount, so every test answers the sync
 *  state query; anything else answers null. */
function backend() {
  harness.invoke.mockImplementation(async (cmd: string) => {
    if (cmd === "sync_state") {
      return { configured: false, pending: false, last: null };
    }
    return null;
  });
}

function mountDialog() {
  return mount(SettingsDialog, {
    props: { busy: false, lastCheck: null },
    global: { stubs: { teleport: true } },
  });
}

function tabButton(wrapper: Wrapper, label: string) {
  const button = wrapper
    .findAll(".tab")
    .find((b) => b.text() === label);
  if (!button) throw new Error(`the dialog has no "${label}" tab`);
  return button;
}

function section(wrapper: Wrapper, title: string) {
  const found = wrapper.findAll(".section").find(
    (s) => s.find(".section-title").text() === title,
  );
  if (!found) throw new Error(`the dialog has no "${title}" section`);
  return found;
}

/** v-show hides a panel with an inline `display: none`, which is what the
 *  assertions read: this jsdom's getComputedStyle answers "" for display, so
 *  the test-utils isVisible() cannot see it (the suite hides other things
 *  with v-if, which it does detect). */
function shown(wrapper: Wrapper, title: string) {
  return (section(wrapper, title).element as HTMLElement).style.display !==
    "none";
}

/** tab label -> the section titles it owns (design D1). */
const TAB_SECTIONS: [string, string[]][] = [
  ["Feeds", ["Add feed", "New folder"]],
  ["Sync", ["Sync", "WebDAV sync"]],
  ["Behavior", ["Refresh", "Refresh notification", "Retention"]],
  ["Sources", ["X timeline", "SakuraFrp"]],
  ["Translation", ["Translation"]],
];

const ALL_SECTION_TITLES = TAB_SECTIONS.flatMap(([, titles]) => titles);

beforeEach(() => {
  vi.clearAllMocks();
  backend();
});

afterEach(() => {
  vi.restoreAllMocks();
});

describe("settings tabs", () => {
  it("opens on the Feeds tab with every section still in the DOM", async () => {
    const wrapper = mountDialog();
    await flush();

    // v-show, not v-if: the panels are hidden, never unmounted.
    expect(wrapper.findAll(".section")).toHaveLength(
      ALL_SECTION_TITLES.length,
    );
    expect(tabButton(wrapper, "Feeds").attributes("aria-pressed")).toBe(
      "true",
    );
    for (const [label] of TAB_SECTIONS) {
      const active = label === "Feeds";
      expect(
        tabButton(wrapper, label).attributes("aria-pressed"),
        label,
      ).toBe(String(active));
    }
    for (const title of ALL_SECTION_TITLES) {
      const visible = title === "Add feed" || title === "New folder";
      expect(shown(wrapper, title), title).toBe(visible);
    }
  });

  it("shows only the selected tab's sections when switching", async () => {
    const wrapper = mountDialog();
    await flush();

    for (const [label, owned] of TAB_SECTIONS) {
      await tabButton(wrapper, label).trigger("click");
      await flush();
      for (const title of ALL_SECTION_TITLES) {
        expect(shown(wrapper, title), `${label} / ${title}`)
          .toBe(owned.includes(title));
      }
    }
  });

  it("keeps entered values across a tab round-trip and changes no data", async () => {
    const wrapper = mountDialog();
    await flush();

    const url = wrapper.get('input[type="url"]');
    await url.setValue("https://example.com/feed.xml");

    await tabButton(wrapper, "Behavior").trigger("click");
    await tabButton(wrapper, "Feeds").trigger("click");
    await flush();

    expect((url.element as HTMLInputElement).value).toBe(
      "https://example.com/feed.xml",
    );
    expect(wrapper.emitted("changed")).toBeUndefined();
    expect(wrapper.emitted("close")).toBeUndefined();
  });

  it("keeps the dialog-level notice visible from another tab", async () => {
    harness.invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "sync_state") {
        return { configured: false, pending: false, last: null };
      }
      if (cmd === "add_feed") {
        return {
          id: 1,
          url: "https://example.com/feed.xml",
          title: "Example",
          site_url: null,
          last_fetched_at: null,
          last_error: null,
          folder_id: null,
          min_interval_minutes: 60,
          icon_url: null,
          is_paused: false,
          max_entries_per_fetch: null,
          unread_count: 0,
        };
      }
      return null;
    });
    const wrapper = mountDialog();
    await flush();

    await wrapper.get('input[type="url"]').setValue("https://example.com/feed.xml");
    await wrapper.get("form.row").trigger("submit");
    await flush();

    const notice = wrapper.get(".dialog-notice");
    expect(notice.text()).toContain('Added "Example"');

    await tabButton(wrapper, "Sync").trigger("click");
    await flush();
    // The notice lives above the tab bar, so it stays on show. It is a v-if,
    // so finding it at all means it is rendered.
    const stillThere = wrapper.get(".dialog-notice");
    expect(stillThere.text()).toContain('Added "Example"');
  });

  it("closes on Escape and overlay click from a non-default tab", async () => {
    const wrapper = mountDialog();
    await flush();

    await tabButton(wrapper, "Sources").trigger("click");
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }));
    await flush();
    expect(wrapper.emitted("close")).toHaveLength(1);

    // A click is a press and a release on the overlay, both of them.
    const overlay = wrapper.get(".dialog-overlay");
    await overlay.trigger("mousedown");
    await overlay.trigger("mouseup");
    await flush();
    expect(wrapper.emitted("close")).toHaveLength(2);
  });

  it("stays open when a drag-selection is released on the overlay", async () => {
    const wrapper = mountDialog();
    await flush();

    // Press inside a field, release outside the dialog: the click the browser
    // then reports targets the overlay, the common ancestor of both ends.
    await wrapper.get("input").trigger("mousedown");
    const overlay = wrapper.get(".dialog-overlay");
    await overlay.trigger("mouseup");
    await overlay.trigger("click");
    await flush();

    expect(wrapper.emitted("close")).toBeUndefined();
  });
});
