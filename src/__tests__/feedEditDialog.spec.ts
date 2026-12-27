import { enableAutoUnmount, mount } from "@vue/test-utils";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import FeedEditDialog from "../components/FeedEditDialog.vue";
import { setFeedMaxEntries, setFeedPaused } from "../api";
import type { Feed } from "../api";

vi.mock("../api", () => ({
  moveFeedToFolder: vi.fn(),
  setFeedIcon: vi.fn(),
  setFeedTitle: vi.fn(),
  setFeedInterval: vi.fn(),
  setFeedPaused: vi.fn(),
  setFeedMaxEntries: vi.fn(),
  listSourceUrls: vi.fn(async () => []),
}));

enableAutoUnmount(afterEach);

beforeEach(() => {
  vi.clearAllMocks();
});

const FEED: Feed = {
  id: 1,
  url: "https://example.com/feed.xml",
  title: "Example",
  site_url: "https://example.com",
  last_fetched_at: null,
  last_error: null,
  folder_id: null,
  min_interval_minutes: 60,
  icon_url: null,
  is_paused: false,
  max_entries_per_fetch: null,
  unread_count: 0,
};

function mountDialog() {
  return mount(FeedEditDialog, {
    props: { feed: FEED, folders: [] },
    global: { stubs: { teleport: true } },
  });
}

describe("the feed edit dialog's way out", () => {
  it("stays open when a field's drag-selection is released on the overlay", async () => {
    const wrapper = mountDialog();
    const overlay = wrapper.get(".dialog-overlay");

    // A drag that starts in an input and ends outside the dialog: the browser
    // reports the click on the overlay, the common ancestor of both ends.
    await wrapper.get("input").trigger("mousedown");
    await overlay.trigger("mouseup");
    await overlay.trigger("click");

    expect(wrapper.emitted("close")).toBeUndefined();
  });

  it("does not close on an overlay click at all — it is a form, not a view", async () => {
    const wrapper = mountDialog();
    const overlay = wrapper.get(".dialog-overlay");

    await overlay.trigger("mousedown");
    await overlay.trigger("mouseup");
    await overlay.trigger("click");

    expect(wrapper.emitted("close")).toBeUndefined();
  });

  it("closes on Escape", async () => {
    const wrapper = mountDialog();

    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }));
    await wrapper.vm.$nextTick();

    expect(wrapper.emitted("close")).toHaveLength(1);
  });

  it("closes on Cancel", async () => {
    const wrapper = mountDialog();

    const cancel = wrapper
      .findAll(".dialog-actions button")
      .find((b) => b.text() === "Cancel");
    await cancel!.trigger("click");

    expect(wrapper.emitted("close")).toHaveLength(1);
  });
});

function mountWith(overrides: Partial<Feed> = {}) {
  return mount(FeedEditDialog, {
    props: { feed: { ...FEED, ...overrides }, folders: [] },
    global: { stubs: { teleport: true } },
  });
}

describe("the feed edit dialog's pause switch and entry cap", () => {
  it("shows the stored cap and the paused state", () => {
    const wrapper = mountWith({
      is_paused: true,
      max_entries_per_fetch: 25,
    });

    expect(
      (wrapper.get(".max-entries-input").element as HTMLInputElement).value,
    ).toBe("25");
    expect(
      (wrapper.get(".paused-switch").element as HTMLInputElement).checked,
    ).toBe(true);
    expect(wrapper.get(".next-fetch").text()).toBe("paused");
  });

  it("opens with an empty cap field when there is no limit", () => {
    const wrapper = mountWith();
    expect(
      (wrapper.get(".max-entries-input").element as HTMLInputElement).value,
    ).toBe("");
  });

  it("saves the cap and pause switch only when they changed", async () => {
    const wrapper = mountWith();
    await wrapper.get(".max-entries-input").setValue("20");
    await wrapper.get(".paused-switch").setValue(true);

    await wrapper.findAll(".dialog-actions button")[1].trigger("click");

    expect(setFeedMaxEntries).toHaveBeenCalledWith(1, 20);
    expect(setFeedPaused).toHaveBeenCalledWith(1, true);
  });

  it("clears the cap when the field is emptied", async () => {
    const wrapper = mountWith({ max_entries_per_fetch: 5 });
    await wrapper.get(".max-entries-input").setValue("");

    await wrapper.findAll(".dialog-actions button")[1].trigger("click");

    expect(setFeedMaxEntries).toHaveBeenCalledWith(1, null);
  });

  it("sends nothing for values that did not change", async () => {
    const wrapper = mountWith({
      max_entries_per_fetch: 10,
      is_paused: false,
    });

    await wrapper.findAll(".dialog-actions button")[1].trigger("click");

    expect(setFeedMaxEntries).not.toHaveBeenCalled();
    expect(setFeedPaused).not.toHaveBeenCalled();
  });

  it("refuses a cap of zero, a fraction, or a negative number", async () => {
    for (const bad of ["0", "0.5", "-2"]) {
      const wrapper = mountWith();
      await wrapper.get(".max-entries-input").setValue(bad);

      await wrapper.findAll(".dialog-actions button")[1].trigger("click");

      expect(setFeedMaxEntries, bad).not.toHaveBeenCalled();
      expect(wrapper.find(".dialog-error").exists(), bad).toBe(true);
    }
  });
});
