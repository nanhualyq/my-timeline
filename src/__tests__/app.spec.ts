import { mount, type VueWrapper } from "@vue/test-utils";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "../App.vue";
import EntryList from "../components/EntryList.vue";
import ReadingPane from "../components/ReadingPane.vue";
import Sidebar from "../components/Sidebar.vue";
import SettingsDialog from "../components/SettingsDialog.vue";
import UndoBar from "../components/UndoBar.vue";
import TouchMenu from "../components/TouchMenu.vue";
import FeedEditDialog from "../components/FeedEditDialog.vue";
import RefreshLogDialog from "../components/RefreshLogDialog.vue";
import { nextTick } from "vue";
import {
  saveRetention,
  type Entry,
  type EntryListItem,
  type EntryScope,
} from "../api";
import { NOTICE_LINGER_MS } from "../lib/notice";
import { syncState } from "../lib/sync-state";
import { clickMenuItem, clickMenuItemStartingWith, menuItemLabels } from "./menuPanel";
import {
  FakeBackend,
  FakeIntersectionObserver,
  flush,
  stubScrollGeometry,
  type StoredEntry,
} from "./fakeBackend";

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

const dialog = vi.hoisted(() => ({
  message: vi.fn(async () => undefined),
  confirm: vi.fn(async () => true),
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  message: dialog.message,
  confirm: dialog.confirm,
  open: async () => null,
  save: async () => null,
}));

vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: async () => undefined }));

const notify = vi.hoisted(() => ({
  notifyRefreshComplete: vi.fn(async (_newEntries: number) => undefined),
  requestNotificationPermission: vi.fn(async () => undefined),
}));

const badge = vi.hoisted(() => ({ setUnreadBadge: vi.fn() }));

vi.mock("../lib/badge", () => badge);

/** The emulator's user agent: a Chrome-based Android WebView. */
const ANDROID_UA =
  "Mozilla/5.0 (Linux; Android 16; Medium_Phone_API_37.0) AppleWebKit/537.36 " +
  "(KHTML, like Gecko) Chrome/145.0.0.0 Mobile Safari/537.36";

vi.mock("../lib/notify", () => notify);

let backend: FakeBackend;
/** The wrapper the current test mounted, for teardown: a menu panel is drawn
 *  into the document body and would otherwise outlive its test. */
let mounted: VueWrapper | null = null;

async function mountApp(
  options: {
    entries?: number;
    feeds?: number;
    view?: "all" | "unread";
    /** The library updates on its own, so the schedule's tick is running. */
    refreshEnabled?: boolean;
    /** The reader opted into the refresh-notification setting. */
    refreshNotification?: boolean;
    /** A saved WebDAV connection, as the settings dialog would have left it. */
    sync?: {
      url?: string;
      outcome?: "synced" | "created" | "nothing_changed" | "failed";
      /** Whether that sync changed the library; defaults to "it did not". */
      applied?: boolean;
      /** What it reports, already a sentence. */
      detail?: string;
    };
  } = {},
): Promise<VueWrapper> {
  backend = new FakeBackend(options);
  if (options.refreshEnabled) {
    backend.refreshSettings = { enabled: true };
  }
  if (options.refreshNotification) {
    backend.refreshNotification = true;
  }
  if (options.sync) {
    backend.syncConfig = {
      url: options.sync.url ?? "https://dav.example/dav",
      path: "",
      username: "me",
      password: "secret",
      accept_invalid_certs: false,
    };
    backend.syncOutcome = {
      ran_at: new Date(0).toISOString(),
      outcome: options.sync.outcome ?? "nothing_changed",
      detail: options.sync.detail ?? "1 feed(s) added",
      applied: options.sync.applied ?? false,
    };
  }
  harness.backend = backend;
  // The sync state is a module singleton shared with every mounted app, so a
  // test must not inherit the facts an earlier one left behind.
  syncState.value = { configured: false, pending: false, last: null };
  // Tracks the wrapper so the test's teardown can remove it: a menu panel is
  // drawn into the document body and would otherwise outlive its test.
  mounted = mount(App);
  const wrapper = mounted;
  await flush();
  if (options.view === "all") {
    // Every list opens on the unread filter; specs that assert paging
    // arithmetic over every stored entry ask for the All tab explicitly.
    list(wrapper).vm.$emit("setView", "all");
    await flush();
  }
  return wrapper;
}

function list(wrapper: VueWrapper) {
  return wrapper.findComponent(EntryList);
}

function pane(wrapper: VueWrapper) {
  return wrapper.findComponent(ReadingPane);
}

function rows(wrapper: VueWrapper): EntryListItem[] {
  return list(wrapper).props("entries") as EntryListItem[];
}

function rowById(wrapper: VueWrapper, id: number): EntryListItem {
  const found = rows(wrapper).find((r) => r.id === id);
  if (!found) throw new Error(`entry ${id} is not in the loaded rows`);
  return found;
}

function listCalls() {
  return backend.calls.filter((c) => c.cmd === "list_entries");
}

beforeEach(() => {
  FakeIntersectionObserver.reset();
  vi.stubGlobal("IntersectionObserver", FakeIntersectionObserver);
  dialog.confirm.mockClear();
  dialog.confirm.mockResolvedValue(true);
  notify.notifyRefreshComplete.mockClear();
  notify.requestNotificationPermission.mockClear();
  badge.setUnreadBadge.mockClear();
  // The sentinel sits below the fold: one `loadMore` is one batch.
  stubScrollGeometry(false);
});

