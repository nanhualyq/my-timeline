import { mount, type VueWrapper } from "@vue/test-utils";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { nextTick } from "vue";
import App from "../App.vue";
import EntryList from "../components/EntryList.vue";
import ReadingPane from "../components/ReadingPane.vue";
import Sidebar from "../components/Sidebar.vue";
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

async function mountApp(): Promise<VueWrapper> {
  backend = new FakeBackend({ entries: 12, feeds: 1 });
  backend.folders.push({
    id: 1,
    name: "Tech",
    unread_count: 3,
    feeds: [],
  });
  harness.backend = backend;
  const wrapper = mount(App, { attachTo: document.body });
  await flush();
  return wrapper;
}

/** A desktop window: wide, three columns, a pointer. */
function desktop() {
  viewport.set({ narrow: false, coarseNarrow: false, coarse: false });
}

/** A tablet in landscape: three columns operated by a finger. */
function tablet() {
  viewport.set({ narrow: false, coarseNarrow: false, coarse: true });
}

function sidebar(wrapper: VueWrapper) {
  return wrapper.findComponent(Sidebar);
}

function pane(wrapper: VueWrapper) {
  return wrapper.findComponent(ReadingPane);
}

function list(wrapper: VueWrapper) {
  return wrapper.findComponent(EntryList);
}

function row_panels(wrapper: VueWrapper) {
  return wrapper.findAll(".swipe-panel").length;
}

beforeEach(() => {
  FakeIntersectionObserver.reset();
  vi.stubGlobal("IntersectionObserver", FakeIntersectionObserver);
  stubScrollGeometry(false);
  viewport = installViewport({ narrow: true, coarseNarrow: true, coarse: true });
});

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  delete document.documentElement.dataset.layout;
  delete document.documentElement.dataset.input;
});

