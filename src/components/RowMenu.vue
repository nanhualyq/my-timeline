<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from "vue";
import { blockKeyboard } from "../lib/keyboard-blocks";
import type { MenuItem } from "../lib/menu";

const props = defineProps<{
  items: MenuItem[];
  /** Accessible title for the ⋮ trigger button. */
  triggerTitle: string;
  disabled?: boolean;
  /** True on a touch layout: the trigger is sized for a fingertip and the
   *  menu has no hover to rely on. */
  touch?: boolean;
}>();

const emit = defineEmits<{ select: [key: string] }>();

/** The trigger, kept in the flow of whatever row owns it. */
const root = ref<HTMLElement | null>(null);
const trigger = ref<HTMLElement | null>(null);
/**
 * The panel, rendered into `body` rather than beside the trigger.
 *
 * Not a preference: a panel positioned inside a row is clipped twice — the row
 * is a fixed-height box with `overflow: hidden` so a late cover cannot resize
 * it, and the list the row sits in is its own scroll port. Anything drawn
 * within either gets cut off at the edge of the thing it belongs to.
 */
const panel = ref<HTMLElement | null>(null);
const open = ref(false);
/** Where the panel sits, in viewport coordinates. Null until it is measured:
 *  the panel renders hidden for that one frame instead of flashing at the
 *  bottom of the document. */
const position = ref<{ top: number; left: number } | null>(null);

/** Space between the anchor and the panel, and the least margin to the window
 *  edge, so a panel never touches the frame it is drawn in. */
const GAP = 4;
const MARGIN = 8;

/**
 * Place the panel: below the trigger by default, above it when there is no room
 * below, and clamped to the window in both axes. Measured rather than assumed,
 * because the panel's height belongs to its items.
 */
function place(anchor?: { x: number; y: number }) {
  const box = panel.value?.getBoundingClientRect();
  const width = box?.width ?? 0;
  const height = box?.height ?? 0;
  const viewportWidth = window.innerWidth || 0;
  const viewportHeight = window.innerHeight || 0;

  let left: number;
  let top: number;
  if (anchor) {
    // A right-click opens the menu at the pointer, where the reader's eye is.
    left = anchor.x;
    top = anchor.y;
  } else {
    const rect = trigger.value?.getBoundingClientRect();
    if (!rect) {
      position.value = { top: MARGIN, left: MARGIN };
      return;
    }
    // Aligned to the trigger's trailing edge, like the sidebar's menus.
    left = rect.right - width;
    top = rect.bottom + GAP;
    if (top + height > viewportHeight - MARGIN) {
      top = rect.top - height - GAP;
    }
  }

  position.value = {
    left: Math.max(MARGIN, Math.min(left, viewportWidth - width - MARGIN)),
    top: Math.max(MARGIN, Math.min(top, viewportHeight - height - MARGIN)),
  };
}

function panelStyle(): Record<string, string> {
  const at = position.value;
  if (!at) {
    // Laid out but not drawn: the first frame exists only to be measured.
    return { top: "0px", left: "0px", visibility: "hidden" };
  }
  return { top: `${at.top}px`, left: `${at.left}px` };
}

/** Every open panel, so opening one closes the rest. Two dropdowns at once is
 *  a state no platform offers, and on the entry list it would mean two rows
 *  both claiming to be the menu's subject. */
const openPanels = new Set<() => void>();

function toggle() {
  if (!props.disabled) open.value = !open.value;
}

/** Open the panel at a point in the viewport, for a context menu. */
function openAt(x: number, y: number) {
  if (props.disabled) return;
  anchor.value = { x, y };
  open.value = true;
}

function closeSelf() {
  open.value = false;
}

function choose(key: string) {
  open.value = false;
  emit("select", key);
}

/** A point the panel was opened at, when it was not opened by its trigger. */
const anchor = ref<{ x: number; y: number } | null>(null);

function onDocumentClick(event: MouseEvent) {
  if (!open.value) return;
  const target = event.target as Node;
  // The panel is a sibling of the trigger in the document, not a child of it:
  // a click on an item is outside the trigger and must not close the menu
  // before the item has acted.
  if (root.value?.contains(target) || panel.value?.contains(target)) return;
  open.value = false;
}

function onDocumentKey(event: KeyboardEvent) {
  if (event.key === "Escape") open.value = false;
}

/** A panel anchored to something that moved is a menu pointing at nothing. */
function onViewportChange() {
  if (open.value) open.value = false;
}

