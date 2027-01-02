<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import Sidebar from "./components/Sidebar.vue";
import EntryList from "./components/EntryList.vue";
import ReadingPane from "./components/ReadingPane.vue";
import type { ArticleMediaItem } from "./components/ReadingPane.vue";
import MediaGallery from "./components/MediaGallery.vue";
import FeedEditDialog from "./components/FeedEditDialog.vue";
import SettingsDialog from "./components/SettingsDialog.vue";
import RefreshLogDialog from "./components/RefreshLogDialog.vue";
import KeyboardHelp from "./components/KeyboardHelp.vue";
import UndoBar from "./components/UndoBar.vue";
import TouchMenu from "./components/TouchMenu.vue";
import NoticeStack from "./components/NoticeStack.vue";
import RefreshNotice from "./components/RefreshNotice.vue";
import FullTextNotice from "./components/FullTextNotice.vue";
import SyncNotice from "./components/SyncNotice.vue";
import TranslationNotice from "./components/TranslationNotice.vue";
import {
  EMPTY_KEY_STATE,
  isEditableTarget,
  isSuppressed,
  resolve,
  toKeystroke,
  tokenOf,
  type Action,
  type KeyState,
} from "./lib/keymap";
import { keyboardBlocked } from "./lib/keyboard-blocks";
import {
  listFeeds,
  listFolders,
  listEntries,
  listWindowFrom,
  countEntries,
  getEntry,
  fetchFullText,
  refreshFeed,
  searchFeeds,
  starredFeedIds,
  loadRefreshSettings,
  loadRefreshNotification,
  pruneNow,
  removeFeed,
  markReadMany,
  setRead,
  setStarred,
  translateBatch,
  entryCounts,
  type Cursor,
  type Entry,
  type EntryCounts,
  type EntryListItem,
  type EntryScope,
  type EntryView,
  type Feed,
  type Folder,
  type RefreshSettings,
  type Selection,
  type SyncStatus,
  type TranslationWrite,
} from "./api";
import { openUrl } from "@tauri-apps/plugin-opener";
import { confirm as confirmDialog } from "@tauri-apps/plugin-dialog";
import { startSync } from "./lib/sync-state";
import {
  createRefreshRunner,
  DEFAULT_CONCURRENCY,
  dueTargets,
  TOUCH_CONCURRENCY,
  type FeedResult,
  type RefreshTarget,
} from "./lib/refresh";
import { useViewport, useMediaQuery, HOVER_MEDIA_QUERY } from "./lib/viewport";
import { createBackStack, type BackStack } from "./lib/back-stack";
import { installBackHandler } from "./lib/android-back";
import { isAndroid } from "./lib/platform";
import {
  notifyRefreshComplete,
} from "./lib/notify";
import { setUnreadBadge } from "./lib/badge";
import {
  share,
  sharePayload,
  shareSupported,
  type ShareKind,
} from "./lib/share";
import type { MenuItem } from "./lib/menu";

/** Entries per batch. A constant: the app has no settings persistence, and
 *  batch size is not worth adding one for. */
const PAGE_SIZE = 50;

/** How long a burst of cursor moves keeps accumulating before it is written.
 *  Below a typical key-repeat interval, so releasing the key lands the write
 *  immediately, and above the gap between two deliberate presses. */
const BURST_FLUSH_MS = 120;

/** How long typing settles before a search query is sent. The lookup itself
 *  is a table scan (tens of ms), so this is about not stacking one query per
 *  keystroke on the backend's single connection — not about hiding latency. */
const SEARCH_DEBOUNCE_MS = 150;

/** How long a `g` waits for its second key before it is forgotten. */
const PREFIX_TIMEOUT_MS = 1000;

/** How long a batch mark can be taken back. Long enough to notice a mistake,
 *  short enough that the offer never becomes furniture. */
const UNDO_WINDOW_MS = 3000;

const feeds = ref<Feed[]>([]);
const folders = ref<Folder[]>([]);
/** Everything loaded so far — grows one batch at a time, never all at once. */
const entries = ref<EntryListItem[]>([]);
/** Where the next batch continues from: null until the first batch lands. */
const after = ref<Cursor | null>(null);
const hasMore = ref(false);
/** A further batch is in flight, so the scroll sentinel does not ask twice. */
const loadingMore = ref(false);
/** Rows newer than the loaded window that a reload left out, because the
 *  reader was away from the top of the list to see them. The trip back to the
 *  top is what loads them. */
let newerPending = false;
/** Whether those rows are being loaded, so a scroll that reports the top more
 *  than once cannot ask twice. */
let loadingNewer = false;
/** Entries matching the current view and scope, for the progress line. */
const total = ref(0);
const selection = ref<Selection>({ kind: "all" });
/** The selection the Starred control returns to: written whenever a selection
 *  other than Starred is chosen, read when the control leaves Starred. Held in
 *  memory only — a restart starts from the default selection, so nothing of it
 *  is persisted. */
const previousSelection = ref<Selection | null>(null);
/** The search state. The query row is open while `searchOpen`; the query text
 *  lives in `searchQuery` even across a close (the row reopens empty).
 *  `feedMatches` are the subscriptions matching the active query, shown above
 *  the entry rows. In memory only: a restart starts without a search. */
const searchOpen = ref(false);
const searchQuery = ref("");
const feedMatches = ref<Feed[]>([]);
/** Where ending the search returns to: whatever selection was showing before it
 *  began, Starred included — which `previousSelection` deliberately never
 *  holds. */
let searchReturn: Selection | null = null;
/** Pending debounce for a query change, and the counter that drops a feed-match
 *  reply for a query that has since been replaced. */
let searchTimer: ReturnType<typeof setTimeout> | null = null;
let searchGeneration = 0;
const selectedEntryId = ref<number | null>(null);
/** Loaded through `getEntry` rather than looked up in `entries`, so paging
 *  away from the open entry does not close the reading pane. */
const selectedEntry = ref<Entry | null>(null);
/** The list filter. Unread everywhere by default; the Starred view ignores
 *  it and always shows every starred entry. */
const view = ref<EntryView>("unread");
const counts = ref<EntryCounts>({
  all_entries: 0,
  starred_entries: 0,
  unread_entries: 0,
});

/** The icon badge mirrors the figure the sidebar's "All entries" badge
 *  renders — same source, so the two can never disagree. Every path that
 *  changes the count (initial load, refresh, read, mark-all-read, sync) goes
 *  through this ref, which is what makes one watch enough; at zero the badge
 *  clears itself. */
watch(
  () => counts.value.unread_entries,
  (unread) => setUnreadBadge(unread),
  { immediate: true },
);
const loadError = ref<string | null>(null);
const editingFeed = ref<Feed | null>(null);
/** The row whose long-press menu is open, and where it sits in the list. */
const menuRow = ref<{ entry: EntryListItem; index: number } | null>(null);
/** The reading screen's action menu is open. One sheet at a time: the row menu
 *  and the pane menu are never both reachable, and both are the same layer for
 *  the platform's back action. */
const paneMenu = ref(false);
const settingsOpen = ref(false);
const refreshLogOpen = ref(false);
const helpOpen = ref(false);

/** The published viewport: `layout` decides the columns, `input` decides how
 *  the reader operates them. A tablet in landscape is wide and touch. */
const viewport = useViewport();
const narrow = computed(() => viewport.layout.value === "narrow");

/** This instance's own root, so the foot-bar lookup below can never find a
 *  bar belonging to another application — tests leave earlier mounts in the
 *  document, and a document-wide query would measure one of those instead. */
const layoutEl = ref<HTMLElement | null>(null);

/** Whether the platform gives the reader its own way back. On Android it does,
 *  and the reading screen therefore spends the slot on the unread figure
 *  instead of a duplicate arrow. Desktop windows cannot reach the narrow layout
 *  today (`minWidth: 900` in `tauri.conf.json` sits above the 800 px
 *  breakpoint), so this is the branch the web build and any narrower window
 *  would take — kept because there nothing else returns a pointer to the list. */
const hasSystemBack = isAndroid();
const touch = computed(() => viewport.input.value === "touch");

/** False on a touch screen: nothing there can be hovered, and a reader holding
 *  a phone has no keyboard to press a shortcut on. */
const hoverInput = useMediaQuery(HOVER_MEDIA_QUERY);

/** Narrow-only state. The wide layout ignores both: the third column is
 *  always on screen there, and the sidebar is never an overlay. */
const drawerOpen = ref(false);
const readerOpen = ref(false);

/** The list and the pane lend the container what only they can measure or
 *  scroll; neither decides where the cursor is. */
const listRef = ref<InstanceType<typeof EntryList> | null>(null);
const paneRef = ref<InstanceType<typeof ReadingPane> | null>(null);

/** Where the cursor was, used only when its entry has left the list and a
 *  position has to stand in for an identity. */
const lastCursorIndex = ref(0);

/** Pending keys: a count, and the first key of a sequence waiting for its
 *  second. Reset by `resolve`. */
let keyState: KeyState = EMPTY_KEY_STATE;
let prefixTimer: ReturnType<typeof setTimeout> | null = null;

/** The burst: the row the cursor settled on, and every row it landed on. */
let pendingOpenId: number | null = null;
const pendingReadIds = new Set<number>();
let flushTimer: ReturnType<typeof setTimeout> | null = null;
/** Rows to advance once the batch the cursor walked off has landed. */
let pendingAdvance = 0;

// The modals are mutually exclusive — never stack them.
function openSettings() {
  editingFeed.value = null;
  refreshLogOpen.value = false;
  settingsOpen.value = true;
}

/** The refresh log opens over whatever the reader was looking at, and closing
 *  it leaves that view alone. */
function openRefreshLog() {
  editingFeed.value = null;
  settingsOpen.value = false;
  refreshLogOpen.value = true;
}

/* --- Narrow layout navigation -------------------------------------------- */

function openDrawer() {
  if (!narrow.value) return;
  drawerOpen.value = true;
}

function closeDrawer() {
  drawerOpen.value = false;
}

/**
 * Leave the reading screen. The selection is kept, so the row the reader was
 * on stays marked and reopening it is one tap away. Revealing the list is not
 * this function's job — it belongs to the list becoming visible again, below,
 * so that every way out of the reading screen gets it.
 */
function closeReader() {
  readerOpen.value = false;
  // A sheet left open over a screen that is going away would be stranded: the
  // two menus are layers of the reading screen, not of the application.
  paneMenu.value = false;
  // Back on the list: if it is at its top, rows that arrived while the reader
  // was away show up now. `v-show` fires no scroll event, so nothing else would
  // ask for them.
  flushPendingAtTop();
}

function openReader() {
  if (narrow.value) readerOpen.value = true;
}

/** The list's visibility, mirroring its `v-show` in the template: hidden only
 *  while the reading screen owns a narrow viewport. */
const listVisible = computed(() => !narrow.value || !readerOpen.value);

/**
 * Bring the selected row into view whenever the list becomes visible again.
 * The reveal belongs to this transition rather than to any one way of leaving
 * the reading screen, so the platform's back action, the pane's back control,
 * and the viewport widening back to the wide layout are all the same event —
 * no route can close the reader without the list following the cursor.
 *
 * A move made while the list was hidden — a reader swiping through articles —
 * could not scroll it: `scrollIntoView` does nothing on a `display: none`
 * subtree, and `EntryList`'s own cursor watch has already run and no-op'd. The
 * `nextTick` waits for the `v-show` patch, because a reveal requested before
 * the list is on screen is precisely the silent no-op this replaces.
 * `revealEntry` uses `block: "nearest"`, so a row already within the visible
 * rows leaves the list's scroll position alone.
 */
watch(listVisible, (visible) => {
  if (!visible) return;
  const id = selectedEntryId.value;
  if (id === null) return;
  void nextTick(() => listRef.value?.revealEntry(id));
});

