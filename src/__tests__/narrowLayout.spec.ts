import { mount, type VueWrapper } from "@vue/test-utils";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { nextTick } from "vue";
import App from "../App.vue";
import EntryList from "../components/EntryList.vue";
import ReadingPane from "../components/ReadingPane.vue";
import Sidebar from "../components/Sidebar.vue";
import TouchMenu from "../components/TouchMenu.vue";
import type { Entry } from "../api";
import { NOTICE_LINGER_MS } from "../lib/notice";
import {
  FakeBackend,
  FakeIntersectionObserver,
  flush,
  installViewport,
  stubScrollGeometry,
  type InstalledViewport,
} from "./fakeBackend";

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

/** The viewport every test in this file starts from: a phone. */
let viewport: InstalledViewport;
let backend: FakeBackend;

/** A desktop window: wide, three columns, a pointer and a keyboard. */
function desktop() {
  viewport.set({ narrow: false, coarseNarrow: false, coarse: false });
}

/** A phone: narrow, no hovering pointer. */
function phone() {
  viewport.set({ narrow: true, coarseNarrow: true, coarse: true });
}

function build() {
  backend = new FakeBackend({ entries: 12, feeds: 1 });
  harness.backend = backend;
}

async function mountApp(): Promise<VueWrapper> {
  build();
  const wrapper = mount(App, { attachTo: document.body });
  await flush();
  return wrapper;
}

/** Mount with every entry carrying a picture, so the gallery opens the way a
 *  reader opens it — by tapping the image in the article. */
async function mountAppWithPictures(): Promise<VueWrapper> {
  backend = new FakeBackend({ entries: 12, feeds: 1 });
  for (const entry of backend.entries) {
    entry.content_html =
      '<p><img src="https://img.example/a.jpg" alt="a picture"></p>';
  }
  harness.backend = backend;
  const wrapper = mount(App, { attachTo: document.body });
  await flush();
  return wrapper;
}

function sidebar(wrapper: VueWrapper) {
  return wrapper.findComponent(Sidebar);
}

function list(wrapper: VueWrapper) {
  return wrapper.findComponent(EntryList);
}

function pane(wrapper: VueWrapper) {
  return wrapper.findComponent(ReadingPane);
}

/** A Chrome-based Android WebView: the platform whose own back action makes
 *  the reading screen's arrow redundant. */
const ANDROID_UA =
  "Mozilla/5.0 (Linux; Android 16; Medium_Phone_API_37.0) AppleWebKit/537.36 " +
  "(KHTML, like Gecko) Chrome/141.0.0.0 Mobile Safari/537.36";

/** Pretend to be on Android. Called before mounting: the app reads the user
 *  agent once, while its setup runs. */
function android() {
  vi.stubGlobal("navigator", { userAgent: ANDROID_UA });
}

beforeEach(() => {
  FakeIntersectionObserver.reset();
  vi.stubGlobal("IntersectionObserver", FakeIntersectionObserver);
  stubScrollGeometry(false);
  // Narrow by default in this file: every test here is about the one-pane
  // layout, and a phone is narrow and coarse.
  viewport = installViewport({ narrow: true, coarseNarrow: true, coarse: true });
});

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  vi.useRealTimers();
  delete document.documentElement.dataset.layout;
  delete document.documentElement.dataset.input;
});

