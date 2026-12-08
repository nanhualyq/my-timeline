<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import type { Entry, Feed } from "../api";
import { useHorizontalDrag, COMMIT_NAVIGATION } from "../lib/gestures";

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
   *  shelf). Rendered in the foot bar's first slot. */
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
  /** The pane's action-menu control was activated: the application owns the menu
   *  (and the sheet it is drawn in), so this only reports the request. */
  openMenu: [];
  /** Narrow layout only: return to the entry list. */
  close: [];
  /** Previous or next entry, on a touch layout: a swipe to either side. */
  previous: [];
  next: [];
}>();

const contentEl = ref<HTMLElement | null>(null);

/** Whether the foot bar's first slot carries the back control. Only where the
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
 * The distance is a finger's, not the pane's: a page turn is undone by the same
 * swipe in reverse, so it needs no deliberate drag, and a tablet should not
 * demand more travel than a phone. The edge gutter stays at the row default —
 * 32 px already covers the operating system's back-gesture inset, and doubling
 * it would be the largest cost left in the gesture.
 */
const {
  offset: swipeOffset,
  armed: swipeArmed,
  onPointerDown: startDrag,
} = useHorizontalDrag({
  enabled: () => props.touch === true,
  commit: () => ({ left: COMMIT_NAVIGATION, right: COMMIT_NAVIGATION }),
  onCommit: (_target, direction) => {
    if (direction === "left") emit("next");
    else emit("previous");
  },
});

/**
 * What the swipe in progress would do, for the hint the pane draws over the
 * article — or null when there is nothing to say: no drag, or a direction with
 * no entry in it.
 *
 * The pane is otherwise the one gesture in the application with no visible
 * response until it commits, which is how a reader ends up dragging blind and
 * being surprised by the entry changing.
 */
const swipeHint = computed(() => {
  const dx = swipeOffset.value;
  const direction = dx < 0 ? "left" : dx > 0 ? "right" : null;
  if (direction === null) return null;
  const available = direction === "left" ? props.hasNext : props.hasPrevious;
  if (!available) return null;
  return {
    direction,
    label: direction === "left" ? "Next entry" : "Previous entry",
    armed: swipeArmed.value === direction,
    // How far along the commit distance the finger is, which is what the hint's
    // weight follows: it says "you are halfway" before it says "release".
    progress: Math.min(1, Math.abs(dx) / COMMIT_NAVIGATION),
  };
});

/** The entry whose lead image failed to load, by id: the pane is reused for the
 *  next entry, and a broken cover on one must not hide the next one's. */
const failedCoverFor = ref<number | null>(null);

// A new entry starts at its beginning. Post-render, so the measurement is of
// the content that just landed.
watch(
  () => props.entry?.id,
  () => {
    if (contentEl.value) contentEl.value.scrollTop = 0;
    // A cover that failed on the entry we just left must not hide this one's,
    // and a failure that was the network's does not outlive the visit: coming
    // back to the entry tries again.
    failedCoverFor.value = null;
  },
  { flush: "post" },
);

/** What counts as the body carrying media of its own: every media element the
 *  sanitizer lets through, `img` included. A body with one of these already
 *  shows the reader a picture, so a lead cover would be a second copy of it. */
const BODY_MEDIA_SELECTOR = "img, picture, video, audio";

/**
 * Whether the stored body carries media of its own.
 *
 * Parsed through a detached `<template>`, whose content is inert: an `<img>` in
 * feed markup is not requested here and nothing in it runs. The check reads the
 * same string `v-html` renders, so its answer cannot disagree with what the
 * reader is looking at — and it is memoized on `content_html` rather than on the
 * entry, because a star or read toggle must not reparse the article.
 */
const bodyHasMedia = computed(() => {
  const html = props.entry?.content_html ?? "";
  if (!html) return false;
  const template = document.createElement("template");
  template.innerHTML = html;
  return template.content.querySelector(BODY_MEDIA_SELECTOR) !== null;
});

/**
 * The image the article leads with, or null when it needs none.
 *
 * An entry's cover comes from the feed's own metadata as often as from its body,
 * so a text-only body can be opened next to a thumbnail the list already showed
 * and nothing else. This is that picture, drawn at reading size. A body that
 * carries media of its own keeps it: the feed has already said what the article
 * looks like, and showing the cover as well would duplicate it.
 */
const leadCover = computed(() => {
  const entry = props.entry;
  if (!entry || !entry.image_url) return null;
  if (entry.id === failedCoverFor.value) return null;
  return bodyHasMedia.value ? null : entry.image_url;
});

/** A lead image that does not resolve is dropped, exactly as a row's broken
 *  cover is: no placeholder, no broken-image indicator, body untouched. */
