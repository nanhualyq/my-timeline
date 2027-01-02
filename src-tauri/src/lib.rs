mod db;
#[cfg(desktop)]
mod devicon;
mod fetch;
mod fulltext;
mod reader;
mod rowdetail;
mod sanitize;
mod sources;
mod sync;
mod translate;
mod webdav;

use reader::{AddFeedResult, SharedConn};
use std::sync::{Arc, Mutex};
use tauri::utils::config::{AppDirectoriesOverride, AppDirectoryOverrides};
use tauri::Manager;

fn shared_conn(app: &tauri::AppHandle) -> Result<SharedConn, String> {
    Ok(app.state::<SharedConn>().inner().clone())
}

#[tauri::command]
fn list_feeds(app: tauri::AppHandle) -> Result<Vec<db::FeedDto>, String> {
    let conn = shared_conn(&app)?;
    let guard = conn.lock().map_err(|e| e.to_string())?;
    db::list_feeds(&guard).map_err(|e| e.to_string())
}

/// Subscriptions matching a search query. Entries need no command of their
/// own: they travel through `list_entries`/`list_window`/`count_entries` with
/// the search scope.
#[tauri::command]
fn search_feeds(app: tauri::AppHandle, query: String) -> Result<Vec<db::FeedDto>, String> {
    let conn = shared_conn(&app)?;
    let guard = conn.lock().map_err(|e| e.to_string())?;
    db::search_feeds(&guard, &query).map_err(|e| e.to_string())
}

#[tauri::command]
fn list_entries(
    app: tauri::AppHandle,
    view: String,
    scope: db::EntryScope,
    after: Option<db::EntryCursor>,
    limit: i64,
) -> Result<Vec<db::EntryListItemDto>, String> {
    let conn = shared_conn(&app)?;
    let guard = conn.lock().map_err(|e| e.to_string())?;
    db::list_entries(&guard, &view, scope, after.as_ref(), limit)
}

/// The rows of a view and scope from `from` onward, the row at `from` included
/// when it still matches the view.
///
/// What a reload of the window the reader already has asks for: it refreshes
/// those rows without moving their starting point to the newest entry, which
/// is what would insert rows the reader has not seen above the row they are
/// reading.
#[tauri::command]
fn list_window(
    app: tauri::AppHandle,
    view: String,
    scope: db::EntryScope,
    from: db::EntryCursor,
    limit: i64,
) -> Result<Vec<db::EntryListItemDto>, String> {
    let conn = shared_conn(&app)?;
    let guard = conn.lock().map_err(|e| e.to_string())?;
    db::list_window_from(&guard, &view, scope, &from, limit)
}

/// Entries matching a view and scope, for the list's progress total.
#[tauri::command]
fn count_entries(
    app: tauri::AppHandle,
    view: String,
    scope: db::EntryScope,
) -> Result<i64, String> {
    let conn = shared_conn(&app)?;
    let guard = conn.lock().map_err(|e| e.to_string())?;
    db::count_entries(&guard, &view, scope)
}

/// One entry with its content, for the reading pane.
#[tauri::command]
fn get_entry(app: tauri::AppHandle, entry_id: i64) -> Result<Option<db::EntryDto>, String> {
    let conn = shared_conn(&app)?;
    let guard = conn.lock().map_err(|e| e.to_string())?;
    db::get_entry(&guard, entry_id).map_err(|e| e.to_string())
}

/// Fetch the full text of one entry from its linked article page, extract and
/// store it as the entry's displayed body, and return the updated entry. Only
/// an explicit reader action reaches this command; nothing fetches article
/// pages in the background.
#[tauri::command]
async fn fetch_entry_full_text(
    app: tauri::AppHandle,
    entry_id: i64,
) -> Result<db::EntryDto, String> {
    let conn = shared_conn(&app)?;
    fulltext::fetch_and_store(conn, entry_id).await
}

#[tauri::command]
fn list_folders(app: tauri::AppHandle) -> Result<Vec<db::FolderDto>, String> {
    let conn = shared_conn(&app)?;
    let guard = conn.lock().map_err(|e| e.to_string())?;
    db::list_folders(&guard)
}

/// Total and starred entry counts for the two global sidebar badges.
#[tauri::command]
fn entry_counts(app: tauri::AppHandle) -> Result<db::EntryCountsDto, String> {
    let conn = shared_conn(&app)?;
    let guard = conn.lock().map_err(|e| e.to_string())?;
    db::entry_counts(&guard).map_err(|e| e.to_string())
}

