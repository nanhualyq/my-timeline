import { describe, expect, it, vi } from "vitest";
import { defineComponent, h, nextTick } from "vue";
import { mount } from "@vue/test-utils";
import {
  COMMIT_MAX,
  COMMIT_MIN,
  COMMIT_NAVIGATION,
  COMMIT_RATIO,
  DIRECTION_LOCK,
  DRAG_SLOP,
  EDGE_GUTTER,
  PULL_MAX_OFFSET,
  actsIn,
  armed,
  beginDrag,
  beginPull,
  commitDistance,
  dragIntent,
  pullOffset,
  releaseDrag,
  releasePull,
  resolveDrag,
  resolvePull,
  useHorizontalDrag,
  useVerticalDrag,
  type CommitThresholds,
  type DragState,
  type VerticalCommitThresholds,
} from "../lib/gestures";

/** A surface 360 px wide: a phone row. */
const ROW_WIDTH = 360;
const VIEWPORT = 412;

function start(x = 200, width = ROW_WIDTH): DragState {
  return beginDrag({ x, width, viewportWidth: VIEWPORT });
}

/** The same surface, with the two directions committing at different
 *  distances, the way an entry row asks for them. */
function startSplit(commit: Partial<CommitThresholds>): DragState {
  return beginDrag({
    x: 200,
    width: ROW_WIDTH,
    viewportWidth: VIEWPORT,
    commit: () => commit,
  });
}

/** Feed a run of samples through the machine and return the final state. */
function drag(state: DragState, samples: [number, number][]): DragState {
  return samples.reduce(
    (acc, [dx, dy]) => resolveDrag(acc, { dx, dy }),
    state,
  );
}

describe("gesture thresholds", () => {
  it("scales the commit distance with the surface", () => {
    // 40% of a phone row, well inside the floor and the ceiling.
    expect(COMMIT_RATIO).toBe(0.4);
    expect(commitDistance(ROW_WIDTH)).toBe(Math.round(ROW_WIDTH * 0.4));
    // A surface too narrow to have a sensible 40% is not made easier to trigger.
    expect(commitDistance(100)).toBe(COMMIT_MIN);
    // A wide surface does not demand a longer drag than a finger can reach.
    expect(commitDistance(1200)).toBe(COMMIT_MAX);
  });

  it("starts pending, with both commit distances already fixed", () => {
    const state = start();
    expect(state.phase).toBe("pending");
    // Both directions default to the width-derived distance.
    expect(state.commitAt).toEqual({
      left: commitDistance(ROW_WIDTH),
      right: commitDistance(ROW_WIDTH),
    });
    expect(dragIntent(state)).toBeNull();
    expect(releaseDrag(state)).toBeNull();
  });

  it("takes a distance per direction, defaulting the ones not given", () => {
    const state = startSplit({ left: 40 });
    expect(state.commitAt.left).toBe(40);
    // The rightward action asked for nothing, so it keeps the surface's own.
    expect(state.commitAt.right).toBe(commitDistance(ROW_WIDTH));
  });

  it("measures the navigation distance in fingers, not in surface widths", () => {
    // A page turn is undone by the same gesture in reverse, so it commits
    // sooner, and a wider screen does not make it longer.
    expect(COMMIT_NAVIGATION).toBeLessThan(COMMIT_MIN);
  });

  it("lets a surface have no action in a direction at all", () => {
    // A row whose only drag is the leftward star: the other way is not a long
    // distance, it is an absence, and no amount of travel arms it.
    const state = startSplit({ left: 40, right: null });
    expect(state.commitAt).toEqual({ left: 40, right: null });

    const far = drag(state, [[1200, 2]]);
    expect(far.phase).toBe("dragging");
    expect(dragIntent(far)).toBe("right");
    expect(armed(far)).toBeNull();
    expect(releaseDrag(far)).toBeNull();
    expect(actsIn(far, "right")).toBe(false);
    expect(actsIn(far, "left")).toBe(true);
  });
});

