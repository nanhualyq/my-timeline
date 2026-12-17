import { mount } from "@vue/test-utils";
import { describe, expect, it } from "vitest";
import { nextTick } from "vue";
import ReadingPane from "../components/ReadingPane.vue";
import type { Entry } from "../api";

/**
 * Media a feed embeds has to be usable the moment it is rendered: a `<video>`
 * shipped without `controls` cannot be started by a reader in a webview, and one
 * that preloads its whole file would download a publisher's trailer because the
 * entry was merely opened.
 */
function entryWith(content_html: string, id = 1): Entry {
  return {
    id,
    feed_id: 1,
    title: "An entry",
    link: "https://example.test/1",
    content_html,
    excerpt: "Excerpt",
    image_url: null,
    published_at: null,
    is_read: true,
    is_starred: false,
  };
}

describe("article media", () => {
  it("makes an embedded video playable without preloading it", () => {
    const wrapper = mount(ReadingPane, {
      props: {
        entry: entryWith(
          '<p>Clip</p><video muted loop><source src="https://cdn.example/t.webm" type="video/webm"></video>',
        ),
        feed: null,
      },
    });

    const video = wrapper.find("video");
    expect(video.exists()).toBe(true);
    expect(video.attributes("controls")).toBe("");
    expect(video.attributes("preload")).toBe("metadata");
    expect(video.attributes("playsinline")).toBe("");
    // Nothing may start on its own.
    expect(video.attributes("autoplay")).toBeUndefined();
    wrapper.unmount();
  });

  it("treats audio the same way", () => {
    const wrapper = mount(ReadingPane, {
      props: { entry: entryWith('<audio src="https://cdn.example/a.mp3"></audio>'), feed: null },
    });

    const audio = wrapper.find("audio");
    expect(audio.attributes("controls")).toBe("");
    expect(audio.attributes("preload")).toBe("metadata");
    wrapper.unmount();
  });

  it("prepares the media of the next entry the pane is reused for", async () => {
    const wrapper = mount(ReadingPane, {
      props: { entry: entryWith("<p>Text only</p>", 1), feed: null },
    });
    expect(wrapper.find("video").exists()).toBe(false);

    await wrapper.setProps({
      entry: entryWith('<video src="https://cdn.example/second.webm"></video>', 2),
    });
    await nextTick();

    expect(wrapper.find("video").attributes("controls")).toBe("");
    wrapper.unmount();
  });

  it("leaves content without media alone", () => {
    const wrapper = mount(ReadingPane, {
      props: { entry: entryWith('<p>Body <img src="https://img.example/a.jpg" alt="a"></p>'), feed: null },
    });

    expect(wrapper.findAll("video, audio")).toHaveLength(0);
    expect(wrapper.find("img").attributes("src")).toBe("https://img.example/a.jpg");
    wrapper.unmount();
  });
});