#[tauri::command]
fn create_folder(app: tauri::AppHandle, name: String) -> Result<db::FolderDto, String> {
    let conn = shared_conn(&app)?;
    let guard = conn.lock().map_err(|e| e.to_string())?;
    db::create_folder(&guard, &name)
}

#[tauri::command]
fn rename_folder(app: tauri::AppHandle, folder_id: i64, name: String) -> Result<(), String> {
    let conn = shared_conn(&app)?;
    let guard = conn.lock().map_err(|e| e.to_string())?;
    db::rename_folder(&guard, folder_id, &name)
}

#[tauri::command]
fn delete_folder(app: tauri::AppHandle, folder_id: i64) -> Result<(), String> {
    let conn = shared_conn(&app)?;
    let guard = conn.lock().map_err(|e| e.to_string())?;
    db::delete_folder(&guard, folder_id)
}

#[tauri::command]
fn move_feed_to_folder(
    app: tauri::AppHandle,
    feed_id: i64,
    folder_id: Option<i64>,
) -> Result<(), String> {
    let conn = shared_conn(&app)?;
    let guard = conn.lock().map_err(|e| e.to_string())?;
    db::move_feed_to_folder(&guard, feed_id, folder_id)
}

#[tauri::command]
fn set_starred(app: tauri::AppHandle, entry_id: i64, is_starred: bool) -> Result<(), String> {
    let conn = shared_conn(&app)?;
    let guard = conn.lock().map_err(|e| e.to_string())?;
    db::set_starred(&guard, entry_id, is_starred)
}

/// Render the shared library state as sync-document text. The frontend writes it
/// wherever the platform's file picker pointed — only the frontend can turn a
/// desktop path or an Android document reference into a file.
#[tauri::command]
fn export_sync_document(app: tauri::AppHandle) -> Result<sync::ExportOutcome, String> {
    let conn = shared_conn(&app)?;
    let guard = conn.lock().map_err(|e| e.to_string())?;
    export_sync_outcome(&guard)
}

/// Merge sync-document text chosen by the frontend into the local library.
/// Merge-only: it never removes anything the document does not name, and it
/// performs no fetching — entries arrive through a later refresh.
#[tauri::command]
fn import_sync_document(
    app: tauri::AppHandle,
    text: String,
) -> Result<sync::ImportSummary, String> {
    let conn = shared_conn(&app)?;
    let guard = conn.lock().map_err(|e| e.to_string())?;
    import_sync_outcome(&guard, &text)
}

/// What both sync commands return, separated from the state lookup only so that
/// the values crossing the IPC boundary — including the text a document is
/// rendered to — can be exercised without an application handle. The commands
/// themselves are the three lines above.
fn export_sync_outcome(conn: &rusqlite::Connection) -> Result<sync::ExportOutcome, String> {
    sync::export(conn)
}

fn import_sync_outcome(
    conn: &rusqlite::Connection,
    text: &str,
) -> Result<sync::ImportSummary, String> {
    sync::import(conn, text)
}

#[tauri::command]
fn set_read(app: tauri::AppHandle, entry_id: i64, is_read: bool) -> Result<(), String> {
    let conn = shared_conn(&app)?;
    let guard = conn.lock().map_err(|e| e.to_string())?;
    db::set_read(&guard, entry_id, is_read)
}

/// Mark a batch of entries read. The ids come from the rows the list showed,
/// so this can never reach an entry the reader has not seen.
#[tauri::command]
fn mark_read_many(app: tauri::AppHandle, ids: Vec<i64>) -> Result<i64, String> {
    let conn = shared_conn(&app)?;
    let guard = conn.lock().map_err(|e| e.to_string())?;
    db::mark_read_many(&guard, &ids)
}

/// Mark every unread entry of a scope read, whether or not it was listed.
#[tauri::command]
fn mark_scope_read(app: tauri::AppHandle, scope: db::EntryScope) -> Result<i64, String> {
    let conn = shared_conn(&app)?;
    let guard = conn.lock().map_err(|e| e.to_string())?;
    db::mark_scope_read(&guard, scope)
}

#[tauri::command]
fn remove_feed(app: tauri::AppHandle, feed_id: i64) -> Result<(), String> {
    let conn = shared_conn(&app)?;
    let guard = conn.lock().map_err(|e| e.to_string())?;
    db::delete_feed(&guard, feed_id)
}