describe("resolving a drag", () => {
  it("treats a press that does not move as a tap", () => {
    const state = drag(start(), [
      [0, 0],
      [3, 2],
    ]);
    expect(state.phase).toBe("pending");
    expect(releaseDrag(state)).toBeNull();
  });

  it("leaves a vertical drag to the list", () => {
    const state = drag(start(), [
      [1, 20],
      [4, 60],
    ]);
    expect(state.phase).toBe("ignored");
    // Once the axis is chosen, wandering sideways cannot reclaim it.
    const later = drag(state, [[-120, 4]]);
    expect(later.phase).toBe("ignored");
    expect(releaseDrag(later)).toBeNull();
  });

  it("leaves a mostly-vertical drag to the list", () => {
    const state = drag(start(), [
      [10, 30],
      [18, 45],
    ]);
    expect(state.phase).toBe("ignored");
  });

  it("claims a drag once it is clearly horizontal", () => {
    const state = drag(start(), [[DIRECTION_LOCK, 2]]);
    expect(state.phase).toBe("dragging");
    expect(dragIntent(state)).toBe("right");
  });

  it("waits while the finger has not chosen an axis", () => {
    // Past the slop, but no axis is dominant yet.
    const state = drag(start(), [[DRAG_SLOP, DRAG_SLOP]]);
    expect(state.phase).toBe("pending");
  });

  it("reads leftward travel as the leftward action", () => {
    const state = drag(start(), [
      [-20, 1],
      [-150, 2],
    ]);
    expect(dragIntent(state)).toBe("left");
    expect(releaseDrag(state)).toBe("left");
  });

  it("reads rightward travel as the rightward action", () => {
    const state = drag(start(), [[150, 0]]);
    expect(dragIntent(state)).toBe("right");
    expect(releaseDrag(state)).toBe("right");
  });

  it("commits nothing below the threshold", () => {
    const state = drag(start(), [[-(COMMIT_MIN + 1), 0]]);
    expect(state.phase).toBe("dragging");
    // Past the floor, but short of this surface's own commit distance.
    expect(state.commitAt.left).toBeGreaterThan(COMMIT_MIN + 1);
    expect(releaseDrag(state)).toBeNull();
  });

  it("judges each direction by its own distance", () => {
    // A row: short leftward (star), deliberate rightward (mark above read).
    const short = (dx: number) => drag(startSplit({ left: 40, right: 160 }), [[dx, 0]]);

    expect(releaseDrag(short(-60))).toBe("left");
    expect(releaseDrag(short(60))).toBeNull();
    // The same 60 px rightward only commits once it is past its own distance.
    expect(releaseDrag(short(180))).toBe("right");
  });

  it("commits the direction the finger ends in, not the one it passed through", () => {
    const state = drag(start(), [
      [-150, 2],
      [40, 2],
      [150, 2],
    ]);
    expect(dragIntent(state)).toBe("right");
    // The abandoned leftward action is not what a release commits.
    expect(releaseDrag(state)).toBe("right");
  });

  it("cancels a drag released back across its own threshold", () => {
    const state = drag(start(), [
      [-150, 2],
      [10, 2],
    ]);
    expect(releaseDrag(state)).toBeNull();
  });
});

describe("the armed state", () => {
  it("is not armed before the drag is claimed", () => {
    const pending = drag(start(), [[4, 2]]);
    expect(pending.phase).toBe("pending");
    expect(armed(pending)).toBeNull();
  });

  it("is not armed while the travel is short of the direction's distance", () => {
    const state = drag(startSplit({ left: 40, right: 160 }), [[-20, 0]]);
    expect(state.phase).toBe("dragging");
    // Claimed, and the panel would already be showing, but releasing commits
    // nothing yet — which is the difference the panel has to draw.
    expect(dragIntent(state)).toBe("left");
    expect(armed(state)).toBeNull();
    expect(releaseDrag(state)).toBeNull();
  });

  it("arms each direction at its own distance", () => {
    const short = drag(startSplit({ left: 40, right: 160 }), [[-60, 0]]);
    const long = drag(startSplit({ left: 40, right: 160 }), [[60, 0]]);
    const longer = drag(startSplit({ left: 40, right: 160 }), [[180, 0]]);

    expect(armed(short)).toBe("left");
    expect(armed(long)).toBeNull();
    expect(armed(longer)).toBe("right");
  });
});

