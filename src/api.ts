import { invoke } from "@tauri-apps/api/core";
import { noteEdited } from "./lib/sync-state";

/**
 * Every command that changes shared library state routes through this, so the
 * sync control's "the server has not been given this yet" statement cannot
 * drift from what the application actually did.
 *
 * Reads deliberately do not: refreshing a feed inserts entry bodies, which the
 * sync document never carries, so marking a refresh as an edit would paint the
 * control dirty for something no sync would ever upload.
 */
function shared<T>(run: Promise<T>): Promise<T> {
  return run.then((value) => {
    noteEdited();
    return value;
  });
}

export interface Feed {
  id: number;
  url: string;
  title: string;
  site_url: string | null;
  last_fetched_at: string | null;
  /** null means uncategorized */
  folder_id: number | null;
  /** The shortest gap allowed between two fetches of this feed, in minutes.
   *  Shared state: it travels in the sync document. */
  min_interval_minutes: number;
  /** Discovered icon URL, or the user-set override. Null means none known. */
  icon_url: string | null;
  /** True while the subscription is paused: it takes part in no fetch.
   *  Shared state: it travels in the sync document like the interval. */
  is_paused: boolean;
  /** The most entries one fetch of this feed may take from the front of the
   *  feed, or null for no limit. Shared state like the interval. */
  max_entries_per_fetch: number | null;
  unread_count: number;
}

export interface Folder {
  id: number;
  name: string;
  unread_count: number;
  feeds: Feed[];
}

export interface Entry {
  id: number;
  feed_id: number;
  title: string;
  /** Translated title when one exists and translation is on; absent or null
   *  means the row and pane show `title`. The pair with `excerpt_zh` is
   *  stored together, so a row is never half-translated. */
  title_zh?: string | null;
  link: string | null;
  content_html: string;
  /** Translated excerpt under the same rule as `title_zh`. */
  excerpt_zh?: string | null;
  /** The entry's own excerpt, untranslated — the other half of the pair the
   *  reading pane shows under the translation. */
  excerpt: string;
  /** The same cover the row shows, so the reading pane can lead with it when the
   *  stored body carries no media of its own. */
  image_url: string | null;
  /** The entry's author name, when its source declared one; null otherwise. */
  author: string | null;
  /** An absolute avatar URL for the entry's author, when known; null otherwise. */
  author_avatar_url: string | null;
  published_at: string | null;
  is_read: boolean;
  is_starred: boolean;
}

/**
 * One row of the paginated entry list. Deliberately carries no
 * `content_html`: the list renders a cover, a title, a short excerpt, and a
 * date, and bodies are fetched on demand for the entry being read.
 */
export interface EntryListItem {
  id: number;
  feed_id: number;
  title: string;
  /** Translated title when one exists and translation is on; absent or null
   *  means the row shows `title`. */
  title_zh?: string | null;
  link: string | null;
  /** Plain-text snippet derived at ingest; empty when the entry has no text. */
  excerpt: string;
  /** Translated excerpt under the same rule as `title_zh`. */
  excerpt_zh?: string | null;
  /** Absolute cover image URL, when the feed declared or contained one. */
  image_url: string | null;
  /** The entry's author name, when its source declared one; null otherwise. */
  author: string | null;
  /** An absolute avatar URL for the entry's author, when known; null otherwise. */
  author_avatar_url: string | null;
  published_at: string | null;
  /** Ordering position — publication time when known, arrival time otherwise.
   * Echoed back as the cursor for the next page. */
  sort_key: string;
  is_read: boolean;
  is_starred: boolean;
}

/**
 * Keyset cursor: the ordering position and id of the last row of the previous
 * page. Preferred over an offset so a refresh cannot shift the page the reader
 * is on.
 */
export interface Cursor {
  sort: string;
  id: number;
}

/**
 * What one feed's refresh produced. A failed fetch is a normal outcome: the
 * reason travels here, the feed row records it, and the run carries on.
 */
export interface FeedRefresh {
  feed_id: number;
  error: string | null;
  /** Entries this refresh added that the library did not hold before. */
  new_entries: number;
  /** The response status when the server answered, so a refusal (429, 503) is
   *  distinguishable from a broken feed. */
  http_status: number | null;
}

/** Whether the application updates on its own. Device-local: it never enters
 *  the sync document. How often each feed is fetched is a property of that
 *  feed, edited in the feed's own dialog. */