describe("narrow layout", () => {
  it("publishes the layout to the document", async () => {
    await mountApp();
    expect(document.documentElement.dataset.layout).toBe("narrow");
  });

  it("does not offer the keyboard reference on a touch-only layout", async () => {
    // A phone: narrow and no hovering pointer. No visible affordance may imply
    // that shortcuts are how the app is used.
    const wrapper = await mountApp();

    expect(wrapper.text()).not.toContain("Keyboard");
    expect(wrapper.text()).not.toMatch(/press \?/i);

    document.dispatchEvent(
      new KeyboardEvent("keydown", { key: "?", bubbles: true }),
    );
    await nextTick();

    expect(document.querySelector(".help-overlay")).toBeNull();
  });

  it("still offers the keyboard reference to a narrow layout with a keyboard", async () => {
    // A phone with a physical keyboard, or a narrow desktop window.
    viewport.hover.matches = true;
    await mountApp();

    document.dispatchEvent(
      new KeyboardEvent("keydown", { key: "?", bubbles: true }),
    );
    await nextTick();

    expect(document.querySelector(".help-overlay")).not.toBeNull();
  });

  it("shows one pane: the list, with no drawer and no reading pane", async () => {
    const wrapper = await mountApp();

    expect(list(wrapper).isVisible()).toBe(true);
    expect(sidebar(wrapper).isVisible()).toBe(false);
    expect(pane(wrapper).isVisible()).toBe(false);
    expect(wrapper.find(".drawer-backdrop").exists()).toBe(false);
  });

  it("opens the drawer from the list header and closes it on the backdrop", async () => {
    const wrapper = await mountApp();

    await wrapper.get(".nav-toggle").trigger("click");
    expect(sidebar(wrapper).isVisible()).toBe(true);
    expect(wrapper.find(".drawer-backdrop").exists()).toBe(true);

    await wrapper.get(".drawer-backdrop").trigger("click");
    expect(sidebar(wrapper).isVisible()).toBe(false);
    expect(wrapper.find(".drawer-backdrop").exists()).toBe(false);
  });

  it("closes the drawer and loads the new selection when a feed is chosen", async () => {
    const wrapper = await mountApp();
    await wrapper.get(".nav-toggle").trigger("click");
    const before = backend.calls.filter((c) => c.cmd === "list_entries").length;

    sidebar(wrapper).vm.$emit("select", { kind: "feed", id: 1 });
    await flush();

    expect(sidebar(wrapper).isVisible()).toBe(false);
    expect(list(wrapper).isVisible()).toBe(true);
    expect(
      backend.calls.filter((c) => c.cmd === "list_entries").length,
    ).toBeGreaterThan(before);
  });

  /**
   * The bottom bar's own route to Starred: the drawer stays where it is, and
   * the selection made in the drawer is the one the toggle comes back to.
   */
  it("reaches Starred from the bottom bar and returns to the drawer's feed", async () => {
    const wrapper = await mountApp();
    const bar = wrapper.get(".list-header");

    // Every control the bar carries on a triage list.
    expect(bar.find(".nav-toggle").exists()).toBe(true);
    expect(bar.find(".filter-toggle").exists()).toBe(true);
    expect(bar.find(".starred-toggle").exists()).toBe(true);
    expect(bar.find(".mark-rendered").exists()).toBe(true);

    await bar.get(".starred-toggle").trigger("click");
    await flush();

    expect(sidebar(wrapper).props("selection")).toEqual({ kind: "starred" });
    // The Starred view has no unread filter and no batch action to offer.
    expect(wrapper.find(".filter-toggle").exists()).toBe(false);
    expect(wrapper.find(".mark-rendered").exists()).toBe(false);
    expect(wrapper.get(".starred-toggle").attributes("aria-label")).toBe(
      "Return to All entries",
    );

    // A feed chosen from the drawer is what the toggle is now ready to return to.
    await wrapper.get(".nav-toggle").trigger("click");
    sidebar(wrapper).vm.$emit("select", { kind: "feed", id: 1 });
    await flush();
    expect(sidebar(wrapper).isVisible()).toBe(false);

    await wrapper.get(".starred-toggle").trigger("click");
    await flush();
    expect(wrapper.get(".starred-toggle").attributes("aria-label")).toBe(
      "Return to Feed 1",
    );

    await wrapper.get(".starred-toggle").trigger("click");
    await flush();
    expect(sidebar(wrapper).props("selection")).toEqual({ kind: "feed", id: 1 });
  });

  it("opens the reading screen on a row tap and returns to the list", async () => {
    const wrapper = await mountApp();
    const row = wrapper.get(".entry");

    await row.trigger("click");
    await flush();

    expect(pane(wrapper).isVisible()).toBe(true);
    expect(list(wrapper).isVisible()).toBe(false);
    expect(pane(wrapper).props("narrow")).toBe(true);

    pane(wrapper).vm.$emit("close");
    await nextTick();

    expect(pane(wrapper).isVisible()).toBe(false);
    expect(list(wrapper).isVisible()).toBe(true);
    // The row the reader came from is still the selected one.
    expect(list(wrapper).props("selectedEntryId")).not.toBeNull();
  });

  it("offers the reading screen its own way back where the platform has none", async () => {
    // jsdom reports a desktop user agent: no system back action, so the arrow
    // is the only route back to the list.
    const wrapper = await mountApp();
    await wrapper.get(".entry").trigger("click");
    await flush();

    const back = pane(wrapper).get(".back");
    expect(back.attributes("aria-label")).toBe("Back to entry list");
    // The slot holds one thing or the other, never both.
    expect(wrapper.find(".pane-unread").exists()).toBe(false);

    await back.trigger("click");
    await nextTick();
    expect(list(wrapper).isVisible()).toBe(true);
  });

  it("shows the list's total unread count on the narrow filter control", async () => {
    // 300 entries, a third start read: 200 unread, and one batch of rows is
    // loaded. The badge is the scope's total; the batch mark is the loaded rows.
    backend = new FakeBackend({ entries: 300, feeds: 1 });
    harness.backend = backend;
    const wrapper = mount(App, { attachTo: document.body });
    await flush();

    expect(list(wrapper).props("unreadTotal")).toBe(200);
    expect(wrapper.get(".filter-toggle .filter-badge").text()).toBe("200");
    // All 50 loaded rows are unread in this scope.
    expect(wrapper.get(".mark-rendered").text()).toContain("50");
    // The drawer stays the place for per-scope figures; the badge is inside
    // the filter control, not a new control in the bar.
    expect(wrapper.findAll(".list-header .filter-toggle")).toHaveLength(1);
  });

  it("hides the badge where the selection has no unread figure", async () => {
    const wrapper = await mountApp();

    sidebar(wrapper).vm.$emit("select", { kind: "starred" });
    await flush();

    expect(wrapper.find(".filter-toggle").exists()).toBe(false);
    expect(wrapper.find(".filter-badge").exists()).toBe(false);
  });

  it("shows pending rows when the reading screen closes onto the top of the list", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const wrapper = await mountApp();
    const first = list(wrapper).props("entries")[0] as { id: number };
    await wrapper.get(".entry").trigger("click");
    await flush();
    expect(pane(wrapper).isVisible()).toBe(true);
    const loaded = (list(wrapper).props("entries") as { id: number }[]).map((r) => r.id);

    // A run stores one new entry while the reader is reading it: counts move,
    // rows stay, and the new row waits.
    backend.entries.push({
      id: 13,
      feed_id: 1,
      title: "Entry 13",
      link: null,
      content_html: "<p>Body 13</p>",
      excerpt: "Body 13",
      image_url: null,
      published_at: "2026-01-02T00:00:00+00:00",
      sort_key: "2026-01-02T00:00:00+00:00",
      is_read: false,
      is_starred: false,
    });
    backend.defaultRefresh = { new_entries: 1 };
    wrapper.findComponent(Sidebar).vm.$emit("force-refresh-all");
    await vi.advanceTimersByTimeAsync(250);
    await flush();

    expect((list(wrapper).props("entries") as { id: number }[]).map((r) => r.id)).toEqual(
      loaded,
    );
    expect(pane(wrapper).props("entry")?.id).toBe(first.id);

    // Back on the list, which is at its top: the pending row appears now.
    await pane(wrapper).get(".back").trigger("click");
    await flush();

    const after = (list(wrapper).props("entries") as { id: number }[]).map((r) => r.id);
    expect(after[0]).toBe(13);
    expect(after.slice(1)).toEqual(loaded);
  });

  it("passes the layout down so rows and header can adapt", async () => {
    const wrapper = await mountApp();

    expect(list(wrapper).props("narrow")).toBe(true);
    expect(wrapper.get(".list-header").classes()).toContain("narrow-header");
    expect(wrapper.get(".entry").classes()).toContain("narrow-row");
    // The one-pane layout refreshes by pulling the list, so the text button is
    // not offered there.
    expect(wrapper.find(".refresh-all").exists()).toBe(false);
  });

  it("keeps an open entry when the viewport becomes wide again", async () => {
    const wrapper = await mountApp();
    await wrapper.get(".entry").trigger("click");
    await flush();
    expect(pane(wrapper).isVisible()).toBe(true);

    desktop();
    await nextTick();

    expect(document.documentElement.dataset.layout).toBe("wide");
    // All three columns are on screen at once, with the same entry open.
    expect(sidebar(wrapper).isVisible()).toBe(true);
    expect(list(wrapper).isVisible()).toBe(true);
    expect(pane(wrapper).isVisible()).toBe(true);
  });

  it("closes the drawer when the viewport becomes wide", async () => {
    const wrapper = await mountApp();
    await wrapper.get(".nav-toggle").trigger("click");
    expect(wrapper.find(".drawer-backdrop").exists()).toBe(true);

    desktop();
    await nextTick();

    expect(wrapper.find(".drawer-backdrop").exists()).toBe(false);
    expect(sidebar(wrapper).isVisible()).toBe(true);
  });

  it("leaves the reader closed when the viewport becomes narrow with no entry open", async () => {
    desktop();
    const wrapper = await mountApp();
    expect(pane(wrapper).isVisible()).toBe(true);

    phone();
    await nextTick();

    expect(pane(wrapper).isVisible()).toBe(false);
    expect(list(wrapper).isVisible()).toBe(true);
  });
});