describe("touch layout controls", () => {
  it("gives a touch row no controls of its own", async () => {
    const wrapper = await mountApp();

    // The row's actions are the drags and the long-press menu, so nothing sits
    // on the row spending width until a finger asks for it.
    expect(wrapper.find(".entry .star").exists()).toBe(false);
    expect(wrapper.find(".entry .row-menu-trigger").exists()).toBe(false);
  });

  it("reveals the drag action behind a touch row", async () => {
    const wrapper = await mountApp();
    const second = wrapper.findAll(".entry")[1];

    expect(second.find(".swipe-panel.trailing").text()).toBe("Star");
    // One direction, one panel: a rightward drag commits nothing, so there is
    // nothing behind the row that way to reveal.
    expect(wrapper.find(".swipe-panel.leading").exists()).toBe(false);
  });

  it("keeps the row's controls, with their names, on a pointer layout", async () => {
    desktop();
    const wrapper = await mountApp();

    const star = wrapper.get(".entry .star");
    expect(star.attributes("aria-label")).toBe("Star entry");

    // The actions control names itself and the list it belongs to, and it is
    // the row's only other control now that the floating batch chip is gone.
    const trigger = wrapper.get(".entry .row-menu-trigger");
    expect(trigger.attributes("aria-label")).toBe("Entry actions");
    expect(trigger.attributes("aria-haspopup")).toBe("menu");
    expect(wrapper.find(".entry .mark-above").exists()).toBe(false);
    expect(row_panels(wrapper)).toBe(0);
  });

  it("gives the header controls accessible names", async () => {
    const wrapper = await mountApp();

    expect(wrapper.get(".nav-toggle").attributes("aria-label")).toBe(
      "Open folders and feeds",
    );
    // Refreshing on a phone is the pull gesture, so the header keeps only the
    // drawer control — named, like every other control.
    expect(wrapper.find(".refresh-all").exists()).toBe(false);
  });

  it("sizes the drawer's controls for a fingertip", async () => {
    const wrapper = await mountApp();
    await wrapper.get(".nav-toggle").trigger("click");

    const caret = wrapper.get(".folder-toggle");
    expect(caret.classes()).toContain("touch-target");
    expect(caret.attributes("aria-label")).toBe("Expand folder");

    for (const trigger of wrapper.findAll(".row-menu-trigger")) {
      expect(trigger.classes()).toContain("touch-target");
      expect(trigger.attributes("aria-label")).toBeTruthy();
    }

    expect(wrapper.get(".settings-btn").attributes("aria-label")).toBe(
      "Settings",
    );
  });

  it("sizes the settings dialog's tab buttons for a fingertip", async () => {
    const wrapper = await mountApp();
    await wrapper.get(".nav-toggle").trigger("click");
    await wrapper.get(".settings-btn").trigger("click");
    await flush();

    // App.vue's unscoped `:root[data-input="touch"] .dialog button` rule is
    // what gives dialog buttons their 44px minimum — it covers Close, Add,
    // and these tabs alike, so a tab added here is sized without doing
    // anything. jsdom performs no layout, so the coverage is asserted
    // structurally: a touch input, five tab buttons, inside `.dialog`.
    expect(document.documentElement.dataset.input).toBe("touch");
    const tabs = document.querySelectorAll(".dialog .tab");
    expect(tabs).toHaveLength(5);
    for (const tab of tabs) expect(tab.tagName).toBe("BUTTON");
  });

  it("sizes the reading screen's back control for a fingertip", async () => {
    // jsdom's user agent is a desktop one, so this narrow layout has no system
    // back action and keeps the arrow.
    const wrapper = await mountApp();
    await wrapper.get(".entry").trigger("click");
    await flush();

    const back = pane(wrapper).get(".back");
    expect(back.classes()).toContain("touch-target");
    expect(back.attributes("aria-label")).toBe("Back to entry list");
  });

  it("does not offer a back control at all where the platform has one", async () => {
    // Android unwinds the reading screen itself, so the header's first slot
    // holds the unread figure — plain text, and therefore not a touch target.
    vi.stubGlobal("navigator", {
      userAgent:
        "Mozilla/5.0 (Linux; Android 16; Medium_Phone_API_37.0) " +
        "AppleWebKit/537.36 (KHTML, like Gecko) Chrome/141.0.0.0 Mobile Safari/537.36",
    });
    const wrapper = await mountApp();
    await wrapper.get(".entry").trigger("click");
    await flush();

    expect(pane(wrapper).find(".back").exists()).toBe(false);
    const figure = pane(wrapper).get(".pane-unread");
    expect(figure.classes()).not.toContain("touch-target");
  });

  it("sizes the reading screen's star and menu control for a fingertip", async () => {
    const wrapper = await mountApp();
    await wrapper.get(".entry").trigger("click");
    await flush();

    // Borderless glyphs still need a 44px hit area; the class is what the
    // unscoped touch rule in App.vue keys on, so it can be asserted here. The
    // read toggle is not drawn on a narrow header — it lives in the menu — and
    // the star is the floating control at the foot of the article.
    const star = pane(wrapper).get(".star-toggle");
    const menu = pane(wrapper).get(".menu-toggle");
    expect(star.classes()).toContain("touch-target");
    expect(star.classes()).toContain("star-fab");
    expect(menu.classes()).toContain("touch-target");
    expect(pane(wrapper).find(".read-toggle").exists()).toBe(false);

    // The purpose travels in the accessible name, not in a visible label.
    expect(menu.attributes("aria-label")).toBe("Entry actions");
    expect(menu.text()).toMatch(/^\P{L}+$/u);
  });

  it("sizes the gallery's close control for a fingertip", async () => {
    const wrapper = await mountApp();
    await wrapper.get(".entry").trigger("click");
    await flush();

    pane(wrapper).vm.$emit(
      "openGallery",
      [{ kind: "image" as const, src: "https://img.example/a.jpg" }],
      0,
    );
    await flush();

    // jsdom performs no layout, so the coverage is structural: a touch input,
    // a button inside the gallery, carrying the class the unscoped touch rule
    // in App.vue keys on — the overlay is in no header and no dialog.
    expect(document.documentElement.dataset.input).toBe("touch");
    const close = document.querySelector(".gallery-close");
    expect(close).not.toBeNull();
    expect(close!.tagName).toBe("BUTTON");
    expect(close!.classList.contains("touch-target")).toBe(true);
    expect(close!.getAttribute("aria-label")).toBe("Close gallery");
  });

  it("keeps the wide layout's controls compact", async () => {
    desktop();
    const wrapper = await mountApp();

    // No touch sizing, and no drawer toggle: the desktop layout is unchanged.
    expect(wrapper.get(".entry .star").classes()).not.toContain("touch-target");
    expect(wrapper.find(".nav-toggle").exists()).toBe(false);
    expect(list(wrapper).props("narrow")).toBe(false);
    expect(sidebar(wrapper).props("narrow")).toBe(false);
  });

  it("marks the narrow reading screen's header as the one-pane layout's", async () => {
    const wrapper = await mountApp();
    await wrapper.get(".entry").trigger("click");
    await flush();

    expect(pane(wrapper).props("narrow")).toBe(true);
    // Two lines above the article, not a bar at the foot of it. The class
    // names the layout on purpose and is not the entry list's `narrow-header`,
    // which names a bar this screen no longer has.
    const header = pane(wrapper).get(".pane-header");
    expect(header.classes()).toContain("one-pane");
    expect(header.classes()).not.toContain("narrow-header");
  });

  it("does not mount the reading screen's back control on the wide layout", async () => {
    desktop();
    const wrapper = await mountApp();
    await wrapper.get(".entry").trigger("click");
    await flush();
    await nextTick();

    expect(pane(wrapper).find(".back").exists()).toBe(false);
  });
});

describe("wide touch layout", () => {
  it("publishes three columns and a touch input for a coarse pointer", async () => {
    tablet();
    await mountApp();

    expect(document.documentElement.dataset.layout).toBe("wide");
    expect(document.documentElement.dataset.input).toBe("touch");
  });

  it("tells the list its columns are wide but its input is touch", async () => {
    tablet();
    const wrapper = await mountApp();

    expect(list(wrapper).props("narrow")).toBe(false);
    expect(list(wrapper).props("touch")).toBe(true);
    // The drawer toggle belongs to the one-pane layout, so it stays away.
    expect(wrapper.find(".nav-toggle").exists()).toBe(false);
  });

  it("shows one pane on a landscape phone", async () => {
    // A landscape phone measures about 915 x 412 CSS pixels: wide enough by
    // the column breakpoint, far too short for three usable columns.
    viewport.set({ narrow: false, coarseNarrow: true, coarse: true });
    const wrapper = await mountApp();

    expect(document.documentElement.dataset.layout).toBe("narrow");
    expect(list(wrapper).props("narrow")).toBe(true);
    expect(list(wrapper).props("touch")).toBe(true);
    expect(pane(wrapper).isVisible()).toBe(false);
  });

  it("keeps the desktop window on a pointer", async () => {
    desktop();
    const wrapper = await mountApp();

    expect(document.documentElement.dataset.input).toBe("pointer");
    expect(list(wrapper).props("touch")).toBe(false);
    expect(pane(wrapper).props("touch")).toBe(false);
  });
});