export interface RefreshSettings {
  enabled: boolean;
}

/** How titles and excerpts are translated. Device-local like the refresh
 *  schedule: it never enters the sync document. The generic
 *  OpenAI-compatible triple — base URL, key, model — so any compatible
 *  provider fits by configuration alone. All-empty and off when nothing has
 *  been saved. */
export interface TranslationSettings {
  enabled: boolean;
  base_url: string;
  api_key: string;
  model: string;
}

/** How long this installation keeps stored entries. Device-local like the
 *  refresh schedule: it governs this installation's own rows and never enters
 *  the sync document. Exactly these three choices, stored as these strings. */
export type RetentionSetting = "days90" | "days365" | "never";

export type EntryView = "all" | "unread";

/** Aggregate counts for the two global sidebar rows. Both count read and
 * unread entries alike. */
export interface EntryCounts {
  all_entries: number;
  starred_entries: number;
  /** Unread entries across the whole library: the "All entries" badge under
   *  the unread filter, and the reach of the global batch action. */
  unread_entries: number;
}

/** Which entries to list. The starred view is global: it never combines
 * with a feed or folder selection. A search is global the same way, and is
 * above the unread filter, like the starred shelf. */
export type EntryScope =
  | { kind: "all" }
  | { kind: "feed"; id: number }
  | { kind: "folder"; id: number }
  | { kind: "starred" }
  | { kind: "search"; query: string };

/** Sidebar selection: global views, a folder, or a single feed. `search` is not
 *  a sidebar row; it is a list state that replaces the selection while active
 *  and returns to the remembered one when it ends. */
export type Selection =
  | { kind: "all" }
  | { kind: "starred" }
  | { kind: "folder"; id: number }
  | { kind: "feed"; id: number }
  | { kind: "search" };

export function listFeeds(): Promise<Feed[]> {
  return invoke<Feed[]>("list_feeds");
}

/** Subscriptions whose display title, own title, feed URL or site URL contains
 *  every whitespace-separated term of `query`. Library-wide, like the entry
 *  search it accompanies. */
export function searchFeeds(query: string): Promise<Feed[]> {
  return invoke<Feed[]>("search_feeds", { query });
}

export function listFolders(): Promise<Folder[]> {
  return invoke<Folder[]>("list_folders");
}

export function listEntries(
  view: EntryView,
  scope: EntryScope,
  after: Cursor | null,
  limit: number,
): Promise<EntryListItem[]> {
  return invoke<EntryListItem[]>("list_entries", { view, scope, after, limit });
}

/**
 * The rows of a view and scope from `from` onward, the row at `from` itself
 * included when it still matches the view.
 *
 * What a reload of the window the reader already has asks for: it refreshes
 * those rows without moving the window's starting point to the newest entry,
 * which is what would put rows the reader has not seen above the row they are
 * reading.
 */
export function listWindowFrom(
  view: EntryView,
  scope: EntryScope,
  from: Cursor,
  limit: number,
): Promise<EntryListItem[]> {
  return invoke<EntryListItem[]>("list_window", { view, scope, from, limit });
}

/** How many entries match a view and scope, for the list's progress total. */
export function countEntries(
  view: EntryView,
  scope: EntryScope,
): Promise<number> {
  return invoke<number>("count_entries", { view, scope });
}

/** One entry with its content, for the reading pane. Null when it is gone. */
export function getEntry(entryId: number): Promise<Entry | null> {
  return invoke<Entry | null>("get_entry", { entryId });
}

/** Fetch the entry's full text from its linked article page and return the
 *  updated entry. Deliberately a plain invoke rather than `shared()`: entry
 *  bodies are device-local and never enter the sync document, so this is not an
 *  edit the server needs. */
export function fetchFullText(entryId: number): Promise<Entry> {
  return invoke<Entry>("fetch_entry_full_text", { entryId });
}

export function setRead(entryId: number, isRead: boolean): Promise<void> {
  return shared(invoke("set_read", { entryId, isRead }));
}

/** Mark the given entries read in one round trip. The ids come from rows the
 * list has already shown, so this never reaches an entry the reader has not
 * seen. Resolves with the number of rows whose state actually changed. */
export function markReadMany(ids: number[]): Promise<number> {
  return shared(invoke<number>("mark_read_many", { ids }));
}

/** Mark every unread entry of a scope read, including entries that were never
 * listed. Resolves with the number of rows whose state actually changed. */
