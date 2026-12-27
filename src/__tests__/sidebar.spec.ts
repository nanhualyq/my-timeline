import { mount, type VueWrapper } from "@vue/test-utils";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import Sidebar from "../components/Sidebar.vue";
import type { Feed, Folder, Selection } from "../api";
import { FakeBackend, flush } from "./fakeBackend";
import {
  clickMenuItem,
  menuItemButtons,
  menuItemLabels,
  menuPanel,
} from "./menuPanel";

/** The IPC bridge the mocked `@tauri-apps/api/core` dispatches into. */
const harness = vi.hoisted(() => ({
  backend: {
    invoke: (_cmd: string, _args?: Record<string, unknown>): Promise<unknown> =>
      Promise.resolve(null),
  },
}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args?: Record<string, unknown>) =>
    harness.backend.invoke(cmd, args),
}));

const dialog = vi.hoisted(() => ({ confirm: vi.fn(async () => true) }));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  confirm: dialog.confirm,
  message: async () => undefined,
}));

let backend: FakeBackend;

/** Seeded so feed 1 holds four unread entries out of six. */
function feed(unread = 4, overrides: Partial<Feed> = {}): Feed {
  return {
    id: 1,
    url: "https://f1.example/feed",
    title: "Feed 1",
    site_url: null,
    last_fetched_at: null,
    last_error: null,
    folder_id: null,
    min_interval_minutes: 60,
    icon_url: null,
    is_paused: false,
    max_entries_per_fetch: null,
    unread_count: unread,
    ...overrides,
  };
}

const globalSelection: Selection = { kind: "all" };

/** The wrapper the current test mounted, so it can be torn down: a menu panel
 *  is drawn into the document body and would otherwise outlive its test. */
let mounted: VueWrapper | null = null;

function render(
  props: Partial<Record<string, unknown>> = {},
): VueWrapper {
  mounted = mount(Sidebar, {
    props: {
      feeds: [feed()],
      folders: [],
      selection: globalSelection,
      busy: false,
      allBadgeCount: 6,
      starredCount: 0,
      unreadCount: 4,
      ...props,
    },
  });
  return mounted;
}

type MenuTitle = "Feed actions" | "Folder actions" | "All entries actions";

/** The "All entries" row's badge text, or null when the row has no badge. */
function allBadge(wrapper: VueWrapper): string | null {
  const row = wrapper.findAll(".feed-item.global")[0];
  const badge = row.find(".unread-badge");
  return badge.exists() ? badge.text() : null;
}

/** Open a row's menu and return its item labels. */
async function menuItems(
  wrapper: VueWrapper,
  title: MenuTitle,
): Promise<string[]> {
  const trigger = wrapper
    .findAll(".row-menu-trigger")
    .find((b) => b.attributes("title") === title);
  if (!trigger) throw new Error(`no ${title} trigger`);
  await trigger.trigger("click");
  return menuItemLabels();
}

async function choose(
  wrapper: VueWrapper,
  title: MenuTitle,
  label: string,
): Promise<void> {
  const trigger = wrapper
    .findAll(".row-menu-trigger")
    .find((b) => b.attributes("title") === title);
  if (!trigger) throw new Error(`no ${title} trigger`);
  await trigger.trigger("click");
  clickMenuItem(label);
  await flush();
}

beforeEach(() => {
  backend = new FakeBackend({ entries: 6, feeds: 1 });
  harness.backend = backend;
});

afterEach(() => {
  mounted?.unmount();
  mounted = null;
  vi.restoreAllMocks();
});

describe("All entries badge", () => {
  it("shows the figure the app passes, not an unread count of its own", () => {
    // The app derives the figure from the active filter; the sidebar must not
    // second-guess it by preferring one of the numbers it also holds.
    const wrapper = render({ allBadgeCount: 12, unreadCount: 80 });
    expect(allBadge(wrapper)).toBe("12");
  });

  it("shows no badge when the filtered count is zero", () => {
    const wrapper = render({ allBadgeCount: 0, unreadCount: 0 });
    expect(allBadge(wrapper)).toBeNull();
  });
});

describe("removing a feed from its menu", () => {
  it("hands the removal to the app without asking its own question", async () => {
    const wrapper = render();

    await choose(wrapper, "Feed actions", "Remove");

    // The confirmation belongs to the removal, which the entry list can reach
    // too, so the sidebar does not ask one of its own.
    expect(wrapper.emitted("remove")).toEqual([[1]]);
    expect(dialog.confirm).not.toHaveBeenCalled();
  });
});