/** The system back action reaches the WebView as a history pop. */
function systemBack() {
  window.dispatchEvent(new PopStateEvent("popstate"));
}

describe("narrow layout back navigation", () => {
  it("closes the drawer", async () => {
    const wrapper = await mountApp();
    await wrapper.get(".nav-toggle").trigger("click");
    expect(sidebar(wrapper).isVisible()).toBe(true);

    systemBack();
    await nextTick();

    expect(sidebar(wrapper).isVisible()).toBe(false);
    expect(list(wrapper).isVisible()).toBe(true);
  });

  it("closes the reading screen before the drawer", async () => {
    const wrapper = await mountApp();
    await wrapper.get(".entry").trigger("click");
    await flush();
    expect(pane(wrapper).isVisible()).toBe(true);

    systemBack();
    await nextTick();

    expect(pane(wrapper).isVisible()).toBe(false);
    expect(list(wrapper).isVisible()).toBe(true);
  });

  it("closes a dialog before anything under it", async () => {
    const wrapper = await mountApp();
    await wrapper.get(".entry").trigger("click");
    await flush();

    sidebar(wrapper).vm.$emit("openSettings");
    await nextTick();
    // The dialog teleports to <body>, so it is outside the wrapper's tree.
    expect(document.querySelector(".dialog-overlay")).not.toBeNull();

    systemBack();
    await nextTick();

    expect(document.querySelector(".dialog-overlay")).toBeNull();
    // The reading screen underneath was not touched.
    expect(pane(wrapper).isVisible()).toBe(true);
  });

  it("pushes one history entry per open layer", async () => {
    const wrapper = await mountApp();
    const before = window.history.length;

    await wrapper.get(".nav-toggle").trigger("click");
    await nextTick();

    expect(window.history.length).toBe(before + 1);
  });

  it("closes the media gallery before the reading screen", async () => {
    const wrapper = await mountAppWithPictures();
    await wrapper.get(".entry").trigger("click");
    await flush();
    await pane(wrapper).get(".content img").trigger("click");
    await nextTick();
    expect(document.querySelector(".media-gallery")).not.toBeNull();

    systemBack();
    await nextTick();

    expect(document.querySelector(".media-gallery")).toBeNull();
    // The reading screen underneath was not touched.
    expect(pane(wrapper).isVisible()).toBe(true);

    systemBack();
    await nextTick();

    expect(pane(wrapper).isVisible()).toBe(false);
    expect(list(wrapper).isVisible()).toBe(true);
  });

  it("drops the gallery's history entry when a control closes it", async () => {
    const wrapper = await mountAppWithPictures();
    await wrapper.get(".entry").trigger("click");
    await flush();
    await pane(wrapper).get(".content img").trigger("click");
    await nextTick();

    await wrapper.get(".gallery-close").trigger("click");
    // Let the mirror's own history pop land, so a stray one would show now.
    await flush();

    expect(document.querySelector(".media-gallery")).toBeNull();
    // The pop the close caused must not have closed the reading screen too.
    expect(pane(wrapper).isVisible()).toBe(true);

    // The next back closes the reading screen, as if nothing were stale.
    systemBack();
    await nextTick();
    expect(pane(wrapper).isVisible()).toBe(false);
  });

  it("returns the keyboard to the image the gallery was opened from", async () => {
    const wrapper = await mountAppWithPictures();
    await wrapper.get(".entry").trigger("click");
    await flush();
    const img = pane(wrapper).get(".content img");
    await img.trigger("click");
    await nextTick();
    expect(document.activeElement).toBe(wrapper.get(".gallery-close").element);

    await wrapper.get(".gallery-close").trigger("click");
    await nextTick();

    expect(document.activeElement).toBe(img.element);
  });
});