/**
 * The row's actions menu: what the row can do, in one list, for both of the
 * layouts that offer it — the pointer layout's dropdown and the touch layout's
 * long-press sheet.
 *
 * The list is built here rather than in either presentation, so the two cannot
 * drift; `MenuItem` is the whole contract between them.
 */
function openRowMenu(entry: EntryListItem, index: number) {
  menuRow.value = { entry, index };
}

function closeRowMenu() {
  menuRow.value = null;
}

/** Unread rows above the row at `index`, which is what the batch item reaches:
 *  the list only ever appends downwards, so every newer entry of the same list
 *  is already loaded. */
function unreadAbove(index: number): number {
  return entries.value.slice(0, index).filter((e) => !e.is_read).length;
}

/**
 * The feed a row came from, which is the subject of the menu's two feed
 * actions — not the feed selected in the sidebar, which may be none at all.
 * Null when the row's feed is gone, in which case those items are not offered.
 */
function feedForRow(entry: EntryListItem): Feed | null {
  return feeds.value.find((feed) => feed.id === entry.feed_id) ?? null;
}

/**
 * A row's actions, in one list, for both layouts that offer them: the pointer
 * layout's dropdown and the touch layout's long-press sheet.
 *
 * Built here rather than in either presentation, so the two cannot drift;
 * `MenuItem` is the whole contract between them.
 */
/** The fetch item shared by both menus: offered only when the entry has an
 *  `http(s)` article link, and present-but-unavailable while the one in-flight
 *  fetch runs. Reading `fullTextPending` here gives both menus the same
 *  disabled state and label, so neither can drift from the other. */
function fullTextMenuItem(link: string | null | undefined): MenuItem | null {
  if (!isFetchableLink(link)) return null;
  return {
    key: "fetch-full-text",
    label: fullTextPending.value
      ? "Fetching full text…"
      : "Fetch full text",
    disabled: fullTextPending.value,
  };
}

function isFetchableLink(link: string | null | undefined): boolean {
  if (!link) return false;
  try {
    const url = new URL(link);
    return url.protocol === "http:" || url.protocol === "https:";
  } catch {
    return false;
  }
}

function rowItemsFor(entry: EntryListItem, index: number): MenuItem[] {
  const items: MenuItem[] = [
    { key: "star", label: entry.is_starred ? "Unstar entry" : "Star entry" },
  ];
  const fullText = fullTextMenuItem(entry.link);
  if (fullText) items.push(fullText);
  // Absent rather than disabled: a row with nothing unread above it has no
  // such action, and every item of this kind states its count.
  const count = unreadAbove(index);
  if (batchActionsAvailable.value && count > 0) {
    items.push({
      key: "mark-above",
      label: `Mark ${count} ${count === 1 ? "entry" : "entries"} above read`,
    });
  }
  if (feedForRow(entry)) {
    items.push({ key: "edit-feed", label: "Edit feed…" });
    items.push({ key: "delete-feed", label: "Delete feed", danger: true });
  }
  return items;
}

/** The items of the row menu the touch layout is showing. */
const menuItems = computed<MenuItem[]>(() => {
  const row = menuRow.value;
  return row ? rowItemsFor(row.entry, row.index) : [];
});

/** One row's action set, whatever opened it. */
function runRowAction(entry: EntryListItem, index: number, key: string) {
  if (key === "star") void toggleStar(entry);
  else if (key === "fetch-full-text") void runFullTextFetch(entry.id);
  else if (key === "mark-above") markAboveRead(index);
  else {
    const feed = feedForRow(entry);
    if (!feed) return;
    if (key === "edit-feed") startEdit(feed);
    else if (key === "delete-feed") void doRemove(feed.id);
  }
}

/** A choice made in the touch layout's long-press sheet. */
function chooseRowMenu(key: string) {
  const row = menuRow.value;
  menuRow.value = null;
  if (row) runRowAction(row.entry, row.index, key);
}

/** A choice made in a row's own dropdown, which closes itself. */
function chooseRowAction(entry: EntryListItem, index: number, key: string) {
  runRowAction(entry, index, key);
}

/* --- The reading pane's action menu -------------------------------------- */

/**
 * The reading screen's actions, in one sheet.
 *
 * On a narrow viewport the header has room for one control — the star is the
 * floating control at the foot of the article — and on a wide one the same menu
 * is how a touch layout reaches sharing at all. The item list is the same
 * either way — only what is drawn inline differs — because a list that changed
 * shape between layouts would be two menus to keep in step.
 *
 * Share items appear only where the platform can share: an offer the application
 * cannot honour is worse than no offer. The ends of the list keep their items and
 * mark them unavailable, so the sheet does not rearrange itself between entries.
 */
const paneMenuItems = computed<MenuItem[]>(() => {
  const entry = selectedEntry.value;
  if (!entry) return [];

  const items: MenuItem[] = [];
  if (shareSupported()) {
    // An entry with no link has no link to share; its text still can be.
    if (entry.link) items.push({ key: "share-link", label: "Share link" });
    items.push({ key: "share-article", label: "Share article text" });
  }
  const fullText = fullTextMenuItem(entry.link);
  if (fullText) items.push(fullText);
  items.push({
    key: "read",
    label: entry.is_read ? "Mark entry unread" : "Mark entry read",
  });
  items.push({
    key: "previous",
    label: "Previous entry",
    disabled: !hasPreviousEntry.value,
  });
  items.push({
    key: "next",
    label: "Next entry",
    disabled: !hasNextEntry.value,
  });
  // Last, and never unavailable: the article's own beginning is always there to
  // return to. It is a scroll rather than an entry action, so it follows the
  // navigation group instead of joining the entry's state — and unlike the ends
  // of the list, "already at the top" is not something the reader can see.
  items.push({ key: "top", label: "Back to top" });
  return items;
});

function openPaneMenu() {
  if (!selectedEntry.value) return;
  paneMenu.value = true;
}

function closePaneMenu() {
  paneMenu.value = false;
}

/**
 * What a share would carry, read at the moment the reader asks for one.
 *
 * The article's text comes from the pane, which is the only thing that has the
 * rendered article; everything else it needs the application already holds.
 */
function paneShareSource() {
  return {
    title: selectedEntry.value?.title ?? "",
    link: selectedEntry.value?.link ?? null,
    text: paneRef.value?.articleText() ?? "",
  };
}

async function shareFromPane(kind: ShareKind) {
  const payload = sharePayload(kind, paneShareSource());
  if (!payload) return;
  try {
    await share(payload);
  } catch {
    // The reading screen is deliberately unchanged by a failed share: there is
    // nothing here the reader could act on, and losing the article would be a
    // worse outcome than a share that did not happen.
  }
}

function choosePaneMenu(key: string) {
  const entry = selectedEntry.value;
  paneMenu.value = false;
  if (!entry) return;
  if (key === "share-link") void shareFromPane("link");
  else if (key === "share-article") void shareFromPane("article");
  else if (key === "fetch-full-text") void runFullTextFetch(entry.id);
  else if (key === "read") toggleRead();
  else if (key === "previous") stepEntry(-1);
  else if (key === "next") stepEntry(1);
  else if (key === "top") paneRef.value?.scrollToTop();
}

/**
 * Crossing the breakpoint has to reconcile the narrow-only state, in one
 * place: a drawer has nowhere to overlay in the wide layout, while an open
 * entry is already what the third column shows, so it stays open.
 */
watch(narrow, (isNarrow) => {
  drawerOpen.value = false;
  if (isNarrow) {
    readerOpen.value = selectedEntryId.value !== null;
  }
});

/* --- Foot-bar height for the floating notices ---------------------------- */

/**
 * The list's bar at the foot publishes its own height as `--action-bar-h`, so
 * the notice stack (undo, refresh, sync) can ride above the bar instead of over
 * it. The height is measured rather than assumed: the bar wraps to a second row
 * at phone width and its labels change with state ("Mark 12 read" vs
 * "Refreshing…").
 *
 * Only the list publishes. The reading screen has no bar at its foot — its
 * controls are in a fixed header and its star floats over the article — so while it is
 * open the property is removed and the notices sit exactly where they always
 * did, which is also the fallback when nothing has published yet. The wide
 * layout has no bar either.
 */
let barObserver: ResizeObserver | null = null;

function syncActionBar() {
  barObserver?.disconnect();
  barObserver = null;
  const root = document.documentElement;
  const bar =
    narrow.value && !readerOpen.value
      ? layoutEl.value?.querySelector<HTMLElement>(".list-header.narrow-header")
      : null;
  if (!bar) {
    root.style.removeProperty("--action-bar-h");
    return;
  }
  const publish = () =>
    root.style.setProperty("--action-bar-h", `${bar.offsetHeight}px`);
  publish();
  // jsdom has no ResizeObserver; the published value above is all a test can
  // see there, and the live re-measure is for the emulator.
  if (typeof ResizeObserver !== "undefined") {
    barObserver = new ResizeObserver(publish);
    barObserver.observe(bar);
  }
}

// Post-flush, so the screen swap has been rendered; nextTick, so the re-render
// inside that flush has landed and the new bar exists to measure. `readerOpen`
// is what changes which screen is on, so it is what changes whether anything
// publishes.
watch(
  [narrow, readerOpen],
  () => nextTick(syncActionBar),
  { flush: "post" },
);
onMounted(() => nextTick(syncActionBar));
onBeforeUnmount(() => barObserver?.disconnect());

/* --- The media gallery --------------------------------------------------- */

/** The open media gallery, or null: the entry's media in document order and
 *  the item the reader tapped on. A layer of its own, above the reading
 *  screen, so back and Escape close it before anything underneath. */
const gallery = ref<{ items: ArticleMediaItem[]; index: number } | null>(null);

function openGallery(items: ArticleMediaItem[], index: number) {
  gallery.value = { items, index };
}

/** Dismissing the gallery by any route — the close control, a tap, Escape,
 *  the system back action — drops the layer and returns the keyboard to the
 *  image it was opened from. */
function closeGallery() {
  gallery.value = null;
  paneRef.value?.focusGalleryImage();
}

/* --- System back --------------------------------------------------------- */

/**
 * The layers the back action can close, bottom to top: the drawer first (it
 * sits over the list), the reading screen over that, the media gallery over
 * that, and any blocking dialog on top of everything. The last entry is what
 * back closes first.
 */
const openLayers = computed<string[]>(() => {
  const layers: string[] = [];
  if (narrow.value && drawerOpen.value) layers.push("drawer");
  if (narrow.value && readerOpen.value) layers.push("reader");
  if (gallery.value !== null) layers.push("gallery");
  if (menuRow.value || paneMenu.value) layers.push("menu");
  if (settingsOpen.value || editingFeed.value !== null || refreshLogOpen.value || helpOpen.value) {
    layers.push("dialog");
  }
  return layers;
});

/** Close exactly one layer, topmost first: what the system back action asks. */
function closeTopLayer() {
  if (settingsOpen.value || editingFeed.value !== null || refreshLogOpen.value || helpOpen.value) {
    settingsOpen.value = false;
    editingFeed.value = null;
    refreshLogOpen.value = false;
    helpOpen.value = false;
    return;
  }
  if (menuRow.value || paneMenu.value) {
    menuRow.value = null;
    paneMenu.value = false;
    return;
  }
  if (gallery.value !== null) {
    closeGallery();
    return;
  }
  if (narrow.value && readerOpen.value) {
    readerOpen.value = false;
    return;
  }
  if (narrow.value && drawerOpen.value) drawerOpen.value = false;
}

/** Created during setup so the first history entry can be pushed as soon as a
 *  layer opens; there is nothing to unwind before that. */
let backStack: BackStack | null = null;
/** Releases the handler the Android Activity calls for its back button. */
let releaseBackHandler: (() => void) | null = null;
watch(
  openLayers,
  (layers) => backStack?.sync(layers.length),
  { flush: "post" },
);

