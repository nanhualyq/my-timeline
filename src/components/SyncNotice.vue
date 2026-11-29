<script setup lang="ts">
import { computed } from "vue";
import type { SyncStatus } from "../api";

/**
 * What a sync activated from the entry list did.
 *
 * The reader asked for it from the list, so the answer belongs where they asked:
 * opening Settings to find out would take them out of what they were reading.
 * It stays until dismissed rather than timing out, because a failure's reason is
 * the one thing here worth reading twice.
 */
const props = defineProps<{ status: SyncStatus }>();

const emit = defineEmits<{ dismiss: [] }>();

const text = computed(() =>
  props.status.outcome === "failed"
    ? `Sync failed: ${props.status.detail}`
    : `Sync: ${props.status.detail}`,
);
</script>

<template>
  <div
    class="sync-notice"
    :class="{ failed: status.outcome === 'failed' }"
    role="status"
    aria-live="polite"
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
