import { mount, type VueWrapper } from "@vue/test-utils";
import { nextTick } from "vue";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import EntryList from "../components/EntryList.vue";
import SyncControl from "../components/SyncControl.vue";
import type { EntryListItem } from "../api";
import {
  FakeIntersectionObserver,
  stubScrollGeometry,
} from "./fakeBackend";
import { menuItemLabels, menuPanel } from "./menuPanel";
import { syncState } from "../lib/sync-state";

function makeRow(id: number, overrides: Partial<EntryListItem> = {}): EntryListItem {
  const stamp = `2026-01-01T00:${String(id).padStart(2, "0")}:00+00:00`;
  return {
    id,
    feed_id: 1,
    title: `Entry ${id}`,
    link: null,
    excerpt: "",
    image_url: null,
    published_at: stamp,
    sort_key: stamp,
    is_read: false,
    is_starred: false,
    author: null,
    author_avatar_url: null,
    ...overrides,
  };
}

/** The wrapper the current test mounted, so a teleported menu panel does not
 *  outlive its test. */
let mounted: VueWrapper | null = null;

function render(overrides: Partial<Record<string, unknown>> = {}): VueWrapper {
  mounted = mount(EntryList, {
    props: {
      entries: [makeRow(2), makeRow(1)],
      selectedEntryId: null,
      view: "all",
      refreshing: false,
      unreadFilterAvailable: true,
      unreadTotal: null,
      starredActive: false,
      starredReturnLabel: null,
      viewedCount: 2,
      total: 120,
      hasMore: true,
      loadingMore: false,
      feedTitles: { 1: "Feed One" },
      feedInfo: { 1: { icon_url: null, site_url: null, title: "Feed One", url: "https://feed.one/feed" } },
      showFeedLabel: true,
      batchActionsAvailable: true,
      narrow: false,
      touch: false,
      hasFeeds: true,
      librarySize: 120,
      pullRefreshing: false,
      searchOpen: false,
      searchQuery: "",
      activeQuery: "",
      searchFeedMatches: [],
      rowMenuItems: (entry: EntryListItem) => [
        { key: "star", label: entry.is_starred ? "Unstar entry" : "Star entry" },
      ],
      ...overrides,
    },
  });
  return mounted;
}

function emittedLoadMore(wrapper: VueWrapper): number {
  return (wrapper.emitted("loadMore") ?? []).length;
}

beforeEach(() => {
  // The control reads one shared state; a test must not inherit another's.
  syncState.value = { configured: false, pending: false, last: null };
  FakeIntersectionObserver.reset();
  vi.stubGlobal("IntersectionObserver", FakeIntersectionObserver);
  stubScrollGeometry(false);
});

