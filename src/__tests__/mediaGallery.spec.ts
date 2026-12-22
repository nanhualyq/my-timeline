import { mount } from "@vue/test-utils";
import { afterEach, describe, expect, it, vi } from "vitest";
import MediaGallery from "../components/MediaGallery.vue";
import ReadingPane, {
  collectArticleMedia,
  type ArticleMediaItem,
} from "../components/ReadingPane.vue";
import type { Entry } from "../api";

/**
 * The gallery is fed from the rendered article, so collection is what the
 * reader's own DOM says: document order, the URL the browser chose, and the
 * lead cover of an entry whose body carries no media of its own.
 */
function entryWith(content_html: string, image_url: string | null = null): Entry {
  return {
    id: 1,
    feed_id: 1,
    title: "An entry",
    link: "https://example.test/1",
    content_html,
    image_url,
    published_at: null,
    is_read: true,
    is_starred: false,
    author: null,
    author_avatar_url: null,
    excerpt: "Excerpt",
  };
}

function rendered(html: string): HTMLElement {
  const root = document.createElement("article");
  root.innerHTML = html;
  return root;
}

describe("collecting an entry's media", () => {
  it("returns images and videos in document order", () => {
    const items = collectArticleMedia(
      rendered(`
        <p><img src="https://img.example/1.jpg" alt="first"></p>
        <video src="https://cdn.example/clip.webm"></video>
        <p><img src="https://img.example/2.jpg"></p>
      `),
    );

    expect(items.map((item) => item.kind)).toEqual([
      "image",
      "video",
      "image",
    ]);
    expect(items[0].src).toBe("https://img.example/1.jpg");
    expect(items[1].src).toBe("https://cdn.example/clip.webm");
    expect(items[2].src).toBe("https://img.example/2.jpg");
  });

  it("prefers the candidate the browser selected over the element's src", () => {
    const root = rendered(`<img src="https://img.example/small.jpg">`);
    const img = root.querySelector("img")!;
    // What a real browser fills in after resolving `srcset` for this viewport;
    // jsdom performs no selection, so the test stands it in.
    Object.defineProperty(img, "currentSrc", {
      value: "https://img.example/large.jpg",
      configurable: true,
    });

    expect(collectArticleMedia(root)[0].src).toBe(
      "https://img.example/large.jpg",
    );
  });

  it("falls back to a video's first source when the element carries none", () => {
    const items = collectArticleMedia(
      rendered(`<video><source src="https://cdn.example/only.webm" type="video/webm"></video>`),
    );

    expect(items).toHaveLength(1);
    expect(items[0].kind).toBe("video");
    expect(items[0].src).toBe("https://cdn.example/only.webm");
  });

  it("carries the alt text and poster through", () => {
    const items = collectArticleMedia(
      rendered(`
        <img src="https://img.example/a.jpg" alt="a chart">
        <video poster="https://img.example/p.jpg"></video>
      `),
    );

    expect(items[0].alt).toBe("a chart");
    expect(items[1].poster).toBe("https://img.example/p.jpg");
    // Absent rather than empty, so the gallery can tell the two apart.
    expect(items[1].alt).toBeUndefined();
  });

  it("collects the lead cover of an entry whose body carries no media", () => {
    const wrapper = mount(ReadingPane, {
      props: {
        entry: entryWith("<p>Text only</p>", "https://img.example/cover.jpg"),
        feed: null,
      },
    });

    const items = collectArticleMedia(wrapper.get(".content").element as HTMLElement);
    // The cover names the entry as its alt text, the way the pane renders it.
    expect(items).toEqual([
      {
        kind: "image",
        src: "https://img.example/cover.jpg",
        alt: "An entry",
      },
    ]);
    wrapper.unmount();
  });

  it("finds nothing in an entry with no media at all", () => {
    const wrapper = mount(ReadingPane, {
      props: { entry: entryWith("<p>Just words.</p>"), feed: null },
    });

    expect(collectArticleMedia(wrapper.get(".content").element as HTMLElement)).toEqual([]);
    wrapper.unmount();
  });
});

/** jsdom has no PointerEvent, and the pane only reads the fields a MouseEvent
 *  also carries, so a MouseEvent named `pointerdown` drives the same path. */
function press(target: EventTarget, x: number, y: number) {
  target.dispatchEvent(
    new MouseEvent("pointerdown", {
      bubbles: true,
      cancelable: true,
      clientX: x,
      clientY: y,
    }),
  );
}

