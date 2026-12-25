import { enableAutoUnmount, mount } from "@vue/test-utils";
import { afterEach, describe, expect, it, vi } from "vitest";
import FeedEditDialog from "../components/FeedEditDialog.vue";
import type { Feed } from "../api";

vi.mock("../api", () => ({
  moveFeedToFolder: vi.fn(),
  setFeedIcon: vi.fn(),
  setFeedTitle: vi.fn(),
  setFeedInterval: vi.fn(),
  listSourceUrls: vi.fn(async () => []),
}));

enableAutoUnmount(afterEach);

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