afterEach(() => {
  mounted?.unmount();
  mounted = null;
  vi.useRealTimers();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe("batch loading", () => {
  it("loads one bounded batch and reports progress", async () => {
    const wrapper = await mountApp({ entries: 120, feeds: 1, view: "all" });

    expect(rows(wrapper)).toHaveLength(50);
    expect(list(wrapper).props("hasMore")).toBe(true);
    expect(list(wrapper).props("viewedCount")).toBe(50);
    expect(list(wrapper).props("total")).toBe(120);

    const first = listCalls()[0];
    expect(first.args.limit, "never asks for more than one batch").toBe(50);
    expect(first.args.after).toBeNull();
  });

  it("appends the next batch from the last loaded row with no gaps", async () => {
    const wrapper = await mountApp({ entries: 120, feeds: 1, view: "all" });
    const first = rows(wrapper);

    list(wrapper).vm.$emit("loadMore");
    await flush();

    const loaded = rows(wrapper);
    expect(loaded).toHaveLength(100);
    // Newest first, descending by one: no repeats and nothing skipped.
    expect(loaded.map((r) => r.id)).toEqual(
      Array.from({ length: 100 }, (_, i) => 120 - i),
    );

    const calls = listCalls();
    const second = calls[calls.length - 1];
    expect(second.args.after).toEqual({
      sort: first[49].sort_key,
      id: first[49].id,
    });
  });

  it("does not ask for another batch once the list is exhausted", async () => {
    const wrapper = await mountApp({ entries: 60, feeds: 1, view: "all" });

    list(wrapper).vm.$emit("loadMore");
    await flush();
    expect(rows(wrapper)).toHaveLength(60);
    expect(list(wrapper).props("hasMore")).toBe(false);

    const before = listCalls().length;
    list(wrapper).vm.$emit("loadMore");
    await flush();
    expect(listCalls()).toHaveLength(before);
  });

  it("treats an empty batch as the end without dropping what is loaded", async () => {
    const wrapper = await mountApp({ entries: 120, feeds: 1, view: "all" });
    expect(rows(wrapper)).toHaveLength(50);

    // Everything the cursor points at is deleted between batches.
    backend.entries.splice(0, backend.entries.length);

    list(wrapper).vm.$emit("loadMore");
    await flush();

    expect(list(wrapper).props("hasMore")).toBe(false);
    expect(rows(wrapper), "the loaded rows stay on screen").toHaveLength(50);

    const before = listCalls().length;
    list(wrapper).vm.$emit("loadMore");
    await flush();
    expect(listCalls(), "it does not keep asking").toHaveLength(before);
  });
});

describe("selection and refresh", () => {
  it("discards an in-flight batch when the selection changes", async () => {
    const wrapper = await mountApp({ entries: 120, feeds: 2, view: "all" });

    // Put a batch of the current (global) selection in flight...
    const gate = backend.holdNext("list_entries");
    list(wrapper).vm.$emit("loadMore");
    await flush();

    // ...then change scope before it lands.
    wrapper.findComponent(Sidebar).vm.$emit("select", { kind: "feed", id: 2 });
    await flush();
    gate.release();
    await flush();

    const loaded = rows(wrapper);
    expect(loaded.length).toBeGreaterThan(0);
    expect(
      loaded.every((r) => r.feed_id === 2),
      `stale rows leaked in: ${loaded.map((r) => r.feed_id).join(",")}`,
    ).toBe(true);
    expect(list(wrapper).props("hasMore"), "feed 2 still has more").toBe(true);
  });

  it("refreshes a folder without a panel or a dialog", async () => {
    const wrapper = await mountApp({ entries: 12, feeds: 2, view: "all" });
    backend.folders.push({ id: 1, name: "Tech", unread_count: 0, feeds: [] });
    backend.feeds[1].folder_id = 1;
    // Pick the assignment up the way the sidebar does after an edit.
    wrapper.findComponent(Sidebar).vm.$emit("changed");
    await flush();

    wrapper.findComponent(Sidebar).vm.$emit("refreshFolder", 1);
    await flush();

    // Only the folder's feed was fetched, and nothing is shown about the run.
    expect(backend.countCalls("refresh_feed")).toBe(1);
    expect(wrapper.find(".refresh-panel").exists()).toBe(false);
    expect(dialog.message).not.toHaveBeenCalled();
  });

  it("does not re-query the loaded window on refresh", async () => {
    const wrapper = await mountApp({ entries: 120, feeds: 1, view: "all" });
    list(wrapper).vm.$emit("loadMore");
    await flush();
    expect(rows(wrapper)).toHaveLength(100);
    const before = listCalls().length;

    list(wrapper).vm.$emit("refreshAll");
    await flush();

    expect(listCalls().length, "a run never re-queries the list").toBe(before);
    expect(rows(wrapper), "the reader's place is kept").toHaveLength(100);
    expect(list(wrapper).props("hasMore"), "20 entries still below").toBe(true);
  });

  it("reports the filtered total in the unread view", async () => {
    const wrapper = await mountApp({ entries: 120, feeds: 1 });
    expect(list(wrapper).props("view"), "unread is the default").toBe("unread");
    expect(list(wrapper).props("total"), "40 of 120 start read").toBe(80);
    expect(rows(wrapper)).toHaveLength(50);

    list(wrapper).vm.$emit("setView", "all");
    await flush();

    expect(list(wrapper).props("total")).toBe(120);
    expect(rows(wrapper)).toHaveLength(50);
  });
});

describe("the completion notification", () => {
  it("does not ask for the notification permission at startup", async () => {
    // The permission belongs with the toggle that needs it, in front of a
    // reader who is here — not in front of an application just launched with
    // the setting off.
    await mountApp({ entries: 12, feeds: 1, view: "all" });

    expect(notify.requestNotificationPermission).not.toHaveBeenCalled();
  });

  it("does not notify when the run finishes with the reader focused", async () => {
    const wrapper = await mountApp({ entries: 12, feeds: 1, view: "all" });
    backend.defaultRefresh = { new_entries: 12 };
    // jsdom's document reports itself focused, which is the default case.

    list(wrapper).vm.$emit("refreshAll");
    await flush();

    expect(backend.countCalls("refresh_feed")).toBe(1);
    expect(notify.notifyRefreshComplete).not.toHaveBeenCalled();
  });

  it("stays silent with the default setting however far away the reader is", async () => {
    // The specification's default: the badge and the panel are the report.
    const wrapper = await mountApp({ entries: 12, feeds: 1, view: "all" });
    backend.defaultRefresh = { new_entries: 12 };
    vi.spyOn(document, "hasFocus").mockReturnValue(false);

    list(wrapper).vm.$emit("refreshAll");
    await flush();

    expect(backend.countCalls("refresh_feed")).toBe(1);
    expect(notify.notifyRefreshComplete).not.toHaveBeenCalled();
  });

  it("notifies with the added count when the setting is on and the reader is not focused", async () => {
    const wrapper = await mountApp({
      entries: 12,
      feeds: 1,
      view: "all",
      refreshNotification: true,
    });
    backend.defaultRefresh = { new_entries: 12 };
    vi.spyOn(document, "hasFocus").mockReturnValue(false);

    list(wrapper).vm.$emit("refreshAll");
    await flush();

    expect(notify.notifyRefreshComplete).toHaveBeenCalledTimes(1);
    expect(notify.notifyRefreshComplete).toHaveBeenCalledWith(12);
  });

  it("stays silent with the setting on when the reader is looking", async () => {
    const wrapper = await mountApp({
      entries: 12,
      feeds: 1,
      view: "all",
      refreshNotification: true,
    });
    backend.defaultRefresh = { new_entries: 12 };
    // jsdom's document reports itself focused: the reader is looking.

    list(wrapper).vm.$emit("refreshAll");
    await flush();

    expect(notify.notifyRefreshComplete).not.toHaveBeenCalled();
  });

  it("stays silent when the unfocused run added nothing", async () => {
    const wrapper = await mountApp({
      entries: 12,
      feeds: 1,
      view: "all",
      refreshNotification: true,
    });
    backend.defaultRefresh = { new_entries: 0 };
    vi.spyOn(document, "hasFocus").mockReturnValue(false);

    list(wrapper).vm.$emit("refreshAll");
    await flush();

    expect(backend.countCalls("refresh_feed")).toBe(1);
    expect(notify.notifyRefreshComplete).not.toHaveBeenCalled();
  });

  it("notifies on Android in the background even though hasFocus stays true", async () => {
    // Measured on the emulator: pressing Home leaves `hasFocus()` true and
    // only flips the visibility, so a focus-only gate misses this case.
    const wrapper = await mountApp({
      entries: 12,
      feeds: 1,
      view: "all",
      refreshNotification: true,
    });
    backend.defaultRefresh = { new_entries: 12 };
    vi.stubGlobal("navigator", { userAgent: ANDROID_UA });
    vi.spyOn(document, "hasFocus").mockReturnValue(true);
    vi.spyOn(document, "visibilityState", "get").mockReturnValue("hidden");

    list(wrapper).vm.$emit("refreshAll");
    await flush();

    expect(notify.notifyRefreshComplete).toHaveBeenCalledTimes(1);
    expect(notify.notifyRefreshComplete).toHaveBeenCalledWith(12);
  });

  it("stays silent on Android while visible but not yet focused", async () => {
    // The other half of the same measurement: a freshly opened Android
    // activity is visible and unfocused until the first tap — the reader is
    // looking, so this must not notify either.
    const wrapper = await mountApp({
      entries: 12,
      feeds: 1,
      view: "all",
      refreshNotification: true,
    });
    backend.defaultRefresh = { new_entries: 12 };
    vi.stubGlobal("navigator", { userAgent: ANDROID_UA });
    vi.spyOn(document, "hasFocus").mockReturnValue(false);
    vi.spyOn(document, "visibilityState", "get").mockReturnValue("visible");

    list(wrapper).vm.$emit("refreshAll");
    await flush();

    expect(notify.notifyRefreshComplete).not.toHaveBeenCalled();
  });
});

describe("manual refresh feedback", () => {
  it("shows the in-flight indication only after a run has lasted long enough", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const wrapper = await mountApp({ entries: 12, feeds: 1, view: "all" });
    const gate = backend.holdNext("refresh_feed");

    await wrapper.get(".refresh-all").trigger("click");
    await flush();

    // Under the threshold the control has not started spinning.
    await vi.advanceTimersByTimeAsync(200);
    expect(list(wrapper).props("refreshing")).toBe(false);
    expect(wrapper.get(".refresh-all").get(".glyph").classes()).not.toContain(
      "spinning",
    );

    await vi.advanceTimersByTimeAsync(250);
    expect(list(wrapper).props("refreshing")).toBe(true);
    expect(wrapper.get(".refresh-all").get(".glyph").classes()).toContain(
      "spinning",
    );
    expect(wrapper.get(".refresh-all").attributes("aria-busy")).toBe("true");
    expect(wrapper.get(".refresh-all").attributes("aria-label")).toBe("Refreshing…");
    // Still enabled while running.
    expect(wrapper.get(".refresh-all").attributes("disabled")).toBeUndefined();
    expect(wrapper.find(".refresh-notice").exists()).toBe(false);

    gate.release();
    await flush();

    expect(list(wrapper).props("refreshing")).toBe(false);
    expect(wrapper.get(".refresh-notice").text()).toBe("No new entries");
  });

  it("never flashes the in-flight indication for a run that settles at once", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const wrapper = await mountApp({ entries: 12, feeds: 1, view: "all" });
    backend.defaultRefresh = { new_entries: 2 };

    await wrapper.get(".refresh-all").trigger("click");
    await flush();

    expect(backend.countCalls("refresh_feed")).toBe(1);
    expect(list(wrapper).props("refreshing")).toBe(false);
    expect(wrapper.get(".refresh-all").get(".glyph").classes()).not.toContain(
      "spinning",
    );
    expect(wrapper.get(".refresh-notice").text()).toBe("2 new entries");
    // No indicator timer is left armed to fire later.
    await vi.advanceTimersByTimeAsync(1000);
    expect(list(wrapper).props("refreshing")).toBe(false);
  });

  it("ends a manual run with its added count and withdraws on its own", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const wrapper = await mountApp({ entries: 12, feeds: 2, view: "all" });
    backend.defaultRefresh = { new_entries: 3 };

    await wrapper.get(".refresh-all").trigger("click");
    await flush();

    expect(wrapper.get(".refresh-notice").text()).toBe("6 new entries");
    // The linger window is the notice's own; exact boundaries are covered in
    // refreshNotice.spec.ts under pure fake timers.
    await vi.advanceTimersByTimeAsync(NOTICE_LINGER_MS / 2);
    expect(wrapper.find(".refresh-notice").exists()).toBe(true);
    await vi.advanceTimersByTimeAsync(NOTICE_LINGER_MS);
    expect(wrapper.find(".refresh-notice").exists()).toBe(false);
  });

  it("answers a nothing-due manual refresh with the notice and no spinner", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const wrapper = await mountApp({ entries: 12, feeds: 2, view: "all" });
    const now = new Date().toISOString();
    backend.feeds.forEach((f) => {
      f.last_fetched_at = now;
      f.min_interval_minutes = 60;
    });
    wrapper.findComponent(Sidebar).vm.$emit("changed");
    await flush();

    await wrapper.get(".refresh-all").trigger("click");
    await vi.advanceTimersByTimeAsync(500);
    await flush();

    expect(backend.countCalls("refresh_feed")).toBe(0);
    expect(list(wrapper).props("refreshing")).toBe(false);
    expect(wrapper.get(".refresh-notice").text()).toBe("No new entries");
    await vi.advanceTimersByTimeAsync(NOTICE_LINGER_MS);
    expect(wrapper.find(".refresh-notice").exists()).toBe(false);
  });

  it("keeps the background check silent while it runs and when it settles", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const wrapper = await mountApp({
      entries: 12,
      feeds: 1,
      view: "all",
      refreshEnabled: true,
    });
    backend.defaultRefresh = { new_entries: 2 };
    const gate = backend.holdNext("refresh_feed");

    await vi.advanceTimersByTimeAsync(30_000);
    await flush();
    await vi.advanceTimersByTimeAsync(1000);

    expect(backend.countCalls("refresh_feed")).toBe(1);
    expect(list(wrapper).props("refreshing")).toBe(false);
    expect(wrapper.find(".refresh-notice").exists()).toBe(false);

    gate.release();
    await flush();
    await vi.advanceTimersByTimeAsync(500);

    expect(list(wrapper).props("refreshing")).toBe(false);
    expect(wrapper.find(".refresh-notice").exists()).toBe(false);
  });

  it("keeps a background check with nothing due silent", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const wrapper = await mountApp({
      entries: 12,
      feeds: 1,
      view: "all",
      refreshEnabled: true,
    });
    const now = new Date().toISOString();
    backend.feeds.forEach((f) => {
      f.last_fetched_at = now;
      f.min_interval_minutes = 60;
    });
    wrapper.findComponent(Sidebar).vm.$emit("changed");
    await flush();

    await vi.advanceTimersByTimeAsync(30_000);
    await flush();

    expect(backend.countCalls("refresh_feed")).toBe(0);
    expect(list(wrapper).props("refreshing")).toBe(false);
    expect(wrapper.find(".refresh-notice").exists()).toBe(false);
  });

  it("answers a manual trigger that joins a scheduled run", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const wrapper = await mountApp({
      entries: 12,
      feeds: 2,
      view: "all",
      refreshEnabled: true,
    });
    backend.defaultRefresh = { new_entries: 2 };
    const gate = backend.holdNext("refresh_feed");

    await vi.advanceTimersByTimeAsync(30_000); // automatic run starts (held)
    await vi.advanceTimersByTimeAsync(600);
    expect(list(wrapper).props("refreshing"), "auto run stays silent").toBe(false);

    // The reader asks for a refresh: it joins the in-flight run and makes it
    // manual from here.
    await wrapper.get(".refresh-all").trigger("click");
    await flush();
    await vi.advanceTimersByTimeAsync(450);
    expect(list(wrapper).props("refreshing")).toBe(true);

    gate.release();
    await flush();
    expect(list(wrapper).props("refreshing")).toBe(false);
    expect(wrapper.get(".refresh-notice").text()).toBe("4 new entries");
  });

  it("leaves a manual run manual when a scheduled check joins it", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const wrapper = await mountApp({
      entries: 12,
      feeds: 1,
      view: "all",
      refreshEnabled: true,
    });
    backend.defaultRefresh = { new_entries: 1 };
    const gate = backend.holdNext("refresh_feed");

    await wrapper.get(".refresh-all").trigger("click");
    await flush();
    await vi.advanceTimersByTimeAsync(500);
    expect(list(wrapper).props("refreshing")).toBe(true);

    await vi.advanceTimersByTimeAsync(30_000); // scheduled check joins
    expect(list(wrapper).props("refreshing")).toBe(true);

    gate.release();
    await flush();
    expect(list(wrapper).props("refreshing")).toBe(false);
    expect(wrapper.get(".refresh-notice").text()).toBe("1 new entry");
  });

  it("does not raise a second notice for a nothing-due trigger during a manual run", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const wrapper = await mountApp({ entries: 12, feeds: 2, view: "all" });
    const now = new Date().toISOString();
    backend.feeds[1].last_fetched_at = now;
    backend.feeds[1].min_interval_minutes = 60;
    wrapper.findComponent(Sidebar).vm.$emit("changed");
    await flush();
    const gate = backend.holdNext("refresh_feed");

    // A manual run for feed 1 (never fetched), held in flight.
    wrapper.findComponent(Sidebar).vm.$emit("refresh-one", 1, false);
    await flush();
    await vi.advanceTimersByTimeAsync(500);
    expect(list(wrapper).props("refreshing")).toBe(true);

    // A trigger for feed 2 finds it inside its interval: no second notice.
    wrapper.findComponent(Sidebar).vm.$emit("refresh-one", 2, false);
    await flush();
    expect(wrapper.find(".refresh-notice").exists()).toBe(false);

    gate.release();
    await flush();
    expect(wrapper.get(".refresh-notice").text()).toBe("No new entries");
  });

  it("keeps failures out of the completion notice", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const wrapper = await mountApp({ entries: 12, feeds: 2, view: "all" });
    backend.refreshAnswers.set(1, {
      error: "HTTP 500 Internal Server Error",
      http_status: 500,
    });
    backend.refreshAnswers.set(2, { new_entries: 3 });

    await wrapper.get(".refresh-all").trigger("click");
    await flush();

    const notice = wrapper.get(".refresh-notice").text();
    expect(notice).toBe("3 new entries");
    expect(notice).not.toContain("500");
    expect(notice).not.toContain("failed");
  });

  it("replaces a completion notice with a fresh window on the next run", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const wrapper = await mountApp({ entries: 12, feeds: 1, view: "all" });
    backend.defaultRefresh = { new_entries: 1 };

    await wrapper.get(".refresh-all").trigger("click");
    await flush();
    expect(wrapper.get(".refresh-notice").text()).toBe("1 new entry");

    await vi.advanceTimersByTimeAsync(3000);
    backend.defaultRefresh = { new_entries: 2 };
    wrapper.findComponent(Sidebar).vm.$emit("force-refresh-all");
    await flush();
    expect(wrapper.get(".refresh-notice").text()).toBe("2 new entries");

    // The first notice would have retired 1s from now; the second gets its
    // own full window.
    await vi.advanceTimersByTimeAsync(2000);
    expect(wrapper.find(".refresh-notice").exists()).toBe(true);
    await vi.advanceTimersByTimeAsync(NOTICE_LINGER_MS);
    expect(wrapper.find(".refresh-notice").exists()).toBe(false);
  });
});