function click(target: EventTarget, x: number, y: number): MouseEvent {
  const event = new MouseEvent("click", {
    bubbles: true,
    cancelable: true,
    clientX: x,
    clientY: y,
  });
  target.dispatchEvent(event);
  return event;
}

describe("opening the gallery from the article", () => {
  it("opens on the tapped image, at that image's index", async () => {
    const wrapper = mount(ReadingPane, {
      props: {
        entry: entryWith(`
          <p><img src="https://img.example/1.jpg">
             <img src="https://img.example/2.jpg">
             <img src="https://img.example/3.jpg"></p>`),
        feed: null,
      },
    });

    await wrapper.findAll("img")[1].trigger("click");

    const emitted = wrapper.emitted("openGallery");
    expect(emitted).toHaveLength(1);
    const [items, index] = emitted![0] as [ArticleMediaItem[], number];
    expect(index).toBe(1);
    expect(items).toHaveLength(3);
    expect(items[1].src).toBe("https://img.example/2.jpg");
    wrapper.unmount();
  });

  it("opens the lead cover of an entry whose body carries no media", async () => {
    const wrapper = mount(ReadingPane, {
      props: {
        entry: entryWith("<p>Text only</p>", "https://img.example/cover.jpg"),
        feed: null,
      },
    });

    await wrapper.findAll("img")[0].trigger("click");

    const [items, index] = wrapper.emitted("openGallery")![0] as [
      ArticleMediaItem[],
      number,
    ];
    expect(index).toBe(0);
    expect(items).toHaveLength(1);
    expect(items[0].src).toBe("https://img.example/cover.jpg");
    wrapper.unmount();
  });

  it("does not follow a link the image is wrapped in", () => {
    const wrapper = mount(ReadingPane, {
      props: {
        entry: entryWith(
          `<p><a href="https://example.test/post"><img src="https://img.example/linked.jpg"></a></p>`,
        ),
        feed: null,
      },
    });

    const event = click(wrapper.get("img").element, 10, 10);

    // The picture is the way in to seeing it larger; the page does not move.
    expect(event.defaultPrevented).toBe(true);
    expect(wrapper.emitted("openGallery")).toHaveLength(1);
    wrapper.unmount();
  });

  it("ignores a press that travelled", () => {
    const wrapper = mount(ReadingPane, {
      props: {
        entry: entryWith(
          `<p><img src="https://img.example/1.jpg"></p>`,
        ),
        feed: null,
      },
    });

    const img = wrapper.get("img");
    press(img.element, 10, 10);
    click(img.element, 90, 90);

    expect(wrapper.emitted("openGallery")).toBeUndefined();
    wrapper.unmount();
  });

  it("opens after a tap that barely moved", () => {
    const wrapper = mount(ReadingPane, {
      props: {
        entry: entryWith(
          `<p><img src="https://img.example/1.jpg"></p>`,
        ),
        feed: null,
      },
    });

    const img = wrapper.get("img");
    press(img.element, 10, 10);
    click(img.element, 14, 12);

    expect(wrapper.emitted("openGallery")).toHaveLength(1);
    wrapper.unmount();
  });

  it("leaves clicks that are not on an image alone", async () => {
    const wrapper = mount(ReadingPane, {
      props: {
        entry: entryWith(`<p>Words, and <img src="https://img.example/1.jpg"> a picture.</p>`),
        feed: null,
      },
    });

    await wrapper.find("p").trigger("click");

    expect(wrapper.emitted("openGallery")).toBeUndefined();
    wrapper.unmount();
  });
});

/** `count` images, numbered as the gallery would show them. */
function images(count: number): ArticleMediaItem[] {
  return Array.from({ length: count }, (_, i) => ({
    kind: "image",
    src: `https://img.example/${i + 1}.jpg`,
  }));
}

function mountGallery(
  items: ArticleMediaItem[],
  { initialIndex = 0, touch = true } = {},
) {
  return mount(MediaGallery, {
    props: { items, initialIndex, touch },
    // In the document: a click only reaches window's capture listener when
    // the surface is in it, which is what suppression is tested against.
    attachTo: document.body,
  });
}

function pointer(
  type: "pointermove" | "pointerup",
  target: EventTarget,
  x: number,
  y: number,
) {
  target.dispatchEvent(
    new MouseEvent(type, { bubbles: true, cancelable: true, clientX: x, clientY: y }),
  );
}