#[tauri::command]
async fn add_feed(app: tauri::AppHandle, url: String) -> Result<db::FeedDto, String> {
    let conn = shared_conn(&app)?;
    match reader::add_feed(conn, &url).await? {
        AddFeedResult::Added(f) | AddFeedResult::Existing(f) => Ok(f),
    }
}

/// The `timeline://` URLs this build can subscribe to, for the add-feed input to
/// offer as candidates. Read straight from the compiled-in source registry, so the
/// offers and the URLs `add_feed` accepts cannot disagree; no database and no
/// network, because a suggestion list is not worth a fetch either.
#[tauri::command]
fn list_source_urls() -> Vec<String> {
    sources::suggestions()
}

/// Refresh one feed. The run — which feeds, in what order, and how many at a
/// time — is the frontend's decision; this command fetches exactly the feed it
/// is given and reports what came of it.
#[tauri::command]
async fn refresh_feed(app: tauri::AppHandle, feed_id: i64) -> Result<reader::FeedRefresh, String> {
    let conn = shared_conn(&app)?;
    reader::refresh_feed(conn, feed_id).await
}

/// Every feed holding a starred entry, for the Starred view's refresh scope.
#[tauri::command]
fn starred_feed_ids(app: tauri::AppHandle) -> Result<Vec<i64>, String> {
    let conn = shared_conn(&app)?;
    let guard = conn.lock().map_err(|e| e.to_string())?;
    db::starred_feed_ids(&guard).map_err(|e| e.to_string())
}

/// The refresh schedule, stored with this device's library.
#[tauri::command]
fn load_refresh_settings(app: tauri::AppHandle) -> Result<db::RefreshSettings, String> {
    let conn = shared_conn(&app)?;
    let guard = conn.lock().map_err(|e| e.to_string())?;
    db::load_refresh_settings(&guard)
}

#[tauri::command]
fn save_refresh_settings(
    app: tauri::AppHandle,
    settings: db::RefreshSettings,
) -> Result<(), String> {
    let conn = shared_conn(&app)?;
    let guard = conn.lock().map_err(|e| e.to_string())?;
    db::save_refresh_settings(&guard, &settings)
}

/// How long this installation keeps stored entries. Device-local like the
/// refresh schedule, and applied from the next cleanup with no restart.
#[tauri::command]
fn load_retention(app: tauri::AppHandle) -> Result<db::RetentionSetting, String> {
    let conn = shared_conn(&app)?;
    let guard = conn.lock().map_err(|e| e.to_string())?;
    db::load_retention(&guard)
}

#[tauri::command]
fn save_retention(app: tauri::AppHandle, setting: db::RetentionSetting) -> Result<(), String> {
    let conn = shared_conn(&app)?;
    let guard = conn.lock().map_err(|e| e.to_string())?;
    db::save_retention(&guard, setting)
}

/// Whether a finished refresh run reports itself with a system notification.
/// Device-local like the retention window, and default off: the badge and the
/// in-app panel are the report unless the reader opts in.
#[tauri::command]
fn load_refresh_notification(app: tauri::AppHandle) -> Result<bool, String> {
    let conn = shared_conn(&app)?;
    let guard = conn.lock().map_err(|e| e.to_string())?;
    db::load_refresh_notification(&guard)
}

#[tauri::command]
fn save_refresh_notification(app: tauri::AppHandle, enabled: bool) -> Result<(), String> {
    let conn = shared_conn(&app)?;
    let guard = conn.lock().map_err(|e| e.to_string())?;
    db::save_refresh_notification(&guard, enabled)
}

/// How titles and excerpts are translated. Device-local like the refresh
/// schedule: read from and written to this library only, and never carried
/// into the sync document.
#[tauri::command]
fn load_translation_settings(app: tauri::AppHandle) -> Result<db::TranslationSettings, String> {
    let conn = shared_conn(&app)?;
    let guard = conn.lock().map_err(|e| e.to_string())?;
    db::load_translation_settings(&guard)
}

/// Saving with the switch on and a field missing is refused with an error
/// naming the field, so an incomplete configuration fails visibly in the
/// dialog instead of silently producing no translations later.
#[tauri::command]
fn save_translation_settings(
    app: tauri::AppHandle,
    settings: db::TranslationSettings,
) -> Result<(), String> {
    if let Some(field) = settings.missing_field() {
        return Err(format!("Translation needs a {field} before it can be enabled."));
    }
    let conn = shared_conn(&app)?;
    let guard = conn.lock().map_err(|e| e.to_string())?;
    db::save_translation_settings(&guard, &settings)
}

