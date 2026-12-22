<script setup lang="ts">
import { computed, ref, watch } from "vue";

const props = defineProps<{
  /** Discovered or user-set icon URL. Null when none is known. */
  iconUrl: string | null;
  /** The feed's site URL, used to guess /favicon.ico when no icon is set. */
  siteUrl: string | null;
  /** Feed title, used for the letter avatar's initial and colour. */
  title: string;
  /** Feed URL, used to hash a stable avatar colour. */
  feedUrl: string;
  /** Display size in CSS pixels (defaults to 16). */
  size?: number;
}>();

const emit = defineEmits<{
  /** Fired when the image fails to load (e.g. 404, blocked by cleartext). */
  error: [];
}>();

const loadError = ref<boolean>(false);

/** Resolved image source: icon URL, then /favicon.ico guess, then null. */
const src = computed(() => {
  if (props.iconUrl) return props.iconUrl;
  if (props.siteUrl) {
    try {
      return new URL("/favicon.ico", props.siteUrl).href;
    } catch {
      return null;
    }
  }
  return null;
});

/** Never stick in the failure state: a new src means a new attempt, so an
 *  old @error must not keep showing the letter avatar for a different feed.
 */
watch(src, () => {
  loadError.value = false;
});

/** Letter avatar: first letter of the title, colour hashed from the feed URL. */
const avatarInitial = computed(() => props.title.trim().charAt(0).toUpperCase());

const avatarBgColor = computed(() => {
  let hash = 0;
  for (let i = 0; i < props.feedUrl.length; i++) {
    hash = props.feedUrl.charCodeAt(i) + ((hash << 5) - hash);
    hash = hash & hash;
  }
  const hue = Math.abs(hash) % 360;
  return `hsl(${hue}, 70%, 65%)`;
});

const sizePx = computed(() => `${props.size ?? 16}px`);
const avatarFontSize = computed(() => `${Math.round((props.size ?? 16) * 0.55)}px`);
</script>

<template>
  <span class="feed-icon" :style="{ width: sizePx, height: sizePx }">
    <img
      v-if="src && !loadError"
      :src="src"
      :alt="''"
      :width="props.size ?? 16"
      :height="props.size ?? 16"
      class="feed-icon-img"
      @error="() => { loadError = true; emit('error'); }"}
      draggable="false"
    />
    <span
      v-else
      class="feed-icon-avatar"
      :style="{
        backgroundColor: avatarBgColor,
        width: sizePx,
        height: sizePx,
        lineHeight: sizePx,
        fontSize: avatarFontSize,
      }"
      aria-hidden="true"
    >
      {{ avatarInitial }}
    </span>
  </span>
</template>

<style scoped>
.feed-icon {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
  vertical-align: middle;
}

.feed-icon-img {
  width: 100%;
  height: 100%;
  object-fit: cover;
  border-radius: 4px;
}

.feed-icon-avatar {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 100%;
  height: 100%;
  border-radius: 4px;
  color: #fff;
  font-weight: 600;
  user-select: none;
}
</style>