export function markScopeRead(scope: EntryScope): Promise<number> {
  return shared(invoke<number>("mark_scope_read", { scope }));
}

export function entryCounts(): Promise<EntryCounts> {
  return invoke<EntryCounts>("entry_counts");
}

export function setStarred(entryId: number, isStarred: boolean): Promise<void> {
  return shared(invoke("set_starred", { entryId, isStarred }));
}

export function removeFeed(feedId: number): Promise<void> {
  return shared(invoke("remove_feed", { feedId }));
}

export function addFeed(url: string): Promise<Feed> {
  return shared(invoke<Feed>("add_feed", { url }));
}

/** The `timeline://` subscriptions this build can create, for the add-feed
 * input's candidate list. Read from the source registry in the application, so
 * a suggested URL is one `addFeed` accepts. */
export function listSourceUrls(): Promise<string[]> {
  return invoke<string[]>("list_source_urls");
}

export function refreshFeed(feedId: number): Promise<FeedRefresh> {
  return invoke<FeedRefresh>("refresh_feed", { feedId });
}

/** One recorded refresh attempt, as the refresh log reads it. */
export interface RefreshLogEntry {
  id: number;
  feed_id: number;
  /** The subscription's current display title. */
  feed_title: string;
  attempted_at: string;
  ok: boolean;
  /** Entries this attempt added; 0 on a failed attempt. */
  new_entries: number;
  /** The status the server answered with, when it answered at all. */
  http_status: number | null;
  error: string | null;
}

/** How many attempts one page of the refresh log asks for by default. */
export const REFRESH_LOG_PAGE_SIZE = 50;

/** One page of the refresh log, newest first. `beforeId` is the id of the
 *  last row the caller already holds: the page continues strictly after it. */
export function listRefreshLog(
  options: {
    feedId?: number;
    failuresOnly?: boolean;
    beforeId?: number;
    limit?: number;
  } = {},
): Promise<RefreshLogEntry[]> {
  return invoke<RefreshLogEntry[]>("list_refresh_log", {
    feedId: options.feedId ?? null,
    failuresOnly: options.failuresOnly ?? false,
    beforeId: options.beforeId ?? null,
    limit: options.limit ?? REFRESH_LOG_PAGE_SIZE,
  });
}

/** Every feed holding a starred entry: the Starred view's refresh scope. */
export function starredFeedIds(): Promise<number[]> {
  return invoke<number[]>("starred_feed_ids");
}

export function loadRefreshSettings(): Promise<RefreshSettings> {
  return invoke<RefreshSettings>("load_refresh_settings");
}

export function saveRefreshSettings(settings: RefreshSettings): Promise<void> {
  return invoke("save_refresh_settings", { settings });
}

export function loadRetention(): Promise<RetentionSetting> {
  return invoke<RetentionSetting>("load_retention");
}

export function saveRetention(setting: RetentionSetting): Promise<void> {
  return invoke("save_retention", { setting });
}

/** Whether a finished refresh run reports with a system notification.
 *  Device-local, default off: see the refresh-notification section in the
 *  Settings dialog. */
export function loadRefreshNotification(): Promise<boolean> {
  return invoke<boolean>("load_refresh_notification");
}

export function saveRefreshNotification(enabled: boolean): Promise<void> {
  return invoke("save_refresh_notification", { enabled });
}

export function loadTranslationSettings(): Promise<TranslationSettings> {
  return invoke<TranslationSettings>("load_translation_settings");
}

/** Refused by the backend with an error naming the missing field when the
 *  switch is on and a field is empty — the dialog shows that message. */
export function saveTranslationSettings(
  settings: TranslationSettings,
): Promise<void> {
  return invoke("save_translation_settings", { settings });
}

/**
 * One row a translation batch changed, in the shape the caller needs to show
 * it where it already is: the translation now stored, or two nulls for a row
 * whose stale translation was cleared because its source turned out to be
 * Chinese already. Rows rather than a count is what lets the list update in
 * place — re-reading it would re-anchor the loaded window on the newest row.
 */
export interface TranslationWrite {
  id: number;
  title_zh: string | null;
  excerpt_zh: string | null;
}

/** What one round of the queue did: the rows it changed, and whether an
 *  eligible entry is still waiting.
 *
 *  `pending` is what an empty `written` cannot say on its own — "the queue is
 *  clean" and "this round failed" both arrive as an empty list, and only the
 *  caller can tell them apart: it retries a pending round and leaves a quiet
 *  one alone. */