/// Translate one batch of the given entries' titles and excerpts, reporting the
/// rows it changed and whether anything eligible is still waiting. `ids` is
/// what the list has loaded (plus the open entry) — the queue translates only
/// those rows, never the library behind them. The frontend calls this after a
/// list load or an appended page, shows the reported rows where they already
/// are — no event channel, no second query — and keeps asking while `pending`
/// says there is more to do. An empty result with `pending: false` is a
/// finished queue; `Err` is configuration-class and worth showing once.
#[tauri::command]
async fn translate_batch(
    app: tauri::AppHandle,
    ids: Vec<i64>,
) -> Result<translate::BatchOutcome, String> {
    let conn = shared_conn(&app)?;
    let flight = app.state::<translate::Flight>();
    translate::translate_batch(conn, &flight, &ids).await
}

/// The cookie the X source collects with. Device-local like the retention
/// window: it is read from and written to this library only, and never enters
/// the sync document.
#[tauri::command]
fn load_x_cookie(app: tauri::AppHandle) -> Result<Option<String>, String> {
    let conn = shared_conn(&app)?;
    let guard = conn.lock().map_err(|e| e.to_string())?;
    db::load_x_cookie(&guard)
}

#[tauri::command]
fn save_x_cookie(app: tauri::AppHandle, cookie: String) -> Result<(), String> {
    let conn = shared_conn(&app)?;
    let stored = {
        let guard = conn.lock().map_err(|e| e.to_string())?;
        db::save_x_cookie(&guard, &cookie)?;
        db::load_x_cookie(&guard)?
    };
    // Refreshed here rather than read from the database inside a collection:
    // `Source::collect` is handed the subscription's URL and nothing else, so
    // this save is the moment the running build learns the new value. It takes
    // effect at the next collection without a restart.
    sources::x::set_cookie(stored);
    Ok(())
}

/// The access key the natfrp source collects with, in the same shape and for
/// the same reason as the X cookie above.
#[tauri::command]
fn load_natfrp_token(app: tauri::AppHandle) -> Result<Option<String>, String> {
    let conn = shared_conn(&app)?;
    let guard = conn.lock().map_err(|e| e.to_string())?;
    db::load_natfrp_token(&guard)
}

#[tauri::command]
fn save_natfrp_token(app: tauri::AppHandle, token: String) -> Result<(), String> {
    let conn = shared_conn(&app)?;
    let stored = {
        let guard = conn.lock().map_err(|e| e.to_string())?;
        db::save_natfrp_token(&guard, &token)?;
        db::load_natfrp_token(&guard)?
    };
    // Same reasoning as `save_x_cookie`: this is the moment the running build
    // learns the new key, so the next collection uses it without a restart.
    sources::natfrp::set_token(stored);
    Ok(())
}

/// One cleanup run for the refresh scheduler's tick. Batches, holding the
/// shared connection only for each batch, so a first cleanup on an old
/// library removes thousands of rows without the list, counts, and open
/// entry waiting on one long transaction. The window is read per batch from
/// the saved setting, so a narrowed choice applies to the very next batch.
#[tauri::command]
async fn prune_now(app: tauri::AppHandle) -> Result<u64, String> {
    let conn = shared_conn(&app)?;
    let mut total = 0u64;
    loop {
        let deleted = {
            let guard = conn.lock().map_err(|e| e.to_string())?;
            db::prune_next_batch(&guard)?
        };
        total += deleted as u64;
        if deleted < db::PRUNE_BATCH as usize {
            break;
        }
        // The connection is free between batches: let the UI's own commands
        // through before the next one.
        tokio::task::yield_now().await;
    }
    // The refresh log's own limits are independent of the entry window, so
    // they apply on every tick whether or not anything was due.
    {
        let guard = conn.lock().map_err(|e| e.to_string())?;
        db::prune_refresh_log(&guard)?;
    }
    Ok(total)
}

