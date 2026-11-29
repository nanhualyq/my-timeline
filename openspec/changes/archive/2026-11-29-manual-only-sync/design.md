## Context

See `proposal.md` — Why, and `specs/webdav-sync/spec.md` for the requirements this design has to satisfy. The pieces it works against:

- `src-tauri/src/sync.rs` owns the cycle: `SyncEngine::sync(conn, forced)` with an `AtomicBool` re-entry guard, a five-minute `FOCUS_SYNC_THROTTLE_SECS` consulted inside `run_once` unless `forced`, and `cycle()` doing read → merge → conditional write.
- The frontend's triggers live in `src/App.vue` (`src/App.vue:1388` startup, `onWindowFocus`, `onVisibleForSync`) and funnel through `src/lib/background-sync.ts`, which swallows errors and refreshes the view when `appliedChanges` says the library changed.
- `src/lib/background-sync.ts` already separates "what happened to the document" (`outcome`) from "did the library change" (`applied`), from the earlier `refresh-view-after-sync-apply` change. That split is what makes a list-side status report worth anything.
- `db.rs` keys per-remote state into `app_meta` as opaque `sync.<kind>.<document_url>` rows — no table, no migration, so a new per-document fact costs one key.
- `db.rs::next_counter` is bumped by exactly the shared-state edits — read marks, stars, batch read, tombstones, feed add/update, scope mark, feed title/move, folder create/rename/delete — and *not* by inserting entries. `sync::apply` (import) calls `raise_counter` to lift the counter above everything the incoming document mentions.
- `EntryList.vue` owns `list-header` for both layouts; on the narrow layout it already hides "Refresh all" (pull-to-refresh covers it) and wraps rather than clipping.
- `NoticeStack` in `App.vue` is the one transient region shared by `RefreshPanel` and `UndoBar`.

## Goals / Non-Goals

**Goals:**

- One mechanism decides when a sync runs, and it is the reader's activation. Nothing else in the application may reach the server on its own.
- The state "this installation owes the server changes" is a fact about the library, stored in the database, not a timer and not a session-scoped guess.
- A sync started from the list reports where it was started, and refreshes the view on the same signal that already governs that.

**Non-Goals:**

- Push-after-change, debounced background sync, or any timer replacing the removed triggers. The reader chose the opposite; this change must not leave a hidden one behind.
- Changing the document format, the merge, the conditional write, or what the document shares.
- A diff view of *what* is pending. The control says whether, not which.
- Grouping or deferring the sync outcome with the feed refresh panel. Two independent reports in one region.

## Decisions

### D1: Delete the trigger, and the throttle that only served it

```
before                                  after
startup   ─┐                            (nothing)
focus     ─┼─> syncNow(false) ─> throttle(300s)
visible   ─┘                            SyncControl ─> syncNow() ─> enter()
Settings  ───> syncNow(true)  ────────> Settings   ─> syncNow()
```

`FOCUS_SYNC_THROTTLE_SECS`, `ran_within`, and the `forced` parameter exist only to make repeated automatic triggers cheap. With no automatic trigger left, a throttle can only ever do one thing: refuse a sync the reader asked for. It is removed rather than defaulted to zero, so that no future trigger can be added without confronting the decision.

`SyncEngine::enter()` stays. It is not a throttle — it protects the cycle from two concurrent runs, which a double tap and a header-plus-dialog pair can still produce.

*Alternative considered:* keep the parameter and have both call sites pass `true`. Rejected — a parameter that is always one value is a comment pretending to be a decision, and its tests would keep asserting behavior nobody wants.

### D2: "Owing changes" is the library's own edit counter, snapshotted at the moment the document was rendered

`pending = current_counter > baseline_counter` where `baseline_counter` is stored per document URL under a new `app_meta` key (`sync.baseline.<document_url>`), written only by a cycle that reached `store_remote_state`.

Where the baseline is captured matters, and there are two traps:

```
cycle():                                    counter
  GET (304/200)                             100
  import(remote)  -> raise_counter         100 -> 400   x jump to the remote's max
  project() + render()  <-- CAPTURE HERE                 baseline = what the upload sees
  PUT / store_remote_state(baseline)
        |
   local edit during the PUT              401  -> pending stays true   (correct)
```

