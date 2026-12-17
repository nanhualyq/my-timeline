<script setup lang="ts">
/**
 * The translation queue's configuration failure, reported once.
 *
 * A refused batch is the one translation outcome worth reading: the entries
 * on screen are still in their originals because the provider could not be
 * reached with the configuration as saved, and the fix lives in Settings.
 * Unlike a refresh or sync outcome there is nothing to wait for — the queue
 * retries by itself once the reader changes something — so the notice sits
 * until it is dismissed, and the application does not raise the same message
 * again after that.
 *
 * It is a status region rather than an alert: the list still loads, entries
 * are still readable, and nothing has been lost — only untranslated.
 */
defineProps<{ message: string }>();

const emit = defineEmits<{ dismiss: [] }>();
</script>

<template>
  <div class="translation-notice" role="status" aria-live="polite">
    <span class="translation-text">{{ message }}</span>
    <button
      type="button"
      class="translation-dismiss"
      aria-label="Dismiss"
      @click="emit('dismiss')"
    >
      &#215;
    </button>
  </div>
</template>

<style scoped>
.translation-notice {
  /* Positioned by the notice stack, which places every short-lived report in
     one column so this cannot overlap an undo offer or a sync result. */
  display: flex;
  align-items: center;
  gap: 0.75rem;
  max-width: min(32rem, calc(100vw - 2rem));
  padding: 0.4rem 0.4rem 0.4rem 0.9rem;
  background: #7a2020;
  color: #f5f5f5;
  border-radius: 6px;
  box-shadow: 0 4px 16px rgba(0, 0, 0, 0.28);
  font-size: 0.9rem;
}
.translation-text {
  flex: 1;
}
.translation-dismiss {
  border: none;
  background: transparent;
  color: inherit;
  font-size: 1.1rem;
  line-height: 1;
  padding: 0.25rem 0.5rem;
  cursor: pointer;
  border-radius: 4px;
}
.translation-dismiss:hover {
  background: rgba(255, 255, 255, 0.15);
}
</style>