/**
 * On a platform with its own back action the reading screen's first slot is
 * free, and it reports what the list behind the screen still holds. The figure
 * comes from the same counts the sidebar badges use, so the number the reader
 * saw before opening an entry is the number the screen shows.
 */
describe("reading screen unread figure", () => {
  it("replaces the arrow on a platform that has a back action", async () => {
    android();
    const wrapper = await mountApp();
    await wrapper.get(".entry").trigger("click");
    await flush();

    expect(wrapper.find(".back").exists()).toBe(false);
    // Twelve seeded entries, every third start read: eight unread, one of them
    // the entry that was just opened.
    expect(wrapper.get(".pane-unread").text()).toBe("7 unread");
    expect(wrapper.get(".pane-unread").attributes("aria-label")).toBe(
      "7 unread entries in this list",
    );
  });

  it("leaves the system back action as the way out", async () => {
    android();
    const wrapper = await mountApp();
    await wrapper.get(".entry").trigger("click");
    await flush();
    expect(wrapper.find(".back").exists()).toBe(false);

    systemBack();
    await nextTick();
    await flush();

    expect(pane(wrapper).isVisible()).toBe(false);
    expect(list(wrapper).isVisible()).toBe(true);
    expect(list(wrapper).props("selectedEntryId")).not.toBeNull();
  });

  it("reports a feed's own unread entries, not the library's", async () => {
    android();
    const wrapper = await mountApp();
    // A second feed, holding the even-numbered entries.
    backend.feeds.push({
      ...backend.feeds[0],
      id: 2,
      url: "https://f2.example/feed",
      title: "Feed 2",
    });
    for (const entry of backend.entries) if (entry.id % 2 === 0) entry.feed_id = 2;

    sidebar(wrapper).vm.$emit("select", { kind: "feed", id: 2 });
    await flush();
    await wrapper.get(".entry").trigger("click");
    await flush();

    // Feed 2 holds 2, 4, 6, 8, 10, 12; only 6 and 12 start read, so four were
    // unread and the one opened leaves three.
    expect(wrapper.get(".pane-unread").text()).toBe("3 unread");
  });

  it("reports a folder's aggregated unread entries", async () => {
    android();
    const wrapper = await mountApp();
    backend.feeds.push({
      ...backend.feeds[0],
      id: 2,
      url: "https://f2.example/feed",
      title: "Feed 2",
    });
    for (const entry of backend.entries) if (entry.id % 2 === 0) entry.feed_id = 2;
    backend.folders.push({ id: 7, name: "News", unread_count: 0, feeds: [] });
    for (const feed of backend.feeds) feed.folder_id = 7;

    sidebar(wrapper).vm.$emit("select", { kind: "folder", id: 7 });
    await flush();
    await wrapper.get(".entry").trigger("click");
    await flush();

    expect(wrapper.get(".pane-unread").text()).toBe("7 unread");
  });

  it("shows nothing on the Starred shelf, which has no unread state", async () => {
    android();
    const wrapper = await mountApp();
    backend.entries[0].is_starred = true;

    sidebar(wrapper).vm.$emit("select", { kind: "starred" });
    await flush();
    await wrapper.get(".entry").trigger("click");
    await flush();

    expect(pane(wrapper).props("unread")).toBeNull();
    expect(wrapper.find(".pane-unread").exists()).toBe(false);
    expect(wrapper.find(".back").exists()).toBe(false);
  });

  it("shows nothing when the selection has nothing left unread", async () => {
    android();
    const wrapper = await mountApp();
    for (const entry of backend.entries) entry.is_read = true;

    sidebar(wrapper).vm.$emit("select", { kind: "all" });
    await flush();
    // The unread filter would empty the list, so read what the library holds.
    list(wrapper).vm.$emit("setView", "all");
    await flush();
    await wrapper.get(".entry").trigger("click");
    await flush();

    expect(wrapper.find(".pane-unread").exists()).toBe(false);
  });

  it("does not navigate or mark anything when the figure is tapped", async () => {
    android();
    const wrapper = await mountApp();
    await wrapper.get(".entry").trigger("click");
    await flush();
    const figure = wrapper.get(".pane-unread");

    expect(figure.element.tagName).not.toBe("BUTTON");
    expect(figure.element.tagName).not.toBe("A");
    expect(figure.attributes("tabindex")).toBeUndefined();

    const calls = backend.calls.length;
    await figure.trigger("click");
    await flush();

    expect(pane(wrapper).isVisible()).toBe(true);
    expect(backend.calls.length).toBe(calls);
  });
});

