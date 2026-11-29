import { beforeEach, describe, expect, it, vi } from "vitest";
import { nextTick } from "vue";
import type { SyncStatus } from "../api";

/** The IPC bridge the mocked `@tauri-apps/api/core` dispatches into. */
const harness = vi.hoisted(() => ({
  invoke: (_cmd: string, _args?: Record<string, unknown>): Promise<unknown> =>
    Promise.resolve(null),
}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args?: Record<string, unknown>) => harness.invoke(cmd, args),
}));

import {
  appliedChanges,
  noteEdited,
  refreshSyncState,
  runSync,
  syncState,
} from "../lib/sync-state";

const CONFIGURED = { configured: true, pending: false, last: null };

function status(
  outcome: SyncStatus["outcome"],
  detail = "detail",
  applied = false,
): SyncStatus {
  return { ran_at: new Date(0).toISOString(), outcome, detail, applied };
}

beforeEach(async () => {
  harness.invoke = vi.fn(async () => ({ ...CONFIGURED }));
  syncState.value = { configured: false, pending: false, last: null };
  await refreshSyncState();
  harness.invoke = vi.fn(async () => ({ ...CONFIGURED }));
});

describe("what a status means for the view", () => {
  it("a sync that changed the library needs a refresh", () => {
    expect(appliedChanges(status("synced", "detail", true))).toBe(true);
    expect(appliedChanges(status("created", "detail", true))).toBe(true);
  });

  it("a download-only sync changed the library even though the document did not", () => {
    expect(appliedChanges(status("nothing_changed", "1 feed(s) added", true))).toBe(true);
  });

  it("a status from a build without the field falls back to the outcome", () => {
    expect(appliedChanges(status("synced"))).toBe(true);
    expect(appliedChanges(status("created"))).toBe(true);
  });

  it("a sync with nothing to do, a failure, and no sync at all do not", () => {
    expect(appliedChanges(status("nothing_changed"))).toBe(false);
    expect(appliedChanges(status("failed"))).toBe(false);
    expect(appliedChanges(status("failed", "lost the race", true))).toBe(true);
    expect(appliedChanges(null)).toBe(false);
  });
});

describe("the stored state", () => {
  it("is read from the backend on demand", async () => {
    harness.invoke = vi.fn(async () => ({
      configured: true,
      pending: true,
      last: status("failed", "unreachable"),
    }));

    await refreshSyncState();

    expect(harness.invoke).toHaveBeenCalledWith("sync_state", undefined);
    expect(syncState.value.configured).toBe(true);
    expect(syncState.value.pending).toBe(true);
    expect(syncState.value.last?.outcome).toBe("failed");
  });

  it("keeps the facts it had when the query fails", async () => {
    syncState.value = { configured: true, pending: true, last: status("failed") };
    harness.invoke = vi.fn(async () => {
      throw new Error("database is locked");
    });

    await refreshSyncState();

    expect(syncState.value.configured, "a failed query cannot clear anything").toBe(true);
    expect(syncState.value.pending).toBe(true);
  });

  it("ignores an answer that is not a state", async () => {
    harness.invoke = vi.fn(async () => null);

    await refreshSyncState();

    expect(syncState.value).toEqual({ ...CONFIGURED });
  });
});

describe("noting an edit", () => {
  it("raises the pending statement for a configured connection", () => {
    noteEdited();
    expect(syncState.value.pending).toBe(true);
  });

  it("nothing is owed when no connection is configured", () => {
    syncState.value = { configured: false, pending: false, last: null };
    noteEdited();
    expect(syncState.value.pending).toBe(false);
  });
});

describe("running a sync", () => {
  it("asks the backend and re-reads the state it left", async () => {
    const calls: string[] = [];
    harness.invoke = vi.fn(async (cmd: string) => {
      calls.push(cmd);
      if (cmd === "sync_now") return status("synced", "uploaded local changes");
      return { configured: true, pending: false, last: status("synced") };
    });

    const result = await runSync();

    expect(calls).toEqual(["sync_now", "sync_state"]);
    expect(result.outcome).toBe("synced");
    expect(syncState.value.pending, "the backend's answer clears it").toBe(false);
  });

  it("rejects rather than starting a second cycle", async () => {
    let release: (value: unknown) => void = () => {};
    harness.invoke = vi.fn((cmd: string) =>
      cmd === "sync_now"
        ? new Promise((resolve) => { release = resolve; })
        : Promise.resolve({ ...CONFIGURED }),
    );

    const running = runSync();
    await nextTick();
    await expect(runSync()).rejects.toThrow("already running");

    release(status("nothing_changed"));
    await expect(running).resolves.toMatchObject({ outcome: "nothing_changed" });
  });

  it("lets a failure through as a status, because a cycle was attempted", async () => {
    const failed = status("failed", "the server could not be reached");
    harness.invoke = vi.fn(async (cmd: string) =>
      cmd === "sync_now" ? failed : { ...CONFIGURED, last: failed },
    );

    const result = await runSync();

    expect(result.outcome).toBe("failed");
    expect(syncState.value.last?.detail).toBe("the server could not be reached");
  });
});