function coverFailed() {
  failedCoverFor.value = props.entry?.id ?? null;
}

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

/**
 * The article's text, as the reader is looking at it.
 *
 * `innerText` rather than anything derived from `content_html`: it is the
 * rendered text, so paragraph, heading, list and `pre` boundaries are line
 * breaks, `<br>` counts, and markup the screen hides (scripts, stylesheets,
 * `display:none`) contributes nothing. That is what "share the article text"
 * means, and it is why the pane — which owns the rendered element — is where
 * the text is read, while the payload around it is assembled in `lib/share.ts`.
 *
 * Empty when the pane has not rendered, which cannot happen while the menu it
 * is requested from is reachable.
 *
 * Read from the body element rather than the whole scroll port: on a narrow
 * layout the entry's title is rendered inside the port (it scrolls with the
 * article), and the share payload carries that title separately — once, ahead
 * of the text. The body element is also exactly the stored markup, so the
 * answer cannot differ between layouts.
 */
function articleText(): string {
  const root = contentEl.value?.querySelector<HTMLElement>(".content-html");
  const text = root?.innerText;
  return typeof text === "string" ? text : "";
}

defineExpose({ scrollByScreens, articleText });
</script>

<template>
  <section class="reading-pane">
    <template v-if="entry">
      <header class="pane-header" :class="{ 'narrow-header': props.narrow }">
        <!-- The bar's lead slot: the narrow layout's way back, or the
             selection's unread figure. On a narrow layout this is the foot
             bar's first element, so it stays one element whether it holds a
             control or only text. -->
        <div v-if="showsBackControl || showsUnread" class="pane-lead">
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
          <p v-else class="pane-unread" :aria-label="unreadLabel">
            {{ unreadText }}
          </p>
        </div>
        <div class="pane-meta">
          <!-- The title is the link to the original article: a reader who wants
               the publisher's page taps the thing whose name they are already
               reading. Kept as an anchor with a real href so the platform's own
               link actions (copy the address, open from a context menu) still
               apply; the click goes through `openLink`, which is what hands the
               URL to the external browser.

               Wide only: on a narrow layout the same title is rendered at the
               top of the scrolling article instead (see the copy inside
               `.content`), so it scrolls away with the text and the bar carries
               only the meta line and the controls. The two copies must stay in
               step — only one is ever in the DOM. -->
          <h2 v-if="!props.narrow" class="pane-title">
            <a
              v-if="entry.link"
              class="pane-title-link"
              :href="entry.link"
              target="_blank"
              rel="noopener noreferrer"
              @click.prevent="emit('openLink', entry.link)"
              >{{ entry.title }}</a
            >
            <template v-else>{{ entry.title }}</template>
          </h2>
          <p class="pane-sub">
            <span v-if="feed">{{ feed.title }}</span>
            <span v-if="entry.published_at">
              · {{ new Date(entry.published_at).toLocaleString() }}
            </span>
          </p>
        </div>
        <div class="pane-actions">
          <!-- The visible form of what the swipe does, disabled at each end.
               The reading screen is the only place a touch reader can learn the
               swipe exists — so a wide touch layout keeps them as shortcuts,
               while a narrow bar leaves that job to the swipe's own hint and
               to the menu, where one more control would not fit. -->
          <div v-if="props.touch && !props.narrow" class="pane-steps">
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
          <!-- On every layout: the pane is where an article is actually read,
               so its star should not require going back to the list — and so it
               is the one article action that stays inline — in the header on a
               wide layout, in the foot bar on a narrow one — rather than
               moving into the menu. Drawn as a glyph alone, the way a row draws
               its star. -->
          <button
            type="button"
            class="icon-toggle star-toggle"
            :class="{ starred: entry.is_starred, 'touch-target': props.touch }"
            :aria-label="entry.is_starred ? 'Unstar entry' : 'Star entry'"
            :title="entry.is_starred ? 'Unstar' : 'Star'"
            :aria-pressed="entry.is_starred"
            @click="emit('toggleStar')"
          >
            {{ entry.is_starred ? "★" : "☆" }}
          </button>
          <!-- Read state as a glyph: an open eye once the entry is read, struck
               through while it is unread. The accessible name says what
               activating it does, so the control claims no pressed state and
               needs no text label. A wide layout keeps it inline; the narrow
               layout folds it into the menu below. -->
          <button
            v-if="!props.narrow"
            type="button"
            class="icon-toggle read-toggle"
            :class="{ 'touch-target': props.touch }"
            :aria-label="entry.is_read ? 'Mark entry unread' : 'Mark entry read'"
            :title="entry.is_read ? 'Mark unread' : 'Mark read'"
            @click="emit('toggleRead')"
          >
            <svg
              v-if="entry.is_read"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="1.75"
              stroke-linecap="round"
              stroke-linejoin="round"
              aria-hidden="true"
              focusable="false"
            >
              <path d="M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7-10-7-10-7Z" />
              <circle cx="12" cy="12" r="3" />
            </svg>
            <svg
              v-else
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="1.75"
              stroke-linecap="round"
              stroke-linejoin="round"
              aria-hidden="true"
              focusable="false"
            >
              <path d="M10.73 5.08A10.43 10.43 0 0 1 12 5c6.5 0 10 7 10 7a13.16 13.16 0 0 1-1.67 2.68" />
              <path d="M6.61 6.61A13.5 13.5 0 0 0 2 12s3.5 7 10 7a9.74 9.74 0 0 0 5.39-1.61" />
              <path d="M9.9 9.9a3 3 0 0 0 4.2 4.2" />
              <path d="m2 2 20 20" />
            </svg>
          </button>
          <!-- The rest of the pane's actions. One control on every layout: on a
               narrow bar a fifth button would leave the feed-and-date line
               unreadable, and on a wide one this is where sharing is reachable
               at all. The name is the menu's, not the glyph's. -->
          <button
            type="button"
            class="icon-toggle menu-toggle"
            :class="{ 'touch-target': props.touch }"
            aria-label="Entry actions"
            aria-haspopup="menu"
            title="Entry actions"
            @click="emit('openMenu')"
          >
            <span aria-hidden="true">&#8943;</span>
          </button>
        </div>
      </header>
      <!-- The hint is a picture of the gesture, so it is hidden from assistive
           technology: the action menu's previous and next items are what a
           screen reader uses, and they say the same thing in words. -->
      <div class="pane-body">
        <article
          ref="contentEl"
          class="content"
          @pointerdown="startDrag($event, { key: 'article' })"
        >
          <!-- Narrow only: the title begins the scrolling article, so it leaves
               the fixed bar entirely and scrolls with the text — the same link
               markup the wide header renders, kept in step with it above. It is
               a heading for a reader, but not article text for the share:
               `articleText()` reads the body element, so the title travels
               once, ahead of the text, exactly as on a wide layout. -->
          <h2 v-if="props.narrow" class="pane-title">
            <a
              v-if="entry.link"
              class="pane-title-link"
              :href="entry.link"
              target="_blank"
              rel="noopener noreferrer"
              @click.prevent="emit('openLink', entry.link)"
              >{{ entry.title }}</a
            >
            <template v-else>{{ entry.title }}</template>
          </h2>
          <!-- The feed's own picture, when the body carries none. It sits inside
               the scroll port so it scrolls with the text while the fixed
               chrome — the header on a wide layout, the foot bar on a narrow
               one — stays put; `alt` names the entry once, the way the
               collectors' own body image does. -->
          <figure v-if="leadCover" class="lead-cover">
            <!-- No referrer, for the same reason as a row's cover: an image
                 CDN that refuses hotlinking answers 403 to this app's own
                 origin. -->
            <img
              :src="leadCover"
              :alt="entry.title"
              decoding="async"
              referrerpolicy="no-referrer"
              @error="coverFailed"
            />
          </figure>
          <!-- content_html is sanitized with ammonia in the Rust backend before storage -->
          <div class="content-html" v-html="entry.content_html"></div>
        </article>
        <div
          v-if="swipeHint"
          class="pane-swipe-hint"
          :class="[swipeHint.direction, { armed: swipeHint.armed }]"
          :style="{ '--swipe-progress': swipeHint.progress }"
          aria-hidden="true"
        >
          <span class="pane-swipe-chip">
            <template v-if="swipeHint.direction === 'right'">&#8249;</template>
            <template v-else>&#8250;</template>
          </span>
          <span class="pane-swipe-label">{{ swipeHint.label }}</span>
        </div>
      </div>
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
/* Narrow: the header is the foot bar. The title has left it for the scrolling
   article, so one flex row carries what remains — the return control or unread
   figure, the feed-and-date line, and the actions — and `order` places it after
   the body so the bar sits at the foot of the screen. DOM order stays
   header-first, leaving the wide layout's focus order untouched; the border
   flips with the position: a rule over the bar, not under it. */
