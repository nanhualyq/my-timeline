<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, reactive, ref, watch } from "vue";
import type { EntryListItem, SyncStatus } from "../api";
import { formatRelativeTime, fullTimestamp } from "../lib/time";
import {
  useHorizontalDrag,
  usePullToRefresh,
  COMMIT_LABEL_MIN,
  PULL_COMMIT,
} from "../lib/gestures";
import type { MenuItem } from "../lib/menu";
import RowMenu from "./RowMenu.vue";
import SyncControl from "./SyncControl.vue";
import FeedIcon from "./FeedIcon.vue";

const props = defineProps<{
  entries: EntryListItem[];
  selectedEntryId: number | null;
  view: "all" | "unread";
  /** True while a manual refresh run has been in flight long enough to notice:
   *  the wide header's refresh control spins and names itself as refreshing,
   *  but stays enabled and activatable. */
  refreshing: boolean;
  /** False while the Starred view is selected: that view has no unread filter. */
  unreadFilterAvailable: boolean;
  /** The current scope's total unread count, for the narrow filter control's
   *  badge; null where the selection has no unread concept (Starred, search). */
  unreadTotal: number | null;
  /** True while the Starred view is selected, so the star toggle can show it. */
  starredActive: boolean;
  /** The selection the star toggle returns to, named for its accessible name.
   *  Read only while `starredActive`; the container passes null otherwise. */
  starredReturnLabel: string | null;
  /** Rows loaded so far, for the progress line. */
  viewedCount: number;
  /** Entries matching the current view and scope — not a global total. */
  total: number;
  /** Another batch exists beyond the loaded rows. */
  hasMore: boolean;
  /** A further batch is in flight. */
  loadingMore: boolean;
  /** Display titles by feed id (custom title applied server-side). */
  feedTitles: Record<number, string>;
  /** Feed icon data by id, so rows can show their feed's icon. */
  feedInfo: Record<number, { icon_url: string | null; site_url: string | null; title: string; url: string }>;
  /** False in a single feed's view, where the label repeats the sidebar. */
  showFeedLabel: boolean;
  /** True when the current list is a triage queue (a feed, a folder, or the
   *  global unread view), where batch marking belongs. */
  batchActionsAvailable: boolean;
  /** True on the one-pane layout: the bar at the foot of the list hosts the
   *  drawer toggle. */
  narrow: boolean;
  /** True where the primary pointer is a finger: rows stop depending on hover
   *  and their actions are gestures and the long-press menu. */
  touch: boolean;
  /** The library holds at least one subscription. An empty list means
   *  different things with and without one, so the message depends on it. */
  hasFeeds: boolean;
  /** Articles the library holds overall, whatever the current view filters
   *  them by: an unread view with nothing unread in it is a library that has
   *  been read, not one that has never been filled. */
  librarySize: number;
  /** True from the pull gesture's release until the refresh it asked for
   *  settles — the answer the list's snap-back alone does not give. */
  pullRefreshing: boolean;
  /** Whether the query row is open below the header. */
  searchOpen: boolean;
  /** The text in the query field, as typed. */
  searchQuery: string;
  /** The query actually being searched: empty while no search is active, so
   *  the empty state can name it and tell a no-match apart from an empty
   *  library. */
  activeQuery: string;
  /** Subscriptions matching the active query, listed above the entry rows. */
  searchFeedMatches: { id: number; title: string; url: string }[];
  /** The actions a row offers, built by the container because they depend on
   *  what the list is showing. Passed as a function so each row asks for its
   *  own count of unread entries above it. */
  rowMenuItems: (entry: EntryListItem, index: number) => MenuItem[];
}>();

const emit = defineEmits<{
  select: [entry: EntryListItem];
  toggleStar: [entry: EntryListItem];
  refreshAll: [];
  /** Touch layout only: a pull at the top of the list refreshes its scope. */
  pullRefresh: [];
  setView: [view: "all" | "unread"];
  /** Switch to the Starred view, or back to the selection it was left from. */
  toggleStarred: [];
  loadMore: [];
  /** Mark every unread row the list is showing. */
  markRendered: [];
  /** Narrow layout only: the reader wants the feed drawer. */
  openNav: [];
  /** The empty list's "Add a feed": the reader wants the settings, where the
   *  subscription form lives. */
  openSettings: [];
  /** Touch layout only: a long press asked for the row's menu. */
  contextMenu: [entry: EntryListItem, index: number];
  /** Pointer layout: the row's own menu was opened and an item was chosen. */
  rowMenuSelect: [entry: EntryListItem, index: number, key: string];
  /** A sync activated from the list's controls changed the library. */
  syncApplied: [];
  /** The outcome of a sync activated from the list's controls, for the report area. */
  syncReport: [status: SyncStatus];
  /** The reader is back at the top of the list: the one place where rows a
   *  reload left out above the loaded window can be shown. */
  atTop: [];
  /** The header's search control: open the query row, or close it and end the
   *  search. */
  toggleSearch: [];
  /** The query text changed. */
  searchQuery: [query: string];
  /** The query row's clear control (and Escape inside the field). */
  clearSearch: [];
  /** A matching subscription was chosen. */
  selectFeed: [id: number];
}>();

/** The scrolling list and the row at its end that asks for another batch. */
const listEl = ref<HTMLElement | null>(null);
const sentinel = ref<HTMLElement | null>(null);
let observer: IntersectionObserver | null = null;
let clock: ReturnType<typeof setInterval> | null = null;

/**
 * Keep the cursor row inside the scroll port. The list does not decide where
 * the cursor is; it only makes the row the container chose visible.
 */
function revealCursor(id: number | null) {
  if (id === null) return;
  const row = listEl.value?.querySelector<HTMLElement>(
    `.entry[data-entry-id="${id}"]`,
  );
  // jsdom has no scrollIntoView; the guard keeps the render path safe there.
  row?.scrollIntoView?.({ block: "nearest" });
}

// After the render, so the row exists when a jump appends new rows.
watch(() => props.selectedEntryId, revealCursor, { flush: "post" });

/** The query field, focused as soon as the row opens so the reader can type
 *  without a second tap. jsdom has no layout but has focus(); the optional
 *  call keeps a bare element stub safe. */
const searchInput = ref<HTMLElement | null>(null);
watch(
  () => props.searchOpen,
  (open) => {
    if (!open) return;
    void nextTick(() => searchInput.value?.focus?.());
  },
);

/**
 * Reveal a row on request, not only when the cursor moves.
 *
 * A move made while the list was hidden — a reader swiping through articles on
 * the narrow layout — cannot scroll it: `scrollIntoView` does nothing on a
 * `display: none` subtree. The container therefore asks once the list is back
 * on screen, which is also the only moment the reveal is worth anything.
 */
