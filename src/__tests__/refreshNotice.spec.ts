import { enableAutoUnmount, mount } from "@vue/test-utils";
import { afterEach, describe, expect, it, vi } from "vitest";
import RefreshNotice from "../components/RefreshNotice.vue";
import { NOTICE_LINGER_MS } from "../lib/notice";

enableAutoUnmount(afterEach);
afterEach(() => {
  vi.useRealTimers();
});

describe("the refresh completion notice", () => {
  it("says nothing arrived when the run added none", () => {
    const wrapper = mount(RefreshNotice, { props: { notice: { added: 0 } } });

    expect(wrapper.text()).toBe("No new entries");
    expect(wrapper.get(".refresh-notice").attributes("role")).toBe("status");
    expect(wrapper.get(".refresh-notice").attributes("aria-live")).toBe("polite");
  });

  it("states a single added entry in the singular", () => {
    const wrapper = mount(RefreshNotice, { props: { notice: { added: 1 } } });

    expect(wrapper.text()).toBe("1 new entry");
  });

  it("states several added entries in the plural", () => {
    const wrapper = mount(RefreshNotice, { props: { notice: { added: 12 } } });

    expect(wrapper.text()).toBe("12 new entries");
  });

  it("withdraws on its own after the linger window", async () => {
    vi.useFakeTimers();
    const wrapper = mount(RefreshNotice, { props: { notice: { added: 3 } } });

    await vi.advanceTimersByTimeAsync(NOTICE_LINGER_MS - 1);
    expect(wrapper.emitted("dismiss")).toBeUndefined();
    await vi.advanceTimersByTimeAsync(1);
    expect(wrapper.emitted("dismiss")).toHaveLength(1);
  });

  it("gives a replacement notice the full window of its own", async () => {
    vi.useFakeTimers();
    const wrapper = mount(RefreshNotice, { props: { notice: { added: 3 } } });

    // Most of the first window passes, then a second completion replaces it.
    await vi.advanceTimersByTimeAsync(NOTICE_LINGER_MS - 1000);
    await wrapper.setProps({ notice: { added: 0 } });
    expect(wrapper.text()).toBe("No new entries");

    // The replacement is not dismissed by what remained of the first window.
    await vi.advanceTimersByTimeAsync(1500);
    expect(wrapper.emitted("dismiss")).toBeUndefined();
    await vi.advanceTimersByTimeAsync(NOTICE_LINGER_MS);
    expect(wrapper.emitted("dismiss")).toHaveLength(1);
  });
});
