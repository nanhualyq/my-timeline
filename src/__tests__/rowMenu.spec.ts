import { afterEach, describe, expect, it, vi } from "vitest";
import { nextTick } from "vue";
import { mount } from "@vue/test-utils";
import RowMenu from "../components/RowMenu.vue";
import type { MenuItem } from "../lib/menu";

const items: MenuItem[] = [
  { key: "star", label: "Star entry" },
  { key: "remove", label: "Delete feed", danger: true },
  { key: "later", label: "Do it later", disabled: true },
];

function rect(
  x: number,
  y: number,
  width: number,
  height: number,
): DOMRect {
  return {
    x,
    y,
    width,
    height,
    top: y,
    left: x,
    right: x + width,
    bottom: y + height,
    toJSON: () => ({}),
  } as DOMRect;
}

/**
 * jsdom performs no layout, so both boxes have to be invented. The panel's size
 * is what the placement is computed from, which is exactly why it is measured
 * rather than assumed.
 */
function stubBoxes(trigger: DOMRect, panel = rect(0, 0, 120, 80)) {
  return vi
    .spyOn(HTMLElement.prototype, "getBoundingClientRect")
    .mockImplementation(function (this: HTMLElement) {
      if (this.classList.contains("row-menu-panel")) return panel;
      if (this.classList.contains("row-menu-trigger")) return trigger;
      return rect(0, 0, 0, 0);
    });
}

function host() {
  return mount(
    {
      components: { RowMenu },
      data: () => ({ items }),
      template: `
        <div>
          <RowMenu ref="menu" :items="items" trigger-title="Feed actions" />
        </div>`,
    },
    { attachTo: document.body },
  );
}

/** The panel lives in the document body: nothing in the component's own tree
 *  contains it, which is the point. */
function panel(): HTMLElement | null {
  return document.body.querySelector<HTMLElement>(".row-menu-panel");
}

async function openMenu(wrapper: ReturnType<typeof host>) {
  await wrapper.get(".row-menu-trigger").trigger("click");
  await nextTick();
}

afterEach(() => {
  vi.restoreAllMocks();
});

describe("the anchored menu panel", () => {
  it("is drawn outside the row that owns it", async () => {
    stubBoxes(rect(600, 100, 60, 20));
    const wrapper = host();
    await openMenu(wrapper);

    const el = panel();
    expect(el).not.toBeNull();
    // Not a descendant of the component: a row with overflow hidden cannot
    // clip it, and neither can the list's scroll port.
    expect(wrapper.element.contains(el)).toBe(false);
    expect(el?.parentElement).toBe(document.body);
    wrapper.unmount();
  });

  it("sits under its trigger, aligned to the trigger's trailing edge", async () => {
    stubBoxes(rect(600, 100, 60, 20));
    const wrapper = host();
    await openMenu(wrapper);

    // right 660 - panel width 120 = 540; bottom 120 + 4 gap = 124.
    expect(panel()?.style.left).toBe("540px");
    expect(panel()?.style.top).toBe("124px");
    expect(panel()?.style.visibility).toBe("");
    wrapper.unmount();
  });

  it("flips above a trigger that has no room below it", async () => {
    // 20 px of panel would start at 754 in a 768 px window and end past it.
    stubBoxes(rect(600, 730, 60, 20));
    const wrapper = host();
    await openMenu(wrapper);

    // 730 - 80 - 4: above the trigger instead of below it.
    expect(panel()?.style.top).toBe("646px");
    wrapper.unmount();
  });

  it("keeps the panel inside the window on both axes", async () => {
    stubBoxes(rect(960, 100, 60, 20), rect(0, 0, 200, 300));
    const wrapper = host();
    await openMenu(wrapper);

    // 960 + 60 - 200 = 820, which would leave 4 px of window to the right.
    expect(panel()?.style.left).toBe(`${1024 - 200 - 8}px`);
    wrapper.unmount();
  });

  it("opens at a point for a context menu", async () => {
    stubBoxes(rect(600, 100, 60, 20));
    const wrapper = host();
    (wrapper.vm as unknown as { $refs: { menu: { openAt: (x: number, y: number) => void } } })
      .$refs.menu.openAt(300, 200);
    await nextTick();

    expect(panel()?.style.left).toBe("300px");
    expect(panel()?.style.top).toBe("200px");
    wrapper.unmount();
  });

  it("closes when a scroll port scrolls", async () => {
    stubBoxes(rect(600, 100, 60, 20));
    const wrapper = host();
    await openMenu(wrapper);
    expect(panel()).not.toBeNull();

    // Scroll does not bubble, so the listener has to be capturing.
    document.dispatchEvent(new Event("scroll"));
    await nextTick();
    expect(panel()).toBeNull();
    wrapper.unmount();
  });

  it("closes when the window is resized", async () => {
    stubBoxes(rect(600, 100, 60, 20));
    const wrapper = host();
    await openMenu(wrapper);

    window.dispatchEvent(new Event("resize"));
    await nextTick();
    expect(panel()).toBeNull();
    wrapper.unmount();
  });

  it("closes on a click elsewhere", async () => {
    stubBoxes(rect(600, 100, 60, 20));
    const wrapper = host();
    await openMenu(wrapper);

    document.body.dispatchEvent(new MouseEvent("click", { bubbles: true }));
    await nextTick();
    expect(panel()).toBeNull();
    wrapper.unmount();
  });

  it("acts on the chosen item and closes", async () => {
    stubBoxes(rect(600, 100, 60, 20));
    const wrapper = host();
    await openMenu(wrapper);

    const first = panel()?.querySelector<HTMLElement>(".row-menu-item");
    first?.click();
    await nextTick();

    expect(wrapper.findComponent(RowMenu).emitted("select")).toEqual([["star"]]);
    // A click on an item is outside the trigger, and must not close the panel
    // before the item has acted.
    expect(panel()).toBeNull();
    wrapper.unmount();
  });

  it("shows an unavailable item without offering it", async () => {
    stubBoxes(rect(600, 100, 60, 20));
    const wrapper = host();
    await openMenu(wrapper);

    const disabled = document.body.querySelector<HTMLButtonElement>(
      ".row-menu-item[disabled]",
    );
    expect(disabled?.textContent?.trim()).toBe("Do it later");
    wrapper.unmount();
  });
});