/**
 * Whether the reader is at the top of the list — the state a reload reads
 * before deciding whether it may put newer rows above the loaded window.
 *
 * Tracked rather than measured: the narrow layout hides the list behind the
 * reading pane, and a `display: none` box has no scroll position to read, so
 * the last thing the reader actually did is what survives being hidden.
 */
const atTopState = ref(true);

/** Every scroll is a chance to update that state, and reaching the top is the
 *  moment what was left out above the window can finally be loaded. */
function onListScroll() {
  const top = (listEl.value?.scrollTop ?? 0) < 1;
  atTopState.value = top;
  if (top) emit("atTop");
}

function atTop(): boolean {
  return atTopState.value;
}

defineExpose({ visibleRowCount, revealEntry: revealCursor, atTop });

/**
 * Rows that fit in the list box. Measured from a rendered row rather than from
 * the row height in the stylesheet, so the stylesheet stays the only place
 * that height is defined.
 */
function visibleRowCount(): number {
  const box = listEl.value;
  const row = box?.querySelector<HTMLElement>(".entry");
  if (!box || !row) return 0;
  const rowHeight = row.offsetHeight;
  if (rowHeight <= 0) return 0;
  return Math.max(1, Math.floor(box.clientHeight / rowHeight));
}



/**
 * Clock the relative labels read from. One minute is the finest bucket the
 * labels distinguish, so that is how often the list re-renders them; without
 * this a list left open would keep claiming an entry is "5m" old.
 */
const now = ref(Date.now());

/**
 * The row gestures. One instance for the whole list rather than one per row:
 * the samples arrive on the window, and only the surface under the finger is
 * ever reported.
 *
 * The row's one gesture is the leftward star. It used to share the axis with a
 * rightward drag that marked the entries above read; that action needs a
 * position in the list, costs the reader their place when it commits by
 * accident, and is now offered by the row's actions menu instead. So the
 * rightward direction is not a longer drag here — it is an absence, and the row
 * does not travel that way.
 */
const {
  activeKey: dragKey,
  offset: dragOffset,
  dragging: dragActive,
  armed: dragArmed,
  onPointerDown: startDrag,
} = useHorizontalDrag({
  enabled: () => props.touch,
  commit: () => ({ left: COMMIT_LABEL_MIN, right: null }),
  onCommit: (target, direction) => {
    if (direction !== "left") return;
    const row = props.entries.find((r) => r.id === target.key);
    if (row) emit("toggleStar", row);
  },
  onLongPress: (target) => {
    const index = props.entries.findIndex((row) => row.id === target.key);
    if (index < 0) return;
    emit("contextMenu", props.entries[index], index);
  },
});

/** Where the dragged surface sits, in pixels. Only the row under the finger
 *  moves; every other row keeps the resting position. */
function dragStyle(entry: EntryListItem): Record<string, string> {
  const dx = dragKey.value === entry.id ? dragOffset.value : 0;
  return { "--drag-x": `${dx}px` };
}

/** Which action the drag in progress would commit, for the revealed panel. A
 *  rightward drag commits nothing, so it reveals nothing. */
function dragIntentFor(entry: EntryListItem): "left" | null {
  if (dragKey.value !== entry.id || !dragActive.value) return null;
  return dragOffset.value < 0 ? "left" : null;
}

/** Whether releasing now would commit, for the same row and direction: the
 *  panel looks different once it would. */
function dragArmedFor(entry: EntryListItem): boolean {
  return dragKey.value === entry.id && dragArmed.value !== null;
}

/**
 * The per-row menus, so a right-click can open one at the pointer.
 *
 * A ref map rather than one shared menu, because a menu is anchored to the row
 * it belongs to: the panel has to know which row's actions it is showing.
 */
const rowMenus = new Map<number, { openAt: (x: number, y: number) => void }>();

function setRowMenu(entryId: number, instance: unknown) {
  if (instance) {
    rowMenus.set(entryId, instance as { openAt: (x: number, y: number) => void });
  } else {
    rowMenus.delete(entryId);
  }
}

/**
 * A pointer layout's context menu: the same list, opened where the reader
 * pointed. Only where a pointer can hover — a finger reaches it by long press.
 */
function onRowContextMenu(event: MouseEvent, entry: EntryListItem) {
  // The browser's own menu is never this application's: on a touch layout the
  // row's long-press menu is the only menu a row offers, so the default is
  // suppressed rather than left to the browser. Measured on Android: the
  // WebView fires `contextmenu` on any long press, over an image included —
  // letting it through is what gives the browser its chance to take the touch
  // away from the row's timer (see this change's design.md).
  event.preventDefault();
  if (props.touch) return;
  // Where a pointer can hover, the menu opens where the reader pointed.
  rowMenus.get(entry.id)?.openAt(event.clientX, event.clientY);
}

function onRowPointerDown(
  event: PointerEvent,
  entry: EntryListItem,
  _index: number,
) {
  if (!props.touch) return;
  startDrag(event, { key: entry.id });
}

/**
 * The pull at the top of the list. It replaces the refresh button on the
 * one-pane layout, so it is enabled exactly where that button is absent.
 */
const {
  offset: pullOffset,
  pulling: pullActive,
  onTouchStart: onListTouchStart,
  onTouchMove: onListTouchMove,
  onTouchEnd: onListTouchEnd,
  onTouchCancel: onListTouchCancel,
} = usePullToRefresh({
  enabled: () => props.touch && props.narrow,
  port: () => listEl.value,
  onRefresh: () => emit("pullRefresh"),
});

/** Height of the slot the pull's own feedback lives in, in pixels. A refresh
 *  the gesture started holds the list down by exactly this much, so the slot
 *  stays readable instead of snapping shut the moment the finger leaves. */
const PULL_SLOT = 56;

/**
 * How far the list sits from the top, and therefore how much of the hint
 * behind it is showing. The two are deliberately one number: the hint box is
 * exactly the gap the pull opens, so the words sit in the middle of what the
 * reader can see rather than at a fixed line the gap may or may not reach.
 */
const pullVisible = computed(() => {
  const pulled = pullActive.value ? pullOffset.value : 0;
  const held = props.pullRefreshing ? PULL_SLOT : 0;
  return Math.max(pulled, held);
});

/** Displacement of the list. Always a transform — never an absent one — so the
 *  way back is animated instead of jumping from a value to `none`. */
function pullStyle(): Record<string, string> {
  return { transform: `translateY(${pullVisible.value}px)` };
}

/** Whether releasing now refreshes: the same distance the gesture commits at,
 *  so the words and the act can never disagree. */
const pullArmed = computed(() => pullOffset.value >= PULL_COMMIT);

const pullHintText = computed(() => {
  if (props.pullRefreshing && !pullActive.value) return "Refreshing…";
  return pullArmed.value ? "Release to refresh" : "Pull to refresh";
});