describe("the icon badge", () => {
  it("shows the sidebar's unread figure at startup", async () => {
    const wrapper = await mountApp({ entries: 6, feeds: 1 });
    // Same source as the sidebar's "All entries" badge: 4 of 6 start unread.
    expect(wrapper.findAll(".feed-item.global")[0].find(".unread-badge").text()).toBe("4");
    expect(badge.setUnreadBadge).toHaveBeenLastCalledWith(4);
  });

  it("drops to a clear call once nothing is left unread", async () => {
    const wrapper = await mountApp({ entries: 6, feeds: 1 });
    expect(badge.setUnreadBadge).toHaveBeenLastCalledWith(4);

    const trigger = wrapper
      .findAll(".row-menu-trigger")
      .find((b) => b.attributes("title") === "All entries actions");
    if (!trigger) throw new Error("the All entries row has no menu");
    await trigger.trigger("click");
    clickMenuItemStartingWith("Mark all as read");
    await flush();

    // Zero is the clear call: no badge, however the platform clears it.
    expect(badge.setUnreadBadge).toHaveBeenLastCalledWith(0);
  });

  it("follows a refresh run that adds entries", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const wrapper = await mountApp({ entries: 6, feeds: 1, view: "all" });
    expect(badge.setUnreadBadge).toHaveBeenLastCalledWith(4);

    // The run stores two more rows into feed 1, as the real backend would.
    for (let i = 0; i < 2; i++) {
      backend.entries.push({
        id: 100 + i,
        feed_id: 1,
        title: `Fresh ${i}`,
        link: null,
        content_html: "<p>x</p>",
        excerpt: "x",
        image_url: null,
        published_at: null,
        sort_key: `2026-01-02T00:0${i}:00+00:00`,
        is_read: false,
        is_starred: false,
      });
    }
    backend.defaultRefresh = { new_entries: 2 };

    list(wrapper).vm.$emit("refreshAll");
    await vi.advanceTimersByTimeAsync(250);
    await flush();

    expect(badge.setUnreadBadge).toHaveBeenLastCalledWith(6);
  });
});

describe("reading pane", () => {
  it("keeps the open entry while further batches load", async () => {
    const wrapper = await mountApp({ entries: 120, feeds: 1, view: "all" });
    const open = rows(wrapper)[0];

    list(wrapper).vm.$emit("select", open);
    await flush();
    expect(pane(wrapper).props("entry")?.id).toBe(open.id);

    list(wrapper).vm.$emit("loadMore");
    await flush();

    expect(rows(wrapper)).toHaveLength(100);
    expect(pane(wrapper).props("entry")?.id).toBe(open.id);
  });

  it("keeps the list row and the open entry in step", async () => {
    const wrapper = await mountApp({ entries: 120, feeds: 1 });
    const open = rows(wrapper).find((r) => !r.is_read);
    expect(open, "seed must contain an unread entry").toBeTruthy();

    list(wrapper).vm.$emit("select", open);
    await flush();

    // Selecting marks it read: both copies must agree.
    expect(pane(wrapper).props("entry")?.is_read).toBe(true);
    expect(rowById(wrapper, open!.id).is_read).toBe(true);

    pane(wrapper).vm.$emit("toggleRead");
    await flush();

    expect(pane(wrapper).props("entry")?.is_read).toBe(false);
    expect(rowById(wrapper, open!.id).is_read).toBe(false);
  });

  it("clears the pane when the open entry's feed is removed", async () => {
    const wrapper = await mountApp({ entries: 120, feeds: 2 });
    const open = rows(wrapper).find((r) => r.feed_id === 2)!;
    list(wrapper).vm.$emit("select", open);
    await flush();
    expect(pane(wrapper).props("entry")).not.toBeNull();

    await backend.invoke("remove_feed", { feedId: 2 });
    wrapper.findComponent(Sidebar).vm.$emit("remove", 2);
    await flush();

    expect(pane(wrapper).props("entry")).toBeNull();
    expect(
      rows(wrapper).every((r) => r.feed_id !== 2),
      "the removed feed's rows are gone",
    ).toBe(true);
  });
});

describe("progress", () => {
  it("counts loaded rows against the current view's total", async () => {
    const wrapper = await mountApp({ entries: 120, feeds: 1, view: "all" });
    expect(list(wrapper).props("viewedCount")).toBe(50);

    list(wrapper).vm.$emit("loadMore");
    await flush();

    expect(list(wrapper).props("viewedCount")).toBe(100);
    expect(list(wrapper).props("total")).toBe(120);
  });

  it("does not carry a new-arrival counter any more", async () => {
    const wrapper = await mountApp({ entries: 120, feeds: 1 });
    expect(list(wrapper).props()).not.toHaveProperty("newArrivals");
    expect(wrapper.find(".new-arrivals").exists()).toBe(false);
  });
});

describe("scope reset", () => {
  it("starts over at the newest batch when a feed is selected", async () => {
    const wrapper = await mountApp({ entries: 120, feeds: 2, view: "all" });
    list(wrapper).vm.$emit("loadMore");
    await flush();
    expect(rows(wrapper)).toHaveLength(100);

    wrapper.findComponent(Sidebar).vm.$emit("select", { kind: "feed", id: 1 });
    await flush();

    expect(rows(wrapper), "a fresh single batch").toHaveLength(50);
    expect(rows(wrapper).every((r) => r.feed_id === 1)).toBe(true);
    expect(list(wrapper).props("viewedCount")).toBe(50);
  });
});

describe("row detail wiring", () => {
  it("passes feed titles to the list so rows can name their feed", async () => {
    backend = new FakeBackend({ entries: 4, feeds: 2 });
    backend.feeds[0].title = "Renamed Feed";
    harness.backend = backend;
    const wrapper = mount(App);
    await flush();

    expect(list(wrapper).props("feedTitles")).toMatchObject({
      1: "Renamed Feed",
      2: "Feed 2",
    });

    const labels = wrapper.findAll(".entry-feed").map((n) => n.text());
    expect(labels).toContain("Renamed Feed");
    expect(labels).toContain("Feed 2");
  });

  it("stops showing the feed label once a single feed is selected", async () => {
    const wrapper = await mountApp({ entries: 4, feeds: 2 });
    expect(list(wrapper).props("showFeedLabel")).toBe(true);

    wrapper.findComponent(Sidebar).vm.$emit("select", { kind: "feed", id: 1 });
    await flush();

    expect(list(wrapper).props("showFeedLabel")).toBe(false);
    expect(wrapper.find(".entry-feed").exists()).toBe(false);
  });
});

describe("batch read", () => {
  /** Every third seeded entry starts read, so a page holds 33-ish unread. */
  function unreadIn(items: EntryListItem[]): EntryListItem[] {
    return items.filter((r) => !r.is_read);
  }

  async function openFeed(wrapper: VueWrapper, id = 1): Promise<void> {
    wrapper.findComponent(Sidebar).vm.$emit("select", { kind: "feed", id });
    await flush();
  }

  it("is not offered in the unfiltered all-entries view", async () => {
    const wrapper = await mountApp({ entries: 120, feeds: 1, view: "all" });
    expect(list(wrapper).props("batchActionsAvailable")).toBe(false);
    expect(wrapper.find(".mark-rendered").exists()).toBe(false);
    expect(wrapper.find(".mark-above").exists()).toBe(false);
  });

  it("is not offered in the starred view", async () => {
    const wrapper = await mountApp({ entries: 120, feeds: 1 });
    wrapper.findComponent(Sidebar).vm.$emit("select", { kind: "starred" });
    await flush();
    expect(wrapper.find(".mark-rendered").exists()).toBe(false);
    expect(wrapper.find(".mark-above").exists()).toBe(false);
  });

  it("is offered in the global unread view", async () => {
    const wrapper = await mountApp({ entries: 120, feeds: 1 });
    list(wrapper).vm.$emit("setView", "unread");
    await flush();
    expect(wrapper.find(".mark-rendered").exists()).toBe(true);
  });

  it("marks only the page the reader can see", async () => {
    const wrapper = await mountApp({ entries: 120, feeds: 1 });
    await openFeed(wrapper);
    const page = rows(wrapper);
    expect(page).toHaveLength(50);
    const pageUnread = unreadIn(page).length;
    expect(backend.unreadFor(1)).toBe(80);

    await wrapper.find(".mark-rendered").trigger("click");
    await flush();

    expect(backend.unreadFor(1)).toBe(80 - pageUnread);
    // Older entries the page never showed are untouched.
    const olderThanPage = backend.entries.find(
      (e) => e.id < page[page.length - 1].id && !e.is_read,
    );
    expect(olderThanPage, "the seed has unread entries below the page").toBeTruthy();
    expect(olderThanPage!.is_read).toBe(false);
  });

  it("refills the unread page so the reader never has to scroll", async () => {
    const wrapper = await mountApp({ entries: 120, feeds: 1 });
    list(wrapper).vm.$emit("setView", "unread");
    await flush();
    const before = rows(wrapper);
    expect(before).toHaveLength(50);
    const beforeIds = before.map((r) => r.id);

    await wrapper.find(".mark-rendered").trigger("click");
    await flush();

    const after = rows(wrapper);
    expect(after).toHaveLength(80 - before.length);
    expect(list(wrapper).props("total")).toBe(80 - before.length);
    expect(after.every((r) => !r.is_read)).toBe(true);
    expect(after.some((r) => beforeIds.includes(r.id))).toBe(false);
  });

  it("leaves the row the action was used on, and everything below it, alone", async () => {
    const wrapper = await mountApp({ entries: 120, feeds: 1, view: "all" });
    await openFeed(wrapper);
    const page = rows(wrapper);
    // Snapshot the flags: the app patches the same objects it renders.
    const aboveIds = unreadIn(page.slice(0, 5)).map((r) => r.id);
    const untouchedIds = page.slice(5).filter((r) => !r.is_read).map((r) => r.id);
    expect(aboveIds.length).toBeGreaterThan(0);

    // The row's own menu, on the row the action excludes.
    list(wrapper).vm.$emit("contextMenu", page[5], 5);
    await flush();
    await wrapper
      .findComponent(TouchMenu)
      .findAll(".touch-menu-item")
      .find((item) => item.text().startsWith("Mark"))!
      .trigger("click");
    await flush();

    for (const id of aboveIds) {
      expect(backend.entries.find((e) => e.id === id)?.is_read).toBe(true);
    }
    for (const id of untouchedIds) {
      expect(backend.entries.find((e) => e.id === id)?.is_read).toBe(false);
    }
    // A feed's list also shows read entries, so nothing moves.
    expect(rows(wrapper).map((r) => r.id)).toEqual(page.map((r) => r.id));
  });

  it("keeps the rows in place when the row action marks them read in the unread view", async () => {
    const wrapper = await mountApp({ entries: 120, feeds: 1 });
    const pageIds = rows(wrapper).map((r) => r.id);
    const aboveIds = pageIds.slice(0, 3);
    const listsBefore = backend.countCalls("list_entries");

    list(wrapper).vm.$emit("contextMenu", rows(wrapper)[3], 3);
    await flush();
    await wrapper
      .findComponent(TouchMenu)
      .findAll(".touch-menu-item")
      .find((item) => item.text().startsWith("Mark"))!
      .trigger("click");
    await flush();

    // The rows the action touched stay where they were, in the same order,
    // and the list was not refetched to put them there.
    expect(rows(wrapper).map((r) => r.id)).toEqual(pageIds);
    expect(backend.countCalls("list_entries")).toBe(listsBefore);
    for (const id of aboveIds) {
      expect(backend.entries.find((e) => e.id === id)?.is_read).toBe(true);
      expect(rowById(wrapper, id).is_read).toBe(true);
    }
    expect(rowById(wrapper, pageIds[3]).is_read, "the action's own row is untouched").toBe(
      false,
    );
  });

  it("drops the unread total by the marked count without touching the loaded rows", async () => {
    const wrapper = await mountApp({ entries: 120, feeds: 1 });
    const totalBefore = list(wrapper).props("total");
    const viewedBefore = list(wrapper).props("viewedCount");
    expect(totalBefore, "40 of 120 start read").toBe(80);

    list(wrapper).vm.$emit("contextMenu", rows(wrapper)[3], 3);
    await flush();
    await wrapper
      .findComponent(TouchMenu)
      .findAll(".touch-menu-item")
      .find((item) => item.text().startsWith("Mark"))!
      .trigger("click");
    await flush();

    expect(list(wrapper).props("total")).toBe(totalBefore - 3);
    expect(list(wrapper).props("viewedCount")).toBe(viewedBefore);
  });

  it("clears a whole feed from the sidebar, including entries never listed", async () => {
    const wrapper = await mountApp({ entries: 120, feeds: 1 });
    expect(backend.unreadFor(1)).toBe(80);

    const trigger = wrapper
      .findAll(".row-menu-trigger")
      .find((b) => b.attributes("title") === "Feed actions");
    await trigger!.trigger("click");
    clickMenuItem("Mark all as read (80)");
    await flush();

    expect(backend.unreadFor(1)).toBe(0);
    expect(
      backend.entries.every((e) => e.is_read),
      "all 120 entries are read although only 50 were ever loaded",
    ).toBe(true);
    expect(wrapper.findAll(".entry.unread")).toHaveLength(0);
  });

  it("updates the open entry when a batch mark covers it", async () => {
    const wrapper = await mountApp({ entries: 120, feeds: 1 });
    list(wrapper).vm.$emit("setView", "unread");
    await flush();
    const open = rows(wrapper)[0];

    list(wrapper).vm.$emit("select", open);
    await flush();
    // Selecting marks it read; flip it back so the batch is what changes it.
    pane(wrapper).vm.$emit("toggleRead");
    await flush();
    expect(pane(wrapper).props("entry")?.is_read).toBe(false);

    await wrapper.find(".mark-rendered").trigger("click");
    await flush();

    expect(pane(wrapper).props("entry")?.is_read).toBe(true);
  });

  it("keeps the open entry in step when the sidebar clears its feed", async () => {
    const wrapper = await mountApp({ entries: 120, feeds: 1 });
    await openFeed(wrapper);
    const open = rows(wrapper).find((r) => !r.is_read)!;
    list(wrapper).vm.$emit("select", open);
    await flush();
    pane(wrapper).vm.$emit("toggleRead");
    await flush();
    expect(pane(wrapper).props("entry")?.is_read).toBe(false);

    const trigger = wrapper
      .findAll(".row-menu-trigger")
      .find((b) => b.attributes("title") === "Feed actions");
    await trigger!.trigger("click");
    clickMenuItem("Mark all as read (80)");
    await flush();

    expect(pane(wrapper).props("entry")?.id).toBe(open.id);
    expect(pane(wrapper).props("entry")?.is_read).toBe(true);
  });
});

