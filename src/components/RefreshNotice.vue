<script setup lang="ts">
import { computed, onUnmounted, watch } from "vue";
import { NOTICE_LINGER_MS } from "../lib/notice";

/**
 * What a manual refresh run ended with: how many entries it added, or that it
 * added none.
 *
 * The reader asked for the refresh, so the answer belongs in the notice area
 * where they asked, next to the undo offer and the sync report. It reports the
 * added-entry count only — failures, skips, and per-feed outcomes belong to the
 * refresh log — and it withdraws on its own after the notice area's window,
 * because there is nothing left to act on. A fresh notice object per
 * completion restarts the window instead of inheriting what was left of the
 * previous one.
 */
const props = defineProps<{ notice: { added: number } }>();

const emit = defineEmits<{ dismiss: [] }>();

const text = computed(() => {
  const added = props.notice.added;
  if (added <= 0) return "No new entries";
  return `${added} new ${added === 1 ? "entry" : "entries"}`;
});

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
  () => {
    disarm();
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
  <div class="refresh-notice" role="status" aria-live="polite">
    <span class="refresh-text">{{ text }}</span>
  </div>
</template>

<style scoped>
.refresh-notice {
  /* Positioned by the notice stack, which places every short-lived report in
     one column so the undo offer, the sync report, and this cannot overlap. */
  display: flex;
  align-items: center;
  max-width: min(32rem, calc(100vw - 2rem));
  padding: 0.4rem 0.9rem;
  background: #2f2f33;
  color: #f5f5f5;
  border-radius: 6px;
  box-shadow: 0 4px 16px rgba(0, 0, 0, 0.28);
  font-size: 0.9rem;
}
</style>
