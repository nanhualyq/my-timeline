import { mount } from "@vue/test-utils";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import SyncControl from "../components/SyncControl.vue";
import { syncState, syncing } from "../lib/sync-state";
import type { SyncStatus } from "../api";

const harness = vi.hoisted(() => ({
  invoke: (_cmd: string, _args?: Record<string, unknown>): Promise<unknown> =>
    Promise.resolve(null),
}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args?: Record<string, unknown>) => harness.invoke(cmd, args),
}));

function status(
  outcome: SyncStatus["outcome"],
  detail = "no changes on either side",
  applied = false,
): SyncStatus {
  return { ran_at: new Date(0).toISOString(), outcome, detail, applied };
}

/** Let the click handler's promise chain settle. */
async function settle() {
  await new Promise((resolve) => setTimeout(resolve, 0));
}

function render() {
  return mount(SyncControl, { props: { narrow: false } });
}

beforeEach(() => {
  syncState.value = { configured: false, pending: false, last: null };
  syncing.value = false;
  harness.invoke = vi.fn(async (cmd: string) =>
    cmd === "sync_state" ? { ...syncState.value } : status("synced"),
  );
});

afterEach(() => {
  vi.restoreAllMocks();
});

describe("what the control shows", () => {
  it("a disabled pointer to Settings when no connection is configured", async () => {
    const wrapper = render();
    const button = wrapper.get("button.sync-control");

    expect(button.attributes("disabled")).toBeDefined();
    expect(button.attributes("title")).toContain("not configured");
    expect(button.attributes("title")).toContain("Settings");
    expect(button.find(".mark").exists()).toBe(false);

    // Nothing may reach the server from an unconfigured control.
    await button.trigger("click");
    await settle();
    expect(harness.invoke).not.toHaveBeenCalledWith("sync_now", expect.anything());
    expect(wrapper.emitted("report")).toBeFalsy();
  });

  it("an idle control when the server has everything", () => {
    syncState.value = { configured: true, pending: false, last: status("synced") };
    const wrapper = render();
    const button = wrapper.get("button.sync-control");

    expect(button.attributes("title")).toBe("Sync now");
    expect(button.find(".mark").exists()).toBe(false);
  });

  it("a pending mark when the library holds unsent changes", () => {
    syncState.value = {
      configured: true,
      pending: true,
      last: status("nothing_changed"),
    };
    const button = render().get("button.sync-control");

    expect(button.attributes("title")).toContain("Changes not yet uploaded");
    expect(button.find(".mark").text()).toBe("•");
  });

  it("a distinct statement for a connection that never synced", () => {
    syncState.value = { configured: true, pending: true, last: null };
    const button = render().get("button.sync-control");

    expect(button.attributes("title")).toContain("Never synced");
    expect(button.attributes("title")).not.toContain("Changes not yet uploaded");
  });

  it("the failure and its reason when the last attempt failed", () => {
    syncState.value = {
      configured: true,
      pending: true,
      last: status("failed", "cannot reach the server"),
    };
    const button = render().get("button.sync-control");

    expect(button.attributes("title")).toBe(
      "Last sync failed: cannot reach the server; sync now",
    );
    expect(button.find(".mark.failed").text()).toBe("!");
  });

  it("a disabled state while a cycle is in flight", () => {
    syncState.value = { configured: true, pending: true, last: null };
    syncing.value = true;
    const button = render().get("button.sync-control");

    expect(button.attributes("disabled")).toBeDefined();
    expect(button.attributes("title")).toBe("Syncing…");
  });

  it("is a fingertip target on the one-pane layout", () => {
    syncState.value = { configured: true, pending: true, last: null };
    const button = mount(SyncControl, { props: { narrow: true } }).get("button");

    expect(button.find(".mark").exists()).toBe(true);
    expect(button.classes()).toContain("touch-target");
  });
});

describe("activating the control", () => {
  it("runs a cycle, reports it, and says whether the view must refresh", async () => {
    syncState.value = { configured: true, pending: true, last: null };
    harness.invoke = vi.fn(async (cmd: string) =>
      cmd === "sync_now"
        ? status("synced", "1 feed(s) added", true)
        : { configured: true, pending: false, last: status("synced") },
    );
    const wrapper = render();

    await wrapper.get("button.sync-control").trigger("click");
    await settle();

    expect(harness.invoke).toHaveBeenCalledWith("sync_now", undefined);
    expect(wrapper.emitted("report")?.[0]).toEqual([
      expect.objectContaining({ outcome: "synced", detail: "1 feed(s) added" }),
    ]);
    expect(wrapper.emitted("applied"), "the library changed").toHaveLength(1);
    expect(syncState.value.pending, "the backend said clean").toBe(false);
  });

  it("reports a failure without asking for a refresh", async () => {
    syncState.value = { configured: true, pending: false, last: status("synced") };
    harness.invoke = vi.fn(async (cmd: string) =>
      cmd === "sync_now"
        ? status("failed", "the server could not be reached")
        : { configured: true, pending: true, last: status("failed") },
    );
    const wrapper = render();

    await wrapper.get("button.sync-control").trigger("click");
    await settle();

    expect(wrapper.emitted("report")?.[0]).toEqual([
      expect.objectContaining({ outcome: "failed" }),
    ]);
    expect(wrapper.emitted("applied")).toBeFalsy();
  });

  it("says why nothing was attempted rather than swallowing it", async () => {
    syncState.value = { configured: true, pending: true, last: null };
    harness.invoke = vi.fn(async (cmd: string) => {
      if (cmd === "sync_now") throw "the WebDAV connection is not configured";
      return { ...syncState.value };
    });
    const wrapper = render();

    await wrapper.get("button.sync-control").trigger("click");
    await settle();

    expect(wrapper.emitted("report")?.[0]).toEqual([
      expect.objectContaining({
        outcome: "failed",
        detail: "the WebDAV connection is not configured",
      }),
    ]);
  });
});
