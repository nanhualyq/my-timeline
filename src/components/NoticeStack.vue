<script setup lang="ts">
/**
 * The one region the app's short-lived reports live in.
 *
 * A batch mark offers an undo while a refresh may be reporting progress; both
 * are notices, so they stack instead of covering each other. The region sits
 * above the panes and the drawer and below every dialog, which is what keeps a
 * notice from ever competing with something the reader is deciding.
 */
import { onBeforeUnmount, onMounted, onUpdated, ref } from "vue";

const stackEl = ref<HTMLElement | null>(null);
let observer: ResizeObserver | null = null;

/**
 * Publish the column's height as `--notice-stack-h`, so the reading screen's
 * floating star control can ride above it instead of under it — the same
 * mechanism the list's bar uses, pointed the other way. An empty column
 * publishes nothing at all: the property is removed and the control drops back
 * to its resting offset, which is also the fallback before anything has
 * published.
 *
 * The height is measured, not assumed: the column holds a refresh report, an
 * undo offer, or a sync report, and they differ. Measured after every render as
 * well as on resize, because the slot's content is the parent's to change and
 * the last report leaving is a size change the observer may not see in jsdom.
 */
function publish() {
  const root = document.documentElement;
  const stack = stackEl.value;
  if (stack && stack.childElementCount > 0) {
    root.style.setProperty("--notice-stack-h", `${stack.offsetHeight}px`);
  } else {
    root.style.removeProperty("--notice-stack-h");
  }
}

onMounted(() => {
  publish();
  // jsdom has no ResizeObserver; the publish above is all a test can see there
  // and the live re-measure is for the emulator.
  if (typeof ResizeObserver !== "undefined" && stackEl.value) {
    observer = new ResizeObserver(publish);
    observer.observe(stackEl.value);
  }
});
onUpdated(publish);
onBeforeUnmount(() => {
  observer?.disconnect();
  observer = null;
  document.documentElement.style.removeProperty("--notice-stack-h");
});
</script>

<template>
  <div ref="stackEl" class="notice-stack">
    <slot />
  </div>
</template>

<style scoped>
.notice-stack {
  position: fixed;
  left: 50%;
  transform: translateX(-50%);
  /* Above whatever is at the foot of the screen: the list's bar publishes its
     height as `--action-bar-h` and the notice column publishes its own as
     `--notice-stack-h`, so a report rides over the list rather than over the
     controls, and the reading screen's floating star rides over the report.
     With neither — the wide layout, or before anything has published — the
     fallback is 0, which is the offset this stack has always had. */
  bottom: calc(
    env(safe-area-inset-bottom, 0px) + var(--action-bar-h, 0px) + 0.75rem
  );
  z-index: 25;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 0.5rem;
  max-width: calc(100vw - 2rem);
  /* The region is a layout box only: it must never eat a tap that belongs to
     the list behind it. */
  pointer-events: none;
}
.notice-stack > :deep(*) {
  pointer-events: auto;
}
</style>
