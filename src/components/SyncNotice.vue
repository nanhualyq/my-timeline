<script setup lang="ts">
import { computed, onUnmounted, watch } from "vue";
import type { SyncStatus } from "../api";
import { NOTICE_LINGER_MS } from "../lib/notice";

/**
 * What a sync activated from the entry list did.
 *
 * The reader asked for it from the list, so the answer belongs where they asked:
 * opening Settings to find out would take them out of what they were reading. A
 * success clears itself away after the notice area's window, because there is
 * nothing left to act on and it would otherwise sit over the list until it was
 * clicked; a failure waits to be dismissed, because the reason it names is
 * the one thing here worth reading twice.
 *
 * The outcome is also marked before it is read: a filled badge, green with a
 * check for an outcome that did not fail, red with a cross for a failure. It is
 * a badge rather than a bare glyph because the dismiss control beside it is
 * already a bare `×`, and two look-alike marks with different behaviour would be
 * a puzzle. It is hidden from assistive technology, since the sentence says the
 * same thing in words.
 */
const props = defineProps<{ status: SyncStatus }>();

const emit = defineEmits<{ dismiss: [] }>();

/** The one outcome that waits for the reader. */
const failed = computed(() => props.status.outcome === "failed");

/** The mark's glyph: a check, or a cross. Written as escapes because the two
 *  characters are not reproducible in every editor's encoding. */
const mark = computed(() => (failed.value ? "\u2715" : "\u2713"));

const text = computed(() =>
  failed.value
    ? `Sync failed: ${props.status.detail}`
    : `Sync: ${props.status.detail}`,
);

/** The live retirement timer, if one is armed. */
let timer: ReturnType<typeof setTimeout> | null = null;

function disarm() {
  if (timer !== null) {
    clearTimeout(timer);
    timer = null;
  }
}

/**
 * Arm the retirement window for a report that does not name a failure.
 *
 * The watch compares the status by reference, which is enough because every sync
 * resolves with a fresh object from the backend: a second sync replaces the
 * first and restarts the window, instead of inheriting whatever was left of it.
 * Watching rather than arming from the mount hook is what makes both reporters
 * (the list's control and the `y` key) need nothing but an assignment.
 */
watch(
  () => props.status,
  (status) => {
    disarm();
    if (status.outcome === "failed") return;
    timer = setTimeout(() => {
      timer = null;
      emit("dismiss");
    }, NOTICE_LINGER_MS);
  },
  { immediate: true },
);

// A report can leave by dismissal or by replacement, so the timer must not
// outlive the component that armed it.
onUnmounted(disarm);
</script>

<template>
  <div
    class="sync-notice"
    :class="{ failed }"
    role="status"
    aria-live="polite"
  >
    <span
      class="sync-mark"
      :class="failed ? 'mark-failed' : 'mark-ok'"
      aria-hidden="true"
      >{{ mark }}</span
    >
    <span class="sync-text">{{ text }}</span>
    <button
      type="button"
      class="sync-dismiss"
      aria-label="Dismiss"
      @click="emit('dismiss')"
    >
      &#215;
    </button>
  </div>
</template>

<style scoped>
.sync-notice {
  /* Positioned by the notice stack, which places every short-lived report in
     one column so an undo offer and a sync result cannot overlap. */
  display: flex;
  align-items: center;
  gap: 0.75rem;
  max-width: min(32rem, calc(100vw - 2rem));
  padding: 0.4rem 0.4rem 0.4rem 0.9rem;
  background: #2f2f33;
  color: #f5f5f5;
  border-radius: 6px;
  box-shadow: 0 4px 16px rgba(0, 0, 0, 0.28);
  font-size: 0.9rem;
}
.sync-notice.failed {
  background: #7a2020;
}
/* A filled circle, so it reads as a status badge rather than as a glyph next to
   the bare `×` dismiss control. Fixed size and no text, so the notice's height
   and the row's wrapping do not change with the outcome. */
.sync-mark {
  flex-shrink: 0;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 1.15rem;
  height: 1.15rem;
  border-radius: 50%;
  font-size: 0.7rem;
  line-height: 1;
  /* The glyph is white against the badge, not against the notice behind it. */
  color: #fff;
  font-weight: 700;
}
.sync-mark.mark-ok {
  background: #2e7d32;
}
.sync-mark.mark-failed {
  /* Brighter than the notice's own #7a2020, so the badge stays visible on it. */
  background: #c62828;
}
.sync-text {
  flex: 1;
}
.sync-dismiss {
  border: none;
  background: transparent;
  color: inherit;
  font-size: 1.1rem;
  line-height: 1;
  padding: 0.25rem 0.5rem;
  cursor: pointer;
  border-radius: 4px;
}
.sync-dismiss:hover {
  background: rgba(255, 255, 255, 0.15);
}
</style>
