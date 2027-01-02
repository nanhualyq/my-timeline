import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { fetchFullText, markReadMany, refreshFeed, setRead, setStarred } from "../api";
import { syncState } from "../lib/sync-state";

/**
 * Which commands count as "this installation changed the shared library".
 *
 * Driven through `mockIPC` rather than a mocked `api` module so the command
 * names and their argument shape are exercised exactly as the app sends them —
 * the wrapper that forgets `noteEdited` is the bug this protects against, and a
 * wrapper is only reachable by calling it.
 */

const calls: string[] = [];

function record(cmd: string): void {
  calls.push(cmd);
}

beforeEach(() => {
  calls.length = 0;
  mockIPC((cmd) => {
    record(cmd);
    if (cmd === "sync_state") return { configured: true, pending: false, last: null };
    return cmd === "mark_read_many" ? 1 : null;
  });
  // A configured connection whose last sync left nothing outstanding.
  syncState.value = { configured: true, pending: false, last: null };
});

afterEach(() => {
  clearMocks();
});

describe("edits that the server has not been given", () => {
  it("a star is one", async () => {
    await setStarred(1, true);
    expect(calls).toEqual(["set_starred"]);
    expect(syncState.value.pending).toBe(true);
  });

  it("a read mark is one", async () => {
    await setRead(1, true);
    expect(syncState.value.pending).toBe(true);
  });

  it("a batch of read marks is one", async () => {
    await expect(markReadMany([1, 2, 3])).resolves.toBe(1);
    expect(syncState.value.pending).toBe(true);
  });
});

describe("work that the document never carries", () => {
  it("refreshing a feed is not an edit", async () => {
    await refreshFeed(1);
    expect(calls).toEqual(["refresh_feed"]);
    expect(syncState.value.pending).toBe(false);
  });

  it("fetching an entry's full text is not an edit", async () => {
    await fetchFullText(1);
    expect(calls).toEqual(["fetch_entry_full_text"]);
    expect(syncState.value.pending).toBe(false);
  });
});

describe("an edit with no connection", () => {
  it("owes nothing, because there is nothing to sync to", async () => {
    syncState.value = { configured: false, pending: false, last: null };
    await setStarred(1, true);
    expect(syncState.value.pending).toBe(false);
  });
});