describe("edge gutter", () => {
  it("refuses a drag that begins in the system gutter", () => {
    const state = beginDrag({ x: 4, width: ROW_WIDTH, viewportWidth: VIEWPORT });
    expect(state.phase).toBe("ignored");
    expect(drag(state, [[-200, 0]]).phase).toBe("ignored");
    expect(releaseDrag(drag(state, [[-200, 0]]))).toBeNull();
  });

  it("refuses one that begins in the far gutter too", () => {
    const state = beginDrag({
      x: VIEWPORT - 2,
      width: ROW_WIDTH,
      viewportWidth: VIEWPORT,
    });
    expect(state.phase).toBe("ignored");
  });

  it("claims one that begins just inside the gutter's edge", () => {
    const state = beginDrag({
      x: EDGE_GUTTER,
      width: ROW_WIDTH,
      viewportWidth: VIEWPORT,
    });
    expect(state.phase).toBe("pending");
  });
});

/** The smallest component that can host the composable. */
function probe(options: {
  enabled?: () => boolean;
  commit?: (width: number) => Partial<CommitThresholds>;
  onCommit?: (target: { key: string | number }, direction: string) => void;
  onLongPress?: (target: { key: string | number }) => void;
  onStart?: (target: { key: string | number }) => void;
  onEnd?: (target: { key: string | number }) => void;
}) {
  return defineComponent({
    setup() {
      const drag = useHorizontalDrag({
        enabled: options.enabled ?? (() => true),
        commit: options.commit,
        onCommit: options.onCommit ?? (() => {}),
        onLongPress: options.onLongPress,
        onStart: options.onStart,
        onEnd: options.onEnd,
      });
      return () =>
        h(
          "div",
          {
            class: "surface",
            "data-offset": drag.offset.value,
            "data-dragging": drag.dragging.value ? "yes" : "no",
            "data-armed": drag.armed.value ?? "",
            onPointerdown: (event: PointerEvent) =>
              drag.onPointerDown(event, { key: 7 }),
          },
          "row",
        );
    },
  });
}

/** jsdom has no PointerEvent, and the composable only reads fields MouseEvent
 *  also carries, so a MouseEvent named `pointerdown` drives the same path. */
function press(target: EventTarget, type: string, x: number, y: number) {
  const event = new MouseEvent(type, {
    bubbles: true,
    cancelable: true,
    clientX: x,
    clientY: y,
  });
  target.dispatchEvent(event);
  return event;
}

