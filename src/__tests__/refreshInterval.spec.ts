import { enableAutoUnmount, mount, type VueWrapper } from "@vue/test-utils";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "../App.vue";
import FeedEditDialog from "../components/FeedEditDialog.vue";
import SettingsDialog from "../components/SettingsDialog.vue";
import Sidebar from "../components/Sidebar.vue";
import {
  FakeBackend,
  FakeIntersectionObserver,
  flush,
  stubScrollGeometry,
} from "./fakeBackend";
import type { Feed } from "../api";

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

vi.mock("@tauri-apps/plugin-dialog", () => ({
  message: async () => undefined,
  confirm: async () => true,
  open: async () => null,
  save: async () => null,
}));

vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: async () => undefined }));

class FakeMediaQueryList {
  matches: boolean;
  private listeners = new Set<() => void>();

  constructor(matches: boolean) {
    this.matches = matches;
  }

  addEventListener(_type: "change", listener: () => void) {
    this.listeners.add(listener);
  }

  removeEventListener(_type: "change", listener: () => void) {
    this.listeners.delete(listener);
  }
}

let media: FakeMediaQueryList;
let backend: FakeBackend;
let visibility: DocumentVisibilityState;

function setVisibility(next: DocumentVisibilityState) {
  visibility = next;
  document.dispatchEvent(new Event("visibilitychange"));
}

async function mountApp(
  options: { feeds?: number; lastFetchedAt?: string | null; interval?: number } = {},
): Promise<VueWrapper> {
  backend = new FakeBackend({ entries: 5, feeds: options.feeds ?? 2 });
  if (options.lastFetchedAt !== undefined) {
    for (const feed of backend.feeds) feed.last_fetched_at = options.lastFetchedAt;
  }
  if (options.interval !== undefined) {
    for (const feed of backend.feeds) feed.min_interval_minutes = options.interval;
  }
  harness.backend = backend;
  const wrapper = mount(App, { attachTo: document.body });
  await flush();
  return wrapper;
}

function calls(cmd: string) {
  return backend.calls.filter((c) => c.cmd === cmd);
}

// Every mounted app registers document-level listeners; leaving one alive
// would let a previous test's app answer this test's visibility events.
enableAutoUnmount(afterEach);

beforeEach(() => {
  FakeIntersectionObserver.reset();
  vi.stubGlobal("IntersectionObserver", FakeIntersectionObserver);
  stubScrollGeometry(false);
  // Wide layout: the one-pane layout refreshes by pulling instead and offers no
  // refresh-all control.
  media = new FakeMediaQueryList(false);
  vi.stubGlobal("matchMedia", () => media);
  visibility = "visible";
  Object.defineProperty(document, "visibilityState", {
    configurable: true,
    get: () => visibility,
  });
});

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  delete document.documentElement.dataset.layout;
  document.querySelectorAll(".notice-stack").forEach((node) => node.remove());
});

describe("arriving at the application", () => {
  /// Returning to the foreground used to be a refresh trigger of its own. It is
  /// not one any more: the timer picks up whatever went overdue, one period
  /// later, and arriving is not a reason to fetch anything by itself.
  it("fetches nothing on becoming visible", async () => {
    await mountApp({ lastFetchedAt: null });
    const before = calls("refresh_feed").length;

    setVisibility("hidden");
    setVisibility("visible");
    await flush();

    expect(calls("refresh_feed").length).toBe(before);
  });

  it("fetches nothing on becoming visible even after a long absence", async () => {
    await mountApp({ lastFetchedAt: null });
    const before = calls("refresh_feed").length;

    setVisibility("hidden");
    const started = Date.now();
    vi.spyOn(Date, "now").mockReturnValue(started + 6 * 60 * 60_000);
    setVisibility("visible");
    await flush();

    expect(calls("refresh_feed").length).toBe(before);
  });

  it("fetches nothing when the application is first opened", async () => {
    await mountApp({ lastFetchedAt: null });

    expect(calls("refresh_feed")).toHaveLength(0);
  });
});