/// One page of recorded refresh attempts, newest first.
///
/// `before_id` is the id of the last row the caller holds; `limit` is clamped
/// on the Rust side so a bad caller cannot pull the whole log.
#[tauri::command]
fn list_refresh_log(
    app: tauri::AppHandle,
    feed_id: Option<i64>,
    failures_only: bool,
    before_id: Option<i64>,
    limit: u32,
) -> Result<Vec<db::RefreshLogDto>, String> {
    let conn = shared_conn(&app)?;
    let guard = conn.lock().map_err(|e| e.to_string())?;
    db::list_refresh_log(&guard, feed_id, failures_only, before_id, limit)
        .map_err(|e| e.to_string())
}

/// Set or clear a feed's custom display title (`title: null` reverts to the
/// feed-provided title).
#[tauri::command]
fn set_feed_title(
    app: tauri::AppHandle,
    feed_id: i64,
    title: Option<String>,
) -> Result<(), String> {
    let conn = shared_conn(&app)?;
    let guard = conn.lock().map_err(|e| e.to_string())?;
    db::set_feed_title(&guard, feed_id, title.as_deref())
}

/// Set or clear a feed's icon URL. A `null` value clears it (letter avatar
/// shows instead); the counter is raised so the user's choice outranks
/// automatic discovery and syncs like `custom_title`.
#[tauri::command]
fn set_feed_icon(
    app: tauri::AppHandle,
    feed_id: i64,
    icon_url: Option<String>,
) -> Result<(), String> {
    let conn = shared_conn(&app)?;
    let guard = conn.lock().map_err(|e| e.to_string())?;
    db::set_feed_icon(&guard, feed_id, icon_url.as_deref())
}

/// Set how often a subscription may be fetched. Shared state like a custom
/// title, so it raises the counter the sync document orders edits by.
#[tauri::command]
fn set_feed_interval(app: tauri::AppHandle, feed_id: i64, minutes: i64) -> Result<(), String> {
    let conn = shared_conn(&app)?;
    let guard = conn.lock().map_err(|e| e.to_string())?;
    db::set_feed_interval(&guard, feed_id, minutes)
}

/// Pause or resume a subscription's participation in every refresh scope.
/// Shared state like the interval, so it raises the counter the sync document
/// orders edits by.
#[tauri::command]
fn set_feed_paused(app: tauri::AppHandle, feed_id: i64, paused: bool) -> Result<(), String> {
    let conn = shared_conn(&app)?;
    let guard = conn.lock().map_err(|e| e.to_string())?;
    db::set_feed_paused(&guard, feed_id, paused)
}

/// Set or clear how many entries one fetch of a feed may store (`None` clears
/// the cap). Shared state like the interval.
#[tauri::command]
fn set_feed_max_entries(
    app: tauri::AppHandle,
    feed_id: i64,
    max_entries: Option<i64>,
) -> Result<(), String> {
    let conn = shared_conn(&app)?;
    let guard = conn.lock().map_err(|e| e.to_string())?;
    db::set_feed_max_entries(&guard, feed_id, max_entries)
}

/// The saved WebDAV connection, or `None` when the form has never been filled
/// in. Separate from the sync commands so the dialog can render the fields
/// without touching the network.
#[tauri::command]
fn load_sync_config(app: tauri::AppHandle) -> Result<Option<db::SyncConfig>, String> {
    let conn = shared_conn(&app)?;
    let guard = conn.lock().map_err(|e| e.to_string())?;
    db::load_sync_config(&guard).map_err(|e| e.to_string())
}

#[tauri::command]
fn save_sync_config(app: tauri::AppHandle, config: db::SyncConfig) -> Result<(), String> {
    let conn = shared_conn(&app)?;
    let guard = conn.lock().map_err(|e| e.to_string())?;
    db::save_sync_config(&guard, &config).map_err(|e| e.to_string())
}

/// Check the saved connection without changing anything, so a wrong URL, path,
/// or password is reported at configuration time rather than at the next sync.
#[tauri::command]
async fn test_sync_connection(app: tauri::AppHandle) -> Result<webdav::ConnectionTest, String> {
    let config = {
        let conn = shared_conn(&app)?;
        let guard = conn.lock().map_err(|e| e.to_string())?;
        db::load_sync_config(&guard).map_err(|e| e.to_string())?
    };
    let Some(config) = config.filter(db::SyncConfig::is_configured) else {
        return Err("the WebDAV connection is not configured".into());
    };
    let target = webdav::Target::from_config(&config)?;
    webdav::test_connection(&target).await
}