.narrow-header {
  order: 2;
  display: flex;
  align-items: center;
  gap: 0.5rem;
  padding: 0.5rem 0.75rem;
  border-top: 1px solid #ddd;
  border-bottom: none;
}
.narrow-header .pane-meta {
  flex: 1;
  min-width: 0;
}
.narrow-header .pane-sub {
  min-width: 0;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}
.pane-meta {
  /* The title and its meta line are the flexible part of the header: whatever
     width the controls do not need is theirs. */
  flex: 1;
  min-width: 0;
}
.pane-title {
  margin: 0 0 0.15rem;
  font-size: 1.05rem;
  line-height: 1.3;
  min-width: 0;
  overflow-wrap: anywhere;
}
/* Narrow only: the same title rendered inside the article, where it is the
   article's own heading rather than a line of chrome. Same type size as the
   header's — the title is the same title — but with a real gap before the
   cover or the first paragraph. */
.content > .pane-title {
  margin: 0 0 0.75rem;
}
/* The title is the original-article link, but it is a heading first: no link
   decoration until the pointer or the focus ring is on it. */
.pane-title-link {
  color: inherit;
  text-decoration: none;
}
.pane-title-link:focus-visible {
  outline: 2px solid #2d7ff9;
  outline-offset: 2px;
  border-radius: 2px;
  text-decoration: underline;
}
.pane-sub {
  margin: 0;
  color: #777;
  font-size: 0.85rem;
}
.pane-actions {
  display: flex;
  align-items: center;
  gap: 0.25rem;
  flex-shrink: 0;
}
.pane-lead {
  display: flex;
  align-items: center;
  flex-shrink: 0;
}
.pane-steps {
  display: flex;
  gap: 0.25rem;
}
/* The back control and the step buttons keep their box: they are screen
   navigation, not article actions. */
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
/* A pane toggle is its glyph and nothing else — the box the old text buttons
   carried is what this change exists to give back to the article. The hit area
   is kept by padding, and by the 44px touch rule in App.vue. */