/** The glyph turns with the travel, upside down by the time release commits;
 *  a refresh in progress shows the same spinner the header's button uses. */
const pullGlyph = computed(() =>
  props.pullRefreshing && !pullActive.value ? "⟳" : "↓",
);
const pullSpinning = computed(
  () => props.pullRefreshing && !pullActive.value,
);

function pullGlyphStyle(): Record<string, string> {
  const angle = Math.min(pullOffset.value / PULL_COMMIT, 1) * 180;
  return { transform: `rotate(${angle}deg)` };
}

function pullHintStyle(): Record<string, string> {
  const height = pullVisible.value;
  // Fade in with the travel: a few pixels of pull is nothing to read yet, and
  // the refresh's own line is the answer to a gesture, so it appears whole.
  const opacity = props.pullRefreshing ? 1 : Math.min(height / PULL_COMMIT, 1);
  return {
    height: `${height}px`,
    opacity: String(opacity),
    // Hidden rather than merely transparent: the words are a live region, and
    // a screen reader must not read "Pull to refresh" out of an empty column.
    visibility: height > 0 ? "visible" : "hidden",
  };
}

function sentinelVisible(): boolean {
  const row = sentinel.value?.getBoundingClientRect();
  const box = listEl.value?.getBoundingClientRect();
  if (!row || !box) return false;
  return row.top <= box.bottom && row.bottom >= box.top;
}

onMounted(() => {
  clock = setInterval(() => {
    now.value = Date.now();
  }, 60_000);
  if (!listEl.value) return;
  observer = new IntersectionObserver(
    (records) => {
      if (records.some((r) => r.isIntersecting) && props.hasMore) {
        emit("loadMore");
      }
    },
    // Start loading slightly before the reader reaches the end.
    { root: listEl.value, rootMargin: "150px 0px" },
  );
  if (sentinel.value) observer.observe(sentinel.value);
});

// An observer only reports crossings, so after a batch lands it would stay
// silent while the sentinel is still on screen. Ask again instead of
// stalling — the list keeps growing until the sentinel scrolls away.
//
// Post-flush, deliberately: the measurement has to see the rows that just
// landed. Measured before the re-render, the sentinel still looks on screen
// because the appended rows are not in the DOM yet, and one trigger becomes two
// batches — a single `G` would grow the list by 100 rows instead of 50.
watch(
  () => props.loadingMore,
  (loading) => {
    if (!loading && props.hasMore && sentinelVisible()) emit("loadMore");
  },
  { flush: "post" },
);

onBeforeUnmount(() => {
  observer?.disconnect();
  if (clock !== null) clearInterval(clock);
});

/** Covers that failed to load, by entry id. Hiding the image keeps the row
 *  structure (and therefore the row height) identical to a coverless entry. */
const brokenCovers = reactive(new Set<number>());

/** Author avatars that failed to load, by entry id. A missing avatar is not
 *  replaced with a placeholder: the name simply starts where the meta line
 *  starts, so no slot is reserved and the row height stays uniform. */
const brokenAvatars = reactive(new Set<number>());

function markCoverBroken(entryId: number) {
  brokenCovers.add(entryId);
}

function markAvatarBroken(entryId: number) {
  brokenAvatars.add(entryId);
}

function coverFor(entry: EntryListItem): string | null {
  if (!entry.image_url || brokenCovers.has(entry.id)) return null;
  return entry.image_url;
}

function authorAvatarFor(entry: EntryListItem): string | null {
  if (!entry.author_avatar_url || brokenAvatars.has(entry.id)) return null;
  return entry.author_avatar_url;
}

function feedLabel(entry: EntryListItem): string {
  return props.showFeedLabel ? (props.feedTitles[entry.feed_id] ?? "") : "";
}

/**
 * The row's time. `sort_key` is the fallback rather than nothing: it is what the
 * backend ordered the row by (`published_at` coalesced with arrival time), so an
 * entry without a publication date still shows when it arrived.
 */
function rowTime(entry: EntryListItem): string {
  return entry.published_at ?? entry.sort_key;
}

function fmtTime(entry: EntryListItem): string {
  return formatRelativeTime(rowTime(entry), now.value);
}

function fullTime(entry: EntryListItem): string {
  return fullTimestamp(rowTime(entry));
}

/** Entries the header action would mark: everything unread on this page. */
const renderedUnread = computed(
  () => props.entries.filter((e) => !e.is_read).length,
);

/** The filter toggle's name: the action it performs. Which action is offered
 *  already says which filter is in effect — "Show all entries" can only be
 *  offered while the unread filter is the one applied. */
const filterLabel = computed(() => {
  const action =
    props.view === "unread" ? "Show all entries" : "Show unread entries only";
  const total = props.unreadTotal;
  if (total === null || total <= 0) return action;
  return `${action} (${total} unread)`;
});

/* --- The empty list ------------------------------------------------------- */

/** What an empty list is an empty *of*. The same silence means four different
 *  things — no library at all, a library with nothing left unread, a scope
 *  with no rows, or a Starred view nobody has starred into — and a single
 *  "No entries." cannot say any of them. The three conditions below are the
 *  same in all four computations: a message and its action must not disagree. */
const caughtUp = computed(
  () => props.view === "unread" && props.librarySize > 0,
);

/** A search that matched no entry is its own kind of empty, named for the
 *  query. It only takes over while the library holds subscriptions: an empty
 *  library still says so, because that is what would change the state. */
const searchEmpty = computed(
  () => props.activeQuery !== "" && props.hasFeeds,
);

const emptyGlyph = computed(() => {
  if (searchEmpty.value) return "🔍";
  if (props.starredActive) return "☆";
  if (!props.hasFeeds) return "＋";
  // Caught up is the one case where there is nothing to fetch either.
  if (caughtUp.value) return "✓";
  return "⟳";
});

const emptyTitle = computed(() => {
  if (searchEmpty.value) return `No matches for "${props.activeQuery}"`;
  if (props.starredActive) return "Nothing starred yet";
  if (!props.hasFeeds) return "No subscriptions yet";
  if (caughtUp.value) return "You're all caught up";
  return "Nothing here yet";
});

const emptyHint = computed(() => {
  if (searchEmpty.value) return "Try another word, or clear the search to go back.";
  if (props.starredActive) return "Star an article and it will be kept here.";
  if (!props.hasFeeds) return "Add a feed and its articles will show up here.";
  if (caughtUp.value) return "Everything in this view has been read.";
  return "New articles from your subscriptions will appear here.";
});

/** The one thing an empty list can do about itself, or null where there is
 *  nothing useful to offer. A message with no way forward is the part that
 *  makes an empty screen feel like a dead end. */
