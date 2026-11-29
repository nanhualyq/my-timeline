import { ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import type { SyncState, SyncStatus } from "../api";

/**
 * The one place the application knows what a sync control should show.
 *
 * Sync runs only when the reader asks for one, so there is no background half
 * here: this module holds the stored facts, answers the two commands, and is
 * shared by the entry list's control and Settings' "Sync now" so a sync started
 * in one place is visible in the other.
 *
 * The division of labour is deliberate: **the frontend may only set `pending`,
 * never clear it.** It knows what the reader just did, and it cannot know what
 * the last upload contained. Only a backend answer can say the server has the
 * library.
 */

const UNCONFIGURED: SyncState = { configured: false, pending: false, last: null };

/** The last answer from `sync_state`, or the unconfigured default. */
export const syncState = ref<SyncState>({ ...UNCONFIGURED });

/** True while a cycle is in flight, so every control disables itself. */
export const syncing = ref(false);

/**
 * Whether a status means the library changed and the view must be refreshed.
 *
 * The sync reports its local effect separately from what happened to the
 * document on the server, because a download-only sync leaves the document
 * alone while changing the library. A status recorded by a build that predates
 * that field carries no local effect, so its outcome stands in: back then an
 * applied change was what `synced` or `created` meant.
 */
export function appliedChanges(status: SyncStatus | null): boolean {
  if (status === null) return false;
  if (status.applied) return true;
  return status.outcome === "synced" || status.outcome === "created";
}

/** Re-read the stored facts: configured, pending, and the last attempt. */
export async function refreshSyncState(): Promise<void> {
  try {
    const next = await invoke<SyncState | null>("sync_state");
    // An answer that is not a state — an older build, a bridge that does not
    // know the command — must not be recorded as anything, least of all as a
    // clean library beside a configured connection.
    if (next && typeof next === "object") syncState.value = next;
  } catch {
    // Same reasoning when the query itself fails: the previous facts stand,
    // because they came from the database and these did not.
  }
}

/**
 * Note that the application changed shared library state.
 *
 * Called by the command wrappers in `api.ts` rather than from each call site,
 * so no future write can forget it. It can only ever raise the flag: clearing
 * it is the backend's answer, so an edit that raced a running sync keeps the
 * control honest until the next one.
 */
export function noteEdited(): void {
  if (!syncState.value.configured || syncState.value.pending) return;
  syncState.value = { ...syncState.value, pending: true };
}

/** What one activation produced: the status to report, and whether the view
 *  behind the list must be refreshed. */
export interface SyncAttempt {
  status: SyncStatus;
  applied: boolean;
}

/**
 * Run one sync cycle and re-read the state it left behind.
 *
 * Rejects only when nothing was attempted — an unconfigured connection, or a
 * cycle already in flight. A sync that tried and failed resolves with a
 * `failed` status instead, which is what the control reports.
 */
export async function runSync(): Promise<SyncStatus> {
  if (syncing.value) throw new Error("a sync is already running");
  syncing.value = true;
  try {
    const status = await invoke<SyncStatus>("sync_now");
    await refreshSyncState();
    return status;
  } finally {
    syncing.value = false;
  }
}

/**
 * An activation, from either surface: the entry list's control or the `y` key.
 *
 * Both go through here so the two cannot drift — the same guards, the same
 * "nothing was attempted" wording, the same decision about refreshing the view.
 * Returns null when there was nothing to do: no connection, or a cycle already
 * in flight. That is a disabled control, not an error to report.
 */
export async function startSync(): Promise<SyncAttempt | null> {
  if (!syncState.value.configured || syncing.value) return null;
  try {
    const status = await runSync();
    return { status, applied: appliedChanges(status) };
  } catch (e) {
    // The backend refused before a cycle started: say why rather than swallow
    // it, because the reader pressed something and expects an answer.
    return {
      status: {
        ran_at: new Date().toISOString(),
        outcome: "failed",
        detail: String(e),
        applied: false,
      },
      applied: false,
    };
  }
}