export interface BatchOutcome {
  written: TranslationWrite[];
  pending: boolean;
}

/** Translate one batch of the given entries' titles and excerpts; resolves with
 *  the rows it changed and whether anything in that set is still waiting. `ids`
 *  is what the list has loaded — plus the entry open in the reading pane — and
 *  nothing outside it is ever sent. An empty result with `pending: false` is a
 *  finished queue, while a rejection is a configuration problem the caller is
 *  expected to show once. */
export function translateBatch(ids: number[]): Promise<BatchOutcome> {
  return invoke<BatchOutcome>("translate_batch", { ids });
}

/** The cookie the X source collects with, or `null` when none is stored. */
export function loadXCookie(): Promise<string | null> {
  return invoke<string | null>("load_x_cookie");
}

export function saveXCookie(cookie: string): Promise<void> {
  return invoke("save_x_cookie", { cookie });
}

/** The access key the natfrp source collects with, or `null` when none is
 *  stored. Device-local like the X cookie: it never travels with a sync
 *  document. */
export function loadNatfrpToken(): Promise<string | null> {
  return invoke<string | null>("load_natfrp_token");
}

export function saveNatfrpToken(token: string): Promise<void> {
  return invoke("save_natfrp_token", { token });
}

/** One retention cleanup run, in batches; resolves with the rows removed.
 *  The refresh scheduler's tick calls this; application startup runs the same
 *  batches in Rust without asking anyone. */
export function pruneNow(): Promise<number> {
  return invoke<number>("prune_now");
}

export function createFolder(name: string): Promise<Folder> {
  return shared(invoke<Folder>("create_folder", { name }));
}

export function renameFolder(folderId: number, name: string): Promise<void> {
  return shared(invoke("rename_folder", { folderId, name }));
}

export function deleteFolder(folderId: number): Promise<void> {
  return shared(invoke("delete_folder", { folderId }));
}

export function moveFeedToFolder(
  feedId: number,
  folderId: number | null,
): Promise<void> {
  return shared(invoke("move_feed_to_folder", { feedId, folderId }));
}

/** Set a feed's custom display title, or clear it with `null` to revert
 * to the title provided by the feed. */
export function setFeedTitle(
  feedId: number,
  title: string | null,
): Promise<void> {
  return shared(invoke("set_feed_title", { feedId, title }));
}

/** Set or clear a feed's icon URL. A `null` value clears it (letter avatar
 * shows instead). Shared state: travels in the sync document like a custom
 * title. */
export function setFeedIcon(
  feedId: number,
  iconUrl: string | null,
): Promise<void> {
  return shared(invoke("set_feed_icon", { feedId, iconUrl: iconUrl }));
}

/** Set the shortest gap allowed between two fetches of a feed, in minutes.
 * Shared state, so it goes through `shared()` like a custom title: the sync
 * control has to be able to say the server has not been given this yet. */
export function setFeedInterval(
  feedId: number,
  minutes: number,
): Promise<void> {
  return shared(invoke("set_feed_interval", { feedId, minutes }));
}

/** Pause or resume fetching a feed. Shared state like its interval. */
export function setFeedPaused(
  feedId: number,
  paused: boolean,
): Promise<void> {
  return shared(invoke("set_feed_paused", { feedId, paused }));
}

/** Set how many entries one fetch of a feed may keep, or clear the cap with
 *  `null`. Shared state like its interval. */
export function setFeedMaxEntries(
  feedId: number,
  maxEntries: number | null,
): Promise<void> {
  return shared(invoke("set_feed_max_entries", { feedId, maxEntries }));
}

// --- Sync document -------------------------------------------------------
//
// The portable form of the state more than one installation shares. Entry
// bodies are absent by design: every installation re-fetches those. Records are
// keyed by a copyable identity (feed URL, folder uuid) and carry the counter of
// the edit that set each field, so two copies resolve a conflict without
// consulting a clock.

export interface SyncFolderRecord {
  uuid: string;
  name: string;
  name_ctr: number;
  sync_ctr: number;
}

export interface SyncFeedRecord {
  url: string;
  /** The reader's own title; a feed-provided title is re-derived per device. */
  custom_title?: string | null;
  title_ctr: number;
  /** The uuid of the folder the feed is filed under. */
  folder?: string | null;
  folder_ctr: number;
  min_interval_minutes?: number | null;
  min_interval_ctr?: number;
  icon_url?: string | null;
  icon_ctr?: number;
  /** Whether fetching is paused; absent in older documents. */
  is_paused?: boolean | null;
  is_paused_ctr?: number;
  /** Per-fetch entry cap; absent or null means no limit. */
  max_entries_per_fetch?: number | null;
  max_entries_per_fetch_ctr?: number;
  sync_ctr: number;
}