/** The header's first slot holds one of two things, decided by props alone. */
describe("reading screen header slot", () => {
  const entry: Entry = {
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
  };

  function header(props: Record<string, unknown>) {
    return mount(ReadingPane, { props: { entry, feed: null, ...props } });
  }

  it("never shows the arrow and the figure together", () => {
    for (const narrow of [true, false]) {
      for (const hasSystemBack of [true, false]) {
        const wrapper = header({ narrow, hasSystemBack, unread: 5 });
        const arrow = wrapper.find(".back").exists();
        const figure = wrapper.find(".pane-unread").exists();

        expect(arrow && figure).toBe(false);
        expect(arrow).toBe(narrow && !hasSystemBack);
        expect(figure).toBe(narrow && hasSystemBack);
        wrapper.unmount();
      }
    }
  });

  it("hides the figure when there is nothing left to report", () => {
    for (const unread of [0, null]) {
      const wrapper = header({ narrow: true, hasSystemBack: true, unread });
      expect(wrapper.find(".pane-unread").exists()).toBe(false);
      wrapper.unmount();
    }
  });

  it("states what the number counts, without announcing every change", () => {
    const wrapper = header({ narrow: true, hasSystemBack: true, unread: 1 });
    const figure = wrapper.get(".pane-unread");

    expect(figure.element.tagName).toBe("P");
    expect(figure.attributes("role")).toBeUndefined();
    expect(figure.attributes("aria-live")).toBeUndefined();
    expect(figure.text()).toBe("1 unread");
    expect(figure.attributes("aria-label")).toBe("1 unread entry in this list");
  });
});

