import { mount, type VueWrapper } from "@vue/test-utils";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "../App.vue";
import EntryList from "../components/EntryList.vue";
import {
  FakeBackend,
  FakeIntersectionObserver,
  flush,
  stubScrollGeometry,
} from "./fakeBackend";
import { syncState } from "../lib/sync-state";

/** The IPC bridge the mocked `@tauri-apps/api/core` dispatches into. */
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

vi.mock("../lib/notify", () => ({
  notifyRefreshComplete: async () => undefined,
  requestNotificationPermission: async () => undefined,
}));

let backend: FakeBackend;
let mounted: VueWrapper | null = null;

async function mountWith(configure: (b: FakeBackend) => void): Promise<VueWrapper> {
  backend = new FakeBackend({ entries: 6, feeds: 1 });
  configure(backend);
  harness.backend = backend;
  syncState.value = { configured: false, pending: false, last: null };
  FakeIntersectionObserver.reset();
  vi.stubGlobal("IntersectionObserver", FakeIntersectionObserver);
  stubScrollGeometry(false);
  mounted = mount(App);
  const wrapper = mounted;
  await flush();
  return wrapper;
}

async function mountApp(): Promise<VueWrapper> {
  return mountWith(() => {});
}

function list(wrapper: VueWrapper) {
  return wrapper.findComponent(EntryList);
}

function listCalls() {
  return backend.calls.filter((c) => c.cmd === "list_entries");
}

function translateCalls() {
  return backend.calls.filter((c) => c.cmd === "translate_batch");
}

/** The ids one `translate_batch` call carried. */
function sentIds(index: number): number[] {
  return (translateCalls()[index].args.ids ?? []) as number[];
}

beforeEach(() => {
  FakeIntersectionObserver.reset();
  stubScrollGeometry(false);
});

