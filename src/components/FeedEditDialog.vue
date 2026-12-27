<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch, computed } from "vue";
import {
  moveFeedToFolder,
  setFeedIcon,
  setFeedMaxEntries,
  setFeedPaused,
  setFeedTitle,
  setFeedInterval,
  type Feed,
  type Folder,
} from "../api";
import {
  fromMinutes,
  INTERVAL_UNITS,
  MIN_INTERVAL_MINUTES,
  nextFetchLabel,
  toMinutes,
  type IntervalUnit,
} from "../lib/interval";
import { blockKeyboard } from "../lib/keyboard-blocks";

const props = defineProps<{
  feed: Feed;
  folders: Folder[];
}>();

const emit = defineEmits<{
  close: [];
  saved: [];
}>();

const folderId = ref("");
const title = ref("");
const iconUrl = ref("");
const intervalValue = ref("1");
const intervalUnit = ref<IntervalUnit>("hour");
const paused = ref(false);
const maxEntries = ref("");
const error = ref<string | null>(null);
const saving = ref(false);

// Draft state resets whenever the dialog is pointed at a (possibly new) feed.
watch(
  () => props.feed,
  (feed) => {
    folderId.value = feed.folder_id === null ? "" : String(feed.folder_id);
    title.value = feed.title;
    iconUrl.value = feed.icon_url ?? "";
    const shown = fromMinutes(feed.min_interval_minutes);
    intervalValue.value = String(shown.value);
    intervalUnit.value = shown.unit;
    paused.value = feed.is_paused;
    maxEntries.value =
      feed.max_entries_per_fetch === null
        ? ""
        : String(feed.max_entries_per_fetch);
    error.value = null;
  },
  { immediate: true },
);

/** What the draft interval means, or the stored one when the draft is not a
 *  number yet — typing must not blank out the status line. */
const draftMinutes = computed(() => {
  const value = Number(intervalValue.value);
  if (!Number.isFinite(value) || value <= 0) return props.feed.min_interval_minutes;
  return toMinutes(value, intervalUnit.value);
});

/** When the draft interval lets this feed be fetched again. `null` when it has
 *  never been fetched: nothing holds a feed back the first time. */
const nextFetch = computed(() =>
  nextFetchLabel(props.feed.last_fetched_at, draftMinutes.value, Date.now()),
);

async function save() {
  if (saving.value) return;
  const value = Number(intervalValue.value);
  const minutes = toMinutes(value, intervalUnit.value);
  if (!Number.isInteger(value) || value < 1) {
    error.value = "The interval must be a whole number of one or more.";
    return;
  }
  if (minutes < MIN_INTERVAL_MINUTES) {
    error.value = "The shortest interval is one minute.";
    return;
  }
  // Empty means no cap. Anything else must be a whole number of one or more:
  // a cap of zero would store nothing, and a fraction names no entry count.
  const rawMax = String(maxEntries.value).trim();
  let newMax: number | null = null;
  if (rawMax !== "") {
    const cap = Number(rawMax);
    if (!Number.isInteger(cap) || cap < 1) {
      error.value =
        "Max entries must be a whole number of one or more, or empty for no limit.";
      return;
    }
    newMax = cap;
  }
  saving.value = true;
  error.value = null;
  try {
    const newFolder = folderId.value === "" ? null : Number(folderId.value);
    if (newFolder !== props.feed.folder_id) {
      await moveFeedToFolder(props.feed.id, newFolder);
    }
    // The draft starts as the current display title; only a change is sent.
    // Clearing it sends null so the display reverts to the feed's own title.
    const newTitle = title.value.trim();
    if (newTitle !== props.feed.title) {
      await setFeedTitle(props.feed.id, newTitle === "" ? null : newTitle);
    }
    if (minutes !== props.feed.min_interval_minutes) {
      await setFeedInterval(props.feed.id, minutes);
    }
    if (newMax !== props.feed.max_entries_per_fetch) {
      await setFeedMaxEntries(props.feed.id, newMax);
    }
    if (paused.value !== props.feed.is_paused) {
      await setFeedPaused(props.feed.id, paused.value);
    }
    const newIconUrl = iconUrl.value.trim();
    if (newIconUrl !== (props.feed.icon_url ?? "")) {
      await setFeedIcon(props.feed.id, newIconUrl === "" ? null : newIconUrl);
    }
    emit("saved");
  } catch (e) {
    error.value = String(e);
  } finally {
    saving.value = false;
  }
}

function onKey(event: KeyboardEvent) {
  if (event.key === "Escape") emit("close");
}

// While the dialog is open the container must not act on keystrokes meant for
// the fields inside it.
const releaseKeyboard = blockKeyboard();

onMounted(() => document.addEventListener("keydown", onKey));
onBeforeUnmount(() => {
  document.removeEventListener("keydown", onKey);
  releaseKeyboard();
});
</script>

