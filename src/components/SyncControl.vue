<script setup lang="ts">
import { computed, onMounted } from "vue";
import type { SyncStatus } from "../api";
import {
  refreshSyncState,
  startSync,
  syncState,
  syncing,
} from "../lib/sync-state";

/**
 * The only automatic thing about syncing is that it never happens: this control
 * is the reader's one way to say "this device is done, give the server what I
 * did". Because it carries the whole responsibility, it also carries the state:
 * whether the last attempt failed and whether the library still holds changes
 * the server has not been given.
 *
 * It is present whether or not a connection is configured: with none it is
 * disabled and says so, because a control that appears only after you already
 * found the setting cannot be discovered by using it.
 */
defineProps<{
  /** True on the one-pane layout, where the header has room for an icon only. */
  narrow?: boolean;
}>();

const emit = defineEmits<{
  /** The sync changed the library, so the view behind the list must refresh. */
  applied: [];
  /** What to tell the reader, in the app's transient report area. */
  report: [status: SyncStatus];
}>();

const configured = computed(() => syncState.value.configured);
const pending = computed(() => syncState.value.pending);
const failed = computed(() => syncState.value.last?.outcome === "failed");
const never = computed(() => syncState.value.last === null);

/** Everything the control means, in the one sentence a screen reader gets. */
const title = computed(() => {
  // Nothing to sync to: say so and say where, rather than disappearing. A
  // control that vanishes when unconfigured reads as a feature that was never
  // built, and this one can only be discovered by using it.
  if (!configured.value) {
    return "Sync is not configured; set up the WebDAV connection in Settings";
  }
  if (syncing.value) return "Syncing…";
  if (failed.value) {
    return `Last sync failed: ${syncState.value.last?.detail}; sync now`;
  }
  if (pending.value) {
    return never.value
      ? "Never synced; the server has not seen this library yet"
      : "Changes not yet uploaded; sync now";
  }
  return "Sync now";
});

async function activate() {
  const attempt = await startSync();
  if (attempt === null) return;
  emit("report", attempt.status);
  // The server's document is not the library: a download-only sync leaves the
  // document alone while changing everything the reader is looking at.
  if (attempt.applied) emit("applied");
}

onMounted(() => {
  // The dialog and this control share one state, so either may have left the
  // facts older than the last sync this window did not observe.
  void refreshSyncState();
});
</script>

<template>
  <button
    type="button"
    class="sync-control"
    :class="{ narrow, 'touch-target': narrow }"
    :disabled="syncing || !configured"
    :aria-label="title"
    :title="title"
    @click="activate"
  >
    <!-- Two arrows, not a circular one: the refresh control in the same row
         draws a circle, and two matching glyphs a button apart read as one
         action. The state marks below are the meaning that does not move. -->
    <span aria-hidden="true">&#8645;</span>
    <!-- One mark, not two: a failure is the more urgent fact, and the pending
         statement rides in the title either way. -->
    <span v-if="failed && configured && !syncing" class="mark failed" aria-hidden="true">!</span>
    <span v-else-if="pending && configured && !syncing" class="mark" aria-hidden="true">&#8226;</span>
  </button>
</template>

<style scoped>
.sync-control {
  position: relative;
  display: inline-flex;
  align-items: center;
  border: 1px solid #ccc;
  background: #f5f5f5;
  padding: 0.3rem 0.6rem;
  border-radius: 4px;
  cursor: pointer;
  /* The neighbours' height, not a tighter one: the three header controls line
     up or the row looks assembled from two sizes. */
  line-height: normal;
}
/* Icon only, on both layouts: the entry list is a fixed 360px column on a
   desktop window, and a fourth worded control does not fit beside "Refresh
   all" and "Mark N read" — it pushed "Refresh all" onto two lines. The glyph
   plus its state mark and title carry the meaning instead. */
.sync-control.narrow {
  border: 1px solid #ccc;
  padding: 0.45rem 0.6rem;
  font-size: 1rem;
}
.sync-control:disabled {
  opacity: 0.6;
}
/* A corner badge rather than a second item in the row: an inline mark widened
   the control by 7px, which was enough to make "Refresh all" and "Mark N read"
   wrap onto two lines and grow the header from 45px to 59px. As a badge the
   width is the same whether or not anything is pending, so the header never
   reflows while the reader is reading. */
.sync-control .mark {
  position: absolute;
  top: 0;
  right: 1px;
  font-size: 0.8em;
  line-height: 1;
  color: #b25e00;
  font-weight: 700;
}
@media (hover: hover) and (pointer: fine) {
  .sync-control:hover:not(:disabled) {
    background: #eaeaea;
  }
}
</style>
