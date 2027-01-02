import { enableAutoUnmount, mount } from "@vue/test-utils";
import { afterEach, describe, expect, it, vi } from "vitest";
import FullTextNotice from "../components/FullTextNotice.vue";
import { NOTICE_LINGER_MS } from "../lib/notice";

enableAutoUnmount(afterEach);
afterEach(() => {
  vi.useRealTimers();
});

describe("the full-text fetch notice", () => {
  it("says the fetch is running and never withdraws on its own", async () => {
    vi.useFakeTimers();
    const wrapper = mount(FullTextNotice, {
      props: { notice: { kind: "running", message: "Fetching full text…" } },
    });

    expect(wrapper.text()).toBe("Fetching full text…");
    expect(wrapper.get(".full-text-notice").attributes("role")).toBe("status");
    expect(wrapper.get(".full-text-notice").attributes("aria-live")).toBe("polite");
    expect(wrapper.find(".full-text-dismiss").exists()).toBe(false);

    await vi.advanceTimersByTimeAsync(NOTICE_LINGER_MS * 4);
    expect(wrapper.emitted("dismiss")).toBeUndefined();
  });

  it("withdraws a success on its own after the linger window", async () => {
    vi.useFakeTimers();
    const wrapper = mount(FullTextNotice, {
      props: { notice: { kind: "success", message: "Full text fetched" } },
    });

    expect(wrapper.text()).toBe("Full text fetched");
    expect(wrapper.find(".full-text-dismiss").exists()).toBe(false);

    await vi.advanceTimersByTimeAsync(NOTICE_LINGER_MS - 1);
    expect(wrapper.emitted("dismiss")).toBeUndefined();
    await vi.advanceTimersByTimeAsync(1);
    expect(wrapper.emitted("dismiss")).toHaveLength(1);
  });

  it("gives a replacement success the full window of its own", async () => {
    vi.useFakeTimers();
    const wrapper = mount(FullTextNotice, {
      props: { notice: { kind: "success", message: "Full text fetched" } },
    });

    await vi.advanceTimersByTimeAsync(NOTICE_LINGER_MS - 1000);
    await wrapper.setProps({
      notice: { kind: "success", message: "Full text fetched" },
    });

    await vi.advanceTimersByTimeAsync(1500);
    expect(wrapper.emitted("dismiss")).toBeUndefined();
    await vi.advanceTimersByTimeAsync(NOTICE_LINGER_MS);
    expect(wrapper.emitted("dismiss")).toHaveLength(1);
  });

  it("arms the window only when a running fetch becomes a success", async () => {
    vi.useFakeTimers();
    const wrapper = mount(FullTextNotice, {
      props: { notice: { kind: "running", message: "Fetching full text…" } },
    });

    await vi.advanceTimersByTimeAsync(NOTICE_LINGER_MS * 2);
    expect(wrapper.emitted("dismiss")).toBeUndefined();

    await wrapper.setProps({
      notice: { kind: "success", message: "Full text fetched" },
    });
    expect(wrapper.text()).toBe("Full text fetched");
    await vi.advanceTimersByTimeAsync(NOTICE_LINGER_MS - 1);
    expect(wrapper.emitted("dismiss")).toBeUndefined();
    await vi.advanceTimersByTimeAsync(1);
    expect(wrapper.emitted("dismiss")).toHaveLength(1);
  });

  it("keeps a failure until the reader dismisses it", async () => {
    vi.useFakeTimers();
    const wrapper = mount(FullTextNotice, {
      props: {
        notice: { kind: "failure", message: "HTTP 404 Not Found" },
      },
    });

    expect(wrapper.text()).toContain("HTTP 404 Not Found");
    const dismiss = wrapper.get(".full-text-dismiss");
    expect(dismiss.attributes("aria-label")).toBe("Dismiss");
    await vi.advanceTimersByTimeAsync(NOTICE_LINGER_MS * 4);
    expect(wrapper.emitted("dismiss")).toBeUndefined();

    await dismiss.trigger("click");
    expect(wrapper.emitted("dismiss")).toHaveLength(1);
  });
});