1. Capturing before `import` would make every sync permanently pending, because `raise_counter` lifts the counter to whatever the other installation had reached.
2. Capturing after the write (in `store_remote_state`'s own lock) would swallow an edit that happened while the PUT was in flight, and report a download that missed it as clean.

So the counter is read inside the same lock acquisition as `project()`/`render()`, and passed along with the merged text. The baseline lags reality by design: an edit during the cycle keeps the device dirty until the next sync, which costs one redundant upload and never claims a false clean.

A failed cycle never reaches `store_remote_state`, so the previous baseline survives and the "pending" statement stands. A *file* import (`import_sync_document`) does bump the counter, which is right: the server has not been given those changes either.

*Alternative considered:* render the local document and compare it with `remote_uploaded_text`. This is exact — literally the comparison the cycle itself makes — and immune to counter mechanics, but it serializes the whole shared library on every query, and the query has to run after every read burst. Rejected on cost, with the conservative baseline as the price.

*Alternative considered:* an in-memory flag set by the frontend's write paths. Rejected: it cannot survive a restart, so the one session that ended without a sync — the entire reason for this change — would come back claiming to be clean.

### D3: One state module, and only the backend may say "clean"

`src/lib/sync-state.ts` replaces `background-sync.ts` (whose name would otherwise describe something that no longer exists). It holds the shared reactive state and is the only place that calls the two commands:

```
{ configured, pending, last: SyncStatus | null, syncing }
```

- The entry list's control and Settings' "Sync now" both read and drive this one state, so a sync from either surface updates both.
- `appliedChanges` moves here unchanged: the view refresh still keys on the recorded `applied` statement, not on the outcome.
- **The frontend may set `pending = true`, never `false`.** Every wrapper in `src/api.ts` that changes shared library state (`set_read`, `mark_read_many`, `mark_scope_read`, `set_starred`, folder and feed mutations, `import_opml`, `import_sync_document`) calls `noteEdited()`. Only a backend answer — from `sync_state` or from a completed `sync_now` — can clear it.
- `refresh_feed` and the entry queries are deliberately absent from that list: entry bodies are not shared, and a refresh must not paint the control as dirty.

*Alternative considered:* poll `sync_state` on a short UI timer to pick up edits. Rejected — it is a background timer in a change whose entire point is that nothing happens in the background.

*Alternative considered:* have `EntryList` perform the invoke itself, following `SettingsDialog`. Rejected: two surfaces owning the same invokes would drift, and the refresh-on-applied rule would be implemented twice.

### D4: One command, three facts — `sync_state` replaces `sync_status`

The control needs "is it configured", "is anything pending", and "what did the last sync do" in one answer; two commands would let the UI paint a pending mark beside an unrelated status. `sync_status() -> Option<SyncStatus>` becomes `sync_state() -> { configured, pending, last }`. `sync_now()` loses `force`.

Nothing in the stored format changes: the status is still opaque JSON, the etag and uploaded text are still opaque strings, and the new baseline is just another key in a store that already tolerates unknown keys. A document recorded by an earlier build has no baseline — that reads as "cannot tell", which is rendered as pending rather than as clean, and is corrected by the first sync.

### D5: The control lives in `list-header`, and the outcome lands in `NoticeStack`

```
narrow (phone)                     desktop (the list column is a fixed 360px)
+----------------------------+     +-------------------------------------------------+
| [=]  All | Unread   [* 44] |     | All | Unread  [Mark 12 read] [Refresh all] [*] |
+----------------------------+     +-------------------------------------------------+
                      ^                                ^
                      +--- one control, icon only ----+
```

Measured in the running app: an icon-only control is 38px wide and 27px tall on
a desktop window, matching its neighbours (84px and 92px, 26px). A *worded*
control does not fit: `All | Unread` + `Refresh all` + `Mark N read` already
take 288 of the header's 335 content pixels, so a fourth worded button squeezed
the other two until "Refresh all" wrapped onto two lines and the header grew
from 26px to 43px.

Four states, each with a `title`/`aria-label` so the meaning is not carried by colour alone:

| state | mark | title |
| --- | --- | --- |
| clean | `⟳` | "Sync now" |
| pending | `⟳` + dot | "Changes not yet uploaded; sync now" |
| syncing | disabled | "Syncing…" |
| last attempt failed | `⟳` + `!` | "Last sync failed: <reason>; sync now" |

The control is **not rendered at all when no connection is configured**, so a reader who does not use sync gets no dead button in the toolbar. "Never synced" needs no marker of its own on the desktop label — it is covered by the tooltip and the report; keeping a fifth visual state would cost more width than it explains.

The outcome goes to `NoticeStack` as a sibling of `RefreshPanel` and `UndoBar`: `SyncControl` emits the status, `App.vue` renders it and a dismissal. That region already exists for exactly this, and putting the result there means the reader does not lose the list to a dialog for a one-line result.

*Alternative considered:* open Settings after a list-started sync. Rejected — it removes the reader from the list to tell them something is done, and the earlier change already had to add "a manual sync refreshes without closing the dialog" to keep that from happening on the other side.

### D6: On the narrow layout, the reading screen keeps no sync control

`EntryList` is hidden while the reading pane covers the phone (`v-show="!narrow || !readerOpen"`), so the control is unreachable mid-article. Accepted: the reading screen's close returns to the list, and a per-article sync button would either be a second control with the same state or a permanently visible strip taking height from the text. Deferred, not designed around.

### D7: `y` and the control are the same function, not two

```
keyboard  y ────────┐
                    ├──> startSync() ──> sync_now ──> { status, applied }
control  press ─────┘         |
                              +──> report into the notice area
                              +──> reload the view when applied
```

`startSync` owns the guards (no connection, already running), the "nothing was
attempted" wording, and the applied-changes decision; the control and `App.vue`
only differ in how they surface the result. Two copies of that pipeline would
drift the moment one of them learned something the other did not — the notice
wording is exactly the kind of thing that drifts.

`y` is chosen because it is unbound (the key map uses `j k g G m s o v A r ga gs
J K ?` and `Ctrl-d`/`Ctrl-u`) and it sits under the right hand next to `r`.
It is not a prefix, so `gy` still resolves the `y` rather than being eaten.

## Risks / Trade-offs

- **Everything since the last activation exists on one device only** → the pending statement is the mitigation, and it is stored rather than imagined; the exposure is the reader's chosen model, not a bug to hide.
- **A fresh install shows nothing until the reader presses the control** → the Settings test message already says the document will be created on the first sync; the control's "never synced/pending" state is the second signal. No new onboarding.
- **A baseline that lags produces a false "pending"** → one redundant upload, immediately corrected. Deliberate: a false clean would be unrecoverable trust.
- **Removing the throttle makes a rapid double activation reach the engine** → the control disables itself while `syncing`, and `enter()` drops the second one; the dropped call must not overwrite the recorded status (it reports "a sync is already running" today and keeps doing so).
- **`sync_state` is called after every write burst** → two key lookups under the existing connection mutex; batched read marks make this per burst, not per row.
- **The header has no room for a fourth worded control** (measured: see D5) → the control is icon-only on both layouts, sized to its neighbours, and relies on its title plus the pending/failure mark. A reader discovering the feature has to read a tooltip, which is the price of the entry list being a fixed 360px column.
- **An icon-only control is easy to miss, and hiding it while unconfigured made it invisible** → it is always present, and its disabled state is itself the pointer to Settings. Discovery rests on the tooltip plus that disabled state; a worded control would need a header the pane does not have.
- **A key that starts a network request without a visible control press** → `y` calls the same module as the control, reports into the same notice area, and does nothing at all when the control would be disabled.
- **`sync_state` is re-read when the connection is saved** → without it a connection configured in the dialog would leave the list without a control until the next restart, because nothing else re-reads the state after the control's first mount.
- **Losing the startup pull means a device created from an old document shows stale state until asked** → intended; the merge is per-record, so the first sync converges regardless of how long the divergence lasted.

## Open Questions

- Whether the reading screen on the narrow layout needs its own affordance once this is in use (D6). Answerable from use; it does not change the requirements or the task breakdown.

## What the implementation learned

- **The list header is a fixed 360px column on a desktop window**, not a
  percentage of the window: adding a fourth control is a layout decision, not a
  styling one. Measured over CDP at 1280x800 and emulated at 411x914: the narrow
  header wraps to 61px with a 44x44 control and no horizontal overflow; the
  desktop header stays one 27px row with a 38px control.
- **`db::next_counter` is not bumped by `sync::apply`**, so a *file* import
  (`import_sync_document`) would not have registered as a pending change. The
  import now takes one counter of its own when it changed anything, which is
  what makes "pending survives a restart" true for both import paths without the
  frontend's optimistic flag having to be trusted. A sync cycle reads its
  baseline after this point, so importing from the server still looks clean.
- **A deleted remote document is never recreated while the local text equals the
  last uploaded text** — the cycle's "unchanged" comparison short-circuits on
  `remote_uploaded_text` before it considers that the document is missing. Not
  this change's bug and not fixed here (it needs its own decision about what a
  missing document means), but it was observed while verifying, so it is
  recorded rather than rediscovered later.
