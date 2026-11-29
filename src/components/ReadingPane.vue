<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import type { Entry, Feed } from "../api";
import { useHorizontalDrag } from "../lib/gestures";

const props = defineProps<{
  entry: Entry | null;
  feed: Feed | null;
  /** True on the one-pane layout, where this component is a whole screen and
   *  therefore needs its own way back to the list. */
  narrow?: boolean;
  /** True where the primary pointer is a finger: horizontal swipes switch
   *  entries and the controls are sized to be tapped. */
  touch?: boolean;
  /** Unread entries left in the selection whose list this screen was opened
   *  from, or null where the selection has no unread state (the Starred
   *  shelf). Rendered in the header's first slot. */
  unread?: number | null;
  /** True where the platform offers a back action of its own — an Android back
   *  button or gesture, which the application already unwinds — so a control
   *  of ours would only duplicate it. */
  hasSystemBack?: boolean;
  /** Whether a previous / next entry exists, so the screen can say so: a swipe
   *  is not something a reader can discover from an absence. */
  hasPrevious?: boolean;
  hasNext?: boolean;
}>();

const emit = defineEmits<{
  toggleRead: [];
  /** The open entry's star, so starring does not require leaving the article. */
  toggleStar: [];
  openLink: [url: string];
  /** Narrow layout only: return to the entry list. */
  close: [];
  /** Previous or next entry, on a touch layout: a swipe to either side. */
  previous: [];
  next: [];
}>();

const contentEl = ref<HTMLElement | null>(null);

/** Whether the header's first slot carries the back control. Only where the
 *  screen is a whole screen and the platform gives the reader no other way
 *  back: everywhere else that slot holds the unread figure instead. */
const showsBackControl = computed(
  () => props.narrow === true && props.hasSystemBack !== true,
);

/** Whether there is anything left to report. Nothing unread is not "0 unread":
 *  the figure disappears, as the sidebar's badges do. */
const showsUnread = computed(
  () =>
    props.narrow === true &&
    !showsBackControl.value &&
    typeof props.unread === "number" &&
    props.unread > 0,
);

/** The figure as a reader sees it, and as a screen reader hears it. The
 *  visible form is the badge shape the sidebar uses (a number and its unit);
 *  the accessible name says what the number counts, because "12 unread" alone
 *  does not say which list. */
const unreadText = computed(() => `${props.unread ?? 0} unread`);
const unreadLabel = computed(() => {
  const n = props.unread ?? 0;
  return `${n} unread ${n === 1 ? "entry" : "entries"} in this list`;
});

/** Scroll the article by whole screens. The keys belong to the container, so
 *  this is a plain method it calls rather than a listener of our own. */
function scrollByScreens(screens: number) {
  const el = contentEl.value;
  if (!el) return;
  el.scrollTop += screens * el.clientHeight;
}

/**
 * Swiping the article switches entries: leftward is the next one, rightward the
 * previous one, matching the direction the pages would turn.
 *
 * The gutter is doubled here rather than left at the row default, because the
 * article sits against the screen edge with no row-level scroll competing for
 * the same finger, so a drag is more likely to begin right at the edge where
 * the system back gesture lives.
 */
const { onPointerDown: startDrag } = useHorizontalDrag({
  enabled: () => props.touch === true,
  gutter: 2 * 32,
  onCommit: (_target, direction) => {
    if (direction === "left") emit("next");
    else emit("previous");
  },
});

// A new entry starts at its beginning. Post-render, so the measurement is of
// the content that just landed.
watch(
  () => props.entry?.id,
  () => {
    if (contentEl.value) contentEl.value.scrollTop = 0;
  },
  { flush: "post" },
);

/**
 * Make the entry's own media usable without making it intrusive.
 *
 * A publisher's `<video>` often ships without `controls`, which in a webview is
 * an element only a script could start, and with a `preload` of its own that
 * would download the whole file the moment the entry is opened. The sanitizer
 * drops `autoplay` and `preload` for that reason, so all that is left is to
 * give the element controls, keep it inline on a touch device, and let the
 * reader decide when it plays.
 */
function prepareMedia() {
  const root = contentEl.value;
  if (!root) return;
  for (const el of root.querySelectorAll("video, audio")) {
    el.setAttribute("controls", "");
    el.setAttribute("preload", "metadata");
    el.setAttribute("playsinline", "");
  }
}

onMounted(prepareMedia);
// The pane is reused for the next entry, so the elements that need this are not
// the ones the mount saw.
watch(() => props.entry?.content_html, prepareMedia, { flush: "post" });

defineExpose({ scrollByScreens });
</script>