describe("library-wide batch read", () => {
  async function markEverything(wrapper: VueWrapper): Promise<void> {
    const trigger = wrapper
      .findAll(".row-menu-trigger")
      .find((b) => b.attributes("title") === "All entries actions");
    if (!trigger) throw new Error("the All entries row has no menu");
    await trigger.trigger("click");
    clickMenuItemStartingWith("Mark all as read");
    await flush();
  }

  it("labels the All entries row with the library's unread total", async () => {
    const wrapper = await mountApp({ entries: 120, feeds: 2 });
    expect(wrapper.findComponent(Sidebar).props("unreadCount")).toBe(80);
    expect(backend.unreadFor(1) + backend.unreadFor(2)).toBe(80);
  });

  it("marks everything read from a feed's unread view, unloaded rows included", async () => {
    const wrapper = await mountApp({ entries: 120, feeds: 2 });
    wrapper.findComponent(Sidebar).vm.$emit("select", { kind: "feed", id: 1 });
    await flush();
    list(wrapper).vm.$emit("setView", "unread");
    await flush();
    const open = rows(wrapper)[0];
    list(wrapper).vm.$emit("select", open);
    await flush();

    await markEverything(wrapper);

    expect(
      backend.entries.every((e) => e.is_read),
      "not only feed 1's entries",
    ).toBe(true);
    expect(rows(wrapper), "the unread list is empty").toHaveLength(0);
    expect(pane(wrapper).props("entry")?.is_read, "the open entry was re-read").toBe(true);
    expect(wrapper.findComponent(Sidebar).props("unreadCount")).toBe(0);
  });

  it("keeps the menu once nothing is unread, without the batch action", async () => {
    const wrapper = await mountApp({ entries: 6, feeds: 1 });
    await markEverything(wrapper);

    const trigger = wrapper
      .findAll(".row-menu-trigger")
      .find((b) => b.attributes("title") === "All entries actions");
    expect(trigger, "the force refresh still needs the menu").toBeDefined();
    await trigger!.trigger("click");

    // The batch item is gone with nothing unread; the force refresh is not.
    expect(menuItemLabels()).toEqual(["Force refresh all"]);
  });
});

describe("list filter", () => {
  function sidebar(wrapper: VueWrapper) {
    return wrapper.findComponent(Sidebar);
  }

  it("opens on the unread filter", async () => {
    const wrapper = await mountApp({ entries: 120, feeds: 1 });
    expect(list(wrapper).props("view")).toBe("unread");
    expect(rows(wrapper).every((r) => !r.is_read)).toBe(true);
    expect(list(wrapper).props("total"), "40 of 120 start read").toBe(80);
  });

  it("keeps the unread filter when a feed is selected", async () => {
    const wrapper = await mountApp({ entries: 120, feeds: 2 });
    sidebar(wrapper).vm.$emit("select", { kind: "feed", id: 2 });
    await flush();

    expect(list(wrapper).props("view")).toBe("unread");
    const loaded = rows(wrapper);
    expect(loaded.length).toBeGreaterThan(0);
    expect(loaded.every((r) => r.feed_id === 2 && !r.is_read)).toBe(true);
  });

  it("filters a folder to unread as well", async () => {
    const wrapper = await mountApp({ entries: 120, feeds: 2 });
    backend.feeds[0].folder_id = 9;
    backend.feeds[1].folder_id = 9;
    wrapper
      .findComponent(Sidebar)
      .vm.$emit("select", { kind: "folder", id: 9 });
    await flush();

    const loaded = rows(wrapper);
    expect(loaded.length).toBeGreaterThan(0);
    expect(loaded.every((r) => !r.is_read)).toBe(true);
  });

  it("keeps the feed selected when the All tab is chosen inside it", async () => {
    const wrapper = await mountApp({ entries: 120, feeds: 2 });
    sidebar(wrapper).vm.$emit("select", { kind: "feed", id: 2 });
    await flush();

    list(wrapper).vm.$emit("setView", "all");
    await flush();

    expect(list(wrapper).props("view")).toBe("all");
    const loaded = rows(wrapper);
    expect(loaded.every((r) => r.feed_id === 2), "still the feed's list").toBe(true);
    expect(
      loaded.some((r) => r.is_read),
      "read entries are reachable from inside the feed",
    ).toBe(true);
    expect(sidebar(wrapper).props("selection")).toEqual({ kind: "feed", id: 2 });
  });

  it("carries the chosen filter over to the next selection", async () => {
    const wrapper = await mountApp({ entries: 120, feeds: 2 });
    sidebar(wrapper).vm.$emit("select", { kind: "feed", id: 1 });
    await flush();
    list(wrapper).vm.$emit("setView", "all");
    await flush();

    sidebar(wrapper).vm.$emit("select", { kind: "feed", id: 2 });
    await flush();

    expect(list(wrapper).props("view")).toBe("all");
    expect(
      rows(wrapper).some((r) => r.is_read),
      "the archive view carried over",
    ).toBe(true);
  });

  it("shows every starred entry whatever the filter is", async () => {
    const wrapper = await mountApp({ entries: 120, feeds: 1 });
    backend.entries.forEach((e, i) => {
      e.is_starred = i % 4 === 0;
    });

    sidebar(wrapper).vm.$emit("select", { kind: "starred" });
    await flush();

    expect(list(wrapper).props("view")).toBe("all");
    expect(list(wrapper).props("unreadFilterAvailable")).toBe(false);
    // No filter control at all: the Starred view has no read state to filter on.
    expect(wrapper.find(".filter-toggle").exists()).toBe(false);
    // The star toggle stays — it is what leaves the view.
    expect(wrapper.find(".starred-toggle").exists()).toBe(true);
    expect(rows(wrapper).some((r) => r.is_read)).toBe(true);
  });
});

/**
 * The star toggle in the entry list's control row: one activation into the
 * Starred view, one back to where it left, without the drawer. The selection it
 * returns to is remembered in memory and checked against what the library still
 * holds before it is used.
 */
describe("starred toggle", () => {
  it("returns to the feed and the filter it left", async () => {
    const wrapper = await mountApp({ entries: 30, feeds: 2, view: "all" });

    wrapper.findComponent(Sidebar).vm.$emit("select", { kind: "feed", id: 1 });
    await flush();

    await wrapper.get(".starred-toggle").trigger("click");
    await flush();

    expect(wrapper.findComponent(Sidebar).props("selection")).toEqual({ kind: "starred" });
    // The name offers the way back before the reader needs it.
    expect(wrapper.get(".starred-toggle").attributes("aria-label")).toBe(
      "Return to Feed 1",
    );

    await wrapper.get(".starred-toggle").trigger("click");
    await flush();

    expect(wrapper.findComponent(Sidebar).props("selection")).toEqual({ kind: "feed", id: 1 });
    // The filter as it stood when the reader left, not the default they would
    // have got from picking the feed again.
    expect(list(wrapper).props("view")).toBe("all");
    expect(wrapper.get(".starred-toggle").attributes("aria-label")).toBe(
      "Switch to Starred",
    );
  });

  it("returns to All entries when the feed it left was removed", async () => {
    const wrapper = await mountApp({ entries: 30, feeds: 2 });

    wrapper.findComponent(Sidebar).vm.$emit("select", { kind: "feed", id: 1 });
    await flush();

    await wrapper.get(".starred-toggle").trigger("click");
    await flush();
    expect(wrapper.findComponent(Sidebar).props("selection")).toEqual({ kind: "starred" });

    // The subscription goes while the Starred view is open.
    wrapper.findComponent(Sidebar).vm.$emit("remove", 1);
    await flush();

    await wrapper.get(".starred-toggle").trigger("click");
    await flush();

    expect(wrapper.findComponent(Sidebar).props("selection")).toEqual({ kind: "all" });
  });
});

describe("All entries badge", () => {
  /** The "All entries" row's badge text, or null when the row has no badge. */
  function badge(wrapper: VueWrapper): string | null {
    const row = wrapper.findAll(".feed-item.global")[0];
    const found = row.find(".unread-badge");
    return found.exists() ? found.text() : null;
  }

  async function markAllRead(wrapper: VueWrapper): Promise<void> {
    const trigger = wrapper
      .findAll(".row-menu-trigger")
      .find((b) => b.attributes("title") === "All entries actions");
    if (!trigger) throw new Error("the All entries row has no menu");
    await trigger.trigger("click");
    clickMenuItemStartingWith("Mark all as read");
    await flush();
  }

  it("reports the list's total under the filter in effect", async () => {
    const wrapper = await mountApp({ entries: 120, feeds: 1 });
    expect(list(wrapper).props("total"), "40 of 120 start read").toBe(80);
    expect(badge(wrapper), "the badge matches the list it belongs to").toBe("80");

    list(wrapper).vm.$emit("setView", "all");
    await flush();

    expect(list(wrapper).props("total")).toBe(120);
    expect(badge(wrapper)).toBe("120");
  });

  it("drops its badge once nothing is left unread", async () => {
    const wrapper = await mountApp({ entries: 6, feeds: 1 });
    expect(badge(wrapper)).toBe("4");

    await markAllRead(wrapper);

    expect(badge(wrapper), "nothing is waiting").toBeNull();
    expect(list(wrapper).props("total"), "the list is empty too").toBe(0);

    list(wrapper).vm.$emit("setView", "all");
    await flush();
    expect(badge(wrapper), "the stored total is still reachable").toBe("6");
  });

  it("keeps the unread figure while the Starred view is selected", async () => {
    const wrapper = await mountApp({ entries: 120, feeds: 1 });
    backend.entries.forEach((e, i) => {
      e.is_starred = i % 4 === 0;
    });
    expect(badge(wrapper)).toBe("80");

    wrapper.findComponent(Sidebar).vm.$emit("select", { kind: "starred" });
    await flush();
    expect(list(wrapper).props("view"), "the shelf has no filter").toBe("all");
    expect(badge(wrapper), "the row will resume the unread filter").toBe("80");

    wrapper.findComponent(Sidebar).vm.$emit("select", { kind: "all" });
    await flush();
    expect(list(wrapper).props("view")).toBe("unread");
    expect(badge(wrapper)).toBe("80");
  });
});