/**
 * On a narrow layout the reading screen's chrome is a fixed header: the title
 * on its first line, the meta line with the menu control and the figure that
 * says how to get back on the second, and the star as the floating control at
 * the foot of the article. jsdom sees structure, not CSS — where the header
 * sits and where the control sits are measured on the emulator — so these
 * assert what belongs where in the DOM: one title, in the header; the star, at
 * the foot; the wide header, untouched.
 */
describe("reading screen header", () => {
  it("renders the title once, in the fixed header", async () => {
    const wrapper = await mountApp();
    await wrapper.get(".entry").trigger("click");
    await flush();

    const titles = pane(wrapper).findAll(".pane-title");
    expect(titles).toHaveLength(1);
    expect(titles[0].element.closest(".pane-header")).not.toBeNull();
    expect(pane(wrapper).find("article.content .pane-title").exists()).toBe(
      false,
    );
  });

  it("keeps the title in the header on a wide layout", async () => {
    desktop();
    const wrapper = await mountApp();
    await wrapper.get(".entry").trigger("click");
    await flush();

    const titles = pane(wrapper).findAll(".pane-title");
    expect(titles).toHaveLength(1);
    expect(titles[0].element.closest(".pane-header")).not.toBeNull();
    expect(pane(wrapper).find("article.content .pane-title").exists()).toBe(
      false,
    );
    // The wide header still holds everything: title, meta line, both toggles.
    expect(pane(wrapper).find(".pane-header .pane-sub").exists()).toBe(true);
    expect(pane(wrapper).find(".pane-header .star-toggle").exists()).toBe(true);
    expect(pane(wrapper).find(".pane-header .read-toggle").exists()).toBe(true);
  });

  it("carries the meta line and the controls in the header", async () => {
    const wrapper = await mountApp();
    await wrapper.get(".entry").trigger("click");
    await flush();

    const header = pane(wrapper).get(".pane-header");
    expect(header.classes()).toContain("one-pane");
    // The second line's contents, all of it: feed and date…
    expect(header.get(".pane-sub").text()).toContain("Feed");
    // …the control that opens the menu (the read toggle and the steps stay in
    // the menu on narrow), and the title the header is about.
    expect(header.find(".menu-toggle").exists()).toBe(true);
    expect(header.find(".pane-title").exists()).toBe(true);
    // The star is not here: it is the floating control at the foot of the
    // article, where a thumb already is.
    expect(header.find(".star-toggle").exists()).toBe(false);
    expect(pane(wrapper).find(".star-fab").exists()).toBe(true);
  });

  it("opens the original article from the title in the header", async () => {
    const wrapper = await mountApp();
    await wrapper.get(".entry").trigger("click");
    await flush();

    const title = pane(wrapper).get(".pane-title-link");
    const href = title.attributes("href");
    await title.trigger("click");

    const opened = pane(wrapper).emitted("openLink");
    expect(opened?.[0]).toEqual([href]);
  });
});

/**
 * The floating notices (undo, refresh, sync) must ride above whatever is at the
 * foot of the screen: the list's bar publishes its height as `--action-bar-h`
 * on the document, and the stack's offset reads that custom property — falling
 * back to 0, its original offset, where there is no bar. The reading screen has
 * no bar at all, so it publishes nothing and the stack sits at that original
 * offset, above which the star control rides on its own property. jsdom
 * measures no layout and never injects the stylesheet, so what belongs here is
 * the published property; the positions are measured on the emulator.
 */
