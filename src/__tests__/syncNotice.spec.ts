import { enableAutoUnmount, mount } from "@vue/test-utils";
import { afterEach, describe, expect, it, vi } from "vitest";
import { nextTick } from "vue";
import SyncNotice from "../components/SyncNotice.vue";
import { NOTICE_LINGER_MS } from "../lib/notice";
import type { SyncOutcome, SyncStatus } from "../api";

enableAutoUnmount(afterEach);
afterEach(() => {
  vi.useRealTimers();
});

function status(
  outcome: SyncOutcome,
  detail = "uploaded local changes",
): SyncStatus {
  return {
    ran_at: "2026-12-02T12:00:00Z",
    outcome,
    detail,
    applied: false,
  };
}

/** The mark is a glyph a reader sees, so the spec looks at the character rather
 *  than at the class alone: a badge with the wrong symbol would still pass a
 *  class assertion. */
const CHECK = "\u2713";
const CROSS = "\u2715";

describe("the sync report", () => {
  describe("its mark", () => {
    it.each([
      ["synced", "1 feed(s) added, 3 entry star(s) applied"],
      ["created", "document created on the server"],
      ["nothing_changed", "the server's document was unchanged"],
    ] as const)("shows the success mark for a %s outcome", (outcome, detail) => {
      const wrapper = mount(SyncNotice, { props: { status: status(outcome, detail) } });
      const mark = wrapper.get(".sync-mark");

      expect(mark.text()).toBe(CHECK);
      expect(mark.classes()).toContain("mark-ok");
      expect(mark.classes()).not.toContain("mark-failed");
    });

    it("shows the failure mark for a failed outcome", () => {
      const wrapper = mount(SyncNotice, {
        props: { status: status("failed", "cannot reach the server") },
      });
      const mark = wrapper.get(".sync-mark");

      expect(mark.text()).toBe(CROSS);
      expect(mark.classes()).toContain("mark-failed");
      expect(mark.classes()).not.toContain("mark-ok");
    });

    it("keeps the mark out of what a screen reader reads", () => {
      const wrapper = mount(SyncNotice, {
        props: { status: status("failed", "cannot reach the server") },
      });

      expect(wrapper.get(".sync-mark").attributes("aria-hidden")).toBe("true");
    });

    it("does not let a successful library change turn the mark into a failure", () => {
      // A download-only sync leaves the server's document alone while changing
      // everything the reader is looking at; the mark follows the outcome, not
      // the local effect.
      const wrapper = mount(SyncNotice, {
        props: { status: { ...status("nothing_changed"), applied: true } },
      });

      expect(wrapper.get(".sync-mark").text()).toBe(CHECK);
    });
  });

  describe("its sentence", () => {
    it("still names what a successful sync did", () => {
      const wrapper = mount(SyncNotice, {
        props: { status: status("synced", "2 feed(s) removed") },
      });

      expect(wrapper.get(".sync-text").text()).toBe("Sync: 2 feed(s) removed");
    });

    it("still names why a sync failed", () => {
      const wrapper = mount(SyncNotice, {
        props: { status: status("failed", "401 Unauthorized") },
      });

      expect(wrapper.get(".sync-text").text()).toBe(
        "Sync failed: 401 Unauthorized",
      );
    });
  });

  describe("its lifetime", () => {
    it("retires a successful report once the window passes", async () => {
      vi.useFakeTimers();
      const wrapper = mount(SyncNotice, { props: { status: status("synced") } });

      expect(wrapper.emitted("dismiss")).toBeFalsy();

      vi.advanceTimersByTime(NOTICE_LINGER_MS - 1);
      expect(wrapper.emitted("dismiss")).toBeFalsy();

      vi.advanceTimersByTime(1);
      await nextTick();
      expect(wrapper.emitted("dismiss")).toHaveLength(1);
    });

    it("leaves a failed report on screen until it is dismissed", async () => {
      vi.useFakeTimers();
      const wrapper = mount(SyncNotice, {
        props: { status: status("failed", "cannot reach the server") },
      });

      vi.advanceTimersByTime(NOTICE_LINGER_MS * 15);
      await nextTick();

      expect(wrapper.emitted("dismiss")).toBeFalsy();
      expect(wrapper.get(".sync-text").text()).toContain("cannot reach the server");
    });

    it("dismisses a failed report when its control is activated", async () => {
      const wrapper = mount(SyncNotice, {
        props: { status: status("failed", "cannot reach the server") },
      });

      await wrapper.get(".sync-dismiss").trigger("click");

      expect(wrapper.emitted("dismiss")).toHaveLength(1);
    });

    it("gives a replacing report a full window of its own", async () => {
      vi.useFakeTimers();
      const wrapper = mount(SyncNotice, { props: { status: status("synced") } });

      // Three seconds into the first report's window, a second sync finishes.
      vi.advanceTimersByTime(3000);
      await wrapper.setProps({ status: status("synced", "nothing to upload") });
      // The first report's remaining second must not retire the second one.
      vi.advanceTimersByTime(1000);
      await nextTick();
      expect(wrapper.emitted("dismiss")).toBeFalsy();

      vi.advanceTimersByTime(NOTICE_LINGER_MS - 1000);
      await nextTick();
      expect(wrapper.emitted("dismiss")).toHaveLength(1);
    });

    it("does not let a success's timer remove a failure that replaces it", async () => {
      vi.useFakeTimers();
      const wrapper = mount(SyncNotice, { props: { status: status("synced") } });

      vi.advanceTimersByTime(1000);
      await wrapper.setProps({
        status: status("failed", "cannot reach the server"),
      });

      vi.advanceTimersByTime(NOTICE_LINGER_MS * 2);
      await nextTick();

      expect(wrapper.emitted("dismiss")).toBeFalsy();
    });

    it("abandons its timer when it is removed before the window passes", async () => {
      vi.useFakeTimers();
      const wrapper = mount(SyncNotice, { props: { status: status("synced") } });

      wrapper.unmount();

      // No timer may fire into a component that is gone, and none may be left
      // armed: vitest fails the run on a pending timer it can see.
      expect(vi.getTimerCount()).toBe(0);
    });
  });
});
