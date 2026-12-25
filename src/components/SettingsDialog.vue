<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import {
  appliedChanges,
  refreshSyncState,
  runSync as runConfiguredSync,
  syncState,
  syncing,
} from "../lib/sync-state";
import {
  addFeed,
  createFolder,
  exportSyncDocument,
  importSyncDocument,
  loadRefreshSettings,
  listSourceUrls,
  loadRefreshNotification,
  loadRetention,
  loadSyncConfig,
  loadTranslationSettings,
  loadXCookie,
  loadNatfrpToken,
  saveRefreshSettings,
  saveRefreshNotification,
  saveRetention,
  saveSyncConfig,
  saveTranslationSettings,
  saveXCookie,
  saveNatfrpToken,
  testSyncConnection,
} from "../api";
import type {
  RefreshSettings,
  RetentionSetting,
  SyncConfig,
  SyncImportSummary,
  SyncStatus,
  TranslationSettings,
} from "../api";
import { blockKeyboard } from "../lib/keyboard-blocks";
import { requestNotificationPermission } from "../lib/notify";
import {
  pickSyncDestination,
  pickSyncText,
  writeSyncText,
} from "../lib/sync-file";

const props = defineProps<{
  /** True while a background refresh runs; disables the actions below. */
  busy: boolean;
  /** When the last automatic check ran, or null if none has yet. */
  lastCheck: string | null;
}>();

const emit = defineEmits<{
  close: [];
  changed: [];
  /** The switch is stored by this dialog, but it is the application that runs
   *  the check: without this the change would only take effect at the next
   *  start. */
  schedule: [settings: RefreshSettings];
  /** The gate is stored by this dialog; the application is what notifies. */
  notification: [enabled: boolean];
}>();

/** Success/outcome messages (add feed, folder created, sync summaries). */
const notice = ref<string | null>(null);

// --- Tabs ------------------------------------------------------------------
// Five groups of sections, one visible at a time. The buttons are plain
// buttons on purpose: no tablist roles, no arrow-key navigation, and the
// panels are hidden with v-show rather than unmounted, so every section keeps
// its state and the existing tests keep finding them in the DOM (design D2).
type SettingsTab =
  | "feeds"
  | "sync"
  | "behavior"
  | "sources"
  | "translation";
const TABS: { id: SettingsTab; label: string }[] = [
  { id: "feeds", label: "Feeds" },
  { id: "sync", label: "Sync" },
  { id: "behavior", label: "Behavior" },
  { id: "sources", label: "Sources" },
  { id: "translation", label: "Translation" },
];
/** Fresh per open: App.vue mounts this dialog anew every time it opens. */
const activeTab = ref<SettingsTab>("feeds");

// --- Automatic updating ----------------------------------------------------
// Device-local, and saved the moment the switch changes: a setting the reader
// has to remember to apply is a setting that does not run.
//
// There is no interval here on purpose. How often a subscription is fetched is
// a property of that subscription, set in its own edit dialog, and synced with
// the library; the only library-wide choice left is whether the application
// looks for due feeds at all.
const schedule = ref<RefreshSettings>({ enabled: false });
const scheduleError = ref<string | null>(null);

async function persistSchedule(next: RefreshSettings) {
  const previous = schedule.value;
  schedule.value = next;
  scheduleError.value = null;
  notice.value = null;
  try {
    await saveRefreshSettings(next);
    emit("schedule", next);
    notice.value = next.enabled
      ? "Updating feeds automatically"
      : "Automatic updating is off";
  } catch (e) {
    // A refused save leaves the control showing what is actually stored.
    schedule.value = previous;
    scheduleError.value = String(e);
  }
}

function setScheduleEnabled(event: Event) {
  const enabled = (event.target as HTMLInputElement).checked;
  void persistSchedule({ ...schedule.value, enabled });
}

// --- Retention -------------------------------------------------------------
// Device-local like the schedule, and saved the moment a choice changes. The
// default shown before anything is saved is the backend's default (one year),
// so the dialog can never promise a window the cleanup would not apply.
const RETENTION_CHOICES: { value: RetentionSetting; label: string }[] = [
  { value: "days90", label: "90 days" },
  { value: "days365", label: "1 year" },
  { value: "never", label: "Never" },
];
const retention = ref<RetentionSetting>("days365");
const retentionError = ref<string | null>(null);