function startEdit(feed: Feed) {
  settingsOpen.value = false;
  refreshLogOpen.value = false;
  editingFeed.value = feed;
}

const selectedFeed = computed(() => {
  const entry = selectedEntry.value;
  if (!entry) return null;
  return feeds.value.find((f) => f.id === entry.feed_id) ?? null;
});

/** Display titles by feed id, so list rows can name their feed without a
 *  second request. `Feed.title` is already the custom-or-provided title. */
const feedTitles = computed<Record<number, string>>(() => {
  const titles: Record<number, string> = {};
  for (const feed of feeds.value) titles[feed.id] = feed.title;
  return titles;
});

/** Feed icon data by id, so list rows can show their feed's icon. */
const feedInfo = computed<Record<number, { icon_url: string | null; site_url: string | null; title: string; url: string }>>(() => {
  const info: Record<number, { icon_url: string | null; site_url: string | null; title: string; url: string }> = {};
  for (const feed of feeds.value) {
    info[feed.id] = {
      icon_url: feed.icon_url,
      site_url: feed.site_url,
      title: feed.title,
      url: feed.url,
    };
  }
  return info;
});

/** The label is omitted where the sidebar already shows the same feed. */
const showEntryFeedLabel = computed(() => selection.value.kind !== "feed");

/** Batch marking acts on the rows on screen, so it belongs to lists whose
 *  contents are still to be dealt with: a feed, a folder, or the global unread
 *  view. "All entries" unfiltered is an archive, Starred is a shelf, and a
 *  search is a lookup rather than a queue. */
const batchActionsAvailable = computed(() => {
  const sel = selection.value;
  if (sel.kind === "feed" || sel.kind === "folder") return true;
  if (sel.kind === "search") return false;
  return sel.kind === "all" && view.value === "unread";
});

/** The view the list is actually showing. The filter applies to whatever is
 *  selected; only the starred shelf and a search are above it. */
function activeView(): EntryView {
  const kind = selection.value.kind;
  if (kind === "starred" || kind === "search") return "all";
  return view.value;
}

const displayView = computed<EntryView>(() => activeView());

/** The query the list is actually searching, or "" while no search is active —
 * what the list's empty state keys on to tell a no-match apart from an empty
 * library or scope. */
const activeQuery = computed(() =>
  selection.value.kind === "search" ? searchQuery.value.trim() : "",
);

/** The figure the sidebar badges on "All entries": how many entries that row's
 *  list holds under the filter it will open with. Derived from `view` rather
 *  than `activeView()` on purpose — the Starred view keeps the filter `view`
 *  holds without using it, and returning to "All entries" resumes that filter.
 *  Both figures arrive in one `entry_counts` reply, so switching filters never
 *  costs a round trip or leaves the badge disagreeing with the list's total. */
const allBadgeCount = computed(() =>
  view.value === "unread"
    ? counts.value.unread_entries
    : counts.value.all_entries,
);

/** Rows the reader has loaded so far. */
const viewedCount = computed(() => entries.value.length);

/**
 * Unread entries left in the current selection, for the reading screen's
 * header: what the list behind the screen still holds.
 *
 * Read from the same figures the sidebar badges use, so the number the reader
 * saw before opening an entry is the number the screen reports — an entry that
 * was just marked read is already gone from it, because every write of read
 * state refreshes these counts. `null` where the selection has no unread
 * concept (the Starred shelf, which never filters on read state) so the bar
 * shows nothing rather than a misleading zero.
 */
const selectionUnread = computed<number | null>(() => {
  const sel = selection.value;
  switch (sel.kind) {
    case "all":
      return counts.value.unread_entries;
    case "feed":
      return feeds.value.find((f) => f.id === sel.id)?.unread_count ?? 0;
    case "folder":
      return folders.value.find((f) => f.id === sel.id)?.unread_count ?? 0;
    case "starred":
    case "search":
      return null;
  }
});

function scopeOf(sel: Selection): EntryScope {
  switch (sel.kind) {
    case "all":
      return { kind: "all" };
    case "starred":
      return { kind: "starred" };
    case "folder":
      return { kind: "folder", id: sel.id };
    case "feed":
      return { kind: "feed", id: sel.id };
    case "search":
      // The text the reader sees is the query that is searched; whitespace-only
      // is "not searching", which the lifecycle never sends.
      return { kind: "search", query: searchQuery.value.trim() };
  }
}

async function refreshCounts() {
  const [feedList, folderList, global] = await Promise.all([
    listFeeds(),
    listFolders(),
    entryCounts(),
  ]);
  feeds.value = feedList;
  folders.value = folderList;
  counts.value = global;
}

/** Ask the backend for rows starting at `start`, newest first. */
async function fetchRows(
  start: Cursor | null,
  limit: number,
): Promise<EntryListItem[]> {
  return listEntries(activeView(), scopeOf(selection.value), start, limit);
}

/** Ask the backend for rows from `from` onward, that row included — the query
 *  that re-reads the window the reader already has. */
async function fetchRowsFrom(
  from: Cursor,
  limit: number,
): Promise<EntryListItem[]> {
  return listWindowFrom(activeView(), scopeOf(selection.value), from, limit);
}

function cursorOf(row: EntryListItem): Cursor {
  return { sort: row.sort_key, id: row.id };
}

function cursorOfLast(rows: EntryListItem[]): Cursor | null {
  const last = rows[rows.length - 1];
  return last ? { sort: last.sort_key, id: last.id } : null;
}

/** Bumped whenever the list is reset. In-flight responses from the previous
 *  selection are discarded instead of appended — otherwise a fast scope
 *  change would leave rows from the old selection in the new list. */
let generation = 0;

/** Read the rows the reader has loaded, from the newest row down, in one
 *  round trip. Rows are body-free, so even a deep load stays cheap. */
async function fetchWindow(depth: number): Promise<void> {
  const gen = generation;
  const rows = await fetchRows(null, depth);
  if (gen !== generation) return;
  const items = rows.slice(0, depth);
  entries.value = items;
  // One row beyond the window: `hasMore` then costs no extra COUNT.
  hasMore.value = rows.length > depth;
  after.value = cursorOfLast(items);
  // Starting from the newest row is what answers "is anything newer than the
  // window?" — with this load, no.
  newerPending = false;
  total.value = await countEntries(activeView(), scopeOf(selection.value));
}

/**
 * Re-read the window the reader has, starting at its own first row.
 *
 * The counterpart of `fetchWindow`, for a reload while the reader is away from
 * the top of the list. Reading from the newest row instead would prepend every
 * entry stored since they scrolled away: rows they cannot see, sitting inside
 * the loaded window where a batch mark would reach them, and pushing what they
 * are reading down under a scroll position that does not move. This query
 * starts at the window's own boundary, so membership, order, and the reader's
 * place are all preserved — and a boundary row the view no longer matches
 * leaves it, exactly as it would have before.
 *
 * What it cannot say is whether anything newer exists: it never looks above
 * the boundary. That is what `newerPending` is for — the trip back to the top
 * of the list finds out.
 */
async function fetchWindowAnchored(depth: number): Promise<void> {
  const gen = generation;
  const rows = await fetchRowsFrom(cursorOf(entries.value[0]), depth);
  if (gen !== generation) return;
  const items = rows.slice(0, depth);
  entries.value = items;
  hasMore.value = rows.length > depth;
  after.value = cursorOfLast(items);
  newerPending = true;
  total.value = await countEntries(activeView(), scopeOf(selection.value));
}

/**
 * Load what arrived above the window, now that the reader is back at the top
 * of it to look at it.
 *
 * Pages down from the newest row until a batch reaches a row the list already
 * holds: stopping on a count instead would leave whatever sits between the
 * last batch and the window as a hole, and stopping on the first batch would
 * do the same for any arrival past one batch. Every response carries one row
 * beyond the page so `hasMore` costs no extra count — that row belongs to the
 * *next* page and must be dropped here, or the row just below the window
 * arrives at the top of it instead of staying where it is. Batches arrive
 * newest first and the window is below all of them, so what they hold is
 * collected in fetch order and inserted in one piece at the top — inserted as
 * it is fetched, the second batch would land above the first. The rows are
 * prepended, so the window only ever grows: nothing the reader had loaded is
 * dropped, and nothing arrives anywhere except under their eyes.
 */
async function loadNewerRows(): Promise<void> {
  if (!newerPending || loadingNewer || entries.value.length === 0) return;
  loadingNewer = true;
  const gen = generation;
  let cursor: Cursor | null = null;
  let newer: EntryListItem[] = [];
  try {
    for (;;) {
      const rows = await fetchRows(cursor, PAGE_SIZE);
      if (gen !== generation) return;
      const batch = rows.slice(0, PAGE_SIZE);
      const held = new Set([...newer, ...entries.value].map((row) => row.id));
      const fresh = batch.filter((row) => !held.has(row.id));
      // Done when the batch reaches a row the list holds, or when there is
      // nothing beyond it: the window is either bridged or gone.
      const bridged =
        rows.length <= PAGE_SIZE || batch.some((row) => held.has(row.id));
      newer = [...newer, ...fresh];
      if (bridged || fresh.length === 0) {
        if (newer.length > 0) {
          entries.value = [...newer, ...entries.value];
          // The rows' indices moved; what the cursor points at did not.
          trackCursor();
        }
        newerPending = false;
        return;
      }
      cursor = cursorOfLast(batch);
    }
  } catch (e) {
    loadError.value = String(e);
  } finally {
    loadingNewer = false;
  }
}

/** Load the first batch and clear everything else. */
async function loadFirstBatch(): Promise<void> {
  entries.value = [];
  after.value = null;
  hasMore.value = false;
  await fetchWindow(PAGE_SIZE);
}

/** Load the current window in place. Every refresh path calls this, so a
 *  refresh can never move the reader off what they had loaded.
 *
 *  The public entry point below wraps this with the translation cycle, and
 *  the cycle's second pass must come back here rather than through itself. */
async function reloadRows() {
  try {
    await refreshCounts();
    // A deleted folder must not leave a dangling selection behind.
    const sel = selection.value;
    if (sel.kind === "folder" && !folders.value.some((f) => f.id === sel.id)) {
      selection.value = { kind: "all" };
    }
    if (entries.value.length === 0) {
      await loadFirstBatch();
    } else if (listRef.value?.atTop() ?? true) {
      // At the top of the list, a refresh is the reader asking for what
      // arrived: the newest window is exactly that, and nothing they were
      // reading is below the fold.
      await fetchWindow(Math.max(entries.value.length, PAGE_SIZE));
    } else {
      // Away from the top, the newest window is not what they asked for: it
      // would arrive above them, unseen, and move everything they are reading.
      await fetchWindowAnchored(entries.value.length);
    }
    // The open entry is a separate object from the list rows, so whatever
    // triggered this reload may have changed it (a whole-feed batch mark from
    // the sidebar, a refresh, or its feed being removed). Re-read that one row
    // rather than letting the reading pane's toggle go stale.
    trackCursor();
    if (selectedEntryId.value !== null) {
      const id = selectedEntryId.value;
      const full = await getEntry(id);
      if (selectedEntryId.value === id) {
        selectedEntry.value = full;
        if (full === null) {
          // The entry no longer exists (its feed was removed): the cursor
          // stands in at the position it held, and the pane loads that row.
          replaceVanishedCursor();
          const replacement = selectedEntryId.value;
          if (replacement !== null) {
            selectedEntry.value = await getEntry(replacement);
          }
        }
      }
    }
    loadError.value = null;
  } catch (e) {
    loadError.value = String(e);
  }
}

/** The last configuration error the translation queue reported, shown until
 *  dismissed. The same message is not re-shown on every reload — dismissing
 *  it sticks until the message changes — so a broken provider surfaces once
 *  instead of chasing the reader around. */
/** The one in-flight full-text fetch, if any: only one runs at a time, so
 *  both menus can show the same unavailable "Fetching full text…" item and
 *  the notice speaks for the single request. */