/** A drag from `from` to `to`, press included. */
function dragOn(
  target: EventTarget,
  from: [number, number],
  to: [number, number],
) {
  press(target, from[0], from[1]);
  pointer("pointermove", window, to[0], to[1]);
  pointer("pointerup", window, to[0], to[1]);
}

afterEach(() => {
  vi.restoreAllMocks();
});

describe("the gallery overlay", () => {
  it("is a dialog showing the item and its count", () => {
    const wrapper = mountGallery(images(3), { initialIndex: 1 });

    const root = wrapper.get(".media-gallery");
    expect(root.attributes("role")).toBe("dialog");
    expect(root.attributes("aria-modal")).toBe("true");

    expect(wrapper.get(".gallery-image").attributes("src")).toBe(
      "https://img.example/2.jpg",
    );
    const count = wrapper.get(".gallery-count");
    expect(count.text()).toBe("2 / 3");
    expect(count.attributes("aria-label")).toBe("Item 2 of 3");
    wrapper.unmount();
  });

  it("counts a single-item gallery honestly", () => {
    const wrapper = mountGallery(images(1));

    expect(wrapper.get(".gallery-count").text()).toBe("1 / 1");
    wrapper.unmount();
  });

  it("closes when the enlarged image is tapped", () => {
    const wrapper = mountGallery(images(3));

    wrapper.get(".gallery-image").trigger("click");

    expect(wrapper.emitted("close")).toHaveLength(1);
    wrapper.unmount();
  });

  it("closes when the backdrop is tapped", () => {
    const wrapper = mountGallery(images(3));

    wrapper.get(".media-gallery").trigger("click");

    expect(wrapper.emitted("close")).toHaveLength(1);
    wrapper.unmount();
  });

  it("closes from its close control", () => {
    const wrapper = mountGallery(images(3));

    wrapper.get(".gallery-close").trigger("click");

    expect(wrapper.emitted("close")).toHaveLength(1);
    wrapper.unmount();
  });

  it("closes after a tap that barely travelled", () => {
    const wrapper = mountGallery(images(3));
    const img = wrapper.get(".gallery-image");

    press(img.element, 10, 10);
    const event = new MouseEvent("click", {
      bubbles: true,
      cancelable: true,
      clientX: 14,
      clientY: 12,
    });
    img.element.dispatchEvent(event);

    expect(wrapper.emitted("close")).toHaveLength(1);
    wrapper.unmount();
  });

  it("stays open when the tap belongs to a claimed drag", () => {
    const wrapper = mountGallery(images(3));
    const img = wrapper.get(".gallery-image");

    // A claimed horizontal drag, released short of the commit distance.
    press(img.element, 200, 600);
    pointer("pointermove", window, 164, 600);
    pointer("pointerup", window, 164, 600);
    // What the browser synthesises after the drag, at the press's own point:
    // the click suppression swallowed it, so the travel guard never runs —
    // were it to slip through, that guard would see no travel and close.
    img.element.dispatchEvent(
      new MouseEvent("click", {
        bubbles: true,
        cancelable: true,
        clientX: 200,
        clientY: 600,
      }),
    );

    expect(wrapper.emitted("close")).toBeUndefined();
    expect(wrapper.get(".gallery-count").text()).toBe("1 / 3");
    wrapper.unmount();
  });

  it("stays open after a drag on the axis the machine ignores", () => {
    const wrapper = mountGallery(images(3));
    const img = wrapper.get(".gallery-image");

    // A vertical travel: the horizontal machine never claims it, so the
    // press's travel guard is what keeps the release from counting as a tap.
    press(img.element, 200, 600);
    pointer("pointermove", window, 202, 570);
    pointer("pointerup", window, 202, 570);
    img.element.dispatchEvent(
      new MouseEvent("click", {
        bubbles: true,
        cancelable: true,
        clientX: 202,
        clientY: 570,
      }),
    );

    expect(wrapper.emitted("close")).toBeUndefined();
    wrapper.unmount();
  });

  it("focuses its close control when it opens", () => {
    const wrapper = mountGallery(images(3));

    expect(document.activeElement).toBe(wrapper.get(".gallery-close").element);
    wrapper.unmount();
  });

  it("sizes its close control for a fingertip only where the pointer is a finger", () => {
    const touch = mountGallery(images(3), { touch: true });
    expect(touch.get(".gallery-close").classes()).toContain("touch-target");
    touch.unmount();

    const pointerLayout = mountGallery(images(3), { touch: false });
    expect(pointerLayout.get(".gallery-close").classes()).not.toContain(
      "touch-target",
    );
    pointerLayout.unmount();
  });
});