describe("the timer", () => {
  /** Mount with automatic updating on and feeds that are already overdue. */
  async function mountUpdating(overrides: {
    lastFetchedAt?: string | null;
    interval?: number;
  } = {}) {
    backend = new FakeBackend({ entries: 5, feeds: 2 });
    backend.refreshSettings = { enabled: true };
    for (const feed of backend.feeds) {
      feed.last_fetched_at = overrides.lastFetchedAt ?? null;
      feed.min_interval_minutes = overrides.interval ?? 60;
    }
    harness.backend = backend;
    mount(App, { attachTo: document.body });
    await vi.advanceTimersByTimeAsync(0);
  }

  it("fetches a feed whose own interval has passed", async () => {
    vi.useFakeTimers();
    try {
      await mountUpdating({ lastFetchedAt: null });
      expect(calls("refresh_feed"), "nothing before the first tick").toHaveLength(0);

      await vi.advanceTimersByTimeAsync(60_000);

      expect(calls("refresh_feed")).toHaveLength(2);
    } finally {
      vi.useRealTimers();
    }
  });

  /// The timer has to be finer than the shortest interval, or a one-minute feed
  /// would be noticed as late as an hour-based one.
  it("picks up a feed whose minute has passed on the next tick", async () => {
    vi.useFakeTimers();
    try {
      const twoMinutesAgo = new Date(Date.now() - 2 * 60_000).toISOString();
      await mountUpdating({ lastFetchedAt: twoMinutesAgo, interval: 1 });
      expect(calls("refresh_feed"), "nothing before the first tick").toHaveLength(0);

      await vi.advanceTimersByTimeAsync(30_000);

      expect(calls("refresh_feed")).toHaveLength(2);
    } finally {
      vi.useRealTimers();
    }
  });

  it("leaves a feed inside its interval alone", async () => {
    vi.useFakeTimers();
    try {
      const tenMinutesAgo = new Date(Date.now() - 10 * 60_000).toISOString();
      await mountUpdating({ lastFetchedAt: tenMinutesAgo, interval: 60 });

      await vi.advanceTimersByTimeAsync(5 * 60_000);

      expect(calls("refresh_feed")).toHaveLength(0);
    } finally {
      vi.useRealTimers();
    }
  });

  it("waits out the interval of a slow feed", async () => {
    vi.useFakeTimers();
    try {
      const tenMinutesAgo = new Date(Date.now() - 10 * 60_000).toISOString();
      await mountUpdating({ lastFetchedAt: tenMinutesAgo, interval: 1440 });

      await vi.advanceTimersByTimeAsync(60 * 60_000);

      expect(calls("refresh_feed")).toHaveLength(0);
      // A day's worth of ticks does reach it.
      await vi.advanceTimersByTimeAsync(24 * 60 * 60_000);
      expect(calls("refresh_feed")).toHaveLength(2);
    } finally {
      vi.useRealTimers();
    }
  });

  it("does nothing while automatic updating is off", async () => {
    vi.useFakeTimers();
    try {
      backend = new FakeBackend({ entries: 5, feeds: 1 });
      backend.feeds[0].last_fetched_at = null;
      harness.backend = backend;
      mount(App, { attachTo: document.body });
      await vi.advanceTimersByTimeAsync(0);

      await vi.advanceTimersByTimeAsync(10 * 60_000);

      expect(calls("refresh_feed")).toHaveLength(0);
    } finally {
      vi.useRealTimers();
    }
  });

  /// The dialog stores the switch and the application runs the check, so a
  /// choice made there has to reach the timer without a restart.
  it("begins checking as soon as the switch is turned on", async () => {
    vi.useFakeTimers();
    try {
      backend = new FakeBackend({ entries: 5, feeds: 1 });
      backend.feeds[0].last_fetched_at = null;
      harness.backend = backend;
      const wrapper = mount(App, { attachTo: document.body });
      await vi.advanceTimersByTimeAsync(0);
      await vi.advanceTimersByTimeAsync(60_000);
      expect(calls("refresh_feed"), "off means off").toHaveLength(0);

      await wrapper.find(".settings-btn").trigger("click");
      await vi.advanceTimersByTimeAsync(0);
      expect(wrapper.findComponent(SettingsDialog).exists()).toBe(true);
      // The dialog teleports out of the wrapper, so its switch is reached
      // through the document, exactly as the reader's click would find it.
      const toggle = document.querySelector(".schedule-switch input") as HTMLInputElement;
      toggle.checked = true;
      toggle.dispatchEvent(new Event("change", { bubbles: true }));
      await vi.advanceTimersByTimeAsync(0);
      await vi.advanceTimersByTimeAsync(60_000);

      expect(calls("refresh_feed")).toHaveLength(1);
    } finally {
      vi.useRealTimers();
    }
  });

  it("does not fetch while the app is hidden", async () => {
    vi.useFakeTimers();
    try {
      await mountUpdating();
      setVisibility("hidden");

      await vi.advanceTimersByTimeAsync(10 * 60_000);

      expect(calls("refresh_feed")).toHaveLength(0);
    } finally {
      vi.useRealTimers();
    }
  });

  it("resumes a period after the app becomes visible again", async () => {
    vi.useFakeTimers();
    try {
      await mountUpdating();
      setVisibility("hidden");
      await vi.advanceTimersByTimeAsync(60_000);
      expect(calls("refresh_feed"), "hidden means no fetching").toHaveLength(0);

      setVisibility("visible");
      await vi.advanceTimersByTimeAsync(0);
      expect(calls("refresh_feed"), "not on the moment of returning").toHaveLength(0);

      await vi.advanceTimersByTimeAsync(60_000);
      expect(calls("refresh_feed")).toHaveLength(2);
    } finally {
      vi.useRealTimers();
    }
  });
});