afterEach(() => {
  mounted?.unmount();
  mounted = null;
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe("the translation cycle", () => {
  it("asks once and does not read the list again when nothing was written", async () => {
    const wrapper = await mountApp();

    expect(translateCalls()).toHaveLength(1);
    // One load, one cycle, no second pass: the common case costs nothing.
    expect(listCalls()).toHaveLength(1);
    expect(wrapper.findAll(".entry")).toHaveLength(4); // 6 seeded, 2 read: the unread filter is what is listed
  });

  it("asks about the rows the list has loaded, not the library", async () => {
    await mountApp();

    // 6 seeded, 2 read: the unread view loaded 5, 4, 2, 1 and nothing else.
    // The queue is bounded to that window, so entries the reader cannot see —
    // the read pair here, more elsewhere — are never asked about.
    expect(sentIds(0)).toEqual([5, 4, 2, 1]);
  });

  it("asks nothing while no rows are loaded", async () => {
    backend = new FakeBackend({ entries: 0, feeds: 1 });
    harness.backend = backend;
    syncState.value = { configured: false, pending: false, last: null };
    FakeIntersectionObserver.reset();
    vi.stubGlobal("IntersectionObserver", FakeIntersectionObserver);
    stubScrollGeometry(false);
    mounted = mount(App);
    await flush();

    expect(translateCalls(), "no loaded rows, no list to translate for").toHaveLength(0);
  });

  it("includes the entry open in the reading pane in the id set", async () => {
    const wrapper = await mountApp();

    const open = list(wrapper).props("entries")[0];
    list(wrapper).vm.$emit("select", open);
    await flush();

    // A reload runs the cycle again; the open entry rides along once, so the
    // translation block above the article fills in too.
    list(wrapper).vm.$emit("setView", "all");
    await flush();
    const ids = sentIds(translateCalls().length - 1);
    expect(ids).toContain(open.id);
    expect(ids.filter((id) => id === open.id)).toHaveLength(1);
  });

  it("offers a page appended by scrolling to the queue", async () => {
    backend = new FakeBackend({ entries: 60, feeds: 1 });
    // Every row unread, so the first page fills at 50 and the rest waits.
    backend.entries.forEach((e) => {
      e.is_read = false;
    });
    harness.backend = backend;
    syncState.value = { configured: false, pending: false, last: null };
    FakeIntersectionObserver.reset();
    vi.stubGlobal("IntersectionObserver", FakeIntersectionObserver);
    stubScrollGeometry(false);
    mounted = mount(App);
    await flush();
    expect(sentIds(0)).toHaveLength(50);

    const before = translateCalls().length;
    FakeIntersectionObserver.last().trigger(true);
    await flush();

    expect(
      translateCalls().length,
      "the appended page is new work for the queue, without a refresh",
    ).toBe(before + 1);
    expect(sentIds(translateCalls().length - 1)).toHaveLength(60);
  });

  it("shows what the batch wrote without reading the list again", async () => {
    const wrapper = await mountWith((b) => {
      // The listed rows are 5, 4, 2, 1 (newest first, reads filtered out).
      b.translationWrites = [
        { id: 5, title_zh: "条目五", excerpt_zh: "摘要五" },
        { id: 2, title_zh: "条目二", excerpt_zh: "摘要二" },
      ];
    });

    expect(
      translateCalls(),
      "one round writes, and `pending: false` ends the cycle without a probe",
    ).toHaveLength(1);
    // Nothing about the batch changes membership, order, counts, or read
    // state, so re-reading would only re-anchor the window on the newest row
    // and move rows under the reader.
    expect(listCalls()).toHaveLength(1);

    const titles = wrapper.findAll(".entry-title").map((node) => node.text());
    expect(titles).toEqual(["条目五", "Entry 4", "条目二", "Entry 1"]);
    const excerpts = wrapper
      .findAll(".entry-excerpt")
      .map((node) => node.text());
    expect(excerpts).toEqual(["摘要五", "Body 4", "摘要二", "Body 1"]);
  });

  it("keeps running rounds until the queue reports empty", async () => {
    const write = (id: number) => ({
      id,
      title_zh: `条目${id}`,
      excerpt_zh: `摘要${id}`,
    });
    const wrapper = await mountWith((b) => {
      // A full round, a short one, then an empty queue.
      b.translationWriteRounds = [
        { written: [write(5), write(4), write(2), write(1)], pending: true },
        { written: [write(6)], pending: true },
        { written: [], pending: false },
      ];
    });

    // The rounds are sequential awaits rather than timers, so poll for them.
    for (let i = 0; i < 60 && translateCalls().length < 3; i++) await flush(1);

    expect(
      translateCalls(),
      "an empty round with nothing pending ends the cycle",
    ).toHaveLength(3);
    expect(
      listCalls(),
      "and not one of the rounds re-reads the list",
    ).toHaveLength(1);
    // The listed rows are 5, 4, 2, 1 — every round's write is on screen.
    const titles = wrapper.findAll(".entry-title").map((node) => node.text());
    expect(titles).toEqual(["条目5", "条目4", "条目2", "条目1"]);
  });

  it("retries a round that produced nothing while work was still waiting", async () => {
    vi.useFakeTimers();
    try {
      backend = new FakeBackend({ entries: 6, feeds: 1 });
      // The first round is refused by the provider; the retry lands.
      backend.translationWriteRounds = [
        { written: [], pending: true },
        {
          written: [
            { id: 5, title_zh: "条目五", excerpt_zh: "摘要五" },
            { id: 4, title_zh: "条目四", excerpt_zh: "摘要四" },
            { id: 2, title_zh: "条目二", excerpt_zh: "摘要二" },
            { id: 1, title_zh: "条目一", excerpt_zh: "摘要一" },
          ],
          pending: false,
        },
      ];
      harness.backend = backend;
      syncState.value = { configured: false, pending: false, last: null };
      FakeIntersectionObserver.reset();
      vi.stubGlobal("IntersectionObserver", FakeIntersectionObserver);
      stubScrollGeometry(false);
      const wrapper = mount(App);

      await vi.advanceTimersByTimeAsync(0);
      expect(
        translateCalls(),
        "the first round is asked straight away",
      ).toHaveLength(1);

      // Nothing came back, but work is waiting: the cycle pauses instead of
      // giving up, then asks again — which is the difference between a
      // refused round stranding a fetched feed and it clearing it.
      await vi.advanceTimersByTimeAsync(5000);
      expect(translateCalls()).toHaveLength(2);
      const titles = wrapper.findAll(".entry-title").map((node) => node.text());
      expect(titles).toEqual(["条目五", "条目四", "条目二", "条目一"]);

      // The retry emptied the queue, so nothing follows it.
      await vi.advanceTimersByTimeAsync(10_000);
      expect(translateCalls()).toHaveLength(2);
    } finally {
      vi.useRealTimers();
    }
  });

  it("updates the entry open in the reading pane as well", async () => {
    const wrapper = await mountApp();

    const open = list(wrapper).props("entries")[0];
    list(wrapper).vm.$emit("select", open);
    await flush();
    expect(wrapper.get(".pane-title-link").text()).toBe("Entry 5");

    // The batch lands while that entry is open, on a later load of the list.
    backend.translationWrites = [{ id: 5, title_zh: "条目五", excerpt_zh: "摘要五" }];
    list(wrapper).vm.$emit("setView", "all");
    await flush();

    // The header keeps the publisher's title — it is the link to their page —
    // while the pair the batch wrote appears at the head of the article.
    expect(wrapper.get(".pane-title-link").text()).toBe("Entry 5");
    expect(wrapper.get(".content-translation-title").text()).toBe("条目五");
    expect(wrapper.get(".content-translation-excerpt").text().trim()).toBe("摘要五");
    expect(listCalls()).toHaveLength(2); // one for the view change, none for the batch
  });

  it("drops the translation block when a batch retires a translation", async () => {
    // A stored translation over text that needs none — the provider copying a
    // Chinese entry through unchanged. The batch reports the pair cleared;
    // the row and the open article have to follow it back to the original.
    const wrapper = await mountWith((b) => {
      const row = b.entries.find((e) => e.id === 5)!;
      row.title_zh = "条目五";
      row.excerpt_zh = "摘要五";
      b.translationWrites = [{ id: 5, title_zh: null, excerpt_zh: null }];
    });

    expect(wrapper.findAll(".entry-title").map((node) => node.text())).toEqual([
      "Entry 5",
      "Entry 4",
      "Entry 2",
      "Entry 1",
    ]);
    expect(wrapper.findAll(".entry-excerpt").map((node) => node.text())).toEqual([
      "Body 5",
      "Body 4",
      "Body 2",
      "Body 1",
    ]);

    const open = list(wrapper).props("entries")[0];
    list(wrapper).vm.$emit("select", open);
    await flush();
    expect(wrapper.get(".pane-title-link").text()).toBe("Entry 5");
    expect(wrapper.find(".content-translation").exists()).toBe(false);
    expect(listCalls()).toHaveLength(1); // none for the batch
  });

  it("catches up after a run the schedule started stores a new entry", async () => {
    vi.useFakeTimers();
    try {
      backend = new FakeBackend({ entries: 6, feeds: 1 });
      backend.refreshSettings = { enabled: true };
      backend.feeds[0].last_fetched_at = null;
      backend.feeds[0].min_interval_minutes = 60;
      harness.backend = backend;
      syncState.value = { configured: false, pending: false, last: null };
      FakeIntersectionObserver.reset();
      vi.stubGlobal("IntersectionObserver", FakeIntersectionObserver);
      stubScrollGeometry(false);
      const wrapper = mount(App);
      await vi.advanceTimersByTimeAsync(0);
      const loadsBefore = listCalls().length;
      expect(translateCalls()).toHaveLength(1); // the first load's own cycle

      backend.translationWrites = [
        { id: 5, title_zh: "条目五", excerpt_zh: "摘要五" },
      ];
      // The scheduled run stores one new entry; the first arrival merges it
      // into the top of the list and the translation queue catches up.
      backend.defaultRefresh = { new_entries: 1 };
      backend.entries.push({
        id: 7,
        feed_id: 1,
        title: "Entry 7",
        link: null,
        content_html: "<p>Body 7</p>",
        excerpt: "Body 7",
        image_url: null,
        published_at: "2026-01-02T00:00:00+00:00",
        sort_key: "2026-01-02T00:00:00+00:00",
        is_read: false,
        is_starred: false,
      });
      await vi.advanceTimersByTimeAsync(60_000);
      await vi.advanceTimersByTimeAsync(0);

      expect(
        translateCalls(),
        "one round for the arrival's rows, then `pending: false` ends it",
      ).toHaveLength(2);
      // The only list query is the merge of the rows that arrived.
      expect(listCalls().length).toBe(loadsBefore + 1);
      expect(wrapper.findAll(".entry-title")[1].text()).toBe("条目五");
      wrapper.unmount();
    } finally {
      vi.useRealTimers();
    }
  });

  it("surfaces a configuration refusal once, not on every reload", async () => {
    const wrapper = await mountWith((b) => {
      b.translationError = "Translation request refused (HTTP 401): bad key";
    });

    // The list still loaded — a refused batch disturbs nothing.
    expect(wrapper.findAll(".entry")).toHaveLength(4); // 6 seeded, 2 read: the unread filter is what is listed
    const notice = wrapper.get(".translation-notice");
    expect(notice.text()).toContain("401");
    expect(notice.text()).toContain("bad key");

    await notice.get("button").trigger("click");
    await flush();
    expect(wrapper.find(".translation-notice").exists()).toBe(false);

    // The same message on the next cycle stays dismissed...
    list(wrapper).vm.$emit("setView", "all");
    await flush();
    expect(translateCalls()).toHaveLength(2);
    expect(wrapper.find(".translation-notice").exists()).toBe(false);

    // ...but a message the reader has not seen comes back.
    backend.translationError = "Translation request refused (HTTP 404): no route";
    list(wrapper).vm.$emit("setView", "unread");
    await flush();
    expect(wrapper.get(".translation-notice").text()).toContain("404");
  });
});