const emptyAction = computed<{ label: string; run: () => void } | null>(() => {
  if (props.starredActive) return null;
  if (!props.hasFeeds) {
    return { label: "Add a feed", run: () => emit("openSettings") };
  }
  // A refresh cannot change what a query matches: an empty search offers no
  // action, only the message (the query row is on screen to edit).
  if (searchEmpty.value) return null;
  // With nothing in the library there is no "all" view to fall back on: the
  // only way this state changes is for the feeds to be fetched.
  if (caughtUp.value && props.unreadFilterAvailable) {
    return { label: "Show all entries", run: () => emit("setView", "all") };
  }
  return { label: "Check for new articles", run: () => emit("refreshAll") };
});

/** The star toggle's name: where the next activation takes the reader. */
const starredLabel = computed(() =>
  props.starredActive
    ? `Return to ${props.starredReturnLabel ?? "All entries"}`
    : "Switch to Starred",
);

/** A touch row has no star button, so its starred state is carried by a mark.
 *  Where the button exists it already says the same thing — showing both would
 *  state it twice. */
function showsStarMark(entry: EntryListItem): boolean {
  return props.touch && entry.is_starred;
}

/** `1 entry` / `2 entries`: these labels are read out by screen readers and
 *  shown as tooltips, so "Mark 1 entries" is a visible mistake. */
function plural(count: number, one: string, many: string): string {
  return `${count} ${count === 1 ? one : many}`;
}
</script>