describe("foot bar height for the floating notices", () => {
  class FakeResizeObserver {
    static instances: FakeResizeObserver[] = [];
    target: Element | null = null;
    constructor(private callback: ResizeObserverCallback) {
      FakeResizeObserver.instances.push(this);
    }
    observe(target: Element) {
      this.target = target;
    }
    disconnect() {
      /* keeps the last instance observable for the assertions below */
    }
    trigger() {
      this.callback([], this as unknown as ResizeObserver);
    }
  }

  /** The observer watching a given element, if any. The notice stack observes
   *  itself as well, so "the last one created" is no way to find a bar. */
  function observerFor(target: Element): FakeResizeObserver | undefined {
    return FakeResizeObserver.instances.find(
      (instance) => instance.target === target,
    );
  }

  beforeEach(() => {
    FakeResizeObserver.instances = [];
    vi.stubGlobal("ResizeObserver", FakeResizeObserver);
  });

  /** What the bar's height publishes as, once the bar reports one. */
  function publishHeight(bar: { element: Element }, height: number): string {
    Object.defineProperty(bar.element, "offsetHeight", {
      value: height,
      configurable: true,
    });
    const observer = observerFor(bar.element);
    expect(observer, "an observer watches that bar").toBeTruthy();
    observer!.trigger();
    return document.documentElement.style.getPropertyValue("--action-bar-h");
  }

  it("publishes the list bar's height on a phone", async () => {
    const wrapper = await mountApp();
    await flush();

    expect(publishHeight(wrapper.get(".list-header"), 96)).toBe("96px");
    expect(observerFor(wrapper.get(".list-header").element)).toBeDefined();
  });

  it("publishes nothing while the reading screen is open", async () => {
    const wrapper = await mountApp();
    await flush();
    await wrapper.get(".entry").trigger("click");
    await flush();

    // The reading screen has no bar: the property is dropped rather than
    // repointed at the header, and no observer watches one.
    expect(
      document.documentElement.style.getPropertyValue("--action-bar-h"),
    ).toBe("");
    expect(
      observerFor(pane(wrapper).get(".pane-header").element),
    ).toBeUndefined();

    // Leaving it starts the list publishing again.
    pane(wrapper).vm.$emit("close");
    await flush();
    expect(publishHeight(wrapper.get(".list-header"), 96)).toBe("96px");
  });

  it("publishes nothing on a wide layout, leaving the original offset", async () => {
    desktop();
    const wrapper = await mountApp();
    await flush();

    // No bar, so nothing watches one — the notice stack watches itself.
    expect(
      document.documentElement.style.getPropertyValue("--action-bar-h"),
    ).toBe("");
    expect(observerFor(wrapper.get(".list-header").element)).toBeUndefined();

    // And returning to a phone starts publishing again.
    phone();
    await flush();
    expect(publishHeight(wrapper.get(".list-header"), 96)).toBe("96px");
  });
});

/**
 * The reading screen's floating star rides above the notice column, so the
 * column publishes its own height while it holds a report and publishes
 * nothing when it is empty — the star's offset reads that property and falls
 * back to its resting value without one. jsdom lays out nothing, so the height
 * is a value the test gives the element; what belongs here is that the property
 * follows it. The positions are measured on the emulator.
 */
describe("notice height for the floating star", () => {
  it("publishes while it holds a report and drops when it is empty", async () => {
    // Fake timers from the start: the undo offer arms its window when it is
    // mounted, so a clock installed afterwards would control nothing.
    vi.useFakeTimers({ shouldAdvanceTime: true });

    const wrapper = await mountApp();
    await flush();

    const stack = wrapper.get(".notice-stack").element;
    // Nothing reported yet: no height at all, so the star keeps the offset it
    // rests at.
    expect(
      document.documentElement.style.getPropertyValue("--notice-stack-h"),
    ).toBe("");

    Object.defineProperty(stack, "offsetHeight", {
      value: 56,
      configurable: true,
    });

    // A batch mark is a report: the undo offer gives the column a height.
    await wrapper.get(".mark-rendered").trigger("click");
    await flush();
    expect(
      document.documentElement.style.getPropertyValue("--notice-stack-h"),
    ).toBe("56px");

    // The offer withdraws on its own. The column empties, the property goes
    // with it, and the star drops back down.
    vi.advanceTimersByTime(NOTICE_LINGER_MS + 1);
    await flush();
    expect(
      document.documentElement.style.getPropertyValue("--notice-stack-h"),
    ).toBe("");

    vi.useRealTimers();
  });
});

/**
 * Android's back button asks the page instead of the WebView history, because
 * this WebView does not record `pushState` entries as navigable. The page
 * answers with one boolean: did it close a layer?
 */
function pageBack(): boolean {
  const handler = (
    window as unknown as { __closeTopLayer?: () => boolean }
  ).__closeTopLayer;
  expect(typeof handler).toBe("function");
  return (handler as () => boolean)();
}