const fullTextPending = ref(false);

/** The full-text fetch notice, or null. A fresh object per state change, so a
 *  later success gets the full linger window instead of the previous one's
 *  remainder. */
const fullTextNotice = ref<{
  kind: "running" | "success" | "failure";
  message: string;
} | null>(null);

/** Fetch one entry's full text from its article page. The command updates the
 *  stored override and returns the effective entry; when that entry is the one
 *  open in the reading pane, the pane switches to the fetched body without a
 *  second query. Failures leave the entry and list untouched and keep their
 *  reason on screen until dismissed. */
async function runFullTextFetch(entryId: number) {
  if (fullTextPending.value) return;
  fullTextPending.value = true;
  fullTextNotice.value = { kind: "running", message: "Fetching full text…" };
  try {
    const updated = await fetchFullText(entryId);
    if (selectedEntryId.value === entryId) selectedEntry.value = updated;
    fullTextNotice.value = { kind: "success", message: "Full text fetched" };
  } catch (e) {
    fullTextNotice.value = { kind: "failure", message: String(e) };
  } finally {
    fullTextPending.value = false;
  }
}

const translationNotice = ref<string | null>(null);
let lastTranslationError: string | null = null;

/** Show what a batch wrote where it already is.
 *
 *  A translation changes text, never membership, order, counts, or read
 *  state, so re-reading the list to pick it up would buy nothing and cost a
 *  lot: `reloadRows` re-anchors the loaded window on the newest row, which
 *  prepends rows the reader has not seen (a batch mark would then sweep
 *  them), drops the tail of a deep list, and moves everything under a fixed
 *  scroll position. Merging the reported rows instead keeps every loaded row
 *  the object it was — untouched rows are not even re-rendered — so the only
 *  thing that changes on screen is the text itself. */
function applyTranslationWrites(writes: TranslationWrite[]): void {
  if (writes.length === 0) return;
  const byId = new Map(writes.map((w) => [w.id, w]));
  entries.value = entries.value.map((row) => {
    const write = byId.get(row.id);
    return write
      ? { ...row, title_zh: write.title_zh, excerpt_zh: write.excerpt_zh }
      : row;
  });
  const openId = selectedEntryId.value;
  const openWrite = openId === null ? undefined : byId.get(openId);
  if (openWrite && selectedEntry.value !== null) {
    selectedEntry.value = {
      ...selectedEntry.value,
      title_zh: openWrite.title_zh,
      excerpt_zh: openWrite.excerpt_zh,
    };
  }
}

/** The ids the translation queue may work on: the rows the list has loaded —
 *  the whole loaded window, not the part of it in the viewport — plus the entry
 *  open in the reading pane, which heads its article with a translation block.
 *  Scope and view are already reflected in what was loaded, so whatever list is
 *  on screen (a feed, a folder, Starred, all unread) needs no further filter
 *  here, and the queue never reaches an entry the reader cannot see. */
function translationIds(): number[] {
  const ids = entries.value.map((row) => row.id);
  const open = selectedEntryId.value;
  if (open !== null && !ids.includes(open)) ids.push(open);
  return ids;
}

/** How many consecutive rounds that wrote nothing are tolerated before the
 *  cycle gives up, and how long it pauses between them. A refused round, a
 *  timeout, and a model that answers with the wrong keys all report "nothing
 *  written" with `pending` still true; a rate limit clears in seconds, so a
 *  short pause usually settles it, and a bounded count keeps a broken provider
 *  from holding the cycle open — the next load starts over anyway. */
const MAX_FAILED_ROUNDS = 3;
const FAILED_ROUND_PAUSE_MS = 3000;