/// Run one sync cycle. There is no throttle to bypass: this command exists
/// because the reader asked for a cycle, and a cycle is what it runs. The "only
/// one at a time" rule is the one thing it honours.
///
/// A sync that fails to reach the server returns a `Failed` status rather than
/// an error: the reader is shown a status either way, and the status is what
/// gets recorded for later. An error means nothing was attempted at all.
#[tauri::command]
async fn sync_now(app: tauri::AppHandle) -> Result<sync::SyncStatus, String> {
    let engine = app
        .state::<std::sync::Arc<sync::SyncEngine>>()
        .inner()
        .clone();
    let conn = shared_conn(&app)?;
    engine.sync(&conn).await
}

/// Everything a sync control needs to paint itself, in one answer: whether a
/// connection exists, whether the library holds changes the recorded document
/// does not, and what the last attempt did.
///
/// Three facts in one command rather than three commands, because a control
/// that has to combine answers from different moments can show a pending mark
/// beside an unrelated status.
#[derive(serde::Serialize)]
struct SyncState {
    configured: bool,
    pending: bool,
    last: Option<sync::SyncStatus>,
}

/// The last sync's outcome and whether changes are outstanding, for a sync
/// control that was painted after a sync it did not observe.
///
/// Separated from the state lookup only so it can be tested: an unconfigured
/// connection must be answered from the database alone, without a request.
fn sync_state_of(conn: &rusqlite::Connection) -> Result<SyncState, String> {
    let config = db::load_sync_config(conn).map_err(|e| e.to_string())?;
    let Some(config) = config.filter(db::SyncConfig::is_configured) else {
        return Ok(SyncState {
            configured: false,
            pending: false,
            last: None,
        });
    };
    Ok(SyncState {
        configured: true,
        pending: sync::pending(conn, &config)?,
        last: sync::last_status(conn, &config)?,
    })
}