describe("a bulk refresh and the minimum interval", () => {
  it("skips a feed inside its interval and still reports the run", async () => {
    const justNow = new Date().toISOString();
    const wrapper = await mountApp({ lastFetchedAt: justNow, interval: 60 });
    const before = calls("refresh_feed").length;

    await wrapper.find(".refresh-all").trigger("click");
    await flush();

    expect(calls("refresh_feed").length).toBe(before);
    const panel = wrapper.find(".refresh-panel");
    expect(panel.exists()).toBe(true);
    expect(panel.text()).toContain("No new entries");
  });

  it("fetches the feeds that are due and leaves the rest out of the summary", async () => {
    const stale = new Date(Date.now() - 3 * 60 * 60_000).toISOString();
    const justNow = new Date().toISOString();
    // The library must be stored this way before the app reads it: the app
    // holds what it was given, not a live view of the fake.
    backend = new FakeBackend({ entries: 5, feeds: 2 });
    backend.feeds[0].last_fetched_at = stale;
    backend.feeds[1].last_fetched_at = justNow;
    for (const feed of backend.feeds) feed.min_interval_minutes = 60;
    harness.backend = backend;
    const wrapper = mount(App, { attachTo: document.body });
    await flush();
    const before = calls("refresh_feed").length;

    await wrapper.find(".refresh-all").trigger("click");
    await flush();

    const fetched = calls("refresh_feed").slice(before);
    expect(fetched).toHaveLength(1);
    expect(fetched[0].args).toEqual({ feedId: 1 });
    expect(wrapper.find(".refresh-panel").text()).not.toContain("skipped");
  });

  it("gates a single feed's ordinary refresh from its row menu", async () => {
    const justNow = new Date().toISOString();
    const wrapper = await mountApp({ feeds: 2, lastFetchedAt: justNow, interval: 60 });
    const before = calls("refresh_feed").length;

    wrapper.findComponent(Sidebar).vm.$emit("refresh-one", 2, false);
    await flush();

    expect(calls("refresh_feed").length).toBe(before);
    expect(wrapper.find(".refresh-panel").exists()).toBe(true);
  });

  it("fetches a single feed whose force refresh names it, interval or not", async () => {
    const justNow = new Date().toISOString();
    const wrapper = await mountApp({ feeds: 2, lastFetchedAt: justNow, interval: 60 });
    const before = calls("refresh_feed").length;

    wrapper.findComponent(Sidebar).vm.$emit("refresh-one", 2, true);
    await flush();

    const fetched = calls("refresh_feed").slice(before);
    expect(fetched).toHaveLength(1);
    expect(fetched[0].args).toEqual({ feedId: 2 });
    expect(wrapper.find(".refresh-panel").text()).not.toContain("skipped");
  });

  it("fetches a folder's feeds on its force refresh, interval or not", async () => {
    const justNow = new Date().toISOString();
    const wrapper = await mountApp({ feeds: 2, lastFetchedAt: justNow, interval: 60 });
    backend.feeds[0].folder_id = 9;
    // Pick the assignment up the way the sidebar does after an edit.
    wrapper.findComponent(Sidebar).vm.$emit("changed");
    await flush();
    const before = calls("refresh_feed").length;

    wrapper.findComponent(Sidebar).vm.$emit("refresh-folder", 9, true);
    await flush();

    const fetched = calls("refresh_feed").slice(before);
    expect(fetched).toHaveLength(1);
    expect(fetched[0].args).toEqual({ feedId: 1 });
    expect(wrapper.find(".refresh-panel").text()).not.toContain("skipped");
  });

  it("fetches the whole library on the All entries force refresh, interval or not", async () => {
    const justNow = new Date().toISOString();
    const wrapper = await mountApp({ feeds: 2, lastFetchedAt: justNow, interval: 60 });
    const before = calls("refresh_feed").length;

    wrapper.findComponent(Sidebar).vm.$emit("force-refresh-all");
    await flush();

    const fetched = calls("refresh_feed").slice(before);
    expect(fetched).toHaveLength(2);
    expect(wrapper.find(".refresh-panel").text()).not.toContain("skipped");
  });

  it("retries a failed feed without waiting for its interval", async () => {
    const wrapper = await mountApp({ feeds: 1, lastFetchedAt: null, interval: 60 });
    backend.defaultRefresh = { error: "HTTP 500 Internal Server Error", http_status: 500 };

    await wrapper.find(".refresh-all").trigger("click");
    await flush();
    // The failed attempt advanced the feed's clock, so a second bulk refresh
    // would skip it; the retry action must not.
    expect(backend.feeds[0].last_fetched_at).not.toBeNull();
    const before = calls("refresh_feed").length;

    await wrapper.find(".panel-foot .panel-action").trigger("click");
    await flush();

    expect(calls("refresh_feed").length).toBe(before + 1);
  });
});

