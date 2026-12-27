import { enableAutoUnmount, mount } from "@vue/test-utils";
import { afterEach, describe, expect, it } from "vitest";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import SettingsDialog from "../components/SettingsDialog.vue";
import { flush } from "./fakeBackend";

/**
 * The add-feed input offers this build's `timeline://` subscriptions as
 * candidates.
 *
 * Driven through `mockIPC` rather than a mocked `api` module: the command name
 * and the fact that it carries no arguments are the parts that can be wrong on
 * one side of the bridge only, and only the real `invoke` serialisation shows
 * them. What jsdom cannot show is the picker itself — it renders the `<option>`
 * elements the browser would list, and nothing more.
 */

enableAutoUnmount(afterEach);

const PROVIDED = [
  "timeline://bbc/zhongwen/simp",
  "timeline://bbc/zhongwen/trad",
  "timeline://douban/movie_hot",
  "timeline://gold-price/new",
  "timeline://natfrp/status",
];

interface Call {
  cmd: string;
  args: unknown;
}

/** Answer `list_source_urls` with `urls`; every other command as "nothing". */
function backend(urls: string[]): { calls: Call[] } {
  const calls: Call[] = [];
  mockIPC((cmd, args) => {
    calls.push({ cmd, args });
    if (cmd === "list_source_urls") return urls;
    return null;
  });
  return { calls };
}

function mountDialog() {
  // The dialog teleports to <body>; the stub keeps it inside the wrapper.
  return mount(SettingsDialog, {
    props: { busy: false, lastCheck: null },
    global: { stubs: { teleport: true } },
  });
}

/** The add-feed input: the only one in the dialog with a candidate list. */
function addInput(wrapper: ReturnType<typeof mountDialog>) {
  return wrapper.get<HTMLInputElement>("input[list]");
}

afterEach(() => {
  clearMocks();
});

describe("the offer the reader gets before typing", () => {
  it("lists one candidate per URL the application provides", async () => {
    const { calls } = backend(PROVIDED);
    const wrapper = mountDialog();
    await flush();

    const input = addInput(wrapper);
    const listId = input.attributes("list");
    expect(listId).toBeTruthy();
    // The attribute is a reference: an id that does not name the datalist is a
    // silently empty dropdown, which is exactly the failure that looks like
    // "suggestions are not implemented".
    const datalist = wrapper.get(`datalist#${listId}`);
    expect(datalist.findAll("option").map((o) => o.attributes("value"))).toEqual(
      PROVIDED,
    );
    expect(calls.some((c) => c.cmd === "list_source_urls")).toBe(true);
    // No arguments: the registry is compiled in, so there is nothing to ask for.
    // (`invoke` serialises an absent argument list as `{}`, not `undefined`.)
    const call = calls.find((c) => c.cmd === "list_source_urls");
    expect(call?.args).toEqual({});
  });

  it("still accepts a URL that is not among the candidates", async () => {
    backend(PROVIDED);
    const wrapper = mountDialog();
    await flush();

    const input = addInput(wrapper);
    // The candidate list is advice, not a closed set: a publisher feed URL is
    // the other half of this input's job.
    await input.setValue("https://example.com/feed.xml");
    expect(input.element.value).toBe("https://example.com/feed.xml");
    expect(input.element.checkValidity()).toBe(true);
    expect(wrapper.get("form button[type=submit]").attributes("disabled")).toBeUndefined();
  });

  it("offers nothing when the application provides no sources", async () => {
    backend([]);
    const wrapper = mountDialog();
    await flush();

    expect(wrapper.findAll("datalist option")).toHaveLength(0);
  });

  it("adds a feed as typed when the candidate call fails", async () => {
    mockIPC((cmd) => {
      if (cmd === "list_source_urls") throw new Error("no bridge");
      if (cmd === "add_feed") {
        return {
          id: 1,
          url: "https://example.com/feed.xml",
          title: "Example",
          folder_id: null,
          last_fetched_at: null,
          last_error: null,
          min_interval_minutes: 60,
          icon_url: null,
          is_paused: false,
          max_entries_per_fetch: null,
        };
      }
      return null;
    });
    const wrapper = mountDialog();
    await flush();

    // A suggestion service that is down must not read as "adding a feed is
    // broken": no candidates, no error line, and the form still works.
    expect(wrapper.findAll("datalist option")).toHaveLength(0);
    expect(wrapper.find(".dialog-error").exists()).toBe(false);

    await addInput(wrapper).setValue("https://example.com/feed.xml");
    await wrapper.get("form").trigger("submit");
    await flush();

    expect(wrapper.find(".dialog-error").exists()).toBe(false);
    expect(wrapper.get(".dialog-notice").text()).toContain("Example");
  });
});