onMounted(() => {
  document.addEventListener("click", onDocumentClick);
  document.addEventListener("keydown", onDocumentKey);
  // Capture, because a scroll happens on the nearest scroll port and does not
  // bubble to the window.
  window.addEventListener("scroll", onViewportChange, true);
  window.addEventListener("resize", onViewportChange);
});

// An open menu owns the keyboard: the container must not move the entry cursor
// behind it. The menu keeps its own Escape handling.
let releaseKeyboard: (() => void) | null = null;
watch(
  open,
  (isOpen) => {
    if (isOpen && !releaseKeyboard) {
      releaseKeyboard = blockKeyboard();
    } else if (!isOpen && releaseKeyboard) {
      releaseKeyboard();
      releaseKeyboard = null;
    }
    if (!isOpen) {
      openPanels.delete(closeSelf);
      position.value = null;
      anchor.value = null;
      return;
    }
    // Opening this one closes any other: a dropdown is a modal answer to one
    // question, and two of them would each claim to be the subject.
    for (const close of openPanels) close();
    openPanels.add(closeSelf);
    // Measured after the render, because the panel's size is what it is placed
    // by. Post, so the callback sees the panel that was just mounted.
    position.value = null;
    place(anchor.value ?? undefined);
  },
  { flush: "post" },
);

onBeforeUnmount(() => {
  document.removeEventListener("click", onDocumentClick);
  document.removeEventListener("keydown", onDocumentKey);
  window.removeEventListener("scroll", onViewportChange, true);
  window.removeEventListener("resize", onViewportChange);
  openPanels.delete(closeSelf);
  releaseKeyboard?.();
  releaseKeyboard = null;
});

defineExpose({ openAt });
</script>

<template>
  <span ref="root" class="row-menu">
    <button
      ref="trigger"
      type="button"
      class="row-menu-trigger"
      :class="{ 'touch-target': props.touch }"
      :title="triggerTitle"
      :aria-label="triggerTitle"
      :disabled="disabled"
      aria-haspopup="menu"
      :aria-expanded="open"
      @click.stop="toggle"
    >
      &#8942;
    </button>
    <Teleport to="body">
      <span
        v-if="open"
        ref="panel"
        class="row-menu-panel"
        :style="panelStyle()"
        role="menu"
      >
        <button
          v-for="item in items"
          :key="item.key"
          type="button"
          class="row-menu-item"
          :class="{ danger: item.danger }"
          role="menuitem"
          :disabled="item.disabled"
          @click.stop="choose(item.key)"
        >
          {{ item.label }}
        </button>
      </span>
    </Teleport>
  </span>
</template>

<style scoped>
.row-menu {
  position: relative;
  display: inline-flex;
  flex-shrink: 0;
}
.row-menu-trigger {
  border: none;
  background: transparent;
  cursor: pointer;
  font-size: 1rem;
  line-height: 1;
  padding: 0.15rem 0.3rem;
  border-radius: 4px;
  color: #666;
}
.row-menu-trigger:hover:not(:disabled) {
  background: #ddd;
  color: #000;
}
@media (hover: none) {
  /* No pointer to hover with: a tap must not leave the trigger hovered. */
  .row-menu-trigger:hover:not(:disabled) {
    background: transparent;
    color: #666;
  }
  .row-menu-trigger:active {
    background: #ddd;
  }
}
.row-menu-trigger:disabled {
  opacity: 0.35;
  cursor: default;
}
/* Fixed, and in the viewport's coordinates: the panel is drawn into the
   document body so no row or scroll port can clip it. Above the touch sheet's
   layer, because a dropdown is opened on top of whatever is already there. */
.row-menu-panel {
  position: fixed;
  z-index: 40;
  display: flex;
  flex-direction: column;
  min-width: 8.5rem;
  padding: 0.2rem;
  background: #fff;
  border: 1px solid #ccc;
  border-radius: 4px;
  box-shadow: 0 2px 8px rgba(0, 0, 0, 0.15);
}
.row-menu-item {
  border: none;
  background: transparent;
  text-align: left;
  padding: 0.35rem 0.5rem;
  font-size: 0.8rem;
  border-radius: 3px;
  cursor: pointer;
  white-space: nowrap;
}
.row-menu-item:hover {
  background: #eee;
}
@media (hover: none) {
  .row-menu-item:hover {
    background: transparent;
  }
  .row-menu-item:active {
    background: #e6ebf2;
  }
}
.row-menu-item.danger {
  color: #c0392b;
}
</style>