async function setRetention(next: RetentionSetting) {
  const previous = retention.value;
  retention.value = next;
  retentionError.value = null;
  try {
    await saveRetention(next);
  } catch (e) {
    // A refused save leaves the control showing what is actually stored.
    retention.value = previous;
    retentionError.value = String(e);
  }
}

// --- Refresh notification -------------------------------------------------
// Device-local like the retention window, and default off: the icon badge and
// the in-app panel report a finished run unless the reader opts into a system
// notification. The permission is asked here, with the dialog open and the
// reader looking, rather than at startup when the default-off setting has
// nothing to ask for.
const refreshNotification = ref(false);
const refreshNotificationError = ref<string | null>(null);

async function setRefreshNotification(event: Event) {
  const enabled = (event.target as HTMLInputElement).checked;
  const previous = refreshNotification.value;
  refreshNotification.value = enabled;
  refreshNotificationError.value = null;
  try {
    await saveRefreshNotification(enabled);
    emit("notification", enabled);
    if (enabled) await requestNotificationPermission();
  } catch (e) {
    // A refused save leaves the control showing what is actually stored.
    refreshNotification.value = previous;
    refreshNotificationError.value = String(e);
  }
}

// --- X timeline credentials -----------------------------------------------
// Device-local like the retention window, and saved from this dialog: the X
// source collects with this value and nothing else in the application can
// supply one. It is a secret the reader pastes, so the field holds it as a
// password and the section reports whether one is stored rather than echoing
// it back.
const xCookie = ref("");
const xCookieStored = ref(false);
const xCookieError = ref<string | null>(null);

async function loadXCookieValue() {
  try {
    const stored = await loadXCookie();
    xCookie.value = typeof stored === "string" ? stored : "";
    xCookieStored.value = xCookie.value !== "";
  } catch {
    // A bridge that does not answer leaves the section showing no cookie,
    // which is what the source would see too.
    xCookie.value = "";
    xCookieStored.value = false;
  }
}

async function saveXCookieValue() {
  xCookieError.value = null;
  notice.value = null;
  const cookie = xCookie.value.trim();
  try {
    await saveXCookie(cookie);
    // Read back rather than assumed: the stored value is what the source will
    // collect with, and it is trimmed on the way in.
    xCookie.value = cookie;
    xCookieStored.value = cookie !== "";
    notice.value = cookie ? "Cookie stored" : "No cookie stored";
  } catch (e) {
    xCookieError.value = String(e);
  }
}

// --- SakuraFrp -------------------------------------------------------------
// The natfrp access key (访问密钥) is a secret the reader pastes: the field
// holds it as a password and the section reports whether one is stored rather
// than echoing it back. Device-local like the X cookie, so it never enters a
// sync document.
const natfrpToken = ref("");
const natfrpTokenStored = ref(false);
const natfrpTokenError = ref<string | null>(null);

async function loadNatfrpTokenValue() {
  try {
    const stored = await loadNatfrpToken();
    natfrpToken.value = typeof stored === "string" ? stored : "";
    natfrpTokenStored.value = natfrpToken.value !== "";
  } catch {
    // A bridge that does not answer leaves the section showing no key, which
    // is what the source would see too.
    natfrpToken.value = "";
    natfrpTokenStored.value = false;
  }
}

async function saveNatfrpTokenValue() {
  natfrpTokenError.value = null;
  notice.value = null;
  const token = natfrpToken.value.trim();
  try {
    await saveNatfrpToken(token);
    // Read back rather than assumed: the stored value is what the source will
    // collect with, and it is trimmed on the way in.
    natfrpToken.value = token;
    natfrpTokenStored.value = token !== "";
    notice.value = token ? "Access key stored" : "No access key stored";
  } catch (e) {
    natfrpTokenError.value = String(e);
  }
}

// --- Translation -----------------------------------------------------------
// Device-local like the schedule: the provider triple lives in this library
// and never enters a sync document. The backend refuses an enabled
// configuration that is missing a field, with an error naming the field — it
// lands here rather than as a batch that quietly does nothing.
const translation = ref<TranslationSettings>({
  enabled: false,
  base_url: "",
  api_key: "",
  model: "",
});
const translationError = ref<string | null>(null);

async function loadTranslationValue() {
  try {
    const saved = await loadTranslationSettings();
    // A bridge that does not answer with a stored configuration leaves the
    // default — off, nothing configured — in place rather than blanking a
    // section the reader may already be editing.
    if (saved && typeof saved.enabled === "boolean") {
      translation.value = saved;
    }
  } catch {
    // Unreadable configuration reads as the default: off.
  }
}