<template>
  <section class="entry-list">
    <header class="list-header" :class="{ 'narrow-header': narrow }">
      <button
        v-if="narrow"
        type="button"
        class="nav-toggle touch-target"
        aria-label="Open folders and feeds"
        @click="emit('openNav')"
      >
        <span aria-hidden="true">&#9776;</span>
      </button>
      <!-- Two independent toggles rather than two labelled tabs: the row has to
           hold them, the Starred control, the batch mark and sync on one line
           at 320px. Each glyph states the state it is in — the filter dot is
           filled while unread-only is in effect, the star is drawn whole while
           the Starred view is shown — and each accessible name states the
           action, the convention the reading pane's read toggle already uses. -->
      <div class="view-toggles">
        <button
          v-if="unreadFilterAvailable"
          type="button"
          class="filter-toggle"
          :class="{ active: view === 'unread' }"
          :aria-pressed="view === 'unread'"
          :title="filterLabel"
          :aria-label="filterLabel"
          @click="emit('setView', view === 'unread' ? 'all' : 'unread')"
        >
          <span aria-hidden="true">{{ view === "unread" ? "●" : "○" }}</span>
          <!-- The scope's total unread count, on the narrow layout where the
               sidebar is not beside the list. Absolutely positioned inside the
               control, so the one-line control row does not grow. -->
          <span
            v-if="narrow && unreadTotal !== null && unreadTotal > 0"
            class="filter-badge"
            aria-hidden="true"
            >{{ unreadTotal }}</span
          >
        </button>
        <button
          type="button"
          class="starred-toggle"
          :class="{ active: starredActive }"
          :aria-pressed="starredActive"
          :title="starredLabel"
          :aria-label="starredLabel"
          @click="emit('toggleStarred')"
        >
          <span aria-hidden="true">{{ starredActive ? "★" : "☆" }}</span>
        </button>
      </div>
      <div class="list-actions">
        <!-- The search control: opens the query row beneath the header, and
             closes and ends the search while it is open. Icon only, in the
             box its neighbours draw, and pressed while the query row shows. -->
        <button
          type="button"
          class="search-toggle"
          :class="{ active: searchOpen }"
          :aria-pressed="searchOpen"
          :title="searchOpen ? 'Close search' : 'Search feeds and articles'"
          :aria-label="searchOpen ? 'Close search' : 'Search feeds and articles'"
          @click="emit('toggleSearch')"
        >
          <span aria-hidden="true">🔍</span>
        </button>
        <!-- The one-pane layout refreshes by pulling the list instead, so the
             control is not offered there. -->
        <!-- Icon only: a label that changes text is what made this row wrap,
             so the in-flight state lives in the glyph, aria-busy, and the
             title. The control stays enabled while it spins: a refresh never
             blocks the reader, and another trigger only extends the run. -->
        <button
          v-if="!narrow"
          class="refresh-all"
          :aria-busy="refreshing"
          :title="refreshing ? 'Refreshing…' : 'Refresh all feeds'"
          :aria-label="refreshing ? 'Refreshing…' : 'Refresh all feeds'"
          @click="emit('refreshAll')"
        >
          <span class="glyph" :class="{ spinning: refreshing }" aria-hidden="true">⟳</span>
        </button>
        <button
          v-if="batchActionsAvailable"
          class="mark-rendered"
          :disabled="renderedUnread === 0"
          :title="`Mark ${plural(renderedUnread, 'unread entry', 'unread entries')} on this page as read`"
          :aria-label="`Mark ${plural(renderedUnread, 'unread entry', 'unread entries')} on this page as read`"
          @click="emit('markRendered')"
        >
          <span aria-hidden="true">✓</span>{{ renderedUnread }}
        </button>
        <!-- Syncing is manual only, so the control that starts it lives where
             the reader is. It hides itself when no connection is configured. -->
        <SyncControl
          :narrow="narrow"
          @applied="emit('syncApplied')"
          @report="(status) => emit('syncReport', status)"
        />
      </div>
    </header>

    <!-- The query row: its own row in the list column, after the header in
         DOM order. On the one-pane layout the header is the bottom bar, so
         this row keeps the default order and lands at the top of the screen,
         clear of the on-screen keyboard. -->
    <div v-if="searchOpen" class="search-row">
      <input
        ref="searchInput"
        class="search-input"
        type="search"
        :value="searchQuery"
        placeholder="Search feeds and articles"
        aria-label="Search feeds and articles"
        @input="emit('searchQuery', ($event.target as HTMLInputElement).value)"
        @keydown.escape.prevent="emit('clearSearch')"
      />
      <button
        v-if="searchQuery !== ''"
        type="button"
        class="search-clear"
        aria-label="Clear search"
        title="Clear search"
        @click="emit('clearSearch')"
      >
        <span aria-hidden="true">✕</span>
      </button>
    </div>

    <div class="list-body">
      <!-- Behind the list, in the gap the pull opens: what the finger is doing,
           and then the refresh it asked for. The list's transform and this
           box's height are one number, so the two cannot drift apart. -->
      <div
        class="pull-hint"
        :class="{ following: pullActive }"
        role="status"
        :style="pullHintStyle()"
      >
        <span
          class="pull-glyph"
          :class="{ spinning: pullSpinning }"
          :style="pullGlyphStyle()"
          aria-hidden="true"
          >{{ pullGlyph }}</span
        >
        <span class="pull-text">{{ pullHintText }}</span>
      </div>
      <ul
        ref="listEl"
        class="entries"
        :class="{ following: pullActive }"
        :style="pullStyle()"
        @scroll="onListScroll"
        @touchstart="onListTouchStart"
        @touchmove="onListTouchMove"
        @touchend="onListTouchEnd"
        @touchcancel="onListTouchCancel"
      >
        <!-- Subscriptions matching the query, above the entry rows and
             scrolling with them. Plain buttons, so the keyboard can reach
             them by Tab without touching the list's row cursor. -->
        <li v-if="searchFeedMatches.length > 0" class="feed-matches">
          <span class="feed-matches-label">Subscriptions</span>
          <button
            v-for="feed in searchFeedMatches"
            :key="feed.id"
            type="button"
            class="feed-match"
            :title="feed.url"
            @click="emit('selectFeed', feed.id)"
          >
            <span class="feed-match-title">{{ feed.title }}</span>
            <span class="feed-match-url">{{ feed.url }}</span>
          </button>
        </li>
        <li
          v-for="(entry, index) in entries"
          :key="entry.id"
          :data-entry-id="entry.id"
          class="entry"
          :class="{
            active: entry.id === selectedEntryId,
            unread: !entry.is_read,
            starred: entry.is_starred,
            'narrow-row': narrow,
            'touch-row': touch,
            dragging: dragIntentFor(entry) !== null,
          }"
          :style="dragStyle(entry)"
          @click="emit('select', entry)"
          @pointerdown="onRowPointerDown($event, entry, index)"
          @contextmenu="onRowContextMenu($event, entry)"
        >
          <!-- Behind the row and revealed by a leftward drag: what a release
               would do. On a touch layout this replaces the row's star control,
               so the row gives no width to it until a finger asks for one. A
               rightward drag reveals nothing, because it commits nothing. -->
          <template v-if="touch">
            <div
              class="swipe-panel trailing"
              :class="{
                revealed: dragIntentFor(entry) === 'left',
                armed: dragIntentFor(entry) === 'left' && dragArmedFor(entry),
              }"
              aria-hidden="true"
            >
              {{ entry.is_starred ? "Unstar" : "Star" }}
            </div>
          </template>
          <div class="entry-surface">
            <!-- Decorative: the title carries the meaning. Lazy so covers are
                 only fetched for rows that actually come into view. No referrer:
                 an image CDN that refuses hotlinking answers 403 to this app's
                 own origin, which would hide every cover it serves. -->
            <img
              v-if="coverFor(entry)"
              class="entry-cover"
              :src="coverFor(entry) ?? ''"
              alt=""
              loading="lazy"
              referrerpolicy="no-referrer"
              @error="markCoverBroken(entry.id)"
            />
            <div class="entry-body">
              <span class="entry-title">{{ entry.title_zh ?? entry.title }}</span>
              <span v-if="entry.excerpt_zh ?? entry.excerpt" class="entry-excerpt">{{ entry.excerpt_zh ?? entry.excerpt }}</span>
              <span class="entry-meta">
                <!-- The author leads the row's meta line: avatar then name,
                     ahead of the feed label. A missing author or avatar is not
                     replaced with a placeholder — nothing is rendered and no
                     slot is reserved, so row height and the touch/pointer
                     control layout are unchanged. -->
                <img
                  v-if="entry.author && authorAvatarFor(entry)"
                  class="entry-author-avatar"
                  :src="authorAvatarFor(entry) ?? ''"
                  alt=""
                  loading="lazy"
                  referrerpolicy="no-referrer"
                  @error="markAvatarBroken(entry.id)"
                  :title="entry.author"
                />
                <span
                  v-if="entry.author"
                  class="entry-author"
                  :title="entry.author"
                >{{ entry.author }}</span>
                <span v-if="entry.author" class="entry-meta-sep">· </span>
                <FeedIcon
                  v-if="feedLabel(entry)"
                  :icon-url="feedInfo[entry.feed_id]?.icon_url ?? null"
                  :site-url="feedInfo[entry.feed_id]?.site_url ?? null"
                  :title="feedInfo[entry.feed_id]?.title ?? ''"
                  :feed-url="feedInfo[entry.feed_id]?.url ?? ''"
                  :size="12"
                  @error="() => {}"
                  class="entry-feed-icon"
                />
                <span v-if="feedLabel(entry)" class="entry-feed">{{ feedLabel(entry) }}</span>
                <span class="entry-date" :title="fullTime(entry)">{{ fmtTime(entry) }}</span>
                <span v-if="showsStarMark(entry)" class="entry-star-mark">
                  <span class="entry-star-glyph" aria-hidden="true">&#9733;</span>
                  <span class="sr-only">Starred</span>
                </span>
                <!-- The pointer layout's controls, in the meta line: a pointer
                     aims at a compact button and hovers to reveal one. A touch
                     row has neither. They sit here rather than beside the title
                     so the title and excerpt keep the row's full width — their
                     width is taken out of the feed label, which ellipsizes
                     (and is absent in a single-feed view) instead. -->
                <template v-if="!touch">
                  <button
                    class="star"
                    :class="{ starred: entry.is_starred }"
                    :title="entry.is_starred ? 'Unstar' : 'Star'"
                    :aria-label="entry.is_starred ? 'Unstar entry' : 'Star entry'"
                    @click.stop="emit('toggleStar', entry)"
                  >
                    {{ entry.is_starred ? "★" : "☆" }}
                  </button>
                  <!-- The row's whole action set, in one menu. The trigger is
                       revealed by the row being pointed at, being the cursor
                       row, or holding focus — see the styles below. -->
                  <RowMenu
                    :ref="(instance) => setRowMenu(entry.id, instance)"
                    :items="rowMenuItems(entry, index)"
                    trigger-title="Entry actions"
                    @select="(key) => emit('rowMenuSelect', entry, index, key)"
                  />
                </template>
              </span>
            </div>
          </div>
        </li>
        <li v-if="entries.length === 0" class="empty">
          <span class="empty-glyph" aria-hidden="true">{{ emptyGlyph }}</span>
          <span class="empty-title">{{ emptyTitle }}</span>
          <span class="empty-hint">{{ emptyHint }}</span>
          <button
            v-if="emptyAction"
            type="button"
            class="empty-action"
            @click="emptyAction.run()"
          >
            {{ emptyAction.label }}
          </button>
        </li>
        <!-- Always mounted so the observer wiring never has to be rebuilt;
             hidden only while there is nothing to scroll through. -->
        <li
          ref="sentinel"
          class="sentinel"
          :class="{ hidden: entries.length === 0 }"
          aria-live="polite"
        >
          <span v-if="loadingMore">Loading…</span>
          <span v-else-if="hasMore">Scroll for more</span>
          <span v-else>End of list</span>
        </li>
      </ul>
    </div>

    <!-- Wide only: the narrow layout dropped this line when its header moved
         to the foot of the list, and the bar carries only controls. -->
    <footer v-if="!narrow" class="list-footer">
      <span class="progress">{{ viewedCount }} / {{ total }} entries viewed</span>
    </footer>
  </section>