<template>
  <section class="reading-pane">
    <template v-if="entry">
      <header class="pane-header" :class="{ 'narrow-header': props.narrow }">
        <button
          v-if="showsBackControl"
          type="button"
          class="btn back touch-target"
          aria-label="Back to entry list"
          @click="emit('close')"
        >
          <span aria-hidden="true">&#8592;</span>
        </button>
        <!-- On a platform with its own back action the first slot is free, and
             how much of the selection is still unread is worth more than a
             second back button. Plain text, not a control. -->
        <p v-else-if="showsUnread" class="pane-unread" :aria-label="unreadLabel">
          {{ unreadText }}
        </p>
        <!-- The visible form of what the swipe does, disabled at each end.
             The reading screen is the only place a touch reader can learn the
             swipe exists. -->
        <div v-if="props.touch" class="pane-steps">
          <button
            type="button"
            class="btn step touch-target"
            aria-label="Previous entry"
            :disabled="!props.hasPrevious"
            @click="emit('previous')"
          >
            &#8249;
          </button>
          <button
            type="button"
            class="btn step touch-target"
            aria-label="Next entry"
            :disabled="!props.hasNext"
            @click="emit('next')"
          >
            &#8250;
          </button>
        </div>
        <div class="pane-meta">
          <h2 class="pane-title">{{ entry.title }}</h2>
          <p class="pane-sub">
            <span v-if="feed">{{ feed.title }}</span>
            <span v-if="entry.published_at">
              · {{ new Date(entry.published_at).toLocaleString() }}
            </span>
          </p>
        </div>
        <div class="pane-actions">
          <!-- On every layout: the pane is where an article is actually read,
               so its star should not require going back to the list. -->
          <button
            type="button"
            class="btn star-toggle"
            :class="{ starred: entry.is_starred, 'touch-target': props.touch }"
            :aria-label="entry.is_starred ? 'Unstar entry' : 'Star entry'"
            :title="entry.is_starred ? 'Unstar' : 'Star'"
            :aria-pressed="entry.is_starred"
            @click="emit('toggleStar')"
          >
            {{ entry.is_starred ? "★" : "☆" }}
          </button>
          <a
            v-if="entry.link"
            class="btn"
            :href="entry.link"
            target="_blank"
            rel="noopener noreferrer"
            @click.prevent="emit('openLink', entry.link)"
          >
            Open original
          </a>
          <button
            class="btn"
            :aria-label="entry.is_read ? 'Mark entry unread' : 'Mark entry read'"
            @click="emit('toggleRead')"
          >
            Mark {{ entry.is_read ? "unread" : "read" }}
          </button>
        </div>
      </header>
      <!-- content_html is sanitized with ammonia in the Rust backend before storage -->
      <article
        ref="contentEl"
        class="content"
        v-html="entry.content_html"
        @pointerdown="startDrag($event, { key: 'article' })"
      ></article>
    </template>
    <p v-else class="placeholder">Select an entry to read.</p>
  </section>
</template>

<style scoped>
.reading-pane {
  display: flex;
  flex-direction: column;
  min-width: 0;
  min-height: 0;
  overflow: hidden;
}
.pane-header {
  display: flex;
  justify-content: space-between;
  align-items: flex-start;
  gap: 1rem;
  padding: 0.75rem 1rem;
  border-bottom: 1px solid #ddd;
  flex-shrink: 0;
}
/* Narrow: the header is a screen header, so it wraps instead of squeezing the
   title to nothing beside the actions. */
.narrow-header {
  flex-wrap: wrap;
  row-gap: 0.4rem;
}
.narrow-header .pane-meta {
  flex: 1 1 12rem;
  min-width: 0;
}
.narrow-header .pane-actions {
  flex-wrap: wrap;
}
.pane-title {
  margin: 0 0 0.25rem;
  font-size: 1.1rem;
}
.pane-sub {
  margin: 0;
  color: #777;
  font-size: 0.85rem;
}
.pane-actions {
  display: flex;
  gap: 0.5rem;
  flex-shrink: 0;
}
.btn {
  border: 1px solid #ccc;
  background: #f5f5f5;
  padding: 0.35rem 0.7rem;
  border-radius: 4px;
  cursor: pointer;
  font-size: 0.85rem;
  color: inherit;
  text-decoration: none;
}
.star-toggle {
  font-size: 1rem;
  line-height: 1;
  min-width: 2.25rem;
}
.star-toggle.starred {
  color: #d4a017;
}
.back {
  /* A screen-level control on the narrow layout: it has to be tappable. */
  font-size: 1rem;
  line-height: 1;
}
.pane-unread {
  /* Where the back control would be, on a platform that has its own: the
     sidebar badge's shape, muted like the pane's subtitle, and deliberately
     not sized for a fingertip because it does nothing when tapped. It does
     take the step buttons' height, so its text sits on their centre line
     instead of drifting down beside them. */
  margin: 0;
  flex-shrink: 0;
  align-self: flex-start;
  display: flex;
  align-items: center;
  min-height: 2.75rem;
  white-space: nowrap;
  font-size: 0.85rem;
  color: #777;
}
@media (hover: hover) and (pointer: fine) {
  .btn:hover {
    background: #eaeaea;
  }
}
.content {
  padding: 1rem 1.25rem;
  overflow-y: auto;
  line-height: 1.6;
  flex: 1;
  min-height: 0;
  /* Vertical scrolling stays native; the horizontal axis belongs to the entry
     swipe. Text selection is unaffected by `touch-action`. */
  touch-action: pan-y;
}
.content :deep(img),
.content :deep(video),
.content :deep(audio) {
  max-width: 100%;
}
.content :deep(a) {
  color: #2d7ff9;
}
.placeholder {
  margin: auto;
  color: #888;
  font-style: italic;
}
</style>
