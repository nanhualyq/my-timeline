import { mount } from "@vue/test-utils";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { flush } from "./fakeBackend";
import type { Feed, RefreshLogEntry } from "../api";

/** Only the IPC bridge is mocked; the dialog's own logic is the subject. */
const harness = vi.hoisted(() => ({ invoke: vi.fn() }));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args?: Record<string, unknown>) =>
    harness.invoke(cmd, args),
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  confirm: async () => true,
  message: async () => undefined,
}));

import RefreshLogDialog from "../components/RefreshLogDialog.vue";
import Sidebar from "../components/Sidebar.vue";
import { REFRESH_LOG_PAGE_SIZE } from "../api";
import { resetKeyboardBlocks } from "../lib/keyboard-blocks";

function entry(overrides: Partial<RefreshLogEntry> = {}): RefreshLogEntry {
  return {
    id: 1,
    feed_id: 1,
    feed_title: "Feed 1",
    attempted_at: new Date(Date.now() - 60_000).toISOString(),
    ok: true,
    new_entries: 3,
    http_status: null,
    error: null,
    ...overrides,
  };
}

function mountDialog() {
  return mount(RefreshLogDialog, {
    global: { stubs: { teleport: true } },
  });
}

beforeEach(() => {
  resetKeyboardBlocks();
  harness.invoke.mockReset();
  harness.invoke.mockResolvedValue([]);
});

afterEach(() => {
  vi.restoreAllMocks();
});