<template>
  <Teleport to="body">
    <!-- No close on the overlay: this is a form, not a view. A text-selection
         drag that starts in a field and ends outside the dialog reports its
         click on the overlay, and closing then would throw the draft away.
         Escape and Cancel are the ways out. -->
    <div class="dialog-overlay">
      <div
        class="dialog"
        role="dialog"
        aria-modal="true"
        :aria-label="`Edit ${feed.title}`"
      >
        <h2 class="dialog-title">Edit feed</h2>

        <label class="field">
          <span class="field-label">Title</span>
          <input
            v-model="title"
            type="text"
            placeholder="Custom title (empty = feed's own)"
          />
        </label>

        <label class="field">
          <span class="field-label">Icon URL</span>
          <input
            v-model="iconUrl"
            type="text"
            placeholder="Icon image URL (empty = automatic discovery)"
          />
        </label>

        <label class="field">
          <span class="field-label">Folder</span>
          <select v-model="folderId">
            <option value="">Uncategorized</option>
            <option v-for="f in folders" :key="f.id" :value="String(f.id)">
              {{ f.name }}
            </option>
          </select>
        </label>

        <!-- The shortest gap between two fetches of this feed. A number and a
             unit, because "every 3 weeks" is how a reader thinks about a
             subscription that slow. -->
        <label class="field">
          <span class="field-label">Minimum interval</span>
          <span class="interval-row">
            <input
              v-model="intervalValue"
              class="interval-value"
              type="number"
              min="1"
              step="1"
              aria-label="Minimum interval value"
            />
            <select v-model="intervalUnit" class="interval-unit" aria-label="Minimum interval unit">
              <option v-for="unit in INTERVAL_UNITS" :key="unit.id" :value="unit.id">
                {{ unit.label }}
              </option>
            </select>
          </span>
        </label>

        <label class="field">
          <span class="field-label">Max entries per fetch</span>
          <input
            v-model="maxEntries"
            class="max-entries-input"
            type="number"
            min="1"
            step="1"
            placeholder="No limit"
            aria-label="Max entries per fetch"
          />
          <span class="field-hint">Empty keeps every entry the feed offers.</span>
        </label>

        <label class="toggle-field">
          <input v-model="paused" class="paused-switch" type="checkbox" />
          <span>Pause fetching</span>
        </label>

        <dl class="status">
          <dt>URL</dt>
          <dd :title="feed.url">{{ feed.url }}</dd>
          <dt>Last fetched</dt>
          <dd>{{ feed.last_fetched_at ?? "never" }}</dd>
          <dt>Next fetch</dt>
          <dd class="next-fetch">
            {{ paused ? "paused" : (nextFetch ?? "due when checked") }}
          </dd>
          <dt>Last error</dt>
          <dd>{{ feed.last_error ?? "—" }}</dd>
        </dl>

        <p v-if="error" class="dialog-error">{{ error }}</p>

        <div class="dialog-actions">
          <button type="button" class="secondary" @click="emit('close')">
            Cancel
          </button>
          <button type="button" :disabled="saving" @click="save">Save</button>
        </div>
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
  /* Phone-sized: the dialog must never be pushed past the viewport edges by
     its own height or by a raised on-screen keyboard. */
  padding: 1rem;
  box-sizing: border-box;
}
.dialog {
  background: #fff;
  border-radius: 6px;
  padding: 1rem;
  width: min(24rem, calc(100vw - 2rem));
  box-shadow: 0 4px 16px rgba(0, 0, 0, 0.25);
  display: flex;
  flex-direction: column;
  gap: 0.7rem;
  /* Tall content scrolls inside the dialog instead of clipping its actions. */
  max-height: 100%;
  overflow-y: auto;
  box-sizing: border-box;
}
.dialog-title {
  margin: 0;
  font-size: 1rem;
}
.field {
  display: flex;
  flex-direction: column;
  gap: 0.2rem;
}
.field-label {
  font-size: 0.75rem;
  font-weight: 600;
  color: #555;
}
.field input,
.field select {
  padding: 0.4rem 0.5rem;
  border: 1px solid #ccc;
  border-radius: 4px;
  font-size: 0.85rem;
}
.interval-row {
  display: flex;
  gap: 0.4rem;
}
.interval-value {
  width: 4.5rem;
}
.interval-unit {
  flex: 1;
  min-width: 0;
}
.field-hint {
  font-size: 0.7rem;
  color: #777;
}
.toggle-field {
  display: flex;
  align-items: center;
  gap: 0.45rem;
  font-size: 0.85rem;
  cursor: pointer;
}
.status {
  display: grid;
  grid-template-columns: auto 1fr;
  gap: 0.15rem 0.6rem;
  margin: 0;
  padding: 0.5rem;
  background: #f7f7f7;
  border-radius: 4px;
  font-size: 0.78rem;
}
.status dt {
  font-weight: 600;
  color: #555;
}
.status dd {
  margin: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.dialog-error {
  margin: 0;
  color: #c0392b;
  font-size: 0.8rem;
}
.dialog-actions {
  display: flex;
  justify-content: flex-end;
  gap: 0.5rem;
}
.dialog-actions button {
  padding: 0.4rem 0.9rem;
  border: 1px solid #ccc;
  border-radius: 4px;
  background: #2d7ff9;
  color: #fff;
  cursor: pointer;
}
.dialog-actions button.secondary {
  background: #f5f5f5;
  color: #333;
}
.dialog-actions button:disabled {
  opacity: 0.6;
  cursor: default;
}
</style>