describe("manual sync", () => {
  function syncControl(wrapper: VueWrapper) {
    return wrapper.find(".sync-control");
  }

  async function activate(wrapper: VueWrapper) {
    await syncControl(wrapper).trigger("click");
    await flush();
  }

  it("sends no sync command on its own, configured or not", async () => {
    await mountApp({ entries: 5, sync: { outcome: "synced" } });

    expect(backend.countCalls("sync_now")).toBe(0);
    // Reading the connection is what decides whether to paint a control; it is
    // not a sync.
    expect(backend.countCalls("sync_state")).toBeGreaterThan(0);
  });

  it("does not sync when the window regains focus", async () => {
    await mountApp({ entries: 5, sync: { outcome: "synced" } });
    const before = backend.countCalls("sync_now");

    window.dispatchEvent(new Event("focus"));
    await flush();

    expect(backend.countCalls("sync_now")).toBe(before);
  });

  it("does not sync when the app becomes visible again", async () => {
    await mountApp({ entries: 5, sync: { outcome: "synced" } });
    const before = backend.countCalls("sync_now");

    document.dispatchEvent(new Event("visibilitychange"));
    await flush();

    expect(backend.countCalls("sync_now")).toBe(before);
  });

  it("offers a disabled control when no connection is configured", async () => {
    const wrapper = await mountApp({ entries: 5 });

    expect(syncControl(wrapper).exists()).toBe(true);
    expect(syncControl(wrapper).attributes("disabled")).toBeDefined();
    expect(syncControl(wrapper).attributes("title")).toContain("not configured");
  });

  it("offers the control in the list header once a connection exists", async () => {
    const wrapper = await mountApp({ entries: 5, sync: { outcome: "synced" } });

    expect(syncControl(wrapper).exists()).toBe(true);
    expect(syncControl(wrapper).attributes("title")).toBe("Sync now");
  });

  it("reports what the sync did where it was started", async () => {
    const wrapper = await mountApp({
      entries: 5,
      sync: { outcome: "synced", applied: false },
    });

    await activate(wrapper);

    expect(backend.countCalls("sync_now")).toBe(1);
    expect(wrapper.get(".sync-notice").text()).toContain("1 feed(s) added");
    expect(wrapper.findComponent(SettingsDialog).exists()).toBe(false);
  });

  it("reports a failure with its reason and keeps the view alone", async () => {
    const wrapper = await mountApp({
      entries: 5,
      sync: { outcome: "failed", detail: "cannot reach the server" },
    });

    const lists = backend.countCalls("list_entries");
    await activate(wrapper);

    expect(wrapper.get(".sync-notice").text()).toContain("cannot reach the server");
    expect(backend.countCalls("list_entries")).toBe(lists);
  });

  it("retires a successful report by itself and leaves a failure on screen", async () => {
    // Fake timers from the start: the report arms its window when it is
    // mounted, so a clock installed afterwards would control nothing.
    vi.useFakeTimers({ shouldAdvanceTime: true });

    const ok = await mountApp({ entries: 5, sync: { outcome: "synced" } });
    await activate(ok);
    expect(ok.find(".sync-notice").exists()).toBe(true);

    vi.advanceTimersByTime(NOTICE_LINGER_MS + 1);
    await nextTick();
    expect(ok.find(".sync-notice").exists()).toBe(false);

    const bad = await mountApp({
      entries: 5,
      sync: { outcome: "failed", detail: "cannot reach the server" },
    });
    await activate(bad);

    vi.advanceTimersByTime(NOTICE_LINGER_MS * 4);
    await nextTick();
    expect(bad.get(".sync-notice").text()).toContain("cannot reach the server");
  });

  it("refreshes the view after a sync that applied changes", async () => {
    const wrapper = await mountApp({ entries: 5, sync: { outcome: "synced" } });
    const lists = backend.countCalls("list_entries");

    await activate(wrapper);

    expect(backend.countCalls("list_entries")).toBeGreaterThan(lists);
  });

  it("leaves the view alone after a sync that changed nothing", async () => {
    const wrapper = await mountApp({
      entries: 5,
      sync: { outcome: "nothing_changed" },
    });
    const lists = backend.countCalls("list_entries");

    await activate(wrapper);

    expect(backend.countCalls("list_entries")).toBe(lists);
  });

  it("marks the control pending after an edit and clean after a sync", async () => {
    const wrapper = await mountApp({ entries: 5, sync: { outcome: "synced" } });
    expect(syncControl(wrapper).attributes("title")).toBe("Sync now");

    // A star is a library edit the server has not been given.
    await list(wrapper).vm.$emit("toggle-star", rows(wrapper)[0]);
    await flush();
    expect(syncControl(wrapper).attributes("title")).toContain(
      "Changes not yet uploaded",
    );

    await activate(wrapper);
    expect(syncControl(wrapper).attributes("title")).toBe("Sync now");
  });

  it("shows a download-only sync's changes without a restart", async () => {
    const wrapper = await mountApp({
      entries: 120,
      feeds: 1,
      view: "all",
      sync: { outcome: "nothing_changed", applied: true },
    });
    list(wrapper).vm.$emit("loadMore");
    await flush();
    expect(rows(wrapper)).toHaveLength(100);
    const before = {
      feeds: backend.countCalls("list_feeds"),
      folders: backend.countCalls("list_folders"),
      counts: backend.countCalls("entry_counts"),
      rows: backend.countCalls("list_entries"),
    };

    // The document brought a subscription this installation had never fetched.
    backend.feeds.push({
      id: 2,
      url: "https://f2.example/feed",
      title: "From the other installation",
      site_url: null,
      last_fetched_at: null,
      folder_id: null,
      min_interval_minutes: 60,
      icon_url: null,
      is_paused: false,
      max_entries_per_fetch: null,
      unread_count: 0,
    });
    await activate(wrapper);

    const sidebar = wrapper.findComponent(Sidebar);
    expect(
      (sidebar.props("feeds") as { url: string }[]).map((f) => f.url),
      "the sidebar lists the synced subscription without a restart",
    ).toContain("https://f2.example/feed");
    expect(backend.countCalls("list_feeds")).toBeGreaterThan(before.feeds);
    expect(backend.countCalls("list_folders")).toBeGreaterThan(before.folders);
    expect(backend.countCalls("entry_counts")).toBeGreaterThan(before.counts);
    expect(backend.countCalls("list_entries")).toBeGreaterThan(before.rows);
    expect(rows(wrapper), "the loaded window is kept").toHaveLength(100);
    expect(list(wrapper).props("hasMore"), "the reader's place is kept").toBe(true);
    expect(list(wrapper).props("view"), "the filter is kept").toBe("all");
    expect(sidebar.props("selection"), "the selection is kept").toEqual({ kind: "all" });
  });
});

describe("the row's action menu", () => {
  /** The row menu App builds, independent of which presentation drew it. */
  async function openMenu(
    wrapper: VueWrapper,
    index = 2,
  ): Promise<VueWrapper> {
    const entry = rows(wrapper)[index];
    list(wrapper).vm.$emit("contextMenu", entry, index);
    await flush();
    return wrapper.findComponent(TouchMenu);
  }

  function labels(menu: VueWrapper): string[] {
    return menu.findAll(".touch-menu-item").map((item) => item.text());
  }

  it("offers the row's actions in one order", async () => {
    const wrapper = await mountApp({ entries: 6, feeds: 1 });

    const menu = await openMenu(wrapper);

    expect(labels(menu)).toEqual([
      "Star entry",
      "Fetch full text",
      "Mark 2 entries above read",
      "Edit feed\u2026",
      "Delete feed",
    ]);
  });

  it("omits the batch item when nothing above the row is unread", async () => {
    const wrapper = await mountApp({ entries: 6, feeds: 1 });

    const menu = await openMenu(wrapper, 0);

    expect(labels(menu)).toEqual([
      "Star entry",
      "Fetch full text",
      "Edit feed\u2026",
      "Delete feed",
    ]);
  });

  it("offers no batch item on the starred shelf", async () => {
    const wrapper = await mountApp({ entries: 6, feeds: 1 });
    // Two starred entries, so the second row's menu would have one unread row
    // above it if the shelf were a triage list — which it is not.
    list(wrapper).vm.$emit("toggleStar", rows(wrapper)[1]);
    await flush();
    list(wrapper).vm.$emit("toggleStar", rows(wrapper)[2]);
    await flush();
    wrapper.findComponent(Sidebar).vm.$emit("select", { kind: "starred" });
    await flush();

    const menu = await openMenu(wrapper, 1);

    expect(labels(menu).some((label) => label.startsWith("Mark"))).toBe(false);
    expect(labels(menu)).toContain("Delete feed");
  });

  it("edits the feed of the row it was opened on", async () => {
    const wrapper = await mountApp({ entries: 6, feeds: 2 });
    // The list shows every feed, so the row's feed is not the selection's.
    const index = rows(wrapper).findIndex((row) => row.feed_id === 2);
    expect(index, "the page holds rows from the second feed").toBeGreaterThan(-1);

    const menu = await openMenu(wrapper, index);
    const edit = menu
      .findAll(".touch-menu-item")
      .find((item) => item.text().startsWith("Edit feed"));
    await edit!.trigger("click");
    await flush();

    const dialog = wrapper.findComponent(FeedEditDialog);
    expect(dialog.exists(), "the edit dialog is what the item opens").toBe(true);
    expect((dialog.props("feed") as { id: number }).id).toBe(2);
  });

  it("deletes the row's feed once the reader confirms", async () => {
    const wrapper = await mountApp({ entries: 6, feeds: 2 });
    const index = rows(wrapper).findIndex((row) => row.feed_id === 2);
    const menu = await openMenu(wrapper, index);
    const remove = menu
      .findAll(".touch-menu-item")
      .find((item) => item.text() === "Delete feed");

    await remove!.trigger("click");
    await flush();

    // One question, asked once, naming the feed the row came from.
    expect(dialog.confirm).toHaveBeenCalledTimes(1);
    const asked = dialog.confirm.mock.calls as unknown as [string][];
    expect(asked[0][0]).toContain("Feed 2");
    expect(
      backend.entries.some((e) => e.feed_id === 2),
      "the feed's stored entries went with it",
    ).toBe(false);
  });

  it("deletes nothing when the reader declines the confirmation", async () => {
    const wrapper = await mountApp({ entries: 6, feeds: 2 });
    const index = rows(wrapper).findIndex((row) => row.feed_id === 2);
    const menu = await openMenu(wrapper, index);
    const remove = menu
      .findAll(".touch-menu-item")
      .find((item) => item.text() === "Delete feed");

    dialog.confirm.mockResolvedValueOnce(false);
    await remove!.trigger("click");
    await flush();

    expect(dialog.confirm).toHaveBeenCalledTimes(1);
    expect(backend.entries.some((e) => e.feed_id === 2)).toBe(true);
    expect(
      rows(wrapper).some((row) => row.feed_id === 2),
      "the list still shows the feed's rows",
    ).toBe(true);
  });

  it("falls back to All entries when the listed feed is removed from a row", async () => {
    const wrapper = await mountApp({ entries: 6, feeds: 2 });
    wrapper.findComponent(Sidebar).vm.$emit("select", { kind: "feed", id: 2 });
    await flush();
    const menu = await openMenu(wrapper, 0);
    const remove = menu
      .findAll(".touch-menu-item")
      .find((item) => item.text() === "Delete feed");

    await remove!.trigger("click");
    await flush();

    expect(wrapper.findComponent(Sidebar).props("selection")).toEqual({
      kind: "all",
    });
  });

  it("leaves a live undo offer alone when a feed is deleted", async () => {
    const wrapper = await mountApp({ entries: 6, feeds: 2 });
    // Inside one feed, so the batch leaves its rows in place rather than
    // refilling an unread list.
    wrapper.findComponent(Sidebar).vm.$emit("select", { kind: "feed", id: 2 });
    await flush();
    // The All tab inside the feed, so the marked rows keep their place instead
    // of an unread list refilling.
    list(wrapper).vm.$emit("setView", "all");
    await flush();
    await wrapper.get(".mark-rendered").trigger("click");
    await flush();
    expect(wrapper.findComponent(UndoBar).exists()).toBe(true);

    const menu = await openMenu(wrapper, 0);
    await menu
      .findAll(".touch-menu-item")
      .find((item) => item.text() === "Delete feed")!
      .trigger("click");
    await flush();

    // Removing a feed deletes entries the offer was going to un-read; undoing
    // it must not fail, and must not withdraw the offer the reader can see.
    expect(wrapper.findComponent(UndoBar).exists()).toBe(true);
    await wrapper.get(".undo-action").trigger("click");
    await flush();
    expect(wrapper.find(".global-error").exists()).toBe(false);
  });

  it("offers no feed actions for a row whose feed is gone", async () => {
    const wrapper = await mountApp({ entries: 6, feeds: 1 });
    const orphan = { ...rows(wrapper)[2], feed_id: 999 };

    list(wrapper).vm.$emit("contextMenu", orphan, 2);
    await flush();

    expect(labels(wrapper.findComponent(TouchMenu))).toEqual([
      "Star entry",
      "Fetch full text",
      "Mark 2 entries above read",
    ]);
  });
});