describe("useHorizontalDrag", () => {
  it("commits once and reports the travel while it lasts", async () => {
    const commits: string[] = [];
    const wrapper = mount(probe({ onCommit: (_t, direction) => commits.push(direction) }));
    const surface = wrapper.get(".surface");

    press(surface.element, "pointerdown", 200, 300);
    press(window, "pointermove", 100, 302);
    await nextTick();
    expect(surface.attributes("data-offset")).toBe("-100");
    expect(surface.attributes("data-dragging")).toBe("yes");

    press(window, "pointermove", 40, 302);
    press(window, "pointerup", 40, 302);
    await nextTick();

    expect(commits).toEqual(["left"]);
    expect(surface.attributes("data-dragging")).toBe("no");
    expect(surface.attributes("data-offset")).toBe("0");
    wrapper.unmount();
  });

  it("commits nothing for a tap", async () => {
    const commits: string[] = [];
    const wrapper = mount(probe({ onCommit: (_t, direction) => commits.push(direction) }));

    press(wrapper.get(".surface").element, "pointerdown", 200, 300);
    press(window, "pointerup", 201, 301);

    expect(commits).toEqual([]);
    wrapper.unmount();
  });

  it("does not claim a drag when it is disabled", async () => {
    const commits: string[] = [];
    const wrapper = mount(
      probe({ enabled: () => false, onCommit: (_t, d) => commits.push(d) }),
    );

    press(wrapper.get(".surface").element, "pointerdown", 200, 300);
    press(window, "pointermove", 40, 300);
    press(window, "pointerup", 40, 300);

    expect(commits).toEqual([]);
    expect(wrapper.get(".surface").attributes("data-dragging")).toBe("no");
    wrapper.unmount();
  });

  it("swallows the click a committed drag would otherwise become", async () => {
    const opened = vi.fn();
    const Host = defineComponent({
      setup() {
        const drag = useHorizontalDrag({ enabled: () => true, onCommit: () => {} });
        return () =>
          h(
            "div",
            {
              class: "surface",
              onClick: opened,
              onPointerdown: (event: PointerEvent) =>
                drag.onPointerDown(event, { key: 1 }),
            },
            "row",
          );
      },
    });
    // Attached: a click only reaches window's capture listener when the
    // surface is in the document, which is what a real row always is.
    const wrapper = mount(Host, { attachTo: document.body });

    press(wrapper.get(".surface").element, "pointerdown", 200, 300);
    press(window, "pointermove", 40, 300);
    press(window, "pointerup", 40, 300);

    // What the browser synthesises right after the drag.
    wrapper.get(".surface").element.dispatchEvent(
      new MouseEvent("click", { bubbles: true, cancelable: true }),
    );

    expect(opened).not.toHaveBeenCalled();
    wrapper.unmount();
  });

  it("still lets a plain tap open the surface", async () => {
    const opened = vi.fn();
    const Host = defineComponent({
      setup() {
        const drag = useHorizontalDrag({ enabled: () => true, onCommit: () => {} });
        return () =>
          h(
            "div",
            {
              class: "surface",
              onClick: opened,
              onPointerdown: (event: PointerEvent) =>
                drag.onPointerDown(event, { key: 1 }),
            },
            "row",
          );
      },
    });
    // Attached: a click only reaches window's capture listener when the
    // surface is in the document, which is what a real row always is.
    const wrapper = mount(Host, { attachTo: document.body });

    press(wrapper.get(".surface").element, "pointerdown", 200, 300);
    press(window, "pointerup", 200, 300);
    wrapper.get(".surface").element.dispatchEvent(
      new MouseEvent("click", { bubbles: true, cancelable: true }),
    );

    expect(opened).toHaveBeenCalledTimes(1);
    wrapper.unmount();
  });

  it("reports a long press when the finger does not move", async () => {
    vi.useFakeTimers();
    const held: (string | number)[] = [];
    const wrapper = mount(probe({ onLongPress: (t) => held.push(t.key) }));

    press(wrapper.get(".surface").element, "pointerdown", 200, 300);
    vi.advanceTimersByTime(600);
    vi.useRealTimers();

    expect(held).toEqual([7]);
    wrapper.unmount();
  });

  it("does not report a long press once the finger moves", async () => {
    vi.useFakeTimers();
    const held: (string | number)[] = [];
    const wrapper = mount(probe({ onLongPress: (t) => held.push(t.key) }));

    press(wrapper.get(".surface").element, "pointerdown", 200, 300);
    press(window, "pointermove", 150, 300);
    vi.advanceTimersByTime(600);
    vi.useRealTimers();

    expect(held).toEqual([]);
    wrapper.unmount();
  });

  it("reports which direction is armed, and forgets it on a cancel", async () => {
    const wrapper = mount(probe({}));
    const surface = wrapper.get(".surface");

    press(surface.element, "pointerdown", 200, 300);
    // jsdom reports a zero-width surface, so the default distance is the floor.
    press(window, "pointermove", 190, 300);
    await nextTick();
    expect(surface.attributes("data-armed")).toBe("");

    press(window, "pointermove", 120, 300);
    await nextTick();
    expect(surface.attributes("data-armed")).toBe("left");

    // What a claimed vertical scroll sends: the end arrives as a cancel.
    press(window, "pointercancel", 120, 300);
    await nextTick();
    expect(surface.attributes("data-armed")).toBe("");
    wrapper.unmount();
  });

  it("does not move a surface that has no action in the drag's direction", async () => {
    const commits: string[] = [];
    const wrapper = mount(
      probe({
        commit: () => ({ right: null }),
        onCommit: (_t, direction) => commits.push(direction),
      }),
    );
    const surface = wrapper.get(".surface");

    press(surface.element, "pointerdown", 200, 300);
    press(window, "pointermove", 400, 300);
    await nextTick();

    // Claimed, so the drag is real — but the surface stays at rest and nothing
    // can be committed, however far the finger went.
    expect(surface.attributes("data-dragging")).toBe("yes");
    expect(surface.attributes("data-offset")).toBe("0");
    expect(surface.attributes("data-armed")).toBe("");

    press(window, "pointerup", 400, 300);
    await nextTick();
    expect(commits).toEqual([]);
    wrapper.unmount();
  });

  it("still follows the finger in the direction that does act", async () => {
    const wrapper = mount(probe({ commit: () => ({ right: null }) }));
    const surface = wrapper.get(".surface");

    press(surface.element, "pointerdown", 400, 300);
    press(window, "pointermove", 250, 300);
    await nextTick();

    expect(surface.attributes("data-offset")).toBe("-150");
    press(window, "pointerup", 250, 300);
    wrapper.unmount();
  });

  it("mounts and unmounts without Pointer Events support", async () => {
    const original = (window as { PointerEvent?: unknown }).PointerEvent;
    // A webview old enough to have no Pointer Events at all: nothing may throw.
    delete (window as { PointerEvent?: unknown }).PointerEvent;
    try {
      const wrapper = mount(probe({}));
      expect(wrapper.get(".surface").text()).toBe("row");
      wrapper.unmount();
    } finally {
      if (original !== undefined) {
        (window as { PointerEvent?: unknown }).PointerEvent = original;
      }
    }
  });

  it("cancels a drag whose release never arrived", async () => {
    const commits: string[] = [];
    const wrapper = mount(probe({ onCommit: (_t, d) => commits.push(d) }));
    const surface = wrapper.get(".surface");

    // A gesture that moved but never reported an end: the surface is stuck
    // mid-drag and the next press has to recover from it.
    press(surface.element, "pointerdown", 200, 300);
    press(window, "pointermove", 150, 300);
    await nextTick();
    expect(surface.attributes("data-dragging")).toBe("yes");

    press(surface.element, "pointerdown", 200, 300);
    await nextTick();
    expect(surface.attributes("data-dragging")).toBe("no");
    expect(surface.attributes("data-offset")).toBe("0");

    press(window, "pointermove", 40, 300);
    press(window, "pointerup", 40, 300);
    await nextTick();
    expect(commits).toEqual(["left"]);
    wrapper.unmount();
  });

  it("drops its window listeners when it goes away", async () => {
    const commits: string[] = [];
    const wrapper = mount(probe({ onCommit: (_t, d) => commits.push(d) }));
    wrapper.unmount();

    press(window, "pointermove", 100, 300);
    press(window, "pointerup", 100, 300);

    expect(commits).toEqual([]);
  });
});

