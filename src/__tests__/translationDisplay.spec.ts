import { mount, type VueWrapper } from "@vue/test-utils";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "../App.vue";
import EntryList from "../components/EntryList.vue";
import ReadingPane from "../components/ReadingPane.vue";
import {
  FakeBackend,
  FakeIntersectionObserver,
  flush,
  stubScrollGeometry,
  type StoredEntry,
} from "./fakeBackend";
import { syncState } from "../lib/sync-state";
import type { EntryListItem } from "../api";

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

function entry(id: number, translated?: { title: string; excerpt: string }): StoredEntry {
  const stamp = `2026-01-01T00:${String(id).padStart(2, "0")}:00+00:00`;
  return {
    id,
    feed_id: 1,
    title: `Entry ${id}`,
    title_zh: translated?.title,
    link: `https://example.test/${id}`,
    content_html: `<p>Body ${id}</p>`,
    excerpt: `Body ${id}`,
    excerpt_zh: translated?.excerpt,
    image_url: null,
    published_at: stamp,
    sort_key: stamp,
    is_read: false,
    is_starred: false,
  };
}

async function mountLibrary(entries: StoredEntry[]): Promise<VueWrapper> {
  backend = new FakeBackend({ entries: 0, feeds: 1 });
  backend.entries.push(...entries);
  harness.backend = backend;
  syncState.value = { configured: false, pending: false, last: null };
  FakeIntersectionObserver.reset();
  vi.stubGlobal("IntersectionObserver", FakeIntersectionObserver);
  stubScrollGeometry(false);
  mounted = mount(App);
  const wrapper = mounted;
  await flush();
  // Every list opens on the unread filter; these assertions read all rows.
  list(wrapper).vm.$emit("setView", "all");
  await flush();
  return wrapper;
}

function list(wrapper: VueWrapper) {
  return wrapper.findComponent(EntryList);
}

function pane(wrapper: VueWrapper) {
  return wrapper.findComponent(ReadingPane);
}

/** The rendered rows, newest first, as the list shows them. */
function renderedRows(wrapper: VueWrapper) {
  return wrapper.findAll(".entry");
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

describe("translated display", () => {
  it("shows a translated row's translation and an untranslated row's original", async () => {
    const wrapper = await mountLibrary([
      entry(1, { title: "第一篇", excerpt: "第一篇摘要" }),
      entry(2),
    ]);

    const rows = renderedRows(wrapper);
    expect(rows).toHaveLength(2);
    const translated = rows.find((r) => r.text().includes("第一篇"))!;
    const original = rows.find((r) => r.text().includes("Entry 2"))!;
    expect(translated.text()).toContain("第一篇摘要");
    expect(translated.text()).not.toContain("Entry 1");
    // The untranslated neighbour keeps its own text, side by side.
    expect(original.text()).toContain("Body 2");
    expect(original.text()).not.toContain("第一");
  });

  it("keeps the publisher's title in the header and shows the translation above the article", async () => {
    const wrapper = await mountLibrary([
      entry(1, { title: "第一篇", excerpt: "第一篇摘要" }),
      entry(2),
    ]);

    const translated = rowsOf(wrapper).find((r) => r.id === 1)!;
    list(wrapper).vm.$emit("select", translated);
    await flush();

    expect(pane(wrapper).props("entry")?.id).toBe(1);
    // The header is the link to the publisher's page, so it keeps their title
    // whatever the translation says.
    expect(wrapper.get(".pane-title-link").text()).toBe("Entry 1");
    // The pair lives at the head of the article: what the model produced, and
    // beneath it what the publisher wrote. The excerpt's original appears
    // nowhere else, which is why the block carries it.
    expect(wrapper.get(".content-translation-title").text()).toBe("第一篇");
    expect(wrapper.get(".content-translation-excerpt").text().trim()).toBe(
      "第一篇摘要",
    );
    expect(wrapper.get(".content-translation-original").text()).toBe("Body 1");
  });

  it("shows the original in the reading pane for an entry with no translation", async () => {
    const wrapper = await mountLibrary([entry(1), entry(2)]);

    const plain = rowsOf(wrapper).find((r) => r.id === 1)!;
    list(wrapper).vm.$emit("select", plain);
    await flush();

    // Nothing to compare, so no block: the article opens the way it always
    // did, with the publisher's title above it.
    expect(wrapper.get(".pane-title-link").text()).toBe("Entry 1");
    expect(wrapper.find(".content-translation").exists()).toBe(false);
  });

  it("replaces both fields together when the translation arrives after listing", async () => {
    const wrapper = await mountLibrary([entry(1), entry(2)]);

    // The row was listed untranslated; the batch writes afterwards.
    const target = backend.entries.find((e) => e.id === 1)!;
    target.title_zh = "第一篇";
    target.excerpt_zh = "第一篇摘要";
    list(wrapper).vm.$emit("setView", "unread");
    await flush();
    list(wrapper).vm.$emit("setView", "all");
    await flush();

    const row = renderedRows(wrapper).find((r) => r.text().includes("第一篇"))!;
    expect(row.text()).toContain("第一篇摘要");
    // Both fields moved together: neither half of the original is left.
    expect(row.text()).not.toContain("Entry 1");
    expect(row.text()).not.toContain("Body 1");
    // The untouched entry beside it still shows its original on both fields.
    const untouched = renderedRows(wrapper).find((r) => r.text().includes("Entry 2"))!;
    expect(untouched.text()).toContain("Body 2");
    expect(untouched.text()).not.toContain("第");
  });
});

/** The list's own row objects, for emitting `select` with one of them. */
function rowsOf(wrapper: VueWrapper) {
  return list(wrapper).props("entries") as EntryListItem[];
}