function pause(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

/** One cycle at a time. A reload that lands while a cycle is running is
 *  turned away and re-asked when this one finishes, rather than starting a
 *  second drain that would race this one for the same queue. */
let cycling = false;

/** Let the translation queue catch up with what the list just loaded.
 *
 *  State-driven, so calling this after every load is safe: with nothing
 *  pending the command is one query and reports nothing, and what it does
 *  report is merged into the rows already on screen — which is what flips
 *  fresh rows from their originals to Chinese without the reader acting and
 *  without the list moving under them.
 *
 *  The queue is bounded to the rows the list has loaded (`translationIds`),
 *  taken fresh on every round so a page appended mid-cycle joins in. With no
 *  rows loaded there is nothing to translate and nothing to ask, and `pending`
 *  now describes that set alone.
 *
 *  It keeps asking while the backend says work is waiting among those rows: a
 *  batch carries `BATCH_SIZE` entries (five on the Rust side, what providers
 *  answer reliably inside the fetch timeout), so a loaded window of fifty needs
 *  ten rounds. Each round that wrote something consumed at least one of the
 *  rows the set holds, so a set of n rows cannot need more than n such rounds —
 *  that is the cap, and it only ever bites past every row of a long-scrolled
 *  list. An empty round on its own says nothing: `pending` is what separates a
 *  finished queue from a round that failed. */
async function runTranslationCycle() {
  if (cycling) return;
  cycling = true;
  let rerun = false;
  let failed = 0;
  let wrote = 0;
  try {
    for (;;) {
      const ids = translationIds();
      // Nothing loaded and nothing open: no list, so no work for the queue.
      if (ids.length === 0) break;
      if (wrote >= Math.max(1, ids.length)) break;
      const gen = generation;
      const outcome = await translateBatch(ids);
      // The reader moved to another selection or view while this was in
      // flight: what is on screen now is a different list, and its own cycle
      // was the one turned away above.
      if (gen !== generation) {
        rerun = true;
        break;
      }
      if (outcome.written.length > 0) {
        failed = 0;
        wrote += 1;
        applyTranslationWrites(outcome.written);
        if (!outcome.pending) break; // this round finished the loaded rows
        continue;
      }
      if (!outcome.pending) break; // nothing eligible, nothing to retry
      // Work is waiting and nothing came back: a failure, not a finish.
      failed += 1;
      if (failed >= MAX_FAILED_ROUNDS) break;
      await pause(FAILED_ROUND_PAUSE_MS);
      if (generation !== gen) {
        rerun = true;
        break;
      }
    }
  } catch (e) {
    // Configuration-class: retrying it here would spin on the same 4xx, so
    // the entries stay candidates and the message is reported once.
    const message = String(e);
    if (message !== lastTranslationError) {
      lastTranslationError = message;
      translationNotice.value = message;
    }
  } finally {
    cycling = false;
  }
  if (rerun) void runTranslationCycle();
}

/** Reload the list, then let the translation queue catch up. */
async function reload() {
  await reloadRows();
  await runTranslationCycle();
}

/** Any change of view or scope starts over from the newest batch. */
function startOver() {
  // Whatever the cursor did before this keypress belongs to the list that is
  // about to be replaced; write it before that list is gone.
  void flushBurst();
  generation += 1;
  entries.value = [];
  after.value = null;
  hasMore.value = false;
  pendingAdvance = 0;
  void reload();
}

/** Append the next batch. The scroll sentinel asks; this decides. */
async function loadMore() {
  if (!hasMore.value || loadingMore.value || entries.value.length === 0) {
    // Nothing will be appended, so a pending carry-over has nothing to land on.
    pendingAdvance = 0;
    return;
  }
  const gen = generation;
  loadingMore.value = true;
  try {
    const rows = await fetchRows(after.value, PAGE_SIZE);
    // The reader changed scope or view while this batch was in flight.
    if (gen !== generation) return;
    const items = rows.slice(0, PAGE_SIZE);
    if (items.length === 0) {
      // Everything after the cursor was deleted: stop rather than spin.
      hasMore.value = false;
      pendingAdvance = 0;
    } else {
      entries.value.push(...items);
      after.value = cursorOfLast(items);
      hasMore.value = rows.length > PAGE_SIZE;
      trackCursor();
      // A move that walked off the old last row continues here.
      settleAdvance();
      // The page just became part of the loaded list, so it is now the
      // translation queue's work: ask without waiting for a refresh.
      void runTranslationCycle();
    }
    loadError.value = null;
  } catch (e) {
    loadError.value = String(e);
  } finally {
    loadingMore.value = false;
  }
}

function select(sel: Selection) {
  // Any explicit selection ends an active search: the query is cleared rather
  // than left behind for the next time the row opens.
  endSearchState();
  searchReturn = null;
  // Every selection other than Starred is a place the Starred control can come
  // back to; Starred itself is never remembered as one.
  if (sel.kind !== "starred") previousSelection.value = sel;
  selection.value = sel;
  selectedEntryId.value = null;
  selectedEntry.value = null;
  lastCursorIndex.value = 0;
  // On a phone the list is the only thing on screen after a selection; the
  // drawer that made the selection gets out of the way.
  closeDrawer();
  readerOpen.value = false;
  startOver();
}

function setView(v: EntryView) {
  // The starred view and a search have no unread filter, so filter changes
  // there are ignored (the toggle is not offered there either).
  if (selection.value.kind === "starred" || selection.value.kind === "search") {
    return;
  }
  // The filter belongs to the list, not to the global views: choosing All
  // inside a feed keeps that feed selected. The choice carries over to the
  // next selection, so browsing a feed's archive does not reset on every hop.
  view.value = v;
  startOver();
}

/** The selection the Starred control returns to, checked against what the
 *  library still holds: a feed or folder removed while the Starred view was
 *  open cannot be listed, so the reader lands on "All entries" rather than on
 *  an empty list. The same check `reload()` performs for a vanished folder. */
function rememberedSelection(): Selection {
  return validSelection(previousSelection.value);
}

/** A remembered selection checked against what the library still holds. Also
 *  what ending a search returns to, with the selection captured before the
 *  search began — Starred included. */
function validSelection(prev: Selection | null): Selection {
  if (prev === null || prev.kind === "search") return { kind: "all" };
  switch (prev.kind) {
    case "feed":
      return feeds.value.some((f) => f.id === prev.id) ? prev : { kind: "all" };
    case "folder":
      return folders.value.some((f) => f.id === prev.id) ? prev : { kind: "all" };
    default:
      return prev;
  }
}

/* --- Search --------------------------------------------------------------- */

/**
 * Put the list into search mode, remembering the selection to return to.
 *
 * Not through `select()`: entering a search must leave the Starred control's
 * return target (`previousSelection`) alone, and the search is abandoned the
 * moment a real selection is made — so what it returns to lives in
 * `searchReturn`, which unlike `previousSelection` may be Starred.
 */
function enterSearch() {
  if (selection.value.kind === "search") return;
  searchReturn = selection.value;
  selection.value = { kind: "search" };
  selectedEntryId.value = null;
  selectedEntry.value = null;
  lastCursorIndex.value = 0;
  closeDrawer();
  readerOpen.value = false;
}

/** Forget everything the search row and the search selection hold. Does not
 *  touch the entries: callers either start the list over themselves or are
 *  already inside `select()`, which does. */
function endSearchState() {
  if (searchTimer !== null) {
    clearTimeout(searchTimer);
    searchTimer = null;
  }
  // Any reply from a feed lookup still in flight belongs to a query that is
  // no longer active.
  searchGeneration += 1;
  searchOpen.value = false;
  searchQuery.value = "";
  feedMatches.value = [];
}

/** Return the list to where it was before the search began. */
function leaveSearchSelection() {
  if (selection.value.kind !== "search") return;
  const back = validSelection(searchReturn);
  searchReturn = null;
  selection.value = back;
  selectedEntryId.value = null;
  selectedEntry.value = null;
  lastCursorIndex.value = 0;
  startOver();
}

/** The header's search control: opens the query row, or closes it and ends the
 *  search. */
function toggleSearch() {
  if (searchOpen.value) {
    clearSearch();
    return;
  }
  searchOpen.value = true;
}

/** The query text changed (a keystroke): apply it once typing settles. */
function onSearchQuery(text: string) {
  searchQuery.value = text;
  if (searchTimer !== null) clearTimeout(searchTimer);
  searchTimer = setTimeout(() => {
    searchTimer = null;
    applySearch();
  }, SEARCH_DEBOUNCE_MS);
}

/** The query row's clear control (and Escape in it, and the toggle while open):
 *  ends the search, closes the row and returns to the remembered list. */
function clearSearch() {
  endSearchState();
  leaveSearchSelection();
}

/** Choosing a subscription match: the search ends and its feed is selected. */
function selectFeedMatch(feedId: number) {
  select({ kind: "feed", id: feedId });
}

/**
 * Apply the query text as it currently stands: the selection enters search the
 * first time a term exists, unread-filter-free results replace the list, and
 * the matching subscriptions load alongside them. A whitespace-only query is
 * not a search: it returns to the remembered list and asks the backend
 * nothing.
 */
function applySearch() {
  const query = searchQuery.value.trim();
  // Bump first: this also invalidates any feed lookup still in flight from
  // the previous query.
  searchGeneration += 1;
  const gen = searchGeneration;
  if (query === "") {
    feedMatches.value = [];
    if (selection.value.kind === "search") {
      leaveSearchSelection();
    }
    return;
  }
  enterSearch();
  void searchFeeds(query)
    .then((matches) => {
      if (gen !== searchGeneration) return;
      feedMatches.value = matches;
    })
    .catch(() => {
      if (gen !== searchGeneration) return;
      feedMatches.value = [];
    });
  startOver();
}

/** One activation either way: into the Starred view, or back to the list the
 *  reader came from, with the filter that list had. `select()` starts the list
 *  over, so returning drops rows loaded from the other list. */
function toggleStarredView() {
  select(
    selection.value.kind === "starred"
      ? rememberedSelection()
      : { kind: "starred" },
  );
}

/** What the Starred control's accessible name offers while it would return —
 *  null whenever the control is not in the Starred view. */
const starredReturnLabel = computed<string | null>(() => {
  if (selection.value.kind !== "starred") return null;
  const target = rememberedSelection();
  switch (target.kind) {
    case "feed":
      return feeds.value.find((f) => f.id === target.id)?.title ?? "All entries";
    case "folder":
      return folders.value.find((f) => f.id === target.id)?.name ?? "All entries";
    default:
      return "All entries";
  }
});

async function selectEntry(item: EntryListItem) {
  selectedEntryId.value = item.id;
  // Never leave the previous article on screen under a new title.
  selectedEntry.value = null;
  openReader();
  try {
    const full = await getEntry(item.id);
    // A newer selection, or a cleared pane, already moved on.
    if (selectedEntryId.value !== item.id) return;
    selectedEntry.value = full;
    if (full === null) {
      // The entry is gone (its feed was removed).
      selectedEntryId.value = null;
      return;
    }
    if (!full.is_read) await applyRead(full, true);
  } catch (e) {
    loadError.value = String(e);
  }
}

/** The list row and the open entry are two separate objects after pagination;
 *  every state change goes through here so the two cannot drift apart. */
function patchEntry(
  id: number,
  patch: { is_read?: boolean; is_starred?: boolean },
) {
  const row = entries.value.find((e) => e.id === id);
  if (row) Object.assign(row, patch);
  if (selectedEntry.value?.id === id) Object.assign(selectedEntry.value, patch);
}

async function applyRead(entry: { id: number }, isRead: boolean) {
  try {
    await setRead(entry.id, isRead);
    patchEntry(entry.id, { is_read: isRead });
    // Refresh counts in the sidebar without resetting selection.
    await refreshCounts();
  } catch (e) {
    loadError.value = String(e);
  }
}

/** The reading pane's star control: the open entry, which is a separate object
 *  from its list row. */
function toggleStarOpenEntry() {
  const entry = selectedEntry.value;
  if (entry) void toggleStar(entry);
}

/** A horizontal swipe in the reading pane is a cursor move, so it inherits
 *  marking-on-open, the coalesced write, and paging past the loaded rows. */
function stepEntry(delta: number) {
  void stepCursor(delta);
}

/** Whether the open entry has neighbours, for the reading screen's indication
 *  of what a swipe would do. `hasMore` counts as a next entry: swiping there
 *  loads the batch that holds it. */
const hasPreviousEntry = computed(() => cursorIndex() > 0);
const hasNextEntry = computed(() => {
  const index = cursorIndex();
  if (index < 0) return false;
  return index < entries.value.length - 1 || hasMore.value;
});

function toggleRead() {
  const entry = selectedEntry.value;
  if (entry) void applyRead(entry, !entry.is_read);
}

/**
 * Mark rows read without touching the loaded rows.
 *
 * The difference from `applyBatchRead` is the point: the list's batch action
 * refills an unread list, while these rows were marked because the cursor moved
 * onto them. Resetting here would move the list under the cursor on every
 * keystroke.
 */
async function applyReadSilently(ids: number[]) {
  if (ids.length === 0) return;
  try {
    await markReadMany(ids);
    for (const id of ids) patchEntry(id, { is_read: true });
    await refreshCounts();
  } catch (e) {
    loadError.value = String(e);
  }
}

function markRenderedRead() {
  void applyBatchRead(
    entries.value.filter((e) => !e.is_read).map((e) => e.id),
    true,
  );
}

/** Mark the unread rows above `index`, excluding that row: the list only
 *  appends downwards, so everything above a loaded row is loaded too. */
function markAboveRead(index: number) {
  void applyBatchRead(
    entries.value
      .slice(0, index)
      .filter((e) => !e.is_read)
      .map((e) => e.id),
    // The rows below the action keep the page populated, so the marked rows
    // simply stay where they are, rendered as read, instead of being refilled
    // away — which would cost the reader their scroll position.
    false,
  );
}

/**
 * The batch mark that can still be taken back, and the timer that retires the
 * offer. One slot, deliberately: a second batch replaces the first rather than
 * stacking, because a three-second window cannot realistically hold two.
 */
const pendingUndo = ref<{ ids: number[] } | null>(null);
let undoTimer: ReturnType<typeof setTimeout> | null = null;

/**
 * The `y` key, doing exactly what the entry list's sync control does: the same
 * module runs the cycle and the same notice reports it. A key that started a
 * network request the reader was not told about would be worse than no key.
 */
async function runSyncFromKeyboard() {
  const attempt = await startSync();
  if (attempt === null) return;
  syncReport.value = attempt.status;
  if (attempt.applied) await reload();
}

/**
 * What the last sync activated from the entry list did.
 *
 * The reader asked from the list, so the answer appears there rather than
 * behind the Settings dialog they did not open. One slot, like the undo offer:
 * a second sync replaces the first, since both are the same question asked
 * twice.
 *
 * What becomes of it is the notice's own business, not this slot's: a report
 * that did not fail retires by itself, a failure waits for the reader, and both
 * are decided in the component so that either reporter can just assign here.
 */
const syncReport = ref<SyncStatus | null>(null);

function retireUndo() {
  if (undoTimer !== null) {
    clearTimeout(undoTimer);
    undoTimer = null;
  }
  pendingUndo.value = null;
}

function armUndo(ids: number[]) {
  retireUndo();
  pendingUndo.value = { ids: [...ids] };
  undoTimer = setTimeout(() => {
    undoTimer = null;
    pendingUndo.value = null;
  }, UNDO_WINDOW_MS);
}

/**
 * Take back the last batch mark.
 *
 * Only the entries that batch recorded are written, so anything marked or
 * unmarked by another path in the meantime keeps its state. Whether the list
 * needs refilling is answered by where the rows are now: a batch whose rows
 * are still listed (the row action, or the list action in a list that shows
 * read entries) is taken back in place, and the reader keeps their place. A
 * batch whose rows have left the page — the list action in an unread list —
 * cannot be shown by patching alone, so the list is refilled, which costs the
 * scroll position and shows the reader what came back.
 */
async function undoBatchRead() {
  const pending = pendingUndo.value;
  if (!pending) return;
  retireUndo();
  try {
    await Promise.all(pending.ids.map((id) => setRead(id, false)));
    for (const id of pending.ids) patchEntry(id, { is_read: false });
    const rowsLeft = pending.ids.some(
      (id) => !entries.value.some((e) => e.id === id),
    );
    if (activeView() === "unread" && rowsLeft) {
      startOver();
      return;
    }
    // The rows never left, so the unread total they rejoin is counted back
    // here rather than by a refetch.
    if (activeView() === "unread") total.value += pending.ids.length;
    await refreshCounts();
  } catch (e) {
    loadError.value = String(e);
  }
}

async function applyBatchRead(ids: number[], refill: boolean) {
  if (ids.length === 0) return;
  try {
    await markReadMany(ids);
    // The client knows exactly which rows it marked, so no refetch is needed
    // for the rows or the open entry.
    for (const id of ids) patchEntry(id, { is_read: true });
    if (refill && activeView() === "unread") {
      // Every rendered row just left the list; refill the page from the newest
      // batch so the reader never has to scroll to reach the next page.
      startOver();
    } else if (activeView() === "unread") {
      // The rows stayed, so nothing refetches the unread total they just left.
      total.value -= ids.length;
    }
    await refreshCounts();
    // Armed last, so the offer appears only once the write has landed.
    armUndo(ids);
  } catch (e) {
    loadError.value = String(e);
  }
}

/** Star anything with a star and an id — a list row or the open entry. */
async function toggleStar(entry: { id: number; is_starred: boolean }) {
  try {
    const next = !entry.is_starred;
    await setStarred(entry.id, next);
    patchEntry(entry.id, { is_starred: next });
    // The Starred view counts stars, and nothing refetches that total when the
    // row stays put: the count moves with the toggle itself.
    if (selection.value.kind === "starred") {
      total.value += next ? 1 : -1;
    }
    // Starring changes the Starred badge, so counts refresh here too.
    await refreshCounts();
  } catch (e) {
    loadError.value = String(e);
  }
}

/* --- Refresh -------------------------------------------------------------- */

/** How often the schedule looks for feeds whose content has gone stale. Two
 *  ticks per shortest interval (a minute), so a due feed is picked up within one
 *  tick rather than a whole interval late. A tick with nothing due sends no
 *  request. */
const AUTO_TICK_MS = 30_000;

/** The saved setting. Defaults match the backend's, so a library that has
 *  never saved one behaves like a fresh install. */
const refreshSettings = ref<RefreshSettings>({
  enabled: false,
});

/** Whether a finished run reports with a system notification. Device-local,
 *  default off — the icon badge and the sidebar counts are the report unless
 *  the reader opts in from the Settings dialog, which also updates this ref
 *  when it saves. */
const refreshNotification = ref(false);

/** How long a manual run must last before its in-flight indication shows, so
 *  a refresh that settles almost immediately does not flash a spinner. */
const REFRESH_INDICATOR_DELAY_MS = 400;

/** The pull gesture's own acknowledgement: true from release until the run it
 *  asked for settles, or (when it started none) until its short bounded answer
 *  ends. */
const pullAck = ref(false);
let pullAckTimer: ReturnType<typeof setTimeout> | null = null;

function clearPullAckTimer() {
  if (pullAckTimer !== null) {
    clearTimeout(pullAckTimer);
    pullAckTimer = null;
  }
}

/** True between a fresh run's start and its settle. */
const runInFlight = ref(false);
/** True when the run in flight was started or joined by a manual trigger. */
const runManual = ref(false);

/** A manual run in flight: what the controls' in-flight indication follows. */
const manualRunning = computed(() => runInFlight.value && runManual.value);

/** The delayed in-flight indication: true only once a manual run has been
 *  running long enough for the reader to notice it. */
const indicatorOn = ref(false);
let indicatorTimer: ReturnType<typeof setTimeout> | null = null;

function clearIndicatorTimer() {
  if (indicatorTimer !== null) {
    clearTimeout(indicatorTimer);
    indicatorTimer = null;
  }
}

/** Arm the delayed in-flight indication for a manual run, and take it down at
 *  once when the run settles first. */
function syncIndicator(running: boolean) {
  if (!running) {
    clearIndicatorTimer();
    indicatorOn.value = false;
    return;
  }
  if (indicatorOn.value || indicatorTimer !== null) return;
  indicatorTimer = setTimeout(() => {
    indicatorTimer = null;
    if (manualRunning.value) indicatorOn.value = true;
  }, REFRESH_INDICATOR_DELAY_MS);
}

watch(manualRunning, (running) => syncIndicator(running));

/** The transient completion notice of the last manual run, or null. A fresh
 *  object per notice, so an identical count still restarts the window. */
const refreshNotice = ref<{ added: number } | null>(null);

function showRefreshNotice(added: number) {
  refreshNotice.value = { added };
}

/** A due-eligible check is resolving or running: the schedule and the
 *  foreground return must not both start one. */
let dueCheckRunning = false;

/** When the automatic check last ran, for the Settings dialog to report. */
const lastCheckAt = ref<string | null>(null);

/** Per-run state, reset by `onRunStart`. Only the first arrival of a run may
 *  merge rows into the list on its own; `runAdded` is what the completion
 *  notification reports. */
let listMerged = false;
let runAdded = 0;

/** Counts are re-read behind a trailing timer so a burst of finishes costs one
 *  round trip rather than three per feed; a refresh asked for while one is in
 *  flight is remembered and run once more when it lands. */
const COUNT_REFRESH_MS = 200;
let countTimer: ReturnType<typeof setTimeout> | null = null;
let countRefreshInFlight = false;
let countRefreshAgain = false;

function clearRefreshTimers() {
  if (countTimer !== null) {
    clearTimeout(countTimer);
    countTimer = null;
  }
  clearPullAckTimer();
  clearIndicatorTimer();
}

function scheduleCountRefresh() {
  if (countTimer !== null) return;
  countTimer = setTimeout(() => {
    countTimer = null;
    void runCountRefresh();
  }, COUNT_REFRESH_MS);
}

async function runCountRefresh() {
  if (countRefreshInFlight) {
    countRefreshAgain = true;
    return;
  }
  countRefreshInFlight = true;
  try {
    await refreshCounts();
    total.value = await countEntries(activeView(), scopeOf(selection.value));
  } catch (e) {
    loadError.value = String(e);
  } finally {
    countRefreshInFlight = false;
    if (countRefreshAgain) {
      countRefreshAgain = false;
      void runCountRefresh();
    }
  }
}

/** Whether the reading pane is showing an entry right now: on the wide layout
 *  a non-null selection is an article beside the list, on the narrow one only
 *  the open reading screen is. A list shown with a cursor on it is not reading. */
function readerShowingEntry(): boolean {
  if (selectedEntryId.value === null) return false;
  return narrow.value ? readerOpen.value : true;
}

/** Whether the list can take new rows without moving what the reader is on:
 *  no open article, and the list sitting at its top. */
function listFreeAtTop(): boolean {
  if (entries.value.length === 0) return true;
  if (readerShowingEntry()) return false;
  return listRef.value?.atTop() ?? true;
}

/** Merge rows that arrived above the loaded window, then let translations
 *  catch up. `loadNewerRows` keeps every loaded row and inserts in one piece. */
async function mergePendingRows(): Promise<void> {
  await loadNewerRows();
  await runTranslationCycle();
}

/** Flush pending rows on a reader-asked refresh or when the list is shown at
 *  its top again. Nothing happens away from the top or while an entry is open. */
function flushPendingAtTop() {
  if (!newerPending || entries.value.length === 0) return;
  if (!listFreeAtTop()) return;
  void mergePendingRows();
}

/**
 * One feed finished. Every result refreshes the counts — they carry the new
 * unread figures and the feed's `last_fetched_at`, which the next trigger's
 * gating reads. A result that added entries also queues them above the loaded
 * window; the first such arrival of a run merges them at once when the reader
 * is free at the top of the list, so reading can start without waiting for the
 * rest of the run. Later arrivals only move counts until the reader returns to
 * the top or asks for a refresh.
 */
function handleFeedResult(result: FeedResult) {
  runAdded += result.newEntries;
  scheduleCountRefresh();
  if (!result.ok || result.newEntries === 0) return;
  newerPending = true;
  if (entries.value.length === 0) {
    listMerged = true;
    void loadFirstBatch().then(() => runTranslationCycle());
    return;
  }
  if (listMerged) return;
  listMerged = true;
  if (!listFreeAtTop()) return;
  void mergePendingRows();
}

/**
 * Every trigger reaches this one runner: the list's action, its keystroke, the
 * pull gesture, the schedule, and the foreground return. It is single-flight
 * and de-duplicates per feed, so the triggers cannot multiply the work.
 */
const refreshRunner = createRefreshRunner({
  refreshFeed,
  concurrency: () => (touch.value ? TOUCH_CONCURRENCY : DEFAULT_CONCURRENCY),
  onRunStart: () => {
    listMerged = false;
    runAdded = 0;
    runInFlight.value = true;
    runManual.value = false;
  },
  onFeedResult: (result) => handleFeedResult(result),
  onSettled: () => {
    dueCheckRunning = false;
    // The last arrival's counts may still be waiting behind the coalescing
    // timer; make sure they land.
    scheduleCountRefresh();
    runInFlight.value = false;
    pullAck.value = false;
    clearPullAckTimer();
    // A manual run answers with its completion notice before anything resets
    // the per-run state: the count is the whole run's added entries.
    if (runManual.value) showRefreshNotice(runAdded);
    // The panel is gone, so the notification is the only out-of-window report.
    // "Looking" is measured differently per platform — both readings were taken
    // from the running apps, not assumed:
    //
    // - A desktop window covered by others stays `visible` but loses focus,
    //   so desktop needs `hasFocus()`.
    // - An Android WebView pressed to the background keeps `hasFocus()` true
    //   and reports only `hidden`, and a freshly opened one is `visible` while
    //   still unfocused until the first tap — so Android needs the visibility
    //   and must not read that transient as "away".
    const looking =
      document.visibilityState === "visible" &&
      (isAndroid() || document.hasFocus());
    if (refreshNotification.value && !looking && runAdded > 0) {
      void notifyRefreshComplete(runAdded);
    }
  },
});

/** The targets a selection's refresh covers. Starred is the only scope that
 *  needs the backend: which feeds hold a starred entry is not a list the
 *  frontend has. */
async function targetsFor(sel: Selection): Promise<RefreshTarget[]> {
  const toTarget = (feed: Feed): RefreshTarget => ({
    feedId: feed.id,
    url: feed.url,
    lastFetchedAt: feed.last_fetched_at,
    minIntervalMinutes: feed.min_interval_minutes,
  });
  // A paused subscription takes part in no refresh scope, force included.
  const targetsOf = (list: Feed[]): RefreshTarget[] =>
    list.filter((feed) => !feed.is_paused).map(toTarget);
  switch (sel.kind) {
    case "all":
      return targetsOf(feeds.value);
    case "feed":
      return targetsOf(feeds.value.filter((feed) => feed.id === sel.id));
    case "folder":
      return targetsOf(
        feeds.value.filter((feed) => feed.folder_id === sel.id),
      );
    case "starred": {
      const ids = await starredFeedIds().catch(() => [] as number[]);
      const starred = new Set(ids);
      return targetsOf(feeds.value.filter((feed) => starred.has(feed.id)));
    }
    // A search is a library-wide list, so refreshing it means the whole
    // library: the pull gesture during a search fetches every feed.
    case "search":
      return targetsOf(feeds.value);
  }
}

/**
 * Start a run for a scope.
 *
 * By default only the feeds whose own minimum interval has passed are fetched: a
 * feed fetched ten minutes ago with an hour to wait would only spend the
 * reader's connection. `gate: false` lifts that, and is passed only where the
 * reader asked for it by name — a force item on a row's menu says "this scope,
 * now", while an ordinary refresh says "catch up".
 *
 * `origin` says what asked: a manual trigger (the default) marks the run
 * manual so it shows the in-flight indication and ends with the completion
 * notice; the schedule's automatic check passes `"auto"` and stays silent.
 *
 * Returns whether a run started. A manual trigger that finds nothing due still
 * ends visibly — with the `No new entries` notice — unless a manual run is
 * already in flight, whose own completion notice answers instead.
 */
async function refreshScope(
  sel: Selection,
  options: { gate?: boolean; origin?: "manual" | "auto" } = {},
): Promise<boolean> {
  const origin = options.origin ?? "manual";
  let targets: RefreshTarget[];
  try {
    targets = await targetsFor(sel);
  } catch (e) {
    loadError.value = String(e);
    return false;
  }
  if (options.gate !== false) {
    targets = dueTargets(targets, Date.now());
  }
  if (targets.length === 0) {
    if (origin === "manual" && !manualRunning.value) showRefreshNotice(0);
    return false;
  }
  refreshRunner.start(targets);
  // Set after `start`: a fresh run's `onRunStart` resets the flag inside
  // `start`, and it is this trigger that makes the run manual. Extending an
  // automatic run flips it here, turning that run manual from now on.
  if (origin === "manual") runManual.value = true;
  return true;
}

function doRefreshAll() {
  flushPendingAtTop();
  return refreshScope({ kind: "all" });
}

/** The whole library regardless of its intervals, from the "All entries" row's
 *  force item. Every other route to a bulk refresh stays gated. */
function doForceRefreshAll() {
  flushPendingAtTop();
  return refreshScope({ kind: "all" }, { gate: false });
}

/** A subscription's own refresh, from its row menu: the menu offers both, and
 *  only the force item lifts the feed's minimum interval. */
function doRefreshOne(feedId: number, force: boolean) {
  flushPendingAtTop();
  return refreshScope(
    { kind: "feed", id: feedId },
    force ? { gate: false } : {},
  );
}

function doRefreshFolder(folderId: number, force: boolean) {
  flushPendingAtTop();
  return refreshScope(
    { kind: "folder", id: folderId },
    force ? { gate: false } : {},
  );
}

/** How long a pull that starts no run still shows its own answer. */
const PULL_ACK_MS = 600;

/** The pull gesture: refresh what the list is showing. Its gap stays open
 *  while the run it asked for is in flight; a pull that starts no run is
 *  answered briefly, beside the `No new entries` notice. */
async function refreshCurrentList() {
  clearPullAckTimer();
  pullAck.value = true;
  flushPendingAtTop();
  await refreshScope(selection.value);
  // A pull that started or joined a manual run keeps `pullAck` until that run
  // settles (`onSettled` clears it). When it started none, the gesture's own
  // brief answer ends it.
  if (!manualRunning.value) {
    pullAckTimer = setTimeout(() => {
      pullAckTimer = null;
      pullAck.value = false;
    }, PULL_ACK_MS);
  }
}

function onFeedSaved() {
  editingFeed.value = null;
  void reload();
}

/**
 * Remove a subscription, from either surface that offers it: the sidebar's feed
 * menu and an entry row's actions menu.
 *
 * The confirmation lives here rather than with either menu because the guard
 * belongs to the destructive call, not to one of the ways of reaching it — and
 * because two copies of the wording would eventually be two different promises.
 */
async function doRemove(feedId: number) {
  const feed = feeds.value.find((f) => f.id === feedId);
  const confirmed = await confirmDialog(
    `Remove subscription "${feed?.title ?? "this feed"}"?`,
    { title: "Remove subscription", kind: "warning" },
  );
  if (!confirmed) return;
  try {
    await removeFeed(feedId);
    if (selection.value.kind === "feed" && selection.value.id === feedId) {
      selection.value = { kind: "all" };
      selectedEntryId.value = null;
    }
    // Removing a feed cascades to its entries, so the open entry is gone too.
    if (selectedEntry.value?.feed_id === feedId) {
      selectedEntry.value = null;
      selectedEntryId.value = null;
    }
    await reload();
  } catch (e) {
    loadError.value = String(e);
  }
}

async function openLink(url: string) {
  try {
    await openUrl(url);
  } catch {
    // Fallback: nothing sensible to do if the opener plugin fails.
  }
}

/* --- Keyboard ------------------------------------------------------------ */

/** The row the cursor is on. The cursor *is* the open entry: there is no
 *  second piece of state that could point at a different row. */
function cursorRow(): EntryListItem | null {
  const id = selectedEntryId.value;
  if (id === null) return null;
  return entries.value.find((row) => row.id === id) ?? null;
}

function cursorIndex(): number {
  const id = selectedEntryId.value;
  return id === null ? -1 : entries.value.findIndex((row) => row.id === id);
}

/**
 * Open a row because the cursor landed on it.
 *
 * The row is marked read in the list immediately — a keystroke must not wait
 * for a request — while the write itself is coalesced with the rest of the
 * burst. That is what keeps holding `j` from becoming one write per repeat.
 */
function openAtCursor(index: number) {
  const row = entries.value[index];
  if (!row) return;
  lastCursorIndex.value = index;
  if (row.id === selectedEntryId.value) return;
  selectedEntryId.value = row.id;
  // A hardware keyboard on a phone opens the reading screen for the row the
  // cursor lands on, exactly like tapping it does.
  openReader();
  // The previous article stays on screen until the new one lands: blanking the
  // pane on every keystroke of a burst would only flicker. The flush keeps the
  // stale-response guard, so a late reply for an abandoned row is dropped.
  if (!row.is_read) {
    row.is_read = true;
    pendingReadIds.add(row.id);
  }
  pendingOpenId = row.id;
  armFlush();
}

/**
 * Keep the cursor's recorded position current as rows are added above or
 * removed from the list. It never decides that the cursor is gone: only
 * `reload` learns that, by asking the backend for the entry itself.
 */
function trackCursor() {
  const index = cursorIndex();
  if (index >= 0) lastCursorIndex.value = index;
}

/** Stand in for an entry that no longer exists, at the position it held. */
function replaceVanishedCursor() {
  if (entries.value.length === 0) {
    selectedEntryId.value = null;
    selectedEntry.value = null;
    return;
  }
  const fallback = Math.min(lastCursorIndex.value, entries.value.length - 1);
  selectedEntryId.value = entries.value[fallback].id;
  lastCursorIndex.value = fallback;
}

/** Move the cursor by `delta` rows, or stop at the ends. */
async function stepCursor(delta: number) {
  if (entries.value.length === 0) return;
  const from = cursorIndex();
  const base = from < 0 ? (delta > 0 ? -1 : 0) : from;
  const target = base + delta;
  if (target < 0) return;
  const last = entries.value.length - 1;
  if (target > last) {
    // Walked off the loaded rows with more to come: continue on the next batch
    // rather than dropping the keypress.
    if (delta > 0 && hasMore.value) {
      pendingAdvance = 1;
      await loadMore();
      return;
    }
    // A counted move stops at the end; a single step at the end stays put.
    if (Math.abs(delta) > 1) openAtCursor(last);
    return;
  }
  openAtCursor(target);
}

/** `G`: a numbered row when counted, otherwise the end of the loaded rows.
 *
 * One batch per press, deliberately. The list is keyset-paginated, so there is
 * no way to reach a distant last row except by walking every batch between
 * here and there; loading them all on one keypress would leave the cursor
 * parked while hundreds of round trips run. The first press lands on the end
 * the reader can actually see, and each further press extends it.
 */
async function jumpToBottom(row: number | null) {
  if (row !== null) {
    if (entries.value.length === 0) return;
    openAtCursor(Math.min(row - 1, entries.value.length - 1));
    return;
  }
  if (entries.value.length === 0) return;
  const last = entries.value.length - 1;
  if (cursorIndex() !== last) {
    openAtCursor(last);
    return;
  }
  // Already at the end: one more batch, then the new end of the list.
  if (!hasMore.value) return;
  await loadMore();
  if (entries.value.length > last + 1) openAtCursor(entries.value.length - 1);
}

/** Continue a move that walked off the loaded rows. */
function settleAdvance() {
  if (pendingAdvance === 0) return;
  const advance = pendingAdvance;
  pendingAdvance = 0;
  const index = cursorIndex();
  if (index < 0) return;
  const target = Math.min(index + advance, entries.value.length - 1);
  if (target !== index) openAtCursor(target);
}

/** Half a screen of rows, measured by the list. A list that has not been laid
 *  out yet — a keypress before first layout — still has to move somewhere. */
function halfPageSize(): number {
  const visible = listRef.value?.visibleRowCount() ?? 0;
  return Math.max(1, Math.floor((visible > 0 ? visible : 20) / 2));
}

/** Write what a burst of moves did: one content fetch for the row the cursor
 *  settled on, one write for every row it landed on, one count refresh. */
async function flushBurst() {
  if (flushTimer !== null) {
    clearTimeout(flushTimer);
    flushTimer = null;
  }
  const openId = pendingOpenId;
  pendingOpenId = null;
  const ids = [...pendingReadIds];
  pendingReadIds.clear();

  if (openId !== null && openId === selectedEntryId.value) {
    try {
      const full = await getEntry(openId);
      // A newer move already replaced this row.
      if (selectedEntryId.value === openId) selectedEntry.value = full;
    } catch (e) {
      loadError.value = String(e);
    }
  }
  await applyReadSilently(ids);
}

function armFlush() {
  if (flushTimer !== null) clearTimeout(flushTimer);
  flushTimer = setTimeout(() => {
    flushTimer = null;
    void flushBurst();
  }, BURST_FLUSH_MS);
}

/** Run an action that writes right away, once the cursor's burst is written:
 *  a pending mark landing afterwards would undo the action. */
async function afterBurst(fn: () => void | Promise<void>) {
  await flushBurst();
  await fn();
}

function toggleReadAtCursor() {
  const row = cursorRow();
  if (row) return applyRead(row, !row.is_read);
}

function toggleStarAtCursor() {
  const row = cursorRow();
  if (row) return toggleStar(row);
}

function openLinkAtCursor() {
  const row = cursorRow();
  if (row?.link) return openLink(row.link);
}

function runAction(action: Action, count: number | null) {
  const steps = count ?? 1;
  switch (action) {
    case "cursor-down":
      void stepCursor(steps);
      return;
    case "cursor-up":
      void stepCursor(-steps);
      return;
    case "cursor-top":
      if (entries.value.length > 0) openAtCursor(0);
      return;
    case "cursor-bottom":
      void jumpToBottom(count);
      return;
    case "half-page-down":
      void stepCursor(halfPageSize() * steps);
      return;
    case "half-page-up":
      void stepCursor(-halfPageSize() * steps);
      return;
    case "pane-scroll-down":
      paneRef.value?.scrollByScreens(steps);
      return;
    case "pane-scroll-up":
      paneRef.value?.scrollByScreens(-steps);
      return;
    case "toggle-help":
      // The shortcut reference is not offered on a touch layout: there is no
      // keyboard to use it with.
      if (touch.value && !hoverInput.value) return;
      helpOpen.value = true;
      return;
    case "toggle-read":
      void afterBurst(toggleReadAtCursor);
      return;
    case "toggle-star":
      void afterBurst(toggleStarAtCursor);
      return;
    case "open-link":
      void afterBurst(openLinkAtCursor);
      return;
    case "toggle-view":
      // The starred view has no filter; `setView` already ignores it there.
      setView(displayView.value === "unread" ? "all" : "unread");
      return;
    case "mark-rendered":
      void afterBurst(() => markRenderedRead());
      return;
    case "refresh-all":
      void afterBurst(() => void doRefreshAll());
      return;
    case "sync-now":
      void afterBurst(runSyncFromKeyboard);
      return;
    case "go-all":
      select({ kind: "all" });
      return;
    case "go-starred":
      select({ kind: "starred" });
      return;
  }
}

function clearPrefixTimer() {
  if (prefixTimer !== null) {
    clearTimeout(prefixTimer);
    prefixTimer = null;
  }
}

/** A `g` that never completes is forgotten, and is never re-read as a command
 *  of its own: nothing is bound to a bare `g`. */
function armPrefixTimer() {
  clearPrefixTimer();
  prefixTimer = setTimeout(() => {
    prefixTimer = null;
    keyState = EMPTY_KEY_STATE;
  }, PREFIX_TIMEOUT_MS);
}

function onKeydown(event: KeyboardEvent) {
  const stroke = toKeystroke(event);
  const editable = isEditableTarget(event.target);

  if (isSuppressed(stroke, { blocked: keyboardBlocked.value, editable })) {
    // The help overlay holds the keyboard like a dialog, so it is also the one
    // blocked surface a key closes.
    if (
      helpOpen.value &&
      !editable &&
      (stroke.key === "Escape" || stroke.key === "?")
    ) {
      event.preventDefault();
      helpOpen.value = false;
    }
    return;
  }

  const token = tokenOf(stroke);
  if (token === null) return;

  const resolution = resolve(keyState, token);
  keyState = resolution.state;

  if (resolution.kind === "pending") {
    armPrefixTimer();
    return;
  }
  clearPrefixTimer();
  if (resolution.kind === "ignored") return;

  // The key is ours, so the webview must not also act on it.
  event.preventDefault();
  runAction(resolution.action, resolution.count);
}

/** A pending write must not wait for the reader to do something else. */
function flushOnLeave() {
  void flushBurst();
}

/* --- The timer ------------------------------------------------------------ */

/**
 * Run a check for the whole library, once at a time. The guard keeps two ticks
 * from starting two runs; it is cleared when the run settles, and a check that
 * found nothing due has nothing to wait for.
 */
async function dueRefresh(sel: Selection) {
  if (dueCheckRunning) return;
  dueCheckRunning = true;
  // A check that finds everything inside its interval says nothing: the reader
  // did not ask for it, and no refresh status is shown anywhere. An automatic
  // run also stays silent while it runs and when it settles.
  const started = await refreshScope(sel, { origin: "auto" });
  if (!started) dueCheckRunning = false;
}

/** The Settings dialog stores the switch, but the timer that acts on it lives
 *  here. Without this the choice would only take effect at the next start. */
function onScheduleSaved(settings: RefreshSettings) {
  refreshSettings.value = settings;
}

/** The check the timer runs: only while the app is visible, and only for feeds
 *  whose own minimum interval has passed. Cheap enough to run twice a minute,
 *  because a tick with nothing due sends no request at all. */
function scheduledCheck() {
  if (!refreshSettings.value.enabled) return;
  if (document.visibilityState === "hidden") return;
  lastCheckAt.value = new Date().toISOString();
  // The retention cleanup rides this schedule rather than a timer of its own:
  // it runs in batches on the Rust side, so a large first run leaves the list
  // and counts usable, and a failure is simply retried at the next tick.
  void pruneNow().catch(() => {
    // Nothing to report here: the next tick runs it again.
  });
  void dueRefresh({ kind: "all" });
}

let autoTimer: ReturnType<typeof setInterval> | null = null;

function stopTicking() {
  if (autoTimer !== null) {
    clearInterval(autoTimer);
    autoTimer = null;
  }
}

/**
 * Keep the timer alive only while the reader is looking at the application, so
 * an interval that elapses in the background fetches nothing.
 *
 * The first check comes one period after the application becomes visible, not
 * at that moment: arriving is not a reason to fetch. The feeds that went
 * overdue while the application was away are picked up by that first check.
 */
function startTicking() {
  if (autoTimer !== null) return;
  if (document.visibilityState === "hidden") return;
  autoTimer = setInterval(scheduledCheck, AUTO_TICK_MS);
}

/** Android reports backgrounding through the document's visibility, and so does
 *  a desktop window the reader has hidden. */
function onVisibilityChange() {
  if (document.visibilityState === "hidden") {
    stopTicking();
    return;
  }
  startTicking();
}

onMounted(() => {
  backStack = createBackStack({ onBack: closeTopLayer });
  backStack.sync(openLayers.value.length);
  // The Android Activity asks the page instead of the WebView's history, which
  // does not record `pushState` entries as navigable (see lib/android-back.ts).
  // Answering false is what lets the platform finish the app at the top level.
  releaseBackHandler = installBackHandler(() => {
    if (openLayers.value.length === 0) return false;
    closeTopLayer();
    return true;
  });
  // Nothing is fetched or synced on the way up: the reader's own actions are
  // the only triggers, and the first load is all this mount does.
  void reload();
  void loadRefreshSettings()
    .then((saved) => {
      if (saved && typeof saved.enabled === "boolean") {
        refreshSettings.value = saved;
      }
    })
    .catch(() => {
      // The default (off) is the safe reading of an unreadable setting.
    });
  startTicking();
  void loadRefreshNotification()
    .then((saved) => {
      // A bridge that does not answer with a boolean leaves the default (off)
      // in place: quiet is the safe reading.
      refreshNotification.value = saved === true;
    })
    .catch(() => {
      refreshNotification.value = false;
    });
  document.addEventListener("keydown", onKeydown);
  document.addEventListener("visibilitychange", onVisibilityChange);
  window.addEventListener("blur", flushOnLeave);
  window.addEventListener("beforeunload", flushOnLeave);
});

onBeforeUnmount(() => {
  backStack?.dispose();
  backStack = null;
  releaseBackHandler?.();
  releaseBackHandler = null;
  document.removeEventListener("keydown", onKeydown);
  document.removeEventListener("visibilitychange", onVisibilityChange);
  stopTicking();
  clearRefreshTimers();
  window.removeEventListener("blur", flushOnLeave);
  window.removeEventListener("beforeunload", flushOnLeave);
  clearPrefixTimer();
  retireUndo();
  void flushBurst();
});

</script>

<template>
  <main ref="layoutEl" class="layout">
    <p v-if="loadError" class="global-error">{{ loadError }}</p>
    <!-- Narrow only: the drawer is an overlay, so the list behind it keeps its
         scroll position and stays inert to taps through the backdrop. -->
    <div
      v-if="narrow && drawerOpen"
      class="drawer-backdrop"
      @click="closeDrawer"
    ></div>
    <Sidebar
      v-show="!narrow || drawerOpen"
      class="sidebar-pane"
      :class="{ drawer: narrow }"
      :feeds="feeds"
      :folders="folders"
      :selection="selection"
      :all-badge-count="allBadgeCount"
      :starred-count="counts.starred_entries"
      :unread-count="counts.unread_entries"
      :narrow="narrow"
      @select="select"
      @changed="reload"
      @remove="doRemove"
      @refresh-one="doRefreshOne"
      @refresh-folder="doRefreshFolder"
      @force-refresh-all="doForceRefreshAll"
      @edit="startEdit"
      @open-settings="openSettings"
      @open-refresh-log="openRefreshLog"
    />
    <EntryList
      v-show="!narrow || !readerOpen"
      ref="listRef"
      :entries="entries"
      :selected-entry-id="selectedEntryId"
      :view="displayView"
      :unread-filter-available="selection.kind !== 'starred' && selection.kind !== 'search'"
      :unread-total="selectionUnread"
      :starred-active="selection.kind === 'starred'"
      :starred-return-label="starredReturnLabel"
      :viewed-count="viewedCount"
      :total="total"
      :has-more="hasMore"
      :loading-more="loadingMore"
      :feed-titles="feedTitles"
      :feed-info="feedInfo"
      :show-feed-label="showEntryFeedLabel"
      :batch-actions-available="batchActionsAvailable"
      :narrow="narrow"
      :touch="touch"
      :has-feeds="feeds.length > 0"
      :library-size="counts.all_entries"
      :refreshing="indicatorOn"
      :pull-refreshing="narrow && (pullAck || indicatorOn)"
      :search-open="searchOpen"
      :search-query="searchQuery"
      :active-query="activeQuery"
      :search-feed-matches="feedMatches"
      :row-menu-items="rowItemsFor"
      @select="selectEntry"
      @toggle-star="toggleStar"
      @refresh-all="doRefreshAll"
      @pull-refresh="refreshCurrentList"
      @set-view="setView"
      @toggle-starred="toggleStarredView"
      @load-more="loadMore"
      @mark-rendered="markRenderedRead"
      @open-nav="openDrawer"
      @open-settings="openSettings"
      @context-menu="openRowMenu"
      @row-menu-select="chooseRowAction"
      @sync-applied="reload"
      @sync-report="(status) => (syncReport = status)"
      @at-top="loadNewerRows"
      @toggle-search="toggleSearch"
      @search-query="onSearchQuery"
      @clear-search="clearSearch"
      @select-feed="selectFeedMatch"
    />
    <ReadingPane
      v-show="!narrow || readerOpen"
      ref="paneRef"
      :entry="selectedEntry"
      :feed="selectedFeed"
      :narrow="narrow"
      :touch="touch"
      :unread="selectionUnread"
      :has-system-back="hasSystemBack"
      :has-previous="hasPreviousEntry"
      :has-next="hasNextEntry"
      @toggle-read="toggleRead"
      @toggle-star="toggleStarOpenEntry"
      @open-link="openLink"
      @open-menu="openPaneMenu"
      @close="closeReader"
      @previous="stepEntry(-1)"
      @next="stepEntry(1)"
      @open-gallery="openGallery"
    />
    <FeedEditDialog
      v-if="editingFeed"
      :feed="editingFeed"
      :folders="folders"
      @close="editingFeed = null"
      @saved="onFeedSaved"
    />
    <SettingsDialog
      v-if="settingsOpen"
      :last-check="lastCheckAt"
      @close="settingsOpen = false"
      @changed="reload"
      @schedule="onScheduleSaved"
      @notification="refreshNotification = $event"
    />
    <KeyboardHelp v-if="helpOpen" @close="helpOpen = false" />
    <RefreshLogDialog
      v-if="refreshLogOpen"
      @close="refreshLogOpen = false"
    />
    <TouchMenu
      v-if="menuRow"
      :title="menuRow.entry.title"
      label="Row actions"
      :items="menuItems"
      @select="chooseRowMenu"
      @close="closeRowMenu"
    />
    <TouchMenu
      v-if="paneMenu && selectedEntry"
      :title="selectedEntry.title"
      label="Entry actions"
      :items="paneMenuItems"
      @select="choosePaneMenu"
      @close="closePaneMenu"
    />
    <!-- Over the reading screen, and over the menus too by its z-index: it is
         the surface the reader is looking at while it is up. -->
    <MediaGallery
      v-if="gallery"
      :items="gallery.items"
      :initial-index="gallery.index"
      :touch="touch"
      @close="closeGallery"
    />
    <!-- One stacked region for the transient notices, so a batch mark's undo
         offer and a sync report can never cover each other. -->
    <NoticeStack>
      <RefreshNotice
        v-if="refreshNotice"
        :notice="refreshNotice"
        @dismiss="refreshNotice = null"
      />
      <UndoBar
        v-if="pendingUndo"
        :count="pendingUndo.ids.length"
        @undo="undoBatchRead"
      />
      <SyncNotice
        v-if="syncReport"
        :status="syncReport"
        @dismiss="syncReport = null"
      />
      <TranslationNotice
        v-if="translationNotice"
        :message="translationNotice"
        @dismiss="translationNotice = null"
      />
      <FullTextNotice
        v-if="fullTextNotice"
        :notice="fullTextNotice"
        @dismiss="fullTextNotice = null"
      />
    </NoticeStack>
  </main>
</template>

<style>
/* Unscoped: the app owns the whole viewport, so the document itself must
   never scroll — only the individual columns do. */
html,
body {
  margin: 0;
  height: 100%;
  overflow: hidden;
}
#app {
  height: 100%;
}

