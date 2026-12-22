import { mount } from "@vue/test-utils";
import { nextTick } from "vue";
import { describe, expect, it } from "vitest";
import FeedIcon from "../components/FeedIcon.vue";

function mountIcon(props: Partial<Record<string, unknown>> = {}) {
  return mount(FeedIcon, {
    props: {
      iconUrl: null,
      siteUrl: null,
      title: "A Feed",
      feedUrl: "https://a.example/feed",
      ...props,
    },
  });
}

describe("FeedIcon", () => {
  it("recovers from a failed load when src changes", async () => {
    const w = mountIcon({
      iconUrl: "https://a.example/missing.png",
      siteUrl: "https://a.example/",
    });

    expect(w.find("img").exists()).toBe(true);
    await w.find("img").trigger("error");
    expect(w.find(".feed-icon-avatar").exists()).toBe(true);
    expect(w.find("img").exists()).toBe(false);

    // A new icon URL must get its own attempt: avatar should not stick.
    await w.setProps({
      iconUrl: "https://b.example/icon.png",
      siteUrl: "https://b.example/",
      title: "B Feed",
      feedUrl: "https://b.example/feed",
    });
    await nextTick();
    expect(w.find("img").exists()).toBe(true);
    expect(w.find("img").attributes("src")).toBe("https://b.example/icon.png");
    expect(w.find(".feed-icon-avatar").exists()).toBe(false);
  });

  it("shows the favicon guess when iconUrl is absent", () => {
    const w = mountIcon({ siteUrl: "https://c.example/" });
    expect(w.find("img").attributes("src")).toBe(
      new URL("/favicon.ico", "https://c.example/").href,
    );
  });

  it("falls back to a letter avatar when nothing resolves", () => {
    const w = mountIcon({ title: "C Feed", feedUrl: "https://c.example/feed" });
    expect(w.find("img").exists()).toBe(false);
    expect(w.find(".feed-icon-avatar").text()).toBe("C");
  });
});