describe("the refresh log dialog", () => {
  it("lists attempts newest first, with the feed, the time and the outcome", async () => {
    const newest = entry({
      id: 2,
      feed_title: "Good",
      new_entries: 7,
      attempted_at: new Date(Date.now() - 2 * 3_600_000).toISOString(),
    });
    const older = entry({
      id: 1,
      feed_title: "Broken",
      ok: false,
      new_entries: 0,
      http_status: 429,
      error: "slow down",
      attempted_at: new Date(Date.now() - 5 * 3_600_000).toISOString(),
    });
    harness.invoke.mockResolvedValue([newest, older]);

    const wrapper = mountDialog();
    await flush();

    const rows = wrapper.findAll(".log-row");
    expect(rows).toHaveLength(2);
    expect(rows[0].text()).toContain("Good");
    expect(rows[0].text()).toContain("+7 added");
    expect(rows[0].get(".log-time").text()).toBe("2h");
    expect(
      rows[0].get(".log-time").attributes("title"),
      "the exact timestamp is available on the age",
    ).toBeTruthy();
    expect(rows[1].text()).toContain("Broken");
    expect(rows[1].text()).toContain("failed");
    expect(rows[1].text()).toContain("HTTP 429");
    expect(rows[1].text()).toContain("slow down");
  });

  it("states that nothing has been recorded yet on an empty log", async () => {
    const wrapper = mountDialog();
    await flush();

    expect(wrapper.findAll(".log-row")).toHaveLength(0);
    expect(wrapper.get(".log-empty").text()).toContain("Nothing recorded yet");
  });

  it("narrows to failures and restores the full list when turned off", async () => {
    const ok = entry({ id: 2, ok: true, attempted_at: new Date().toISOString() });
    const failed = entry({
      id: 1,
      ok: false,
      new_entries: 0,
      http_status: 500,
      error: "boom",
      attempted_at: new Date(Date.now() - 3_600_000).toISOString(),
    });
    harness.invoke.mockImplementation(async (_cmd: string, args: Record<string, unknown>) =>
      args.failuresOnly ? [failed] : [ok, failed],
    );

    const wrapper = mountDialog();
    await flush();
    expect(wrapper.findAll(".log-row")).toHaveLength(2);

    await wrapper.get(".failures-switch").setValue(true);
    await flush();
    expect(harness.invoke).toHaveBeenLastCalledWith(
      "list_refresh_log",
      expect.objectContaining({ failuresOnly: true, beforeId: null }),
    );
    const rows = wrapper.findAll(".log-row");
    expect(rows).toHaveLength(1);
    expect(rows[0].text()).toContain("boom");

    await wrapper.get(".failures-switch").setValue(false);
    await flush();
    expect(wrapper.findAll(".log-row")).toHaveLength(2);
  });

  it("starts with the failures-only switch off on every open", async () => {
    const first = mountDialog();
    await flush();
    await first.get(".failures-switch").setValue(true);
    await flush();
    first.unmount();

    const second = mountDialog();
    await flush();
    expect(
      (second.get(".failures-switch").element as HTMLInputElement).checked,
    ).toBe(false);
    expect(harness.invoke).toHaveBeenLastCalledWith(
      "list_refresh_log",
      expect.objectContaining({ failuresOnly: false }),
    );
  });

  it("loads further attempts on demand from the last row held", async () => {
    const page = Array.from({ length: REFRESH_LOG_PAGE_SIZE }, (_, i) =>
      entry({
        id: 100 - i,
        feed_title: `Feed ${100 - i}`,
        attempted_at: new Date(Date.now() - (i + 1) * 60_000).toISOString(),
      }),
    );
    const older = [entry({ id: 50, feed_title: "Older 50" }), entry({ id: 49, feed_title: "Older 49" })];
    harness.invoke
      .mockResolvedValueOnce(page)
      .mockResolvedValueOnce(older);

    const wrapper = mountDialog();
    await flush();
    expect(wrapper.findAll(".log-row")).toHaveLength(REFRESH_LOG_PAGE_SIZE);
    expect(wrapper.findAll(".log-row")[0].text()).toContain("Feed 100");

    await wrapper.get(".more-btn").trigger("click");
    await flush();

    expect(harness.invoke).toHaveBeenLastCalledWith(
      "list_refresh_log",
      expect.objectContaining({ beforeId: 100 - (REFRESH_LOG_PAGE_SIZE - 1) }),
    );
    const rows = wrapper.findAll(".log-row");
    expect(rows).toHaveLength(REFRESH_LOG_PAGE_SIZE + 2);
    expect(rows[0].text(), "already-shown rows keep their place").toContain("Feed 100");
    expect(rows[rows.length - 1].text()).toContain("Older 49");
  });

  it("offers no load-more control once the log is exhausted", async () => {
    harness.invoke.mockResolvedValue([entry()]);
    const wrapper = mountDialog();
    await flush();
    expect(wrapper.find(".more-btn").exists()).toBe(false);
  });

  it("closes on Escape", async () => {
    const wrapper = mountDialog();
    await flush();
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }));
    expect(wrapper.emitted("close")).toHaveLength(1);
  });

  it("closes on a click that both starts and ends on the overlay", async () => {
    const wrapper = mountDialog();
    await flush();
    const overlay = wrapper.get(".dialog-overlay");
    await overlay.trigger("mousedown");
    await overlay.trigger("mouseup");
    expect(wrapper.emitted("close")).toHaveLength(1);
  });
});

describe("the sidebar refresh-log entry", () => {
  function feed(): Feed {
    return {
      id: 1,
      url: "https://f1.example/feed",
      title: "Feed 1",
      site_url: null,
      last_fetched_at: null,
      folder_id: null,
      min_interval_minutes: 60,
      icon_url: null,
      is_paused: false,
      max_entries_per_fetch: null,
      unread_count: 0,
    };
  }

  function mountSidebar() {
    return mount(Sidebar, {
      props: {
        feeds: [feed()],
        folders: [],
        selection: { kind: "all" },
        allBadgeCount: 0,
        starredCount: 0,
        unreadCount: 0,
      },
      global: { stubs: { teleport: true } },
    });
  }

  it("offers a plain entry beside Settings that opens the log", async () => {
    const wrapper = mountSidebar();
    const button = wrapper
      .findAll("button")
      .find((b) => b.text().includes("Refresh log"));
    expect(button, "the sidebar has a refresh-log entry").toBeTruthy();
    await button!.trigger("click");
    expect(wrapper.emitted("openRefreshLog")).toHaveLength(1);
  });

  it("carries no error mark on a feed row", async () => {
    const wrapper = mountSidebar();
    expect(wrapper.find(".error-dot").exists()).toBe(false);
  });
});
