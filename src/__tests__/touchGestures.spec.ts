import { mount, type VueWrapper } from "@vue/test-utils";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { nextTick } from "vue";
import App from "../App.vue";
import EntryList from "../components/EntryList.vue";
import ReadingPane from "../components/ReadingPane.vue";
import TouchMenu from "../components/TouchMenu.vue";
import Sidebar from "../components/Sidebar.vue";
import UndoBar from "../components/UndoBar.vue";
import {
  FakeBackend,
  FakeIntersectionObserver,
  flush,
  installViewport,
  stubScrollGeometry,
  type InstalledViewport,
} from "./fakeBackend";
import { LONG_PRESS_MS } from "../lib/gestures";

const harness = vi.hoisted(() => ({
  backend: {
    invoke: (_cmd: string, _args?: Record<string, unknown>): Promise<unknown> =>
      Promise.resolve(null),
  },
  openUrl: vi.fn(),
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

vi.mock("@tauri-apps/plugin-opener", () => ({
  openUrl: (url: string) => harness.openUrl(url),
}));

let viewport: InstalledViewport;
let backend: FakeBackend;

/**
 * jsdom has no PointerEvent. The gesture module only reads `button`,
 * `clientX`, `clientY`, and `currentTarget`, all of which MouseEvent carries,
 * so a MouseEvent named `pointerdown` drives exactly the same path.
 */
function press(target: EventTarget, type: string, x: number, y: number) {
  target.dispatchEvent(
    new MouseEvent(type, {
      bubbles: true,
      cancelable: true,
      clientX: x,
      clientY: y,
    }),
  );
}

/** A drag that starts on a row and ends `dx` pixels away. */
async function dragRow(row: Element, dx: number) {
  press(row, "pointerdown", 300, 300);
  press(window, "pointermove", 300 + dx, 302);
  press(window, "pointermove", 300 + dx, 302);
  press(window, "pointerup", 300 + dx, 302);
  await nextTick();
}

/** Give a row the width it has on a phone.
 *
 *  jsdom performs no layout, so `getBoundingClientRect()` reports a zero width
 *  and the width-derived commit distance collapses to its floor. A test about
 *  the rightward gesture must supply a width or it passes for the wrong reason. */
function withWidth(row: Element, width: number) {
  vi.spyOn(row, "getBoundingClientRect").mockReturnValue({
    width,
    height: 72,
    top: 0,
    left: 0,
    right: width,
    bottom: 72,
    x: 0,
    y: 0,
    toJSON: () => ({}),
  } as DOMRect);
}

async function mountApp(): Promise<VueWrapper> {
  backend = new FakeBackend({ entries: 12, feeds: 1 });
  harness.backend = backend;
  const wrapper = mount(App, { attachTo: document.body });
  await flush();
  return wrapper;
}

function list(wrapper: VueWrapper) {
  return wrapper.findComponent(EntryList);
}

function pane(wrapper: VueWrapper) {
  return wrapper.findComponent(ReadingPane);
}

/** The id of the entry the reading pane is showing. Fails loudly when nothing
 *  is open, which is what a broken swipe would look like. */
function openEntryId(wrapper: VueWrapper): number {
  const entry = pane(wrapper).props("entry") as { id: number } | null;
  if (entry === null) throw new Error("no entry is open");
  return entry.id;
}

/** The pane's own menu, opened from the header's control. The read toggle and
 *  the previous/next steps live here on a narrow viewport, so every case that
 *  reaches them opens this first. */
async function openPaneMenu(wrapper: VueWrapper) {
  await pane(wrapper).get(".menu-toggle").trigger("click");
  await nextTick();
  return wrapper.get(".touch-menu");
}

/** The menu's item whose label names the given action, e.g. "Next entry". */
function menuItem(wrapper: VueWrapper, label: RegExp | string) {
  const item = wrapper
    .findAll(".touch-menu-item")
    .find((candidate) =>
      typeof label === "string"
        ? candidate.text() === label
        : label.test(candidate.text()),
    );
  if (!item) {
    throw new Error(`no menu item matching ${label}`);
  }
  return item;
}

/** The open entry's read state, as the menu states it. */
async function readState(wrapper: VueWrapper): Promise<string> {
  await openPaneMenu(wrapper);
  return menuItem(wrapper, /^Mark entry (read|unread)$/).text();
}

beforeEach(() => {
  FakeIntersectionObserver.reset();
  harness.openUrl.mockClear();
  vi.stubGlobal("IntersectionObserver", FakeIntersectionObserver);
  stubScrollGeometry(false);
  // A phone: narrow, coarse pointer, no hovering.
  viewport = installViewport({ narrow: true, coarseNarrow: true, coarse: true });
});

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  delete document.documentElement.dataset.layout;
  delete document.documentElement.dataset.input;
});

describe("row drags", () => {
  it("stars an entry on a drag that is short for its own distance", async () => {
    const wrapper = await mountApp();
    const row = wrapper.findAll(".entry")[1];
    const id = Number(row.attributes("data-entry-id"));
    withWidth(row.element, 411);

    // Past the 72 px the star reveals room for. There used to be a second,
    // longer distance on the same axis for the batch mark; that drag is gone.
    await dragRow(row.element, -80);

    expect(backend.entries.find((e) => e.id === id)?.is_starred).toBe(true);
  });

  it("commits nothing on a rightward drag, however far it travels", async () => {
    const wrapper = await mountApp();
    const row = wrapper.findAll(".entry")[2];
    withWidth(row.element, 411);

    press(row.element, "pointerdown", 300, 300);
    press(window, "pointermove", 700, 302);
    await nextTick();
    // The row does not even move: there is no action in that direction, not a
    // distant one.
    expect((row.element as HTMLElement).style.getPropertyValue("--drag-x")).toBe(
      "0px",
    );
    press(window, "pointerup", 700, 302);
    await nextTick();

    expect(backend.countCalls("mark_read_many")).toBe(0);
    expect(backend.countCalls("set_starred")).toBe(0);
    expect(backend.entries.slice(0, 2).every((e) => !e.is_read)).toBe(true);
    expect(wrapper.findComponent(UndoBar).exists()).toBe(false);
  });

  it("stars an entry dragged leftward", async () => {
    const wrapper = await mountApp();
    const row = wrapper.findAll(".entry")[1];
    const id = Number(row.attributes("data-entry-id"));

    await dragRow(row.element, -160);

    expect(backend.countCalls("set_starred")).toBe(1);
    expect(backend.entries.find((e) => e.id === id)?.is_starred).toBe(true);
    expect(list(wrapper).props("entries")[1].is_starred).toBe(true);
  });

  it("unstars an entry dragged leftward twice", async () => {
    const wrapper = await mountApp();
    const row = wrapper.findAll(".entry")[1];
    const id = Number(row.attributes("data-entry-id"));

    await dragRow(row.element, -160);
    expect(backend.entries.find((e) => e.id === id)?.is_starred).toBe(true);

    await dragRow(wrapper.findAll(".entry")[1].element, -160);
    expect(backend.entries.find((e) => e.id === id)?.is_starred).toBe(false);
  });

  it("leaves the entries above a row dragged rightward unread", async () => {
    const wrapper = await mountApp();
    const rows = wrapper.findAll(".entry");
    const above = rows.slice(0, 2).map((r) => Number(r.attributes("data-entry-id")));

    await dragRow(rows[2].element, 400);
    await flush();

    for (const id of above) {
      expect(backend.entries.find((e) => e.id === id)?.is_read).toBe(false);
    }
    // Nothing was marked, so there is nothing to take back either.
    expect(wrapper.findComponent(UndoBar).exists()).toBe(false);
  });

  it("leaves the entry closed when a drag commits", async () => {
    const wrapper = await mountApp();

    await dragRow(wrapper.findAll(".entry")[1].element, -160);

    expect(pane(wrapper).props("entry")).toBeNull();
    expect(list(wrapper).isVisible()).toBe(true);
  });

  it("opens the entry on a tap", async () => {
    const wrapper = await mountApp();
    const row = wrapper.findAll(".entry")[1];

    press(row.element, "pointerdown", 300, 300);
    press(window, "pointerup", 300, 300);
    await row.trigger("click");
    await flush();

    expect(pane(wrapper).props("entry")).not.toBeNull();
  });

  it("commits nothing for a drag that stops short", async () => {
    const wrapper = await mountApp();

    await dragRow(wrapper.findAll(".entry")[1].element, -40);

    expect(backend.countCalls("set_starred")).toBe(0);
  });

  it("reveals the star on a leftward drag and nothing on a rightward one", async () => {
    const wrapper = await mountApp();
    const row = wrapper.findAll(".entry")[2];

    press(row.element, "pointerdown", 300, 300);
    press(window, "pointermove", 200, 300);
    await nextTick();

    expect(row.find(".swipe-panel.trailing").classes()).toContain("revealed");

    press(window, "pointermove", 400, 300);
    await nextTick();

    // The finger changed direction and the offer went with it.
    expect(row.find(".swipe-panel.trailing").classes()).not.toContain("revealed");

    press(window, "pointerup", 400, 300);
    await nextTick();
  });

  it("says when releasing would commit", async () => {
    const wrapper = await mountApp();
    const row = wrapper.findAll(".entry")[2];
    withWidth(row.element, 411);

    // Too short for the star.
    press(row.element, "pointerdown", 300, 300);
    press(window, "pointermove", 260, 300);
    await nextTick();
    expect(row.find(".swipe-panel.trailing").classes()).toContain("revealed");
    expect(row.find(".swipe-panel.trailing").classes()).not.toContain("armed");

    // Past its own distance.
    press(window, "pointermove", 220, 300);
    await nextTick();
    expect(row.find(".swipe-panel.trailing").classes()).toContain("armed");

    press(window, "pointerup", 220, 300);
    await nextTick();
  });

  it("does not act on a pointer layout", async () => {
    viewport.set({ narrow: false, coarseNarrow: false, coarse: false });
    const wrapper = await mountApp();

    await dragRow(wrapper.findAll(".entry")[1].element, -160);

    expect(backend.countCalls("set_starred")).toBe(0);
  });
});

describe("long-press menu", () => {
  async function openMenu(wrapper: VueWrapper, index = 2): Promise<void> {
    // Timers only long enough to make the press count as a long one; the
    // render that follows waits on real ones, because the scheduler cannot
    // drain a faked microtask queue.
    vi.useFakeTimers();
    const row = wrapper.findAll(".entry")[index];
    press(row.element, "pointerdown", 300, 300);
    vi.advanceTimersByTime(600);
    vi.useRealTimers();
    await nextTick();
  }

  it("offers the row's whole action set", async () => {
    const wrapper = await mountApp();
    await openMenu(wrapper);

    const menu = wrapper.findComponent(TouchMenu);
    expect(menu.exists()).toBe(true);
    const labels = menu.findAll(".touch-menu-item").map((item) => item.text());
    // The same list the pointer layout's dropdown shows, in the same order.
    expect(labels).toEqual([
      "Star entry",
      "Fetch full text",
      "Mark 2 entries above read",
      "Edit feed…",
      "Delete feed",
    ]);
    expect(menu.get(".touch-menu-title").text()).toContain("Entry");
  });

  it("stars from the menu without opening the entry", async () => {
    const wrapper = await mountApp();
    await openMenu(wrapper);

    await wrapper.get(".touch-menu-item").trigger("click");
    await flush();

    expect(backend.countCalls("set_starred")).toBe(1);
    expect(pane(wrapper).props("entry")).toBeNull();
    expect(wrapper.findComponent(TouchMenu).exists()).toBe(false);
  });

  it("marks the entries above from the menu", async () => {
    const wrapper = await mountApp();
    await openMenu(wrapper);

    await wrapper
      .findAll(".touch-menu-item")
      .find((item) => item.text().startsWith("Mark"))!
      .trigger("click");
    await flush();

    expect(backend.countCalls("mark_read_many")).toBe(1);
    expect(wrapper.findComponent(UndoBar).exists()).toBe(true);
  });

  it("changes nothing when dismissed", async () => {
    const wrapper = await mountApp();
    await openMenu(wrapper);

    await wrapper.get(".touch-menu-cancel").trigger("click");
    await nextTick();

    expect(wrapper.findComponent(TouchMenu).exists()).toBe(false);
    expect(backend.countCalls("set_starred")).toBe(0);
    expect(backend.calls.filter((c) => c.cmd === "mark_read_many")).toEqual([]);
  });

  it("closes on the system back action", async () => {
    const wrapper = await mountApp();
    await openMenu(wrapper);
    expect(wrapper.findComponent(TouchMenu).exists()).toBe(true);

    window.dispatchEvent(new PopStateEvent("popstate"));
    await nextTick();

    expect(wrapper.findComponent(TouchMenu).exists()).toBe(false);
  });

  it("does not open on a pointer layout", async () => {
    viewport.set({ narrow: false, coarseNarrow: false, coarse: false });
    const wrapper = await mountApp();

    vi.useFakeTimers();
    press(wrapper.findAll(".entry")[2].element, "pointerdown", 300, 300);
    vi.advanceTimersByTime(600);
    vi.useRealTimers();
    await nextTick();

    expect(wrapper.findComponent(TouchMenu).exists()).toBe(false);
  });

  // The cover is decorative, so a press that lands on it belongs to the row —
  // and on Android Chromium treats an image under the finger as its own
  // long-press target. See this change's design.md for the measurement.
  it("opens from a press that lands on the row's cover", async () => {
    const wrapper = await mountApp();
    const cover = wrapper.findAll(".entry")[2].get(".entry-cover");

    vi.useFakeTimers();
    press(cover.element, "pointerdown", 300, 300);
    vi.advanceTimersByTime(600);
    vi.useRealTimers();
    await nextTick();

    expect(wrapper.findComponent(TouchMenu).exists()).toBe(true);
    expect(wrapper.emitted("select")).toBeUndefined();
  });

  it("does not open when the press on the cover moves first", async () => {
    const wrapper = await mountApp();
    const cover = wrapper.findAll(".entry")[2].get(".entry-cover");

    vi.useFakeTimers();
    press(cover.element, "pointerdown", 300, 300);
    vi.advanceTimersByTime(300);
    // Past the movement slop, so the timer is cleared the way a scroll clears it.
    press(window, "pointermove", 300, 340);
    vi.advanceTimersByTime(600);
    vi.useRealTimers();
    await nextTick();

    expect(wrapper.findComponent(TouchMenu).exists()).toBe(false);
  });

  it("suppresses the browser's own menu over a row on a touch layout", async () => {
    const wrapper = await mountApp();
    const event = new MouseEvent("contextmenu", {
      bubbles: true,
      cancelable: true,
      clientX: 300,
      clientY: 300,
    });
    wrapper.findAll(".entry")[2].element.dispatchEvent(event);
    await nextTick();

    // The row's own menu is the only menu a row offers here, so the browser's
    // default is suppressed rather than left running alongside it.
    expect(event.defaultPrevented).toBe(true);
    expect(wrapper.findComponent(TouchMenu).exists()).toBe(false);
  });
});

describe("reading pane", () => {
  /** Open the row at `index` the way a reader does: tap it. */
  async function openRow(wrapper: VueWrapper, index: number) {
    await wrapper.findAll(".entry")[index].trigger("click");
    await flush();
  }

  /** Longer than the cursor burst's write delay: the article that follows a
   *  swipe arrives with the coalesced write, not with the keypress. */
  async function settleBurst(): Promise<void> {
    await new Promise((resolve) => setTimeout(resolve, 180));
    await flush();
  }

  async function swipe(wrapper: VueWrapper, dx: number) {
    const content = wrapper.get(".content");
    press(content.element, "pointerdown", 300, 300);
    press(window, "pointermove", 300 + dx, 302);
    press(window, "pointerup", 300 + dx, 302);
    await settleBurst();
  }

  it("shows and toggles the open entry's star", async () => {
    const wrapper = await mountApp();
    await openRow(wrapper, 1);
    const openId = openEntryId(wrapper);

    const star = pane(wrapper).get(".star-toggle");
    expect(star.attributes("aria-label")).toBe("Star entry");

    await star.trigger("click");
    await flush();

    expect(backend.entries.find((e) => e.id === openId)?.is_starred).toBe(true);
    expect((pane(wrapper).props("entry") as { is_starred: boolean }).is_starred).toBe(true);
    expect(pane(wrapper).get(".star-toggle").attributes("aria-label")).toBe(
      "Unstar entry",
    );
  });

  it("unstars from the pane", async () => {
    const wrapper = await mountApp();
    await openRow(wrapper, 1);
    const openId = openEntryId(wrapper);
    await pane(wrapper).get(".star-toggle").trigger("click");
    await flush();

    await pane(wrapper).get(".star-toggle").trigger("click");
    await flush();

    expect(backend.entries.find((e) => e.id === openId)?.is_starred).toBe(false);
  });

  it("leaves the read state alone when starring", async () => {
    const wrapper = await mountApp();
    await openRow(wrapper, 1);
    expect(await readState(wrapper)).toBe("Mark entry unread");
    await nextTick();

    await pane(wrapper).get(".star-toggle").trigger("click");
    await flush();

    // Still read, so still offering to undo that.
    expect(await readState(wrapper)).toBe("Mark entry unread");
  });

  it("marks the open entry read and unread from the menu", async () => {
    const wrapper = await mountApp();
    await openRow(wrapper, 1);
    const openId = openEntryId(wrapper);
    expect(backend.entries.find((e) => e.id === openId)?.is_read).toBe(true);

    await openPaneMenu(wrapper);
    await menuItem(wrapper, "Mark entry unread").trigger("click");
    await flush();

    expect(backend.entries.find((e) => e.id === openId)?.is_read).toBe(false);
    expect(wrapper.findComponent(TouchMenu).exists()).toBe(false);
    expect(await readState(wrapper)).toBe("Mark entry read");

    await menuItem(wrapper, "Mark entry read").trigger("click");
    await flush();

    expect(backend.entries.find((e) => e.id === openId)?.is_read).toBe(true);
    expect(await readState(wrapper)).toBe("Mark entry unread");
  });

  it("opens the original article from the title", async () => {
    const wrapper = await mountApp();
    await openRow(wrapper, 1);
    const openId = openEntryId(wrapper);
    const link = backend.entries.find((e) => e.id === openId)?.link;
    expect(link, "the seed entry has a link").toBeTruthy();

    // The title carries the real URL, so the platform's own link actions work.
    const title = pane(wrapper).get(".pane-title-link");
    expect(title.attributes("href")).toBe(link);
    expect(title.text()).toBe(backend.entries.find((e) => e.id === openId)?.title);

    await title.trigger("click");
    await flush();

    expect(harness.openUrl).toHaveBeenCalledWith(link);
    expect(openEntryId(wrapper)).toBe(openId);
  });

  it("shows a plain title when the entry has no link", async () => {
    const wrapper = await mountApp();
    // Clear the link of the entry about to be opened, not of some other row:
    // the list is newest-first, so row index and array index differ.
    const target = list(wrapper).props("entries")[1];
    backend.entries.find((e) => e.id === target.id)!.link = null;
    await openRow(wrapper, 1);

    expect(pane(wrapper).find(".pane-title-link").exists()).toBe(false);
    expect(pane(wrapper).get(".pane-title").text()).toBe(target.title);
    expect(pane(wrapper).text()).not.toContain("Open original");
  });

  it("carries no text-labelled action in the header", async () => {
    const wrapper = await mountApp();
    await openRow(wrapper, 1);

    const text = pane(wrapper).get(".pane-header").text();
    for (const label of ["Open original", "Mark read", "Mark unread"]) {
      expect(text).not.toContain(label);
    }
    // A narrow header holds one glyph and nothing else: the control that opens
    // the menu the rest of the actions moved to. The star is not among them —
    // it is the floating control at the foot of the article.
    const actions = pane(wrapper).get(".pane-actions");
    expect(actions.findAll("button").length).toBe(1);
    expect(actions.findAll(".icon-toggle").length).toBe(1);
    expect(actions.findAll(".btn").length).toBe(0);
    expect(pane(wrapper).find(".star-fab").exists()).toBe(true);
  });

  it("draws the star at the foot of the article, where the thumb is", async () => {
    const wrapper = await mountApp();
    await openRow(wrapper, 1);

    const fab = pane(wrapper).get(".star-fab");
    // The same star the header used to draw: same accessible name, same
    // pressed state — only its place has changed.
    expect(fab.attributes("aria-label")).toBe("Star entry");
    expect(fab.attributes("aria-pressed")).toBe("false");
    expect(pane(wrapper).find(".pane-header .star-toggle").exists()).toBe(false);
    // It belongs to the screen rather than to the article, so it cannot scroll
    // away with the text.
    expect(fab.element.closest("article")).toBeNull();

    await fab.trigger("click");
    await flush();

    expect(pane(wrapper).get(".star-fab").attributes("aria-pressed")).toBe(
      "true",
    );
    expect(
      backend.entries.find((e) => e.id === openEntryId(wrapper))?.is_starred,
    ).toBe(true);
  });

  it("keeps the star in the header where the layout is wide", async () => {
    viewport.set({ narrow: false, coarseNarrow: false, coarse: false });
    const wrapper = await mountApp();
    await openRow(wrapper, 1);

    expect(pane(wrapper).find(".star-fab").exists()).toBe(false);
    expect(
      pane(wrapper).get(".pane-header .star-toggle").attributes("aria-label"),
    ).toBe("Star entry");
  });

  it("opens the menu on a hold and stars on the tap that follows", async () => {
    const wrapper = await mountApp();
    await openRow(wrapper, 1);
    const openId = openEntryId(wrapper);

    vi.useFakeTimers();
    press(pane(wrapper).get(".star-fab").element, "pointerdown", 300, 600);
    vi.advanceTimersByTime(LONG_PRESS_MS + 1);
    await nextTick();
    vi.useRealTimers();

    // The hold opened the menu and starred nothing.
    expect(wrapper.findComponent(TouchMenu).exists()).toBe(true);
    expect(backend.entries.find((e) => e.id === openId)?.is_starred).toBe(
      false,
    );

    // By the time the release's click is dispatched the sheet has appeared
    // under the finger, so the click lands on the sheet — measured on the
    // device, at this control's bottom-right position, on its Cancel button.
    // Swallowed: the menu the hold just opened must not dismiss itself, and
    // the entry must not star.
    press(window, "pointerup", 300, 600);
    const releaseClick = wrapper
      .findComponent(TouchMenu)
      .find(".touch-menu-cancel")
      .element as HTMLButtonElement;
    releaseClick.click();
    await flush();

    expect(wrapper.findComponent(TouchMenu).exists()).toBe(true);
    expect(backend.entries.find((e) => e.id === openId)?.is_starred).toBe(
      false,
    );

    // A deliberate tap presses first, which ends the hold's claim: the next
    // click is an ordinary one and the sheet dismisses.
    const cancel = wrapper.findComponent(TouchMenu).find(".touch-menu-cancel");
    press(cancel.element, "pointerdown", 200, 700);
    (cancel.element as HTMLButtonElement).click();
    await flush();

    expect(wrapper.findComponent(TouchMenu).exists()).toBe(false);

    // And the control itself is re-armed: an ordinary tap stars.
    press(pane(wrapper).get(".star-fab").element, "pointerdown", 300, 600);
    press(window, "pointerup", 300, 600);
    await nextTick();
    await pane(wrapper).get(".star-fab").trigger("click");
    await flush();

    expect(backend.entries.find((e) => e.id === openId)?.is_starred).toBe(true);
  });

  it("still stars an entry whose row is no longer loaded", async () => {
    const wrapper = await mountApp();
    // Opening marks it read, so switching the list to unread drops its row
    // while the article stays open.
    await openRow(wrapper, 1);
    const openId = openEntryId(wrapper);
    // The list is on the all-entries filter; switching it to unread is what
    // drops the row that opening the entry marked read.
    list(wrapper).vm.$emit("setView", "all");
    await flush();
    await wrapper.get(".filter-toggle").trigger("click");
    await flush();

    expect(list(wrapper).props("entries").some((e) => e.id === openId)).toBe(false);

    await pane(wrapper).get(".star-toggle").trigger("click");
    await flush();

    expect(backend.entries.find((e) => e.id === openId)?.is_starred).toBe(true);
    expect((pane(wrapper).props("entry") as { is_starred: boolean }).is_starred).toBe(true);
  });

  it("opens the next entry on a leftward swipe", async () => {
    const wrapper = await mountApp();
    await openRow(wrapper, 1);
    const before = openEntryId(wrapper);
    const nextId = list(wrapper).props("entries")[2].id;

    await swipe(wrapper, -200);

    expect(openEntryId(wrapper)).toBe(nextId);
    expect(nextId).not.toBe(before);
    // Opening it marked it read, exactly as tapping it would.
    expect(backend.entries.find((e) => e.id === nextId)?.is_read).toBe(true);
  });

  it("opens the previous entry on a rightward swipe", async () => {
    const wrapper = await mountApp();
    await openRow(wrapper, 2);
    const previousId = list(wrapper).props("entries")[1].id;

    await swipe(wrapper, 200);

    expect(openEntryId(wrapper)).toBe(previousId);
  });

  it("continues into the next batch when the swipe walks off the page", async () => {
    backend = new FakeBackend({ entries: 120, feeds: 1 });
    harness.backend = backend;
    const wrapper = mount(App, { attachTo: document.body });
    await flush();

    const rows = wrapper.findAll(".entry");
    const lastLoaded = rows.length - 1;
    await openRow(wrapper, lastLoaded);
    expect(rows.length).toBe(50);

    await swipe(wrapper, -200);

    expect(backend.countCalls("list_entries")).toBeGreaterThan(1);
    expect(openEntryId(wrapper)).toBe(list(wrapper).props("entries")[50].id);
  });

  it("keeps the open entry when there is nothing next", async () => {
    const wrapper = await mountApp();
    const rows = wrapper.findAll(".entry");
    await openRow(wrapper, rows.length - 1);
    const openId = openEntryId(wrapper);

    await swipe(wrapper, -200);

    expect(openEntryId(wrapper)).toBe(openId);
  });

  /** The direction hint the pane draws over the article, if it is drawing one. */
  function hint(wrapper: VueWrapper) {
    return pane(wrapper).find(".pane-swipe-hint");
  }

  it("shows the direction of the swipe and when releasing would commit", async () => {
    const wrapper = await mountApp();
    await openRow(wrapper, 3);
    const openId = openEntryId(wrapper);
    const content = wrapper.get(".content");

    // Claimed, and travelling: the hint appears, and does not yet say "ready".
    press(content.element, "pointerdown", 300, 300);
    press(window, "pointermove", 270, 300);
    await nextTick();
    expect(hint(wrapper).exists()).toBe(true);
    expect(hint(wrapper).classes()).toContain("left");
    expect(hint(wrapper).classes()).not.toContain("armed");
    expect(hint(wrapper).text()).toContain("Next entry");

    // Past the commit distance: now it does.
    press(window, "pointermove", 200, 300);
    await nextTick();
    expect(hint(wrapper).classes()).toContain("armed");

    // Reversing within the same touch reverses the hint, and drops the ready
    // state that belonged to the other direction.
    press(window, "pointermove", 340, 300);
    await nextTick();
    expect(hint(wrapper).classes()).toContain("right");
    expect(hint(wrapper).classes()).not.toContain("armed");
    expect(hint(wrapper).text()).toContain("Previous entry");

    press(window, "pointermove", 200, 300);
    await nextTick();
    expect(hint(wrapper).classes()).toContain("armed");

    press(window, "pointerup", 200, 300);
    await settleBurst();
    expect(openEntryId(wrapper)).not.toBe(openId);
  });

  it("withdraws the hint when a short swipe commits nothing", async () => {
    const wrapper = await mountApp();
    await openRow(wrapper, 3);
    const openId = openEntryId(wrapper);
    const content = wrapper.get(".content");

    press(content.element, "pointerdown", 300, 300);
    press(window, "pointermove", 270, 300);
    await nextTick();
    expect(hint(wrapper).exists()).toBe(true);

    press(window, "pointerup", 270, 300);
    await settleBurst();

    expect(hint(wrapper).exists()).toBe(false);
    expect(openEntryId(wrapper)).toBe(openId);
  });

  it("withdraws the hint when the gesture is cancelled", async () => {
    const wrapper = await mountApp();
    await openRow(wrapper, 3);
    const content = wrapper.get(".content");

    press(content.element, "pointerdown", 300, 300);
    press(window, "pointermove", 270, 300);
    await nextTick();
    expect(hint(wrapper).exists()).toBe(true);

    // What the browser sends when it takes the gesture over to scroll.
    press(window, "pointercancel", 270, 300);
    await nextTick();

    expect(hint(wrapper).exists()).toBe(false);
  });

  it("says nothing toward a direction with no entry in it", async () => {
    const wrapper = await mountApp();
    const rows = wrapper.findAll(".entry");
    await openRow(wrapper, rows.length - 1);
    const openId = openEntryId(wrapper);
    const content = wrapper.get(".content");

    press(content.element, "pointerdown", 300, 300);
    press(window, "pointermove", 200, 300);
    await nextTick();

    // Nothing next, so nothing to promise: the header's disabled step button
    // is what says so.
    expect(hint(wrapper).exists()).toBe(false);

    press(window, "pointerup", 200, 300);
    await settleBurst();
    expect(openEntryId(wrapper)).toBe(openId);
  });

  it("shows no direction on a vertical drag", async () => {
    const wrapper = await mountApp();
    await openRow(wrapper, 1);

    press(wrapper.get(".content").element, "pointerdown", 300, 300);
    press(window, "pointermove", 304, 420);
    await nextTick();

    expect(hint(wrapper).exists()).toBe(false);

    press(window, "pointerup", 304, 420);
    await settleBurst();
  });

  it("scrolls rather than switching on a vertical drag", async () => {
    const wrapper = await mountApp();
    await openRow(wrapper, 1);
    const before = openEntryId(wrapper);

    press(wrapper.get(".content").element, "pointerdown", 300, 300);
    press(window, "pointermove", 304, 420);
    press(window, "pointerup", 304, 420);
    await settleBurst();

    expect(openEntryId(wrapper)).toBe(before);
  });

  it("offers stepped navigation and disables it at each end", async () => {
    const wrapper = await mountApp();

    // The newest entry: nothing before it. The narrow header draws no steps, so
    // the menu is where their availability is stated.
    await openRow(wrapper, 0);
    await openPaneMenu(wrapper);
    expect(menuItem(wrapper, "Previous entry").attributes("disabled")).toBeDefined();
    expect(menuItem(wrapper, "Next entry").attributes("disabled")).toBeUndefined();

    // The oldest loaded row, with nothing further to load.
    await openRow(wrapper, wrapper.findAll(".entry").length - 1);
    await openPaneMenu(wrapper);
    expect(menuItem(wrapper, "Next entry").attributes("disabled")).toBeDefined();
    expect(
      menuItem(wrapper, "Previous entry").attributes("disabled"),
    ).toBeUndefined();
  });

  it("stays put when an unavailable item is chosen", async () => {
    const wrapper = await mountApp();
    // The newest entry: there is no previous entry to move to.
    await openRow(wrapper, 0);
    const openId = openEntryId(wrapper);
    await openPaneMenu(wrapper);

    // The item is drawn unavailable, which is what stops a finger activating it;
    // this asserts the second half of the guard — that the action itself would
    // not move the cursor off the end if it arrived anyway.
    expect(menuItem(wrapper, "Previous entry").attributes("disabled")).toBeDefined();
    wrapper.findComponent(TouchMenu).vm.$emit("select", "previous");
    await settleBurst();

    expect(openEntryId(wrapper)).toBe(openId);
  });

  it("moves to the next entry from the menu", async () => {
    const wrapper = await mountApp();
    await openRow(wrapper, 1);
    const nextId = list(wrapper).props("entries")[2].id;

    await openPaneMenu(wrapper);
    await menuItem(wrapper, "Next entry").trigger("click");
    await settleBurst();

    expect(openEntryId(wrapper)).toBe(nextId);
    expect(wrapper.findComponent(TouchMenu).exists()).toBe(false);
  });

  it("returns the article to its beginning from the menu", async () => {
    const wrapper = await mountApp();
    await openRow(wrapper, 1);
    const openId = openEntryId(wrapper);

    // jsdom scrolls nothing, so the port's position is a value the test gives
    // it — the way the keyboard's page-up tests do.
    const content = wrapper.get(".content").element;
    Object.defineProperty(content, "scrollTop", {
      value: 400,
      writable: true,
      configurable: true,
    });

    await openPaneMenu(wrapper);
    await menuItem(wrapper, "Back to top").trigger("click");
    await flush();

    expect(content.scrollTop).toBe(0);
    // A scroll, not an action: the entry, its read state, and its star stand.
    expect(openEntryId(wrapper)).toBe(openId);
    expect(wrapper.findComponent(TouchMenu).exists()).toBe(false);
    expect((pane(wrapper).props("entry") as { is_read: boolean }).is_read).toBe(
      true,
    );
    expect(
      (pane(wrapper).props("entry") as { is_starred: boolean }).is_starred,
    ).toBe(false);
  });

  it("offers the same menu on a wide layout, star in the header", async () => {
    viewport.set({ narrow: false, coarseNarrow: false, coarse: false });
    const wrapper = await mountApp();
    await openRow(wrapper, 1);

    await openPaneMenu(wrapper);
    // The item list is one list for both layouts, so the scroll action is here
    // too — and the wide header still draws the star inline beside the control
    // that opens this menu.
    expect(menuItem(wrapper, "Back to top").exists()).toBe(true);
    expect(wrapper.findComponent(TouchMenu).exists()).toBe(true);
    expect(pane(wrapper).find(".pane-header .star-toggle").exists()).toBe(true);
    expect(pane(wrapper).find(".read-toggle").exists()).toBe(true);
  });

  it("keeps the step controls on a wide touch layout", async () => {
    viewport.set({ narrow: false, coarseNarrow: false, coarse: true });
    const wrapper = await mountApp();
    await openRow(wrapper, 1);

    // A wide layout has the room, so the shortcuts survive beside the menu that
    // also carries them.
    expect(pane(wrapper).find(".pane-steps").exists()).toBe(true);
    expect(pane(wrapper).find(".read-toggle").exists()).toBe(true);
    expect(pane(wrapper).find(".menu-toggle").exists()).toBe(true);
  });

  /**
   * The share actions are the reason the menu exists, and the ones this
   * machine cannot otherwise reach: `navigator.share` does not exist here (see
   * `lib/share.ts`), so what is asserted is the payload handed to the native
   * command — the only part of the trip a test can see.
   */
  describe("sharing", () => {
    function android() {
      vi.stubGlobal("navigator", {
        userAgent:
          "Mozilla/5.0 (Linux; Android 16; Medium_Phone_API_37.0) " +
          "AppleWebKit/537.36 (KHTML, like Gecko) Chrome/145.0.0.0 Mobile Safari/537.36",
      });
    }

    function shareCalls() {
      return backend.calls.filter((call) => call.cmd === "plugin:share|share_text");
    }

    it("offers both shares above the reading actions", async () => {
      android();
      const wrapper = await mountApp();
      await openRow(wrapper, 1);

      await openPaneMenu(wrapper);

      expect(
        wrapper.findAll(".touch-menu-item").map((item) => item.text()),
      ).toEqual([
        "Share link",
        "Share article text",
        "Fetch full text",
        "Mark entry unread",
        "Previous entry",
        "Next entry",
        "Back to top",
      ]);
      // The sheet names the entry it acts on and says which menu it is.
      expect(wrapper.get(".touch-menu").attributes("aria-label")).toBe(
        "Entry actions",
      );
    });

    it("shares the link as the URL alone", async () => {
      android();
      const wrapper = await mountApp();
      await openRow(wrapper, 1);
      const openId = openEntryId(wrapper);
      const entry = backend.entries.find((e) => e.id === openId)!;

      await openPaneMenu(wrapper);
      await menuItem(wrapper, "Share link").trigger("click");
      await flush();

      expect(shareCalls()).toEqual([
        {
          cmd: "plugin:share|share_text",
          args: { subject: entry.title, text: entry.link },
        },
      ]);
      // The share is not an edit: the sheet is gone and the entry unchanged.
      expect(wrapper.findComponent(TouchMenu).exists()).toBe(false);
      expect(backend.entries.find((e) => e.id === openId)?.is_read).toBe(true);
      expect(openEntryId(wrapper)).toBe(openId);
    });

    it("shares the article's text with its title and without its URL", async () => {
      android();
      const wrapper = await mountApp();
      await openRow(wrapper, 1);
      const openId = openEntryId(wrapper);
      const entry = backend.entries.find((e) => e.id === openId)!;

      // jsdom implements no `innerText` at all, so the rendered article is
      // stubbed: what this case proves is that the pane reads *that* property
      // and passes it through untouched, not how Chromium computes it (that
      // measurement is on the device). The property sits on the body element
      // rather than the whole scroll port: on a narrow layout the entry's
      // title is rendered inside the port too, and the share carries the title
      // separately — once, ahead of the text — so it must not be read here.
      Object.defineProperty(
        wrapper.get(".content-html").element,
        "innerText",
        {
          value: "First paragraph.\n\nSecond paragraph.",
        },
      );

      await openPaneMenu(wrapper);
      await menuItem(wrapper, "Share article text").trigger("click");
      await flush();

      // The URL is the link share's content, so the article share stops at the
      // text even though this entry has a link.
      expect(shareCalls()[0].args).toEqual({
        subject: entry.title,
        text: `${entry.title}\n\nFirst paragraph.\n\nSecond paragraph.`,
      });
    });

    it("omits the link share for an entry with no link", async () => {
      android();
      const wrapper = await mountApp();
      const target = list(wrapper).props("entries")[1];
      backend.entries.find((e) => e.id === target.id)!.link = null;
      await openRow(wrapper, 1);

      await openPaneMenu(wrapper);

      expect(menuItem(wrapper, "Share article text").exists()).toBe(true);
      expect(
        wrapper.findAll(".touch-menu-item").some((item) => item.text() === "Share link"),
      ).toBe(false);
    });

    it("offers no share action where the platform cannot share", async () => {
      // The default jsdom user agent is a desktop one: there is no sharing
      // interface behind the command, so the menu must not pretend otherwise.
      const wrapper = await mountApp();
      await openRow(wrapper, 1);

      await openPaneMenu(wrapper);

      const labels = wrapper.findAll(".touch-menu-item").map((item) => item.text());
      expect(labels).toEqual([
        "Fetch full text",
        "Mark entry unread",
        "Previous entry",
        "Next entry",
        "Back to top",
      ]);
    });
  });

  it("does not offer the steps on a pointer layout", async () => {
    viewport.set({ narrow: false, coarseNarrow: false, coarse: false });
    const wrapper = await mountApp();
    await openRow(wrapper, 1);

    expect(pane(wrapper).find(".pane-steps").exists()).toBe(false);
  });
});

describe("returning from the reader", () => {
  it("brings the entry just read into view", async () => {
    const wrapper = await mountApp();
    const scrolled: string[] = [];
    // jsdom reports a zero rect and has no scrolling, so record the request.
    const original = Element.prototype.scrollIntoView;
    Element.prototype.scrollIntoView = function (this: Element) {
      const id = this.getAttribute("data-entry-id");
      if (id !== null) scrolled.push(id);
    };

    try {
      await wrapper.findAll(".entry")[1].trigger("click");
      await flush();
      const readId = openEntryId(wrapper);

      pane(wrapper).vm.$emit("close");
      await nextTick();
      await nextTick();

      expect(list(wrapper).isVisible()).toBe(true);
      expect(list(wrapper).props("selectedEntryId")).toBe(readId);
      expect(scrolled).toContain(String(readId));
    } finally {
      Element.prototype.scrollIntoView = original;
    }
  });

  it("reveals the entry last reached by swiping", async () => {
    const wrapper = await mountApp();
    const scrolled: string[] = [];
    const original = Element.prototype.scrollIntoView;
    Element.prototype.scrollIntoView = function (this: Element) {
      const id = this.getAttribute("data-entry-id");
      if (id !== null) scrolled.push(id);
    };

    try {
      await wrapper.findAll(".entry")[1].trigger("click");
      await flush();
      const content = wrapper.get(".content");
      press(content.element, "pointerdown", 300, 300);
      press(window, "pointermove", 100, 302);
      press(window, "pointerup", 100, 302);
      await new Promise((resolve) => setTimeout(resolve, 180));
      await flush();

      const swipedTo = openEntryId(wrapper);
      pane(wrapper).vm.$emit("close");
      await nextTick();
      await nextTick();

      expect(list(wrapper).props("selectedEntryId")).toBe(swipedTo);
      expect(scrolled).toContain(String(swipedTo));
    } finally {
      Element.prototype.scrollIntoView = original;
    }
  });
});

/** The arguments of the most recent per-feed refresh. */
function lastRefreshArgs(): Record<string, unknown> | undefined {
  const calls = backend.calls.filter((c) => c.cmd === "refresh_feed");
  return calls[calls.length - 1]?.args;
}

/**
 * A downward drag on the list itself, as touch events.
 *
 * The pull listens to touch rather than pointer events on purpose: inside a
 * scroll port the browser claims the vertical pan and cancels the pointer
 * stream, so a pointer-driven pull can never commit on a device.
 */
function touch(target: EventTarget, type: string, x: number, y: number) {
  const event = new Event(type, { bubbles: true, cancelable: true });
  const point = { clientX: x, clientY: y };
  Object.assign(event, {
    touches: type === "touchend" ? [] : [point],
    changedTouches: [point],
  });
  target.dispatchEvent(event);
  return event;
}

async function pullList(wrapper: VueWrapper, dy: number) {
  const listEl = wrapper.get(".entries").element;
  touch(listEl, "touchstart", 180, 120);
  touch(listEl, "touchmove", 180, 120 + dy / 2);
  touch(listEl, "touchmove", 180, 120 + dy);
  touch(listEl, "touchend", 180, 120 + dy);
  await flush();
}

describe("pulling the list to refresh", () => {
  it("refreshes the feed the list is showing", async () => {
    const wrapper = await mountApp();
    wrapper.findComponent(Sidebar).vm.$emit("select", { kind: "feed", id: 1 });
    await flush();
    const before = backend.countCalls("refresh_feed");

    await pullList(wrapper, 200);

    expect(backend.countCalls("refresh_feed")).toBe(before + 1);
    expect(lastRefreshArgs()).toEqual({ feedId: 1 });
  });

  it("refreshes every feed when the list shows all entries", async () => {
    const wrapper = await mountApp();
    const before = backend.countCalls("refresh_feed");

    await pullList(wrapper, 200);

    expect(backend.countCalls("refresh_feed")).toBe(before + 1);
    expect(lastRefreshArgs()).toEqual({ feedId: 1 });
  });

  it("refreshes nothing when the pull is too short", async () => {
    const wrapper = await mountApp();
    const before = backend.countCalls("refresh_feed");

    await pullList(wrapper, 40);

    expect(backend.countCalls("refresh_feed")).toBe(before);
  });

  it("scrolls instead of refreshing when the list is not at its top", async () => {
    const wrapper = await mountApp();
    const listEl = wrapper.get(".entries").element;
    Object.defineProperty(listEl, "scrollTop", { value: 400, configurable: true });
    const before = backend.countCalls("refresh_feed");

    await pullList(wrapper, 200);

    expect(backend.countCalls("refresh_feed")).toBe(before);
  });

  it("refreshes without showing a progress panel", async () => {
    const wrapper = await mountApp();
    backend.defaultRefresh = { new_entries: 2 };

    await pullList(wrapper, 200);

    expect(backend.countCalls("refresh_feed")).toBeGreaterThan(0);
    expect(wrapper.find(".refresh-panel").exists()).toBe(false);
  });

  it("does not start a second run while one is in flight", async () => {
    const wrapper = await mountApp();
    const gate = backend.holdNext("refresh_feed");

    await pullList(wrapper, 200);
    const inFlight = backend.countCalls("refresh_feed");
    await pullList(wrapper, 200);

    expect(backend.countCalls("refresh_feed")).toBe(inFlight);
    gate.release();
    await flush();
  });
});

/**
 * The gesture's own answer. It is a short bounded acknowledgement of the pull,
 * not a progress indicator: the run it asked for carries on in the background.
 */
describe("the pull's feedback", () => {
  it("keeps the pull indicator until the run settles", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const wrapper = await mountApp();
    const gate = backend.holdNext("refresh_feed");

    await pullList(wrapper, 200);

    expect(wrapper.get(".pull-hint").text()).toContain("Refreshing…");
    expect(wrapper.get(".entries").attributes("style")).toContain(
      "translateY(56px)",
    );

    // The run is still in flight well past the old bounded acknowledgement:
    // the gap stays open showing the refresh is running.
    await vi.advanceTimersByTimeAsync(2000);
    expect(wrapper.get(".pull-hint").text()).toContain("Refreshing…");
    expect(wrapper.get(".entries").attributes("style")).toContain(
      "translateY(56px)",
    );
    expect(wrapper.find(".refresh-notice").exists()).toBe(false);

    gate.release();
    await flush();

    expect(wrapper.get(".pull-hint").text()).not.toContain("Refreshing…");
    expect(wrapper.get(".entries").attributes("style")).toContain(
      "translateY(0px)",
    );
    // The completion notice is the answer once the run ends.
    expect(wrapper.get(".refresh-notice").text()).toBe("No new entries");
  });

  it("answers a pull that found nothing to fetch, then gets out of the way", async () => {
    const wrapper = await mountApp();
    // Every feed was fetched a moment ago, so the gesture starts no run — the
    // list's own answer is all the reader gets.
    backend.feeds.forEach((feed) => {
      feed.last_fetched_at = new Date().toISOString();
    });
    wrapper.findComponent(Sidebar).vm.$emit("changed");
    await flush();
    vi.useFakeTimers({ shouldAdvanceTime: true });

    await pullList(wrapper, 200);
    expect(wrapper.get(".pull-hint").text()).toContain("Refreshing…");

    await vi.advanceTimersByTimeAsync(600);
    expect(wrapper.get(".pull-hint").text()).not.toContain("Refreshing…");
    expect(wrapper.find(".refresh-notice").exists()).toBe(true);
    expect(wrapper.get(".refresh-notice").text()).toBe("No new entries");
    vi.useRealTimers();
  });
});