describe("the gallery's video items", () => {
  const video: ArticleMediaItem = {
    kind: "video",
    src: "https://cdn.example/clip.webm",
    poster: "https://img.example/poster.jpg",
  };

  it("shows a video with the reading pane's controls and no autoplay", () => {
    const wrapper = mountGallery([video]);

    const el = wrapper.get("video");
    expect(el.attributes("controls")).toBe("");
    expect(el.attributes("preload")).toBe("metadata");
    expect(el.attributes("playsinline")).toBe("");
    expect(el.attributes("autoplay")).toBeUndefined();
    expect(el.attributes("poster")).toBe(video.poster);
    expect(el.attributes("src")).toBe(video.src);
    wrapper.unmount();
  });

  it("does not close when the video's own surface is tapped", () => {
    const wrapper = mountGallery([video]);

    wrapper.get("video").trigger("click");

    expect(wrapper.emitted("close")).toBeUndefined();
    wrapper.unmount();
  });

  it("pauses the video when the reader switches away from it", async () => {
    const pause = vi.spyOn(HTMLMediaElement.prototype, "pause");
    const wrapper = mountGallery([video, images(1)[0]]);

    dragOn(wrapper.element, [300, 450], [200, 452]);
    await wrapper.vm.$nextTick();

    expect(wrapper.get(".gallery-count").text()).toBe("2 / 2");
    expect(pause).toHaveBeenCalled();
    wrapper.unmount();
  });

  it("pauses the video when the gallery closes", () => {
    const pause = vi.spyOn(HTMLMediaElement.prototype, "pause");
    const wrapper = mountGallery([video]);

    wrapper.get(".gallery-close").trigger("click");

    expect(wrapper.emitted("close")).toHaveLength(1);
    expect(pause).toHaveBeenCalled();
    wrapper.unmount();
  });
});

describe("switching gallery items by dragging", () => {
  it("shows the next item for a leftward drag and reports the travel", async () => {
    const wrapper = mountGallery(images(3));

    press(wrapper.element, 300, 450);
    pointer("pointermove", window, 200, 452);
    await wrapper.vm.$nextTick();
    expect(wrapper.get(".gallery-stage").attributes("style")).toContain(
      "translateX(-100px)",
    );

    pointer("pointerup", window, 200, 452);
    await wrapper.vm.$nextTick();
    expect(wrapper.get(".gallery-count").text()).toBe("2 / 3");
    expect(wrapper.get(".gallery-image").attributes("src")).toBe(
      "https://img.example/2.jpg",
    );
    wrapper.unmount();
  });

  it("shows the previous item for a rightward drag", async () => {
    const wrapper = mountGallery(images(3), { initialIndex: 2 });

    dragOn(wrapper.element, [100, 450], [200, 452]);
    await wrapper.vm.$nextTick();

    expect(wrapper.get(".gallery-count").text()).toBe("2 / 3");
    wrapper.unmount();
  });

  it("leaves the first item alone for a rightward drag and returns it to rest", async () => {
    const wrapper = mountGallery(images(3));

    dragOn(wrapper.element, [100, 450], [200, 452]);
    await wrapper.vm.$nextTick();

    expect(wrapper.get(".gallery-count").text()).toBe("1 / 3");
    // An end is an absence, not a distance: the item never left its place.
    expect(wrapper.get(".gallery-stage").attributes("style")).toContain(
      "translateX(0px)",
    );
    wrapper.unmount();
  });

  it("returns a short drag to rest without switching", async () => {
    const wrapper = mountGallery(images(3));

    press(wrapper.element, 300, 450);
    pointer("pointermove", window, 270, 452);
    await wrapper.vm.$nextTick();
    expect(wrapper.get(".gallery-stage").attributes("style")).toContain(
      "translateX(-30px)",
    );

    pointer("pointerup", window, 270, 452);
    await wrapper.vm.$nextTick();
    expect(wrapper.get(".gallery-count").text()).toBe("1 / 3");
    expect(wrapper.get(".gallery-stage").attributes("style")).toContain(
      "translateX(0px)",
    );
    wrapper.unmount();
  });

  it("switches nothing for a vertical drag", async () => {
    const wrapper = mountGallery(images(3));

    dragOn(wrapper.element, [200, 300], [204, 440]);
    await wrapper.vm.$nextTick();

    expect(wrapper.get(".gallery-count").text()).toBe("1 / 3");
    expect(wrapper.emitted("close")).toBeUndefined();
    wrapper.unmount();
  });
});