describe("the row's menu panel", () => {
  it("is drawn outside the list that owns it", async () => {
    // The feed list is a scroll port: a panel positioned inside a row is cut off
    // at whatever edge it reaches. A row far down a long list is the case that
    // makes that visible, so the panel is drawn out of the list entirely.
    const feeds = Array.from({ length: 12 }, (_, i) =>
      feed(4, { id: i + 1, title: `Feed ${i + 1}` }),
    );
    const wrapper = render({ feeds });

    await menuItems(wrapper, "Feed actions");

    const panel = menuPanel();
    expect(panel).not.toBeNull();
    expect(wrapper.get(".feed-list").element.contains(panel)).toBe(false);
    expect(panel?.parentElement).toBe(document.body);
  });
});

describe("whole-subscription batch read", () => {
  it("states the feed's unread count on its menu item", async () => {
    const wrapper = render();
    expect(await menuItems(wrapper, "Feed actions")).toContain(
      "Mark all as read (4)",
    );
  });

  it("omits the action when the feed has nothing unread", async () => {
    const wrapper = render({ feeds: [feed(0)] });
    const items = await menuItems(wrapper, "Feed actions");
    expect(items.some((i) => i.startsWith("Mark all as read"))).toBe(false);
  });

  it("states the folder's unread count on its menu item", async () => {
    const folder: Folder = {
      id: 9,
      name: "Tech",
      unread_count: 4,
      feeds: [feed(4, { folder_id: 9 })],
    };
    const wrapper = render({
      feeds: [feed(4, { folder_id: 9 })],
      folders: [folder],
    });
    expect(await menuItems(wrapper, "Folder actions")).toContain(
      "Mark all as read (4)",
    );
  });

  it("marks the whole feed read, including entries never listed", async () => {
    const wrapper = render();
    await choose(wrapper, "Feed actions", "Mark all as read (4)");

    expect(backend.calls[backend.calls.length - 1]).toEqual({
      cmd: "mark_scope_read",
      args: { scope: { kind: "feed", id: 1 } },
    });
    expect(backend.unreadFor(1)).toBe(0);
    expect(wrapper.emitted("changed")).toHaveLength(1);
  });

  it("marks a folder's feeds from the folder row", async () => {
    backend.feeds[0].folder_id = 9;
    const wrapper = render({
      feeds: [feed(4, { folder_id: 9 })],
      folders: [
        { id: 9, name: "Tech", unread_count: 4, feeds: [feed(4, { folder_id: 9 })] },
      ],
    });
    await choose(wrapper, "Folder actions", "Mark all as read (4)");

    expect(backend.calls[backend.calls.length - 1]?.args).toEqual({
      scope: { kind: "folder", id: 9 },
    });
    expect(backend.unreadFor(1)).toBe(0);
  });

  it("surfaces a failed batch mark in the sidebar instead of reloading", async () => {
    harness.backend = {
      invoke: async (cmd: string) => {
        if (cmd === "mark_scope_read") throw new Error("database is locked");
        return null;
      },
    };
    const wrapper = render();
    await choose(wrapper, "Feed actions", "Mark all as read (4)");

    expect(wrapper.find(".error").text()).toContain("database is locked");
    expect(wrapper.emitted("changed")).toBeUndefined();
  });
});

describe("library-wide batch read", () => {
  it("states the library's unread count on the All entries row", async () => {
    const wrapper = render({ unreadCount: 80 });
    expect(await menuItems(wrapper, "All entries actions")).toEqual([
      "Force refresh all",
      "Mark all as read (80)",
    ]);
  });

  it("offers the menu when the library has nothing unread", async () => {
    // The force refresh needs no unread entries, so the menu stays offered
    // where it used to disappear with its only conditional item.
    const wrapper = render({ unreadCount: 0 });
    expect(await menuItems(wrapper, "All entries actions")).toEqual([
      "Force refresh all",
    ]);
  });

  it("marks the whole library read regardless of the selection", async () => {
    const wrapper = render({
      unreadCount: 80,
      selection: { kind: "feed", id: 1 },
    });
    await choose(wrapper, "All entries actions", "Mark all as read (80)");

    expect(backend.calls[backend.calls.length - 1]).toEqual({
      cmd: "mark_scope_read",
      args: { scope: { kind: "all" } },
    });
    expect(backend.entries.every((e) => e.is_read)).toBe(true);
    expect(wrapper.emitted("changed")).toHaveLength(1);
  });

  it("surfaces a failure without asking the app to reload", async () => {
    harness.backend = {
      invoke: async (cmd: string) => {
        if (cmd === "mark_scope_read") throw new Error("database is locked");
        return null;
      },
    };
    const wrapper = render({ unreadCount: 80 });
    await choose(wrapper, "All entries actions", "Mark all as read (80)");

    expect(wrapper.find(".error").text()).toContain("database is locked");
    expect(wrapper.emitted("changed")).toBeUndefined();
  });

  it("offers the starred row no batch action", async () => {
    const wrapper = render({ unreadCount: 80 });
    const titles = wrapper
      .findAll(".row-menu-trigger")
      .map((b) => b.attributes("title"));
    expect(titles).toEqual(["All entries actions", "Feed actions"]);
  });
});