.icon-toggle {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border: 0;
  background: none;
  padding: 0.35rem;
  border-radius: 6px;
  min-width: 2rem;
  min-height: 2rem;
  cursor: pointer;
  color: inherit;
  font-size: 1rem;
  line-height: 1;
}
.icon-toggle svg {
  width: 1.1em;
  height: 1.1em;
  display: block;
}
.icon-toggle:focus-visible {
  outline: 2px solid #2d7ff9;
  outline-offset: 1px;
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
     not sized for a fingertip because it does nothing when tapped. */
  margin: 0;
  white-space: nowrap;
  font-size: 0.85rem;
  color: #777;
}
@media (hover: hover) and (pointer: fine) {
  .btn:hover {
    background: #eaeaea;
  }
  .pane-title-link:hover {
    text-decoration: underline;
  }
  .icon-toggle:hover {
    background: #eaeaea;
  }
}
/* Press feedback for both pointer types: a finger gets no hover, and a tap on a
   borderless glyph otherwise looks like it did nothing. */
.icon-toggle:active {
  background: #ddd;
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
/* The article and the swipe's hint, wrapped so the hint covers the article and
   not the header or the bar. The scroll port itself is untouched: a translated
   scroller is a compositing and text-rendering hazard, so nothing moves the
   article. */
.pane-body {
  position: relative;
  display: flex;
  flex-direction: column;
  flex: 1;
  min-height: 0;
}
.pane-swipe-hint {
  position: absolute;
  inset: 0;
  display: flex;
  align-items: center;
  gap: 0.5rem;
  padding: 0 1.25rem;
  /* A picture of the gesture: it never intercepts the finger that is making it. */
  pointer-events: none;
  font-size: 0.9rem;
  font-weight: 700;
  color: #1d5fc4;
  /* Weight follows the finger, so "you are halfway" reads before "release". */
  opacity: calc(0.3 + var(--swipe-progress, 0) * 0.7);
}
/* The hint sits in the direction the entry would come from, so the arrow is
   where the reader is looking. */
.pane-swipe-hint.left {
  justify-content: flex-end;
}
.pane-swipe-hint.right {
  justify-content: flex-start;
}
.pane-swipe-chip {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 2rem;
  height: 2rem;
  border-radius: 50%;
  background: #e8f1ff;
  font-size: 1.2rem;
  line-height: 1;
}
/* Released now, this commits: the same filled-versus-tinted distinction the
   row panels draw, so the two surfaces teach one vocabulary. */
.pane-swipe-hint.armed {
  opacity: 1;
}
.pane-swipe-hint.armed .pane-swipe-chip {
  background: #1d5fc4;
  color: #fff;
}
.content :deep(img),
.content :deep(video),
.content :deep(audio) {
  max-width: 100%;
}
/* The lead cover: fitted to the article, never cropped, never taller than a
   screen. `contain` keeps a poster's own text in frame where `cover` would trim
   it, and the height cap stops a full-bleed image from pushing the first
   paragraph off the reading screen before the reader has read a word. */
.lead-cover {
  margin: 0 0 1rem;
}
.lead-cover img {
  display: block;
  max-width: 100%;
  max-height: 45vh;
  margin: 0 auto;
  object-fit: contain;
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