describe("unstarring inside the Starred view", () => {
  /** Enter the Starred view with every fourth entry starred. */
  async function mountStarred(): Promise<VueWrapper> {
    const wrapper = await mountApp({ entries: 120, feeds: 1 });
    backend.entries.forEach((e, i) => {
      e.is_starred = i % 4 === 0;
    });
    wrapper.findComponent(Sidebar).vm.$emit("select", { kind: "starred" });
    await flush();
    return wrapper;
  }

  it("clears the star in place without refetching the list", async () => {
    const wrapper = await mountStarred();
    const pageIds = rows(wrapper).map((r) => r.id);
    const totalBefore = list(wrapper).props("total");
    expect(totalBefore, "a quarter of 120 are starred").toBe(30);
    const listsBefore = backend.countCalls("list_entries");

    list(wrapper).vm.$emit("toggleStar", rows(wrapper)[1]);
    await flush();

    expect(rows(wrapper).map((r) => r.id)).toEqual(pageIds);
    expect(backend.countCalls("list_entries")).toBe(listsBefore);
    expect(rowById(wrapper, pageIds[1]).is_starred).toBe(false);
    expect(list(wrapper).props("total")).toBe(totalBefore - 1);
    expect(wrapper.findComponent(Sidebar).props("starredCount")).toBe(
      totalBefore - 1,
    );
  });

  it("counts a re-star of a lingering row back without refetching", async () => {
    const wrapper = await mountStarred();
    const pageIds = rows(wrapper).map((r) => r.id);
    const totalBefore = list(wrapper).props("total");
    const listsBefore = backend.countCalls("list_entries");

    // The unstarred row lingers, so the star can come right back on it.
    list(wrapper).vm.$emit("toggleStar", rows(wrapper)[1]);
    await flush();
    list(wrapper).vm.$emit("toggleStar", rowById(wrapper, pageIds[1]));
    await flush();

    expect(rowById(wrapper, pageIds[1]).is_starred).toBe(true);
    expect(rows(wrapper).map((r) => r.id)).toEqual(pageIds);
    expect(backend.countCalls("list_entries")).toBe(listsBefore);
    expect(list(wrapper).props("total")).toBe(totalBefore);
    expect(wrapper.findComponent(Sidebar).props("starredCount")).toBe(totalBefore);
  });
});

describe("the retention schedule", () => {
  afterEach(() => {
    vi.useRealTimers();
  });

  it("runs the cleanup on the refresh schedule's tick", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    await mountApp({ refreshEnabled: true });

    await vi.advanceTimersByTimeAsync(30_000);

    expect(
      backend.calls.some((c) => c.cmd === "prune_now"),
      "one tick of the schedule is one cleanup run",
    ).toBe(true);
  });

  it("applies a narrowed window at the next tick, after the setting lands", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    await mountApp({ refreshEnabled: true });

    await saveRetention("days90");
    await vi.advanceTimersByTimeAsync(30_000);

    const cmds = backend.calls.map((c) => c.cmd);
    expect(cmds).toContain("save_retention");
    expect(
      cmds.indexOf("prune_now"),
      "the tick runs after the choice is saved; Rust reads the window fresh per batch",
    ).toBeGreaterThan(cmds.indexOf("save_retention"));
  });

  it("leaves the cleanup alone while automatic updating is off", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    await mountApp();

    await vi.advanceTimersByTimeAsync(60_000);

    expect(backend.calls.some((c) => c.cmd === "prune_now")).toBe(false);
  });
});

function newerEntry(
  id: number,
  feedId = 1,
  sort = "2026-01-01T03:00:00+00:00",
): StoredEntry {
  return {
    id,
    feed_id: feedId,
    title: `Entry ${id}`,
    link: `https://example.test/${id}`,
    content_html: `<p>Body ${id}</p>`,
    excerpt: `Body ${id}`,
    image_url: null,
    published_at: sort,
    sort_key: sort,
    is_read: false,
    is_starred: false,
  };
}

describe("an automatic run and the loaded rows", () => {
  it("leaves the loaded rows alone while the counts catch up", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const wrapper = await mountApp({ entries: 150, feeds: 1, refreshEnabled: true });
    const loaded = rows(wrapper);
    expect(loaded, "100 of 150 start unread; one batch is 50").toHaveLength(50);
    // The reader has read every row on screen — re-querying the unread view
    // now would drop all of them from under the scroll position.
    for (const row of loaded) {
      const stored = backend.entries.find((e) => e.id === row.id);
      if (stored) stored.is_read = true;
    }
    // Opening an entry marks the reader as reading: arrivals must not move
    // the rows behind it. The entry opens as read already, so opening it
    // writes no counts of its own.
    list(wrapper).vm.$emit("select", rows(wrapper)[0]);
    await flush();
    expect(pane(wrapper).props("entry")?.id).toBe(rows(wrapper)[0].id);

    const before = {
      rows: rows(wrapper).map((r) => r.id),
      lists: listCalls().length,
      gets: backend.countCalls("get_entry"),
      hasMore: list(wrapper).props("hasMore"),
      total: list(wrapper).props("total"),
      badge: wrapper.findComponent(Sidebar).props("unreadCount"),
    };
    expect(before.total, "the figure has not caught up with the reads yet").toBe(100);
    expect(before.hasMore).toBe(true);

    // The scheduled fetch stores one more entry for this scope.
    backend.entries.push(newerEntry(151));
    backend.defaultRefresh = { new_entries: 1 };

    await vi.advanceTimersByTimeAsync(30_000);
    await vi.advanceTimersByTimeAsync(250);
    await flush();

    expect(rows(wrapper).map((r) => r.id), "not one row moves").toEqual(before.rows);
    expect(listCalls().length, "the window is not re-queried").toBe(before.lists);
    expect(backend.countCalls("get_entry"), "the open entry is not re-read").toBe(before.gets);
    expect(list(wrapper).props("hasMore")).toBe(before.hasMore);
    // The figures describe the scope, not the loaded rows, so they advance:
    // 50 unread left below the window, plus the one the run stored.
    expect(list(wrapper).props("total")).toBe(51);
    expect(wrapper.findComponent(Sidebar).props("unreadCount")).toBe(51);
  });

  it("loads the first batch when the list holds nothing", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const wrapper = await mountApp({ entries: 0, feeds: 1, refreshEnabled: true });
    expect(rows(wrapper)).toHaveLength(0);

    backend.entries.push(newerEntry(1));
    backend.defaultRefresh = { new_entries: 1 };

    await vi.advanceTimersByTimeAsync(30_000);
    await vi.advanceTimersByTimeAsync(250);
    await flush();

    expect(rows(wrapper), "an empty list has nothing to disturb").toHaveLength(1);
    expect(list(wrapper).props("total")).toBe(1);
  });

  it("merges the first arrival and leaves later ones to the counts", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const wrapper = await mountApp({ entries: 120, feeds: 2, view: "all" });
    const loaded = rows(wrapper).map((r) => r.id);
    expect(loaded).toHaveLength(50);

    backend.refreshAnswers.set(1, { new_entries: 1 });
    backend.refreshAnswers.set(2, { new_entries: 1 });
    // The runner dispatches feed 1 first; holding it lets feed 2 answer first
    // and be this run's first arrival.
    const gate = backend.holdNext("refresh_feed");
    backend.entries.push(newerEntry(121, 2));

    list(wrapper).vm.$emit("refreshAll");
    await flush();

    // Feed 2 answered with a new entry: it is readable at once, while feed 1
    // is still in flight.
    expect(rows(wrapper).map((r) => r.id)[0]).toBe(121);
    expect(rows(wrapper)).toHaveLength(loaded.length + 1);

    // The second feed arrives later with its own new entry: counts move, rows
    // do not.
    backend.entries.push(newerEntry(122, 1));
    gate.release();
    await vi.advanceTimersByTimeAsync(250);
    await flush();

    expect(rows(wrapper).map((r) => r.id)).not.toContain(122);
    expect(list(wrapper).props("total")).toBe(122);
    expect(wrapper.findComponent(Sidebar).props("unreadCount")).toBe(80 + 2);

    // An explicit refresh at the top shows what arrived since.
    list(wrapper).vm.$emit("refreshAll");
    await flush();
    expect(rows(wrapper).map((r) => r.id).slice(0, 2)).toEqual([122, 121]);
  });

  it("does not re-query the list when a reader joins a scheduled run", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const wrapper = await mountApp({ entries: 150, feeds: 1, refreshEnabled: true });
    const gate = backend.holdNext("refresh_feed");

    await vi.advanceTimersByTimeAsync(30_000); // the schedule's run starts...
    list(wrapper).vm.$emit("refreshAll"); // ...and the reader joins it
    await flush();
    const listsBefore = listCalls().length;

    gate.release();
    await vi.advanceTimersByTimeAsync(250);
    await flush();

    expect(listCalls().length, "the run does not re-query the list").toBe(listsBefore);
  });

  it("does not re-query the list when the schedule joins a run the reader started", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const wrapper = await mountApp({ entries: 150, feeds: 1, refreshEnabled: true });
    const gate = backend.holdNext("refresh_feed");

    list(wrapper).vm.$emit("refreshAll"); // the reader's run starts...
    await flush();
    const listsBefore = listCalls().length;

    await vi.advanceTimersByTimeAsync(30_000); // ...and the schedule joins it
    gate.release();
    await vi.advanceTimersByTimeAsync(250);
    await flush();

    expect(listCalls().length, "the merged run still does not re-query").toBe(listsBefore);
  });

  it("keeps a read row in the window on a refresh, and only navigation drops it", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const wrapper = await mountApp({ entries: 60, feeds: 1 });
    const loaded = rows(wrapper);
    expect(loaded, "40 of 60 start unread").toHaveLength(40);
    for (const row of loaded) {
      const stored = backend.entries.find((e) => e.id === row.id);
      if (stored) stored.is_read = true;
    }
    const listsBefore = listCalls().length;

    list(wrapper).vm.$emit("refreshAll");
    await vi.advanceTimersByTimeAsync(250);
    await flush();

    expect(listCalls().length, "the refresh does not re-query").toBe(listsBefore);
    expect(rows(wrapper), "the loaded rows stay, read ones included").toHaveLength(40);
    expect(list(wrapper).props("total"), "the count follows the reads").toBe(0);

    // Changing the view starts over, where the filter applies to every row.
    list(wrapper).vm.$emit("setView", "all");
    await flush();
    list(wrapper).vm.$emit("setView", "unread");
    await flush();
    expect(rows(wrapper), "the filter applies again on a fresh read").toHaveLength(0);
  });
});

describe("the list's total unread count", () => {
  it("follows arrivals and reads without changing the loaded rows", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const wrapper = await mountApp({ entries: 60, feeds: 1 });
    expect(list(wrapper).props("unreadTotal")).toBe(40);
    const loaded = rows(wrapper).map((r) => r.id);
    expect(loaded).toHaveLength(40);

    // Opening a row marks it read: the figure drops, the row stays loaded.
    list(wrapper).vm.$emit("select", rows(wrapper)[0]);
    await flush();
    expect(list(wrapper).props("unreadTotal")).toBe(39);
    expect(rows(wrapper).map((r) => r.id)).toEqual(loaded);

    // A background arrival raises it while the reader is reading, with no row
    // moving.
    backend.entries.push(newerEntry(61));
    backend.defaultRefresh = { new_entries: 1 };
    list(wrapper).vm.$emit("refreshAll");
    await vi.advanceTimersByTimeAsync(250);
    await flush();
    expect(list(wrapper).props("unreadTotal")).toBe(40);
    expect(rows(wrapper).map((r) => r.id)).toEqual(loaded);

    // Reading everything clears it.
    const trigger = wrapper
      .findAll(".row-menu-trigger")
      .find((b) => b.attributes("title") === "All entries actions");
    if (!trigger) throw new Error("the All entries row has no menu");
    await trigger.trigger("click");
    clickMenuItemStartingWith("Mark all as read");
    await vi.advanceTimersByTimeAsync(250);
    await flush();
    expect(list(wrapper).props("unreadTotal")).toBe(0);
  });
});

