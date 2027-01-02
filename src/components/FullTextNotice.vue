<script setup lang="ts">
import { computed, onUnmounted, watch } from "vue";
import { NOTICE_LINGER_MS } from "../lib/notice";

/**
 * The report of a manual full-text fetch: that it is running, that it
 * succeeded, or why it failed.
 *
 * A manual fetch is the reader's own request, so its answer belongs in the
 * notice area. Running waits indefinitely (the page may take seconds to
 * answer); success withdraws on its own after the notice area's standard
 * window; a failure names its reason and waits for the reader, because that
 * sentence is what tells them whether to retry or open the original page.
 * Every state change is a fresh notice object, which re-arms the window for a
 * later success instead of inheriting the previous one's remainder.
 */
const props = defineProps<{
  notice: { kind: "running" | "success" | "failure"; message: string };
}>();

const emit = defineEmits<{ dismiss: [] }>();

const failed = computed(() => props.notice.kind === "failure");

/** The live retirement timer, if one is armed. */
let timer: ReturnType<typeof setTimeout> | null = null;

function disarm() {
  if (timer !== null) {
    clearTimeout(timer);
    timer = null;
  }
}

watch(
  () => props.notice,
  (notice) => {
    disarm();
    if (notice.kind !== "success") return;
    timer = setTimeout(() => {
      timer = null;
      emit("dismiss");
    }, NOTICE_LINGER_MS);
  },
  { immediate: true },
);

// A notice can leave by replacement as well as by timeout, so its timer must
// not outlive the component that armed it.
onUnmounted(disarm);
</script>

<template>
  <div
    class="full-text-notice"
    :class="notice.kind"
    role="status"
    aria-live="polite"
  >
    <span class="full-text-message">{{ notice.message }}</span>
    <button
      v-if="failed"
      type="button"
      class="full-text-dismiss"
      aria-label="Dismiss"
      @click="emit('dismiss')"
    >
      &#215;
    </button>
  </div>
</template>

<style scoped>
.full-text-notice {
  /* Positioned by the notice stack, which places every short-lived report in
     one column so the undo offer, the refresh report, the sync report, and
     this cannot overlap. */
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
.full-text-notice.running,
.full-text-notice.success {
  /* No control on these states: the notice itself is the status, and the
     dismiss control belongs to the failure that waits for an answer. */
  padding-right: 0.9rem;
}
.full-text-notice.failure {
  background: #7a2020;
}
.full-text-message {
  flex: 1;
  overflow-wrap: anywhere;
}
.full-text-dismiss {
  border: none;
  background: transparent;
  color: inherit;
  font-size: 1.1rem;
  line-height: 1;
  padding: 0.25rem 0.5rem;
  cursor: pointer;
  border-radius: 4px;
}
.full-text-dismiss:hover {
  background: rgba(255, 255, 255, 0.15);
}
</style>