async function saveTranslationValue() {
  translationError.value = null;
  notice.value = null;
  try {
    await saveTranslationSettings({ ...translation.value });
    notice.value = "Translation configuration saved";
  } catch (e) {
    translationError.value = String(e);
  }
}

/** Read-only: the check itself runs in the application, and the dialog reports
 *  it. No next-check time is offered, because the next check depends on which
 *  subscription comes due, not on one library-wide interval. */
const lastCheckLabel = computed(() => {
  if (props.lastCheck === null) return "No check has run yet";
  return `Last check ${new Date(props.lastCheck).toLocaleTimeString()}`;
});

// --- Add feed (moved verbatim from Sidebar.vue) ---
const newUrl = ref("");
const addError = ref<string | null>(null);
const addBusy = ref(false);

/** The `timeline://` subscriptions this build can create, offered as candidates
 *  for the input. Loaded once when the dialog opens, and left empty when the
 *  call fails: a suggestion list that could not be fetched must not read as
 *  "adding a feed is broken", and the input works without it. */
const sourceUrls = ref<string[]>([]);

async function submitAdd() {
  const url = newUrl.value.trim();
  if (!url || addBusy.value) return;
  addBusy.value = true;
  addError.value = null;
  notice.value = null;
  try {
    const feed = await addFeed(url);
    newUrl.value = "";
    notice.value = `Added "${feed.title}"`;
    emit("changed");
  } catch (e) {
    addError.value = String(e);
  } finally {
    addBusy.value = false;
  }
}

// --- Create folder (was prompt() in Sidebar.vue) ---
const folderName = ref("");
const folderError = ref<string | null>(null);
const folderBusy = ref(false);

async function submitFolder() {
  const name = folderName.value.trim();
  if (folderBusy.value) return;
  folderError.value = null;
  notice.value = null;
  if (name === "") {
    folderError.value = "Folder name cannot be empty";
    return;
  }
  folderBusy.value = true;
  try {
    const folder = await createFolder(name);
    folderName.value = "";
    notice.value = `Created folder "${folder.name}"`;
    emit("changed");
  } catch (e) {
    folderError.value = String(e);
  } finally {
    folderBusy.value = false;
  }
}

// --- Sync document import/export ---
const syncError = ref<string | null>(null);

/** One sentence on what an import changed, so the reader can see it did something. */
function describe(summary: SyncImportSummary): string {
  const parts: string[] = [];
  if (summary.feeds_added) parts.push(`${summary.feeds_added} feed(s) added`);
  if (summary.feeds_changed) parts.push(`${summary.feeds_changed} feed(s) updated`);
  if (summary.feeds_removed) parts.push(`${summary.feeds_removed} feed(s) removed`);
  if (summary.folders_added) parts.push(`${summary.folders_added} folder(s) added`);
  if (summary.folders_changed) parts.push(`${summary.folders_changed} folder(s) renamed`);
  if (summary.folders_removed) parts.push(`${summary.folders_removed} folder(s) removed`);
  if (summary.stars_applied) parts.push(`${summary.stars_applied} star(s)`);
  if (summary.read_marks_applied) {
    parts.push(`${summary.read_marks_applied} read mark(s)`);
  }
  if (summary.marks_recorded_for_later) {
    parts.push(
      `${summary.marks_recorded_for_later} mark(s) waiting for their feed`,
    );
  }
  return parts.length
    ? `Sync import complete: ${parts.join(", ")}`
    : "Sync import complete: nothing needed changing";
}

async function doSyncImport() {
  syncError.value = null;
  notice.value = null;
  try {
    const text = await pickSyncText();
    if (text === null) return;
    const summary = await importSyncDocument(text);
    notice.value = describe(summary);
    emit("changed");
  } catch (e) {
    syncError.value = String(e);
  }
}

async function doSyncExport() {
  syncError.value = null;
  notice.value = null;
  try {
    const destination = await pickSyncDestination();
    if (!destination) return;
    const outcome = await exportSyncDocument();
    await writeSyncText(destination, outcome.text);
    notice.value =
      `Exported ${outcome.feeds_exported} feeds, ` +
      `${outcome.folders_exported} folder(s), ${outcome.marks_exported} mark(s)`;
  } catch (e) {
    syncError.value = String(e);
  }
}