describe("the pull machine", () => {
  it("only becomes a pull when the list is already at its top", () => {
    const atTop = resolvePull(beginPull({ atTop: true }), { dx: 0, dy: 40 });
    const scrolled = resolvePull(beginPull({ atTop: false }), { dx: 0, dy: 40 });

    expect(atTop.phase).toBe("pulling");
    expect(scrolled.phase).toBe("ignored");
  });

  it("stays undecided below the movement slop", () => {
    const state = resolvePull(beginPull({ atTop: true }), { dx: 0, dy: 3 });
    expect(state.phase).toBe("pending");
  });

  it("is not a pull when the movement is sideways", () => {
    const state = resolvePull(beginPull({ atTop: true }), { dx: 40, dy: 10 });
    expect(state.phase).toBe("ignored");
  });

  it("is not a pull when the finger goes up", () => {
    const state = resolvePull(beginPull({ atTop: true }), { dx: 0, dy: -40 });
    expect(state.phase).toBe("ignored");
  });

  it("resists the travel and never passes its cap", () => {
    const state = resolvePull(beginPull({ atTop: true }), { dx: 0, dy: 100 });
    expect(pullOffset(state)).toBe(100 * 0.5);
    const far = resolvePull(beginPull({ atTop: true }), { dx: 0, dy: 10_000 });
    expect(pullOffset(far)).toBe(PULL_MAX_OFFSET);
  });

  it("commits only past the threshold", () => {
    const short = resolvePull(beginPull({ atTop: true }), { dx: 0, dy: 80 });
    const long = resolvePull(beginPull({ atTop: true }), { dx: 0, dy: 200 });

    expect(releasePull(short)).toBe(false);
    expect(releasePull(long)).toBe(true);
  });
});