/* The minimum hit area for a fingertip. Applied only where the primary pointer
   is a finger, so a pointer layout keeps its compact controls; one definition
   keeps every touch target the same size. */
.touch-target {
  min-width: 44px;
  min-height: 44px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
}

/* The same minimum, for the controls whose sizing belongs to their component
   rather than to a `touch-target` class. Written once here so a control added
   to a header, a pane, or a dialog cannot quietly end up too small to tap —
   measured on the emulator, the header buttons were 28 CSS px tall. The narrow
   layout's list bar is this same header element repositioned by CSS, so this
   rule covers it as well — and it must keep covering the wide layout's
   headers, where a touch layout (a tablet) still shows them at the top. The
   reading screen's star is named outright because it is in no header at all:
   it floats over the article, where a header selector cannot reach it. */
:root[data-input="touch"] .list-header button,
:root[data-input="touch"] .pane-header button,
:root[data-input="touch"] .star-fab,
:root[data-input="touch"] .dialog button,
:root[data-input="touch"] .settings-btn,
:root[data-input="touch"] .row-menu-trigger,
:root[data-input="touch"] .row-menu-item {
  min-width: 44px;
  min-height: 44px;
}
:root[data-input="touch"] .feed-item,
:root[data-input="touch"] .empty-action {
  min-height: 44px;
}
</style>