// --- WebDAV connection ------------------------------------------------
const config = ref<SyncConfig>({
  url: "",
  path: "",
  username: "",
  password: "",
  accept_invalid_certs: false,
});
const syncBusy = ref(false);
const syncConfigError = ref<string | null>(null);
/** The last sync's recorded status, as the entry list's control also shows it. */
const lastStatus = computed<SyncStatus | null>(() => syncState.value.last);

/** The status line: when the last sync ran, what it did, and why it failed. */
const statusLine = computed(() => {
  const status = lastStatus.value;
  if (status === null) return null;
  const when = new Date(status.ran_at).toLocaleString();
  const prefix =
    status.outcome === "failed" ? `Last sync ${when} failed` : `Last sync ${when}`;
  return `${prefix}: ${status.detail}`;
});

const configured = computed(() => config.value.url.trim() !== "");

async function loadSync() {
  try {
    const saved = await loadSyncConfig();
    if (saved) config.value = saved;
    // The dialog and the list's control read one state, so a sync either of
    // them ran is reported here without asking the backend twice.
    await refreshSyncState();
  } catch (e) {
    syncConfigError.value = String(e);
  }
}

async function saveSync() {
  if (syncBusy.value || !configured.value) return;
  syncBusy.value = true;
  syncConfigError.value = null;
  notice.value = null;
  try {
    await saveSyncConfig({ ...config.value });
    // A saved connection is a configured one: re-read the state so the entry
    // list's control appears without a restart. This is not a sync — nothing
    // is sent to the server until the reader asks for one.
    await refreshSyncState();
    notice.value = "Sync connection saved";
  } catch (e) {
    syncConfigError.value = String(e);
  } finally {
    syncBusy.value = false;
  }
}

async function testConnection() {
  if (syncBusy.value || !configured.value) return;
  syncBusy.value = true;
  syncConfigError.value = null;
  notice.value = null;
  try {
    // Save first: the backend tests the saved connection, so an unsaved edit
    // would be tested against the wrong settings.
    await saveSyncConfig({ ...config.value });
    await refreshSyncState();
    const result = await testSyncConnection();
    notice.value = result.document_exists
      ? "Connection works; the document exists"
      : "Connection works; the document will be created on the first sync";
  } catch (e) {
    syncConfigError.value = String(e);
  } finally {
    syncBusy.value = false;
  }
}

async function startSync() {
  if (syncing.value || !configured.value) return;
  syncConfigError.value = null;
  notice.value = null;
  try {
    await saveSyncConfig({ ...config.value });
    const status = await runConfiguredSync();
    // The document on the server may have needed nothing while the library
    // changed; only the sync itself can tell, so ask it rather than guess.
    if (appliedChanges(status)) {
      emit("changed");
    }
  } catch (e) {
    syncConfigError.value = String(e);
  }
}

function onKey(event: KeyboardEvent) {
  if (event.key === "Escape") emit("close");
}

/**
 * Whether the current press began on the overlay itself.
 *
 * A text-selection drag that starts in a field and is released outside the
 * dialog reports its click on the overlay — the nearest common ancestor of
 * press and release — and closing then would discard whatever the reader had
 * typed. So a press counts only when it both starts and ends on the overlay:
 * the deliberate click the dialog has always closed on.
 */
const pressedOverlay = ref(false);

function onOverlayPress(event: MouseEvent) {
  pressedOverlay.value = event.target === event.currentTarget;
}

function onOverlayRelease(event: MouseEvent) {
  if (pressedOverlay.value && event.target === event.currentTarget) emit("close");
  pressedOverlay.value = false;
}

// While the dialog is open the container must not act on keystrokes meant for
// the fields inside it.
const releaseKeyboard = blockKeyboard();