describe("force refresh from the row menus", () => {
  it("places the force item beside the feed's ordinary refresh", async () => {
    const wrapper = render();

    expect(await menuItems(wrapper, "Feed actions")).toEqual([
      "Edit\u2026",
      "Refresh",
      "Force refresh",
      "Pause fetching",
      "Mark all as read (4)",
      "Remove",
    ]);
  });

  it("places the force item beside the folder's ordinary refresh", async () => {
    const wrapper = render({
      feeds: [feed(4, { folder_id: 9 })],
      folders: [
        { id: 9, name: "Tech", unread_count: 4, feeds: [feed(4, { folder_id: 9 })] },
      ],
    });

    expect(await menuItems(wrapper, "Folder actions")).toEqual([
      "Refresh folder",
      "Force refresh folder",
      "Mark all as read (4)",
      "Rename",
      "Delete",
    ]);
  });

  it("hands the feed's ordinary refresh to the app as ungated", async () => {
    const wrapper = render();
    await choose(wrapper, "Feed actions", "Refresh");

    expect(wrapper.emitted("refreshOne")).toEqual([[1, false]]);
  });

  it("hands the feed's force refresh to the app as forced", async () => {
    const wrapper = render();
    await choose(wrapper, "Feed actions", "Force refresh");

    expect(wrapper.emitted("refreshOne")).toEqual([[1, true]]);
  });

  it("sends the folder's ordinary and force refresh apart", async () => {
    const folder: Folder = {
      id: 9,
      name: "Tech",
      unread_count: 4,
      feeds: [feed(4, { folder_id: 9 })],
    };
    const wrapper = render({
      feeds: [feed(4, { folder_id: 9 })],
      folders: [folder],
    });

    await choose(wrapper, "Folder actions", "Refresh folder");
    await choose(wrapper, "Folder actions", "Force refresh folder");

    expect(wrapper.emitted("refreshFolder")).toEqual([
      [9, false],
      [9, true],
    ]);
  });

  it("asks the app for a forced library refresh from the global menu", async () => {
    const wrapper = render({ unreadCount: 0 });
    await choose(wrapper, "All entries actions", "Force refresh all");

    expect(wrapper.emitted("forceRefreshAll")).toHaveLength(1);
    expect(wrapper.emitted("refreshOne")).toBeUndefined();
  });
});

describe("pausing a feed from its menu", () => {
  it("offers Pause fetching and stores the choice through the backend", async () => {
    const wrapper = render();

    await choose(wrapper, "Feed actions", "Pause fetching");

    expect(backend.feeds[0].is_paused).toBe(true);
    expect(wrapper.emitted("changed")).toHaveLength(1);
  });

  it("offers Resume fetching on a paused feed and disables its refresh actions", async () => {
    const wrapper = render({ feeds: [feed(4, { is_paused: true })] });

    expect(wrapper.find(".paused-tag").exists()).toBe(true);
    const labels = await menuItems(wrapper, "Feed actions");
    expect(labels).toContain("Resume fetching");
    expect(labels).not.toContain("Pause fetching");
    const refresh = menuItemButtons().find(
      (b) => b.textContent?.trim() === "Refresh",
    );
    const force = menuItemButtons().find(
      (b) => b.textContent?.trim() === "Force refresh",
    );
    expect(refresh?.disabled).toBe(true);
    expect(force?.disabled).toBe(true);
  });

  it("resumes a paused feed and reloads", async () => {
    backend.feeds[0].is_paused = true;
    const wrapper = render({ feeds: [feed(4, { is_paused: true })] });

    await choose(wrapper, "Feed actions", "Resume fetching");

    expect(backend.feeds[0].is_paused).toBe(false);
    expect(wrapper.emitted("changed")).toHaveLength(1);
  });
});
