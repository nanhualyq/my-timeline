<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from "vue";
import {
  listRefreshLog,
  REFRESH_LOG_PAGE_SIZE,
  type RefreshLogEntry,
} from "../api";
import { blockKeyboard } from "../lib/keyboard-blocks";
import { formatRelativeTime, fullTimestamp } from "../lib/time";

/**
 * The refresh log: every fetch attempt this device recorded, newest first —
 * what each attempt added on success, why it failed on failure. Read-only and
 * fresh on every open (App.vue mounts it with `v-if`), so the failures-only
 * switch always starts off.
 */
const emit = defineEmits<{ close: [] }>();

const entries = ref<RefreshLogEntry[]>([]);
const failuresOnly = ref(false);
const hasMore = ref(false);
const loading = ref(false);
const error = ref<string | null>(null);
/** The clock the relative times are measured against, refreshed on each load
 *  so a dialog left open does not keep saying "just now". */
const now = ref(Date.now());

/** Identifies the newest request: a toggle while a page is in flight must win
 *  over the stale answer, not be dropped. */
let token = 0;

async function load(reset: boolean) {
  const mine = ++token;
  loading.value = true;
  error.value = null;
  try {
    const beforeId = reset
      ? undefined
      : entries.value[entries.value.length - 1]?.id;
    const page = await listRefreshLog({
      failuresOnly: failuresOnly.value,
      beforeId,
      limit: REFRESH_LOG_PAGE_SIZE,
    });
    if (mine !== token) return;
    // A bridge that does not answer with a list leaves the dialog empty
    // rather than throwing on the spread below.
    const rows = Array.isArray(page) ? page : [];
    entries.value = reset ? rows : [...entries.value, ...rows];
    hasMore.value = rows.length === REFRESH_LOG_PAGE_SIZE;
    now.value = Date.now();
  } catch (e) {
    if (mine !== token) return;
    error.value = String(e);
  } finally {
    if (mine === token) loading.value = false;
  }
}

function setFailuresOnly(event: Event) {
  failuresOnly.value = (event.target as HTMLInputElement).checked;
  void load(true);
}

function onKey(event: KeyboardEvent) {
  if (event.key === "Escape") emit("close");
}

/**
 * Same rule as SettingsDialog: a selection drag released outside the dialog
 * reports its click on the overlay, so only a press that both starts and ends
 * on the overlay closes it.
 */
const pressedOverlay = ref(false);

function onOverlayPress(event: MouseEvent) {
  pressedOverlay.value = event.target === event.currentTarget;
}

function onOverlayRelease(event: MouseEvent) {
  if (pressedOverlay.value && event.target === event.currentTarget) {
    emit("close");
  }
  pressedOverlay.value = false;
}

// The dialog owns the keyboard while it is open.
const releaseKeyboard = blockKeyboard();

onMounted(() => {
  document.addEventListener("keydown", onKey);
  void load(true);
});
onBeforeUnmount(() => {
  document.removeEventListener("keydown", onKey);
  releaseKeyboard();
});
</script>

<template>
  <Teleport to="body">
    <div
      class="dialog-overlay"
      @mousedown="onOverlayPress"
      @mouseup="onOverlayRelease"
    >
      <div
        class="dialog"
        role="dialog"
        aria-modal="true"
        aria-label="Refresh log"
      >
        <div class="dialog-head">
          <h2 class="dialog-title">Refresh log</h2>
          <button
            type="button"
            class="close-btn"
            aria-label="Close refresh log"
            @click="emit('close')"
          >
            &#10005;
          </button>
        </div>

        <label class="failures-only">
          <input
            class="failures-switch"
            type="checkbox"
            :checked="failuresOnly"
            @change="setFailuresOnly"
          />
          <span>Failures only</span>
        </label>

        <p v-if="error" class="log-error">{{ error }}</p>

        <ul v-if="entries.length > 0" class="log-list">
          <li
            v-for="entry in entries"
            :key="entry.id"
            class="log-row"
            :class="{ failed: !entry.ok }"
          >
            <div class="log-head">
              <span class="log-feed">{{ entry.feed_title }}</span>
              <span class="log-time" :title="fullTimestamp(entry.attempted_at)">
                {{ formatRelativeTime(entry.attempted_at, now) }}
              </span>
            </div>
            <div class="log-outcome">
              <template v-if="entry.ok">
                <span class="log-added">+{{ entry.new_entries }} added</span>
              </template>
              <template v-else>
                <span class="log-failed">
                  failed<template v-if="entry.http_status">
                    HTTP {{ entry.http_status }}</template
                  >
                </span>
                <span v-if="entry.error" class="log-reason">
                  {{ entry.error }}
                </span>
              </template>
            </div>
          </li>
        </ul>

        <p
          v-else-if="!loading && !error"
          class="log-empty"
        >
          {{
            failuresOnly
              ? "No failed attempts recorded."
              : "Nothing recorded yet."
          }}
        </p>

        <button
          v-if="hasMore"
          type="button"
          class="more-btn"
          :disabled="loading"
          @click="load(false)"
        >
          Load more
        </button>
      </div>
    </div>
  </Teleport>
</template>

<style scoped>
.dialog-overlay {
  position: fixed;
  inset: 0;
  z-index: 100;
  background: rgba(0, 0, 0, 0.3);
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 1rem;
  box-sizing: border-box;
}
.dialog {
  background: #fff;
  border-radius: 6px;
  padding: 1rem;
  width: min(30rem, calc(100vw - 2rem));
  box-shadow: 0 4px 16px rgba(0, 0, 0, 0.25);
  display: flex;
  flex-direction: column;
  gap: 0.7rem;
  max-height: 100%;
  overflow-y: auto;
  box-sizing: border-box;
}
.dialog-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 0.5rem;
}
.dialog-title {
  margin: 0;
  font-size: 1rem;
}
.close-btn {
  padding: 0.2rem 0.5rem;
  border: 1px solid #ccc;
  border-radius: 4px;
  background: #f5f5f5;
  cursor: pointer;
  font-size: 0.85rem;
  line-height: 1.2;
}
.failures-only {
  display: flex;
  align-items: center;
  gap: 0.45rem;
  font-size: 0.85rem;
  cursor: pointer;
}
.log-error {
  margin: 0;
  font-size: 0.8rem;
  color: #c0392b;
}
.log-empty {
  margin: 0;
  font-size: 0.85rem;
  color: #666;
}
.log-list {
  list-style: none;
  margin: 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: 0.35rem;
}
.log-row {
  border: 1px solid #e4e4e4;
  border-radius: 4px;
  padding: 0.4rem 0.5rem;
  display: flex;
  flex-direction: column;
  gap: 0.15rem;
  font-size: 0.8rem;
}
.log-row.failed {
  border-color: #f0c4bd;
  background: #fdf6f5;
}
.log-head {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 0.5rem;
}
.log-feed {
  font-weight: 600;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.log-time {
  flex-shrink: 0;
  color: #777;
  font-size: 0.72rem;
}
.log-outcome {
  display: flex;
  flex-wrap: wrap;
  gap: 0.35rem;
  align-items: baseline;
}
.log-added {
  color: #2d7ff9;
}
.log-failed {
  color: #c0392b;
  font-weight: 600;
}
.log-reason {
  color: #555;
  overflow-wrap: anywhere;
}
.more-btn {
  padding: 0.4rem 0.7rem;
  border: 1px solid #ccc;
  border-radius: 4px;
  background: #f5f5f5;
  cursor: pointer;
  font-size: 0.85rem;
}
.more-btn:disabled {
  opacity: 0.6;
  cursor: default;
}
</style>