/* --- Reloading a list the reader is not at the top of -------------------- */

describe("a refresh away from the top of the list", () => {
  /** Put the list where a reader who has paged down would be, and report the
   *  scroll the browser would report. jsdom lays nothing out, so the position
   *  is set on the scroll port itself and the scroll event that follows is
   *  the one it would fire. */
  async function scrollListTo(wrapper: VueWrapper, top: number): Promise<void> {
    const box = wrapper.get(".entries").element;
    Object.defineProperty(box, "scrollTop", {
      configurable: true,
      get: () => top,
    });
    box.dispatchEvent(new Event("scroll"));
    await flush();
  }

  it("keeps the loaded window when an entry arrives above it", async () => {
    const wrapper = await mountApp({ entries: 120, feeds: 1, view: "all" });
    const loaded = rows(wrapper).map((r) => r.id);
    expect(loaded).toHaveLength(50);

    await scrollListTo(wrapper, 500);
    backend.entries.push(newerEntry(121));
    backend.defaultRefresh = { new_entries: 1 };

    list(wrapper).vm.$emit("refreshAll");
    await flush();

    expect(
      rows(wrapper).map((r) => r.id),
      "nothing is inserted above what is being read, and nothing drops off the end",
    ).toEqual(loaded);
    expect(
      backend.countCalls("list_window"),
      "the window is not re-read either",
    ).toBe(0);
  });

  it("loads what arrived once the reader is back at the top", async () => {
    const wrapper = await mountApp({ entries: 120, feeds: 1, view: "all" });
    const loaded = rows(wrapper).map((r) => r.id);

    await scrollListTo(wrapper, 500);
    backend.entries.push(newerEntry(121));
    backend.defaultRefresh = { new_entries: 1 };
    list(wrapper).vm.$emit("refreshAll");
    await flush();
    expect(rows(wrapper).map((r) => r.id)).toEqual(loaded);

    // The reader scrolls back up: this is the moment the entry stored while
    // they were deep can be shown, and it must be shown, not stranded.
    await scrollListTo(wrapper, 0);

    expect(rows(wrapper).map((r) => r.id)).toEqual([121, ...loaded]);
    expect(list(wrapper).props("hasMore")).toBe(true);
  });

  it("still shows what arrived when the reader refreshes at the top", async () => {
    const wrapper = await mountApp({ entries: 120, feeds: 1, view: "all" });
    backend.entries.push(newerEntry(121));
    backend.defaultRefresh = { new_entries: 1 };

    list(wrapper).vm.$emit("refreshAll");
    await flush();

    expect(
      rows(wrapper).map((r) => r.id),
      "at the top of the list, a refresh is the reader asking for what arrived",
    ).toEqual([121, ...Array.from({ length: 50 }, (_, i) => 120 - i)]);
    expect(backend.countCalls("list_window")).toBe(0);
  });

  it("loads arrivals that span more than one batch when the reader returns", async () => {
    const wrapper = await mountApp({ entries: 120, feeds: 1, view: "all" });
    const loaded = rows(wrapper).map((r) => r.id);

    await scrollListTo(wrapper, 500);
    // Sixty arrivals: more than one batch, so stopping after the first would
    // leave a hole between them and the window.
    for (let id = 121; id <= 180; id++) backend.entries.push(newerEntry(id));
    backend.defaultRefresh = { new_entries: 60 };
    list(wrapper).vm.$emit("refreshAll");
    await flush();
    expect(rows(wrapper).map((r) => r.id)).toEqual(loaded);

    await scrollListTo(wrapper, 0);

    const ids = rows(wrapper).map((r) => r.id);
    expect(ids).toHaveLength(110);
    expect(ids.slice(0, 60), "newest first, in order").toEqual(
      Array.from({ length: 60 }, (_, i) => 180 - i),
    );
    expect(ids.slice(60), "straight into the window, no gap").toEqual(loaded);
  });

  it("moves nothing when the reader returns to the top with nothing newer", async () => {
    const wrapper = await mountApp({ entries: 120, feeds: 1, view: "all" });
    const loaded = rows(wrapper).map((r) => r.id);
    expect(loaded).toHaveLength(50);

    await scrollListTo(wrapper, 500);
    list(wrapper).vm.$emit("refreshAll");
    await flush();
    expect(rows(wrapper).map((r) => r.id)).toEqual(loaded);

    // Every response carries one row beyond the page as its `hasMore` probe:
    // that row sits directly below the window, and must not be read as one
    // that arrived above it.
    await scrollListTo(wrapper, 0);

    expect(rows(wrapper).map((r) => r.id)).toEqual(loaded);
  });

  it("keeps a read row in the window and inserts nothing from above when deep", async () => {
    const wrapper = await mountApp({ entries: 120, feeds: 1 });
    const loaded = rows(wrapper).map((r) => r.id);
    expect(loaded, "the unread view is what opens").toHaveLength(50);

    await scrollListTo(wrapper, 500);
    backend.entries.push(newerEntry(121));
    // The reader reads the row the window starts at while they are deep in
    // the list: it no longer belongs to this view, but stays where it was.
    backend.entries.find((e) => e.id === loaded[0])!.is_read = true;

    list(wrapper).vm.$emit("refreshAll");
    await flush();

    const after = rows(wrapper).map((r) => r.id);
    expect(after, "the window keeps its depth").toEqual(loaded);
    expect(after, "and nothing arrives from above").not.toContain(121);
  });
});

/* --- The empty list ------------------------------------------------------- */

/**
 * What an empty column means is not the list's to decide: it depends on the
 * library's own facts, which arrive with the counts, and the message and the
 * single action follow from them.
 */
describe("the empty list", () => {
  it("names a library with no subscriptions and offers the way to add one", async () => {
    const wrapper = await mountApp({ entries: 0, feeds: 0 });

    expect(wrapper.get(".empty-title").text()).toBe("No subscriptions yet");
    expect(wrapper.get(".empty-action").text()).toContain("Add a feed");

    await wrapper.get(".empty-action").trigger("click");
    expect(wrapper.findComponent(SettingsDialog).exists()).toBe(true);
  });

  it("asks for a check when a subscription holds no articles yet", async () => {
    const wrapper = await mountApp({ entries: 0, feeds: 1 });

    // The unread view is empty, but nothing has been read either: widening the
    // filter would show the same emptiness, so the answer is to fetch.
    expect(wrapper.get(".empty-title").text()).toBe("Nothing here yet");
    expect(wrapper.get(".empty-action").text()).toContain(
      "Check for new articles",
    );

    await wrapper.get(".empty-action").trigger("click");
    expect(backend.countCalls("refresh_feed")).toBe(1);
  });
});

/* --- Library search ------------------------------------------------------- */

/** Put the folder with one feed in the library and select it, leaving the
 *  list on the unread filter the app opens with. */
async function selectUnreadFolder(wrapper: VueWrapper): Promise<void> {
  backend.folders.push({ id: 1, name: "Tech", unread_count: 0, feeds: [] });
  backend.feeds[0].folder_id = 1;
  wrapper.findComponent(Sidebar).vm.$emit("select", { kind: "folder", id: 1 });
  await flush();
}

/** Type a query into the open search row and let the debounce elapse. */
async function typeQuery(wrapper: VueWrapper, query: string): Promise<void> {
  await wrapper.get(".search-input").setValue(query);
  await vi.advanceTimersByTimeAsync(200);
  await flush();
}

function searchScopes(): EntryScope[] {
  return backend.calls
    .filter((c) => c.cmd === "list_entries")
    .map((c) => c.args.scope as EntryScope)
    .filter((scope) => scope.kind === "search");
}

describe("library search", () => {
  it("searches the whole library from a folder's unread view, read entries included", async () => {
    const wrapper = await mountApp({ entries: 30, feeds: 2 });
    await selectUnreadFolder(wrapper);
    expect(list(wrapper).props("view")).toBe("unread");

    vi.useFakeTimers({ shouldAdvanceTime: true });
    await wrapper.get(".search-toggle").trigger("click");
    await typeQuery(wrapper, "Entry 3");

    // Entry 3 is read and belongs to the other feed; a search covers the whole
    // library and sits above the unread filter. ("3" is a substring, so 13 and
    // 23 match too.)
    expect(rows(wrapper).map((r) => r.id)).toEqual([30, 23, 13, 3]);
    expect(list(wrapper).props("view")).toBe("all");
    expect(list(wrapper).props("unreadFilterAvailable")).toBe(false);
    expect(list(wrapper).props("activeQuery")).toBe("Entry 3");
    expect(
      wrapper.findComponent(Sidebar).props("selection"),
    ).toEqual({ kind: "search" });
    const scopes = searchScopes();
    expect(scopes[scopes.length - 1]).toEqual({
      kind: "search",
      query: "Entry 3",
    });
    // No sidebar row looks selected while the search replaces the selection.
    expect(wrapper.findComponent(Sidebar).findAll(".active")).toHaveLength(0);
  });

  it("does not search on a whitespace-only query", async () => {
    const wrapper = await mountApp({ entries: 30, feeds: 1 });
    vi.useFakeTimers({ shouldAdvanceTime: true });
    await wrapper.get(".search-toggle").trigger("click");
    await typeQuery(wrapper, "   ");

    expect(backend.countCalls("search_feeds")).toBe(0);
    expect(searchScopes()).toHaveLength(0);
    expect(list(wrapper).props("activeQuery")).toBe("");
    expect(wrapper.findComponent(Sidebar).props("selection")).toEqual({
      kind: "all",
    });
  });

  it("returns to the folder and the unread filter it left when the query is cleared", async () => {
    const wrapper = await mountApp({ entries: 30, feeds: 2 });
    await selectUnreadFolder(wrapper);

    vi.useFakeTimers({ shouldAdvanceTime: true });
    await wrapper.get(".search-toggle").trigger("click");
    await typeQuery(wrapper, "Entry 3");
    expect(rows(wrapper).map((r) => r.id)).toEqual([30, 23, 13, 3]);

    await wrapper.get(".search-clear").trigger("click");
    await flush();

    expect(wrapper.find(".search-row").exists()).toBe(false);
    expect(
      wrapper.findComponent(Sidebar).props("selection"),
    ).toEqual({ kind: "folder", id: 1 });
    expect(list(wrapper).props("view")).toBe("unread");
    expect(list(wrapper).props("activeQuery")).toBe("");
    // The folder's unread entries of its feed: every odd id except the read
    // multiples of three — no read row that only the search found.
    expect(rows(wrapper).map((r) => r.id)).toEqual([
      29, 25, 23, 19, 17, 13, 11, 7, 5, 1,
    ]);
  });

  it("offers a matching subscription above the entries and opens its feed", async () => {
    const wrapper = await mountApp({ entries: 30, feeds: 2 });
    vi.useFakeTimers({ shouldAdvanceTime: true });
    await wrapper.get(".search-toggle").trigger("click");
    await typeQuery(wrapper, "f2.example");

    // The subscription matches by its URL; no stored entry matches.
    const match = wrapper.get(".feed-match");
    expect(match.text()).toContain("Feed 2");
    expect(match.text()).toContain("https://f2.example/feed");
    expect(wrapper.get(".empty-title").text()).toBe(
      'No matches for "f2.example"',
    );
    expect(wrapper.find(".empty-action").exists()).toBe(false);

    await match.trigger("click");
    await flush();

    expect(wrapper.find(".search-row").exists()).toBe(false);
    expect(
      wrapper.findComponent(Sidebar).props("selection"),
    ).toEqual({ kind: "feed", id: 2 });
    // The unread entries of feed 2, newest first.
    expect(rows(wrapper).map((r) => r.id)).toEqual([
      28, 26, 22, 20, 16, 14, 10, 8, 4, 2,
    ]);
  });

  it("ends the search and clears the query when a sidebar selection is made", async () => {
    const wrapper = await mountApp({ entries: 30, feeds: 2 });
    vi.useFakeTimers({ shouldAdvanceTime: true });
    await wrapper.get(".search-toggle").trigger("click");
    await typeQuery(wrapper, "Entry 3");
    expect(rows(wrapper).map((r) => r.id)).toEqual([30, 23, 13, 3]);

    wrapper.findComponent(Sidebar).vm.$emit("select", { kind: "feed", id: 1 });
    await flush();

    expect(
      wrapper.findComponent(Sidebar).props("selection"),
    ).toEqual({ kind: "feed", id: 1 });
    expect(wrapper.find(".search-row").exists()).toBe(false);
    expect(list(wrapper).props("activeQuery")).toBe("");

    // Reopening the row starts empty rather than resurrecting the query.
    await wrapper.get(".search-toggle").trigger("click");
    expect(
      (wrapper.get(".search-input").element as HTMLInputElement).value,
    ).toBe("");
  });

  it("returns to the Starred view when the search was started from it", async () => {
    const wrapper = await mountApp({ entries: 30, feeds: 2 });
    backend.entries.find((e) => e.id === 4)!.is_starred = true;
    await wrapper.get(".starred-toggle").trigger("click");
    await flush();
    expect(
      wrapper.findComponent(Sidebar).props("selection"),
    ).toEqual({ kind: "starred" });

    vi.useFakeTimers({ shouldAdvanceTime: true });
    await wrapper.get(".search-toggle").trigger("click");
    await typeQuery(wrapper, "Entry 3");
    expect(
      wrapper.findComponent(Sidebar).props("selection"),
    ).toEqual({ kind: "search" });

    // The toggle ends the search and closes the row.
    await wrapper.get(".search-toggle").trigger("click");
    await flush();

    expect(
      wrapper.findComponent(Sidebar).props("selection"),
    ).toEqual({ kind: "starred" });
    expect(wrapper.find(".search-row").exists()).toBe(false);
  });
});

