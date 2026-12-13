<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import type { ArticleMediaItem } from "./ReadingPane.vue";
import { blockKeyboard } from "../lib/keyboard-blocks";
import { COMMIT_NAVIGATION, DRAG_SLOP, useHorizontalDrag } from "../lib/gestures";

const props = defineProps<{
  /** The open entry's media, in document order. */
  items: ArticleMediaItem[];
  /** The item the reader tapped, so the gallery opens where they pointed. */
  initialIndex: number;
  /** True where the primary pointer is a finger: the item switch is a drag. */
  touch?: boolean;
}>();

const emit = defineEmits<{
  /** The gallery is dismissed; the reading screen underneath is unchanged. */
  close: [];
}>();

/** Clamped at the door: the pane opens the gallery on an image it rendered, so
 *  the index is in range — but a stale one must not draw an empty screen. */
const index = ref(
  Math.min(Math.max(props.initialIndex, 0), Math.max(props.items.length - 1, 0)),
);
const current = computed(() => props.items[index.value]);

/** What the count says to a screen reader: the bare "3 / 12" is digits. */
const countLabel = computed(
  () => `Item ${index.value + 1} of ${props.items.length}`,
);

function step(delta: number) {
  const next = index.value + delta;
  if (next < 0 || next >= props.items.length) return;
  index.value = next;
}

/**
 * The item switch: leftward is the next item, rightward the previous — the
 * reading pane's own vocabulary for turning pages — and an end with no item
 * past it commits nothing: the threshold is `null` there, so the finger meets
 * absence rather than a distance.
 */
const drag = useHorizontalDrag({
  enabled: () => props.touch === true,
  commit: () => ({
    left: index.value < props.items.length - 1 ? COMMIT_NAVIGATION : null,
    right: index.value > 0 ? COMMIT_NAVIGATION : null,
  }),
  onCommit: (_target, direction) => {
    if (direction === "left") step(1);
    else step(-1);
  },
});

/** The stage carries the finger: it translates while a drag lasts and springs
 *  back on release, which is the bounce the ends and a short drag show. */
const stageStyle = computed(() => ({
  transform: `translateX(${drag.offset.value}px)`,
  transition: drag.dragging.value ? "none" : "transform 150ms ease",
}));

const stageEl = ref<HTMLElement | null>(null);

/**
 * Stop the video that is going away. A detached media element keeps playing,
 * so the pause has to happen while it is still on screen — hence the watcher's
 * default flush, before the swap is rendered — and again on the way out.
 */
function pauseStageVideo() {
  stageEl.value?.querySelector("video")?.pause();
}
watch(index, pauseStageVideo);
onBeforeUnmount(pauseStageVideo);

/**
 * Where the press a click belongs to began, so a drag that ends on the image
 * does not close the gallery: a tap travels no further than the slop.
 */
let pressOrigin: { x: number; y: number } | null = null;

function onPointerDown(event: PointerEvent) {
  // Primary button only: a right-click is not a tap.
  if (event.button <= 0) {
    pressOrigin = { x: event.clientX, y: event.clientY };
  }
  drag.onPointerDown(event, { key: "gallery" });
}

/**
 * Tapping anything but the media closes: the image itself, or the backdrop
 * around it. The video is exempt — its taps belong to the playback controls —
 * and so is the close control, which answers for itself.
 */
function onClick(event: MouseEvent) {
  const target = event.target;
  if (!(target instanceof Element)) return;
  if (target.closest(".gallery-close")) return;
  const origin = pressOrigin;
  pressOrigin = null;
  if (
    origin &&
    Math.hypot(event.clientX - origin.x, event.clientY - origin.y) > DRAG_SLOP
  ) {
    // A press that travelled was the switch, not a tap to dismiss.
    return;
  }
  if (target.closest("video")) return;
  close();
}

function close() {
  pauseStageVideo();
  emit("close");
}

/** Hold the list's keyboard while the gallery is up — the same counter a
 *  dialog or a menu uses, so no binding can act through the overlay. The
 *  gallery's own keys are handled here, where their lifetime is the
 *  gallery's: right for the next item, left for the previous, Escape to
 *  close. The up and down arrows are not the gallery's to answer — they are
 *  left alone, without preventDefault, so they keep whatever meaning the rest
 *  of the application gives them (nothing). */
const releaseKeyboard = blockKeyboard();