describe("the vertical drag machine", () => {
  function startVertical(commit: Partial<VerticalCommitThresholds>): DragState {
    return beginDrag({
      x: 200,
      width: 400,
      viewportWidth: VIEWPORT,
      axis: "vertical",
      commit: () => commit,
    });
  }

  const both = { up: COMMIT_NAVIGATION, down: COMMIT_NAVIGATION };

  it("claims a vertical drag past the commit distance", () => {
    const up = drag(startVertical(both), [[0, -80]]);
    expect(up.phase).toBe("dragging");
    expect(dragIntent(up)).toBe("up");
    expect(releaseDrag(up)).toBe("up");

    const down = drag(startVertical(both), [[0, 80]]);
    expect(releaseDrag(down)).toBe("down");
  });

  it("leaves a sideways drag to whatever else owns it", () => {
    const state = drag(startVertical(both), [
      [20, 4],
      [80, 10],
    ]);
    expect(state.phase).toBe("ignored");
    expect(releaseDrag(state)).toBeNull();
  });

  it("does not arm where no item lies that way", () => {
    const state = drag(startVertical({ up: null, down: COMMIT_NAVIGATION }), [
      [0, -300],
    ]);
    expect(state.phase).toBe("dragging");
    expect(dragIntent(state)).toBe("up");
    expect(actsIn(state, "up")).toBe(false);
    expect(actsIn(state, "down")).toBe(true);
    expect(armed(state)).toBeNull();
    expect(releaseDrag(state)).toBeNull();
  });

  it("carries only its own axis's directions", () => {
    const state = startVertical(both);
    expect(state.axis).toBe("vertical");
    expect(state.commitAt).toEqual(both);
    // The horizontal pair was never this surface's to decide, so it reads as
    // no action rather than as a distance.
    expect(actsIn(state, "left")).toBe(false);
    expect(actsIn(state, "right")).toBe(false);

    const horizontal = start();
    expect(horizontal.commitAt).toEqual({
      left: commitDistance(ROW_WIDTH),
      right: commitDistance(ROW_WIDTH),
    });
    expect(actsIn(horizontal, "up")).toBe(false);
  });
});

/** The smallest component that can host the vertical composable. */
function verticalProbe(options: {
  enabled?: () => boolean;
  commit?: () => Partial<VerticalCommitThresholds>;
  onCommit?: (target: { key: string | number }, direction: string) => void;
}) {
  return defineComponent({
    setup() {
      const drag = useVerticalDrag({
        enabled: options.enabled ?? (() => true),
        commit:
          options.commit ??
          (() => ({ up: COMMIT_NAVIGATION, down: COMMIT_NAVIGATION })),
        onCommit: options.onCommit ?? (() => {}),
      });
      return () =>
        h(
          "div",
          {
            class: "surface",
            "data-offset": drag.offset.value,
            "data-dragging": drag.dragging.value ? "yes" : "no",
            onPointerdown: (event: PointerEvent) =>
              drag.onPointerDown(event, { key: 7 }),
          },
          "item",
        );
    },
  });
}