<style scoped>
.layout {
  display: grid;
  grid-template-columns: minmax(200px, 260px) minmax(260px, 360px) 1fr;
  /* minmax(0, 1fr): an `auto` implicit row would grow past 100vh with a
     long entry list, scrolling the whole document instead of the column. */
  grid-template-rows: minmax(0, 1fr);
  height: 100vh;
  overflow: hidden;
  position: relative;
  /* Safe areas: on Android the activity runs edge-to-edge, so the status bar
     and the gesture strip are painted over the webview. The insets are 0 on
     desktop and on devices without cutouts, which is why this applies to every
     layout rather than only the narrow one — a landscape window is wide and
     still has a status bar over its first column. */
  padding-top: env(safe-area-inset-top, 0px);
  padding-bottom: env(safe-area-inset-bottom, 0px);
  padding-left: env(safe-area-inset-left, 0px);
  padding-right: env(safe-area-inset-right, 0px);
  box-sizing: border-box;
}

/* Narrow layout. The layout comes from `useLayout()` so the breakpoint is
   written down once (src/lib/viewport.ts); the CSS only selects on it. */
:root[data-layout="narrow"] .layout {
  grid-template-columns: minmax(0, 1fr);
  /* dvh: the on-screen keyboard and the URL bar shrink the visual viewport on
     Android, and the columns must not extend under them. */
  height: 100dvh;
}

.drawer-backdrop {
  position: absolute;
  inset: 0;
  z-index: 19;
  background: rgba(0, 0, 0, 0.35);
}

/* The sidebar becomes an overlay: out of the grid flow, over the list, with a
   scrim behind it. `v-show` keeps it mounted so its scroll position survives
   opening and closing the drawer.

   The insets are repeated here on purpose: an absolutely positioned box is
   laid out against the ancestor's padding box, so the padding on `.layout`
   does not move it, and without `top` the drawer's first row lands under the
   status bar. */
:root[data-layout="narrow"] .sidebar-pane {
  position: absolute;
  top: env(safe-area-inset-top, 0px);
  bottom: env(safe-area-inset-bottom, 0px);
  left: env(safe-area-inset-left, 0px);
  width: min(20rem, 85vw);
  z-index: 20;
  box-shadow: 0 0 1.5rem rgba(0, 0, 0, 0.25);
  background: #fafafa;
}
.global-error {
  position: absolute;
  top: 0;
  left: 0;
  right: 0;
  z-index: 10;
  margin: 0;
  padding: 0.4rem 0.75rem;
  background: #fdecea;
  color: #c0392b;
  border-bottom: 1px solid #f5c6c0;
  font-size: 0.85rem;
}
</style>