onMounted(() => {
  document.addEventListener("keydown", onKey);
  void loadSync();
  void listSourceUrls()
    .then((urls) => {
      // A bridge that does not answer with a list leaves no candidates rather
      // than breaking the section.
      if (Array.isArray(urls)) sourceUrls.value = urls;
    })
    .catch(() => {
      sourceUrls.value = [];
    });
  void loadRefreshSettings()
    .then((saved) => {
      // A bridge that does not answer with a stored setting leaves the default
      // in place rather than blanking the section.
      if (saved && typeof saved.enabled === "boolean") schedule.value = saved;
    })
    .catch((e) => {
      scheduleError.value = String(e);
    });
  void loadRetention()
    .then((saved) => {
      // The default (one year) is the safe reading of an unreadable setting.
      if (saved === "days90" || saved === "days365" || saved === "never") {
        retention.value = saved;
      }
    })
    .catch(() => {
      retention.value = "days365";
    });
  void loadRefreshNotification()
    .then((saved) => {
      // A bridge that does not answer with a boolean leaves the default (off)
      // in place rather than turning notifications on by surprise.
      refreshNotification.value = saved === true;
    })
    .catch(() => {
      refreshNotification.value = false;
    });
  void loadXCookieValue();
  void loadNatfrpTokenValue();
  void loadTranslationValue();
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
      <div class="dialog" role="dialog" aria-modal="true" aria-label="Settings">
        <h2 class="dialog-title">Settings</h2>

        <p v-if="notice" class="dialog-notice">{{ notice }}</p>

        <div class="tab-bar" role="group" aria-label="Settings sections">
          <button
            v-for="tab in TABS"
            :key="tab.id"
            type="button"
            class="tab"
            :class="{ active: activeTab === tab.id }"
            :aria-pressed="activeTab === tab.id"
            @click="activeTab = tab.id"
          >
            {{ tab.label }}
          </button>
        </div>

        <section v-show="activeTab === 'feeds'" class="section">
          <h3 class="section-title">Add feed</h3>
          <form class="row" @submit.prevent="submitAdd">
            <input
              v-model="newUrl"
              type="url"
              list="add-feed-urls"
              placeholder="Feed or timeline:// URL…"
              :disabled="busy || addBusy"
            />
            <!-- The candidates are this build's own custom sources, so the
                 dropdown can only offer a URL that submitting it accepts. -->
            <datalist id="add-feed-urls">
              <option v-for="url in sourceUrls" :key="url" :value="url" />
            </datalist>
            <button type="submit" :disabled="busy || addBusy || !newUrl.trim()">
              Add
            </button>
          </form>
          <p v-if="addError" class="dialog-error">{{ addError }}</p>
        </section>

        <section v-show="activeTab === 'feeds'" class="section">
          <h3 class="section-title">New folder</h3>
          <form class="row" @submit.prevent="submitFolder">
            <input
              v-model="folderName"
              type="text"
              placeholder="Folder name"
              :disabled="busy || folderBusy"
            />
            <button type="submit" :disabled="busy || folderBusy">
              Create
            </button>
          </form>
          <p v-if="folderError" class="dialog-error">{{ folderError }}</p>
        </section>

        <section v-show="activeTab === 'sync'" class="section">
          <h3 class="section-title">Sync</h3>
          <div class="row sync">
            <button
              type="button"
              :disabled="busy"
              title="Merge a sync document exported from another device"
              @click="doSyncImport"
            >
              Import Sync Document
            </button>
            <button
              type="button"
              :disabled="busy"
              title="Write this library's shared state to a sync document"
              @click="doSyncExport"
            >
              Export Sync Document
            </button>
          </div>
          <p v-if="syncError" class="dialog-error">{{ syncError }}</p>
        </section>

        <section v-show="activeTab === 'behavior'" class="section">
          <h3 class="section-title">Refresh</h3>
          <label class="schedule-switch">
            <input
              type="checkbox"
              :checked="schedule.enabled"
              :disabled="busy"
              @change="setScheduleEnabled"
            />
            <span>Update feeds automatically</span>
          </label>
          <p class="schedule-status">{{ lastCheckLabel }}</p>
          <p class="schedule-hint">
            Each subscription is fetched no more often than its own minimum
            interval. Set it from that subscription's edit dialog.
          </p>
          <p v-if="scheduleError" class="dialog-error">{{ scheduleError }}</p>
        </section>

        <section v-show="activeTab === 'behavior'" class="section">
          <h3 class="section-title">Refresh notification</h3>
          <label class="schedule-switch">
            <input
              type="checkbox"
              :checked="refreshNotification"
              :disabled="busy"
              @change="setRefreshNotification"
            />
            <span>Notify when a refresh finishes</span>
          </label>
          <p class="schedule-hint">
            Off by default: a finished run reports through the icon badge and
            the in-app panel. Turning this on also asks for the system's
            notification permission.
          </p>
          <p v-if="refreshNotificationError" class="dialog-error">
            {{ refreshNotificationError }}
          </p>
        </section>

        <section v-show="activeTab === 'behavior'" class="section">
          <h3 class="section-title">Retention</h3>
          <label
            v-for="choice in RETENTION_CHOICES"
            :key="choice.value"
            class="schedule-switch"
          >
            <input
              type="radio"
              name="retention"
              :value="choice.value"
              :checked="retention === choice.value"
              :disabled="busy"
              @change="setRetention(choice.value)"
            />
            <span>{{ choice.label }}</span>
          </label>
          <p class="schedule-hint">
            Entries older than the chosen window are removed automatically.
            Starred entries are never removed.
          </p>
          <p v-if="retentionError" class="dialog-error">
            {{ retentionError }}
          </p>
        </section>

        <section v-show="activeTab === 'sources'" class="section">
          <h3 class="section-title">X timeline</h3>
          <form class="row" @submit.prevent="saveXCookieValue">
            <input
              v-model="xCookie"
              type="password"
              placeholder="Cookie — auth_token=…; ct0=…"
              autocomplete="off"
              :disabled="busy"
            />
            <div class="row">
              <button type="submit" :disabled="busy">Save</button>
            </div>
          </form>
          <p class="schedule-hint">
            timeline://x.com/home collects with the cookie stored here. It is
            kept on this device and never travels with a sync document.
            {{ xCookieStored ? "A cookie is stored." : "No cookie is stored yet." }}
          </p>
          <p v-if="xCookieError" class="dialog-error">{{ xCookieError }}</p>
        </section>

        <section v-show="activeTab === 'sources'" class="section">
          <h3 class="section-title">SakuraFrp</h3>
          <form class="row" @submit.prevent="saveNatfrpTokenValue">
            <input
              v-model="natfrpToken"
              type="password"
              placeholder="Access key — 访问密钥"
              autocomplete="off"
              :disabled="busy"
            />
            <div class="row">
              <button type="submit" :disabled="busy">Save</button>
            </div>
          </form>
          <p class="schedule-hint">
            timeline://natfrp/status collects with the access key stored here. It
            is kept on this device and never travels with a sync document.
            {{
              natfrpTokenStored
                ? "An access key is stored."
                : "No access key is stored yet."
            }}
          </p>
          <p v-if="natfrpTokenError" class="dialog-error">
            {{ natfrpTokenError }}
          </p>
        </section>

        <section v-show="activeTab === 'sync'" class="section">
          <h3 class="section-title">WebDAV sync</h3>
          <form class="fields" @submit.prevent="saveSync">
            <input
              v-model="config.url"
              type="url"
              placeholder="Server URL — https://dav.example/dav"
              :disabled="busy || syncBusy || syncing"
            />
            <input
              v-model="config.path"
              type="text"
              placeholder="Remote path — my-timeline-sync.json"
              :disabled="busy || syncBusy || syncing"
            />
            <input
              v-model="config.username"
              type="text"
              placeholder="Username"
              :disabled="busy || syncBusy || syncing"
            />
            <input
              v-model="config.password"
              type="password"
              placeholder="Password"
              :disabled="busy || syncBusy || syncing"
            />
            <label class="checkbox">
              <input
                v-model="config.accept_invalid_certs"
                type="checkbox"
                :disabled="busy || syncBusy || syncing"
              />
              Accept an invalid certificate (self-signed server)
            </label>
            <div class="row sync-actions">
              <button type="submit" :disabled="busy || syncBusy || syncing || !configured">
                Save
              </button>
              <button
                type="button"
                :disabled="busy || syncBusy || syncing || !configured"
                title="Check the server, the credentials, and whether the document exists"
                @click="testConnection"
              >
                Test
              </button>
              <button
                type="button"
                :disabled="busy || syncBusy || syncing || !configured"
                title="Sync now, ignoring the focus throttle"
                @click="startSync"
              >
                {{ syncing ? "Syncing…" : "Sync now" }}
              </button>
            </div>
          </form>
          <p v-if="statusLine" class="dialog-status">{{ statusLine }}</p>
          <p v-if="syncConfigError" class="dialog-error">{{ syncConfigError }}</p>
        </section>

        <section v-show="activeTab === 'translation'" class="section">
          <h3 class="section-title">Translation</h3>
          <form class="fields" @submit.prevent="saveTranslationValue">
            <label class="schedule-switch">
              <input
                v-model="translation.enabled"
                type="checkbox"
                :disabled="busy"
              />
              <span>Translate titles and excerpts</span>
            </label>
            <input
              v-model="translation.base_url"
              type="url"
              placeholder="Base URL — https://openrouter.ai/api/v1"
              autocomplete="off"
              :disabled="busy"
            />
            <input
              v-model="translation.api_key"
              type="password"
              placeholder="API key"
              autocomplete="off"
              :disabled="busy"
            />
            <input
              v-model="translation.model"
              type="text"
              placeholder="Model — deepseek/deepseek-chat-v3"
              autocomplete="off"
              :disabled="busy"
            />
            <div class="row">
              <button type="submit" :disabled="busy">Save</button>
            </div>
          </form>
          <p class="schedule-hint">
            Titles and excerpts are translated by any OpenAI-compatible
            provider; the reference endpoint is openrouter.ai/api/v1. The key
            is kept on this device and never travels with a sync document.
          </p>
          <p v-if="translationError" class="dialog-error">
            {{ translationError }}
          </p>
        </section>

        <div class="dialog-actions">
          <button type="button" class="secondary" @click="emit('close')">
            Close
          </button>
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
  width: min(26rem, calc(100vw - 2rem));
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
.section {
  display: flex;
  flex-direction: column;
  gap: 0.35rem;
}
/* One line at 411 px: four short labels, equal share, no wrapping. On a touch
   layout App.vue's `.dialog button` rule raises these to a 44px hit area. */
.tab-bar {
  display: flex;
  flex-wrap: nowrap;
  gap: 0.3rem;
}
.tab {
  flex: 1 1 0;
  min-width: 0;
  padding: 0.4rem 0.2rem;
  border: 1px solid #ccc;
  border-radius: 4px;
  background: #f5f5f5;
  color: #333;
  font-size: 0.78rem;
  line-height: 1.2;
  cursor: pointer;
}
.tab.active {
  background: #333;
  border-color: #333;
  color: #fff;
  font-weight: 600;
}
.section-title {
  margin: 0;
  font-size: 0.72rem;
  font-weight: 700;
  text-transform: uppercase;
  letter-spacing: 0.04em;
  color: #888;
}
.row {
  display: flex;
  gap: 0.4rem;
}
.row input {
  flex: 1;
  min-width: 0;
  padding: 0.4rem 0.5rem;
  border: 1px solid #ccc;
  border-radius: 4px;
  font-size: 0.85rem;
}
.row button {
  padding: 0.4rem 0.7rem;
  border: 1px solid #ccc;
  border-radius: 4px;
  background: #f5f5f5;
  cursor: pointer;
  font-size: 0.85rem;
}
.row button:disabled {
  opacity: 0.6;
  cursor: default;
}
.schedule-switch {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  font-size: 0.85rem;
}
.schedule-status {
  margin: 0;
  font-size: 0.8rem;
  color: #666;
}
.schedule-hint {
  margin: 0;
  font-size: 0.75rem;
  color: #888;
}
/* `.row` is one line of controls — an input beside its button — and every
   field of a form that has more than one gets its own line instead. Two
   shapes, so no form has to fake one: a single-line form (Add feed, New
   folder, the X cookie) keeps `.row`, a field list (WebDAV, Translation) uses
   `.fields`, which is what stops four inputs from sharing a row they cannot
   fit. */
.fields {
  display: flex;
  flex-direction: column;
  gap: 0.35rem;
}
.fields input:not([type="checkbox"]) {
  padding: 0.4rem 0.5rem;
  border: 1px solid #ccc;
  border-radius: 4px;
  font-size: 0.85rem;
}
.fields .checkbox {
  display: flex;
  align-items: center;
  gap: 0.35rem;
  font-size: 0.8rem;
  color: #444;
}
.row.sync-actions button {
  flex: 1;
}
.dialog-status {
  margin: 0;
  font-size: 0.8rem;
  color: #444;
}
.dialog-notice {
  margin: 0;
  padding: 0.35rem 0.5rem;
  background: #eaf7ee;
  border: 1px solid #c3e6cb;
  border-radius: 4px;
  color: #1e7e34;
  font-size: 0.8rem;
}
.dialog-error {
  margin: 0;
  color: #c0392b;
  font-size: 0.8rem;
}
.dialog-actions {
  display: flex;
  justify-content: flex-end;
}
.dialog-actions button {
  padding: 0.4rem 0.9rem;
  border: 1px solid #ccc;
  border-radius: 4px;
  background: #f5f5f5;
  color: #333;
  cursor: pointer;
}
</style>
