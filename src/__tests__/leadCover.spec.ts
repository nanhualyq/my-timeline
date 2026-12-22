import { mount } from "@vue/test-utils";
import { describe, expect, it } from "vitest";
import ReadingPane from "../components/ReadingPane.vue";
import type { Entry } from "../api";

/**
 * An entry's cover can come from the feed's metadata rather than its body, so a
 * text-only article opens next to a picture the row already showed. The pane
 * leads with it in that case, and leaves a body that carries its own media alone.
 */
function entryWith(fields: Partial<Entry> = {}): Entry {
  return {
    id: 1,
    feed_id: 1,
    title: "An entry",
    link: "https://example.test/1",
    content_html: "<p>Body</p>",
    image_url: null,
    published_at: null,
    is_read: true,
    is_starred: false,
    author: null,
    author_avatar_url: null,
    excerpt: "Excerpt",
    ...fields,
  };
}

function mountPane(entry: Entry) {
  return mount(ReadingPane, { props: { entry, feed: null } });
}

const COVER = "https://img.example/cover.jpg";

describe("lead cover", () => {
  it("shows the cover when the body carries no media", () => {
    const wrapper = mountPane(entryWith({ image_url: COVER }));
    const img = wrapper.find(".lead-cover img");
    expect(img.exists()).toBe(true);
    expect(img.attributes("src")).toBe(COVER);
    // The entry is named once, for a reader who cannot see the picture.
    expect(img.attributes("alt")).toBe("An entry");
    wrapper.unmount();
  });

  it.each([
    ["an image", '<p><img src="https://img.example/in-body.jpg"></p>', "in-body.jpg"],
    [
      "a responsive image",
      '<picture><source srcset="https://img.example/a.jpg 1x"><img src="https://img.example/a.jpg"></picture>',
      "<picture>",
    ],
    [
      "a video",
      '<video><source src="https://cdn.example/t.webm" type="video/webm"></video>',
      "t.webm",
    ],
    ["audio", '<audio src="https://cdn.example/a.mp3"></audio>', "a.mp3"],
  ])("leaves a body that carries %s alone", (_label, content_html, marker) => {
    const wrapper = mountPane(entryWith({ content_html, image_url: COVER }));
    expect(wrapper.find(".lead-cover").exists()).toBe(false);
    // The body still renders what the feed said, without an added image.
    expect(wrapper.get(".content-html").element.innerHTML).toContain(marker);
    wrapper.unmount();
  });

  it("adds nothing when the entry has no cover", () => {
    const wrapper = mountPane(entryWith({ content_html: "<p>Text only</p>" }));
    expect(wrapper.find(".lead-cover").exists()).toBe(false);
    expect(wrapper.find(".content-html").text()).toBe("Text only");
    wrapper.unmount();
  });

  it("draws the cover before the body's own markup", () => {
    const wrapper = mountPane(
      entryWith({ content_html: "<p>First paragraph</p>", image_url: COVER }),
    );
    const article = wrapper.get("article.content");
    const children = Array.from(article.element.children).map((el) => el.className);
    expect(children).toEqual(["lead-cover", "content-html"]);
    // The scroll port and the swipe's drag area stay on the article itself.
    expect(article.attributes("v-html")).toBeUndefined();
    wrapper.unmount();
  });

  it("drops a cover that fails to load, leaving no placeholder", async () => {
    const wrapper = mountPane(entryWith({ image_url: COVER }));
    await wrapper.get(".lead-cover img").trigger("error");
    expect(wrapper.find(".lead-cover").exists()).toBe(false);
    // The article is untouched by the failure.
    expect(wrapper.get(".content-html").text()).toBe("Body");
    wrapper.unmount();
  });

  it("keeps the failure to the entry it happened on", async () => {
    const wrapper = mount(ReadingPane, {
      props: { entry: entryWith({ id: 1, image_url: COVER }), feed: null },
    });
    await wrapper.get(".lead-cover img").trigger("error");
    expect(wrapper.find(".lead-cover").exists()).toBe(false);

    // The next entry's cover is a different picture, so it still leads.
    await wrapper.setProps({
      entry: entryWith({ id: 2, image_url: "https://img.example/other.jpg" }),
    });
    expect(wrapper.get(".lead-cover img").attributes("src")).toBe(
      "https://img.example/other.jpg",
    );
    wrapper.unmount();
  });

  it("tries a failed cover again when the entry is opened afresh", async () => {
    const wrapper = mount(ReadingPane, {
      props: { entry: entryWith({ id: 1, image_url: COVER }), feed: null },
    });
    await wrapper.get(".lead-cover img").trigger("error");
    await wrapper.setProps({ entry: entryWith({ id: 2 }) });
    await wrapper.setProps({ entry: entryWith({ id: 1, image_url: COVER }) });
    expect(wrapper.find(".lead-cover img").exists()).toBe(true);
    wrapper.unmount();
  });
});