</template>

<style scoped>
.entry-list {
  display: flex;
  flex-direction: column;
  border-right: 1px solid #ddd;
  min-width: 0;
  /* Grid items default to min-height: auto, which keeps this column as tall
     as its content; opt out so the list below can scroll on its own. */
  min-height: 0;
  overflow: hidden;
}
.list-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 0.5rem;
  padding: 0.5rem 0.75rem;
  border-bottom: 1px solid #ddd;
}
/* Narrow: the header is the bottom bar. It keeps its controls and its wrapping
   (it has less width than before and must not clip an action out of reach), but
   `order` places it after the list so the list starts flush with the top of the
   screen and the controls sit in the thumb's reach. The border flips with it:
   a rule under the bar, not over it. DOM order stays header-first so the wide
   layout's focus order is untouched. */
.narrow-header {
  flex-wrap: wrap;
  row-gap: 0.4rem;
  order: 3;
  border-bottom: none;
  border-top: 1px solid #ddd;
}
.nav-toggle {
  border: 1px solid #ccc;
  background: #f5f5f5;
  border-radius: 4px;
  cursor: pointer;
  font-size: 1rem;
  line-height: 1;
  padding: 0.45rem 0.6rem;
}
.view-toggles {
  display: flex;
  gap: 4px;
}
.list-actions {
  display: flex;
  align-items: center;
  gap: 0.4rem;
}
/* The two toggles are icon-only, so they draw a box the way every other
   control in this row does: a bare glyph has no edge to read as a button. */
.view-toggles button {
  position: relative;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border: 1px solid #ccc;
  background: #f5f5f5;
  padding: 0.3rem 0.6rem;
  border-radius: 4px;
  cursor: pointer;
  line-height: 1;
  font-size: 1rem;
}
/* Narrow only: the scope's total unread count on the unread filter control.
   Absolute, so the control's box and the row's one-line fit are unchanged. */
.filter-badge {
  position: absolute;
  top: -0.4rem;
  right: -0.4rem;
  min-width: 1.05rem;
  padding: 0 0.2rem;
  border-radius: 999px;
  background: #2d7ff9;
  color: #fff;
  font-size: 0.65rem;
  line-height: 1.05rem;
  text-align: center;
  font-variant-numeric: tabular-nums;
  pointer-events: none;
}
/* A touch layout has no pointer to hover with, and a tap leaves the
   last-touched row stuck in its hover state on Android. Every hover rule in
   this component is therefore gated, and :active carries the feedback. */
@media (hover: hover) and (pointer: fine) {
  .view-toggles button:hover:not(.active) {
    background: #eaeaea;
  }
  .search-toggle:hover:not(.active) {
    background: #eaeaea;
  }
  .search-clear:hover {
    background: #eaeaea;
  }
  .feed-match:hover {
    background: #eef3fb;
  }
  .refresh-all:hover:not(:disabled) {
    background: #eaeaea;
  }
  .mark-rendered:hover:not(:disabled) {
    background: #e2edff;
  }
}
.view-toggles button.active {
  background: #2d7ff9;
  border-color: #2d7ff9;
  color: #fff;
}
/* The search control draws the same box its neighbours do. */
.search-toggle {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border: 1px solid #ccc;
  background: #f5f5f5;
  padding: 0.3rem 0.6rem;
  border-radius: 4px;
  cursor: pointer;
  line-height: 1;
  font-size: 1rem;
}
.search-toggle.active {
  background: #2d7ff9;
  border-color: #2d7ff9;
  color: #fff;
}
/* The query row: its own row in the list column after the header in DOM order.
   On the narrow layout the header is the bottom bar (`order: 3`), so this row
   keeps the default order and sits at the top of the screen, where the
   on-screen keyboard does not cover it — and outside `.list-body`, so a drag
   in the field can never arm the pull-to-refresh gesture. */
.search-row {
  display: flex;
  align-items: center;
  gap: 0.35rem;
  order: 0;
  flex: none;
  padding: 0.4rem 0.75rem;
  border-bottom: 1px solid #ddd;
}
.search-input {
  flex: 1;
  min-width: 0;
  font: inherit;
  padding: 0.3rem 0.5rem;
  border: 1px solid #ccc;
  border-radius: 4px;
}
.search-clear {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border: 1px solid #ccc;
  background: #f5f5f5;
  padding: 0.3rem 0.55rem;
  border-radius: 4px;
  cursor: pointer;
  line-height: 1;
}
/* Subscriptions matching the query: the first item of the scrolling list, so
   they scroll with the rows and never sit above them as a fixed bar. */
.feed-matches {
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding: 0.45rem 0.75rem;
  border-bottom: 1px solid #ddd;
  background: #fafafa;
}
.feed-matches-label {
  font-size: 0.72rem;
  letter-spacing: 0.04em;
  text-transform: uppercase;
  color: #666;
}
.feed-match {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 1px;
  width: 100%;
  border: none;
  background: none;
  font: inherit;
  text-align: left;
  padding: 0.3rem 0.35rem;
  border-radius: 4px;
  cursor: pointer;
}
.feed-match-title {
  font-weight: 600;
}
.feed-match-url {
  font-size: 0.78rem;
  color: #666;
  overflow-wrap: anywhere;
}
.refresh-all {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border: 1px solid #ccc;
  background: #f5f5f5;
  padding: 0.3rem 0.6rem;
  border-radius: 4px;
  cursor: pointer;
}
/* The state the label used to carry: a spin while a refresh is in flight. */
.refresh-all .glyph.spinning {
  animation: refresh-spin 900ms linear infinite;
}
@keyframes refresh-spin {
  to {
    transform: rotate(360deg);
  }
}
@media (prefers-reduced-motion: reduce) {
  .refresh-all .glyph.spinning,
  .pull-glyph.spinning {
    animation: none;
  }
}
.refresh-all:disabled {
  opacity: 0.6;
  cursor: default;
}
.mark-rendered {
  display: inline-flex;
  align-items: center;
  gap: 0.1rem;
  border: 1px solid #2d7ff9;
  background: #f2f7ff;
  color: #1d5fc4;
  padding: 0.3rem 0.6rem;
  border-radius: 4px;
  cursor: pointer;
}
.mark-rendered:disabled {
  opacity: 0.45;
  cursor: default;
}
/* The scroll port and the slot behind it. The slot is the list's own box, so
   the hint below can sit behind the rows and be revealed by the list moving
   down rather than by a bar that pushes them around. */