export interface SyncMarkRecord {
  feed: string;
  guid: string;
  /** The entry's ordering day, which bounds how long a read mark is shared. */
  day: string;
  /** The starred entry's headline; carried only with a star. */
  title?: string | null;
  /** The starred entry's link; carried only with a star. */
  link?: string | null;
  /** Absent means never set, which is not the same as an explicit false. */
  read?: boolean | null;
  read_ctr: number;
  star?: boolean | null;
  star_ctr: number;
}

export interface SyncTombstoneRecord {
  /** "feed" or "folder". */
  kind: string;
  /** The feed URL, or the folder uuid. */
  key: string;
  ctr: number;
  day: string;
}

export interface SyncDocument {
  doc_version: number;
  /** The day before which read marks are not shared. */
  read_horizon_day: string;
  folders: SyncFolderRecord[];
  feeds: SyncFeedRecord[];
  marks: SyncMarkRecord[];
  tombstones: SyncTombstoneRecord[];
  /** Reserved for reader settings; this build neither writes nor reads it. */
  settings?: unknown;
}

export interface SyncExportOutcome {
  /** The rendered document; the frontend writes it where the picker pointed. */
  text: string;
  feeds_exported: number;
  folders_exported: number;
  marks_exported: number;
}

export interface SyncImportSummary {
  folders_added: number;
  folders_changed: number;
  folders_removed: number;
  feeds_added: number;
  feeds_changed: number;
  feeds_removed: number;
  stars_applied: number;
  read_marks_applied: number;
  /** Marks kept for entries this installation has not fetched yet. */
  marks_recorded_for_later: number;
}

/** Render the shared library state as sync-document text. */
export function exportSyncDocument(): Promise<SyncExportOutcome> {
  return invoke("export_sync_document");
}

/** Merge sync-document text. Merge-only; does not fetch any feed. */
export function importSyncDocument(text: string): Promise<SyncImportSummary> {
  return shared(invoke<SyncImportSummary>("import_sync_document", { text }));
}

// --- WebDAV sync ---------------------------------------------------------

/** Where the sync document lives, plus the credential decision for it. The
 *  password is stored in the same local database as everything else. */
export interface SyncConfig {
  url: string;
  path: string;
  username: string;
  password: string;
  accept_invalid_certs: boolean;
}

export type SyncOutcome = "synced" | "created" | "nothing_changed" | "failed";

export interface SyncStatus {
  /** RFC3339, so the dialog can say when rather than only what. */
  ran_at: string;
  /** What happened to the document on the server. */
  outcome: SyncOutcome;
  /** What was applied, or why the cycle failed — already a sentence. */
  detail: string;
  /** Whether the sync changed the local library, so the view must refresh.
   *  Statuses recorded by earlier builds omit it and read as "nothing". */
  applied: boolean;
}

export interface SyncConnectionTest {
  document_exists: boolean;
  document_url: string;
}

/**
 * Everything a sync control needs, in one answer: whether a connection exists,
 * whether the library holds changes the recorded document does not, and what
 * the last attempt did. One command rather than three, because a control that
 * combines answers from different moments can show a pending mark beside an
 * unrelated status.
 */
export interface SyncState {
  configured: boolean;
  /** Stored with the sync record, not remembered by the session: an edit made
   *  before a restart is still owed afterwards. */
  pending: boolean;
  last: SyncStatus | null;
}

/** The saved connection, or null when the form has never been filled in. */
export function loadSyncConfig(): Promise<SyncConfig | null> {
  return invoke<SyncConfig | null>("load_sync_config");
}

export function saveSyncConfig(config: SyncConfig): Promise<void> {
  return invoke("save_sync_config", { config });
}

/** Check the saved connection without syncing or changing anything. */
export function testSyncConnection(): Promise<SyncConnectionTest> {
  return invoke<SyncConnectionTest>("test_sync_connection");
}

// `sync_now` and `sync_state` are not wrapped here: `src/lib/sync-state.ts`
// owns them, because the state they answer for is shared by every control that
// shows it, and a second copy of it would drift from the first.