describe("paused feeds take part in no refresh", () => {
  function pausedLibrary(pausedIds: number[]): FakeBackend {
    const b = new FakeBackend({ entries: 5, feeds: 3 });
    for (const feed of b.feeds) feed.last_fetched_at = null;
    for (const id of pausedIds) b.feeds[id - 1].is_paused = true;
    backend = b;
    harness.backend = b;
    return b;
  }

  it("leaves a paused feed out of a bulk refresh", async () => {
    const b = pausedLibrary([2]);
    const wrapper = mount(App, { attachTo: document.body });
    await flush();
    const before = calls("refresh_feed").length;

    await wrapper.find(".refresh-all").trigger("click");
    await flush();

    const fetched = calls("refresh_feed").slice(before);
    expect(fetched.map((c) => c.args.feedId).sort()).toEqual([1, 3]);
    expect(b.feeds[1].last_fetched_at).toBeNull();
  });

  it("leaves a paused feed out of a force refresh too", async () => {
    pausedLibrary([1]);
    const wrapper = mount(App, { attachTo: document.body });
    await flush();
    const before = calls("refresh_feed").length;

    wrapper.findComponent(Sidebar).vm.$emit("force-refresh-all");
    await flush();

    const fetched = calls("refresh_feed").slice(before);
    expect(fetched.map((c) => c.args.feedId).sort()).toEqual([2, 3]);
  });

  it("fetches nothing when the only named feed is paused", async () => {
    pausedLibrary([2]);
    const wrapper = mount(App, { attachTo: document.body });
    await flush();
    const before = calls("refresh_feed").length;

    wrapper.findComponent(Sidebar).vm.$emit("refresh-one", 2, true);
    await flush();

    expect(calls("refresh_feed").length).toBe(before);
  });

  it("leaves a paused feed out of a retry of failed feeds", async () => {
    const b = pausedLibrary([]);
    b.defaultRefresh = { error: "HTTP 500 Internal Server Error", http_status: 500 };
    const wrapper = mount(App, { attachTo: document.body });
    await flush();

    await wrapper.find(".refresh-all").trigger("click");
    await flush();
    // Pause the second failed feed before retrying the run's failures.
    b.feeds[1].is_paused = true;
    wrapper.findComponent(Sidebar).vm.$emit("changed");
    await flush();
    const before = calls("refresh_feed").length;

    await wrapper.find(".panel-foot .panel-action").trigger("click");
    await flush();

    const fetched = calls("refresh_feed").slice(before);
    expect(fetched.map((c) => c.args.feedId).sort()).toEqual([1, 3]);
  });

  it("leaves a paused feed out of a folder refresh", async () => {
    const b = pausedLibrary([1]);
    for (const feed of b.feeds) feed.folder_id = 9;
    const wrapper = mount(App, { attachTo: document.body });
    await flush();
    const before = calls("refresh_feed").length;

    wrapper.findComponent(Sidebar).vm.$emit("refresh-folder", 9, true);
    await flush();

    const fetched = calls("refresh_feed").slice(before);
    expect(fetched.map((c) => c.args.feedId).sort()).toEqual([2, 3]);
  });

  it("does not fetch a paused feed with the automatic schedule", async () => {
    vi.useFakeTimers();
    try {
      const b = new FakeBackend({ entries: 5, feeds: 2 });
      b.refreshSettings = { enabled: true };
      for (const feed of b.feeds) feed.last_fetched_at = null;
      b.feeds[1].is_paused = true;
      backend = b;
      harness.backend = b;
      mount(App, { attachTo: document.body });
      await vi.advanceTimersByTimeAsync(0);

      await vi.advanceTimersByTimeAsync(60_000);

      expect(calls("refresh_feed").map((c) => c.args.feedId)).toEqual([1]);
    } finally {
      vi.useRealTimers();
    }
  });
});