.list-body {
  position: relative;
  display: flex;
  flex-direction: column;
  flex: 1;
  min-height: 0;
  /* The list translates down by the pull's slot while a refresh runs, and it
     is a positioned element with its own background; without clipping here it
     paints over the control bar (the bottom bar on the narrow layout) and
     hides its buttons and counts for the whole run. */
  overflow: hidden;
}
/* What the finger is doing, and then the refresh it asked for. Its height is
   the distance the list has moved, so it is exactly the gap that is showing —
   it is never partially covered and never overflows the gap. */
.pull-hint {
  position: absolute;
  top: 0;
  left: 0;
  right: 0;
  /* Below the list (which is the positioned element above it): the hint is
     revealed, never overlaid. */
  z-index: 0;
  /* The same travel as the list, so the two move as one: the words are neither
     left behind while the list slides down nor uncovered after it has gone
     back up. Off while the finger owns the slot, which is the one moment the
     height has to track the touch exactly. */
  transition: height 200ms ease-out, opacity 160ms ease-out, visibility 200ms;
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 0.4rem;
  box-sizing: border-box;
  overflow: hidden;
  background: #f6f8fb;
  color: #5b6472;
  font-size: 0.8rem;
  /* It lives behind the list, which is what receives the touch. */
  pointer-events: none;
}
.pull-hint.following {
  transition: none;
}
.pull-glyph {
  display: inline-block;
  font-size: 0.95rem;
  line-height: 1;
  /* The glyph follows the finger; a refresh in progress spins it instead. */
  transition: transform 120ms ease-out;
}
.pull-glyph.spinning {
  animation: refresh-spin 900ms linear infinite;
}
.entries {
  list-style: none;
  margin: 0;
  padding: 0;
  overflow-y: auto;
  flex: 1;
  min-height: 0;
  /* Positioned and opaque so it paints over the hint behind it — without
     these the absolutely positioned hint would sit on top of the rows. */
  position: relative;
  z-index: 1;
  background: #fff;
  /* How the list gets back from a pull (or settles into the refresh's slot).
     Off while the finger owns it, so the list cannot lag behind the touch. */
  transition: transform 200ms ease-out;
}
.entries.following {
  transition: none;
}
.entry {
  /* The surface fills the row and translates while it is dragged; the panels
     behind it are what the drag reveals. */
  position: relative;
  display: flex;
  align-items: stretch;
  /* Fixed height is what keeps lazy image loading from shifting the rows the
     reader is looking at: a cover arriving late cannot resize its row.
     The number is the worst case, not an arbitrary preference: 2-line title
     (2 x 1.35 x 16px = 44) + 2-line excerpt (2 x 1.35 x 13px = 36) + meta line
     (15) + gaps (5) + vertical padding (18) lands at ~118px, so 120 leaves a
     couple of pixels of slack for line-box rounding. Expressed in rem (7.5rem
     at the default 16px root) so the row scales with the root font size the
     same way the title, excerpt, and meta line do. Undersizing it lets the
     meta line paint over the next row; `overflow: hidden` is the backstop for
     larger system fonts. */
  height: 7.5rem;
  overflow: hidden;
  box-sizing: border-box;
  /* The pointer layout's row-level batch action floats over the row on hover
     instead of taking a flex column, so the row layout does not pay for a
     control the reader only uses occasionally. */
  border-bottom: 1px solid #eee;
  cursor: pointer;
  /* Vertical scrolling stays the browser's; the horizontal axis is ours. */
  touch-action: pan-y;
}
/* A long press on a touch row is the row's menu, so the row's text must not
   start a selection instead. */
.entry.touch-row {
  user-select: none;
  -webkit-touch-callout: none;
}
.entry-surface {
  display: flex;
  align-items: flex-start;
  gap: 0.6rem;
  flex: 1;
  min-width: 0;
  padding: 0.55rem 0.75rem;
  box-sizing: border-box;
  /* Opaque, so the panels behind it are only visible where a drag has moved
     it aside. */
  background: #fff;
  transform: translateX(var(--drag-x, 0px));
}
.entry-surface,
.swipe-panel {
  /* A drag must not fight the browser's own scroll animation. */
  transition: transform 120ms ease-out;
}
.entry.dragging .entry-surface,
.entry.dragging .swipe-panel {
  transition: none;
}
.entry.dragging .entry-surface {
  /* The finger owns the surface: no text selection under it either. */
  user-select: none;
}
/* What the drag would commit. Behind the surface, in the direction the finger
   is pulling the row away from. */
.swipe-panel {
  position: absolute;
  inset: 0;
  display: flex;
  align-items: center;
  padding: 0 1rem;
  font-size: 0.8rem;
  font-weight: 600;
  opacity: 0;
  pointer-events: none;
}
.swipe-panel.revealed {
  opacity: 1;
}
/* The drag shows its action before it commits, and says when a release would
   actually commit: a drag still short of the distance reads as "it didn't
   work" unless the panel distinguishes the two states. */
.swipe-panel.armed {
  font-weight: 800;
}
.swipe-panel.trailing {
  justify-content: flex-end;
  background: #fff4d8;
  color: #8a6508;
}
.swipe-panel.trailing.armed {
  background: #8a6508;
  color: #fff;
}
@media (hover: hover) and (pointer: fine) {
  .entry:hover .entry-surface {
    background: #f5f7fa;
  }
}
.entry:active .entry-surface {
  background: #eef2f7;
}
.entry.narrow-row {
  /* The row is a tap target, so it must be at least as tall as one even when
     its content is short; the existing fixed height already exceeds 44px. */
  min-height: 44px;
}
.entry.active .entry-surface {
  background: #e3efff;
}
/* A starred row says so before the reader reaches its star control: a warm
   wash and a gold rule down the leading edge. The rule is an inset shadow so
   the surface keeps its exact box under the drag's translateX, and the states
   already on the surface are given explicit variants rather than left to the
   cascade — the generic hover, press and selection rules above all sit at the
   same specificity as the base rule and would otherwise win by order alone. */
.entry.starred .entry-surface {
  background: #fffdf4;
  box-shadow: inset 3px 0 0 #d4a017;
}
@media (hover: hover) and (pointer: fine) {
  .entry.starred:hover .entry-surface {
    background: #fdf7e4;
  }
}
.entry.starred:active .entry-surface {
  background: #f7f0da;
}
/* The open entry keeps the selection's blue; the gold rule stays, so a
   starred row that is also the one being read still reads as starred. */