function onKeydown(event: KeyboardEvent) {
  // Modifier combinations belong to the operating system and the webview.
  if (event.ctrlKey || event.altKey || event.metaKey) return;
  if (event.key === "Escape") {
    event.preventDefault();
    close();
  } else if (event.key === "ArrowRight") {
    event.preventDefault();
    step(1);
  } else if (event.key === "ArrowLeft") {
    event.preventDefault();
    step(-1);
  }
}

/** Where a dismissal leaves the keyboard: on the control that dismissed it. */
const closeBtn = ref<HTMLButtonElement | null>(null);

onMounted(() => {
  closeBtn.value?.focus();
  window.addEventListener("keydown", onKeydown);
});

onBeforeUnmount(() => {
  releaseKeyboard();
  window.removeEventListener("keydown", onKeydown);
  pressOrigin = null;
});
</script>

<template>
  <div
    class="media-gallery"
    role="dialog"
    aria-modal="true"
    aria-label="Media gallery"
    @pointerdown="onPointerDown"
    @click="onClick"
  >
    <div ref="stageEl" class="gallery-stage" :style="stageStyle">
      <img
        v-if="current?.kind === 'image'"
        class="gallery-image"
        :src="current.src"
        :alt="current.alt ?? ''"
        decoding="async"
        referrerpolicy="no-referrer"
      />
      <!-- The reading pane's media policy, verbatim: controls the reader can
           start, metadata only, nothing that begins on its own. -->
      <video
        v-else-if="current"
        class="gallery-video"
        :src="current.src"
        :poster="current.poster"
        controls
        preload="metadata"
        playsinline
      ></video>
    </div>
    <p class="gallery-count" role="status" :aria-label="countLabel">
      {{ index + 1 }} / {{ items.length }}
    </p>
    <button
      ref="closeBtn"
      type="button"
      class="gallery-close"
      :class="{ 'touch-target': props.touch }"
      aria-label="Close gallery"
      title="Close"
      @click="close"
    >
      <span aria-hidden="true">&#10005;</span>
    </button>
  </div>
</template>

<style scoped>
/* Over everything the reader can have open — the dialogs draw at 100 — because
   the gallery is the surface the reader is looking at when it is up. */
.media-gallery {
  position: fixed;
  inset: 0;
  z-index: 120;
  display: flex;
  align-items: center;
  justify-content: center;
  background: rgba(0, 0, 0, 0.94);
  /* The overlay has nothing to scroll: the browser keeps its hands off, so
     every pointer sample reaches the switch, and pinch-zoom has no claim
     either. */
  touch-action: none;
  -webkit-user-select: none;
  user-select: none;
  overflow: hidden;
}
.gallery-stage {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 100%;
  height: 100%;
  padding: 3.5rem 0.75rem;
  box-sizing: border-box;
}
/* Fitted, never cropped: a poster's own text stays in frame, and a picture
   taller than the screen is scaled down whole. */
.gallery-image,
.gallery-video {
  max-width: 100%;
  max-height: 100%;
  object-fit: contain;
}
.gallery-video {
  background: #000;
}
.gallery-count {
  position: absolute;
  top: calc(env(safe-area-inset-top, 0px) + 0.6rem);
  left: 50%;
  transform: translateX(-50%);
  margin: 0;
  padding: 0.15rem 0.6rem;
  border-radius: 999px;
  background: rgba(0, 0, 0, 0.55);
  color: #fff;
  font-size: 0.9rem;
  font-variant-numeric: tabular-nums;
  pointer-events: none;
}
.gallery-close {
  position: absolute;
  top: calc(env(safe-area-inset-top, 0px) + 0.35rem);
  right: calc(env(safe-area-inset-right, 0px) + 0.35rem);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 2.25rem;
  min-height: 2.25rem;
  border: 0;
  border-radius: 50%;
  background: rgba(0, 0, 0, 0.55);
  color: #fff;
  font-size: 1.05rem;
  line-height: 1;
  cursor: pointer;
}
.gallery-close:focus-visible {
  outline: 2px solid #2d7ff9;
  outline-offset: 2px;
}
@media (hover: hover) and (pointer: fine) {
  .gallery-close:hover {
    background: rgba(0, 0, 0, 0.8);
  }
}
.gallery-close:active {
  background: rgba(0, 0, 0, 0.8);
}
</style>