describe("the feed edit dialog's pause switch and entry cap", () => {
  function feed(overrides: Partial<Feed> = {}): Feed {
    return {
      id: 3,
      url: "https://a.example/feed",
      title: "A",
      site_url: null,
      last_fetched_at: null,
      last_error: null,
      folder_id: null,
      min_interval_minutes: 60,
      icon_url: null,
      is_paused: false,
      max_entries_per_fetch: null,
      unread_count: 0,
      ...overrides,
    };
  }

  function mountDialog(overrides: Partial<Feed> = {}) {
    backend = new FakeBackend({ entries: 1, feeds: 3 });
    backend.feeds[2].is_paused = overrides.is_paused ?? false;
    backend.feeds[2].max_entries_per_fetch =
      overrides.max_entries_per_fetch ?? null;
    harness.backend = backend;
    return mount(FeedEditDialog, {
      props: { feed: feed(overrides), folders: [] },
      global: { stubs: { teleport: true } },
    });
  }

  it("stores a cap and only sends it when changed", async () => {
    const wrapper = mountDialog();
    await wrapper.get(".max-entries-input").setValue("20");

    await wrapper.findAll(".dialog-actions button")[1].trigger("click");
    await flush();

    const sent = calls("set_feed_max_entries");
    expect(sent).toHaveLength(1);
    expect(sent[0].args).toEqual({ feedId: 3, maxEntries: 20 });
    expect(backend.feeds[2].max_entries_per_fetch).toBe(20);
  });

  it("clears the cap when the field is emptied", async () => {
    const wrapper = mountDialog({ max_entries_per_fetch: 5 });
    await wrapper.get(".max-entries-input").setValue("");

    await wrapper.findAll(".dialog-actions button")[1].trigger("click");
    await flush();

    expect(calls("set_feed_max_entries")[0].args).toEqual({
      feedId: 3,
      maxEntries: null,
    });
    expect(backend.feeds[2].max_entries_per_fetch).toBeNull();
  });

  it("leaves an unchanged cap alone", async () => {
    const wrapper = mountDialog({ max_entries_per_fetch: 12 });
    await wrapper.findAll(".dialog-actions button")[1].trigger("click");
    await flush();

    expect(calls("set_feed_max_entries")).toHaveLength(0);
  });

  it("pauses and resumes through the switch", async () => {
    const wrapper = mountDialog();
    await wrapper.get(".paused-switch").setValue(true);
    expect(wrapper.get(".next-fetch").text()).toBe("paused");

    await wrapper.findAll(".dialog-actions button")[1].trigger("click");
    await flush();

    expect(calls("set_feed_paused")[0].args).toEqual({
      feedId: 3,
      paused: true,
    });
    expect(backend.feeds[2].is_paused).toBe(true);
  });

  it("reopens a paused feed with its switch on", () => {
    const wrapper = mountDialog({ is_paused: true });
    expect(
      (wrapper.get(".paused-switch").element as HTMLInputElement).checked,
    ).toBe(true);
    expect(wrapper.get(".next-fetch").text()).toBe("paused");
  });
});