.entry.starred.active .entry-surface {
  background: #e3efff;
}
.entry-cover {
  /* Stretched rather than sized: the row height is fixed, so the cover simply
     fills the row's interior and the two can never drift apart. */
  flex: 0 0 5.25rem;
  width: 5.25rem;
  align-self: stretch;
  height: auto;
  object-fit: cover;
  border-radius: 4px;
  background: #f0f0f0;
  /* Decorative, so it is not a target either: a press that lands here belongs
     to the row, and — measured on Android — Chromium treats an image under the
     finger as its own long-press gesture, firing `contextmenu` and
     `pointercancel` around the moment the row's own long-press timer elapses.
     Removing the image from the hit test removes that race; `@error` and lazy
     loading do not depend on hit testing. See this change's design.md. */
  pointer-events: none;
}
.entry-body {
  display: flex;
  flex-direction: column;
  gap: 0.15rem;
  flex: 1;
  min-width: 0;
  min-height: 0;
  overflow: hidden;
}
.entry-title {
  font-weight: 600;
}
/* Two lines max for both, so a long title or excerpt cannot stretch the row.
   max-height is the fallback for engines without -webkit-line-clamp. */
.entry-title,
.entry-excerpt {
  display: -webkit-box;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
  overflow: hidden;
  max-height: 2.7em;
  line-height: 1.35;
}
.entry-excerpt {
  color: #555;
  font-size: 0.82rem;
  /* May shrink when a taller title or a larger system font eats the budget:
     losing the tail of the excerpt is better than losing the feed and time. */
  flex: 0 1 auto;
  min-height: 0;
}
.entry.unread .entry-title::before {
  content: "● ";
  color: #2d7ff9;
  font-size: 0.7em;
  vertical-align: middle;
}
.entry-meta {
  display: flex;
  align-items: center;
  gap: 0.3rem;
  margin-top: auto;
  font-size: 0.75rem;
  line-height: 1.2;
  color: #888;
  min-width: 0;
  flex-shrink: 0;
}
.entry-author-avatar {
  width: 1rem;
  height: 1rem;
  border-radius: 50%;
  object-fit: cover;
  flex-shrink: 0;
}
.entry-author {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  min-width: 0;
}
.entry-meta-sep {
  flex-shrink: 0;
}
.entry-feed {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.entry-feed + .entry-date::before {
  content: "· ";
}
.entry-date {
  flex-shrink: 0;
}
/* A touch row's starred state, once the row no longer carries a star button.
   The glyph is decorative; the label beside it is what a screen reader reads.
   The amber chip sits on the glyph alone, so the "· " separator in front of
   it stays on the row's background instead of being swallowed by it. */
.entry-star-mark {
  flex-shrink: 0;
}
.entry-star-glyph {
  color: #9a6a00;
  background: #fdf1d0;
  border-radius: 4px;
  font-weight: 700;
  padding: 0 0.15rem;
}
.entry-date + .entry-star-mark::before,
.entry-feed + .entry-star-mark::before {
  content: "· ";
  color: #888;
}
.sr-only {
  position: absolute;
  width: 1px;
  height: 1px;
  padding: 0;
  margin: -1px;
  overflow: hidden;
  clip: rect(0, 0, 0, 0);
  white-space: nowrap;
  border: 0;
}
.star {
  border: none;
  background: transparent;
  cursor: pointer;
  font-size: 0.95rem;
  line-height: 1;
  padding: 0.1rem 0.2rem;
  border-radius: 4px;
  color: #999;
  flex-shrink: 0;
  /* The meta line packs left, so the pair of controls (this button and the
     menu trigger after it) is pushed to the line's trailing edge rather than
     sitting wherever the feed label and time happen to end. */
  margin-left: auto;
}
@media (hover: hover) and (pointer: fine) {
  .star:hover {
    background: #eee;
    color: #d4a017;
  }
}
/* The starred star carries the amber treatment: a deep-gold, bold glyph on a
   light chip, so the state reads in a dense list where #d4a017 alone did not.
   The chip is set after the generic hover rule above, so hovering a starred
   star must deepen it itself rather than let the gray wash it out. */
.star.starred {
  color: #9a6a00;
  background: #fdf1d0;
  font-weight: 700;
}
@media (hover: hover) and (pointer: fine) {
  .star.starred:hover {
    background: #f7e3b0;
    color: #9a6a00;
  }
}
/* The row's actions trigger. Revealed by the row being pointed at, by the row
   the cursor is on, and by the row that holds keyboard focus — a tab stop the
   reader cannot see is worse than no tab stop. Outside a pointer layout the
   row renders no trigger at all.

   The trigger is a child component's button, hence :deep. */
.entry :deep(.row-menu-trigger) {
  opacity: 0;
  /* An invisible control must not be a target either; pointing at the row is
     what reveals it, and that happens before the click lands. */
  pointer-events: none;
}
.entry:hover :deep(.row-menu-trigger),
.entry.active :deep(.row-menu-trigger),
.entry:focus-within :deep(.row-menu-trigger),
.entry :deep(.row-menu-trigger[aria-expanded="true"]) {
  opacity: 1;
  pointer-events: auto;
}
@media (hover: hover) and (pointer: fine) {
  .entry :deep(.row-menu-trigger:focus-visible) {
    outline: 2px solid #2d7ff9;
    outline-offset: 1px;
  }
}
/* The empty list. A sentence left at the top of a blank column reads as an
   error; this is centred in what the reader is looking at, says which of the
   four empties it is, and offers the one action that would change it. */
.empty {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 0.3rem;
  box-sizing: border-box;
  /* Of the scroll port, so the block is centred in the column rather than at
     the top of an empty one. If a browser refuses to resolve it against the
     flex item, the block falls back to sitting at the top — legible either
     way, which is why nothing depends on it. */
  min-height: 100%;
  padding: 2rem 1.5rem;
  text-align: center;
}
.empty-glyph {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 3rem;
  height: 3rem;
  margin-bottom: 0.35rem;
  border-radius: 50%;
  background: #f1f4f9;
  color: #98a2b3;
  font-size: 1.35rem;
  line-height: 1;
}
.empty-title {
  font-size: 0.98rem;
  font-weight: 600;
  color: #374151;
}
.empty-hint {
  max-width: 24rem;
  font-size: 0.85rem;
  line-height: 1.5;
  color: #6b7280;
}
.empty-action {
  margin-top: 0.8rem;
  border: 1px solid #2d7ff9;
  background: #2d7ff9;
  color: #fff;
  padding: 0.45rem 1rem;
  border-radius: 6px;
  font-size: 0.875rem;
  cursor: pointer;
}
.empty-action:disabled {
  opacity: 0.6;
  cursor: default;
}
@media (hover: hover) and (pointer: fine) {
  .empty-action:hover:not(:disabled) {
    background: #1d5fc4;
    border-color: #1d5fc4;
  }
}
.sentinel {
  padding: 0.6rem 0.75rem;
  text-align: center;
  color: #888;
  font-size: 0.78rem;
  font-style: italic;
}
.sentinel.hidden {
  display: none;
}
.list-footer {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 0.5rem;
  padding: 0.4rem 0.75rem;
  border-top: 1px solid #ddd;
  font-size: 0.78rem;
  color: #666;
  flex-shrink: 0;
}
</style>