describe("android back bridge", () => {
  it("closes the reading screen and reports that it did", async () => {
    android();
    const wrapper = await mountApp();
    await wrapper.get(".entry").trigger("click");
    await flush();
    expect(pane(wrapper).isVisible()).toBe(true);

    expect(pageBack()).toBe(true);
    await nextTick();
    await flush();

    expect(pane(wrapper).isVisible()).toBe(false);
    expect(list(wrapper).isVisible()).toBe(true);
    expect(list(wrapper).props("selectedEntryId")).not.toBeNull();
  });

  it("closes one layer per call, then reports nothing to close", async () => {
    const wrapper = await mountApp();
    await wrapper.get(".nav-toggle").trigger("click");
    await wrapper.get(".entry").trigger("click");
    await flush();

    // The reading screen sits over the drawer, so it goes first.
    expect(pageBack()).toBe(true);
    await nextTick();
    await flush();
    expect(pane(wrapper).isVisible()).toBe(false);
    expect(sidebar(wrapper).isVisible()).toBe(true);

    expect(pageBack()).toBe(true);
    await nextTick();
    expect(sidebar(wrapper).isVisible()).toBe(false);

    expect(pageBack()).toBe(false);
  });

  it("closes the reading screen's action menu before the screen", async () => {
    android();
    const wrapper = await mountApp();
    await wrapper.get(".entry").trigger("click");
    await flush();

    await pane(wrapper).get(".menu-toggle").trigger("click");
    await nextTick();
    expect(wrapper.findComponent(TouchMenu).exists()).toBe(true);

    // The sheet is the topmost layer, so it goes first and the article stays.
    expect(pageBack()).toBe(true);
    await nextTick();
    expect(wrapper.findComponent(TouchMenu).exists()).toBe(false);
    expect(pane(wrapper).isVisible()).toBe(true);

    expect(pageBack()).toBe(true);
    await nextTick();
    await flush();
    expect(pane(wrapper).isVisible()).toBe(false);
    expect(list(wrapper).isVisible()).toBe(true);
  });

  it("reports nothing to close on the wide layout", async () => {
    desktop();
    await mountApp();

    // Three columns are not layers: the platform's back may leave the app.
    expect(pageBack()).toBe(false);
  });
});

/**
 * The list reveals the selected row whenever it becomes visible again — the
 * invariant behind every exit route from the reading screen. jsdom has no
 * layout, so what can be observed is the request: the row asked for and the
 * options it carries. The recorder is cleared right before each exit, so a
 * record can only come from the reveal on the way out, never from the cursor
 * move that preceded it (the list's own cursor watch fires at that moment
 * too, against the then-hidden list).
 */
describe("revealing the list when it becomes visible again", () => {
  let revealed: { id: string; block?: string }[] = [];
  let originalScrollIntoView: unknown;

  beforeEach(() => {
    revealed = [];
    originalScrollIntoView = Element.prototype.scrollIntoView;
    Object.defineProperty(Element.prototype, "scrollIntoView", {
      value: function (this: Element, options?: ScrollIntoViewOptions) {
        const id = this.getAttribute("data-entry-id");
        if (id !== null) revealed.push({ id, block: options?.block });
      },
      writable: true,
      configurable: true,
    });
  });

  afterEach(() => {
    if (originalScrollIntoView === undefined) {
      delete (Element.prototype as { scrollIntoView?: unknown }).scrollIntoView;
    } else {
      Object.defineProperty(Element.prototype, "scrollIntoView", {
        value: originalScrollIntoView,
        writable: true,
        configurable: true,
      });
    }
  });

  /** Open the first entry, step to the next one as a swipe does, and return
   *  the id of the entry last read — with the recorder cleared, so only the
   *  way out of the reading screen can add records. */
  async function openAndStep(wrapper: VueWrapper): Promise<number> {
    await wrapper.get(".entry").trigger("click");
    await flush();
    pane(wrapper).vm.$emit("next");
    await flush();
    const id = list(wrapper).props("selectedEntryId") as number | null;
    expect(typeof id).toBe("number");
    revealed.length = 0;
    return id as number;
  }

  /** What the way out must look like: the entry last read was asked for, and
   *  asked for with `block: "nearest"` — the spec's "leave the list's scroll
   *  position alone when the row is already visible", as far as jsdom can
   *  show it. A change to `center` or `start` fails here. */
  function expectRevealed(lastRead: number): void {
    const requests = revealed.filter((r) => r.id === String(lastRead));
    expect(requests.length).toBeGreaterThan(0);
    expect(requests.every((r) => r.block === "nearest")).toBe(true);
  }

  it("reveals the entry last read when the platform's back closes the screen", async () => {
    android();
    const wrapper = await mountApp();
    const lastRead = await openAndStep(wrapper);

    expect(pageBack()).toBe(true);
    await nextTick();
    await flush();

    expect(list(wrapper).isVisible()).toBe(true);
    expectRevealed(lastRead);
  });

  it("reveals the entry last read when the history pop closes the screen", async () => {
    const wrapper = await mountApp();
    const lastRead = await openAndStep(wrapper);

    systemBack();
    await nextTick();
    await flush();

    expect(list(wrapper).isVisible()).toBe(true);
    expectRevealed(lastRead);
  });

  it("reveals the open entry when the viewport widens back", async () => {
    const wrapper = await mountApp();
    const lastRead = await openAndStep(wrapper);

    desktop();
    await nextTick();
    await flush();

    expect(list(wrapper).isVisible()).toBe(true);
    expectRevealed(lastRead);
  });
});