describe("the feed edit dialog's interval", () => {
  function feed(overrides: Partial<Feed> = {}): Feed {
    return {
      id: 3,
      url: "https://a.example/feed",
      title: "A",
      site_url: null,
      last_fetched_at: null,
      last_error: null,
      folder_id: null,
      min_interval_minutes: 60,
      icon_url: null,
      is_paused: false,
      max_entries_per_fetch: null,
      unread_count: 0,
      ...overrides,
    };
  }

  function mountDialog(overrides: Partial<Feed> = {}) {
    backend = new FakeBackend({ entries: 1, feeds: 3 });
    backend.feeds[2].min_interval_minutes = overrides.min_interval_minutes ?? 60;
    backend.feeds[2].last_fetched_at = overrides.last_fetched_at ?? null;
    harness.backend = backend;
    return mount(FeedEditDialog, {
      props: { feed: feed(overrides), folders: [] },
      global: { stubs: { teleport: true } },
    });
  }

  function shown(wrapper: VueWrapper): { value: string; unit: string } {
    return {
      value: (wrapper.get(".interval-value").element as HTMLInputElement).value,
      unit: (wrapper.get(".interval-unit").element as HTMLSelectElement).value,
    };
  }

  it("shows one hour for a feed that has never been given one", () => {
    const wrapper = mountDialog();

    expect(shown(wrapper)).toEqual({ value: "1", unit: "hour" });
  });

  it("reopens a stored day as one day", () => {
    const wrapper = mountDialog({ min_interval_minutes: 1440 });

    expect(shown(wrapper)).toEqual({ value: "1", unit: "day" });
  });

  it("reopens a stored year as one year", () => {
    const wrapper = mountDialog({ min_interval_minutes: 525600 });

    expect(shown(wrapper)).toEqual({ value: "1", unit: "year" });
  });

  it("reopens a stored five minutes as five minutes", () => {
    const wrapper = mountDialog({ min_interval_minutes: 5 });

    expect(shown(wrapper)).toEqual({ value: "5", unit: "minute" });
  });

  it("stores one minute, the shortest interval there is", async () => {
    const wrapper = mountDialog();
    await wrapper.get(".interval-value").setValue("1");
    await wrapper.get(".interval-unit").setValue("minute");

    await wrapper.findAll(".dialog-actions button")[1].trigger("click");
    await flush();

    const sent = calls("set_feed_interval");
    expect(sent).toHaveLength(1);
    expect(sent[0].args).toEqual({ feedId: 3, minutes: 1 });
    expect(backend.feeds[2].min_interval_minutes).toBe(1);
    expect(wrapper.find(".dialog-error").exists()).toBe(false);
  });

  it("sends the interval in minutes and only when it changed", async () => {
    const wrapper = mountDialog();
    await wrapper.get(".interval-value").setValue("3");
    await wrapper.get(".interval-unit").setValue("week");

    await wrapper.findAll(".dialog-actions button")[1].trigger("click");
    await flush();

    const sent = calls("set_feed_interval");
    expect(sent).toHaveLength(1);
    expect(sent[0].args).toEqual({ feedId: 3, minutes: 30240 });
    expect(backend.feeds[2].min_interval_minutes).toBe(30240);
  });

  it("leaves an unchanged interval alone", async () => {
    const wrapper = mountDialog({ min_interval_minutes: 1440 });
    await wrapper.findAll(".dialog-actions button")[1].trigger("click");
    await flush();

    expect(calls("set_feed_interval")).toHaveLength(0);
  });

  it("refuses a value it cannot store", async () => {
    const wrapper = mountDialog();
    for (const bad of ["0", "0.5", "-3"]) {
      await wrapper.get(".interval-value").setValue(bad);
      await wrapper.findAll(".dialog-actions button")[1].trigger("click");
      await flush();

      expect(calls("set_feed_interval"), bad).toHaveLength(0);
      expect(wrapper.find(".dialog-error").exists(), bad).toBe(true);
    }
    expect(backend.feeds[2].min_interval_minutes).toBe(60);
  });

  it("says when the feed may next be fetched", () => {
    const tenMinutesAgo = new Date(Date.now() - 10 * 60_000).toISOString();
    const wrapper = mountDialog({ last_fetched_at: tenMinutesAgo });

    expect(wrapper.get(".next-fetch").text()).toBe("in 50m");
  });

  it("says a never-fetched feed is not being held back", () => {
    const wrapper = mountDialog({ last_fetched_at: null });

    expect(wrapper.get(".next-fetch").text()).toBe("due when checked");
  });
});