#[tauri::command]
fn sync_state(app: tauri::AppHandle) -> Result<SyncState, String> {
    let conn = shared_conn(&app)?;
    let guard = conn.lock().map_err(|e| e.to_string())?;
    sync_state_of(&guard)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let mut context = tauri::generate_context!();

    // Debug desktop builds must not share the release install's data: both the
    // database and the WebView2 profile live in directories derived from the
    // bundle identifier, which `tauri dev` does not override.
    //
    // The profile matters beyond privacy: WebView2 keeps one browser process per
    // user data folder and rejects a second environment whose creation options
    // differ — adding `--remote-debugging-port` is enough — so with a release
    // app left running, dev webview creation fails with HRESULT 0x8007139F
    // (ERROR_INVALID_STATE). Pointing the debug build at its own directories is
    // what lets it start, and debug over CDP, while production keeps running.
    //
    // Desktop only. On Android the data dir is the app's own per-package
    // directory, so a debug and a release install of the same package can never
    // coexist; asking for a sibling directory (…-dev) lands outside the app's
    // sandbox, where creating it fails and the database cannot be opened at all.
    // A `const` rather than a `let`: `setup` is a `'static` closure and this value
    // is what tells it whether the build it is running in is a debug desktop one.
    const DESKTOP_DEBUG: bool =
        cfg!(debug_assertions) && !cfg!(any(target_os = "android", target_os = "ios"));
    if DESKTOP_DEBUG {
        context.config_mut().app.app_directories_override =
            Some(AppDirectoriesOverride::Directories(AppDirectoryOverrides {
                data: Some("$DATA/com.mytimeline.app-dev".into()),
                local_data: Some("$LOCALDATA/com.mytimeline.app-dev".into()),
                ..Default::default()
            }));
    }

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        // The refresh summary's out-of-window channel: a run that finishes
        // while the reader is elsewhere reports its added-entry count here.
        .plugin(tauri_plugin_notification::init())
        // Android's WebView has no `navigator.share`, so the reading screen's
        // share actions reach `Intent.ACTION_SEND` through this one.
        .plugin(tauri_plugin_share::init())
        .setup(|app| {
            let data_dir = app
                .path()
                .app_data_dir()
                .map_err(|e| format!("app data dir: {e}"))?;
            let conn = db::open(&data_dir.join("reader.db")).map_err(|e| e.to_string())?;
            // Per-document sync records for a document the reader is no
            // longer configured to use are dropped on every start: switching
            // documents used to accumulate the old one's etag, baseline,
            // uploaded fingerprint, and status forever (110 KB in the
            // production library). Local only; no server is contacted.
            db::prune_retired_remote_records_for_config(&conn).map_err(|e| e.to_string())?;
            // The other half of storage hygiene, on every launch: entries
            // older than the saved window go, starred ones stay. Runs before
            // any window exists, so nothing UI-side has to trigger it.
            db::prune_with_retention(&conn).map_err(|e| e.to_string())?;
            // The X source collects with a cookie the reader stores, and a
            // collector is handed only the subscription's URL, so the running
            // build takes its copy of the stored value from here.
            sources::x::set_cookie(db::load_x_cookie(&conn)?);
            sources::natfrp::set_token(db::load_natfrp_token(&conn)?);
            app.manage(Arc::new(Mutex::new(conn)) as SharedConn);
            app.manage(translate::Flight::default());
            // One sync at a time, decided here rather than by the triggers.
            app.manage(Arc::new(sync::SyncEngine::new()));
            // The debug build shares the desktop with a release install (on
            // purpose: separate directories above), so it says so on screen.
            // Only the running window is recoloured — the executable's icon
            // resource is left alone.
            #[cfg(desktop)]
            if DESKTOP_DEBUG {
                devicon::mark(app);
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            list_feeds,
            search_feeds,
            list_entries,
            list_window,
            count_entries,
            get_entry,
            fetch_entry_full_text,
            list_folders,
            entry_counts,
            create_folder,
            rename_folder,
            delete_folder,
            move_feed_to_folder,
            set_feed_title,
            set_feed_interval,
            set_feed_paused,
            set_feed_max_entries,
            set_feed_icon,
            set_read,
            mark_read_many,
            mark_scope_read,
            set_starred,
            export_sync_document,
            import_sync_document,
            load_sync_config,
            save_sync_config,
            test_sync_connection,
            sync_now,
            sync_state,
            remove_feed,
            add_feed,
            list_source_urls,
            refresh_feed,
            starred_feed_ids,
            load_refresh_settings,
            save_refresh_settings,
            load_retention,
            save_retention,
            load_refresh_notification,
            save_refresh_notification,
            load_translation_settings,
            save_translation_settings,
            translate_batch,
            load_x_cookie,
            save_x_cookie,
            load_natfrp_token,
            save_natfrp_token,
            list_refresh_log,
            prune_now
        ])
        .run(context)
        .expect("error while running tauri application");
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    /// The two commands return these values across the IPC boundary, so the
    /// tests here check what leaves the process: text that parses back into a
    /// document, counts the dialog can print, and serializable snapshots.
    #[test]
    fn export_returns_text_that_parses_as_a_document() {
        let conn = db::open_memory().unwrap();
        let outcome = export_sync_outcome(&conn).unwrap();

        let document: sync::Document = serde_json::from_str(&outcome.text).unwrap();
        assert_eq!(document.doc_version, sync::DOC_VERSION);
        assert_eq!(outcome.feeds_exported, 0);
        assert_eq!(outcome.folders_exported, 0);
        assert_eq!(outcome.marks_exported, 0);

        let as_ipc: serde_json::Value = serde_json::to_value(&outcome).unwrap();
        assert_eq!(as_ipc["text"].as_str().unwrap(), outcome.text);
    }

    #[test]
    fn importing_an_export_into_an_empty_library_changes_nothing() {
        let conn = db::open_memory().unwrap();
        let text = export_sync_outcome(&conn).unwrap().text;

        let summary = import_sync_outcome(&conn, &text).unwrap();
        assert_eq!(summary.feeds_added, 0);
        assert_eq!(summary.folders_added, 0);
        assert_eq!(summary.marks_recorded_for_later, 0);
        serde_json::to_value(&summary).unwrap();
    }

    #[test]
    fn a_document_this_build_cannot_read_reaches_the_ui_as_a_message() {
        let conn = db::open_memory().unwrap();
        let error = import_sync_outcome(
            &conn,
            r#"{"doc_version": 99, "read_horizon_day": "2026-01-01"}"#,
        )
        .unwrap_err();
        assert!(error.contains("version 99"), "{error}");
    }

    /// A log row has to survive the IPC boundary with every field the dialog
    /// prints: what it added on success, and what went wrong on failure.
    #[test]
    fn a_refresh_log_row_reaches_the_ui_with_its_outcome() {
        let conn = db::open_memory().unwrap();
        let feed = db::insert_or_update_feed(&conn, "https://a.example/feed", "A", None, None)
            .unwrap();
        db::record_refresh_attempt(
            &conn,
            feed,
            "2026-01-01T00:00:00+00:00",
            0,
            Some(429),
            Some("slow down"),
        )
        .unwrap();
        db::record_refresh_attempt(&conn, feed, "2026-01-02T00:00:00+00:00", 12, None, None)
            .unwrap();

        let rows = db::list_refresh_log(&conn, None, false, None, 10).unwrap();
        let failed = serde_json::to_value(&rows[1]).unwrap();
        assert_eq!(failed["feed_title"], "A");
        assert_eq!(failed["attempted_at"], "2026-01-01T00:00:00+00:00");
        assert_eq!(failed["ok"], false);
        assert_eq!(failed["new_entries"], 0);
        assert_eq!(failed["http_status"], 429);
        assert_eq!(failed["error"], "slow down");

        let ok = serde_json::to_value(&rows[0]).unwrap();
        assert_eq!(ok["ok"], true);
        assert_eq!(ok["new_entries"], 12);
        assert_eq!(ok["http_status"], serde_json::Value::Null);
        assert_eq!(ok["error"], serde_json::Value::Null);
    }

    /// Registration is the one thing `cargo check` cannot catch: a command that
    /// exists but is missing from the handler simply never runs from the UI.    #[test]
    fn every_sync_command_is_registered_with_the_handler() {
        let source = include_str!("lib.rs");
        let handler = source
            .split("generate_handler![")
            .nth(1)
            .and_then(|rest| rest.split(']').next())
            .expect("a handler list");
        for command in [
            "refresh_feed",
            "starred_feed_ids",
            "set_feed_interval",
            "set_feed_paused",
            "set_feed_max_entries",
            "load_refresh_settings",
            "save_refresh_settings",
            "load_retention",
            "save_retention",
            "load_refresh_notification",
            "save_refresh_notification",
            "list_refresh_log",
            "load_translation_settings",
            "save_translation_settings",
            "translate_batch",
            "fetch_entry_full_text",
            "load_x_cookie",
            "save_x_cookie",
            "load_natfrp_token",
            "save_natfrp_token",
            "prune_now",
            "load_sync_config",
            "save_sync_config",
            "test_sync_connection",
            "sync_now",
            "sync_state",
            "export_sync_document",
            "import_sync_document",
        ] {
            assert!(handler.contains(command), "{command} is not registered");
        }
    }

    /// The startup hook is the one cleanup trigger every installation gets —
    /// sync is manual and the scheduler tick only runs with the schedule — so
    /// its presence is wiring worth pinning, the same way the handler list
    /// above is. The behavior itself lives in `prune_with_retention`'s tests.
    #[test]
    fn the_startup_hook_runs_the_retention_cleanup() {
        let source = include_str!("lib.rs");
        assert!(
            source.contains("db::prune_with_retention(&conn)"),
            "setup must run the retention cleanup on every launch"
        );
    }

    #[test]
    fn an_unconfigured_connection_reports_no_state_and_no_changes() {
        let conn = db::open_memory().unwrap();

        let state = sync_state_of(&conn).unwrap();
        assert!(!state.configured, "nothing is configured");
        assert!(!state.pending, "an unconfigured connection owes the server nothing");
        assert!(state.last.is_none());
    }

    #[test]
    fn a_configured_connection_carries_the_pending_statement() {
        let conn = db::open_memory().unwrap();
        db::save_sync_config(
            &conn,
            &db::SyncConfig {
                url: "https://dav.example/dav".into(),
                path: "state.json".into(),
                username: "me".into(),
                password: "secret".into(),
                accept_invalid_certs: false,
            },
        )
        .unwrap();
        let url = webdav::document_url("https://dav.example/dav", "state.json").unwrap();

        // Configured but never synced: it cannot claim the server has the
        // library, and there is no status to show either.
        let never = sync_state_of(&conn).unwrap();
        assert!(never.configured);
        assert!(never.pending, "no baseline means the server has never seen this");
        assert!(never.last.is_none());

        let baseline = db::current_counter(&conn).unwrap();
        db::set_remote_baseline(&conn, &url, Some(baseline)).unwrap();
        assert!(!sync_state_of(&conn).unwrap().pending, "baseline matches the counter");

        db::next_counter(&conn).unwrap();
        assert!(sync_state_of(&conn).unwrap().pending, "an edit since the baseline");
    }

}