/* --- The refresh log ------------------------------------------------------ */

describe("the refresh log", () => {
  it("opens from the sidebar and lists the attempts the backend recorded", async () => {
    const wrapper = await mountApp({ entries: 3, feeds: 1 });
    backend.refreshLog.push({
      id: 1,
      feed_id: 1,
      feed_title: "Feed 1",
      attempted_at: new Date(Date.now() - 60_000).toISOString(),
      ok: true,
      new_entries: 4,
      http_status: null,
      error: null,
    });

    const button = wrapper
      .findAll("button")
      .find((b) => b.text().includes("Refresh log"));
    expect(button, "the sidebar offers the entry").toBeTruthy();
    await button!.trigger("click");
    await flush();

    expect(wrapper.findComponent(RefreshLogDialog).exists()).toBe(true);
    const rows = document.body.querySelectorAll(".log-row");
    expect(rows).toHaveLength(1);
    expect(rows[0].textContent).toContain("Feed 1");
    expect(rows[0].textContent).toContain("+4 added");
  });

  it("closes on Escape without touching the selection or the list", async () => {
    const wrapper = await mountApp({ entries: 6, feeds: 1 });
    const before = rows(wrapper).map((r) => r.id);
    const selectedBefore = list(wrapper).props("selectedEntryId");

    const button = wrapper
      .findAll("button")
      .find((b) => b.text().includes("Refresh log"));
    await button!.trigger("click");
    await flush();
    expect(wrapper.findComponent(RefreshLogDialog).exists()).toBe(true);

    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }));
    await flush();

    expect(wrapper.findComponent(RefreshLogDialog).exists()).toBe(false);
    expect(rows(wrapper).map((r) => r.id)).toEqual(before);
    expect(list(wrapper).props("selectedEntryId")).toBe(selectedBefore);
  });

  it("shows no error mark or notice when a refresh fails, while the log records it", async () => {
    const wrapper = await mountApp({ entries: 2, feeds: 1 });
    backend.refreshAnswers.set(1, {
      error: "HTTP 429: slow down",
      http_status: 429,
    });

    wrapper.findComponent(Sidebar).vm.$emit("refreshOne", 1, true);
    await flush();

    expect(backend.countCalls("refresh_feed")).toBe(1);
    expect(wrapper.find(".error-dot").exists()).toBe(false);
    expect(document.body.textContent).not.toContain("slow down");
    expect(backend.refreshLog).toHaveLength(1);
    expect(backend.refreshLog[0].ok).toBe(false);
    expect(backend.refreshLog[0].error).toBe("HTTP 429: slow down");
  });
});

describe("manual full-text fetch", () => {
  async function openPaneMenu(wrapper: VueWrapper): Promise<VueWrapper> {
    await pane(wrapper).get(".menu-toggle").trigger("click");
    await flush();
    return wrapper.findComponent(TouchMenu);
  }

  async function openRowMenu(
    wrapper: VueWrapper,
    index: number,
  ): Promise<VueWrapper> {
    list(wrapper).vm.$emit("contextMenu", rows(wrapper)[index], index);
    await flush();
    return wrapper.findComponent(TouchMenu);
  }

  function labels(menu: VueWrapper): string[] {
    return menu.findAll(".touch-menu-item").map((item) => item.text());
  }

  function itemLabelled(menu: VueWrapper, label: string) {
    const item = menu
      .findAll(".touch-menu-item")
      .find((candidate) => candidate.text() === label);
    if (!item) {
      throw new Error(`no menu item ${label}; menu offers ${labels(menu)}`);
    }
    return item;
  }

  it("offers the action in both menus in order, only for http(s) links", async () => {
    const wrapper = await mountApp({ entries: 6, feeds: 1, view: "all" });

    let menu = await openRowMenu(wrapper, 2);
    expect(labels(menu)).toEqual([
      "Star entry",
      "Fetch full text",
      "Edit feed\u2026",
      "Delete feed",
    ]);
    menu.vm.$emit("close");
    await flush();

    // A row whose entry has no http(s) link offers no fetch item.
    rows(wrapper)[2].link = "mailto:reader@example.test";
    menu = await openRowMenu(wrapper, 2);
    expect(labels(menu)).toEqual([
      "Star entry",
      "Edit feed\u2026",
      "Delete feed",
    ]);
    menu.vm.$emit("close");
    await flush();

    await wrapper.findAll(".entry")[0].trigger("click");
    await flush();
    menu = await openPaneMenu(wrapper);
    expect(labels(menu)).toEqual([
      "Fetch full text",
      "Mark entry unread",
      "Previous entry",
      "Next entry",
      "Back to top",
    ]);
    menu.vm.$emit("close");
    await flush();

    // The same absence on the reading pane menu for an entry with no link.
    backend.entries.find((e) => e.id === rows(wrapper)[3].id)!.link = null;
    await wrapper.findAll(".entry")[3].trigger("click");
    await flush();
    menu = await openPaneMenu(wrapper);
    expect(labels(menu)).toEqual([
      "Mark entry unread",
      "Previous entry",
      "Next entry",
      "Back to top",
    ]);
  });

  it("fetches from the reading pane with progress, updates it, and reports success", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const wrapper = await mountApp({ entries: 6, feeds: 1, view: "all" });
    await wrapper.findAll(".entry")[1].trigger("click");
    await flush();
    const before = pane(wrapper).props("entry") as Entry;
    backend.fullTextBodies.set(before.id, "<p>Fetched article body</p>");
    const gate = backend.holdNext("fetch_entry_full_text");

    let menu = await openPaneMenu(wrapper);
    await itemLabelled(menu, "Fetch full text").trigger("click");
    await flush();

    expect(backend.countCalls("fetch_entry_full_text")).toBe(1);
    expect(wrapper.get(".full-text-notice").text()).toBe("Fetching full text\u2026");
    expect(
      (pane(wrapper).props("entry") as Entry).content_html,
      "the old body stays while the fetch runs",
    ).toBe(before.content_html);

    // While the fetch is in flight both menus show the item disabled and
    // labelled as fetching, and activating it again starts no second request.
    menu = await openPaneMenu(wrapper);
    const pending = itemLabelled(menu, "Fetching full text\u2026");
    expect(pending.attributes("disabled")).toBeDefined();
    menu.vm.$emit("select", "fetch-full-text");
    await flush();
    expect(backend.countCalls("fetch_entry_full_text")).toBe(1);

    gate.release();
    await flush();

    expect(wrapper.get(".full-text-notice").text()).toBe("Full text fetched");
    const after = pane(wrapper).props("entry") as Entry;
    expect(after.id).toBe(before.id);
    expect(after.content_html).toBe("<p>Fetched article body</p>");
    expect(wrapper.get(".content-html").text()).toBe("Fetched article body");
    expect(after.title).toBe(before.title);
    expect(after.excerpt).toBe(before.excerpt);
    expect(after.is_starred).toBe(before.is_starred);
    expect(after.is_read).toBe(before.is_read);

    // The success notice withdraws on its own after the standard window.
    // Exact expiry boundaries are covered in fullTextNotice.spec.ts under pure
    // fake timers.
    await vi.advanceTimersByTimeAsync(NOTICE_LINGER_MS / 4);
    expect(wrapper.find(".full-text-notice").exists()).toBe(true);
    await vi.advanceTimersByTimeAsync(NOTICE_LINGER_MS);
    expect(wrapper.find(".full-text-notice").exists()).toBe(false);
  });

  it("fetches from a row menu without opening or selecting that entry", async () => {
    const wrapper = await mountApp({ entries: 6, feeds: 1, view: "all" });
    await wrapper.findAll(".entry")[0].trigger("click");
    await flush();
    const selectedBefore = (pane(wrapper).props("entry") as Entry).id;
    const target = rows(wrapper)[2];
    const listBefore = rows(wrapper).map((r) => ({
      id: r.id,
      title: r.title,
      excerpt: r.excerpt,
      is_read: r.is_read,
      is_starred: r.is_starred,
    }));
    backend.fullTextBodies.set(target.id, "<p>Row menu full text</p>");

    const menu = await openRowMenu(wrapper, 2);
    await itemLabelled(menu, "Fetch full text").trigger("click");
    await flush();

    expect(
      backend.countCalls(
        "fetch_entry_full_text",
        (args) => args.entryId === target.id,
      ),
    ).toBe(1);
    expect(wrapper.get(".full-text-notice").text()).toBe("Full text fetched");
    expect((pane(wrapper).props("entry") as Entry).id).toBe(selectedBefore);
    expect(list(wrapper).props("selectedEntryId")).toBe(selectedBefore);
    expect(
      rows(wrapper).map((r) => ({
        id: r.id,
        title: r.title,
        excerpt: r.excerpt,
        is_read: r.is_read,
        is_starred: r.is_starred,
      })),
    ).toEqual(listBefore);

    // Opening the entry later shows the fetched body.
    await wrapper.findAll(".entry")[2].trigger("click");
    await flush();
    const opened = pane(wrapper).props("entry") as Entry;
    expect(opened.id).toBe(target.id);
    expect(opened.content_html).toBe("<p>Row menu full text</p>");
  });

  it("keeps the body and other state on failure, names the reason, and waits to be dismissed", async () => {
    const wrapper = await mountApp({ entries: 6, feeds: 1, view: "all" });
    await wrapper.findAll(".entry")[1].trigger("click");
    await flush();
    const before = pane(wrapper).props("entry") as Entry;
    const listBefore = rows(wrapper).map((r) => ({
      id: r.id,
      is_read: r.is_read,
      is_starred: r.is_starred,
    }));
    backend.fullTextError = "HTTP 404 Not Found: missing";

    let menu = await openPaneMenu(wrapper);
    await itemLabelled(menu, "Fetch full text").trigger("click");
    await flush();

    const notice = wrapper.get(".full-text-notice");
    expect(notice.text()).toContain("HTTP 404 Not Found: missing");
    const after = pane(wrapper).props("entry") as Entry;
    expect(after.content_html).toBe(before.content_html);
    expect(after.excerpt).toBe(before.excerpt);
    expect(after.is_read).toBe(before.is_read);
    expect(after.is_starred).toBe(before.is_starred);
    expect(
      rows(wrapper).map((r) => ({
        id: r.id,
        is_read: r.is_read,
        is_starred: r.is_starred,
      })),
    ).toEqual(listBefore);
    expect(backend.refreshLog, "not a refresh attempt").toEqual([]);

    await wrapper.get(".full-text-dismiss").trigger("click");
    expect(wrapper.find(".full-text-notice").exists()).toBe(false);

    // The in-flight state is gone: the item is offered and enabled again.
    menu = await openPaneMenu(wrapper);
    const available = itemLabelled(menu, "Fetch full text");
    expect(available.attributes("disabled")).toBeUndefined();
  });
});