describe("useVerticalDrag", () => {
  it("commits once and reports the travel while it lasts", async () => {
    const commits: string[] = [];
    const wrapper = mount(
      verticalProbe({ onCommit: (_t, direction) => commits.push(direction) }),
    );
    const surface = wrapper.get(".surface");

    press(surface.element, "pointerdown", 200, 600);
    press(window, "pointermove", 202, 500);
    await nextTick();
    expect(surface.attributes("data-offset")).toBe("-100");
    expect(surface.attributes("data-dragging")).toBe("yes");

    press(window, "pointermove", 202, 460);
    press(window, "pointerup", 202, 460);
    await nextTick();

    expect(commits).toEqual(["up"]);
    expect(surface.attributes("data-dragging")).toBe("no");
    expect(surface.attributes("data-offset")).toBe("0");
    wrapper.unmount();
  });

  it("leaves the item at rest where no item lies that way", async () => {
    const commits: string[] = [];
    const wrapper = mount(
      verticalProbe({
        commit: () => ({ up: null, down: COMMIT_NAVIGATION }),
        onCommit: (_t, direction) => commits.push(direction),
      }),
    );
    const surface = wrapper.get(".surface");

    press(surface.element, "pointerdown", 200, 600);
    press(window, "pointermove", 202, 400);
    await nextTick();
    // The end is an absence, not a distance: nothing moves however far the
    // finger travels into it.
    expect(surface.attributes("data-offset")).toBe("0");

    press(window, "pointerup", 202, 400);
    await nextTick();
    expect(commits).toEqual([]);
    wrapper.unmount();
  });

  it("does not claim a drag when it is disabled", async () => {
    const commits: string[] = [];
    const wrapper = mount(
      verticalProbe({ enabled: () => false, onCommit: (_t, d) => commits.push(d) }),
    );

    press(wrapper.get(".surface").element, "pointerdown", 200, 600);
    press(window, "pointermove", 202, 400);
    press(window, "pointerup", 202, 400);

    expect(commits).toEqual([]);
    expect(wrapper.get(".surface").attributes("data-dragging")).toBe("no");
    wrapper.unmount();
  });

  it("swallows the click a committed drag would otherwise become", async () => {
    const opened = vi.fn();
    const Host = defineComponent({
      setup() {
        const drag = useVerticalDrag({
          enabled: () => true,
          commit: () => ({ up: COMMIT_NAVIGATION, down: COMMIT_NAVIGATION }),
          onCommit: () => {},
        });
        return () =>
          h(
            "div",
            {
              class: "surface",
              onClick: opened,
              onPointerdown: (event: PointerEvent) =>
                drag.onPointerDown(event, { key: 1 }),
            },
            "item",
          );
      },
    });
    // Attached: a click only reaches window's capture listener when the
    // surface is in the document, which is what a real gallery always is.
    const wrapper = mount(Host, { attachTo: document.body });

    press(wrapper.get(".surface").element, "pointerdown", 200, 600);
    press(window, "pointermove", 202, 400);
    press(window, "pointerup", 202, 400);

    wrapper.get(".surface").element.dispatchEvent(
      new MouseEvent("click", { bubbles: true, cancelable: true }),
    );

    expect(opened).not.toHaveBeenCalled();
    wrapper.unmount();
  });

  it("still lets a plain tap reach the surface", async () => {
    const opened = vi.fn();
    const Host = defineComponent({
      setup() {
        const drag = useVerticalDrag({
          enabled: () => true,
          commit: () => ({ up: COMMIT_NAVIGATION, down: COMMIT_NAVIGATION }),
          onCommit: () => {},
        });
        return () =>
          h(
            "div",
            {
              class: "surface",
              onClick: opened,
              onPointerdown: (event: PointerEvent) =>
                drag.onPointerDown(event, { key: 1 }),
            },
            "item",
          );
      },
    });
    const wrapper = mount(Host, { attachTo: document.body });

    press(wrapper.get(".surface").element, "pointerdown", 200, 600);
    press(window, "pointerup", 201, 601);

    wrapper.get(".surface").element.dispatchEvent(
      new MouseEvent("click", { bubbles: true, cancelable: true }),
    );

    expect(opened).toHaveBeenCalledTimes(1);
    wrapper.unmount();
  });
});