afterEach(() => {
  mounted?.unmount();
  mounted = null;
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe("scroll sentinel", () => {
  it("is observed against the scrolling list, slightly before the end", () => {
    render();
    const observer = FakeIntersectionObserver.last();
    expect(observer.options?.root).toBeTruthy();
    expect(observer.options?.rootMargin).toBe("150px 0px");
    expect(observer.target?.classList.contains("sentinel")).toBe(true);
  });

  it("asks for another batch when it comes into view", () => {
    const wrapper = render();
    FakeIntersectionObserver.last().trigger(true);
    expect(emittedLoadMore(wrapper)).toBe(1);
  });

  it("stays quiet while it is out of view", () => {
    const wrapper = render();
    FakeIntersectionObserver.last().trigger(false);
    expect(emittedLoadMore(wrapper)).toBe(0);
  });

  it("does not ask once there is nothing more to load", () => {
    const wrapper = render({ hasMore: false });
    FakeIntersectionObserver.last().trigger(true);
    expect(emittedLoadMore(wrapper)).toBe(0);
  });

  it("asks again after a batch lands if it is still on screen", async () => {
    stubScrollGeometry(true);
    const wrapper = render();
    await wrapper.setProps({ loadingMore: true });
    await wrapper.setProps({ loadingMore: false });
    expect(emittedLoadMore(wrapper)).toBe(1);
  });

  it("does not ask again when the finished batch scrolled it away", async () => {
    stubScrollGeometry(false);
    const wrapper = render();
    await wrapper.setProps({ loadingMore: true });
    await wrapper.setProps({ loadingMore: false });
    expect(emittedLoadMore(wrapper)).toBe(0);
  });
});

describe("footer and states", () => {
  it("shows loaded rows against the filtered total", () => {
    const wrapper = render({ viewedCount: 150, total: 12438 });
    expect(wrapper.find(".progress").text()).toBe("150 / 12438 entries viewed");
  });

  it("marks the end of the list", async () => {
    const wrapper = render({ hasMore: false });
    expect(wrapper.find(".sentinel").text()).toBe("End of list");

    await wrapper.setProps({ hasMore: true });
    expect(wrapper.find(".sentinel").text()).toBe("Scroll for more");

    await wrapper.setProps({ loadingMore: true });
    expect(wrapper.find(".sentinel").text()).toBe("Loading…");
  });

  it("hides the sentinel while there is nothing to scroll", () => {
    const wrapper = render({ entries: [], viewedCount: 0, hasMore: false });
    expect(wrapper.get(".empty-title").text()).toBe("Nothing here yet");
    expect(wrapper.get(".sentinel").classes()).toContain("hidden");
  });

  it("has no previous/next controls or arrival banner any more", () => {
    const wrapper = render();
    expect(wrapper.find(".pager").exists()).toBe(false);
    expect(wrapper.find(".new-arrivals").exists()).toBe(false);
    expect(wrapper.findAll(".entry")).toHaveLength(2);
  });
});

/**
 * On the narrow layout the controls live in a bar at the foot of the list, not
 * in a header above it. jsdom sees structure, not CSS: the bar's placement is
 * the stylesheet's `order`, which is measured on the emulator (task 4.2), so
 * what belongs here is that the bar holds every control and that nothing else
 * claims the screen's chrome.
 */
describe("narrow bottom bar", () => {
  it("holds every control the header used to hold", () => {
    const wrapper = render({ narrow: true, touch: true });
    const bar = wrapper.get(".list-header");

    // The bar is marked as the narrow variant — the class its layout keys on.
    expect(bar.classes()).toContain("narrow-header");
    expect(bar.get(".nav-toggle").attributes("aria-label")).toBe(
      "Open folders and feeds",
    );
    // One control per state pair rather than two labelled tabs: the row has to
    // hold them, the star toggle, the batch mark and sync on one line.
    expect(bar.get(".filter-toggle").attributes("aria-label")).toBe(
      "Show unread entries only",
    );
    expect(bar.get(".starred-toggle").attributes("aria-label")).toBe(
      "Switch to Starred",
    );
    expect(bar.find(".mark-rendered").exists()).toBe(true);
    expect(bar.findComponent(SyncControl).exists()).toBe(true);
    // Refreshing on a phone is the pull gesture, so no refresh button — same
    // as before the move.
    expect(bar.find(".refresh-all").exists()).toBe(false);
  });

  it("drops the progress line, leaving only controls in the chrome", () => {
    const wrapper = render({ narrow: true, touch: true });

    expect(wrapper.find(".list-footer").exists()).toBe(false);
    expect(wrapper.find(".progress").exists()).toBe(false);
    // The bar is the only chrome: the list itself starts at the top.
    expect(wrapper.findAll("header")).toHaveLength(1);
  });

  it("keeps the wide header and its progress line in place", () => {
    const wrapper = render();

    const header = wrapper.get(".list-header");
    expect(header.classes()).not.toContain("narrow-header");
    expect(header.find(".refresh-all").exists()).toBe(true);
    expect(header.find(".nav-toggle").exists()).toBe(false);
    expect(wrapper.find(".list-footer").exists()).toBe(true);
    expect(wrapper.get(".progress").text()).toBe("2 / 120 entries viewed");
  });
});

/**
 * The row's two toggles: one for the filter, one for the Starred view. Each
 * glyph states the state it is in, `aria-pressed` states it for a screen
 * reader, and the accessible name states the action the next activation
 * performs — the convention the reading pane's read toggle already uses.
 */
describe("control row toggles", () => {
  it("offers one filter control, named for the action it performs", async () => {
    const wrapper = render({ view: "unread" });
    const filter = wrapper.get(".filter-toggle");

    expect(filter.attributes("aria-pressed")).toBe("true");
    expect(filter.attributes("aria-label")).toBe("Show all entries");

    await filter.trigger("click");
    expect(wrapper.emitted("setView")).toEqual([["all"]]);
  });

  it("names the unread filter while the all-entries filter is in effect", () => {
    const wrapper = render({ view: "all" });
    const filter = wrapper.get(".filter-toggle");

    expect(filter.attributes("aria-label")).toBe("Show unread entries only");
    expect(filter.attributes("aria-pressed")).toBe("false");
  });

  it("carries the scope's total unread count as a narrow-only badge", () => {
    const wrapper = render({ narrow: true, unreadTotal: 45 });

    const badge = wrapper.get(".filter-toggle .filter-badge");
    expect(badge.text()).toBe("45");
    expect(badge.attributes("aria-hidden")).toBe("true");
    // The accessible name states the figure too, since the badge is hidden.
    expect(wrapper.get(".filter-toggle").attributes("aria-label")).toContain(
      "45 unread",
    );
    // The batch-mark control keeps its own loaded-rows count: the two rows in
    // the seeded list are unread.
    expect(wrapper.get(".mark-rendered").text()).toContain("2");
  });

  it("shows no badge for zero unread, or where the list has no unread concept", () => {
    expect(render({ narrow: true, unreadTotal: 0 }).find(".filter-badge").exists()).toBe(
      false,
    );
    expect(
      render({ narrow: true, unreadTotal: null }).find(".filter-badge").exists(),
    ).toBe(false);
    expect(
      render({ narrow: true, unreadTotal: null, unreadFilterAvailable: false })
        .find(".filter-badge")
        .exists(),
    ).toBe(false);
  });

  it("shows the badge on the narrow layout only", () => {
    const wide = render({ narrow: false, unreadTotal: 45 });
    expect(wide.find(".filter-badge").exists()).toBe(false);
    // The wide header still names the count on the control.
    expect(wide.get(".filter-toggle").attributes("aria-label")).toContain("45 unread");
  });

  it("keeps the refresh control enabled and static when nothing runs", () => {
    const wrapper = render();
    const button = wrapper.get(".refresh-all");

    expect(button.attributes("disabled")).toBeUndefined();
    expect(button.attributes("aria-busy")).toBe("false");
    expect(button.attributes("aria-label")).toBe("Refresh all feeds");
    expect(button.get(".glyph").classes()).not.toContain("spinning");
  });

  it("spins and names itself refreshing while a manual run is in flight", async () => {
    const wrapper = render({ refreshing: true });
    const button = wrapper.get(".refresh-all");

    expect(button.attributes("aria-busy")).toBe("true");
    expect(button.attributes("title")).toBe("Refreshing…");
    expect(button.attributes("aria-label")).toBe("Refreshing…");
    expect(button.get(".glyph").classes()).toContain("spinning");
    // The control never disables itself: another trigger only extends the run.
    expect(button.attributes("disabled")).toBeUndefined();

    await button.trigger("click");
    expect(wrapper.emitted("refreshAll")).toHaveLength(1);
  });

  it("offers no filter control where the list has no unread filter", () => {
    const wrapper = render({ unreadFilterAvailable: false });

    expect(wrapper.find(".filter-toggle").exists()).toBe(false);
    // The star toggle is not a filter: it stays, and it is what leaves the view.
    expect(wrapper.find(".starred-toggle").exists()).toBe(true);
  });

  it("offers the star toggle named for the Starred view it would enter", async () => {
    const wrapper = render({ starredActive: false, starredReturnLabel: null });
    const star = wrapper.get(".starred-toggle");

    expect(star.attributes("aria-label")).toBe("Switch to Starred");
    expect(star.attributes("aria-pressed")).toBe("false");

    await star.trigger("click");
    expect(wrapper.emitted("toggleStarred")).toHaveLength(1);
  });

  it("names where the star toggle returns from inside the Starred view", () => {
    const wrapper = render({ starredActive: true, starredReturnLabel: "News" });
    const star = wrapper.get(".starred-toggle");

    expect(star.attributes("aria-label")).toBe("Return to News");
    expect(star.attributes("aria-pressed")).toBe("true");
  });
});

describe("row detail", () => {
  const NOW = Date.parse("2026-03-10T12:00:00Z");

  function ago(ms: number): string {
    return new Date(NOW - ms).toISOString();
  }

  beforeEach(() => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    vi.setSystemTime(NOW);
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it("renders cover, title, excerpt, feed label, relative time, and star", () => {
    const wrapper = render({
      entries: [
        makeRow(1, {
          title: "A title",
          excerpt: "A short excerpt.",
          image_url: "https://img.example/cover.jpg",
          published_at: ago(20 * 60_000),
        }),
      ],
    });

    const row = wrapper.find(".entry");
    expect(row.find(".entry-cover").attributes("src")).toBe(
      "https://img.example/cover.jpg",
    );
    expect(row.find(".entry-cover").attributes("loading")).toBe("lazy");
    expect(row.find(".entry-title").text()).toBe("A title");
    expect(row.find(".entry-excerpt").text()).toBe("A short excerpt.");
    expect(row.find(".entry-feed").text()).toBe("Feed One");
    expect(row.find(".entry-date").text()).toBe("20m");
    expect(row.find(".star").exists()).toBe(true);
  });

  it("shows the starred state as a mark where the row has no star button", () => {
    const wrapper = render({
      touch: true,
      entries: [makeRow(1, { is_starred: true }), makeRow(2)],
    });

    const [starred, plain] = wrapper.findAll(".entry");
    expect(starred.find(".star").exists()).toBe(false);
    expect(starred.find(".entry-star-mark").exists()).toBe(true);
    // The glyph is decorative; the state is text for a screen reader.
    expect(starred.find(".entry-star-mark").text()).toContain("Starred");
    expect(plain.find(".entry-star-mark").exists()).toBe(false);
  });

  it("does not repeat the starred state beside its own button", () => {
    const wrapper = render({ entries: [makeRow(1, { is_starred: true })] });

    const row = wrapper.find(".entry");
    expect(row.find(".star").classes()).toContain("starred");
    expect(row.find(".entry-star-mark").exists()).toBe(false);
  });

  // The row's own background treatment hangs off this class; the styles that
  // paint it live in the component's <style>, which jsdom never evaluates, so
  // the binding itself is what a test can hold on to.
  it("carries the starred state on the row itself", () => {
    const wrapper = render({
      entries: [makeRow(1, { is_starred: true }), makeRow(2)],
    });

    const [starred, plain] = wrapper.findAll(".entry");
    expect(starred.classes()).toContain("starred");
    expect(plain.classes()).not.toContain("starred");
  });

  it("draws the star and the actions trigger inside the meta line", () => {
    const wrapper = render({ entries: [makeRow(1)] });

    const meta = wrapper.get(".entry-meta").element;
    const star = wrapper.get(".entry .star").element;
    const trigger = wrapper.get(".entry .row-menu-trigger").element;
    // Both controls live in the third line, not beside the title, so the
    // title and excerpt keep the row's full width.
    expect(meta.contains(star)).toBe(true);
    expect(meta.contains(trigger)).toBe(true);
    // Star first, the menu immediately after it at the line's trailing edge.
    expect(star.nextElementSibling?.contains(trigger)).toBe(true);
  });

  it("keeps the row's width for its text on a touch layout", () => {
    const wrapper = render({ touch: true, entries: [makeRow(1)] });

    const row = wrapper.find(".entry");
    // Neither control exists to reserve space for, so nothing pads for one.
    expect(row.find(".star").exists()).toBe(false);
    expect(row.find(".mark-above").exists()).toBe(false);
    expect(row.classes()).toContain("touch-row");
  });

  it("puts the full timestamp on the time label", () => {
    const published = ago(3 * 3_600_000);
    const wrapper = render({ entries: [makeRow(1, { published_at: published })] });
    expect(wrapper.find(".entry-date").attributes("title")).toBe(
      new Date(published).toLocaleString(),
    );
  });

  it("omits the cover slot and the excerpt line when absent", () => {
    const wrapper = render({ entries: [makeRow(1)] });
    const row = wrapper.find(".entry");
    expect(row.find(".entry-cover").exists()).toBe(false);
    expect(row.find(".entry-excerpt").exists()).toBe(false);
  });

  it("drops a broken cover without leaving a placeholder", async () => {
    const wrapper = render({
      entries: [makeRow(1, { image_url: "https://img.example/gone.jpg" })],
    });
    expect(wrapper.find(".entry-cover").exists()).toBe(true);

    await wrapper.find(".entry-cover").trigger("error");

    expect(wrapper.find(".entry-cover").exists()).toBe(false);
    expect(wrapper.find(".entry-title").exists()).toBe(true);
  });

  it("shows the author avatar and name at the start of the meta line", () => {
    const wrapper = render({
      entries: [
        makeRow(1, {
          author: "Alice",
          author_avatar_url: "https://img.example/avatar.jpg",
        }),
      ],
    });
    const row = wrapper.find(".entry");
    const avatar = row.find(".entry-author-avatar");
    expect(avatar.exists()).toBe(true);
    expect(avatar.attributes("src")).toBe("https://img.example/avatar.jpg");
    expect(avatar.attributes("loading")).toBe("lazy");
    expect(avatar.attributes("referrerpolicy")).toBe("no-referrer");
    expect(row.find(".entry-author").text()).toBe("Alice");
    expect(row.find(".entry-author").element.nextElementSibling?.textContent).toBe("· ");
    expect(row.find(".entry-feed").text()).toBe("Feed One");
  });

  it("shows the author name alone when there is no avatar", () => {
    const wrapper = render({
      entries: [makeRow(1, { author: "Bob" })],
    });
    const row = wrapper.find(".entry");
    expect(row.find(".entry-author-avatar").exists()).toBe(false);
    expect(row.find(".entry-author").text()).toBe("Bob");
    expect(row.find(".entry-feed").text()).toBe("Feed One");
  });

  it("hides the feed label in a single feed's view", () => {
    const wrapper = render({ showFeedLabel: false });
    expect(wrapper.find(".entry-feed").exists()).toBe(false);
    expect(wrapper.find(".entry-date").exists()).toBe(true);
  });

  it("has no feed label for an unknown feed", () => {
    const wrapper = render({ entries: [makeRow(1, { feed_id: 99 })] });
    expect(wrapper.find(".entry-feed").exists()).toBe(false);
  });

  it("falls back to the ordering time for an entry with no publication date", () => {
    const wrapper = render({
      entries: [
        makeRow(1, { published_at: null, sort_key: ago(2 * 3_600_000) }),
      ],
    });
    expect(wrapper.find(".entry-date").text()).toBe("2h");
  });
});

describe("batch read actions", () => {
  /** Newest first, as the list renders: three unread and one read in between. */
  function mixedRows(): EntryListItem[] {
    return [
      makeRow(4),
      makeRow(3),
      makeRow(2, { is_read: true }),
      makeRow(1),
    ];
  }

  /** The items this fake container offers: the row's star and its batch mark,
   *  with the count taken from the rows above — which is exactly what the real
   *  container computes. */
  function itemsFor(rows: EntryListItem[]) {
    return (entry: EntryListItem, index: number) => {
      const items = [
        { key: "star", label: entry.is_starred ? "Unstar entry" : "Star entry" },
      ];
      const count = rows.slice(0, index).filter((row) => !row.is_read).length;
      if (count > 0) {
        items.push({
          key: "mark-above",
          label: `Mark ${count} ${count === 1 ? "entry" : "entries"} above read`,
        });
      }
      return items;
    };
  }

  it("labels the header action with the unread rows on this page", () => {
    const wrapper = render({ entries: mixedRows() });
    const mark = wrapper.get(".mark-rendered");
    // The count is what stays visible; the sentence is the accessible name.
    expect(mark.text()).toBe("✓3");
    expect(mark.attributes("aria-label")).toBe(
      "Mark 3 unread entries on this page as read",
    );
    expect(mark.attributes("title")).toBe(
      "Mark 3 unread entries on this page as read",
    );
  });

  it("marks the rendered page, not the whole selection", async () => {
    const wrapper = render({ entries: mixedRows(), total: 12_438 });
    await wrapper.find(".mark-rendered").trigger("click");
    expect(wrapper.emitted("markRendered")).toHaveLength(1);
  });

  it("disables the header action when the page holds no unread rows", () => {
    const wrapper = render({
      entries: [makeRow(2, { is_read: true }), makeRow(1, { is_read: true })],
    });
    expect(wrapper.find(".mark-rendered").attributes("disabled")).toBeDefined();
  });

  it("asks the container for each row's actions, with its own index", () => {
    const rows = mixedRows();
    const rowMenuItems = vi.fn(itemsFor(rows));
    const wrapper = render({ entries: rows, rowMenuItems });

    // Every row asks once per render, and the index is the row's position in
    // the list, which is what the count of unread entries above it depends on.
    expect(rowMenuItems).toHaveBeenCalledWith(rows[1], 1);
    expect(wrapper.findAll(".row-menu-trigger")).toHaveLength(rows.length);
  });

  it("offers the row's whole action set in one menu", async () => {
    const rows = mixedRows();
    const wrapper = render({ entries: rows, rowMenuItems: itemsFor(rows) });

    await wrapper.findAll(".row-menu-trigger")[2].trigger("click");

    // Row 2 has two unread rows above it: the count is the row's, not the page's.
    expect(menuItemLabels()).toEqual(["Star entry", "Mark 2 entries above read"]);
  });

  it("reports the row whose action was chosen, not just the key", async () => {
    const rows = mixedRows();
    const wrapper = render({ entries: rows, rowMenuItems: itemsFor(rows) });

    await wrapper.findAll(".row-menu-trigger")[1].trigger("click");
    menuPanel()?.querySelectorAll<HTMLElement>(".row-menu-item")[1]?.click();

    expect(wrapper.emitted("rowMenuSelect")).toEqual([[rows[1], 1, "mark-above"]]);
  });

  it("opens the row's menu at the pointer on a right-click", async () => {
    const rows = mixedRows();
    const wrapper = render({ entries: rows, rowMenuItems: itemsFor(rows) });

    const event = new MouseEvent("contextmenu", {
      bubbles: true,
      cancelable: true,
      clientX: 120,
      clientY: 300,
    });
    wrapper.findAll(".entry")[1].element.dispatchEvent(event);
    await nextTick();

    // The browser's own menu is replaced, not supplemented.
    expect(event.defaultPrevented).toBe(true);
    expect(menuPanel()).not.toBeNull();
  });

  it("does not open the entry whose menu was used", async () => {
    const rows = mixedRows();
    const wrapper = render({ entries: rows, rowMenuItems: itemsFor(rows) });

    await wrapper.findAll(".row-menu-trigger")[0].trigger("click");

    expect(wrapper.emitted("select")).toBeUndefined();
  });
});

describe("the sync control in the header", () => {
  const configured = () => {
    syncState.value = { configured: true, pending: false, last: null };
  };

  it("is part of the header on both layouts", () => {
    configured();
    const wrapper = render({ narrow: true });
    expect(wrapper.find(".list-header").findComponent(SyncControl).exists()).toBe(
      true,
    );
  });

  it("is present but disabled while no connection is configured", () => {
    const wrapper = render();
    const button = wrapper.get(".list-header .sync-control");
    expect(button.attributes("disabled")).toBeDefined();
    expect(button.attributes("title")).toContain("not configured");
  });

  it("is identical in both layouts, sized for a fingertip on the narrow one", () => {
    configured();
    expect(render().get(".sync-control").classes()).not.toContain("touch-target");

    const narrow = render({ narrow: true });
    expect(narrow.get(".sync-control").classes()).toContain("touch-target");
  });

  it("passes a started sync's outcome and effect up to the app", async () => {
    configured();
    const wrapper = render({ narrow: true });
    wrapper.findComponent(SyncControl).vm.$emit("applied");
    wrapper.findComponent(SyncControl).vm.$emit("report", {
      ran_at: new Date(0).toISOString(),
      outcome: "synced",
      detail: "uploaded local changes",
      applied: true,
    });
    await wrapper.vm.$nextTick();

    expect(wrapper.emitted("syncApplied")).toHaveLength(1);
    expect(wrapper.emitted("syncReport")?.[0]).toEqual([
      expect.objectContaining({ detail: "uploaded local changes" }),
    ]);
  });
});

/* --- The empty list ------------------------------------------------------- */

/**
 * An empty column is the list's most common dead end, so it says which of the
 * empties it is and offers the one action that would change it. The four are
 * distinguished by what the list is showing, not by a message hardcoded to the
 * most frequent one.
 */
describe("the empty list", () => {
  it("names the library as the thing that is missing, and offers to add one", () => {
    const wrapper = render({ entries: [], hasFeeds: false });

    expect(wrapper.get(".empty-title").text()).toBe("No subscriptions yet");
    expect(wrapper.get(".empty-hint").text()).toContain("Add a feed");
    expect(wrapper.get(".empty-glyph").text()).toBe("＋");

    wrapper.get(".empty-action").trigger("click");
    expect(wrapper.emitted("openSettings")).toHaveLength(1);
  });

  it("offers the way out of an unread view that has caught up", () => {
    const wrapper = render({ entries: [], view: "unread" });

    expect(wrapper.get(".empty-title").text()).toBe("You're all caught up");
    expect(wrapper.get(".empty-action").text()).toContain("Show all entries");

    wrapper.get(".empty-action").trigger("click");
    expect(wrapper.emitted("setView")?.[0]).toEqual(["all"]);
  });

  it("offers a check when there is simply nothing to show yet", () => {
    const wrapper = render({ entries: [] });

    expect(wrapper.get(".empty-title").text()).toBe("Nothing here yet");
    expect(wrapper.get(".empty-action").text()).toContain(
      "Check for new articles",
    );

    wrapper.get(".empty-action").trigger("click");
    expect(wrapper.emitted("refreshAll")).toHaveLength(1);
  });

  it("asks for a check, not a filter change, when nothing was ever fetched", () => {
    // A subscription with no articles yet: the unread view is empty, but
    // showing all entries would show the same emptiness.
    const wrapper = render({ entries: [], view: "unread", librarySize: 0 });

    expect(wrapper.get(".empty-title").text()).toBe("Nothing here yet");
    wrapper.get(".empty-action").trigger("click");
    expect(wrapper.emitted("setView")).toBeUndefined();
    expect(wrapper.emitted("refreshAll")).toHaveLength(1);
  });

  it("leaves the Starred view without an action it cannot perform", () => {
    const wrapper = render({
      entries: [],
      starredActive: true,
      unreadFilterAvailable: false,
    });

    expect(wrapper.get(".empty-title").text()).toBe("Nothing starred yet");
    expect(wrapper.find(".empty-action").exists()).toBe(false);
  });

  it("offers its action while a refresh runs in the background", () => {
    const wrapper = render({ entries: [] });

    expect(wrapper.get(".empty-action").attributes("disabled")).toBeUndefined();
  });
});

/* --- The pull's own feedback ---------------------------------------------- */

/** A touch stream in the shape the pull machine reads. */
function touchOn(target: EventTarget, type: string, x: number, y: number) {
  const event = new Event(type, { bubbles: true, cancelable: true });
  const point = { clientX: x, clientY: y };
  Object.assign(event, {
    touches: type === "touchend" ? [] : [point],
    changedTouches: [point],
  });
  target.dispatchEvent(event);
}

/**
 * The gesture's two answers: what the finger is doing while it pulls, and what
 * happened to the refresh it asked for once the finger left. Without them the
 * list simply snaps back and the reader is left to guess whether the pull was
 * heard at all.
 */
describe("the pull's feedback", () => {
  it("follows the finger and says when releasing would refresh", async () => {
    const wrapper = render({ narrow: true, touch: true });
    const list = wrapper.get(".entries").element;

    touchOn(list, "touchstart", 180, 120);
    touchOn(list, "touchmove", 180, 160);
    await nextTick();

    // 40px of travel at the half-resistance rate is 20px of list: short of the
    // 64px that commits, so the hint asks for more rather than promising a run.
    expect(wrapper.get(".pull-hint").text()).toContain("Pull to refresh");
    expect(wrapper.get(".pull-hint").attributes("style")).toContain(
      "height: 20px",
    );
    expect(wrapper.get(".entries").attributes("style")).toContain(
      "translateY(20px)",
    );

    touchOn(list, "touchmove", 180, 400);
    await nextTick();

    expect(wrapper.get(".pull-hint").text()).toContain("Release to refresh");

    touchOn(list, "touchend", 180, 400);
    await nextTick();

    expect(wrapper.emitted("pullRefresh")).toHaveLength(1);
    // Released, and nothing is refreshing yet: the slot closes again instead of
    // leaving a stale instruction on screen.
    expect(wrapper.get(".pull-hint").attributes("style")).toContain(
      "height: 0px",
    );
  });

  it("holds the list open on the refresh the gesture asked for", async () => {
    const wrapper = render({ narrow: true, touch: true, pullRefreshing: true });
    await nextTick();

    expect(wrapper.get(".pull-hint").text()).toContain("Refreshing…");
    expect(wrapper.get(".pull-hint").attributes("style")).toContain(
      "height: 56px",
    );
    expect(wrapper.get(".entries").attributes("style")).toContain(
      "translateY(56px)",
    );

    await wrapper.setProps({ pullRefreshing: false });

    expect(wrapper.get(".pull-hint").attributes("style")).toContain(
      "visibility: hidden",
    );
    expect(wrapper.get(".entries").attributes("style")).toContain(
      "translateY(0px)",
    );
  });

  it("lets the finger take over again while a refresh is still running", async () => {
    const wrapper = render({ narrow: true, touch: true, pullRefreshing: true });
    const list = wrapper.get(".entries").element;

    touchOn(list, "touchstart", 180, 120);
    touchOn(list, "touchmove", 180, 180);
    await nextTick();

    // The finger's own instruction wins while it is down, and the slot never
    // collapses below the refresh's own height under it.
    expect(wrapper.get(".pull-hint").text()).toContain("Pull to refresh");
    expect(wrapper.get(".pull-hint").attributes("style")).toContain(
      "height: 56px",
    );

    touchOn(list, "touchend", 180, 180);
    await nextTick();
    expect(wrapper.get(".pull-hint").text()).toContain("Refreshing…");
  });
});

describe("search", () => {
  it("offers a search control in the header, named for the action it performs", async () => {
    const wrapper = render();
    const toggle = wrapper.get(".search-toggle");
    expect(toggle.attributes("aria-label")).toBe("Search feeds and articles");
    expect(toggle.attributes("aria-pressed")).toBe("false");

    await toggle.trigger("click");
    expect(wrapper.emitted("toggleSearch")).toHaveLength(1);
  });

  it("names the control for closing and presses it while the query row is open", () => {
    const wrapper = render({ searchOpen: true });
    const toggle = wrapper.get(".search-toggle");
    expect(toggle.attributes("aria-label")).toBe("Close search");
    expect(toggle.attributes("aria-pressed")).toBe("true");
    expect(toggle.classes()).toContain("active");
  });

  it("shows the query row only while the search is open", async () => {
    const wrapper = render();
    expect(wrapper.find(".search-row").exists()).toBe(false);

    await wrapper.setProps({ searchOpen: true });
    const input = wrapper.get(".search-input");
    expect(input.attributes("aria-label")).toBe("Search feeds and articles");
    expect(input.attributes("placeholder")).toBe("Search feeds and articles");
    expect(input.attributes("type")).toBe("search");
  });

  it("reports each keystroke in the query field", async () => {
    const wrapper = render({ searchOpen: true });
    await wrapper.get(".search-input").setValue("carbon");
    const reported = wrapper.emitted("searchQuery") ?? [];
    expect(reported[reported.length - 1]).toEqual(["carbon"]);
  });

  it("offers a clear control only while there is text, and Escape clears too", async () => {
    const wrapper = render({ searchOpen: true, searchQuery: "" });
    expect(wrapper.find(".search-clear").exists()).toBe(false);

    await wrapper.setProps({ searchQuery: "carbon" });
    await wrapper.get(".search-clear").trigger("click");
    expect(wrapper.emitted("clearSearch")).toHaveLength(1);

    await wrapper.get(".search-input").trigger("keydown", { key: "Escape" });
    expect(wrapper.emitted("clearSearch")).toHaveLength(2);
  });

  it("keeps the query row outside the header on the wide layout", () => {
    const wrapper = render({ searchOpen: true });
    expect(wrapper.find(".list-header .search-row").exists()).toBe(false);
    const order = Array.from(wrapper.element.children).map(
      (el) => (el as HTMLElement).className.split(" ")[0],
    );
    expect(order.indexOf("search-row")).toBeGreaterThan(order.indexOf("list-header"));
    expect(order.indexOf("search-row")).toBeLessThan(order.indexOf("list-body"));
  });

  it("keeps the query row at the top of the list on the narrow layout", () => {
    const wrapper = render({ searchOpen: true, narrow: true, touch: true });
    // The narrow header is the foot bar (`order: 3` in the stylesheet); the
    // query row keeps the default order and precedes the list in the DOM, so
    // it lands at the top of the screen rather than above the keyboard.
    expect(wrapper.get(".list-header").classes()).toContain("narrow-header");
    expect(wrapper.find(".list-header .search-row").exists()).toBe(false);
    const order = Array.from(wrapper.element.children).map(
      (el) => (el as HTMLElement).className.split(" ")[0],
    );
    expect(order.indexOf("search-row")).toBe(1);
    expect(order.indexOf("search-row")).toBeLessThan(order.indexOf("list-body"));
  });
});

describe("feed matches", () => {
  const matches = [
    { id: 3, title: "Feed Three", url: "https://f3.example/feed" },
    { id: 7, title: "Feed Seven", url: "https://f7.example/feed" },
  ];

  it("lists matching subscriptions above the entry rows", () => {
    const wrapper = render({
      searchOpen: true,
      searchQuery: "f",
      activeQuery: "f",
      searchFeedMatches: matches,
    });
    const first = wrapper.get(".entries > li");
    expect(first.classes()).toContain("feed-matches");
    expect(first.text()).toContain("Subscriptions");

    const buttons = wrapper.findAll(".feed-match");
    expect(buttons).toHaveLength(2);
    expect(buttons[0].text()).toContain("Feed Three");
    expect(buttons[0].text()).toContain("https://f3.example/feed");
    expect(buttons[0].element.tagName).toBe("BUTTON");
    expect(buttons[0].attributes("type")).toBe("button");
    expect(buttons[0].attributes("disabled")).toBeUndefined();
  });

  it("emits the chosen subscription's id", async () => {
    const wrapper = render({
      searchOpen: true,
      searchQuery: "f",
      activeQuery: "f",
      searchFeedMatches: matches,
    });
    await wrapper.findAll(".feed-match")[1].trigger("click");
    expect(wrapper.emitted("selectFeed")).toEqual([[7]]);
  });

  it("shows no subscription section when no subscription matches", () => {
    const wrapper = render({
      searchOpen: true,
      searchQuery: "zzz",
      activeQuery: "zzz",
      searchFeedMatches: [],
    });
    expect(wrapper.find(".feed-matches").exists()).toBe(false);
  });
});

describe("the empty search", () => {
  it("names the query and offers no action", () => {
    const wrapper = render({
      entries: [],
      searchOpen: true,
      searchQuery: "zzz",
      activeQuery: "zzz",
      viewedCount: 0,
      total: 0,
      hasMore: false,
    });
    expect(wrapper.get(".empty-title").text()).toBe('No matches for "zzz"');
    expect(wrapper.find(".empty-action").exists()).toBe(false);
    // No end-of-list marker while the list is empty, search included.
    expect(wrapper.get(".sentinel").classes()).toContain("hidden");
  });

  it("shows a matching subscription beside the no-match message when no entry matches", () => {
    const wrapper = render({
      entries: [],
      searchOpen: true,
      searchQuery: "f3",
      activeQuery: "f3",
      searchFeedMatches: [
        { id: 3, title: "Feed Three", url: "https://f3.example/feed" },
      ],
      viewedCount: 0,
      total: 0,
      hasMore: false,
    });
    expect(wrapper.find(".feed-match").exists()).toBe(true);
    expect(wrapper.get(".empty-title").text()).toBe('No matches for "f3"');
    expect(wrapper.find(".empty-action").exists()).toBe(false);
  });

  it("returns to the ordinary empty state when the query is cleared", async () => {
    const wrapper = render({
      entries: [],
      searchOpen: true,
      searchQuery: "zzz",
      activeQuery: "zzz",
      viewedCount: 0,
      total: 0,
      hasMore: false,
      view: "unread",
      librarySize: 120,
    });
    expect(wrapper.get(".empty-title").text()).toBe('No matches for "zzz"');
    expect(wrapper.find(".empty-action").exists()).toBe(false);

    await wrapper.setProps({ activeQuery: "", searchQuery: "" });
    expect(wrapper.get(".empty-title").text()).toBe("You're all caught up");
    expect(wrapper.get(".empty-action").text()).toContain("Show all entries");
  });

  it("shows rows again once a cleared query leaves the library list in view", async () => {
    const wrapper = render({
      entries: [],
      searchOpen: true,
      searchQuery: "zzz",
      activeQuery: "zzz",
      viewedCount: 0,
      total: 0,
      hasMore: false,
    });
    expect(wrapper.find(".empty").exists()).toBe(true);

    await wrapper.setProps({
      entries: [makeRow(2), makeRow(1)],
      searchQuery: "",
      activeQuery: "",
      viewedCount: 2,
      total: 2,
      hasMore: false,
    });
    expect(wrapper.find(".empty").exists()).toBe(false);
    expect(wrapper.findAll(".entry")).toHaveLength(2);
  });

  it("keeps the empty library's own message while a search is active in it", () => {
    const wrapper = render({
      entries: [],
      hasFeeds: false,
      librarySize: 0,
      searchOpen: true,
      searchQuery: "zzz",
      activeQuery: "zzz",
      viewedCount: 0,
      total: 0,
      hasMore: false,
    });
    expect(wrapper.get(".empty-title").text()).toBe("No subscriptions yet");
    expect(wrapper.get(".empty-action").text()).toContain("Add a feed");
  });
});
