use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;

pub const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS feeds (
    id INTEGER PRIMARY KEY,
    url TEXT NOT NULL UNIQUE,
    title TEXT NOT NULL,
    site_url TEXT,
    last_fetched_at TEXT
);

CREATE TABLE IF NOT EXISTS entries (
    id INTEGER PRIMARY KEY,
    feed_id INTEGER NOT NULL REFERENCES feeds(id) ON DELETE CASCADE,
    guid TEXT NOT NULL,
    title TEXT NOT NULL,
    link TEXT,
    content_html TEXT NOT NULL,
    published_at TEXT,
    is_read INTEGER NOT NULL DEFAULT 0,
    UNIQUE(feed_id, guid)
);

CREATE INDEX IF NOT EXISTS idx_entries_feed ON entries(feed_id, published_at DESC);
CREATE INDEX IF NOT EXISTS idx_entries_read ON entries(is_read, published_at DESC);
";

/// Folders group feeds; a NULL `feeds.folder_id` means uncategorized.
pub const FOLDERS_TABLE: &str = "
CREATE TABLE IF NOT EXISTS folders (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL
);
";

/// Columns added after the original schema shipped. Applied on every open;
/// each statement is skipped when the column already exists.
const COLUMN_MIGRATIONS: &[&str] = &[
    "ALTER TABLE feeds ADD COLUMN folder_id INTEGER REFERENCES folders(id)",
    "ALTER TABLE entries ADD COLUMN is_starred INTEGER NOT NULL DEFAULT 0",
    "ALTER TABLE feeds ADD COLUMN custom_title TEXT",
    // Arrival time. Needed for a total ordering: `published_at` is nullable,
    // and keyset paging cannot compare against NULL.
    "ALTER TABLE entries ADD COLUMN created_at TEXT",
    // Row detail: a plain-text snippet and an absolute cover image URL, both
    // derived at ingest. NULL means "stored before these existed", which is
    // exactly what the one-time backfill looks for.
    "ALTER TABLE entries ADD COLUMN excerpt TEXT",
    "ALTER TABLE entries ADD COLUMN image_url TEXT",
    // Shared-state bookkeeping. `uuid` is the identity a folder keeps when it
    // is copied to another installation; the ids above are local and never
    // leave this database. Each independently settable field carries the
    // counter of the edit that set it, so two installations can resolve a
    // conflict without comparing clocks.
    "ALTER TABLE folders ADD COLUMN uuid TEXT",
    "ALTER TABLE folders ADD COLUMN name_ctr INTEGER NOT NULL DEFAULT 0",
    "ALTER TABLE folders ADD COLUMN sync_ctr INTEGER NOT NULL DEFAULT 0",
    "ALTER TABLE feeds ADD COLUMN sync_ctr INTEGER NOT NULL DEFAULT 0",
    "ALTER TABLE feeds ADD COLUMN custom_title_ctr INTEGER NOT NULL DEFAULT 0",
    "ALTER TABLE feeds ADD COLUMN folder_ctr INTEGER NOT NULL DEFAULT 0",
    // How often the subscription may be fetched, and the ordering value of the
    // edit that last set it. The default is written by the column itself, so
    // rows stored before this column existed take it too: a feed never has an
    // unset interval, which is what keeps "unset" from meaning something
    // different from "one hour" once documents start carrying the value.
    "ALTER TABLE feeds ADD COLUMN min_interval_minutes INTEGER NOT NULL DEFAULT 60",
    "ALTER TABLE feeds ADD COLUMN min_interval_ctr INTEGER NOT NULL DEFAULT 0",
    // The feed's icon URL, discovered automatically at first fetch and never
    // overwritten once set; `icon_ctr` marks it user-owned (see set_feed_icon).
    "ALTER TABLE feeds ADD COLUMN icon_url TEXT",
    "ALTER TABLE feeds ADD COLUMN icon_ctr INTEGER NOT NULL DEFAULT 0",
    // Translation of the title and the excerpt, with the source text each was
    // translated from. NULL in the _zh columns means "no translation
    // available" — not yet attempted, not needed (the source is Chinese), or
    // not yet relevant (read) — which is exactly the state the queue's
    // predicate selects, so no backfill is needed for rows stored before these
    // existed. The _src columns are the fingerprint that makes a publisher's
    // edit visible as an inequality: they, like the _zh columns, are left out
    // of upsert_entry's DO UPDATE SET on purpose, so a re-fetch never touches
    // a translation.
    "ALTER TABLE entries ADD COLUMN title_zh TEXT",
    "ALTER TABLE entries ADD COLUMN excerpt_zh TEXT",
    "ALTER TABLE entries ADD COLUMN zh_src_title TEXT",
    "ALTER TABLE entries ADD COLUMN zh_src_excerpt TEXT",
    // Entry attribution: the entry's author name and, when the ingestion path
    // knows one, an absolute avatar URL. NULL means "stored before this column
    // existed" or "the source declared no author"; there is no backfill —
    // rows written before this column keep NULL until their feed is fetched
    // again.
    "ALTER TABLE entries ADD COLUMN author TEXT",
    "ALTER TABLE entries ADD COLUMN author_avatar_url TEXT",
    // Whether the subscription is paused. A paused feed takes part in no
    // fetch, and its edit carries its own counter so the choice travels in the
    // sync document like the interval does.
    "ALTER TABLE feeds ADD COLUMN is_paused INTEGER NOT NULL DEFAULT 0",
    "ALTER TABLE feeds ADD COLUMN is_paused_ctr INTEGER NOT NULL DEFAULT 0",
    // How many entries one fetch of this feed may take, from the front of the
    // feed's own entry list. NULL means no limit, which is what every feed
    // starts with.
    "ALTER TABLE feeds ADD COLUMN max_entries_per_fetch INTEGER",
    "ALTER TABLE feeds ADD COLUMN max_entries_per_fetch_ctr INTEGER NOT NULL DEFAULT 0",
    // Full text fetched from the entry's own article page, as an override over
    // the feed-provided `content_html`. NULL means none was fetched. Refreshes
    // keep updating `content_html` and never touch this column, so a fetched
    // body survives later refreshes.
    "ALTER TABLE entries ADD COLUMN full_text_html TEXT",
];

/// The interval a subscription is given when nobody has chosen one.
pub const DEFAULT_MIN_INTERVAL_MINUTES: i64 = 60;

/// The shortest interval a subscription may be given: one minute, the smallest
/// unit the edit dialog offers and the unit the column stores. Anything shorter
/// is not representable, so it is refused rather than rounded up.
pub const MIN_MIN_INTERVAL_MINUTES: i64 = 1;

/// Columns that have been retired from a table and are dropped on open.
///
/// Kept apart from `COLUMN_MIGRATIONS` because the two tolerate opposite
/// errors: an added column that already exists is fine, and a dropped column
/// that is already gone is fine. A fresh database never created these, so
/// its drop reports "no such column" and is skipped.
const RETIRED_COLUMNS: &[&str] = &[
    // The last failure reason used to live on the feed row, overwritten by
    // every attempt and cleared by the next success. It now lives in
    // `refresh_log`, where the history is, and nothing maintains this column.
    "ALTER TABLE feeds DROP COLUMN last_error",
];

/// One row per refresh attempt, successful or failed. Device-local on purpose:
/// this is a log of what this installation did, never part of the sync
/// document, and a row goes with the feed it belongs to.
///
/// `attempted_at` is RFC3339 in UTC, the same format `feeds.last_fetched_at`
/// carries, so the two compare and prune the same way. On success
/// `new_entries` is what the attempt added and `http_status`/`error` are NULL;
/// on failure `new_entries` is 0 and the other two carry what went wrong (the
/// status only when the server answered).
pub const REFRESH_LOG_TABLE: &str = "
CREATE TABLE IF NOT EXISTS refresh_log (
    id INTEGER PRIMARY KEY,
    feed_id INTEGER NOT NULL REFERENCES feeds(id) ON DELETE CASCADE,
    attempted_at TEXT NOT NULL,
    ok INTEGER NOT NULL,
    new_entries INTEGER NOT NULL DEFAULT 0,
    http_status INTEGER,
    error TEXT
);

CREATE INDEX IF NOT EXISTS idx_refresh_log_time ON refresh_log(attempted_at DESC, id DESC);
CREATE INDEX IF NOT EXISTS idx_refresh_log_feed ON refresh_log(feed_id, attempted_at DESC, id DESC);
";

/// Indexes that depend on migrated columns.
const POST_MIGRATION: &str = "
CREATE INDEX IF NOT EXISTS idx_entries_starred ON entries(is_starred, published_at DESC);
-- Ordering position for every paginated query. Must be an expression index
-- because the key coalesces two columns; the query text has to match it
-- verbatim to be usable.
CREATE INDEX IF NOT EXISTS idx_entries_sort
  ON entries(COALESCE(published_at, created_at) DESC, id DESC);
";

/// Tables that carry state shared between installations. Created on every open;
/// every statement is idempotent.
pub const SYNC_TABLES: &str = "
CREATE TABLE IF NOT EXISTS app_meta (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

-- One row per entry carrying shared intent. Keyed by the copyable identity
-- rather than a local id, so a mark can be recorded before the entry itself has
-- been fetched. read and star are nullable on purpose: NULL means never set,
-- which is different from an explicit 0 and is what lets a mark-unread made on
-- one installation survive a merge instead of being reinstated.
CREATE TABLE IF NOT EXISTS sync_marks (
    feed_url TEXT NOT NULL,
    guid TEXT NOT NULL,
    day TEXT NOT NULL,
    read INTEGER,
    read_ctr INTEGER NOT NULL DEFAULT 0,
    star INTEGER,
    star_ctr INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (feed_url, guid)
);

CREATE INDEX IF NOT EXISTS idx_sync_marks_day ON sync_marks(day);

-- Removals. A feed or folder survives a merge only when it was created at a
-- higher counter than the removal that names it.
CREATE TABLE IF NOT EXISTS sync_tombstones (
    kind TEXT NOT NULL,
    key TEXT NOT NULL,
    ctr INTEGER NOT NULL,
    day TEXT NOT NULL,
    PRIMARY KEY (kind, key)
);

-- Where the document is kept. One row on purpose: whether it is configured is then a
-- single fact with no ordering question, and a reader either has a connection
-- or does not. The password is stored as it is used: this database already
-- holds the full reading history in plain text, and a keychain would add a
-- platform-specific dependency to protect one secret sitting beside far more
-- of them.
CREATE TABLE IF NOT EXISTS sync_config (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    url TEXT NOT NULL DEFAULT '',
    path TEXT NOT NULL DEFAULT '',
    username TEXT NOT NULL DEFAULT '',
    password TEXT NOT NULL DEFAULT '',
    accept_invalid_certs INTEGER NOT NULL DEFAULT 0
);
";

/// Columns added to the shared-state tables after they shipped. Applied after
/// `SYNC_TABLES` rather than with the main migration loop: on a fresh
/// database the table does not exist yet while that loop runs.
const SYNC_COLUMN_MIGRATIONS: &[&str] = &[
    // Headline and link of a starred entry, carried with the star so a mark
    // can be displayed before — or without — its entry arriving.
    "ALTER TABLE sync_marks ADD COLUMN title TEXT",
    "ALTER TABLE sync_marks ADD COLUMN link TEXT",
];

/// How long a read mark stays shareable. Stars are exempt.
pub const READ_WINDOW_DAYS: i64 = 7;

/// How long a removal is remembered. Must outlive the longest realistic gap
/// between two refreshes of the same library, so an installation that has been
/// out of use still learns about the removals it missed.
pub const TOMBSTONE_RETENTION_DAYS: i64 = 90;

pub const TOMBSTONE_FEED: &str = "feed";
pub const TOMBSTONE_FOLDER: &str = "folder";

/// Create the schema in an already-open connection. Safe to call on every open:
/// all statements are idempotent and column migrations tolerate being re-run.
pub fn init_schema(conn: &Connection) -> Result<(), rusqlite::Error> {
    conn.execute_batch(SCHEMA)?;
    conn.execute_batch(FOLDERS_TABLE)?;
    for sql in COLUMN_MIGRATIONS {
        match conn.execute_batch(sql) {
            Ok(()) => {}
            Err(e) if e.to_string().contains("duplicate column name") => {}
            Err(e) => return Err(e),
        }
    }
    // Arrival time for entries stored before the column existed. This only
    // ever fills rows that still have none, so it is safe to run on every open.
    conn.execute(
        "UPDATE entries SET created_at = datetime('now') WHERE created_at IS NULL",
        [],
    )?;
    for sql in RETIRED_COLUMNS {
        match conn.execute_batch(sql) {
            Ok(()) => {}
            Err(e) if e.to_string().contains("no such column") => {}
            Err(e) => return Err(e),
        }
    }
    conn.execute_batch(POST_MIGRATION)?;
    conn.execute_batch(REFRESH_LOG_TABLE)?;
    conn.execute_batch(SYNC_TABLES)?;
    for sql in SYNC_COLUMN_MIGRATIONS {
        match conn.execute_batch(sql) {
            Ok(()) => {}
            Err(e) if e.to_string().contains("duplicate column name") => {}
            Err(e) => return Err(e),
        }
    }
    backfill_folder_uuids(conn)?;
    ensure_device_id(conn)?;
    seed_marks_once(conn)?;
    // Derive row detail for entries stored before those columns existed. Only
    // touches rows whose excerpt is still NULL, so it self-terminates and is
    // safe to call on every open.
    backfill_row_details(conn)?;
    // Entries stored before the resource-URL policy existed cannot be repaired
    // by re-fetching (the raw feed HTML was never kept), so their stored URLs
    // are upgraded in place once. Guarded by `app_meta`, not by a condition on
    // the rows: the work is a full pass over the stored HTML.
    upgrade_stored_media_urls(conn)?;
    // Star marks written before headlines travelled with them get their
    // headline from the local entry when there is one; every star still
    // waiting for its entry then gets its placeholder, so stars that arrived
    // before this upgrade surface too. Both self-terminate and are safe on
    // every open.
    backfill_mark_titles(conn)?;
    materialize_waiting_stars(conn)?;
    Ok(())
}

/// Open (creating if needed) the application database at `path` and apply the schema.
pub fn open(path: &Path) -> Result<Connection, rusqlite::Error> {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let conn = Connection::open(path)?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    init_schema(&conn)?;
    Ok(conn)
}

/// Open an in-memory database with the schema applied (for tests).
#[cfg(test)]
pub fn open_memory() -> Result<Connection, rusqlite::Error> {
    let conn = Connection::open_in_memory()?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    init_schema(&conn)?;
    Ok(conn)
}

// --- Shared-state bookkeeping -------------------------------------------

/// Calendar day, as the short ISO prefix every stored timestamp shares.
fn today() -> String {
    Utc::now().format("%Y-%m-%d").to_string()
}

fn days_ago(days: i64) -> String {
    (Utc::now() - chrono::Duration::days(days))
        .format("%Y-%m-%d")
        .to_string()
}

fn parse_day(text: &str) -> Option<chrono::NaiveDate> {
    chrono::NaiveDate::parse_from_str(text, "%Y-%m-%d").ok()
}

/// Give every folder an identity that survives being copied to another
/// installation, and enforce uniqueness now that none are NULL. Runs on every
/// open; the `WHERE uuid IS NULL` guard makes it a no-op after the first.
fn backfill_folder_uuids(conn: &Connection) -> Result<(), rusqlite::Error> {
    conn.execute_batch(
        "UPDATE folders SET uuid = 'f-' || lower(hex(randomblob(8))) WHERE uuid IS NULL;
         CREATE UNIQUE INDEX IF NOT EXISTS idx_folders_uuid ON folders(uuid);",
    )
}

fn ensure_device_id(conn: &Connection) -> Result<(), rusqlite::Error> {
    conn.execute(
        "INSERT OR IGNORE INTO app_meta (key, value)
         VALUES ('device_id', 'dev-' || lower(hex(randomblob(6))))",
        [],
    )?;
    Ok(())
}

pub fn meta_get(conn: &Connection, key: &str) -> Result<Option<String>, rusqlite::Error> {
    conn.query_row(
        "SELECT value FROM app_meta WHERE key = ?1",
        params![key],
        |r| r.get(0),
    )
    .optional()
}

pub fn meta_set(conn: &Connection, key: &str, value: &str) -> Result<(), rusqlite::Error> {
    conn.execute(
        "INSERT INTO app_meta (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )?;
    Ok(())
}

/// This installation's identity. Written once and then stable for the life of
/// the database; it names the writer of a document for diagnostics and never
/// decides a merge.
// Only the tests read it today; a transport will name the writer with it.
#[allow(dead_code)]
pub fn device_id(conn: &Connection) -> Result<String, rusqlite::Error> {
    meta_get(conn, "device_id")?.ok_or(rusqlite::Error::QueryReturnedNoRows)
}

/// Hand out the next ordering value. Every shareable local edit takes one, so
/// values are unique per field and comparable across installations without
/// either side consulting a clock.
pub fn next_counter(conn: &Connection) -> Result<i64, rusqlite::Error> {
    conn.query_row(
        "INSERT INTO app_meta (key, value) VALUES ('counter', '1')
         ON CONFLICT(key) DO UPDATE
           SET value = CAST(CAST(app_meta.value AS INTEGER) + 1 AS TEXT)
         RETURNING CAST(value AS INTEGER)",
        [],
        |r| r.get(0),
    )
}

/// The current ordering value without taking one. A sync compares it with the
/// baseline it recorded to decide whether the library has moved since; reading
/// it must not itself look like an edit.
pub fn current_counter(conn: &Connection) -> Result<i64, rusqlite::Error> {
    Ok(meta_get(conn, "counter")?
        .and_then(|text| text.parse().ok())
        .unwrap_or(0))
}

/// Raise the counter above every value an imported document carried, so an edit
/// made after seeing those values outranks them everywhere.
pub fn raise_counter(conn: &Connection, floor: i64) -> Result<(), rusqlite::Error> {
    if floor <= 0 {
        return Ok(());
    }
    conn.execute(
        "INSERT INTO app_meta (key, value) VALUES ('counter', CAST(?1 AS TEXT))
         ON CONFLICT(key) DO UPDATE
           SET value = CAST(MAX(CAST(app_meta.value AS INTEGER), ?1) AS TEXT)",
        params![floor],
    )?;
    Ok(())
}

/// The day before which read marks are no longer shared. It is stored rather
/// than recomputed so that two installations reading the same document agree on
/// the window: `today - 7d` evaluated separately on each device would make every
/// merge look like a change.
///
/// The advance is capped at one day per call, so a device whose clock is far
/// ahead can never jump the horizon forward and discard marks that another
/// device, and its reader, still consider current.
pub fn advance_read_horizon(
    conn: &Connection,
    observed: Option<&str>,
) -> Result<String, rusqlite::Error> {
    let current = meta_get(conn, "read_horizon_day")?;
    let mut target = days_ago(READ_WINDOW_DAYS);
    // Only a well-formed date is accepted from a document, which also keeps the
    // value safe to interpolate into statements further down.
    if let Some(day) = observed.filter(|d| parse_day(d).is_some()) {
        if day > target.as_str() {
            target = day.to_string();
        }
    }
    if let Some(day) = current.as_deref() {
        if day > target.as_str() {
            target = day.to_string();
        }
    }
    if let Some(day) = current.as_deref().and_then(parse_day) {
        let cap = (day + chrono::Duration::days(1))
            .format("%Y-%m-%d")
            .to_string();
        if target > cap {
            target = cap;
        }
    }
    if current.as_deref() != Some(target.as_str()) {
        meta_set(conn, "read_horizon_day", &target)?;
    }
    Ok(target)
}

/// One row of the intent ledger.
#[derive(Debug, Clone, Serialize)]
pub struct MarkRow {
    pub feed_url: String,
    pub guid: String,
    /// The entry's ordering day, used for the read window.
    pub day: String,
    pub read: Option<bool>,
    pub read_ctr: i64,
    pub star: Option<bool>,
    pub star_ctr: i64,
    /// The starred entry's headline and link, filled from the entry when it
    /// exists and from the mark when it does not. Never set on a mark that
    /// carries no star.
    pub title: Option<String>,
    pub link: Option<String>,
}

/// Entry ordering day: the same expression the list pages by, truncated to a
/// calendar day so the read window can be applied to it.
const DAY_EXPR: &str = "substr(COALESCE(e.published_at, e.created_at), 1, 10)";

/// Record one entry's read state, or change nothing when the incoming value is
/// not newer than the stored one. Returns whether anything changed, which is
/// what makes re-importing the same document report no changes.
pub fn write_mark_read(
    conn: &Connection,
    feed_url: &str,
    guid: &str,
    day: &str,
    read: Option<bool>,
    ctr: i64,
) -> Result<bool, rusqlite::Error> {
    let changed = conn.execute(
        "INSERT INTO sync_marks (feed_url, guid, day, read, read_ctr)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(feed_url, guid) DO UPDATE SET
             day = excluded.day,
             read = excluded.read,
             read_ctr = excluded.read_ctr
         WHERE excluded.read_ctr > sync_marks.read_ctr
            OR (excluded.read_ctr = sync_marks.read_ctr
                AND sync_marks.read IS NOT excluded.read)",
        params![feed_url, guid, day, read.map(|b| b as i64), ctr],
    )?;
    Ok(changed > 0)
}

/// Resolve one independently settable field from two sides.
///
/// The higher counter wins. An exact tie is broken by the value itself rather
/// than by argument order, which is what keeps the merge symmetric: two
/// installations that never saw each other can produce the same counter.
/// A value present on either side survives against an absent one on the
/// other regardless of counters, because absence only ever means "written by
/// an older build".
pub(crate) fn pick_field<T: Ord + Clone>((a, a_ctr): (Option<T>, i64), (b, b_ctr): (Option<T>, i64)) -> (Option<T>, i64) {
    if a_ctr != b_ctr {
        return if a_ctr > b_ctr { (a, a_ctr) } else { (b, b_ctr) };
    }
    match (a, b) {
        (Some(a), Some(b)) => {
            if a >= b {
                (Some(a), a_ctr)
            } else {
                (Some(b), b_ctr)
            }
        }
        (Some(a), None) => (Some(a), a_ctr),
        (None, Some(b)) => (Some(b), b_ctr),
        (None, None) => (None, a_ctr),
    }
}

/// Star counterpart of `write_mark_read`.
///
/// The headline and link travel with the star so the mark stays displayable
/// before — or without — the entry it names. They are descriptive rather than
/// independently settable: a value present on either side survives, and two
/// present ones resolve by the mark's recorded order — the same rule `merge`
/// applies to the document.
pub fn write_mark_star(
    conn: &Connection,
    feed_url: &str,
    guid: &str,
    day: &str,
    star: Option<bool>,
    ctr: i64,
    title: Option<&str>,
    link: Option<&str>,
) -> Result<bool, rusqlite::Error> {
    let stored: Option<(String, Option<bool>, i64, Option<String>, Option<String>)> = conn
        .query_row(
            "SELECT day, star, star_ctr, title, link
             FROM sync_marks WHERE feed_url = ?1 AND guid = ?2",
            params![feed_url, guid],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()?;
    let Some((old_day, old_star, old_ctr, old_title, old_link)) = stored else {
        conn.execute(
            "INSERT INTO sync_marks (feed_url, guid, day, star, star_ctr, title, link)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![feed_url, guid, day, star.map(|b| b as i64), ctr, title, link],
        )?;
        return Ok(true);
    };

    // The star itself: the incoming edit wins unless the stored one outranks
    // it, which is the rule the SQL this replaced encoded in its WHERE.
    let outranks = ctr > old_ctr || (ctr == old_ctr && star != old_star);
    let (new_star, new_ctr, new_day) = if outranks {
        (star, ctr, day.to_string())
    } else {
        (old_star, old_ctr, old_day)
    };
    let (new_title, _) = pick_field((old_title.clone(), old_ctr), (title.map(str::to_string), ctr));
    let (new_link, _) = pick_field((old_link.clone(), old_ctr), (link.map(str::to_string), ctr));

    if !outranks && new_title == old_title && new_link == old_link {
        return Ok(false);
    }
    conn.execute(
        "UPDATE sync_marks
         SET day = ?1, star = ?2, star_ctr = ?3, title = ?4, link = ?5
         WHERE feed_url = ?6 AND guid = ?7",
        params![new_day, new_star.map(|b| b as i64), new_ctr, new_title, new_link, feed_url, guid],
    )?;
    Ok(true)
}

pub fn marks_all(conn: &Connection) -> Result<Vec<MarkRow>, rusqlite::Error> {
    let mut stmt = conn.prepare(
        // Ordered by the copyable identity, which is also the order `merge`
        // produces: the two renderings of one state must be byte-identical, so
        // that "is anything different" can be answered by comparing text.
        // A star exports the headline of the entry itself when there is one —
        // fresher than the copy in the mark — and the mark's own copy when the
        // entry is the very thing that has not arrived. A mark that never
        // carried a star has no copy of its own and exports neither.
        "SELECT m.feed_url, m.guid, m.day, m.read, m.read_ctr, m.star, m.star_ctr,
                COALESCE(CASE WHEN m.star = 1 THEN
                    (SELECT e.title FROM entries e JOIN feeds f ON f.id = e.feed_id
                     WHERE f.url = m.feed_url AND e.guid = m.guid) END, m.title),
                COALESCE(CASE WHEN m.star = 1 THEN
                    (SELECT e.link FROM entries e JOIN feeds f ON f.id = e.feed_id
                     WHERE f.url = m.feed_url AND e.guid = m.guid) END, m.link)
         FROM sync_marks m ORDER BY m.feed_url, m.guid",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(MarkRow {
            feed_url: r.get(0)?,
            guid: r.get(1)?,
            day: r.get(2)?,
            read: r.get::<_, Option<i64>>(3)?.map(|v| v != 0),
            read_ctr: r.get(4)?,
            star: r.get::<_, Option<i64>>(5)?.map(|v| v != 0),
            star_ctr: r.get(6)?,
            title: r.get(7)?,
            link: r.get(8)?,
        })
    })?;
    rows.collect()
}

pub fn prune_marks(conn: &Connection, horizon: &str) -> Result<usize, rusqlite::Error> {
    // A row that ever carried a star is kept forever: stars never expire, and
    // dropping the row would let another installation's older star record
    // reinstate a star the reader removed.
    conn.execute(
        "DELETE FROM sync_marks WHERE day < ?1 AND star IS NULL",
        params![horizon],
    )
}

/// Apply stored intent to the entries that exist locally. Rows whose state
/// would not change are left alone, so this is cheap enough to run after every
/// fetch as well as after an import.
pub fn apply_marks_to_entries(
    conn: &Connection,
    feed_id: Option<i64>,
) -> Result<usize, rusqlite::Error> {
    let scope = if feed_id.is_some() { " AND f.id = ?1" } else { "" };
    let sql = format!(
        "UPDATE entries AS e
         SET is_read = COALESCE(m.read, e.is_read),
             is_starred = COALESCE(m.star, e.is_starred)
         FROM sync_marks m JOIN feeds f ON f.url = m.feed_url
         WHERE e.feed_id = f.id AND e.guid = m.guid
           AND (COALESCE(m.read, e.is_read) <> e.is_read
                OR COALESCE(m.star, e.is_starred) <> e.is_starred){scope}"
    );
    match feed_id {
        Some(id) => conn.execute(&sql, params![id]),
        None => conn.execute(&sql, []),
    }
}

/// The copyable identity, ordering day, and display of one entry.
fn entry_mark_key(
    conn: &Connection,
    entry_id: i64,
) -> Result<Option<(String, String, String, String, Option<String>)>, rusqlite::Error> {
    conn.query_row(
        "SELECT f.url, e.guid, substr(COALESCE(e.published_at, e.created_at), 1, 10),
                e.title, e.link
         FROM entries e JOIN feeds f ON f.id = e.feed_id WHERE e.id = ?1",
        params![entry_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
    )
    .optional()
}

/// Record a single entry's read state. Entries already outside the window are
/// left out at write time rather than pruned later, so the ledger never fills
/// with rows that are discarded within hours.
fn record_read_mark(conn: &Connection, entry_id: i64, is_read: bool) -> Result<(), String> {
    let horizon = advance_read_horizon(conn, None).map_err(|e| e.to_string())?;
    let Some((feed_url, guid, day, _, _)) = entry_mark_key(conn, entry_id).map_err(|e| e.to_string())?
    else {
        return Ok(());
    };
    if day < horizon {
        return Ok(());
    }
    let ctr = next_counter(conn).map_err(|e| e.to_string())?;
    write_mark_read(conn, &feed_url, &guid, &day, Some(is_read), ctr)
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn record_star_mark(conn: &Connection, entry_id: i64, is_starred: bool) -> Result<(), String> {
    let Some((feed_url, guid, day, title, link)) =
        entry_mark_key(conn, entry_id).map_err(|e| e.to_string())?
    else {
        return Ok(());
    };
    let ctr = next_counter(conn).map_err(|e| e.to_string())?;
    write_mark_star(
        conn,
        &feed_url,
        &guid,
        &day,
        Some(is_starred),
        ctr,
        Some(&title),
        link.as_deref(),
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

/// Bulk counterpart of `record_read_mark`, for the batch actions. One statement
/// per batch instead of one per row: marking a scope read can touch thousands of
/// entries. `ctr` and `horizon` are formatted rather than bound because a bare
/// `?` that appears before this statement's WHERE clause would renumber the
/// scope conditions' placeholders; both values are integers and a parsed date.
fn record_read_marks_for_where(
    conn: &Connection,
    conditions: &str,
    params: &[Param],
    ctr: i64,
    horizon: &str,
) -> Result<usize, String> {
    let sql = format!(
        "INSERT INTO sync_marks (feed_url, guid, day, read, read_ctr)
         SELECT f.url, e.guid, {day}, 1, {ctr}
         FROM entries e JOIN feeds f ON f.id = e.feed_id
         WHERE e.is_read = 1 AND {day} >= '{horizon}'{conditions}
         ON CONFLICT(feed_url, guid) DO UPDATE SET
             read = 1, read_ctr = excluded.read_ctr
         WHERE excluded.read_ctr > sync_marks.read_ctr",
        day = DAY_EXPR,
        ctr = ctr,
        horizon = horizon,
        conditions = if conditions.is_empty() {
            String::new()
        } else {
            format!(" AND {conditions}")
        },
    );
    let refs = bind_refs(params);
    conn.execute(&sql, refs.as_slice())
        .map_err(|e| e.to_string())
}

fn record_read_marks_for_ids(conn: &Connection, ids: &[i64]) -> Result<usize, String> {
    if ids.is_empty() {
        return Ok(0);
    }
    let horizon = advance_read_horizon(conn, None).map_err(|e| e.to_string())?;
    let ctr = next_counter(conn).map_err(|e| e.to_string())?;
    let placeholders = vec!["?"; ids.len()].join(",");
    let conditions = format!("e.id IN ({placeholders})");
    let params: Vec<Param> = ids.iter().map(|id| Box::new(*id) as Param).collect();
    record_read_marks_for_where(conn, &conditions, &params, ctr, &horizon)
}

/// One-time seed of the ledger from the entries that predate it. Without it the
/// ledger and the entry columns would disagree from the first import onward, and
/// the reader's existing stars would look like they were dropped. Seeded rows
/// carry counter 0 — the weakest possible — so any real edit or import outranks
/// them.
fn seed_marks_once(conn: &Connection) -> Result<(), rusqlite::Error> {
    if meta_get(conn, "marks_seeded")?.is_some() {
        return Ok(());
    }
    let horizon = days_ago(READ_WINDOW_DAYS);
    conn.execute(
        &format!(
            "INSERT OR IGNORE INTO sync_marks
                 (feed_url, guid, day, read, read_ctr, star, star_ctr)
             SELECT f.url, e.guid, {day}, e.is_read, 0, e.is_starred, 0
             FROM entries e JOIN feeds f ON f.id = e.feed_id
             WHERE (e.is_read = 1 AND {day} >= '{horizon}') OR e.is_starred = 1",
            day = DAY_EXPR,
            horizon = horizon,
        ),
        [],
    )?;
    // Read marks older than the window are skipped, but every starred entry is
    // seeded regardless of age, because stars never expire.
    meta_set(conn, "marks_seeded", &horizon)?;
    Ok(())
}

/// Fill the headline and link of star marks from the entry they name, for
/// marks written before those columns existed. Only fills what is missing, so
/// it self-terminates and is safe to run on every open.
fn backfill_mark_titles(conn: &Connection) -> Result<usize, rusqlite::Error> {
    conn.execute(
        "UPDATE sync_marks
         SET title = (SELECT e.title FROM entries e JOIN feeds f ON f.id = e.feed_id
                      WHERE f.url = sync_marks.feed_url AND e.guid = sync_marks.guid),
             link = (SELECT e.link FROM entries e JOIN feeds f ON f.id = e.feed_id
                     WHERE f.url = sync_marks.feed_url AND e.guid = sync_marks.guid)
         WHERE star = 1
           AND title IS NULL
           AND EXISTS (SELECT 1 FROM entries e JOIN feeds f ON f.id = e.feed_id
                       WHERE f.url = sync_marks.feed_url AND e.guid = sync_marks.guid)",
        [],
    )
}

/// Turn star marks whose entry is missing into placeholder entries, so a star
/// synced from another installation is visible before — or without — a fetch.
///
/// The placeholder is an ordinary row: it lists, counts, and opens like any
/// other entry, and the conflict path of `upsert_entry` replaces it with the
/// real entry when one arrives, keeping the star. A second run finds the rows
/// present and inserts nothing, so this is safe on every import and every
/// open.
pub fn materialize_waiting_stars(conn: &Connection) -> Result<usize, rusqlite::Error> {
    conn.execute(
        "INSERT INTO entries
           (feed_id, guid, title, link, content_html, excerpt, image_url,
            published_at, created_at, is_read, is_starred)
         SELECT f.id, m.guid, COALESCE(m.title, m.link, m.guid), m.link,
                '', NULL, NULL, m.day, datetime('now'), COALESCE(m.read, 0), 1
         FROM sync_marks m
         JOIN feeds f ON f.url = m.feed_url
         WHERE m.star = 1
           AND NOT EXISTS (
               SELECT 1 FROM entries e WHERE e.feed_id = f.id AND e.guid = m.guid)
         ON CONFLICT(feed_id, guid) DO NOTHING",
        [],
    )
}

/// One remembered removal.
#[derive(Debug, Clone, Serialize)]
pub struct TombstoneRow {
    pub kind: String,
    pub key: String,
    pub ctr: i64,
    pub day: String,
}

/// Record (or strengthen) a removal. Imported documents carry their own day, so
/// the fields are parameters rather than the local clock.
pub fn raise_tombstone(
    conn: &Connection,
    kind: &str,
    key: &str,
    ctr: i64,
    day: &str,
) -> Result<(), rusqlite::Error> {
    conn.execute(
        "INSERT INTO sync_tombstones (kind, key, ctr, day) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(kind, key) DO UPDATE SET
             ctr = MAX(sync_tombstones.ctr, excluded.ctr),
             day = MAX(sync_tombstones.day, excluded.day)",
        params![kind, key, ctr, day],
    )?;
    Ok(())
}

fn record_tombstone(conn: &Connection, kind: &str, key: &str) -> Result<i64, rusqlite::Error> {
    let ctr = next_counter(conn)?;
    raise_tombstone(conn, kind, key, ctr, &today())?;
    Ok(ctr)
}

pub fn tombstones_all(conn: &Connection) -> Result<Vec<TombstoneRow>, rusqlite::Error> {
    let mut stmt = conn.prepare(
        "SELECT kind, key, ctr, day FROM sync_tombstones ORDER BY kind, key",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(TombstoneRow {
            kind: r.get(0)?,
            key: r.get(1)?,
            ctr: r.get(2)?,
            day: r.get(3)?,
        })
    })?;
    rows.collect()
}

/// Drop removals old enough that every installation has had a chance to see
/// them, so the document does not grow without bound.
pub fn prune_tombstones(conn: &Connection) -> Result<usize, rusqlite::Error> {
    conn.execute(
        "DELETE FROM sync_tombstones WHERE day < ?1",
        params![days_ago(TOMBSTONE_RETENTION_DAYS)],
    )
}

/// The counter of the removal recorded for a feed URL or folder identity, or 0
/// when there is none.
pub fn tombstone_ctr(
    conn: &Connection,
    kind: &str,
    key: &str,
) -> Result<i64, rusqlite::Error> {
    Ok(conn
        .query_row(
            "SELECT ctr FROM sync_tombstones WHERE kind = ?1 AND key = ?2",
            params![kind, key],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or(0))
}

// --- The remote connection ----------------------------------------------

/// Where the document is kept. `accept_invalid_certs` exists for the self-signed
/// servers a home WebDAV setup usually presents; it applies only to the sync
/// client, never to feed fetching.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SyncConfig {
    pub url: String,
    pub path: String,
    pub username: String,
    pub password: String,
    pub accept_invalid_certs: bool,
}

impl SyncConfig {
    /// A server URL is the one thing that cannot be guessed or defaulted.
    pub fn is_configured(&self) -> bool {
        !self.url.trim().is_empty()
    }
}

pub fn load_sync_config(conn: &Connection) -> Result<Option<SyncConfig>, rusqlite::Error> {
    conn.query_row(
        "SELECT url, path, username, password, accept_invalid_certs
         FROM sync_config WHERE id = 1",
        [],
        |r| {
            Ok(SyncConfig {
                url: r.get(0)?,
                path: r.get(1)?,
                username: r.get(2)?,
                password: r.get(3)?,
                accept_invalid_certs: r.get::<_, i64>(4)? != 0,
            })
        },
    )
    .optional()
}

pub fn save_sync_config(conn: &Connection, config: &SyncConfig) -> Result<(), rusqlite::Error> {
    conn.execute(
        "INSERT INTO sync_config (id, url, path, username, password, accept_invalid_certs)
         VALUES (1, ?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(id) DO UPDATE SET
             url = excluded.url,
             path = excluded.path,
             username = excluded.username,
             password = excluded.password,
             accept_invalid_certs = excluded.accept_invalid_certs",
        params![
            config.url.trim(),
            config.path.trim(),
            config.username.trim(),
            config.password,
            config.accept_invalid_certs as i64
        ],
    )?;
    // The document the per-document records belong to may have just changed:
    // records for any other document are retired with it. Local only — saving
    // never contacts the server.
    prune_retired_remote_records_for_config(conn)?;
    Ok(())
}

/// When the library updates itself. Device-local, unlike the library: it lives
/// in `app_meta`, which never leaves this database, so two installations may
/// decide differently without fighting over a shared document.
///
/// There is no interval here: how often a subscription is fetched is a property
/// of that subscription (`feeds.min_interval_minutes`), which the sync document
/// does carry. What is left is the one library-wide choice — whether the
/// application updates on its own at all.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RefreshSettings {
    pub enabled: bool,
}

const REFRESH_SETTINGS_KEY: &str = "refresh_settings";

impl Default for RefreshSettings {
    fn default() -> Self {
        Self { enabled: false }
    }
}

/// The saved setting, or the default (off) when none was saved. A stored value
/// this build cannot parse falls back to the default rather than failing the
/// dialog the reader cannot fix. Unknown fields are ignored, so a value written
/// by a build that still stored an interval loads with the switch alone.
pub fn load_refresh_settings(conn: &Connection) -> Result<RefreshSettings, String> {
    let raw = meta_get(conn, REFRESH_SETTINGS_KEY).map_err(|e| e.to_string())?;
    let Some(raw) = raw else {
        return Ok(RefreshSettings::default());
    };
    Ok(serde_json::from_str(&raw).unwrap_or_default())
}

pub fn save_refresh_settings(conn: &Connection, settings: &RefreshSettings) -> Result<(), String> {
    let text = serde_json::to_string(settings).map_err(|e| e.to_string())?;
    meta_set(conn, REFRESH_SETTINGS_KEY, &text).map_err(|e| e.to_string())
}

/// How titles and excerpts are translated. Device-local like the refresh
/// schedule: it lives in `app_meta`, which never leaves this database, so a
/// sync document never carries it and two installations may run different
/// providers or none.
///
/// The shape is deliberately the generic OpenAI-compatible triple — base URL,
/// key, model — so OpenRouter, DeepSeek, or a local Ollama each fit by
/// configuration alone and no provider is hard-coded. A fresh library reads
/// back as all-empty and off: the reference endpoint is carried by the
/// dialog's placeholder, not by a stored default, so nothing configured ever
/// looks configured.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TranslationSettings {
    pub enabled: bool,
    pub base_url: String,
    pub api_key: String,
    pub model: String,
}

const TRANSLATION_SETTINGS_KEY: &str = "translation_settings";

impl Default for TranslationSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            base_url: String::new(),
            api_key: String::new(),
            model: String::new(),
        }
    }
}

impl TranslationSettings {
    /// `None` when translation is off or the configuration is complete;
    /// otherwise the name of the first missing field. The dialog reports this
    /// at save time so an incomplete configuration fails visibly instead of
    /// silently producing no translations later.
    pub fn missing_field(&self) -> Option<&'static str> {
        if !self.enabled {
            return None;
        }
        if self.base_url.trim().is_empty() {
            return Some("base URL");
        }
        if self.api_key.trim().is_empty() {
            return Some("API key");
        }
        if self.model.trim().is_empty() {
            return Some("model");
        }
        None
    }
}

/// The saved configuration, or the default (off, reference base URL, no key,
/// no model) when none was saved. A stored value this build cannot parse falls
/// back to the default rather than failing the dialog the reader cannot fix.
pub fn load_translation_settings(conn: &Connection) -> Result<TranslationSettings, String> {
    let raw = meta_get(conn, TRANSLATION_SETTINGS_KEY).map_err(|e| e.to_string())?;
    let Some(raw) = raw else {
        return Ok(TranslationSettings::default());
    };
    Ok(serde_json::from_str(&raw).unwrap_or_default())
}

pub fn save_translation_settings(
    conn: &Connection,
    settings: &TranslationSettings,
) -> Result<(), String> {
    let text = serde_json::to_string(settings).map_err(|e| e.to_string())?;
    meta_set(conn, TRANSLATION_SETTINGS_KEY, &text).map_err(|e| e.to_string())
}

/// The cookie the X source collects with, as the reader pasted it.
///
/// Device-local like the refresh schedule: it lives in `app_meta`, which never
/// leaves this database, so a sync document never carries it — the settings
/// specification requires exactly that, and it is why this is not a field of
/// anything shareable.
///
/// Stored as one string rather than split into the parts a request needs:
/// everything else the request carries is derived from it (see `sources::x`).
const X_COOKIE_KEY: &str = "x_cookie";

/// The stored cookie, or `None` when none is stored.
///
/// Clearing the field stores an empty value, which reads back as no cookie, so
/// a cleared cookie fails the collection for want of one instead of being sent.
pub fn load_x_cookie(conn: &Connection) -> Result<Option<String>, String> {
    let raw = meta_get(conn, X_COOKIE_KEY).map_err(|e| e.to_string())?;
    Ok(raw
        .map(|raw| raw.trim().to_string())
        .filter(|raw| !raw.is_empty()))
}

pub fn save_x_cookie(conn: &Connection, cookie: &str) -> Result<(), String> {
    meta_set(conn, X_COOKIE_KEY, cookie.trim()).map_err(|e| e.to_string())
}

/// The access key (访问密钥) the natfrp source collects with.
///
/// Device-local for exactly the reason the X cookie is: it lives in `app_meta`,
/// which never leaves this database, so a sync document never carries it.
const NATFRP_TOKEN_KEY: &str = "natfrp_token";

/// The stored access key, or `None` when none is stored.
///
/// Clearing the field stores an empty value, which reads back as no key, so a
/// cleared key fails the collection for want of one instead of being sent — the
/// same rule as [`load_x_cookie`].
pub fn load_natfrp_token(conn: &Connection) -> Result<Option<String>, String> {
    let raw = meta_get(conn, NATFRP_TOKEN_KEY).map_err(|e| e.to_string())?;
    Ok(raw
        .map(|raw| raw.trim().to_string())
        .filter(|raw| !raw.is_empty()))
}

pub fn save_natfrp_token(conn: &Connection, token: &str) -> Result<(), String> {
    meta_set(conn, NATFRP_TOKEN_KEY, token.trim()).map_err(|e| e.to_string())
}

/// How long stored entries are kept. Device-local like the refresh schedule:
/// it governs this installation's own rows and never enters the sync document
/// (which carries no entries at all).
///
/// Stored as one of exactly these three strings — never as a raw number — so
/// the dialog offers exactly the three choices the specification names, and a
/// future build's new choice degrades to the default here rather than being
/// silently accepted as some other window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RetentionSetting {
    Days90,
    Days365,
    Never,
}

const RETENTION_KEY: &str = "retention";

impl Default for RetentionSetting {
    fn default() -> Self {
        // The specification's default: one year, in force from the first
        // cleanup on a library that has saved no choice.
        Self::Days365
    }
}

impl RetentionSetting {
    /// The window in days, or `None` when retention is off.
    pub fn window_days(&self) -> Option<i64> {
        match self {
            Self::Days90 => Some(90),
            Self::Days365 => Some(365),
            Self::Never => None,
        }
    }
}

/// The saved retention choice, or the default (one year) when none was saved.
/// A value this build cannot parse falls back to the default rather than
/// failing the dialog the reader cannot fix — the same contract as the refresh
/// schedule above.
pub fn load_retention(conn: &Connection) -> Result<RetentionSetting, String> {
    let raw = meta_get(conn, RETENTION_KEY).map_err(|e| e.to_string())?;
    let Some(raw) = raw else {
        return Ok(RetentionSetting::default());
    };
    Ok(serde_json::from_str(&raw).unwrap_or_default())
}

pub fn save_retention(conn: &Connection, setting: RetentionSetting) -> Result<(), String> {
    let text = serde_json::to_string(&setting).map_err(|e| e.to_string())?;
    meta_set(conn, RETENTION_KEY, &text).map_err(|e| e.to_string())
}

/// Whether a finished refresh run reports itself with a system notification.
/// Device-local like the retention window: `app_meta`, never in the sync
/// document, applied from the next finished run with no restart.
///
/// Stored as one of exactly two strings — never a parsed JSON boolean — so a
/// value this build cannot read means "off", which is both the specification's
/// default and the quiet direction to fail in.
const REFRESH_NOTIFICATION_KEY: &str = "refresh_notification";

/// The saved choice, or `false` (the default) when nothing was saved.
pub fn load_refresh_notification(conn: &Connection) -> Result<bool, String> {
    let raw = meta_get(conn, REFRESH_NOTIFICATION_KEY).map_err(|e| e.to_string())?;
    Ok(raw.as_deref() == Some("on"))
}

pub fn save_refresh_notification(conn: &Connection, enabled: bool) -> Result<(), String> {
    let text = if enabled { "on" } else { "off" };
    meta_set(conn, REFRESH_NOTIFICATION_KEY, text).map_err(|e| e.to_string())
}

/// An entry's age as one SQLite expression: publication time when that date
/// is present and plausible, arrival time otherwise. This is *the* age rule —
/// the write-side floor and the periodic prune must both derive from it,
/// because any divergence between them re-creates the delete/insert churn the
/// floor exists to prevent.
///
/// A publication date before 2000-01-01 counts as absent: feeds ship
/// epoch-era dates, and trusting them would have every entry from such a feed
/// refused at write time and pruned on the next cleanup, forever. NULL and
/// unparseable dates fall through to `created_at` the same way. Rows where
/// neither date exists evaluate to NULL and are kept — deleting on no
/// evidence would be the wrong direction.
pub const ENTRY_AGE_EXPR: &str =
    "datetime(COALESCE(CASE WHEN published_at >= '2000-01-01' THEN published_at END, created_at))";

/// The write-side half of the same rule, for an entry about to be stored:
/// arrival time is `now` for a fresh row, so only a plausible publication
/// date older than the window can refuse an entry. Mirrors `ENTRY_AGE_EXPR`
/// — the two are checked against the same dates in one test, because a
/// drift between them is exactly the churn loop the floor exists to stop.
pub fn entry_over_window(published_at: Option<&str>, window_days: i64) -> bool {
    let Some(published) = published_at else {
        return false;
    };
    let Ok(parsed) = chrono::DateTime::parse_from_rfc3339(published) else {
        return false;
    };
    let Some(minimum) = chrono::NaiveDate::from_ymd_opt(2000, 1, 1) else {
        return false;
    };
    if parsed.date_naive() < minimum {
        return false;
    }
    parsed < Utc::now() - chrono::Duration::days(window_days)
}

/// How many entries one cleanup batch removes. Bounded because the connection
/// is shared with every UI command: a single transaction over a first
/// cleanup's tens of thousands of rows would hold it for the whole run, and
/// the specification requires the list and counts to stay usable while
/// removal proceeds.
pub const PRUNE_BATCH: i64 = 500;

/// One bounded batch of the cleanup: over-age, unstarred entries, deleted
/// together. Starred entries are never candidates — a deleted starred entry
/// would be re-materialized as an empty placeholder by its surviving mark
/// (`materialize_waiting_stars`), so deleting it would only flash it back.
///
/// Reads the saved window per batch rather than taking it as an argument, so
/// a narrowed setting applies to the very next batch with no restart and no
/// cached window anywhere.
pub fn prune_next_batch(conn: &Connection) -> Result<usize, String> {
    let Some(days) = load_retention(conn)?.window_days() else {
        return Ok(0);
    };
    let ids: Vec<i64> = {
        let mut stmt = conn
            .prepare(&format!(
                "SELECT id FROM entries
                 WHERE is_starred = 0 AND {ENTRY_AGE_EXPR} < datetime('now', ?1)
                 LIMIT ?2"
            ))
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![format!("-{days} days"), PRUNE_BATCH], |row| row.get(0))
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<i64>, _>>().map_err(|e| e.to_string())?
    };
    if ids.is_empty() {
        return Ok(0);
    }
    let placeholders = ids.iter().map(|_| "?").collect::<Vec<_>>().join(",");
    conn.execute(
        &format!("DELETE FROM entries WHERE id IN ({placeholders})"),
        rusqlite::params_from_iter(ids.iter()),
    )
    .map_err(|e| e.to_string())
}

/// The full cleanup: repeats batches until fewer than a batch comes back.
/// With retention set to "never" the first batch reports zero and nothing is
/// deleted at all. The refresh log is pruned on the same pass, independently
/// of the entry window: its own limits always apply.
pub fn prune_with_retention(conn: &Connection) -> Result<usize, String> {
    let mut total = 0usize;
    loop {
        let deleted = prune_next_batch(conn)?;
        total += deleted;
        if deleted < PRUNE_BATCH as usize {
            break;
        }
    }
    prune_refresh_log(conn)?;
    Ok(total)
}

/// Per-remote records are keyed by the resolved document URL, not by "the
/// connection": a reader who points the settings at a different document must
/// not inherit the previous one's version, or the first sync against the new
/// document would be skipped as "nothing changed".
fn remote_key(kind: &str, document_url: &str) -> String {
    format!("sync.{kind}.{document_url}")
}

fn remote_get(conn: &Connection, kind: &str, document_url: &str) -> Result<Option<String>, rusqlite::Error> {
    meta_get(conn, &remote_key(kind, document_url))
}

fn remote_set(
    conn: &Connection,
    kind: &str,
    document_url: &str,
    value: Option<&str>,
) -> Result<(), rusqlite::Error> {
    let key = remote_key(kind, document_url);
    match value {
        Some(v) => meta_set(conn, &key, v),
        None => {
            conn.execute("DELETE FROM app_meta WHERE key = ?1", params![key])?;
            Ok(())
        }
    }
}

/// The version tag the remote document had when it was last read.
pub fn remote_etag(conn: &Connection, document_url: &str) -> Result<Option<String>, rusqlite::Error> {
    remote_get(conn, "etag", document_url)
}

pub fn set_remote_etag(
    conn: &Connection,
    document_url: &str,
    etag: Option<&str>,
) -> Result<(), rusqlite::Error> {
    remote_set(conn, "etag", document_url, etag)
}

/// SHA-256 of `text` as 64 lowercase hex characters: the comparison value
/// kept for the document last written to a remote URL, in place of the
/// document's text (which in the production library measured 424 KB).
///
/// A mismatch can only mean "upload once more": collisions are the direction
/// that costs a redundant write, never a missed one.
pub fn fingerprint(text: &str) -> String {
    let digest = Sha256::digest(text.as_bytes());
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Whether a stored value already is a fingerprint. A legacy value is the
/// document's text — JSON, starting with `{` — which can never parse as one,
/// so the two forms cannot be confused.
fn is_fingerprint(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// The fingerprint of the document last uploaded to this URL, so an unchanged
/// library produces no upload at all.
///
/// A value stored by a build that kept the full text is hashed here instead:
/// the stored text *is* the document that was uploaded, so its fingerprint
/// compares equal to a fresh render of the same state — the upgrade costs no
/// redundant upload and needs no migration pass.
pub fn remote_uploaded_fingerprint(
    conn: &Connection,
    document_url: &str,
) -> Result<Option<String>, rusqlite::Error> {
    Ok(
        remote_get(conn, "uploaded", document_url)?.map(|value| {
            if is_fingerprint(&value) {
                value
            } else {
                fingerprint(&value)
            }
        }),
    )
}

pub fn set_remote_uploaded_fingerprint(
    conn: &Connection,
    document_url: &str,
    fingerprint: Option<&str>,
) -> Result<(), rusqlite::Error> {
    remote_set(conn, "uploaded", document_url, fingerprint)
}

/// The ordering value the library had when the last successful sync rendered
/// the document it uploaded, so "this installation still owes the server
/// changes" is a stored fact rather than a session-only guess.
///
/// It belongs to the document URL like every other remote record: pointing the
/// settings at another document starts with no baseline, which reads as "cannot
/// tell", rather than inheriting a claim about a document it never saw.
pub fn remote_baseline(
    conn: &Connection,
    document_url: &str,
) -> Result<Option<i64>, rusqlite::Error> {
    Ok(remote_get(conn, "baseline", document_url)?.and_then(|text| text.parse().ok()))
}

pub fn set_remote_baseline(
    conn: &Connection,
    document_url: &str,
    value: Option<i64>,
) -> Result<(), rusqlite::Error> {
    let text = value.map(|value| value.to_string());
    remote_set(conn, "baseline", document_url, text.as_deref())
}

/// The last sync status, kept as opaque text so the storage layer does not have
/// to know what a sync is.
pub fn remote_status_json(
    conn: &Connection,
    document_url: &str,
) -> Result<Option<String>, rusqlite::Error> {
    remote_get(conn, "status", document_url)
}

pub fn set_remote_status_json(
    conn: &Connection,
    document_url: &str,
    json: &str,
) -> Result<(), rusqlite::Error> {
    remote_set(conn, "status", document_url, Some(json))
}

/// Drop the per-document records kept for any document URL other than the one
/// now configured, so pointing the settings at a different document does not
/// leave the previous one's etag, baseline, uploaded fingerprint, and status
/// growing in `app_meta` forever (the production library carried 110 KB for a
/// document it no longer used).
///
/// Matching is a plain string comparison in Rust rather than a `LIKE` pattern:
/// document URLs contain dots and percent-encoding, and a pattern built from a
/// user-controlled URL would treat `%` and `_` as wildcards. The rows are few —
/// one per URL ever configured — so loading them first is free.
///
/// Only records this application writes are touched: `sync.<kind>.<url>` with
/// a known kind. Anything else under the `sync.` prefix is left alone.
pub fn prune_retired_remote_records(
    conn: &Connection,
    document_url: &str,
) -> Result<usize, rusqlite::Error> {
    let keys: Vec<String> = {
        let mut stmt = conn.prepare("SELECT key FROM app_meta WHERE key LIKE 'sync.%'")?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
        rows.collect::<Result<_, _>>()?
    };
    let mut pruned = 0usize;
    for key in keys {
        let Some(rest) = key.strip_prefix("sync.") else {
            continue;
        };
        let Some((kind, url)) = rest.split_once('.') else {
            continue;
        };
        if !matches!(kind, "etag" | "baseline" | "uploaded" | "status") {
            continue;
        }
        if url != document_url {
            pruned += conn.execute("DELETE FROM app_meta WHERE key = ?1", params![key])?;
        }
    }
    Ok(pruned)
}

/// The prune for the connection as it is now configured. A no-op while none
/// is: a disabled connection keeps its records, so re-pointing at the same
/// document later resumes its status and pending state instead of claiming
/// never-synced. An unparseable server URL names no document either, and
/// guessing which records are retired would be worse than keeping them.
///
/// The configured document's uploaded record is also brought to fingerprint
/// form here rather than at the next sync's read: the rewrite is
/// observationally silent (the stored text *is* the document that was
/// uploaded, so its fingerprint compares equal to a fresh render of the same
/// state) and self-terminating, and it means one run of the application is
/// enough to shrink the record.
pub fn prune_retired_remote_records_for_config(
    conn: &Connection,
) -> Result<usize, rusqlite::Error> {
    let Some(config) = load_sync_config(conn)? else {
        return Ok(0);
    };
    if !config.is_configured() {
        return Ok(0);
    }
    let Ok(document_url) = crate::webdav::document_url(&config.url, &config.path) else {
        return Ok(0);
    };
    migrate_uploaded_fingerprint(conn, &document_url)?;
    prune_retired_remote_records(conn, &document_url)
}

/// Rewrite a legacy full-text uploaded record as its fingerprint. A value
/// already in fingerprint form is left alone, so this runs at most once per
/// document URL.
fn migrate_uploaded_fingerprint(
    conn: &Connection,
    document_url: &str,
) -> Result<usize, rusqlite::Error> {
    let Some(raw) = remote_get(conn, "uploaded", document_url)? else {
        return Ok(0);
    };
    if is_fingerprint(&raw) {
        return Ok(0);
    }
    let hashed = fingerprint(&raw);
    remote_set(conn, "uploaded", document_url, Some(&hashed))?;
    Ok(1)
}

#[derive(Debug, Clone, Serialize)]
pub struct FeedDto {
    pub id: i64,
    pub url: String,
    pub title: String,
    pub site_url: Option<String>,
    pub last_fetched_at: Option<String>,
    /// NULL means uncategorized.
    pub folder_id: Option<i64>,
    /// The shortest gap allowed between two fetches of this feed.
    pub min_interval_minutes: i64,
    /// Discovered icon URL, or the user-set override. NULL means none known.
    pub icon_url: Option<String>,
    /// True while the subscription is paused: it takes part in no fetch.
    pub is_paused: bool,
    /// The most entries one fetch may take from the front of the feed, or
    /// None for no limit.
    pub max_entries_per_fetch: Option<i64>,
    pub unread_count: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct FolderDto {
    pub id: i64,
    pub name: String,
    pub unread_count: i64,
    pub feeds: Vec<FeedDto>,
}

#[derive(Debug, Clone, Serialize)]
pub struct EntryDto {
    pub id: i64,
    pub feed_id: i64,
    pub title: String,
    pub link: Option<String>,
    pub content_html: String,
    /// Translated title, present only while translation is enabled — the
    /// display rule lives here so switching translation off reveals the
    /// originals without destroying anything. `None` means "show `title`".
    pub title_zh: Option<String>,
    /// Translated excerpt under the same rule; stored and shown as a pair
    /// with `title_zh`.
    pub excerpt_zh: Option<String>,
    /// The entry's own excerpt, untranslated. It travels with the entry so the
    /// reading pane can show the pair — original under translation — where the
    /// list response has carried it all along; without it the pane could only
    /// ever show one side.
    pub excerpt: String,
    /// The same cover the row shows. It travels with the entry so the reading
    /// pane can lead with it when the body carries no media of its own: the
    /// row may be replaced by a refresh while the entry stays open.
    pub image_url: Option<String>,
    /// The entry's author name, when its source declared one. NULL means no
    /// author was recorded; this column is NOT backfilled for older rows.
    pub author: Option<String>,
    /// An absolute avatar URL for the entry's author, when known; NULL
    /// otherwise. Feeds have no standard avatar field, so this is normally
    /// only set by custom sources that read one (for example X).
    pub author_avatar_url: Option<String>,
    pub published_at: Option<String>,
    pub is_read: bool,
    pub is_starred: bool,
}

/// What set of entries to list. Serialized from the frontend as
/// `{kind:"all"}` / `{kind:"feed",id}` / `{kind:"folder",id}` /
/// `{kind:"starred"}` / `{kind:"search",query}` — the starred view and a
/// search are global: they never combine with a feed or folder selection.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum EntryScope {
    All,
    Feed { id: i64 },
    Folder { id: i64 },
    Starred,
    /// Library-wide search over the fields stored as plain text; see
    /// `filter_conditions` for exactly which, and for the term rule.
    Search { query: String },
}

/// Insert a feed or update its title/site_url if the URL already exists. Returns the feed id.
pub fn insert_or_update_feed(
    conn: &Connection,
    url: &str,
    title: &str,
    site_url: Option<&str>,
    icon_url: Option<&str>,
) -> Result<i64, rusqlite::Error> {
    // Only a genuinely new row takes a counter: the conflict path must not
    // inflate the sequence on every refresh.
    let sync_ctr = match feed_id_by_url(conn, url)? {
        Some(_) => 0,
        None => next_counter(conn)?,
    };
    // The discovered icon is written only into an empty slot: a user-set
    // icon (icon_ctr > 0) or an already-discovered one is never displaced.
    conn.execute(
        "INSERT INTO feeds (url, title, site_url, sync_ctr, icon_url, icon_ctr) VALUES (?1, ?2, ?3, ?4, ?5, 0)
         ON CONFLICT(url) DO UPDATE SET title = ?2, site_url = COALESCE(?3, site_url),
          icon_url = CASE WHEN icon_url IS NULL AND icon_ctr = 0 THEN ?5 ELSE icon_url END",
        params![url, title, site_url, sync_ctr, icon_url],
    )?;
    conn.query_row("SELECT id FROM feeds WHERE url = ?1", params![url], |r| {
        r.get(0)
    })
}

/// Insert an entry, or update the existing one for the same (feed, guid).
/// `guid` must be non-empty; callers pass the link when the feed omits a GUID.
/// The arrival time (`created_at`) is set once on insert and never updated:
/// keyset paging treats it as immutable, so re-fetching a feed must not move
/// an entry's position.
pub fn upsert_entry(
    conn: &Connection,
    feed_id: i64,
    guid: &str,
    title: &str,
    link: Option<&str>,
    content_html: &str,
    excerpt: &str,
    image_url: Option<&str>,
    published_at: Option<&str>,
    author: Option<&str>,
    author_avatar_url: Option<&str>,
) -> Result<(), rusqlite::Error> {
    conn.execute(
        "INSERT INTO entries
           (feed_id, guid, title, link, content_html, excerpt, image_url, published_at, author, author_avatar_url, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, datetime('now'))
         ON CONFLICT(feed_id, guid) DO UPDATE SET
           title = excluded.title,
           link = excluded.link,
           content_html = excluded.content_html,
           excerpt = excluded.excerpt,
           image_url = excluded.image_url,
           published_at = COALESCE(excluded.published_at, entries.published_at),
           author = excluded.author,
           author_avatar_url = excluded.author_avatar_url",
        params![
            feed_id,
            guid,
            title,
            link,
            content_html,
            excerpt,
            image_url,
            published_at,
            author,
            author_avatar_url
        ],
    )?;
    Ok(())
}

/// Store an entry's translated title and excerpt together with the source text
/// they were translated from. The pair is written in one statement so a row is
/// never half-translated, and the fingerprint is what lets a later batch see a
/// publisher's edit as an inequality instead of needing an invalidation event.
pub fn store_translation(
    conn: &Connection,
    entry_id: i64,
    title_zh: &str,
    excerpt_zh: &str,
    src_title: &str,
    src_excerpt: &str,
) -> Result<(), rusqlite::Error> {
    conn.execute(
        "UPDATE entries
         SET title_zh = ?1, excerpt_zh = ?2,
             zh_src_title = ?3, zh_src_excerpt = ?4
         WHERE id = ?5",
        params![title_zh, excerpt_zh, src_title, src_excerpt, entry_id],
    )?;
    Ok(())
}

/// Return an entry to the untranslated state: no translation and no
/// fingerprint. Used when a retranslation attempt finds the source is already
/// Chinese — the eligibility predicate then keeps excluding it, because the
/// text itself says so rather than because a flag does.
pub fn clear_translation(conn: &Connection, entry_id: i64) -> Result<(), rusqlite::Error> {
    conn.execute(
        "UPDATE entries
         SET title_zh = NULL, excerpt_zh = NULL,
             zh_src_title = NULL, zh_src_excerpt = NULL
         WHERE id = ?1",
        params![entry_id],
    )?;
    Ok(())
}

/// Key in `app_meta` marking the one-time upgrade of stored resource URLs.
const MEDIA_URLS_UPGRADED: &str = "media_urls_upgraded";

/// Upgrade the resource URLs of entries stored before `sanitize` started doing
/// it: `http` images, `srcset` candidates, media sources and covers become
/// `https`, so an entry stored earlier renders on a release Android build.
///
/// Only rows that still hold an upgradable URL are parsed, and a row is written
/// back only when the result differs, so this is a single bounded pass.
fn upgrade_stored_media_urls(conn: &Connection) -> Result<usize, rusqlite::Error> {
    if meta_get(conn, MEDIA_URLS_UPGRADED)?.is_some() {
        return Ok(0);
    }
    let rows: Vec<(i64, String, Option<String>, Option<String>)> = {
        let mut stmt = conn.prepare(
            "SELECT id, content_html, full_text_html, image_url FROM entries
             WHERE content_html LIKE '%http://%' OR full_text_html LIKE '%http://%'
                OR image_url LIKE 'http://%'",
        )?;
        let mapped = stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, Option<String>>(3)?,
            ))
        })?;
        mapped.collect::<Result<Vec<_>, _>>()?
    };
    let mut changed = 0usize;
    let tx = conn.unchecked_transaction()?;
    for (id, content_html, full_text_html, image_url) in &rows {
        let upgraded_html = crate::sanitize::entry_html(content_html);
        let upgraded_full = full_text_html
            .as_deref()
            .map(crate::sanitize::entry_html);
        let upgraded_image = image_url
            .as_deref()
            .map(|url| crate::sanitize::upgrade_url(url).into_owned());
        if &upgraded_html == content_html
            && upgraded_full.as_deref() == full_text_html.as_deref()
            && upgraded_image.as_deref() == image_url.as_deref()
        {
            continue;
        }
        tx.execute(
            "UPDATE entries SET content_html = ?1, full_text_html = ?2, image_url = ?3 WHERE id = ?4",
            params![upgraded_html, upgraded_full, upgraded_image, id],
        )?;
        changed += 1;
    }
    tx.commit()?;
    meta_set(conn, MEDIA_URLS_UPGRADED, "1")?;
    Ok(changed)
}

/// Derive `excerpt` and `image_url` for entries that predate those columns,
/// from the content already stored, so the list gains row detail without
/// re-fetching every feed.
///
/// `excerpt IS NULL` is the work queue: every insert writes an excerpt (possibly
/// empty), so a NULL unambiguously means "not backfilled yet". Work happens in
/// bounded batches inside one transaction, so an interrupted run resumes where
/// it stopped instead of restarting. Only these two columns are written.
pub fn backfill_row_details(conn: &Connection) -> Result<usize, rusqlite::Error> {
    const BATCH: i64 = 200;
    let mut processed = 0usize;
    let mut cursor = i64::MIN;
    loop {
        let rows: Vec<(i64, String)> = {
            let mut stmt = conn.prepare(
                "SELECT id, content_html FROM entries
                 WHERE excerpt IS NULL AND id > ?1
                 ORDER BY id LIMIT ?2",
            )?;
            let mapped = stmt.query_map(params![cursor, BATCH], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
            })?;
            mapped.collect::<Result<Vec<_>, _>>()?
        };
        if rows.is_empty() {
            break;
        }
        let tx = conn.unchecked_transaction()?;
        for (id, content_html) in &rows {
            let excerpt = crate::rowdetail::excerpt_from_html(content_html);
            // No media metadata survives for old rows, so the body's first image
            // is the only cover source; a later refresh upgrades it.
            let image_url = crate::rowdetail::cover_from_html(content_html, &[]);
            tx.execute(
                "UPDATE entries SET excerpt = ?1, image_url = ?2 WHERE id = ?3",
                params![excerpt, image_url, id],
            )?;
        }
        tx.commit()?;
        let batch_len = rows.len();
        processed += batch_len;
        cursor = rows[batch_len - 1].0;
        if batch_len < BATCH as usize {
            break;
        }
    }
    Ok(processed)
}

/// All feeds with unread entry counts, newest-fetch order not assumed (UI sorts if needed).
/// `title` is the display title: a user-set custom title wins over the feed-provided one.
pub fn list_feeds(conn: &Connection) -> Result<Vec<FeedDto>, rusqlite::Error> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {FEED_COLUMNS}
         FROM feeds f ORDER BY COALESCE(f.custom_title, f.title) COLLATE NOCASE"
    ))?;
    let rows = stmt.query_map([], map_feed_dto)?;
    rows.collect()
}

/// The columns `FeedDto` is read from, in `map_feed_dto`'s order. Shared by the
/// full list and the search so the two cannot drift apart.
const FEED_COLUMNS: &str = "f.id, f.url, COALESCE(f.custom_title, f.title), f.site_url, f.last_fetched_at, f.folder_id,
                (SELECT COUNT(*) FROM entries e WHERE e.feed_id = f.id AND e.is_read = 0),
                f.min_interval_minutes, f.icon_url, f.is_paused, f.max_entries_per_fetch";

fn map_feed_dto(r: &rusqlite::Row<'_>) -> rusqlite::Result<FeedDto> {
    Ok(FeedDto {
        id: r.get(0)?,
        url: r.get(1)?,
        title: r.get(2)?,
        site_url: r.get(3)?,
        last_fetched_at: r.get(4)?,
        folder_id: r.get(5)?,
        min_interval_minutes: r.get(7)?,
        icon_url: r.get(8)?,
        is_paused: r.get::<_, i64>(9)? != 0,
        max_entries_per_fetch: r.get(10)?,
        unread_count: r.get(6)?,
    })
}

/// Subscriptions matching a search query, in the same shape and order as
/// `list_feeds`.
///
/// The searched fields are the display title (custom title when one is set)
/// — plus the feed's own title so a replaced title still finds its feed — the
/// feed URL and the site URL. Terms follow the same rule as `EntryScope::Search`:
/// whitespace-split, ANDed, each a case-insensitive literal substring.
pub fn search_feeds(conn: &Connection, query: &str) -> Result<Vec<FeedDto>, rusqlite::Error> {
    let mut conditions: Vec<String> = Vec::new();
    let mut params: Vec<Param> = Vec::new();
    for term in search_terms(query) {
        let pattern = like_pattern(&term);
        conditions.push(
            "(COALESCE(f.custom_title, f.title) LIKE ? ESCAPE '\\'
              OR f.title LIKE ? ESCAPE '\\'
              OR f.url LIKE ? ESCAPE '\\'
              OR COALESCE(f.site_url, '') LIKE ? ESCAPE '\\')"
                .to_string(),
        );
        for _ in 0..4 {
            params.push(Box::new(pattern.clone()));
        }
    }
    let sql = format!(
        "SELECT {FEED_COLUMNS} FROM feeds f {where_clause} 
         ORDER BY COALESCE(f.custom_title, f.title) COLLATE NOCASE",
        where_clause = where_clause(&conditions),
    );
    let mut stmt = conn.prepare(&sql)?;
    let refs = bind_refs(&params);
    let rows = stmt.query_map(refs.as_slice(), map_feed_dto)?;
    rows.collect()
}

/// Ordering position of an entry: publication time when one is known, arrival
/// time otherwise. The expression must match `idx_entries_sort` verbatim or
/// SQLite cannot use that index for the global ordering.
const SORT_KEY: &str = "COALESCE(published_at, created_at)";

/// Page cursor: the ordering position and id of the last row of the previous
/// page. Keyset rather than an offset, so refreshing feeds cannot shift the
/// page the reader is currently on.
#[derive(Debug, Clone, Deserialize)]
pub struct EntryCursor {
    /// `SORT_KEY` for the boundary row — never NULL, which is the whole point
    /// of coalescing the publication time with the arrival time.
    pub sort: String,
    pub id: i64,
}

/// One row of a paginated entry list. Carries no `content_html`: the list
/// renders a short excerpt and a cover, and bodies are fetched on demand for
/// the entry being read. `sort_key` is echoed back by the frontend as the
/// cursor for the following page.
#[derive(Debug, Clone, Serialize)]
pub struct EntryListItemDto {
    pub id: i64,
    pub feed_id: i64,
    pub title: String,
    /// Translated title, present only while translation is enabled; `None`
    /// means "show `title`". The pair with `excerpt_zh` is written together
    /// by the queue, so a row is never half-translated.
    pub title_zh: Option<String>,
    pub link: Option<String>,
    /// Plain-text snippet; empty when the entry has no text to preview.
    pub excerpt: String,
    /// Translated excerpt under the same rule as `title_zh`.
    pub excerpt_zh: Option<String>,
    /// Absolute cover image URL, when one was derived at ingest.
    pub image_url: Option<String>,
    /// The entry's author name, when its source declared one.
    pub author: Option<String>,
    /// An absolute avatar URL for the entry's author, when known.
    pub author_avatar_url: Option<String>,
    pub published_at: Option<String>,
    pub sort_key: String,
    pub is_read: bool,
    pub is_starred: bool,
}

type Param = Box<dyn rusqlite::ToSql>;

/// The terms of a search query: the whitespace-separated pieces of `query`,
/// each with the `LIKE` metacharacters (`\`, `%`, `_`) escaped so they match
/// literally. Shared by the entry search and the feed search, so the two can
/// never disagree about what a query means.
fn search_terms(query: &str) -> Vec<String> {
    query.split_whitespace().map(escape_like).collect()
}

/// A term with the `LIKE` pattern characters escaped. Pair with `ESCAPE '\'`
/// in the SQL: SQLite's default escape clause is the backslash, spelled out so
/// the pattern cannot depend on a compile option.
fn escape_like(term: &str) -> String {
    let mut out = String::with_capacity(term.len());
    for ch in term.chars() {
        if matches!(ch, '\\' | '%' | '_') {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

/// The substring pattern for an already-escaped term.
fn like_pattern(escaped: &str) -> String {
    format!("%{escaped}%")
}

/// WHERE conditions (without the keyword) and their bound parameters for a
/// view/scope pair. Shared by listing and counting so the two can never
/// disagree about which entries belong to a view.
///
/// A search (`EntryScope::Search`) is above the view filter, like the Starred
/// shelf: it always covers read and unread entries alike, so the unread
/// condition is never added for it. Its terms are ANDed, and each term must
/// occur as a case-insensitive substring in at least one searched field:
/// `title` and the stored plain-text `excerpt`, plus `title_zh`/`excerpt_zh`
/// while translation is displayed (the same rule the listing applies to the
/// text it shows — searching words the reader cannot see would be a match
/// with no visible cause). The HTML body and the link are deliberately not
/// searched. SQLite's `LIKE` folds ASCII case only, which is the intended
/// semantics, and treats CJK text as an ordinary substring.
fn filter_conditions(
    conn: &Connection,
    view: &str,
    scope: &EntryScope,
) -> Result<(Vec<String>, Vec<Param>), String> {
    if view != "all" && view != "unread" {
        return Err(format!("unknown view: {view}"));
    }
    let mut conditions: Vec<String> = Vec::new();
    let mut params: Vec<Param> = Vec::new();
    match scope {
        EntryScope::All => {}
        EntryScope::Feed { id } => {
            conditions.push("feed_id = ?".to_string());
            params.push(Box::new(*id));
        }
        EntryScope::Folder { id } => {
            conditions.push("feed_id IN (SELECT id FROM feeds WHERE folder_id = ?)".to_string());
            params.push(Box::new(*id));
        }
        EntryScope::Starred => conditions.push("is_starred = 1".to_string()),
        EntryScope::Search { query } => {
            let translated = translation_enabled(conn).map_err(|e| e.to_string())?;
            for term in search_terms(query) {
                let pattern = like_pattern(&term);
                let mut fields: Vec<&str> = vec!["title", "COALESCE(excerpt, '')"];
                if translated {
                    fields.push("COALESCE(title_zh, '')");
                    fields.push("COALESCE(excerpt_zh, '')");
                }
                let group = fields
                    .iter()
                    .map(|field| format!("{field} LIKE ? ESCAPE '\\'"))
                    .collect::<Vec<_>>()
                    .join(" OR ");
                conditions.push(format!("({group})"));
                for _ in 0..fields.len() {
                    params.push(Box::new(pattern.clone()));
                }
            }
        }
    }
    if view == "unread" && !matches!(scope, EntryScope::Search { .. }) {
        conditions.push("is_read = 0".to_string());
    }
    Ok((conditions, params))
}

fn where_clause(conditions: &[String]) -> String {
    if conditions.is_empty() {
        String::new()
    } else {
        format!("WHERE {}", conditions.join(" AND "))
    }
}

fn bind_refs(params: &[Param]) -> Vec<&dyn rusqlite::ToSql> {
    params.iter().map(|p| p.as_ref()).collect()
}

/// Whether translated text is what the reader should see right now. The
/// single place the display rule is decided: off hides stored translations
/// from every query without destroying them, so turning translation back on
/// restores them.
pub fn translation_enabled(conn: &Connection) -> Result<bool, rusqlite::Error> {
    let Some(raw) = meta_get(conn, TRANSLATION_SETTINGS_KEY)? else {
        return Ok(false);
    };
    Ok(serde_json::from_str::<TranslationSettings>(&raw)
        .map(|s| s.enabled)
        .unwrap_or(false))
}

/// An entry the translation queue still has work for: never translated, or
/// holding a translation of title/excerpt text that has since changed — and
/// still worth showing, because it is unread, starred, or listed under today.
///
/// Also the shape of a row that holds a translation outright (see
/// [`translated_entries`]): the queue decides what to do with the text, so
/// the stored translation itself is never read back here.
#[derive(Debug, Clone)]
pub struct TranslationCandidate {
    pub id: i64,
    pub title: String,
    pub excerpt: String,
}

/// The calendar day a row is listed under, in the reader's own time: the
/// list's ordering key (`SORT_KEY`) with the same plausibility floor
/// `ENTRY_AGE_EXPR` applies, converted to local time — the dates the reader
/// sees. Compared against `date('now', 'localtime')` to decide whether an
/// entry belongs to today.
const LIST_DAY_EXPR: &str =
    "date(COALESCE(CASE WHEN published_at >= '2000-01-01' THEN published_at END, \
     created_at), 'localtime')";

/// The rows a translation batch may consider among the entries the list has
/// loaded (`ids`), in the list's own order — newest by publication time,
/// arrival time otherwise, tie-broken by id — which is the order
/// `list_entries` returns.
///
/// `ids` is the loaded window (plus the open entry), not the whole library:
/// the queue translates what the reader can see. Scope and view (feed, folder,
/// starred, unread) are the frontend's business and never re-derived here —
/// whatever rows the list holds are the rows that may be sent.
///
/// It used to order by `created_at` alone ("most recently stored"), and that
/// showed: a freshly fetched feed had its five translated rows sitting in the
/// middle of the list, because arrival order and publication order are not
/// the same order. The reader's "newest" is the list's "newest", so the queue
/// works in it too.
///
/// Read rows are skipped unless starred or listed under today: a long-scrolled
/// list mixes today's rows with a feed's archive, and a read row from last
/// week is a request spent on something the reader is done with, while a read
/// row from today is what a refreshed list is mostly made of.
///
/// Deliberately unbounded by LIMIT: language eligibility is decided in Rust
/// (SQLite cannot count Han characters), and a SQL limit could be consumed
/// entirely by Chinese rows — which are permanent candidates because they are
/// never translated — starving every real candidate behind them. The id set,
/// the read/star/day rule and the fingerprint condition are the selective
/// ones, and they are in SQL.
pub fn translation_candidates(
    conn: &Connection,
    ids: &[i64],
) -> Result<Vec<TranslationCandidate>, rusqlite::Error> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let placeholders = vec!["?"; ids.len()].join(", ");
    let mut stmt = conn.prepare(&format!(
        "SELECT id, title, COALESCE(excerpt, '')
         FROM entries
         WHERE id IN ({placeholders})
           AND (title_zh IS NULL
                OR zh_src_title IS NOT title
                OR zh_src_excerpt IS NOT excerpt)
           AND (is_read = 0
                OR is_starred = 1
                OR {day} = date('now', 'localtime'))
         ORDER BY {key} DESC, id DESC",
        key = SORT_KEY,
        day = LIST_DAY_EXPR,
    ))?;
    let rows = stmt.query_map(rusqlite::params_from_iter(ids.iter()), |r| {
        Ok(TranslationCandidate {
            id: r.get(0)?,
            title: r.get(1)?,
            excerpt: r.get(2)?,
        })
    })?;
    rows.collect()
}

/// The rows among `ids` that hold a stored translation, in the list's own
/// order — the counterpart to [`translation_candidates`] for rows the candidate
/// predicate counts as finished with.
///
/// A translation stored over text that never needed one — the provider copying
/// an already-Chinese entry through unchanged — is invisible to the candidate
/// query, because its fingerprint matches the source (`zh_src_title IS NOT
/// title` is false). Whether that pairing should be retired is a language
/// question the queue decides; this is the read that lets it ask.
///
pub fn translated_entries(
    conn: &Connection,
    ids: &[i64],
) -> Result<Vec<TranslationCandidate>, rusqlite::Error> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let placeholders = vec!["?"; ids.len()].join(", ");
    let mut stmt = conn.prepare(&format!(
        "SELECT id, title, COALESCE(excerpt, '')
         FROM entries
         WHERE id IN ({placeholders})
           AND title_zh IS NOT NULL
         ORDER BY {key} DESC, id DESC",
        key = SORT_KEY,
    ))?;
    let rows = stmt.query_map(rusqlite::params_from_iter(ids.iter()), |r| {
        Ok(TranslationCandidate {
            id: r.get(0)?,
            title: r.get(1)?,
            excerpt: r.get(2)?,
        })
    })?;
    rows.collect()
}

/// One page of entries for a scope combined with a view (`"all"` or
/// `"unread"`), newest first: at most `limit` rows strictly older than
/// `after`, where `after: None` starts at the newest page.
///
/// The query actually asks for `limit + 1` rows — receiving more than `limit`
/// is how callers learn that another page exists, without a second query.
/// Callers MUST slice to `limit`.
pub fn list_entries(
    conn: &Connection,
    view: &str,
    scope: EntryScope,
    after: Option<&EntryCursor>,
    limit: i64,
) -> Result<Vec<EntryListItemDto>, String> {
    list_rows(conn, view, scope, after.map(|cursor| (cursor, false)), limit)
}

/// The rows of a view and scope from `from` onward, with the row `from` names
/// included when it still matches the view.
///
/// This is what re-reading an already-loaded window asks for: a reload has to
/// refresh the rows the reader is looking at without moving the window's
/// starting point to the newest entry, which is what a plain `after` cursor
/// cannot do (it starts *below* the row it is given) and what a query from the
/// newest row does do (it inserts rows the reader has not seen above them).
/// A boundary row the view no longer matches — read, in the unread view — is
/// dropped by the same filter as any other, so the window starts at the next
/// row that belongs.
pub fn list_window_from(
    conn: &Connection,
    view: &str,
    scope: EntryScope,
    from: &EntryCursor,
    limit: i64,
) -> Result<Vec<EntryListItemDto>, String> {
    list_rows(conn, view, scope, Some((from, true)), limit)
}

/// Shared body of the two entry queries above. `start` carries the boundary
/// row and whether it is included; `None` means the newest row.
fn list_rows(
    conn: &Connection,
    view: &str,
    scope: EntryScope,
    start: Option<(&EntryCursor, bool)>,
    limit: i64,
) -> Result<Vec<EntryListItemDto>, String> {
    let (mut conditions, mut params) = filter_conditions(conn, view, &scope)?;
    if let Some((cursor, inclusive)) = start {
        // Keyset, in the order the query sorts by: `sort_key DESC, id DESC`,
        // so "at or after the cursor" is a smaller key or the same key with a
        // smaller id.
        let op = if inclusive { "<=" } else { "<" };
        conditions.push(format!(
            "({key} < ? OR ({key} = ? AND id {op} ?))",
            key = SORT_KEY
        ));
        params.push(Box::new(cursor.sort.clone()));
        params.push(Box::new(cursor.sort.clone()));
        params.push(Box::new(cursor.id));
    }
    params.push(Box::new(limit.max(0) + 1));
    let sql = format!(
        "SELECT id, feed_id, title, link, published_at, {key} AS sort_key, is_read, is_starred,
                COALESCE(excerpt, ''), image_url, title_zh, excerpt_zh,
                author, author_avatar_url
         FROM entries {where}
         ORDER BY {key} DESC, id DESC
         LIMIT ?",
        key = SORT_KEY,
        where = where_clause(&conditions),
    );
    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let refs = bind_refs(&params);
    let mut rows: Vec<EntryListItemDto> = stmt
        .query_map(refs.as_slice(), map_list_item)
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    if !translation_enabled(conn).map_err(|e| e.to_string())? {
        for row in &mut rows {
            row.title_zh = None;
            row.excerpt_zh = None;
        }
    }
    Ok(rows)
}

fn map_list_item(r: &rusqlite::Row<'_>) -> rusqlite::Result<EntryListItemDto> {
    let is_read: i64 = r.get(6)?;
    let is_starred: i64 = r.get(7)?;
    Ok(EntryListItemDto {
        id: r.get(0)?,
        feed_id: r.get(1)?,
        title: r.get(2)?,
        title_zh: r.get(10)?,
        link: r.get(3)?,
        published_at: r.get(4)?,
        sort_key: r.get(5)?,
        is_read: is_read != 0,
        is_starred: is_starred != 0,
        excerpt: r.get(8)?,
        excerpt_zh: r.get(11)?,
        image_url: r.get(9)?,
        author: r.get(12)?,
        author_avatar_url: r.get(13)?,
    })
}

/// How many entries match a view and scope. Separate from `list_entries`
/// because the sidebar's global badge must not be reused for a filtered view.
pub fn count_entries(conn: &Connection, view: &str, scope: EntryScope) -> Result<i64, String> {
    let (conditions, params) = filter_conditions(conn, view, &scope)?;
    let sql = format!("SELECT COUNT(*) FROM entries {}", where_clause(&conditions));
    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let refs = bind_refs(&params);
    stmt.query_row(refs.as_slice(), |r| r.get(0))
        .map_err(|e| e.to_string())
}

/// One entry with its content, for the reading pane. `None` when the entry
/// no longer exists (its feed was removed).
pub fn get_entry(
    conn: &Connection,
    entry_id: i64,
) -> Result<Option<EntryDto>, rusqlite::Error> {
    let show_zh = translation_enabled(conn)?;
    conn.query_row(
        "SELECT id, feed_id, title, link, COALESCE(full_text_html, content_html),
                image_url, published_at, is_read, is_starred, title_zh, excerpt_zh,
                COALESCE(excerpt, ''), author, author_avatar_url
         FROM entries WHERE id = ?1",
        params![entry_id],
        map_entry,
    )
    .optional()
    .map(|entry| {
        entry.map(|mut entry| {
            if !show_zh {
                entry.title_zh = None;
                entry.excerpt_zh = None;
            }
            entry
        })
    })
}

/// The entry's article link for a full-text fetch: outer `None` when the entry
/// does not exist, `Some(None)` when it exists with no link.
pub fn entry_link(
    conn: &Connection,
    entry_id: i64,
) -> Result<Option<Option<String>>, rusqlite::Error> {
    conn.query_row(
        "SELECT link FROM entries WHERE id = ?1",
        params![entry_id],
        |r| r.get::<_, Option<String>>(0),
    )
    .optional()
}

/// Store the full text fetched from the entry's article page as its displayed
/// body. The feed-provided `content_html` is left untouched and keeps being
/// updated by refreshes.
pub fn set_entry_full_text(
    conn: &Connection,
    entry_id: i64,
    html: &str,
) -> Result<(), String> {
    let n = conn
        .execute(
            "UPDATE entries SET full_text_html = ?1 WHERE id = ?2",
            params![html, entry_id],
        )
        .map_err(|e| e.to_string())?;
    if n == 0 {
        return Err(format!("entry {entry_id} not found"));
    }
    Ok(())
}

fn map_entry(r: &rusqlite::Row<'_>) -> rusqlite::Result<EntryDto> {
    let is_read: i64 = r.get(7)?;
    let is_starred: i64 = r.get(8)?;
    Ok(EntryDto {
        id: r.get(0)?,
        feed_id: r.get(1)?,
        title: r.get(2)?,
        title_zh: r.get(9)?,
        link: r.get(3)?,
        content_html: r.get(4)?,
        excerpt_zh: r.get(10)?,
        excerpt: r.get(11)?,
        image_url: r.get(5)?,
        published_at: r.get(6)?,
        author: r.get(12)?,
        author_avatar_url: r.get(13)?,
        is_read: is_read != 0,
        is_starred: is_starred != 0,
    })
}

/// Test helper: every row matching a view and scope, ignoring paging. Keeps
/// existing assertions readable while the real API is page-bounded.
#[cfg(test)]
pub fn list_all_entries(
    conn: &Connection,
    view: &str,
    scope: EntryScope,
) -> Result<Vec<EntryListItemDto>, String> {
    let total = count_entries(conn, view, scope.clone())?;
    let rows = list_entries(conn, view, scope, None, total)?;
    Ok(rows.into_iter().take(total as usize).collect())
}

pub fn set_read(
    conn: &Connection,
    entry_id: i64,
    is_read: bool,
) -> Result<(), String> {
    // The entry column and the ledger row move together: the column is what the
    // list reads, the ledger is what another installation receives.
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    let n = tx
        .execute(
            "UPDATE entries SET is_read = ?1 WHERE id = ?2",
            params![is_read as i64, entry_id],
        )
        .map_err(|e| e.to_string())?;
    if n == 0 {
        return Err(format!("entry {entry_id} not found"));
    }
    record_read_mark(&tx, entry_id, is_read)?;
    tx.commit().map_err(|e| e.to_string())
}

/// Ids per statement when marking a batch read. Deep scrolling can leave
/// thousands of rows loaded, so the id list is chunked rather than trusting
/// SQLite's bound-parameter limit to stay out of reach.
const READ_BATCH_CHUNK: usize = 500;

/// Mark the given entries read. Ids that are already read, or that no longer
/// exist, are not counted: the return value is the number of rows that actually
/// changed. The whole batch is one transaction, so a failure cannot leave it
/// half applied.
pub fn mark_read_many(conn: &Connection, ids: &[i64]) -> Result<i64, String> {
    if ids.is_empty() {
        return Ok(0);
    }
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    let mut changed = 0i64;
    for chunk in ids.chunks(READ_BATCH_CHUNK) {
        let placeholders = vec!["?"; chunk.len()].join(",");
        let sql = format!(
            "UPDATE entries SET is_read = 1 WHERE is_read = 0 AND id IN ({placeholders})"
        );
        let params: Vec<&dyn rusqlite::ToSql> =
            chunk.iter().map(|id| id as &dyn rusqlite::ToSql).collect();
        changed += tx.execute(&sql, params.as_slice()).map_err(|e| e.to_string())? as i64;
    }
    record_read_marks_for_ids(&tx, ids)?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(changed)
}

/// Mark every unread entry matching a scope read, whether or not it was ever
/// listed. Shares `filter_conditions` with listing and counting, so the rows
/// touched are exactly the ones the unread view would have shown.
pub fn mark_scope_read(conn: &Connection, scope: EntryScope) -> Result<i64, String> {
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    let (conditions, params) = filter_conditions(conn, "unread", &scope)?;
    let sql = format!(
        "UPDATE entries SET is_read = 1 {}",
        where_clause(&conditions)
    );
    let refs = bind_refs(&params);
    let changed = tx
        .execute(&sql, refs.as_slice())
        .map_err(|e| e.to_string())?;
    // The whole scope is shared, not just the rows that just flipped: entries
    // read earlier are already in the ledger and the guarded insert leaves them
    // alone, while the ones that just changed are now due.
    let (rec_conditions, rec_params) = filter_conditions(conn, "all", &scope)?;
    let horizon = advance_read_horizon(&tx, None).map_err(|e| e.to_string())?;
    let ctr = next_counter(&tx).map_err(|e| e.to_string())?;
    record_read_marks_for_where(
        &tx,
        &rec_conditions.join(" AND "),
        &rec_params,
        ctr,
        &horizon,
    )?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(changed as i64)
}

/// Star or unstar an entry. Independent of read state.
pub fn set_starred(
    conn: &Connection,
    entry_id: i64,
    is_starred: bool,
) -> Result<(), String> {
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    let n = tx
        .execute(
            "UPDATE entries SET is_starred = ?1 WHERE id = ?2",
            params![is_starred as i64, entry_id],
        )
        .map_err(|e| e.to_string())?;
    if n == 0 {
        return Err(format!("entry {entry_id} not found"));
    }
    record_star_mark(&tx, entry_id, is_starred)?;
    tx.commit().map_err(|e| e.to_string())
}

/// Aggregate counts for the global sidebar rows.
#[derive(Debug, Clone, Serialize)]
pub struct EntryCountsDto {
    /// Total stored entries, read and unread alike.
    pub all_entries: i64,
    /// Total starred entries, read and unread alike.
    pub starred_entries: i64,
    /// Unread entries across the whole library: the "All entries" badge under
    /// the unread filter, and the reach of the global batch action's label.
    /// Returned by the same statement as the other two so the figure can never
    /// disagree with the badges it sits beside.
    pub unread_entries: i64,
}

/// Total, starred, and unread entry counts in one statement, for the global
/// sidebar badges and the library-wide batch action.
pub fn entry_counts(conn: &Connection) -> Result<EntryCountsDto, rusqlite::Error> {
    conn.query_row(
        "SELECT COUNT(*), COALESCE(SUM(is_starred), 0), COALESCE(SUM(is_read = 0), 0)
         FROM entries",
        [],
        |r| {
            Ok(EntryCountsDto {
                all_entries: r.get(0)?,
                starred_entries: r.get(1)?,
                unread_entries: r.get(2)?,
            })
        },
    )
}

/// Delete a feed; entries cascade (verified by schema test). The removal is
/// recorded as a tombstone first, so it propagates instead of being undone by an
/// installation that has not seen it yet. Keeping the delete itself hard leaves
/// every existing query untouched.
pub fn delete_feed(conn: &Connection, feed_id: i64) -> Result<(), String> {
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    let url: Option<String> = tx
        .query_row("SELECT url FROM feeds WHERE id = ?1", params![feed_id], |r| {
            r.get(0)
        })
        .optional()
        .map_err(|e| e.to_string())?;
    tx.execute("DELETE FROM feeds WHERE id = ?1", params![feed_id])
        .map_err(|e| e.to_string())?;
    if let Some(url) = url {
        record_tombstone(&tx, TOMBSTONE_FEED, &url).map_err(|e| e.to_string())?;
    }
    tx.commit().map_err(|e| e.to_string())
}

/// Record the outcome of a refresh attempt for one feed: the feed's last
/// fetch time and one `refresh_log` row, in one transaction so the interval
/// gate and the log can never disagree about whether an attempt happened.
///
/// `attempted_at` is RFC3339 in UTC. On success `new_entries` is what the
/// attempt added and `status`/`error` are `None`; on failure `new_entries` is
/// 0 and the other two carry the reason (the status only when the server
/// answered).
pub fn record_refresh_attempt(
    conn: &Connection,
    feed_id: i64,
    attempted_at: &str,
    new_entries: u32,
    status: Option<u16>,
    error: Option<&str>,
) -> Result<(), rusqlite::Error> {
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "UPDATE feeds SET last_fetched_at = ?1 WHERE id = ?2",
        params![attempted_at, feed_id],
    )?;
    tx.execute(
        "INSERT INTO refresh_log (feed_id, attempted_at, ok, new_entries, http_status, error)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            feed_id,
            attempted_at,
            error.is_none() as i64,
            new_entries,
            status,
            error,
        ],
    )?;
    tx.commit()
}

/// How long the refresh log keeps attempts.
pub const REFRESH_LOG_KEEP_DAYS: i64 = 30;

/// How many of a feed's own attempts the refresh log keeps at most.
pub const REFRESH_LOG_PER_FEED_CAP: i64 = 50;

/// One recorded refresh attempt, with the feed's current display title.
#[derive(Debug, Clone, Serialize)]
pub struct RefreshLogDto {
    pub id: i64,
    pub feed_id: i64,
    pub feed_title: String,
    pub attempted_at: String,
    pub ok: bool,
    pub new_entries: u32,
    pub http_status: Option<u16>,
    pub error: Option<String>,
}

/// The largest page the log read hands back, whatever the caller asks for.
pub const REFRESH_LOG_MAX_PAGE: u32 = 200;

/// Recorded attempts, newest first, keyset-paged so a row arriving while the
/// reader pages cannot shift a page.
///
/// `before_id` is the id of the last row the caller already holds: the page
/// continues strictly after it in `(attempted_at DESC, id DESC)` order. A
/// cursor row that no longer exists (pruned, or its feed removed) ends the
/// list rather than restarting it.
pub fn list_refresh_log(
    conn: &Connection,
    feed_id: Option<i64>,
    failures_only: bool,
    before_id: Option<i64>,
    limit: u32,
) -> Result<Vec<RefreshLogDto>, rusqlite::Error> {
    let limit = limit.clamp(1, REFRESH_LOG_MAX_PAGE);
    let cursor: Option<(String, i64)> = match before_id {
        Some(id) => conn
            .query_row(
                "SELECT attempted_at, id FROM refresh_log WHERE id = ?1",
                params![id],
                |r| Ok((r.get(0)?, r.get::<_, i64>(1)?)),
            )
            .optional()?,
        None => None,
    };
    if before_id.is_some() && cursor.is_none() {
        return Ok(Vec::new());
    }
    let (cursor_at, cursor_id) = match &cursor {
        Some((at, id)) => (Some(at.as_str()), Some(*id)),
        None => (None, None),
    };
    let mut stmt = conn.prepare(
        "SELECT r.id, r.feed_id, COALESCE(f.custom_title, f.title), r.attempted_at,
                r.ok, r.new_entries, r.http_status, r.error
         FROM refresh_log r JOIN feeds f ON f.id = r.feed_id
         WHERE (?1 IS NULL OR r.feed_id = ?1)
           AND (?2 = 0 OR r.ok = 0)
           AND (?3 IS NULL OR r.attempted_at < ?3
                OR (r.attempted_at = ?3 AND r.id < ?4))
         ORDER BY r.attempted_at DESC, r.id DESC
         LIMIT ?5",
    )?;
    let rows = stmt.query_map(
        params![
            feed_id,
            failures_only as i64,
            cursor_at,
            cursor_id,
            limit
        ],
        |r| {
            Ok(RefreshLogDto {
                id: r.get(0)?,
                feed_id: r.get(1)?,
                feed_title: r.get(2)?,
                attempted_at: r.get(3)?,
                ok: r.get::<_, i64>(4)? != 0,
                new_entries: r.get(5)?,
                http_status: r.get(6)?,
                error: r.get(7)?,
            })
        },
    )?;
    rows.collect()
}

/// Drop log rows past the retention window and past each feed's own cap.
///
/// Two cuts, whichever keeps fewer: everything older than 30 days, and every
/// feed's attempts beyond its 50 newest. One feed's overflow never costs
/// another feed a row. Returns how many rows were removed.
pub fn prune_refresh_log(conn: &Connection) -> Result<usize, String> {
    let cutoff = (Utc::now() - chrono::Duration::days(REFRESH_LOG_KEEP_DAYS)).to_rfc3339();
    let mut deleted = conn
        .execute(
            "DELETE FROM refresh_log WHERE attempted_at < ?1",
            params![cutoff],
        )
        .map_err(|e| e.to_string())?;
    deleted += conn
        .execute(
            "DELETE FROM refresh_log WHERE id IN (
                 SELECT id FROM (
                     SELECT id,
                            ROW_NUMBER() OVER (
                                PARTITION BY feed_id
                                ORDER BY attempted_at DESC, id DESC
                            ) AS rank
                     FROM refresh_log
                 ) WHERE rank > ?1
             )",
            params![REFRESH_LOG_PER_FEED_CAP],
        )
        .map_err(|e| e.to_string())?;
    Ok(deleted)
}

pub fn get_feed(conn: &Connection, feed_id: i64) -> Result<Option<FeedDto>, rusqlite::Error> {
    conn.query_row(
        &format!("SELECT {FEED_COLUMNS} FROM feeds f WHERE f.id = ?1"),
        params![feed_id],
        map_feed_dto,
    )
    .optional()
}

pub fn feed_url_by_id(conn: &Connection, feed_id: i64) -> Result<Option<String>, rusqlite::Error> {
    conn.query_row("SELECT url FROM feeds WHERE id = ?1", params![feed_id], |r| r.get(0))
        .optional()
}

pub fn feed_id_by_url(conn: &Connection, url: &str) -> Result<Option<i64>, rusqlite::Error> {
    conn.query_row("SELECT id FROM feeds WHERE url = ?1", params![url], |r| r.get(0))
        .optional()
}

/// How many entries a feed holds. Used to derive what one store added.
pub fn count_feed_entries(conn: &Connection, feed_id: i64) -> Result<i64, rusqlite::Error> {
    conn.query_row(
        "SELECT COUNT(*) FROM entries WHERE feed_id = ?1",
        params![feed_id],
        |r| r.get(0),
    )
}

/// Every feed holding at least one starred entry, which is what the Starred
/// view's refresh covers.
pub fn starred_feed_ids(conn: &Connection) -> Result<Vec<i64>, rusqlite::Error> {
    let mut stmt = conn.prepare("SELECT DISTINCT feed_id FROM entries WHERE is_starred = 1")?;
    let rows = stmt.query_map([], |r| r.get(0))?;
    rows.collect()
}

/// Set (Some) or clear (None) a feed's custom display title. Empty or
/// whitespace-only text clears it. The feed-provided `title` is never touched;
/// subsequent fetches keep updating it while the display prefers the custom one.
pub fn set_feed_title(conn: &Connection, feed_id: i64, title: Option<&str>) -> Result<(), String> {
    let custom = title.map(str::trim).filter(|t| !t.is_empty());
    let ctr = next_counter(conn).map_err(|e| e.to_string())?;
    let n = conn
        .execute(
            "UPDATE feeds SET custom_title = ?1, custom_title_ctr = ?3 WHERE id = ?2",
            params![custom, feed_id, ctr],
        )
        .map_err(|e| e.to_string())?;
    if n == 0 {
        return Err(format!("feed {feed_id} not found"));
    }
    Ok(())
}

/// Set or clear a feed's icon URL. Raises the shared counter so the user's
/// choice travels in the sync document and outranks automatic discovery.
pub fn set_feed_icon(conn: &Connection, feed_id: i64, icon_url: Option<&str>) -> Result<(), String> {
    let ctr = next_counter(conn).map_err(|e| e.to_string())?;
    let n = conn
        .execute(
            "UPDATE feeds SET icon_url = ?1, icon_ctr = ?3 WHERE id = ?2",
            params![icon_url, feed_id, ctr],
        )
        .map_err(|e| e.to_string())?;
    if n == 0 {
        return Err(format!("feed {feed_id} not found"));
    }
    Ok(())
}

/// Set how often a feed may be fetched. The value is minutes; the shared
/// counter is raised because the choice travels in the sync document.
pub fn set_feed_interval(conn: &Connection, feed_id: i64, minutes: i64) -> Result<(), String> {
    if minutes < MIN_MIN_INTERVAL_MINUTES {
        return Err(format!(
            "an interval of {minutes} minutes is shorter than the one-minute minimum"
        ));
    }
    let ctr = next_counter(conn).map_err(|e| e.to_string())?;
    let n = conn
        .execute(
            "UPDATE feeds SET min_interval_minutes = ?1, min_interval_ctr = ?3 WHERE id = ?2",
            params![minutes, feed_id, ctr],
        )
        .map_err(|e| e.to_string())?;
    if n == 0 {
        return Err(format!("feed {feed_id} not found"));
    }
    Ok(())
}

/// Pause or resume a feed. A paused feed is left out of every refresh scope.
/// The choice is shared state, so the edit takes a counter.
pub fn set_feed_paused(conn: &Connection, feed_id: i64, paused: bool) -> Result<(), String> {
    let ctr = next_counter(conn).map_err(|e| e.to_string())?;
    let n = conn
        .execute(
            "UPDATE feeds SET is_paused = ?1, is_paused_ctr = ?3 WHERE id = ?2",
            params![paused as i64, feed_id, ctr],
        )
        .map_err(|e| e.to_string())?;
    if n == 0 {
        return Err(format!("feed {feed_id} not found"));
    }
    Ok(())
}

/// Set how many entries one fetch of a feed may take, or clear the cap with
/// None. A cap of zero or less is refused rather than silently stored. The
/// choice is shared state, so the edit takes a counter.
pub fn set_feed_max_entries(
    conn: &Connection,
    feed_id: i64,
    max_entries: Option<i64>,
) -> Result<(), String> {
    if let Some(n) = max_entries {
        if n < 1 {
            return Err(format!(
                "a cap of {n} entries is not allowed; use at least one entry, or clear the cap"
            ));
        }
    }
    let ctr = next_counter(conn).map_err(|e| e.to_string())?;
    let n = conn
        .execute(
            "UPDATE feeds SET max_entries_per_fetch = ?1, max_entries_per_fetch_ctr = ?3 WHERE id = ?2",
            params![max_entries, feed_id, ctr],
        )
        .map_err(|e| e.to_string())?;
    if n == 0 {
        return Err(format!("feed {feed_id} not found"));
    }
    Ok(())
}

/// The entry cap a feed currently carries, normalized: a non-positive value
/// (only possible from a hand-edited or older document) means no limit.
pub fn feed_max_entries(conn: &Connection, feed_id: i64) -> Result<Option<i64>, rusqlite::Error> {
    let raw: Option<Option<i64>> = conn
        .query_row(
            "SELECT max_entries_per_fetch FROM feeds WHERE id = ?1",
            params![feed_id],
            |r| r.get(0),
        )
        .optional()?;
    Ok(raw.flatten().filter(|n| *n >= 1))
}

/// Create a folder. The name MUST be non-empty.
pub fn create_folder(conn: &Connection, name: &str) -> Result<FolderDto, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("folder name is empty".into());
    }
    let ctr = next_counter(conn).map_err(|e| e.to_string())?;
    conn.execute(
        "INSERT INTO folders (name, uuid, sync_ctr)
         VALUES (?1, 'f-' || lower(hex(randomblob(8))), ?2)",
        params![name, ctr],
    )
    .map_err(|e| e.to_string())?;
    let id = conn
        .query_row("SELECT last_insert_rowid()", [], |r| r.get(0))
        .map_err(|e| e.to_string())?;
    Ok(FolderDto { id, name: name.into(), unread_count: 0, feeds: vec![] })
}

/// Rename a folder. The new name MUST be non-empty.
pub fn rename_folder(conn: &Connection, folder_id: i64, name: &str) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("folder name is empty".into());
    }
    let ctr = next_counter(conn).map_err(|e| e.to_string())?;
    let n = conn
        .execute(
            "UPDATE folders SET name = ?1, name_ctr = ?3 WHERE id = ?2",
            params![name, folder_id, ctr],
        )
        .map_err(|e| e.to_string())?;
    if n == 0 {
        return Err(format!("folder {folder_id} not found"));
    }
    Ok(())
}

/// Delete a folder. Its feeds move to uncategorized (folder_id = NULL);
/// feeds and entries are never removed by this operation.
pub fn delete_folder(conn: &Connection, folder_id: i64) -> Result<(), String> {
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    let uuid: Option<String> = tx
        .query_row("SELECT uuid FROM folders WHERE id = ?1", params![folder_id], |r| {
            r.get(0)
        })
        .optional()
        .map_err(|e| e.to_string())?;
    tx.execute(
        "UPDATE feeds SET folder_id = NULL WHERE folder_id = ?1",
        params![folder_id],
    )
    .map_err(|e| e.to_string())?;
    let n = tx
        .execute("DELETE FROM folders WHERE id = ?1", params![folder_id])
        .map_err(|e| e.to_string())?;
    if n == 0 {
        return Err(format!("folder {folder_id} not found"));
    }
    if let Some(uuid) = uuid {
        record_tombstone(&tx, TOMBSTONE_FOLDER, &uuid).map_err(|e| e.to_string())?;
    }
    tx.commit().map_err(|e| e.to_string())
}

/// Move a feed to a folder, or to uncategorized when `folder_id` is None.
pub fn move_feed_to_folder(
    conn: &Connection,
    feed_id: i64,
    folder_id: Option<i64>,
) -> Result<(), String> {
    if let Some(fid) = folder_id {
        let exists: bool = conn
            .query_row(
                "SELECT COUNT(*) FROM folders WHERE id = ?1",
                params![fid],
                |r| r.get::<_, i64>(0),
            )
            .map_err(|e| e.to_string())?
            > 0;
        if !exists {
            return Err(format!("folder {fid} not found"));
        }
    }
    let ctr = next_counter(conn).map_err(|e| e.to_string())?;
    let n = conn
        .execute(
            "UPDATE feeds SET folder_id = ?1, folder_ctr = ?3 WHERE id = ?2",
            params![folder_id, feed_id, ctr],
        )
        .map_err(|e| e.to_string())?;
    if n == 0 {
        return Err(format!("feed {feed_id} not found"));
    }
    Ok(())
}

/// Folders ordered by name using default string comparison (case-sensitive,
/// with `id` as a deterministic tie-break), each with its feeds (title order)
/// nested and an unread count aggregated over those feeds in SQL. Uncategorized
/// feeds are not included here; they are the feeds with `folder_id == None`.
pub fn list_folders(conn: &Connection) -> Result<Vec<FolderDto>, String> {
    let mut folders: Vec<FolderDto> = {
        let mut stmt = conn
            .prepare(
                "SELECT f.id, f.name,
                        (SELECT COUNT(*) FROM entries e
                          JOIN feeds fd ON e.feed_id = fd.id
                          WHERE fd.folder_id = f.id AND e.is_read = 0)
                 FROM folders f ORDER BY f.name, f.id",
            )
            .map_err(|e| e.to_string())?;
        stmt
            .query_map([], |r| {
                Ok(FolderDto {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    unread_count: r.get(2)?,
                    feeds: vec![],
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<_, _>>()
            .map_err(|e| e.to_string())?
    };

    let feeds = list_feeds(conn).map_err(|e| e.to_string())?;
    for feed in feeds {
        if let Some(folder_id) = feed.folder_id {
            if let Some(folder) = folders.iter_mut().find(|f| f.id == folder_id) {
                folder.feeds.push(feed);
            }
        }
    }
    Ok(folders)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Insert without going through the row-detail arguments the legacy tests
    /// do not care about. `excerpt` is written as empty rather than NULL, so a
    /// test-inserted row is never mistaken for one awaiting backfill.
    #[allow(clippy::too_many_arguments)]
    fn insert_entry(
        conn: &Connection,
        feed_id: i64,
        guid: &str,
        title: &str,
        link: Option<&str>,
        content_html: &str,
        published_at: Option<&str>,
    ) -> Result<(), rusqlite::Error> {
        upsert_entry(
            conn,
            feed_id,
            guid,
            title,
            link,
            content_html,
            "",
            None,
            published_at,
            None,
            None,
        )
    }

    /// A feed row with a URL/title derived from `slug`, for tests that only
    /// need a valid foreign key.
    fn insert_feed(conn: &Connection, slug: &str) -> i64 {
        insert_or_update_feed(conn, &format!("https://{slug}.example/feed"), slug, None, None).unwrap()
    }

    #[test]
    fn schema_creates_both_tables() {
        let conn = open_memory().unwrap();
        let feeds: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name IN ('feeds','entries')",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(feeds, 2);
    }

    #[test]
    fn open_creates_file_with_schema() {
        let dir = std::env::temp_dir().join(format!("rss-schema-test-{}", std::process::id()));
        let path = dir.join("reader.db");
        let _ = std::fs::remove_file(&path);

        let conn = open(&path).unwrap();
        assert!(path.exists(), "database file should be created");
        let entries: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='entries'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(entries, 1);
        drop(conn);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn schema_creates_folders_and_migrated_columns() {
        let conn = open_memory().unwrap();
        let folders: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='folders'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(folders, 1);

        let folder_cols: Vec<String> = {
            let mut stmt = conn.prepare("PRAGMA table_info(folders)").unwrap();
            let rows = stmt
                .query_map([], |r| r.get::<_, String>(1))
                .unwrap()
                .collect::<Result<_, _>>()
                .unwrap();
            rows
        };
        assert!(
            !folder_cols.contains(&"position".to_string()),
            "position column is gone; folders are ordered by name"
        );

        let feed_cols: Vec<String> = {
            let mut stmt = conn.prepare("PRAGMA table_info(feeds)").unwrap();
            let rows = stmt
                .query_map([], |r| r.get::<_, String>(1))
                .unwrap()
                .collect::<Result<_, _>>()
                .unwrap();
            rows
        };
        assert!(feed_cols.contains(&"folder_id".to_string()));

        let entry_cols: Vec<String> = {
            let mut stmt = conn.prepare("PRAGMA table_info(entries)").unwrap();
            let rows = stmt
                .query_map([], |r| r.get::<_, String>(1))
                .unwrap()
                .collect::<Result<_, _>>()
                .unwrap();
            rows
        };
        assert!(entry_cols.contains(&"is_starred".to_string()));
        assert!(entry_cols.contains(&"created_at".to_string()));
    }

    #[test]
    fn translation_columns_migrate_and_default_to_null() {
        // A pre-upgrade database holding a row stored before the columns
        // existed: the upgrade must add them as NULL, which is exactly the
        // "no translation available" state the queue selects.
        let conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "foreign_keys", "ON").unwrap();
        conn.execute_batch(SCHEMA).unwrap();
        conn.execute(
            "INSERT INTO feeds (url, title) VALUES ('https://a.example/feed', 'A')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO entries (feed_id, guid, title, content_html)
             VALUES (1, 'g1', 'Old', '<p>x</p>')",
            [],
        )
        .unwrap();

        // Two passes: the new columns must migrate without tripping the
        // duplicate-column tolerance.
        init_schema(&conn).unwrap();
        init_schema(&conn).unwrap();

        let (title_zh, excerpt_zh, src_title, src_excerpt): (
            Option<String>,
            Option<String>,
            Option<String>,
            Option<String>,
        ) = conn
            .query_row(
                "SELECT title_zh, excerpt_zh, zh_src_title, zh_src_excerpt
                 FROM entries WHERE feed_id = 1 AND guid = 'g1'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .unwrap();
        assert_eq!(title_zh, None, "an old row is untranslated, not empty");
        assert_eq!(excerpt_zh, None);
        assert_eq!(src_title, None);
        assert_eq!(src_excerpt, None);
    }

    #[test]
    fn a_refetch_preserves_a_translation_and_exposes_the_source_change() {
        let conn = open_memory().unwrap();
        let feed =
            insert_or_update_feed(&conn, "https://a.example/feed", "A", None, None).unwrap();
        upsert_entry(
            &conn,
            feed,
            "g1",
            "Original",
            None,
            "<p>x</p>",
            "summary",
            None,
            Some("2026-01-01T00:00:00Z"),
            None,
            None,
        )
        .unwrap();
        // A translation as the write helper stores it: pair plus fingerprint.
        conn.execute(
            "UPDATE entries SET title_zh = ?1, excerpt_zh = ?2,
                    zh_src_title = ?3, zh_src_excerpt = ?4
             WHERE feed_id = ?5 AND guid = ?6",
            params![
                "原标题",
                "原摘要",
                "Original",
                "summary",
                feed,
                "g1"
            ],
        )
        .unwrap();

        // The publisher corrects the title; a later fetch upserts the row.
        upsert_entry(
            &conn,
            feed,
            "g1",
            "Original (corrected)",
            None,
            "<p>x</p>",
            "summary",
            None,
            Some("2026-01-01T00:00:00Z"),
            None,
            None,
        )
        .unwrap();

        let (title, title_zh, excerpt_zh, zh_src_title): (String, String, String, String) =
            conn.query_row(
                "SELECT title, title_zh, excerpt_zh, zh_src_title
                 FROM entries WHERE feed_id = ?1 AND guid = 'g1'",
                params![feed],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .unwrap();
        assert_eq!(title, "Original (corrected)", "the fetch updates the source");
        assert_eq!(title_zh, "原标题", "the translation survives the re-fetch");
        assert_eq!(excerpt_zh, "原摘要");
        assert_eq!(
            zh_src_title, "Original",
            "the fingerprint still names what was translated"
        );
        assert_ne!(
            zh_src_title, title,
            "and the inequality is what selects this row for retranslation"
        );
    }

    #[test]
    fn a_translation_pair_is_stored_and_cleared_together() {
        let conn = open_memory().unwrap();
        let feed =
            insert_or_update_feed(&conn, "https://a.example/feed", "A", None, None).unwrap();
        insert_entry(&conn, feed, "g1", "Title", None, "<p>x</p>", None).unwrap();
        let id: i64 = conn
            .query_row(
                "SELECT id FROM entries WHERE feed_id = ?1 AND guid = 'g1'",
                params![feed],
                |r| r.get(0),
            )
            .unwrap();

        store_translation(&conn, id, "标题", "摘要", "Title", "Summary").unwrap();
        let stored: (String, String, String, String) = conn
            .query_row(
                "SELECT title_zh, excerpt_zh, zh_src_title, zh_src_excerpt
                 FROM entries WHERE id = ?1",
                params![id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .unwrap();
        assert_eq!(stored, ("标题".into(), "摘要".into(), "Title".into(), "Summary".into()));

        clear_translation(&conn, id).unwrap();
        let cleared: (Option<String>, Option<String>, Option<String>, Option<String>) = conn
            .query_row(
                "SELECT title_zh, excerpt_zh, zh_src_title, zh_src_excerpt
                 FROM entries WHERE id = ?1",
                params![id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .unwrap();
        assert_eq!(cleared, (None, None, None, None), "all four go back together");
    }

    #[test]
    fn translation_candidates_select_by_state_not_by_events() {
        let conn = open_memory().unwrap();
        let feed =
            insert_or_update_feed(&conn, "https://a.example/feed", "A", None, None).unwrap();
        // Insertion order is the tie-break within one created_at second, so
        // candidates come back highest-id first: g5, g4, g1.
        insert_entry(&conn, feed, "g1", "One", None, "<p>1</p>", None).unwrap();
        insert_entry(&conn, feed, "g2", "Two", None, "<p>2</p>", None).unwrap();
        insert_entry(&conn, feed, "g3", "Three", None, "<p>3</p>", None).unwrap();
        insert_entry(&conn, feed, "g4", "Four", None, "<p>4</p>", None).unwrap();
        insert_entry(&conn, feed, "g5", "Five", None, "<p>5</p>", None).unwrap();

        let id_of = |guid: &str| -> i64 {
            conn.query_row(
                "SELECT id FROM entries WHERE feed_id = ?1 AND guid = ?2",
                params![feed, guid],
                |r| r.get(0),
            )
            .unwrap()
        };

        // g2: translated, source unchanged — the repeated-fetch case.
        store_translation(&conn, id_of("g2"), "二", "二摘要", "Two", "").unwrap();
        // g3: untranslated but read, and listed under an earlier day — not
        // worth showing today, not worth sending.
        conn.execute(
            "UPDATE entries SET is_read = 1, created_at = datetime('now', '-2 days')
             WHERE feed_id = ?1 AND guid = 'g3'",
            params![feed],
        )
        .unwrap();
        // g4: read, but starred — still relevant to the reader.
        conn.execute(
            "UPDATE entries SET is_read = 1, is_starred = 1 WHERE feed_id = ?1 AND guid = 'g4'",
            params![feed],
        )
        .unwrap();
        // g5: translated, then the publisher changed the title — stale.
        store_translation(&conn, id_of("g5"), "五", "五摘要", "Five (old)", "").unwrap();
        conn.execute(
            "UPDATE entries SET title = 'Five (new)' WHERE feed_id = ?1 AND guid = 'g5'",
            params![feed],
        )
        .unwrap();
        // g6: read, not starred, but listed under today — a refreshed list is
        // mostly made of rows like this one.
        insert_entry(&conn, feed, "g6", "Six", None, "<p>6</p>", None).unwrap();
        conn.execute(
            "UPDATE entries SET is_read = 1 WHERE feed_id = ?1 AND guid = 'g6'",
            params![feed],
        )
        .unwrap();

        let all_ids: Vec<i64> = (1..=6).map(|n| id_of(&format!("g{n}"))).collect();
        let candidates = translation_candidates(&conn, &all_ids).unwrap();
        let guids: Vec<i64> = candidates.iter().map(|c| c.id).collect();
        assert_eq!(
            guids,
            vec![id_of("g6"), id_of("g5"), id_of("g4"), id_of("g1")],
            "stale first (newest stored), today's read row and the starred read row
             included, the older read row and the up-to-date row excluded"
        );
        assert_eq!(candidates[0].title, "Six");
        assert_eq!(candidates[1].title, "Five (new)");
        let stored = |guid: &str| -> Option<String> {
            conn.query_row(
                "SELECT title_zh FROM entries WHERE feed_id = ?1 AND guid = ?2",
                params![feed, guid],
                |r| r.get(0),
            )
            .unwrap()
        };
        assert_eq!(
            stored("g5").as_deref(),
            Some("五"),
            "the changed source is selected over the translation the row still holds"
        );
        assert_eq!(stored("g1"), None, "and a first translation has none to replace");

        // Only the ids the list has loaded are considered — the library
        // holding more entries than the loaded window costs nothing.
        let loaded = vec![id_of("g4"), id_of("g1")];
        let listed: Vec<i64> = translation_candidates(&conn, &loaded)
            .unwrap()
            .iter()
            .map(|c| c.id)
            .collect();
        assert_eq!(
            listed,
            vec![id_of("g4"), id_of("g1")],
            "an eligible row outside the id set is not a candidate"
        );
        assert!(
            translation_candidates(&conn, &[]).unwrap().is_empty(),
            "nothing loaded, nothing selected"
        );
    }

    /// Arrival order and publication order are not the same order, and the
    /// reader only ever sees one of them: a feed stored oldest-last must still
    /// be translated in the order the list displays.
    #[test]
    fn translation_candidates_follow_the_list_order_not_the_arrival_order() {
        let conn = open_memory().unwrap();
        let feed =
            insert_or_update_feed(&conn, "https://a.example/feed", "A", None, None).unwrap();
        insert_entry(
            &conn,
            feed,
            "g1",
            "Stored first, published June",
            None,
            "<p>1</p>",
            Some("2026-06-01T00:00:00+00:00"),
        )
        .unwrap();
        insert_entry(
            &conn,
            feed,
            "g2",
            "Stored second, published January",
            None,
            "<p>2</p>",
            Some("2026-01-01T00:00:00+00:00"),
        )
        .unwrap();

        let titles_of = |rows: Vec<TranslationCandidate>| -> Vec<String> {
            rows.into_iter().map(|c| c.title).collect()
        };
        let ids: Vec<i64> = conn
            .prepare("SELECT id FROM entries ORDER BY id")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<Vec<i64>, _>>()
            .unwrap();
        let queued = titles_of(translation_candidates(&conn, &ids).unwrap());
        assert_eq!(
            queued,
            vec!["Stored first, published June", "Stored second, published January"],
            "the queue's order is the list's order: newest publication first"
        );

        let listed: Vec<String> = list_all_entries(&conn, "all", EntryScope::All)
            .unwrap()
            .into_iter()
            .map(|r| r.title)
            .collect();
        assert_eq!(
            listed, queued,
            "the queue works the list in exactly the order the list shows it"
        );
    }

    #[test]
    fn translated_entries_finds_stored_pairs_the_candidate_query_has_finished_with() {
        let conn = open_memory().unwrap();
        let feed =
            insert_or_update_feed(&conn, "https://a.example/feed", "A", None, None).unwrap();
        insert_entry(&conn, feed, "g1", "金价 3636.99", None, "<p>1</p>", None).unwrap();
        insert_entry(&conn, feed, "g2", "Gold 3636.99", None, "<p>2</p>", None).unwrap();
        let id_of = |guid: &str| -> i64 {
            conn.query_row(
                "SELECT id FROM entries WHERE feed_id = ?1 AND guid = ?2",
                params![feed, guid],
                |r| r.get(0),
            )
            .unwrap()
        };
        // g1 holds a copy-through translation of its own Chinese text: the
        // fingerprint matches, so it is not a candidate — but it is still a
        // stored translation, and retiring it is the queue's call.
        store_translation(&conn, id_of("g1"), "金价 3636.99", "", "金价 3636.99", "").unwrap();
        let all = vec![id_of("g1"), id_of("g2")];

        let held: Vec<i64> = translated_entries(&conn, &all)
            .unwrap()
            .into_iter()
            .map(|c| c.id)
            .collect();
        assert_eq!(held, vec![id_of("g1")], "only rows holding a translation");
        assert!(
            translation_candidates(&conn, &all)
                .unwrap()
                .iter()
                .all(|c| c.id != id_of("g1")),
            "and the candidate query has already finished with it, which is why
             the retirement pass needs its own read"
        );

        assert!(
            translated_entries(&conn, &[id_of("g2")]).unwrap().is_empty(),
            "a loaded window that does not hold the row costs nothing"
        );
        assert!(translated_entries(&conn, &[]).unwrap().is_empty());
    }

    #[test]
    fn translated_display_follows_the_switch_without_destroying_the_store() {
        let conn = open_memory().unwrap();
        let feed =
            insert_or_update_feed(&conn, "https://a.example/feed", "A", None, None).unwrap();
        insert_entry(&conn, feed, "g1", "Hello", None, "<p>x</p>", None).unwrap();
        let id: i64 = conn
            .query_row(
                "SELECT id FROM entries WHERE feed_id = ?1 AND guid = 'g1'",
                params![feed],
                |r| r.get(0),
            )
            .unwrap();
        store_translation(&conn, id, "你好", "摘录", "Hello", "").unwrap();

        // Off — the default: the row and the pane read the original.
        let rows = list_all_entries(&conn, "all", EntryScope::All).unwrap();
        assert_eq!(rows[0].title_zh, None);
        assert_eq!(rows[0].excerpt_zh, None);
        assert_eq!(get_entry(&conn, id).unwrap().unwrap().title_zh, None);

        // On: both surfaces show the stored pair.
        save_translation_settings(
            &conn,
            &TranslationSettings {
                enabled: true,
                ..TranslationSettings::default()
            },
        )
        .unwrap();
        let rows = list_all_entries(&conn, "all", EntryScope::All).unwrap();
        assert_eq!(rows[0].title_zh.as_deref(), Some("你好"));
        assert_eq!(rows[0].excerpt_zh.as_deref(), Some("摘录"));
        let full = get_entry(&conn, id).unwrap().unwrap();
        assert_eq!(full.title_zh.as_deref(), Some("你好"));
        assert_eq!(full.excerpt_zh.as_deref(), Some("摘录"));

        // Off again: the originals return and the stored pair survives, so
        // re-enabling shows it without re-translating anything.
        save_translation_settings(
            &conn,
            &TranslationSettings {
                enabled: false,
                ..TranslationSettings::default()
            },
        )
        .unwrap();
        let rows = list_all_entries(&conn, "all", EntryScope::All).unwrap();
        assert_eq!(rows[0].title_zh, None);
        let stored: Option<String> = conn
            .query_row(
                "SELECT title_zh FROM entries WHERE id = ?1",
                params![id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(stored.as_deref(), Some("你好"), "the store is untouched");
    }

    #[test]
    fn init_schema_is_idempotent_on_existing_databases() {
        // Simulate a pre-upgrade database: original schema only, no folders.
        let conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "foreign_keys", "ON").unwrap();
        conn.execute_batch(SCHEMA).unwrap();

        // Two upgrade passes must both succeed (duplicate column tolerated).
        init_schema(&conn).unwrap();
        init_schema(&conn).unwrap();

        let starred: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM pragma_table_info('entries') WHERE name='is_starred'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(starred, 1);

        let created_at: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM pragma_table_info('entries') WHERE name='created_at'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(created_at, 1);

        for column in ["excerpt", "image_url"] {
            let count: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM pragma_table_info('entries') WHERE name = ?1",
                    params![column],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(count, 1, "entries must gain the {column} column");
        }
    }

    #[test]
    fn refresh_log_table_has_its_indexes_and_cascades_with_its_feed() {
        let conn = open_memory().unwrap();

        let columns: Vec<String> = {
            let mut stmt = conn
                .prepare("SELECT name FROM pragma_table_info('refresh_log') ORDER BY cid")
                .unwrap();
            let rows = stmt.query_map([], |r| r.get(0)).unwrap();
            rows.collect::<Result<_, _>>().unwrap()
        };
        assert_eq!(
            columns,
            vec![
                "id",
                "feed_id",
                "attempted_at",
                "ok",
                "new_entries",
                "http_status",
                "error"
            ]
        );

        let indexes: Vec<String> = {
            let mut stmt = conn
                .prepare("SELECT name FROM sqlite_master WHERE type = 'index' AND tbl_name = 'refresh_log' ORDER BY name")
                .unwrap();
            let rows = stmt.query_map([], |r| r.get(0)).unwrap();
            rows.collect::<Result<_, _>>().unwrap()
        };
        assert_eq!(indexes, vec!["idx_refresh_log_feed", "idx_refresh_log_time"]);

        let cascades: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM pragma_foreign_key_list('refresh_log')
                 WHERE \"table\" = 'feeds' AND on_delete = 'CASCADE'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(cascades, 1);
    }

    #[test]
    fn a_database_holding_the_retired_last_error_column_loses_it_once() {
        let conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "foreign_keys", "ON").unwrap();
        conn.execute_batch(
            "CREATE TABLE feeds (id INTEGER PRIMARY KEY, url TEXT NOT NULL UNIQUE,
                                 title TEXT NOT NULL, site_url TEXT,
                                 last_fetched_at TEXT, last_error TEXT);
             INSERT INTO feeds (url, title, last_error)
                 VALUES ('https://a.example/feed', 'A', 'timeout');",
        )
        .unwrap();

        // The drop runs on the first open; the second must not choke on a
        // column that is already gone.
        init_schema(&conn).unwrap();
        init_schema(&conn).unwrap();

        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM pragma_table_info('feeds') WHERE name = 'last_error'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(count, 0, "the retired column is gone");
        let kept: i64 = conn
            .query_row("SELECT COUNT(*) FROM feeds", [], |r| r.get(0))
            .unwrap();
        assert_eq!(kept, 1, "the feed row itself survives the drop");
    }

    #[test]
    fn upsert_updates_row_detail_in_place() {
        let conn = open_memory().unwrap();
        let f = insert_feed(&conn, "row-detail");
        upsert_entry(
            &conn,
            f,
            "g1",
            "v1",
            None,
            "<p>one</p>",
            "one",
            None,
            Some("2026-01-01T00:00:00Z"),
            None,
            None,
        )
        .unwrap();
        // A later fetch supplies an image where there was none.
        upsert_entry(
            &conn,
            f,
            "g1",
            "v2",
            None,
            "<p>two</p>",
            "two",
            Some("https://img.example/cover.jpg"),
            Some("2026-01-02T00:00:00Z"),
            None,
            None,
        )
        .unwrap();

        let rows = list_all_entries(&conn, "all", EntryScope::All).unwrap();
        assert_eq!(rows.len(), 1, "re-upserting the same GUID must not duplicate");
        assert_eq!(rows[0].excerpt, "two");
        assert_eq!(
            rows[0].image_url.as_deref(),
            Some("https://img.example/cover.jpg")
        );
    }

    #[test]
    fn list_returns_row_detail_and_no_entry_body() {
        let conn = open_memory().unwrap();
        let f = insert_feed(&conn, "row-detail-list");
        upsert_entry(
            &conn,
            f,
            "g1",
            "Title",
            None,
            "<p>secret body</p>",
            "secret body",
            Some("https://img.example/c.jpg"),
            Some("2026-01-01T00:00:00Z"),
            None,
            None,
        )
        .unwrap();

        let rows = list_all_entries(&conn, "all", EntryScope::All).unwrap();
        assert_eq!(rows[0].excerpt, "secret body");
        assert_eq!(rows[0].image_url.as_deref(), Some("https://img.example/c.jpg"));

        // The response shape must still keep bodies out of the list payload.
        let json = serde_json::to_string(&rows).unwrap();
        assert!(!json.contains("content_html"), "list rows carry no body field");
        assert!(!json.contains("<p>"), "list rows carry no stored HTML");
    }

    #[test]
    fn backfill_fills_row_detail_without_touching_reading_state() {
        let conn = open_memory().unwrap();
        let f = insert_feed(&conn, "backfill");
        insert_entry(
            &conn,
            f,
            "g1",
            "Old",
            None,
            "<p>Hello &amp; welcome</p><img src=\"https://img.example/a.jpg\">",
            Some("2026-01-01T00:00:00Z"),
        )
        .unwrap();
        insert_entry(
            &conn,
            f,
            "g2",
            "Bare",
            None,
            "<p>No picture here</p>",
            None,
        )
        .unwrap();
        // Pretend both rows were stored before the columns existed.
        conn.execute("UPDATE entries SET excerpt = NULL, image_url = NULL", [])
            .unwrap();
        set_read(&conn, 1, true).unwrap();
        set_starred(&conn, 1, true).unwrap();

        let processed = backfill_row_details(&conn).unwrap();
        assert_eq!(processed, 2);

        let rows = list_all_entries(&conn, "all", EntryScope::All).unwrap();
        let old = rows.iter().find(|r| r.id == 1).unwrap();
        assert_eq!(old.excerpt, "Hello & welcome");
        assert_eq!(old.image_url.as_deref(), Some("https://img.example/a.jpg"));
        assert!(old.is_read, "read state must survive the backfill");
        assert!(old.is_starred, "starred state must survive the backfill");
        assert_eq!(old.published_at.as_deref(), Some("2026-01-01T00:00:00Z"));
        let bare = rows.iter().find(|r| r.id == 2).unwrap();
        assert_eq!(bare.excerpt, "No picture here");
        assert_eq!(bare.image_url, None);

        // Second run finds nothing left to do.
        assert_eq!(backfill_row_details(&conn).unwrap(), 0);
    }

    #[test]
    fn stored_resource_urls_are_upgraded_once_without_touching_reading_state() {
        let conn = open_memory().unwrap();
        let f = insert_feed(&conn, "urls");
        insert_entry(
            &conn,
            f,
            "g1",
            "Old",
            None,
            "<p><a href=\"http://link.example/post\">p</a><img src=\"http://img.example/a.jpg\"><video><source src=\"http://cdn.example/t.webm\"></video></p>",
            Some("2026-01-01T00:00:00Z"),
        )
        .unwrap();
        insert_entry(
            &conn,
            f,
            "g2",
            "Already secure",
            None,
            "<p><img src=\"https://img.example/b.jpg\"></p>",
            None,
        )
        .unwrap();
        conn.execute("UPDATE entries SET image_url = 'http://img.example/a.jpg' WHERE id = 1", [])
            .unwrap();
        set_read(&conn, 1, true).unwrap();
        set_starred(&conn, 1, true).unwrap();
        // The marker is written on every open, so clear it: these rows now look
        // exactly like an entry stored before the policy existed.
        conn.execute(
            "DELETE FROM app_meta WHERE key = ?1",
            params![MEDIA_URLS_UPGRADED],
        )
        .unwrap();
        let untouched: String = conn
            .query_row("SELECT content_html FROM entries WHERE id = 2", [], |r| r.get(0))
            .unwrap();

        assert_eq!(upgrade_stored_media_urls(&conn).unwrap(), 1);

        let html: String = conn
            .query_row("SELECT content_html FROM entries WHERE id = 1", [], |r| r.get(0))
            .unwrap();
        assert!(html.contains(r#"src="https://img.example/a.jpg""#), "{html}");
        assert!(html.contains(r#"src="https://cdn.example/t.webm""#), "{html}");
        assert!(
            html.contains(r#"href="http://link.example/post""#),
            "link targets are the reader's business, not this pass's: {html}"
        );
        let image: Option<String> = conn
            .query_row("SELECT image_url FROM entries WHERE id = 1", [], |r| r.get(0))
            .unwrap();
        assert_eq!(image.as_deref(), Some("https://img.example/a.jpg"));
        assert_eq!(
            conn.query_row("SELECT content_html FROM entries WHERE id = 2", [], |r| {
                r.get::<_, String>(0)
            })
            .unwrap(),
            untouched,
            "a row with nothing to upgrade is not rewritten"
        );
        let rows = list_all_entries(&conn, "all", EntryScope::All).unwrap();
        let old = rows.iter().find(|r| r.id == 1).unwrap();
        assert!(old.is_read && old.is_starred, "reading state must survive");

        // The pass runs once; a second call neither repeats it nor rewrites.
        assert_eq!(upgrade_stored_media_urls(&conn).unwrap(), 0);
        let again: String = conn
            .query_row("SELECT content_html FROM entries WHERE id = 1", [], |r| r.get(0))
            .unwrap();
        assert_eq!(again, html);
    }

    #[test]
    fn init_schema_backfills_created_at_for_entries_stored_before_it() {
        // Simulate a pre-upgrade database holding entries, with no created_at.
        let conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "foreign_keys", "ON").unwrap();
        conn.execute_batch(SCHEMA).unwrap();
        conn.execute_batch(FOLDERS_TABLE).unwrap();
        conn.execute(
            "INSERT INTO feeds (url, title) VALUES ('https://a.example/feed', 'A')",
            [],
        ).unwrap();
        conn.execute(
            "INSERT INTO entries (feed_id, guid, title, content_html) VALUES (1, 'g1', 'T', '<p>x</p>')",
            [],
        ).unwrap();

        // Two upgrade passes: the column is added, backfilled, and both pass.
        init_schema(&conn).unwrap();
        init_schema(&conn).unwrap();

        let created: String = conn
            .query_row("SELECT created_at FROM entries", [], |r| r.get(0))
            .unwrap();
        assert!(!created.is_empty(), "legacy entry must gain an arrival time");
    }

    #[test]
    fn init_schema_creates_the_sort_index_exactly_once() {
        let conn = open_memory().unwrap();
        init_schema(&conn).unwrap();
        init_schema(&conn).unwrap();

        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='index' AND name='idx_entries_sort'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(count, 1, "repeated initialization must not duplicate the index");

        // The index expression must match the query expression verbatim,
        // otherwise SQLite cannot use it for the global ordering.
        let sql: String = conn
            .query_row(
                "SELECT sql FROM sqlite_master WHERE type='index' AND name='idx_entries_sort'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(
            sql.contains("COALESCE(published_at, created_at)"),
            "index must key on the ordering expression, got: {sql}"
        );
    }

    #[test]
    fn folder_crud_and_feed_assignment() {
        let conn = open_memory().unwrap();
        let tech = create_folder(&conn, "Tech").unwrap();
        let blogs = create_folder(&conn, " Blogs ").unwrap();
        assert_eq!(blogs.name, "Blogs", "name is trimmed");

        // Name order (default string comparison), independent of creation order.
        let folders = list_folders(&conn).unwrap();
        let ids: Vec<i64> = folders.iter().map(|f| f.id).collect();
        assert_eq!(ids, vec![blogs.id, tech.id], "\"Blogs\" sorts before \"Tech\"");

        assert!(create_folder(&conn, "   ").is_err(), "empty name rejected");
        assert!(rename_folder(&conn, tech.id, "").is_err(), "empty rename rejected");
        rename_folder(&conn, tech.id, "Technology").unwrap();
        assert!(rename_folder(&conn, 999, "X").is_err(), "unknown folder rejected");

        let feed = insert_or_update_feed(&conn, "https://a.example/feed", "A", None, None).unwrap();
        move_feed_to_folder(&conn, feed, Some(tech.id)).unwrap();
        let a = get_feed(&conn, feed).unwrap().unwrap();
        assert_eq!(a.folder_id, Some(tech.id));

        assert!(move_feed_to_folder(&conn, feed, Some(999)).is_err(), "unknown folder rejected");
        assert!(move_feed_to_folder(&conn, 999, None).is_err(), "unknown feed rejected");

        // Deleting the folder reassigns its feed to uncategorized.
        delete_folder(&conn, tech.id).unwrap();
        let a = get_feed(&conn, feed).unwrap().unwrap();
        assert_eq!(a.folder_id, None, "feed moves to uncategorized");
        let remaining: i64 = conn
            .query_row("SELECT COUNT(*) FROM entries", [], |r| r.get(0))
            .unwrap();
        assert_eq!(remaining, 0, "no entries touched");
        let feed_rows: i64 = conn
            .query_row("SELECT COUNT(*) FROM feeds", [], |r| r.get(0))
            .unwrap();
        assert_eq!(feed_rows, 1, "feed survives folder deletion");
        assert!(delete_folder(&conn, tech.id).is_err(), "double delete rejected");
    }

    #[test]
    fn list_folders_orders_by_name_with_default_comparison() {
        let conn = open_memory().unwrap();
        let names = |c: &Connection| -> Vec<String> {
            list_folders(c).unwrap().into_iter().map(|f| f.name).collect()
        };

        // Creation order does not matter: name order wins.
        let tech = create_folder(&conn, "Tech").unwrap();
        create_folder(&conn, "Books").unwrap();
        assert_eq!(names(&conn), vec!["Books", "Tech"]);

        // Default string comparison is case-sensitive: 'B' (66) sorts before 'a' (97).
        create_folder(&conn, "apple").unwrap();
        create_folder(&conn, "Banana").unwrap();
        assert_eq!(names(&conn), vec!["Banana", "Books", "Tech", "apple"]);

        // Renaming moves the folder to the position implied by its new name.
        rename_folder(&conn, tech.id, "Arts").unwrap();
        assert_eq!(names(&conn), vec!["Arts", "Banana", "Books", "apple"]);
    }

    #[test]
    fn list_folders_aggregates_unread_and_excludes_uncategorized() {
        let conn = open_memory().unwrap();
        let tech = create_folder(&conn, "Tech").unwrap();
        let a = insert_or_update_feed(&conn, "https://a.example/feed", "A", None, None).unwrap();
        let b = insert_or_update_feed(&conn, "https://b.example/feed", "B", None, None).unwrap();
        let c = insert_or_update_feed(&conn, "https://c.example/feed", "C", None, None).unwrap();
        move_feed_to_folder(&conn, a, Some(tech.id)).unwrap();
        move_feed_to_folder(&conn, b, Some(tech.id)).unwrap();

        insert_entry(&conn, a, "g1", "T", None, "<p>x</p>", None).unwrap();
        insert_entry(&conn, a, "g2", "T", None, "<p>x</p>", None).unwrap();
        insert_entry(&conn, b, "g3", "T", None, "<p>x</p>", None).unwrap();
        insert_entry(&conn, c, "g4", "T", None, "<p>x</p>", None).unwrap();

        let folders = list_folders(&conn).unwrap();
        assert_eq!(folders.len(), 1);
        assert_eq!(folders[0].unread_count, 3, "aggregated over the folder's feeds");
        assert_eq!(folders[0].feeds.len(), 2, "both assigned feeds nested");

        // Uncategorized feed is visible via list_feeds, not via any folder.
        let uncategorized: Vec<_> = list_feeds(&conn)
            .unwrap()
            .into_iter()
            .filter(|f| f.folder_id.is_none())
            .collect();
        assert_eq!(uncategorized.len(), 1);
        assert_eq!(uncategorized[0].id, c);

        // Unread count tracks read state.
        set_read(&conn, 1, true).unwrap();
        let folders = list_folders(&conn).unwrap();
        assert_eq!(folders[0].unread_count, 2);
    }

    #[test]
    fn guid_is_unique_per_feed() {
        let conn = open_memory().unwrap();
        conn.execute(
            "INSERT INTO feeds (url, title) VALUES ('https://a.example/feed', 'A')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO entries (feed_id, guid, title, content_html) VALUES (1, 'g1', 'T', '<p>x</p>')",
            [],
        )
        .unwrap();
        let dup = conn.execute(
            "INSERT INTO entries (feed_id, guid, title, content_html) VALUES (1, 'g1', 'T2', '<p>y</p>')",
            [],
        );
        assert!(dup.is_err(), "same guid twice in one feed must violate UNIQUE");
    }

    #[test]
    fn deleting_feed_cascades_to_entries() {
        let conn = open_memory().unwrap();
        conn.execute(
            "INSERT INTO feeds (url, title) VALUES ('https://a.example/feed', 'A')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO entries (feed_id, guid, title, content_html) VALUES (1, 'g1', 'T', '<p>x</p>')",
            [],
        )
        .unwrap();
        conn.execute("DELETE FROM feeds WHERE id = 1", []).unwrap();
        let remaining: i64 = conn
            .query_row("SELECT COUNT(*) FROM entries", [], |r| r.get(0))
            .unwrap();
        assert_eq!(remaining, 0);
    }

    #[test]
    fn pragma_foreign_keys_enabled_in_open() {
        let conn = open_memory().unwrap();
        let on: i64 = conn
            .query_row("PRAGMA foreign_keys", [], |r| r.get(0))
            .unwrap();
        assert_eq!(on, 1);
    }

    #[test]
    fn upsert_does_not_duplicate_entries_with_same_guid() {
        let conn = open_memory().unwrap();
        let feed_id = insert_or_update_feed(&conn, "https://a.example/feed", "A", None, None).unwrap();

        insert_entry(&conn, feed_id, "g1", "Title v1", Some("https://a/1"), "<p>one</p>", Some("2026-01-01T00:00:00Z")).unwrap();
        insert_entry(&conn, feed_id, "g1", "Title v2", Some("https://a/1"), "<p>two</p>", Some("2026-01-02T00:00:00Z")).unwrap();

        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM entries", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 1, "re-fetch must not duplicate entries");
        let title: String = conn
            .query_row("SELECT title FROM entries", [], |r| r.get(0))
            .unwrap();
        assert_eq!(title, "Title v2", "existing entry is updated in place");
    }

    #[test]
    fn refetching_an_entry_preserves_its_arrival_time() {
        let conn = open_memory().unwrap();
        let f = insert_or_update_feed(&conn, "https://a.example/feed", "A", None, None).unwrap();

        insert_entry(&conn, f, "g1", "v1", None, "<p>one</p>", Some("2026-01-01T00:00:00Z")).unwrap();
        let initial: String = conn
            .query_row("SELECT created_at FROM entries", [], |r| r.get(0))
            .unwrap();
        assert!(!initial.is_empty(), "a new entry records its arrival time");

        // Pin it so the assertion does not depend on clock resolution.
        conn.execute("UPDATE entries SET created_at = '2020-01-01 00:00:00'", [])
            .unwrap();
        insert_entry(&conn, f, "g1", "v2", None, "<p>two</p>", Some("2026-01-02T00:00:00Z")).unwrap();

        let (created, title): (String, String) = conn
            .query_row("SELECT created_at, title FROM entries", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .unwrap();
        assert_eq!(created, "2020-01-01 00:00:00", "re-fetch must not move an entry's position");
        assert_eq!(title, "v2", "the entry still updates in place");
    }

    #[test]
    fn same_guid_in_different_feeds_is_allowed() {
        let conn = open_memory().unwrap();
        let a = insert_or_update_feed(&conn, "https://a.example/feed", "A", None, None).unwrap();
        let b = insert_or_update_feed(&conn, "https://b.example/feed", "B", None, None).unwrap();
        insert_entry(&conn, a, "g1", "T", None, "<p>x</p>", None).unwrap();
        insert_entry(&conn, b, "g1", "T", None, "<p>x</p>", None).unwrap();
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM entries", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 2);
    }

    #[test]
    fn delete_feed_removes_its_entries_only() {
        let conn = open_memory().unwrap();
        let a = insert_or_update_feed(&conn, "https://a.example/feed", "A", None, None).unwrap();
        let b = insert_or_update_feed(&conn, "https://b.example/feed", "B", None, None).unwrap();
        insert_entry(&conn, a, "g1", "T", None, "<p>x</p>", None).unwrap();
        insert_entry(&conn, b, "g2", "T", None, "<p>x</p>", None).unwrap();

        delete_feed(&conn, a).unwrap();

        let feeds: i64 = conn
            .query_row("SELECT COUNT(*) FROM feeds", [], |r| r.get(0))
            .unwrap();
        let entries: i64 = conn
            .query_row("SELECT COUNT(*) FROM entries", [], |r| r.get(0))
            .unwrap();
        assert_eq!(feeds, 1);
        assert_eq!(entries, 1, "only the deleted feed's entries are removed");
    }

    #[test]
    fn deleting_a_feed_removes_its_recorded_attempts_only() {
        let conn = open_memory().unwrap();
        let a = insert_or_update_feed(&conn, "https://a.example/feed", "A", None, None).unwrap();
        let b = insert_or_update_feed(&conn, "https://b.example/feed", "B", None, None).unwrap();
        record_refresh_attempt(&conn, a, "2026-01-01T00:00:00+00:00", 1, None, None).unwrap();
        record_refresh_attempt(&conn, a, "2026-01-02T00:00:00+00:00", 0, Some(500), Some("boom"))
            .unwrap();
        record_refresh_attempt(&conn, b, "2026-01-01T00:00:00+00:00", 2, None, None).unwrap();

        delete_feed(&conn, a).unwrap();

        let rows = list_refresh_log(&conn, None, false, None, 10).unwrap();
        assert_eq!(rows.len(), 1, "the deleted feed's attempts go with it");
        assert_eq!(rows[0].feed_id, b);
        assert_eq!(rows[0].new_entries, 2);
    }

    #[test]
    fn refresh_log_pages_newest_first_and_filters() {
        let conn = open_memory().unwrap();
        let a = insert_or_update_feed(&conn, "https://a.example/feed", "A", None, None).unwrap();
        let b = insert_or_update_feed(&conn, "https://b.example/feed", "B", None, None).unwrap();
        for i in 0..5 {
            let at = format!("2026-01-0{}T00:00:00+00:00", i + 1);
            if i % 2 == 0 {
                record_refresh_attempt(&conn, a, &at, 0, Some(503), Some("boom")).unwrap();
            } else {
                record_refresh_attempt(&conn, b, &at, i as u32, None, None).unwrap();
            }
        }

        let all = list_refresh_log(&conn, None, false, None, 10).unwrap();
        assert_eq!(all.len(), 5);
        assert_eq!(all[0].attempted_at, "2026-01-05T00:00:00+00:00");
        assert_eq!(all[0].feed_title, "A", "the feed's current title is shown");
        assert_eq!(all[4].attempted_at, "2026-01-01T00:00:00+00:00");

        let page1 = list_refresh_log(&conn, None, false, None, 2).unwrap();
        assert_eq!(page1.len(), 2);
        let page2 = list_refresh_log(&conn, None, false, Some(page1[1].id), 2).unwrap();
        assert_eq!(page2.len(), 2);
        let chained: Vec<i64> = page1.iter().chain(page2.iter()).map(|r| r.id).collect();
        assert_eq!(chained, vec![all[0].id, all[1].id, all[2].id, all[3].id]);

        let failures = list_refresh_log(&conn, None, true, None, 10).unwrap();
        assert_eq!(failures.len(), 3);
        assert!(failures.iter().all(|r| !r.ok));

        let only_b = list_refresh_log(&conn, Some(b), false, None, 10).unwrap();
        assert_eq!(only_b.len(), 2);
        assert!(only_b.iter().all(|r| r.feed_id == b));

        let clamped = list_refresh_log(&conn, None, false, None, 0).unwrap();
        assert_eq!(clamped.len(), 1, "the page size is at least one row");
    }

    #[test]
    fn pruning_the_refresh_log_keeps_thirty_days_and_fifty_per_feed() {
        let conn = open_memory().unwrap();
        let a = insert_or_update_feed(&conn, "https://a.example/feed", "A", None, None).unwrap();
        let b = insert_or_update_feed(&conn, "https://b.example/feed", "B", None, None).unwrap();
        let stale = (Utc::now() - chrono::Duration::days(31)).to_rfc3339();
        record_refresh_attempt(&conn, a, &stale, 1, None, None).unwrap();
        for i in 0..60u32 {
            let at = (Utc::now() - chrono::Duration::minutes(i as i64)).to_rfc3339();
            record_refresh_attempt(&conn, a, &at, i, None, None).unwrap();
        }
        for i in 0..3u32 {
            let at = (Utc::now() - chrono::Duration::minutes(i as i64)).to_rfc3339();
            record_refresh_attempt(&conn, b, &at, i, None, None).unwrap();
        }

        prune_with_retention(&conn).unwrap();

        let a_rows = list_refresh_log(&conn, Some(a), false, None, 100).unwrap();
        assert_eq!(a_rows.len(), 50, "the newest fifty of one feed survive");
        assert!(
            a_rows.iter().all(|r| r.attempted_at != stale),
            "the attempt from thirty-one days ago is gone"
        );
        assert_eq!(a_rows[0].new_entries, 0, "newest first");
        assert_eq!(a_rows[49].new_entries, 49, "the ten oldest were dropped");

        let b_rows = list_refresh_log(&conn, Some(b), false, None, 100).unwrap();
        assert_eq!(b_rows.len(), 3, "one feed's overflow never costs another");
    }

    #[test]
    fn pruning_the_refresh_log_reports_the_rows_it_removed() {
        let conn = open_memory().unwrap();
        let a = insert_or_update_feed(&conn, "https://a.example/feed", "A", None, None).unwrap();
        let stale = (Utc::now() - chrono::Duration::days(31)).to_rfc3339();
        record_refresh_attempt(&conn, a, &stale, 0, None, None).unwrap();
        assert_eq!(prune_refresh_log(&conn).unwrap(), 1);
        assert_eq!(
            prune_refresh_log(&conn).unwrap(),
            0,
            "a second pass has nothing left to remove"
        );
    }

    #[test]
    fn list_entries_filters_and_orders_newest_first() {
        let conn = open_memory().unwrap();
        let f = insert_or_update_feed(&conn, "https://a.example/feed", "A", None, None).unwrap();
        insert_entry(&conn, f, "g1", "Old", None, "<p>x</p>", Some("2026-01-01T00:00:00Z")).unwrap();
        insert_entry(&conn, f, "g2", "New", None, "<p>x</p>", Some("2026-02-01T00:00:00Z")).unwrap();
        insert_entry(&conn, f, "g3", "Mid", None, "<p>x</p>", Some("2026-01-15T00:00:00Z")).unwrap();

        let all = list_all_entries(&conn, "all", EntryScope::All).unwrap();
        let titles: Vec<&str> = all.iter().map(|e| e.title.as_str()).collect();
        assert_eq!(titles, vec!["New", "Mid", "Old"]);

        set_read(&conn, all[0].id, true).unwrap();
        let unread = list_all_entries(&conn, "unread", EntryScope::All).unwrap();
        assert_eq!(unread.len(), 2);
        assert!(unread.iter().all(|e| !e.is_read));

        let per_feed = list_all_entries(&conn, "all", EntryScope::Feed { id: f }).unwrap();
        assert_eq!(per_feed.len(), 3, "feed view includes read entries");

        assert!(list_all_entries(&conn, "bogus", EntryScope::All).is_err());
    }

    #[test]
    fn list_entries_scopes_combine_with_views() {
        let conn = open_memory().unwrap();
        let tech = create_folder(&conn, "Tech").unwrap();
        let a = insert_or_update_feed(&conn, "https://a.example/feed", "A", None, None).unwrap();
        let b = insert_or_update_feed(&conn, "https://b.example/feed", "B", None, None).unwrap();
        let c = insert_or_update_feed(&conn, "https://c.example/feed", "C", None, None).unwrap();
        move_feed_to_folder(&conn, a, Some(tech.id)).unwrap();
        move_feed_to_folder(&conn, b, Some(tech.id)).unwrap();
        // c stays uncategorized.
        insert_entry(&conn, a, "g1", "E1", None, "<p>x</p>", Some("2026-01-01T00:00:00Z")).unwrap();
        insert_entry(&conn, a, "g2", "E2", None, "<p>x</p>", Some("2026-01-02T00:00:00Z")).unwrap();
        insert_entry(&conn, b, "g3", "E4", None, "<p>x</p>", Some("2026-01-04T00:00:00Z")).unwrap();
        insert_entry(&conn, c, "g4", "E3", None, "<p>x</p>", Some("2026-01-03T00:00:00Z")).unwrap();

        // e1 (feed a): starred + unread; e2: read; e4 (feed b): unread; e3 (feed c): starred + read.
        set_starred(&conn, 1, true).unwrap();
        set_starred(&conn, 4, true).unwrap();
        set_read(&conn, 2, true).unwrap();
        set_read(&conn, 4, true).unwrap();

        let titles = |entries: Vec<EntryListItemDto>| -> Vec<String> {
            entries.into_iter().map(|e| e.title).collect()
        };

        assert_eq!(
            titles(list_all_entries(&conn, "all", EntryScope::All).unwrap()),
            vec!["E4", "E3", "E2", "E1"],
            "newest first"
        );
        assert_eq!(
            titles(list_all_entries(&conn, "all", EntryScope::Folder { id: tech.id }).unwrap()),
            vec!["E4", "E2", "E1"],
            "folder scope covers its feeds only"
        );
        assert_eq!(
            titles(list_all_entries(&conn, "all", EntryScope::Feed { id: c }).unwrap()),
            vec!["E3"],
            "feed scope unchanged"
        );
        assert_eq!(
            titles(list_all_entries(&conn, "all", EntryScope::Starred).unwrap()),
            vec!["E3", "E1"],
            "starred scope is global across feeds and folders"
        );
        assert_eq!(
            titles(list_all_entries(&conn, "unread", EntryScope::Starred).unwrap()),
            vec!["E1"],
            "view combines with starred scope"
        );
        assert_eq!(
            titles(list_all_entries(&conn, "unread", EntryScope::Folder { id: tech.id }).unwrap()),
            vec!["E4", "E1"]
        );
    }

    /// Mirrors the frontend: ask the database for `limit` rows, slice off the
    /// probe row, and report whether another page exists.
    fn page(
        conn: &Connection,
        view: &str,
        scope: EntryScope,
        after: Option<&EntryCursor>,
        limit: i64,
    ) -> (Vec<EntryListItemDto>, bool) {
        let rows = list_entries(conn, view, scope, after, limit).unwrap();
        let has_more = rows.len() as i64 > limit;
        (
            rows.into_iter().take(limit.max(0) as usize).collect(),
            has_more,
        )
    }

    fn cursor_of(row: &EntryListItemDto) -> EntryCursor {
        EntryCursor {
            sort: row.sort_key.clone(),
            id: row.id,
        }
    }

    #[test]
    fn a_window_reload_starts_at_its_own_first_row() {
        let conn = open_memory().unwrap();
        let f = insert_or_update_feed(&conn, "https://a.example/feed", "A", None, None).unwrap();
        for i in 1..=5 {
            insert_entry(
                &conn,
                f,
                &format!("g{i}"),
                &format!("E{i}"),
                None,
                "<p>x</p>",
                Some(&format!("2026-01-0{i}T00:00:00+00:00")),
            )
            .unwrap();
        }
        let titles_of = |rows: Vec<EntryListItemDto>| -> Vec<String> {
            rows.into_iter().map(|r| r.title).collect()
        };

        let newest = list_all_entries(&conn, "all", EntryScope::All).unwrap();
        assert_eq!(titles_of(newest.clone()), vec!["E5", "E4", "E3", "E2", "E1"]);
        // The reader's window starts at E3 — they have scrolled past E5 and E4.
        let from = cursor_of(newest.iter().find(|r| r.title == "E3").unwrap());

        // A refresh stores a newer entry while they are deep in the list.
        insert_entry(
            &conn,
            f,
            "g6",
            "E6",
            None,
            "<p>x</p>",
            Some("2026-01-06T00:00:00+00:00"),
        )
        .unwrap();

        let window = list_window_from(&conn, "all", EntryScope::All, &from, 10).unwrap();
        assert_eq!(
            titles_of(window),
            vec!["E3", "E2", "E1"],
            "the window starts where it did: nothing is inserted above it"
        );

        // The boundary row itself is filtered like any other: read in the
        // unread view, the window begins at the next row that still belongs.
        conn.execute("UPDATE entries SET is_read = 1 WHERE title = 'E3'", [])
            .unwrap();
        let unread = list_window_from(&conn, "unread", EntryScope::All, &from, 10).unwrap();
        assert_eq!(
            titles_of(unread),
            vec!["E2", "E1"],
            "a boundary row the view no longer matches leaves the window"
        );
    }

    #[test]
    fn undated_entries_order_by_arrival_and_stay_reachable() {
        let conn = open_memory().unwrap();
        let f = insert_or_update_feed(&conn, "https://a.example/feed", "A", None, None).unwrap();
        insert_entry(&conn, f, "g1", "Dated 2019", None, "<p>x</p>", Some("2019-05-01T00:00:00+00:00")).unwrap();
        insert_entry(&conn, f, "g2", "Undated", None, "<p>x</p>", None).unwrap();
        // Deterministic arrival time, newer than the dated entry's publication.
        conn.execute(
            "UPDATE entries SET created_at = '2026-06-01 12:00:00' WHERE guid = 'g2'",
            [],
        )
        .unwrap();

        let (page1, more) = page(&conn, "all", EntryScope::All, None, 1);
        assert_eq!(page1[0].title, "Undated", "arrival time sorts it above a 2019 publication");
        assert_eq!(
            page1[0].sort_key, "2026-06-01 12:00:00",
            "the cursor must carry a real value, never NULL"
        );
        assert!(more);

        // Page past it: the cursor comparison must return the older entry
        // instead of dropping the NULL-published row as `NULL < ?` would.
        let (page2, more2) = page(&conn, "all", EntryScope::All, Some(&cursor_of(&page1[0])), 1);
        assert_eq!(page2.len(), 1);
        assert_eq!(page2[0].title, "Dated 2019");
        assert!(!more2, "nothing follows the last entry");
    }

    #[test]
    fn consecutive_pages_cover_every_entry_exactly_once() {
        let conn = open_memory().unwrap();
        let f = insert_or_update_feed(&conn, "https://a.example/feed", "A", None, None).unwrap();
        for i in 0..120 {
            let published = format!("2026-01-01T{:02}:{:02}:00+00:00", i / 60, i % 60);
            insert_entry(&conn, f, &format!("g{i}"), &format!("E{i}"), None, "<p>x</p>", Some(&published)).unwrap();
        }

        let full: Vec<String> = list_all_entries(&conn, "all", EntryScope::All)
            .unwrap()
            .into_iter()
            .map(|e| e.title)
            .collect();
        assert_eq!(full.len(), 120);

        let (page1, more1) = page(&conn, "all", EntryScope::All, None, 50);
        let (page2, more2) = page(&conn, "all", EntryScope::All, Some(&cursor_of(&page1[49])), 50);
        assert!(more1, "entries remain after the first page");
        assert!(more2, "20 entries remain after the second");

        let walked: Vec<String> = page1
            .iter()
            .chain(page2.iter())
            .map(|e| e.title.clone())
            .collect();
        let unique: std::collections::BTreeSet<String> = walked.iter().cloned().collect();
        assert_eq!(unique.len(), 100, "no entry appears on both pages");
        assert_eq!(walked, full[..100], "pages follow the global order with no gaps");
    }

    #[test]
    fn limit_plus_one_signals_whether_another_page_exists() {
        let conn = open_memory().unwrap();
        let f = insert_or_update_feed(&conn, "https://a.example/feed", "A", None, None).unwrap();
        for i in 0..50 {
            let published = format!("2026-01-01T{:02}:{:02}:00+00:00", i / 60, i % 60);
            insert_entry(&conn, f, &format!("g{i}"), &format!("E{i}"), None, "<p>x</p>", Some(&published)).unwrap();
        }

        // Exactly one full page: the probe row never arrives.
        let rows = list_entries(&conn, "all", EntryScope::All, None, 50).unwrap();
        assert_eq!(rows.len(), 50, "50 stored rows yield 50 returned rows");
        let (page_rows, has_more) = page(&conn, "all", EntryScope::All, None, 50);
        assert_eq!(page_rows.len(), 50);
        assert!(!has_more, "a full but final page reports no more");

        // One row too many: the probe row is what signals another page.
        insert_entry(&conn, f, "g50", "E50", None, "<p>x</p>", Some("2026-01-01T99:99:00+00:00")).unwrap();
        let rows = list_entries(&conn, "all", EntryScope::All, None, 50).unwrap();
        assert_eq!(rows.len(), 51, "the extra row exists only to signal more");
        let (page_rows, has_more) = page(&conn, "all", EntryScope::All, None, 50);
        assert_eq!(page_rows.len(), 50);
        assert!(has_more);
    }

    #[test]
    fn count_entries_matches_each_filtered_view_and_scope() {
        let conn = open_memory().unwrap();
        let tech = create_folder(&conn, "Tech").unwrap();
        let a = insert_or_update_feed(&conn, "https://a.example/feed", "A", None, None).unwrap();
        let b = insert_or_update_feed(&conn, "https://b.example/feed", "B", None, None).unwrap();
        let c = insert_or_update_feed(&conn, "https://c.example/feed", "C", None, None).unwrap();
        move_feed_to_folder(&conn, a, Some(tech.id)).unwrap();
        move_feed_to_folder(&conn, b, Some(tech.id)).unwrap();
        insert_entry(&conn, a, "g1", "E1", None, "<p>x</p>", Some("2026-01-01T00:00:00+00:00")).unwrap();
        insert_entry(&conn, a, "g2", "E2", None, "<p>x</p>", Some("2026-01-02T00:00:00+00:00")).unwrap();
        insert_entry(&conn, b, "g3", "E4", None, "<p>x</p>", Some("2026-01-04T00:00:00+00:00")).unwrap();
        insert_entry(&conn, c, "g4", "E3", None, "<p>x</p>", Some("2026-01-03T00:00:00+00:00")).unwrap();
        set_starred(&conn, 1, true).unwrap();
        set_starred(&conn, 4, true).unwrap();
        set_read(&conn, 2, true).unwrap();
        set_read(&conn, 4, true).unwrap();

        assert_eq!(count_entries(&conn, "all", EntryScope::All).unwrap(), 4);
        assert_eq!(count_entries(&conn, "unread", EntryScope::All).unwrap(), 2);
        assert_eq!(count_entries(&conn, "all", EntryScope::Feed { id: c }).unwrap(), 1);
        assert_eq!(count_entries(&conn, "all", EntryScope::Folder { id: tech.id }).unwrap(), 3);
        assert_eq!(count_entries(&conn, "all", EntryScope::Starred).unwrap(), 2);
        assert_eq!(count_entries(&conn, "unread", EntryScope::Starred).unwrap(), 1);
        assert!(count_entries(&conn, "bogus", EntryScope::All).is_err());

        // The total must agree with what paging can actually walk.
        for view in ["all", "unread"] {
            for scope in [
                EntryScope::All,
                EntryScope::Feed { id: c },
                EntryScope::Folder { id: tech.id },
                EntryScope::Starred,
            ] {
                assert_eq!(
                    count_entries(&conn, view, scope.clone()).unwrap() as usize,
                    list_all_entries(&conn, view, scope).unwrap().len(),
                    "count and listing must describe the same set"
                );
            }
        }
    }

    #[test]
    fn get_entry_returns_content_for_stored_rows_and_none_for_unknown_ids() {
        let conn = open_memory().unwrap();
        let f = insert_or_update_feed(&conn, "https://a.example/feed", "A", None, None).unwrap();
        insert_entry(&conn, f, "g1", "T", Some("https://a/1"), "<p>body</p>", Some("2026-01-01T00:00:00+00:00")).unwrap();
        insert_entry(&conn, f, "g2", "Bare", Some("https://a/2"), "<p>body</p>", None).unwrap();
        // Only the first of the two carries a cover, so the pair shows both
        // halves of the field: what the reading pane leads with, and its absence.
        conn.execute(
            "UPDATE entries SET image_url = 'https://img.example/lead.jpg' WHERE guid = 'g1'",
            [],
        )
        .unwrap();

        let entry = get_entry(&conn, 1).unwrap().expect("stored entry is returned");
        assert_eq!(entry.title, "T");
        assert_eq!(entry.content_html, "<p>body</p>", "the reading pane needs the body");
        assert_eq!(
            entry.image_url.as_deref(),
            Some("https://img.example/lead.jpg"),
            "the pane needs the cover the row shows"
        );
        let bare = get_entry(&conn, 2).unwrap().expect("second entry is returned");
        assert_eq!(bare.image_url, None, "an entry without a cover says so");
        assert!(get_entry(&conn, 999).unwrap().is_none(), "unknown id yields None");

        // The list view of the same entry carries no body at all.
        let rows = list_all_entries(&conn, "all", EntryScope::All).unwrap();
        let row = rows.iter().find(|r| r.id == 1).expect("the covered entry is listed");
        assert_eq!(row.published_at.as_deref(), Some("2026-01-01T00:00:00+00:00"));
        assert!(!row.sort_key.is_empty());
    }

    #[test]
    fn set_starred_is_independent_of_read_state_and_persists() {
        let conn = open_memory().unwrap();
        let f = insert_or_update_feed(&conn, "https://a.example/feed", "A", None, None).unwrap();
        insert_entry(&conn, f, "g1", "T", None, "<p>x</p>", None).unwrap();

        set_read(&conn, 1, true).unwrap();
        set_starred(&conn, 1, true).unwrap();
        let entry = &list_all_entries(&conn, "all", EntryScope::All).unwrap()[0];
        assert!(entry.is_starred, "star persisted");
        assert!(entry.is_read, "read state untouched by starring");

        set_starred(&conn, 1, false).unwrap();
        let entry = &list_all_entries(&conn, "all", EntryScope::All).unwrap()[0];
        assert!(!entry.is_starred);
        assert!(entry.is_read, "read state untouched by unstarring");

        assert!(set_starred(&conn, 999, true).is_err(), "unknown entry rejected");
    }

    #[test]
    fn entry_counts_cover_totals_and_stars() {
        let conn = open_memory().unwrap();
        let empty = entry_counts(&conn).unwrap();
        assert_eq!(
            (empty.all_entries, empty.starred_entries, empty.unread_entries),
            (0, 0, 0),
            "zero-entry case"
        );

        let f = insert_or_update_feed(&conn, "https://a.example/feed", "A", None, None).unwrap();
        insert_entry(&conn, f, "g1", "T", None, "<p>x</p>", None).unwrap();
        insert_entry(&conn, f, "g2", "T", None, "<p>x</p>", None).unwrap();
        insert_entry(&conn, f, "g3", "T", None, "<p>x</p>", None).unwrap();

        let counts = entry_counts(&conn).unwrap();
        assert_eq!(
            (counts.all_entries, counts.starred_entries, counts.unread_entries),
            (3, 0, 3)
        );

        // Starred counts include read and unread entries alike.
        set_starred(&conn, 1, true).unwrap();
        set_starred(&conn, 3, true).unwrap();
        let counts = entry_counts(&conn).unwrap();
        assert_eq!(
            (counts.all_entries, counts.starred_entries, counts.unread_entries),
            (3, 2, 3)
        );

        // Read state changes the unread total, never the other two.
        set_read(&conn, 1, true).unwrap();
        let counts = entry_counts(&conn).unwrap();
        assert_eq!(
            (counts.all_entries, counts.starred_entries, counts.unread_entries),
            (3, 2, 2)
        );

        set_starred(&conn, 1, false).unwrap();
        let counts = entry_counts(&conn).unwrap();
        assert_eq!(
            (counts.all_entries, counts.starred_entries, counts.unread_entries),
            (3, 1, 2)
        );

        // The library-wide total is what the unread view of every scope adds up
        // to, so the global batch label can never overstate its range.
        set_read(&conn, 2, true).unwrap();
        set_read(&conn, 3, true).unwrap();
        assert_eq!(
            entry_counts(&conn).unwrap().unread_entries,
            count_entries(&conn, "unread", EntryScope::All).unwrap()
        );
    }

    #[test]
    fn unread_counts_are_per_feed() {
        let conn = open_memory().unwrap();
        let a = insert_or_update_feed(&conn, "https://a.example/feed", "A", None, None).unwrap();
        let b = insert_or_update_feed(&conn, "https://b.example/feed", "B", None, None).unwrap();
        insert_entry(&conn, a, "g1", "T", None, "<p>x</p>", None).unwrap();
        insert_entry(&conn, a, "g2", "T", None, "<p>x</p>", None).unwrap();
        insert_entry(&conn, b, "g3", "T", None, "<p>x</p>", None).unwrap();

        let feeds = list_feeds(&conn).unwrap();
        let counts: Vec<(i64, i64)> = feeds.iter().map(|f| (f.id, f.unread_count)).collect();
        assert!(counts.contains(&(a, 2)));
        assert!(counts.contains(&(b, 1)));

        set_read(&conn, 1, true).unwrap();
        let feeds = list_feeds(&conn).unwrap();
        let a_feed = feeds.iter().find(|f| f.id == a).unwrap();
        assert_eq!(a_feed.unread_count, 1);
    }

    #[test]
    fn recording_an_attempt_updates_the_fetch_time_and_logs_one_row() {
        let conn = open_memory().unwrap();
        let f = insert_or_update_feed(&conn, "https://a.example/feed", "A", None, None).unwrap();

        record_refresh_attempt(&conn, f, "2026-01-01T00:00:00+00:00", 0, Some(429), Some("slow down"))
            .unwrap();
        let feed = get_feed(&conn, f).unwrap().unwrap();
        assert_eq!(
            feed.last_fetched_at.as_deref(),
            Some("2026-01-01T00:00:00+00:00")
        );

        record_refresh_attempt(&conn, f, "2026-01-02T00:00:00+00:00", 3, None, None).unwrap();
        let feed = get_feed(&conn, f).unwrap().unwrap();
        assert_eq!(
            feed.last_fetched_at.as_deref(),
            Some("2026-01-02T00:00:00+00:00"),
            "the latest attempt stamps the fetch time"
        );

        let log = list_refresh_log(&conn, None, false, None, 10).unwrap();
        assert_eq!(log.len(), 2, "both attempts are kept, not overwritten");
        assert!(log[0].ok, "newest first");
        assert_eq!(log[0].new_entries, 3);
        assert_eq!(log[0].http_status, None);
        assert_eq!(log[0].error, None);
        assert!(!log[1].ok);
        assert_eq!(log[1].new_entries, 0);
        assert_eq!(log[1].http_status, Some(429));
        assert_eq!(log[1].error.as_deref(), Some("slow down"));
    }

    #[test]
    fn custom_title_overrides_display_without_touching_site_title() {
        let conn = open_memory().unwrap();
        let id = insert_or_update_feed(&conn, "https://a.example/feed", "Site Title", None, None).unwrap();

        set_feed_title(&conn, id, Some("  My Title  ")).unwrap();
        let feed = get_feed(&conn, id).unwrap().unwrap();
        assert_eq!(feed.title, "My Title", "custom title displayed (trimmed)");
        let site: String = conn
            .query_row("SELECT title FROM feeds WHERE id = ?1", params![id], |r| r.get(0))
            .unwrap();
        assert_eq!(site, "Site Title", "feed-provided title untouched");

        // A later fetch updates the site title but the display keeps the custom one.
        insert_or_update_feed(&conn, "https://a.example/feed", "Site Title v2", None, None).unwrap();
        let feed = get_feed(&conn, id).unwrap().unwrap();
        assert_eq!(feed.title, "My Title", "custom title survives a refresh");
        let listed = list_feeds(&conn).unwrap();
        assert_eq!(listed[0].title, "My Title", "list_feeds resolves display title");

        // Clearing reverts the display to the feed-provided title.
        set_feed_title(&conn, id, None).unwrap();
        let feed = get_feed(&conn, id).unwrap().unwrap();
        assert_eq!(feed.title, "Site Title v2", "clearing reverts to site title");

        // Empty/whitespace text also clears.
        set_feed_title(&conn, id, Some("   ")).unwrap();
        set_feed_title(&conn, id, Some("Again")).unwrap();
        set_feed_title(&conn, id, Some("")).unwrap();
        let feed = get_feed(&conn, id).unwrap().unwrap();
        assert_eq!(feed.title, "Site Title v2", "empty text clears the custom title");

        assert!(set_feed_title(&conn, 999, Some("X")).is_err(), "unknown feed rejected");
    }

    #[test]
    fn refresh_settings_default_when_nothing_was_saved() {
        let conn = open_memory().unwrap();
        let settings = load_refresh_settings(&conn).unwrap();
        assert!(!settings.enabled, "a fresh library does not update on its own");
    }

    #[test]
    fn refresh_settings_round_trip() {
        let conn = open_memory().unwrap();
        let wanted = RefreshSettings { enabled: true };
        save_refresh_settings(&conn, &wanted).unwrap();

        assert_eq!(load_refresh_settings(&conn).unwrap(), wanted);
    }

    #[test]
    fn translation_settings_default_when_nothing_was_saved() {
        let conn = open_memory().unwrap();
        let settings = load_translation_settings(&conn).unwrap();
        assert!(!settings.enabled, "a fresh library translates nothing");
        assert_eq!(
            settings.base_url, "",
            "nothing configured reads back as empty, not prefilled"
        );
        assert_eq!(settings.api_key, "");
        assert_eq!(settings.model, "");
        assert_eq!(
            settings.missing_field(),
            None,
            "an off configuration is never incomplete"
        );
    }

    #[test]
    fn translation_settings_round_trip() {
        let conn = open_memory().unwrap();
        let wanted = TranslationSettings {
            enabled: true,
            base_url: "https://openrouter.ai/api/v1".into(),
            api_key: "sk-or-test".into(),
            model: "deepseek/deepseek-chat-v3".into(),
        };
        save_translation_settings(&conn, &wanted).unwrap();

        assert_eq!(load_translation_settings(&conn).unwrap(), wanted);
    }

    #[test]
    fn an_incomplete_enabled_configuration_names_the_missing_field() {
        let mut settings = TranslationSettings {
            enabled: true,
            base_url: String::new(),
            ..TranslationSettings::default()
        };
        assert_eq!(settings.missing_field(), Some("base URL"));

        settings.base_url = "https://openrouter.ai/api/v1".into();
        assert_eq!(settings.missing_field(), Some("API key"));

        settings.api_key = "sk-or-test".into();
        assert_eq!(settings.missing_field(), Some("model"));

        settings.model = "qwen/qwen3-4b".into();
        assert_eq!(settings.missing_field(), None);

        settings.enabled = false;
        settings.model = String::new();
        assert_eq!(
            settings.missing_field(),
            None,
            "switched off, the fields do not matter"
        );
    }

    #[test]
    fn x_cookie_is_none_when_nothing_was_saved() {
        let conn = open_memory().unwrap();
        assert_eq!(load_x_cookie(&conn).unwrap(), None, "a fresh library holds no cookie");
    }

    #[test]
    fn x_cookie_round_trips_as_pasted() {
        let conn = open_memory().unwrap();
        let wanted = "auth_token=abc; ct0=xyz";
        save_x_cookie(&conn, wanted).unwrap();

        assert_eq!(load_x_cookie(&conn).unwrap(), Some(wanted.to_string()));
        // Saved again with the reader's own whitespace around it: one stored
        // value, not a second one that differs only in padding.
        save_x_cookie(&conn, "  auth_token=abc; ct0=xyz\n").unwrap();
        assert_eq!(load_x_cookie(&conn).unwrap(), Some(wanted.to_string()));
    }

    #[test]
    fn a_cleared_x_cookie_reads_as_none() {
        let conn = open_memory().unwrap();
        save_x_cookie(&conn, "auth_token=abc; ct0=xyz").unwrap();
        save_x_cookie(&conn, "   ").unwrap();

        assert_eq!(
            load_x_cookie(&conn).unwrap(),
            None,
            "a cleared field must not be sent as a cookie"
        );
    }

    #[test]
    fn natfrp_token_is_none_when_nothing_was_saved() {
        let conn = open_memory().unwrap();
        assert_eq!(
            load_natfrp_token(&conn).unwrap(),
            None,
            "a fresh library holds no access key"
        );
    }

    #[test]
    fn natfrp_token_round_trips_as_pasted() {
        let conn = open_memory().unwrap();
        let wanted = "wdnmdtoken666666";
        save_natfrp_token(&conn, wanted).unwrap();

        assert_eq!(load_natfrp_token(&conn).unwrap(), Some(wanted.to_string()));
        // Saved again with the reader's own whitespace around it: one stored
        // value, not a second one that differs only in padding.
        save_natfrp_token(&conn, "  wdnmdtoken666666\n").unwrap();
        assert_eq!(load_natfrp_token(&conn).unwrap(), Some(wanted.to_string()));
    }

    #[test]
    fn a_cleared_natfrp_token_reads_as_none() {
        let conn = open_memory().unwrap();
        save_natfrp_token(&conn, "wdnmdtoken666666").unwrap();
        save_natfrp_token(&conn, "   ").unwrap();

        assert_eq!(
            load_natfrp_token(&conn).unwrap(),
            None,
            "a cleared field must not be sent as a credential"
        );
    }

    #[test]
    fn retention_round_trips_and_defaults_to_one_year() {
        let conn = open_memory().unwrap();

        // Nothing saved yet: the default is one year, in force from the very
        // first cleanup.
        assert_eq!(load_retention(&conn).unwrap(), RetentionSetting::Days365);
        assert_eq!(load_retention(&conn).unwrap().window_days(), Some(365));

        for setting in [
            RetentionSetting::Days90,
            RetentionSetting::Days365,
            RetentionSetting::Never,
        ] {
            save_retention(&conn, setting).unwrap();
            assert_eq!(load_retention(&conn).unwrap(), setting);
        }
        assert_eq!(
            load_retention(&conn).unwrap().window_days(),
            None,
            "never means no window"
        );

        // A value this build cannot parse — another build's choice, or a
        // differently shaped record — falls back to the default rather than
        // failing the dialog the reader cannot fix.
        meta_set(&conn, RETENTION_KEY, "\"days180\"").unwrap();
        assert_eq!(load_retention(&conn).unwrap(), RetentionSetting::Days365);
        meta_set(&conn, RETENTION_KEY, "{\"days\":90}").unwrap();
        assert_eq!(load_retention(&conn).unwrap(), RetentionSetting::Days365);
    }

    #[test]
    fn refresh_notification_round_trips_and_defaults_to_off() {
        let conn = open_memory().unwrap();

        // Nothing saved yet: the specification's default, so an upgrade stops
        // notifying from the first run.
        assert!(!load_refresh_notification(&conn).unwrap());

        for enabled in [true, false, true] {
            save_refresh_notification(&conn, enabled).unwrap();
            assert_eq!(load_refresh_notification(&conn).unwrap(), enabled);
        }

        // A value this build cannot read fails toward off — the quiet
        // direction — rather than erroring the dialog or notifying.
        meta_set(&conn, REFRESH_NOTIFICATION_KEY, "maybe").unwrap();
        assert!(!load_refresh_notification(&conn).unwrap());
        meta_set(&conn, REFRESH_NOTIFICATION_KEY, "true").unwrap();
        assert!(!load_refresh_notification(&conn).unwrap());
    }

    /// The age rule on both sides — the SQL expression the prune uses and the
    /// Rust floor the store path uses — judged against the same dates. A
    /// divergence here is the delete/insert churn loop.
    #[test]
    fn the_age_rule_counts_arrival_when_the_date_says_nothing() {
        let conn = open_memory().unwrap();
        let feed = insert_or_update_feed(&conn, "https://a.example/feed", "A", None, None).unwrap();
        let now = Utc::now();
        let recent = now.to_rfc3339();
        let old = (now - chrono::Duration::days(400)).to_rfc3339();
        conn.execute(
            "INSERT INTO entries (feed_id, guid, title, content_html, published_at, created_at)
             VALUES (?1, 'no-date', 't', '<p>x</p>', NULL, datetime('now')),
                    (?1, 'epoch', 't', '<p>x</p>', '1970-01-01T00:00:00+00:00', datetime('now')),
                    (?1, 'old', 't', '<p>x</p>', ?2, datetime('now')),
                    (?1, 'recent', 't', '<p>x</p>', ?3, datetime('now')),
                    (?1, 'stale-arrival', 't', '<p>x</p>', NULL, datetime('now', '-400 days'))",
            params![feed, old, recent],
        )
        .unwrap();

        // SQL side: only a plausible old publication date, or a row that
        // arrived long ago with no date of its own, is over the window.
        let over: Vec<String> = {
            let mut stmt = conn
                .prepare(&format!(
                    "SELECT guid FROM entries
                     WHERE {ENTRY_AGE_EXPR} < datetime('now', '-365 days')
                     ORDER BY guid"
                ))
                .unwrap();
            let rows = stmt.query_map([], |row| row.get::<_, String>(0)).unwrap();
            rows.collect::<Result<_, _>>()
        }
        .unwrap();
        assert_eq!(over, vec!["old", "stale-arrival"]);

        // Rust side: the floor a fresh insert would apply — arrival is `now`,
        // so only the plausible old date refuses.
        assert!(!entry_over_window(None, 365), "no date: arrival counts");
        assert!(
            !entry_over_window(Some("1970-01-01T00:00:00+00:00"), 365),
            "epoch date: arrival counts"
        );
        assert!(entry_over_window(Some(&old), 365), "plausible old date: refused");
        assert!(!entry_over_window(Some(&recent), 365), "recent date: kept");
    }

    /// One row per batch-boundary shape: a starred entry, an unstarred one
    /// too new to go, and more over-age rows than one batch holds.
    fn library_with_cleanup_candidates(conn: &Connection) -> (usize, &'static str) {
        save_retention(conn, RetentionSetting::Days90).unwrap();
        let feed = insert_or_update_feed(conn, "https://a.example/feed", "A", None, None).unwrap();
        let old = (Utc::now() - chrono::Duration::days(400)).to_rfc3339();
        let recent = Utc::now().to_rfc3339();
        let mut over_age = 0usize;
        for index in 0..(PRUNE_BATCH + 20) {
            conn.execute(
                "INSERT INTO entries (feed_id, guid, title, content_html, published_at, created_at)
                 VALUES (?1, ?2, 't', '<p>x</p>', ?3, datetime('now'))",
                params![feed, format!("row-{index}"), old],
            )
            .unwrap();
            over_age += 1;
        }
        // The star that must survive, and a young row that must too.
        conn.execute(
            "UPDATE entries SET is_starred = 1 WHERE guid = 'row-7'",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO entries (feed_id, guid, title, content_html, published_at, created_at)
             VALUES (?1, 'young', 't', '<p>x</p>', ?2, datetime('now'))",
            params![feed, recent],
        )
        .unwrap();
        (over_age, "row-7")
    }

    #[test]
    fn the_cleanup_keeps_starred_entries_and_empties_the_rest_across_batches() {
        let conn = open_memory().unwrap();
        let (over_age, starred) = library_with_cleanup_candidates(&conn);

        // Repeated calls, as the tick and the startup loop drive it: batches
        // of PRUNE_BATCH until an empty batch reports completion.
        let mut deleted = 0usize;
        let mut non_empty_batches = 0usize;
        loop {
            let n = prune_next_batch(&conn).unwrap();
            if n > 0 {
                non_empty_batches += 1;
            }
            deleted += n;
            if n == 0 {
                break;
            }
        }

        assert_eq!(
            deleted,
            over_age - 1,
            "every over-age row except the starred one"
        );
        assert!(
            non_empty_batches >= 2,
            "a library larger than one batch takes repeated calls"
        );
        let remaining: Vec<String> = {
            let mut stmt = conn.prepare("SELECT guid FROM entries ORDER BY guid").unwrap();
            let rows = stmt.query_map([], |row| row.get::<_, String>(0)).unwrap();
            rows.collect::<Result<_, _>>()
        }
        .unwrap();
        assert_eq!(remaining, vec![starred, "young"]);
    }

    #[test]
    fn never_deletes_nothing() {
        let conn = open_memory().unwrap();
        library_with_cleanup_candidates(&conn);
        save_retention(&conn, RetentionSetting::Never).unwrap();

        assert_eq!(prune_with_retention(&conn).unwrap(), 0);
        let count: i64 = conn
            .query_row("SELECT count(*) FROM entries", [], |row| row.get(0))
            .unwrap();
        assert_eq!(count as i64, PRUNE_BATCH + 21, "every row is still there");
    }

    /// The floor a fresh insert applies and the cleanup an existing library
    /// gets must give the same verdict for the same date: a verdict split
    /// between them is either data the reader asked to keep disappearing or
    /// the delete/insert churn loop.
    #[test]
    fn the_floor_and_the_cleanup_give_the_same_verdict() {
        let conn = open_memory().unwrap();
        save_retention(&conn, RetentionSetting::Days365).unwrap();
        let feed = insert_or_update_feed(&conn, "https://a.example/feed", "A", None, None).unwrap();
        let old = (Utc::now() - chrono::Duration::days(400)).to_rfc3339();
        let recent = Utc::now().to_rfc3339();

        let cases = [
            ("no-date", None, false),
            ("epoch", Some("1970-01-01T00:00:00+00:00"), false),
            ("old", Some(old.as_str()), true),
            ("recent", Some(recent.as_str()), false),
        ];
        for (guid, published, _expected) in &cases {
            conn.execute(
                "INSERT INTO entries (feed_id, guid, title, content_html, published_at, created_at)
                 VALUES (?1, ?2, 't', '<p>x</p>', ?3, datetime('now'))",
                params![feed, guid, published],
            )
            .unwrap();
        }

        // The cleanup's verdict for each row stored at this instant…
        let deleted: Vec<String> = {
            let mut stmt = conn
                .prepare(&format!(
                    "SELECT guid FROM entries
                     WHERE is_starred = 0 AND {ENTRY_AGE_EXPR} < datetime('now', '-365 days')
                     ORDER BY guid"
                ))
                .unwrap();
            let rows = stmt.query_map([], |row| row.get::<_, String>(0)).unwrap();
            rows.collect::<Result<_, _>>()
        }
        .unwrap();

        // …must equal the floor's verdict for the same publication date.
        let refused: Vec<&str> = cases
            .iter()
            .filter(|(_, published, _)| entry_over_window(*published, 365))
            .map(|(guid, _, _)| *guid)
            .collect();
        assert_eq!(deleted, refused, "one verdict, whichever side asks");
        assert_eq!(deleted, vec!["old"], "the plausible old date is the only one over the window");
    }

    #[test]
    fn a_narrowed_window_applies_to_the_next_batch_without_a_restart() {
        let conn = open_memory().unwrap();
        save_retention(&conn, RetentionSetting::Days365).unwrap();
        let feed = insert_or_update_feed(&conn, "https://a.example/feed", "A", None, None).unwrap();
        let over_year = (Utc::now() - chrono::Duration::days(400)).to_rfc3339();
        let over_quarter = (Utc::now() - chrono::Duration::days(200)).to_rfc3339();
        for (guid, published) in [("year", &over_year), ("quarter", &over_quarter)] {
            conn.execute(
                "INSERT INTO entries (feed_id, guid, title, content_html, published_at, created_at)
                 VALUES (?1, ?2, 't', '<p>x</p>', ?3, datetime('now'))",
                params![feed, guid, published],
            )
            .unwrap();
        }

        assert_eq!(
            prune_with_retention(&conn).unwrap(),
            1,
            "the one-year window takes only the older row"
        );

        // The reader narrows the setting on the same live connection: the
        // window is read fresh per batch, so no restart and no cached window
        // anywhere stands between the choice and the next cleanup.
        save_retention(&conn, RetentionSetting::Days90).unwrap();
        assert_eq!(prune_with_retention(&conn).unwrap(), 1);
        let count: i64 = conn
            .query_row("SELECT count(*) FROM entries", [], |row| row.get(0))
            .unwrap();
        assert_eq!(count, 0, "the ninety-day window takes the rest");
    }

    /// A build that still stored a library-wide interval wrote one more field.
    /// That value has nowhere to go now, but the reader's switch must survive
    /// the upgrade rather than being reset by an unreadable record.
    #[test]
    fn a_stored_interval_does_not_cost_the_reader_the_switch() {
        let conn = open_memory().unwrap();
        meta_set(&conn, "refresh_settings", r#"{"enabled":true,"interval_minutes":30}"#).unwrap();

        assert!(load_refresh_settings(&conn).unwrap().enabled);
    }

    #[test]
    fn refresh_settings_survive_a_value_this_build_cannot_read() {
        let conn = open_memory().unwrap();
        meta_set(&conn, "refresh_settings", "not json").unwrap();
        assert_eq!(load_refresh_settings(&conn).unwrap(), RefreshSettings::default());
    }

    #[test]
    fn count_feed_entries_counts_one_feed_only() {
        let conn = open_memory().unwrap();
        let a = insert_or_update_feed(&conn, "https://a.example/feed", "A", None, None).unwrap();
        let b = insert_or_update_feed(&conn, "https://b.example/feed", "B", None, None).unwrap();
        for i in 1..=3 {
            insert_entry(&conn, a, &format!("g{i}"), "T", None, "<p>x</p>", None).unwrap();
        }
        insert_entry(&conn, b, "g1", "T", None, "<p>x</p>", None).unwrap();

        assert_eq!(count_feed_entries(&conn, a).unwrap(), 3);
        assert_eq!(count_feed_entries(&conn, b).unwrap(), 1);
    }

    #[test]
    fn starred_feed_ids_lists_each_feed_once() {
        let conn = open_memory().unwrap();
        let a = insert_or_update_feed(&conn, "https://a.example/feed", "A", None, None).unwrap();
        let b = insert_or_update_feed(&conn, "https://b.example/feed", "B", None, None).unwrap();
        insert_entry(&conn, a, "g1", "T", None, "<p>x</p>", None).unwrap();
        insert_entry(&conn, a, "g2", "T", None, "<p>x</p>", None).unwrap();
        insert_entry(&conn, b, "g1", "T", None, "<p>x</p>", None).unwrap();
        let first: i64 = conn
            .query_row(
                "SELECT id FROM entries WHERE feed_id = ?1 AND guid = 'g1'",
                params![a],
                |r| r.get(0),
            )
            .unwrap();
        let second: i64 = conn
            .query_row(
                "SELECT id FROM entries WHERE feed_id = ?1 AND guid = 'g2'",
                params![a],
                |r| r.get(0),
            )
            .unwrap();
        insert_entry(&conn, b, "g1", "T", None, "<p>x</p>", None).unwrap();

        assert!(starred_feed_ids(&conn).unwrap().is_empty(), "nothing starred yet");
        set_starred(&conn, first, true).unwrap();
        set_starred(&conn, second, true).unwrap();

        assert_eq!(starred_feed_ids(&conn).unwrap(), vec![a], "one row per feed, not per entry");
    }

    #[test]
    fn mark_read_many_marks_only_the_listed_ids_and_counts_real_changes() {
        let conn = open_memory().unwrap();
        let f = insert_or_update_feed(&conn, "https://a.example/feed", "A", None, None).unwrap();
        for i in 1..=4 {
            insert_entry(&conn, f, &format!("g{i}"), "T", None, "<p>x</p>", None).unwrap();
        }
        set_read(&conn, 3, true).unwrap();

        let changed = mark_read_many(&conn, &[1, 2, 3]).unwrap();
        assert_eq!(changed, 2, "an already-read id is not counted as changed");

        let rows = list_all_entries(&conn, "all", EntryScope::All).unwrap();
        assert_eq!(rows.len(), 4);
        let read: Vec<bool> = (1..=4).map(|id| rows_read(&conn, id)).collect();
        assert_eq!(read, vec![true, true, true, false], "id 4 untouched");

        assert_eq!(mark_read_many(&conn, &[]).unwrap(), 0, "empty batch is a no-op");
        assert_eq!(
            mark_read_many(&conn, &[999]).unwrap(),
            0,
            "unknown ids are ignored rather than failing the batch"
        );
    }

    #[test]
    fn mark_read_many_covers_batches_larger_than_one_chunk() {
        let conn = open_memory().unwrap();
        let f = insert_or_update_feed(&conn, "https://a.example/feed", "A", None, None).unwrap();
        let total = READ_BATCH_CHUNK + 200;
        for i in 0..total {
            insert_entry(&conn, f, &format!("g{i}"), "T", None, "<p>x</p>", None).unwrap();
        }
        let ids: Vec<i64> = (1..=total as i64).collect();

        assert_eq!(mark_read_many(&conn, &ids).unwrap(), total as i64);
        assert_eq!(
            count_entries(&conn, "unread", EntryScope::All).unwrap(),
            0,
            "every chunk was applied"
        );
    }

    #[test]
    fn mark_scope_read_matches_the_unread_view_of_each_scope() {
        let conn = open_memory().unwrap();
        let tech = create_folder(&conn, "Tech").unwrap();
        let a = insert_or_update_feed(&conn, "https://a.example/feed", "A", None, None).unwrap();
        let b = insert_or_update_feed(&conn, "https://b.example/feed", "B", None, None).unwrap();
        let c = insert_or_update_feed(&conn, "https://c.example/feed", "C", None, None).unwrap();
        move_feed_to_folder(&conn, a, Some(tech.id)).unwrap();
        move_feed_to_folder(&conn, b, Some(tech.id)).unwrap();
        insert_entry(&conn, a, "g1", "E1", None, "<p>x</p>", Some("2026-01-01T00:00:00+00:00")).unwrap();
        insert_entry(&conn, a, "g2", "E2", None, "<p>x</p>", Some("2026-01-02T00:00:00+00:00")).unwrap();
        insert_entry(&conn, b, "g3", "E3", None, "<p>x</p>", Some("2026-01-03T00:00:00+00:00")).unwrap();
        insert_entry(&conn, c, "g4", "E4", None, "<p>x</p>", Some("2026-01-04T00:00:00+00:00")).unwrap();
        set_read(&conn, 4, true).unwrap();

        let unread_before = count_entries(&conn, "unread", EntryScope::Folder { id: tech.id }).unwrap();
        let changed = mark_scope_read(&conn, EntryScope::Folder { id: tech.id }).unwrap();
        assert_eq!(changed, unread_before, "the scope's unread count is what changes");
        assert_eq!(count_entries(&conn, "unread", EntryScope::Folder { id: tech.id }).unwrap(), 0);
        assert_eq!(
            count_entries(&conn, "unread", EntryScope::Feed { id: c }).unwrap(),
            0,
            "the feed outside the folder was already read"
        );
        assert_eq!(
            mark_scope_read(&conn, EntryScope::Folder { id: tech.id }).unwrap(),
            0,
            "a second pass changes nothing"
        );

        // Feed scope leaves the sibling feed alone; All scope reaches everything.
        assert_eq!(mark_scope_read(&conn, EntryScope::Feed { id: c }).unwrap(), 0);
        insert_entry(&conn, c, "g5", "E5", None, "<p>x</p>", Some("2026-01-05T00:00:00+00:00")).unwrap();
        insert_entry(&conn, b, "g7", "E7", None, "<p>x</p>", Some("2026-01-07T00:00:00+00:00")).unwrap();
        assert_eq!(mark_scope_read(&conn, EntryScope::Feed { id: c }).unwrap(), 1);
        assert_eq!(
            count_entries(&conn, "unread", EntryScope::Feed { id: b }).unwrap(),
            1,
            "marking one feed leaves its sibling unread"
        );
        assert_eq!(mark_scope_read(&conn, EntryScope::All).unwrap(), 1);
        assert_eq!(count_entries(&conn, "unread", EntryScope::All).unwrap(), 0);
    }

    /// Read flags by id, in list order, for the batch tests' assertions.
    fn rows_read(conn: &Connection, id: i64) -> bool {
        conn.query_row("SELECT is_read FROM entries WHERE id = ?1", params![id], |r| {
            r.get::<_, i64>(0)
        })
        .unwrap()
            != 0
    }

    // --- Shared-state bookkeeping ---------------------------------------

    /// An RFC3339 timestamp `days` before now. Tests derive their dates from
    /// the clock so the read window they exercise is always current.
    fn stamp_days_ago(days: i64) -> String {
        (Utc::now() - chrono::Duration::days(days)).to_rfc3339()
    }

    fn table_exists(conn: &Connection, name: &str) -> bool {
        conn.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name = ?1",
            params![name],
            |r| r.get::<_, i64>(0),
        )
        .unwrap()
            > 0
    }

    fn entry_id(conn: &Connection, guid: &str) -> i64 {
        conn.query_row(
            "SELECT id FROM entries WHERE guid = ?1",
            params![guid],
            |r| r.get(0),
        )
        .unwrap()
    }

    fn feed_sync_ctr(conn: &Connection, feed_id: i64) -> i64 {
        conn.query_row(
            "SELECT sync_ctr FROM feeds WHERE id = ?1",
            params![feed_id],
            |r| r.get(0),
        )
        .unwrap()
    }

    fn folder_fields(conn: &Connection, folder_id: i64) -> (String, i64, i64) {
        conn.query_row(
            "SELECT uuid, sync_ctr, name_ctr FROM folders WHERE id = ?1",
            params![folder_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap()
    }

    /// The three shared-state fields of a feed, in the order they are compared.
    fn feed_counters(conn: &Connection, feed_id: i64) -> (i64, i64) {
        conn.query_row(
            "SELECT custom_title_ctr, folder_ctr FROM feeds WHERE id = ?1",
            params![feed_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap()
    }

    #[test]
    fn schema_creates_the_shared_state_tables() {
        let conn = open_memory().unwrap();
        for name in ["app_meta", "sync_marks", "sync_tombstones"] {
            assert!(table_exists(&conn, name), "{name} must exist");
        }
    }

    #[test]
    fn folders_get_a_distinct_uuid_when_an_older_database_is_migrated() {
        // The schema as it shipped before shared state existed.
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("CREATE TABLE folders (id INTEGER PRIMARY KEY, name TEXT NOT NULL);")
            .unwrap();
        conn.execute("INSERT INTO folders (name) VALUES ('Tech'), ('Tech')", [])
            .unwrap();

        init_schema(&conn).unwrap();

        let uuids: Vec<String> = {
            let mut stmt = conn.prepare("SELECT uuid FROM folders ORDER BY id").unwrap();
            let rows = stmt.query_map([], |r| r.get::<_, String>(0)).unwrap();
            rows.collect::<Result<_, _>>().unwrap()
        };
        assert_eq!(uuids.len(), 2);
        assert!(uuids.iter().all(|u| !u.is_empty()), "every folder needs an identity");
        assert_ne!(uuids[0], uuids[1], "two folders sharing a name stay distinct");
    }

    #[test]
    fn shared_counters_default_to_zero_on_rows_stored_before_them() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE feeds (id INTEGER PRIMARY KEY, url TEXT NOT NULL UNIQUE,
                                 title TEXT NOT NULL, site_url TEXT,
                                 last_fetched_at TEXT, last_error TEXT);
             INSERT INTO feeds (url, title) VALUES ('https://a.example/feed', 'A');",
        )
        .unwrap();

        init_schema(&conn).unwrap();

        let ctr: i64 = conn
            .query_row("SELECT sync_ctr FROM feeds", [], |r| r.get(0))
            .unwrap();
        assert_eq!(ctr, 0, "a pre-existing feed has the weakest ordering value");
    }

    #[test]
    fn device_id_is_stable_and_counters_increase() {
        let dir = std::env::temp_dir().join(format!("rss-device-test-{}", std::process::id()));
        let path = dir.join("reader.db");
        let _ = std::fs::remove_file(&path);

        let first = {
            let conn = open(&path).unwrap();
            device_id(&conn).unwrap()
        };
        let second = {
            let conn = open(&path).unwrap();
            device_id(&conn).unwrap()
        };
        assert_eq!(first, second, "the identity is written once and then stable");

        let conn = open(&path).unwrap();
        let a = next_counter(&conn).unwrap();
        let b = next_counter(&conn).unwrap();
        assert_eq!(b, a + 1, "every edit takes a strictly higher value");
        drop(conn);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn folders_created_with_the_same_name_get_distinct_identities() {
        let conn = open_memory().unwrap();
        let a = create_folder(&conn, "Tech").unwrap();
        let b = create_folder(&conn, "Tech").unwrap();
        let (uuid_a, ctr_a, _) = folder_fields(&conn, a.id);
        let (uuid_b, ctr_b, _) = folder_fields(&conn, b.id);
        assert_ne!(uuid_a, uuid_b, "matching by name would merge two real folders");
        assert!(ctr_b > ctr_a);
    }

    #[test]
    fn each_shared_feed_field_carries_its_own_counter() {
        let conn = open_memory().unwrap();
        let folder = create_folder(&conn, "Tech").unwrap();
        let feed = insert_feed(&conn, "a");
        let before = feed_counters(&conn, feed);

        set_feed_title(&conn, feed, Some("Mine")).unwrap();
        let after_title = feed_counters(&conn, feed);
        assert!(after_title.0 > before.0, "the title edit is stamped");
        assert_eq!(after_title.1, before.1, "an unrelated field is left alone");

        move_feed_to_folder(&conn, feed, Some(folder.id)).unwrap();
        let after_folder = feed_counters(&conn, feed);
        assert!(after_folder.1 > after_title.1, "the folder edit is stamped");
        assert_eq!(after_folder.0, after_title.0, "the title stamp is unchanged");
    }

    /// The column default is what makes "never chosen" and "one hour" the same
    /// state, so a feed stored before the column existed must carry it.
    #[test]
    fn a_feed_stored_before_the_interval_existed_takes_the_default() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE feeds (id INTEGER PRIMARY KEY, url TEXT NOT NULL UNIQUE,
                                 title TEXT NOT NULL, site_url TEXT,
                                 last_fetched_at TEXT, last_error TEXT);
             INSERT INTO feeds (url, title) VALUES ('https://a.example/feed', 'A');",
        )
        .unwrap();

        init_schema(&conn).unwrap();

        let (minutes, ctr): (i64, i64) = conn
            .query_row(
                "SELECT min_interval_minutes, min_interval_ctr FROM feeds",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(minutes, DEFAULT_MIN_INTERVAL_MINUTES, "an hour by default");
        assert_eq!(ctr, 0, "nobody has chosen it, so it carries no ordering value");
    }

    #[test]
    fn a_new_feed_carries_the_default_interval() {
        let conn = open_memory().unwrap();
        let feed = insert_feed(&conn, "a");

        let dto = get_feed(&conn, feed).unwrap().unwrap();
        assert_eq!(dto.min_interval_minutes, DEFAULT_MIN_INTERVAL_MINUTES);
        let listed = list_feeds(&conn).unwrap();
        assert_eq!(listed[0].min_interval_minutes, DEFAULT_MIN_INTERVAL_MINUTES);
    }

    #[test]
    fn setting_the_interval_stores_it_and_stamps_the_edit() {
        let conn = open_memory().unwrap();
        let feed = insert_feed(&conn, "a");
        let before = feed_counters(&conn, feed);

        set_feed_interval(&conn, feed, 1440).unwrap();

        let after = feed_counters(&conn, feed);
        assert_eq!(get_feed(&conn, feed).unwrap().unwrap().min_interval_minutes, 1440);
        assert_eq!(after, before, "the title and folder stamps are untouched");

        let ctr: i64 = conn
            .query_row("SELECT min_interval_ctr FROM feeds", [], |r| r.get(0))
            .unwrap();
        assert!(ctr > 0, "the interval carries its own counter");
        assert!(
            ctr <= current_counter(&conn).unwrap(),
            "the edit took a value the library had already reached"
        );

        set_feed_interval(&conn, feed, 2880).unwrap();
        let raised: i64 = conn
            .query_row("SELECT min_interval_ctr FROM feeds", [], |r| r.get(0))
            .unwrap();
        assert!(raised > ctr, "a second edit outranks the first");
    }

    #[test]
    fn an_interval_shorter_than_a_minute_is_refused() {
        let conn = open_memory().unwrap();
        let feed = insert_feed(&conn, "a");

        assert!(set_feed_interval(&conn, feed, 0).is_err());
        assert!(set_feed_interval(&conn, feed, -60).is_err());
        assert_eq!(
            get_feed(&conn, feed).unwrap().unwrap().min_interval_minutes,
            DEFAULT_MIN_INTERVAL_MINUTES,
            "a refused value leaves the stored one alone"
        );

        // A minute is the floor, not an hour: the column stores minutes and the
        // dialog offers them, so a sub-hour interval is an ordinary value.
        set_feed_interval(&conn, feed, 1).unwrap();
        assert_eq!(get_feed(&conn, feed).unwrap().unwrap().min_interval_minutes, 1);
        set_feed_interval(&conn, feed, 30).unwrap();
        assert_eq!(get_feed(&conn, feed).unwrap().unwrap().min_interval_minutes, 30);

        assert!(set_feed_interval(&conn, 999, 60).is_err(), "unknown feed rejected");
    }

    #[test]
    fn a_new_feed_is_unpaused_and_uncapped_and_an_old_row_takes_those_defaults() {
        let conn = open_memory().unwrap();
        let feed = insert_feed(&conn, "a");
        let dto = get_feed(&conn, feed).unwrap().unwrap();
        assert!(!dto.is_paused, "a new subscription participates in fetching");
        assert_eq!(dto.max_entries_per_fetch, None, "no cap by default");

        // A row stored before the columns existed takes the same defaults via
        // the column definitions, not a backfill.
        let old = Connection::open_in_memory().unwrap();
        old.execute_batch(
            "CREATE TABLE feeds (id INTEGER PRIMARY KEY, url TEXT NOT NULL UNIQUE,
                                 title TEXT NOT NULL, site_url TEXT,
                                 last_fetched_at TEXT, last_error TEXT);
             INSERT INTO feeds (url, title) VALUES ('https://a.example/feed', 'A');",
        )
        .unwrap();
        init_schema(&old).unwrap();
        let (paused, paused_ctr, cap, cap_ctr): (i64, i64, Option<i64>, i64) = old
            .query_row(
                "SELECT is_paused, is_paused_ctr, max_entries_per_fetch, max_entries_per_fetch_ctr FROM feeds",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .unwrap();
        assert_eq!((paused, paused_ctr, cap, cap_ctr), (0, 0, None, 0));
    }

    #[test]
    fn pausing_and_capping_a_feed_stamp_their_own_counters() {
        let conn = open_memory().unwrap();
        let feed = insert_feed(&conn, "a");

        set_feed_paused(&conn, feed, true).unwrap();
        let paused = get_feed(&conn, feed).unwrap().unwrap();
        assert!(paused.is_paused);
        let paused_ctr: i64 = conn
            .query_row("SELECT is_paused_ctr FROM feeds", [], |r| r.get(0))
            .unwrap();
        assert!(paused_ctr > 0, "the choice is ordered for sync");
        assert_eq!(
            paused.max_entries_per_fetch, None,
            "pausing leaves the cap alone"
        );

        set_feed_paused(&conn, feed, false).unwrap();
        assert!(!get_feed(&conn, feed).unwrap().unwrap().is_paused);
        let cleared_ctr: i64 = conn
            .query_row("SELECT is_paused_ctr FROM feeds", [], |r| r.get(0))
            .unwrap();
        assert!(cleared_ctr > paused_ctr, "resuming outranks the pause edit");

        set_feed_max_entries(&conn, feed, Some(20)).unwrap();
        assert_eq!(
            get_feed(&conn, feed).unwrap().unwrap().max_entries_per_fetch,
            Some(20)
        );
        let cap_ctr: i64 = conn
            .query_row("SELECT max_entries_per_fetch_ctr FROM feeds", [], |r| r.get(0))
            .unwrap();
        assert!(cap_ctr > 0, "the cap is ordered for sync");

        set_feed_max_entries(&conn, feed, None).unwrap();
        assert_eq!(
            get_feed(&conn, feed).unwrap().unwrap().max_entries_per_fetch,
            None,
            "clearing the cap means no limit"
        );
        let cleared_cap_ctr: i64 = conn
            .query_row("SELECT max_entries_per_fetch_ctr FROM feeds", [], |r| r.get(0))
            .unwrap();
        assert!(cleared_cap_ctr > cap_ctr, "clearing outranks setting");

        // Refused values leave the stored cap unchanged.
        set_feed_max_entries(&conn, feed, Some(5)).unwrap();
        assert!(set_feed_max_entries(&conn, feed, Some(0)).is_err());
        assert!(set_feed_max_entries(&conn, feed, Some(-3)).is_err());
        assert_eq!(
            get_feed(&conn, feed).unwrap().unwrap().max_entries_per_fetch,
            Some(5)
        );
        assert!(set_feed_paused(&conn, 999, true).is_err(), "unknown feed rejected");
        assert!(set_feed_max_entries(&conn, 999, Some(5)).is_err());
    }

    #[test]
    fn marks_carry_the_entry_ordering_day_and_prune_by_it() {
        let conn = open_memory().unwrap();
        let feed = insert_feed(&conn, "a");
        let published = stamp_days_ago(0);
        insert_entry(&conn, feed, "g1", "T", None, "<p>x</p>", Some(&published)).unwrap();
        let id = entry_id(&conn, "g1");
        set_read(&conn, id, true).unwrap();

        let day: String = conn
            .query_row("SELECT day FROM sync_marks WHERE guid = 'g1'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(day, &published[..10], "the day is the entry's ordering day");

        // A mark from long ago is what pruning is for.
        write_mark_read(&conn, "https://a.example/feed", "ancient", "2000-01-01", Some(true), 99)
            .unwrap();
        assert_eq!(prune_marks(&conn, &days_ago(READ_WINDOW_DAYS)).unwrap(), 1);
        let left: i64 = conn
            .query_row("SELECT COUNT(*) FROM sync_marks", [], |r| r.get(0))
            .unwrap();
        assert_eq!(left, 1, "only the mark inside the window survives");
    }

    #[test]
    fn a_mark_for_an_absent_entry_is_applied_when_it_arrives() {
        let conn = open_memory().unwrap();
        let feed = insert_feed(&conn, "a");
        let url = "https://a.example/feed";

        write_mark_star(&conn, url, "later", &days_ago(0), Some(true), 5, None, None).unwrap();
        assert_eq!(
            apply_marks_to_entries(&conn, None).unwrap(),
            0,
            "there is no entry to apply it to yet"
        );

        let published = stamp_days_ago(0);
        insert_entry(&conn, feed, "later", "T", None, "<p>x</p>", Some(&published)).unwrap();
        assert_eq!(apply_marks_to_entries(&conn, Some(feed)).unwrap(), 1);

        let starred: i64 = conn
            .query_row("SELECT is_starred FROM entries WHERE guid = 'later'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(starred, 1, "the mark recorded before arrival is applied");
        assert_eq!(apply_marks_to_entries(&conn, None).unwrap(), 0, "applying again changes nothing");
    }

    #[test]
    fn sync_mark_columns_are_added_once_and_survive_reopening() {
        let conn = open_memory().unwrap();
        let columns = |conn: &Connection| {
            let mut stmt = conn.prepare("PRAGMA table_info(sync_marks)").unwrap();
            let rows = stmt.query_map([], |r| r.get::<_, String>(1)).unwrap();
            rows.collect::<Result<Vec<_>, _>>().unwrap()
        };
        let before = columns(&conn);
        assert!(before.contains(&"title".to_string()), "headline column: {before:?}");
        assert!(before.contains(&"link".to_string()), "link column: {before:?}");

        // Re-running the schema tolerates the duplicate column.
        init_schema(&conn).unwrap();
        assert_eq!(columns(&conn), before, "the re-run changes nothing");
    }

    #[test]
    fn backfill_gives_a_pre_upgrade_star_its_headline_and_link() {
        let conn = open_memory().unwrap();
        let feed = insert_feed(&conn, "a");
        let published = stamp_days_ago(0);
        insert_entry(
            &conn,
            feed,
            "g1",
            "Headline",
            Some("https://a.example/1"),
            "<p>x</p>",
            Some(&published),
        )
        .unwrap();
        let id = entry_id(&conn, "g1");
        set_starred(&conn, id, true).unwrap();
        // A mark written before the columns existed carries neither.
        conn.execute("UPDATE sync_marks SET title = NULL, link = NULL", []).unwrap();

        init_schema(&conn).unwrap();

        let marks = marks_all(&conn).unwrap();
        assert_eq!(marks[0].title.as_deref(), Some("Headline"));
        assert_eq!(marks[0].link.as_deref(), Some("https://a.example/1"));
        let text = crate::sync::export(&conn).unwrap().text;
        assert!(text.contains("Headline"), "the exported star carries the headline: {text}");
        assert!(text.contains("https://a.example/1"), "and its link: {text}");
    }

    #[test]
    fn set_starred_records_the_headline_and_link_and_keeps_them_when_unstarred() {
        let conn = open_memory().unwrap();
        let feed = insert_feed(&conn, "a");
        let published = stamp_days_ago(0);
        insert_entry(
            &conn,
            feed,
            "g1",
            "Headline",
            Some("https://a.example/1"),
            "<p>x</p>",
            Some(&published),
        )
        .unwrap();
        let id = entry_id(&conn, "g1");

        set_starred(&conn, id, true).unwrap();
        let mark = &marks_all(&conn).unwrap()[0];
        assert_eq!(mark.title.as_deref(), Some("Headline"));
        assert_eq!(mark.link.as_deref(), Some("https://a.example/1"));

        set_starred(&conn, id, false).unwrap();
        let mark = &marks_all(&conn).unwrap()[0];
        assert_eq!(mark.star, Some(false), "the removal is recorded");
        assert_eq!(mark.title.as_deref(), Some("Headline"), "the headline survives an unstar");
        assert!(mark.title.is_some() && mark.link.is_some(), "still a star mark");
    }

    #[test]
    fn waiting_stars_become_placeholders_once_and_only_once() {
        let conn = open_memory().unwrap();
        let feed = insert_feed(&conn, "a");
        let url = "https://a.example/feed";
        let day = days_ago(0);
        write_mark_star(
            &conn,
            url,
            "later",
            &day,
            Some(true),
            5,
            Some("Later"),
            Some("https://a.example/later"),
        )
        .unwrap();

        assert_eq!(materialize_waiting_stars(&conn).unwrap(), 1);
        assert_eq!(materialize_waiting_stars(&conn).unwrap(), 0, "a second run inserts nothing");

        let (title, link, content, published, read, starred): (
            String,
            Option<String>,
            String,
            String,
            i64,
            i64,
        ) = conn
            .query_row(
                "SELECT title, link, content_html, published_at, is_read, is_starred
                 FROM entries WHERE feed_id = ?1 AND guid = 'later'",
                params![feed],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
            )
            .unwrap();
        assert_eq!(title, "Later");
        assert_eq!(link.as_deref(), Some("https://a.example/later"));
        assert_eq!(content, "", "the body waits for the real entry");
        assert_eq!(published, day, "the mark's ordering day positions it");
        assert_eq!((read, starred), (0, 1), "no read state was recorded with the star");
    }

    #[test]
    fn a_waiting_star_from_before_the_upgrade_gets_its_placeholder_on_first_open() {
        let conn = open_memory().unwrap();
        let feed = insert_feed(&conn, "a");
        // A star recorded before placeholders existed: the mark is here, the
        // entry is not, and nothing has materialized it yet.
        conn.execute(
            "INSERT INTO sync_marks (feed_url, guid, day, star, star_ctr)
             VALUES ('https://a.example/feed', 'waiting', ?1, 1, 7)",
            params![days_ago(0)],
        )
        .unwrap();

        init_schema(&conn).unwrap(); // the next open

        let (title, starred): (String, i64) = conn
            .query_row(
                "SELECT title, is_starred FROM entries WHERE feed_id = ?1 AND guid = 'waiting'",
                params![feed],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(
            (title, starred),
            ("waiting".to_string(), 1),
            "the identifier stands in for the missing headline"
        );
    }

    #[test]
    fn the_real_entry_replaces_its_placeholder_in_place() {
        let conn = open_memory().unwrap();
        let feed = insert_feed(&conn, "a");
        let url = "https://a.example/feed";
        let day = days_ago(0);
        write_mark_star(
            &conn,
            url,
            "later",
            &day,
            Some(true),
            5,
            Some("Stub"),
            Some("https://a.example/later"),
        )
        .unwrap();
        assert_eq!(materialize_waiting_stars(&conn).unwrap(), 1);

        let precise = stamp_days_ago(0);
        upsert_entry(
            &conn,
            feed,
            "later",
            "Real headline",
            Some("https://a.example/later"),
            "<p>real</p>",
            "real",
            None,
            Some(&precise),
            None,
            None,
        )
        .unwrap();

        let rows: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM entries WHERE feed_id = ?1 AND guid = 'later'",
                params![feed],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(rows, 1, "no duplicate row");
        let (title, content, published, starred): (String, String, String, i64) = conn
            .query_row(
                "SELECT title, content_html, published_at, is_starred
                 FROM entries WHERE feed_id = ?1 AND guid = 'later'",
                params![feed],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .unwrap();
        assert_eq!(title, "Real headline");
        assert_eq!(content, "<p>real</p>");
        assert_eq!(published, precise, "the precise time replaces the day");
        assert_eq!(starred, 1, "the star survives the upgrade");
    }

    #[test]
    fn read_marks_are_recorded_only_inside_the_window() {
        let conn = open_memory().unwrap();
        let feed = insert_feed(&conn, "a");
        let recent = stamp_days_ago(0);
        let old = stamp_days_ago(30);
        insert_entry(&conn, feed, "recent", "R", None, "<p>x</p>", Some(&recent)).unwrap();
        insert_entry(&conn, feed, "old", "O", None, "<p>x</p>", Some(&old)).unwrap();

        let recent_id = entry_id(&conn, "recent");
        let old_id = entry_id(&conn, "old");
        set_read(&conn, recent_id, true).unwrap();
        set_read(&conn, old_id, true).unwrap();

        assert!(rows_read(&conn, recent_id) && rows_read(&conn, old_id));
        let shared: Vec<String> = {
            let mut stmt = conn.prepare("SELECT guid FROM sync_marks ORDER BY guid").unwrap();
            let rows = stmt.query_map([], |r| r.get::<_, String>(0)).unwrap();
            rows.collect::<Result<_, _>>().unwrap()
        };
        assert_eq!(shared, vec!["recent"], "an old read mark is local only");
    }

    #[test]
    fn stars_are_recorded_regardless_of_the_window() {
        let conn = open_memory().unwrap();
        let feed = insert_feed(&conn, "a");
        let old = stamp_days_ago(300);
        insert_entry(&conn, feed, "old", "O", None, "<p>x</p>", Some(&old)).unwrap();
        let id = entry_id(&conn, "old");

        set_starred(&conn, id, true).unwrap();

        let star: Option<i64> = conn
            .query_row("SELECT star FROM sync_marks WHERE guid = 'old'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(star, Some(1), "stars never expire");
    }

    #[test]
    fn the_ledger_is_seeded_once_from_an_existing_library() {
        let conn = open_memory().unwrap();
        let feed = insert_feed(&conn, "a");
        let recent = stamp_days_ago(1);
        let old = stamp_days_ago(300);
        insert_entry(&conn, feed, "recent", "R", None, "<p>x</p>", Some(&recent)).unwrap();
        insert_entry(&conn, feed, "old", "O", None, "<p>x</p>", Some(&old)).unwrap();
        // Written directly, the way a build without a ledger would have.
        conn.execute("UPDATE entries SET is_read = 1 WHERE guid = 'recent'", [])
            .unwrap();
        conn.execute("UPDATE entries SET is_starred = 1 WHERE guid = 'old'", [])
            .unwrap();
        conn.execute("DELETE FROM app_meta WHERE key = 'marks_seeded'", [])
            .unwrap();

        init_schema(&conn).unwrap();

        let seeded: Vec<(String, i64, i64)> = {
            let mut stmt = conn
                .prepare("SELECT guid, read_ctr, star_ctr FROM sync_marks ORDER BY guid")
                .unwrap();
            let rows = stmt
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                .unwrap();
            rows.collect::<Result<_, _>>().unwrap()
        };
        assert_eq!(seeded, vec![("old".into(), 0, 0), ("recent".into(), 0, 0)]);
        assert!(
            seeded.iter().all(|(_, read_ctr, star_ctr)| *read_ctr == 0 && *star_ctr == 0),
            "seeded rows are the weakest possible, so any real edit outranks them"
        );

        init_schema(&conn).unwrap();
        let after: i64 = conn
            .query_row("SELECT COUNT(*) FROM sync_marks", [], |r| r.get(0))
            .unwrap();
        assert_eq!(after, 2, "seeding does not repeat");
    }

    #[test]
    fn deleting_records_a_tombstone_and_still_cascades() {
        let conn = open_memory().unwrap();
        let feed = insert_feed(&conn, "a");
        let published = stamp_days_ago(0);
        insert_entry(&conn, feed, "g", "T", None, "<p>x</p>", Some(&published)).unwrap();
        let folder = create_folder(&conn, "Tech").unwrap();
        let (folder_uuid, _, _) = folder_fields(&conn, folder.id);

        delete_feed(&conn, feed).unwrap();
        delete_folder(&conn, folder.id).unwrap();

        let entries: i64 = conn
            .query_row("SELECT COUNT(*) FROM entries", [], |r| r.get(0))
            .unwrap();
        assert_eq!(entries, 0, "entries still cascade");
        assert!(
            tombstone_ctr(&conn, TOMBSTONE_FEED, "https://a.example/feed").unwrap() > 0,
            "the removal is remembered"
        );
        assert!(tombstone_ctr(&conn, TOMBSTONE_FOLDER, &folder_uuid).unwrap() > 0);
    }

    #[test]
    fn old_tombstones_are_pruned() {
        let conn = open_memory().unwrap();
        raise_tombstone(&conn, TOMBSTONE_FEED, "https://old.example/feed", 3, "2000-01-01")
            .unwrap();
        raise_tombstone(&conn, TOMBSTONE_FEED, "https://new.example/feed", 4, &days_ago(1))
            .unwrap();

        assert_eq!(prune_tombstones(&conn).unwrap(), 1);
        assert_eq!(tombstones_all(&conn).unwrap().len(), 1);
    }

    #[test]
    fn adding_a_feed_again_outranks_its_own_tombstone() {
        let conn = open_memory().unwrap();
        let first = insert_feed(&conn, "a");
        delete_feed(&conn, first).unwrap();
        let url = "https://a.example/feed";
        let removed_at = tombstone_ctr(&conn, TOMBSTONE_FEED, url).unwrap();

        let again = insert_feed(&conn, "a");

        assert!(
            feed_sync_ctr(&conn, again) > removed_at,
            "re-adding is a newer intent than the removal"
        );
        let listed = list_feeds(&conn).unwrap();
        assert_eq!(listed.len(), 1);
    }
    // --- The remote connection -------------------------------------------

    #[test]
    fn sync_config_holds_exactly_one_connection() {
        let conn = open_memory().unwrap();
        assert!(load_sync_config(&conn).unwrap().is_none(), "nothing configured yet");

        let config = SyncConfig {
            url: "https://dav.example/dav".into(),
            path: "state.json".into(),
            username: "me".into(),
            password: "secret".into(),
            accept_invalid_certs: true,
        };
        save_sync_config(&conn, &config).unwrap();

        let loaded = load_sync_config(&conn).unwrap().unwrap();
        assert_eq!(loaded.url, "https://dav.example/dav");
        assert_eq!(loaded.path, "state.json");
        assert_eq!(loaded.username, "me");
        assert_eq!(loaded.password, "secret");
        assert!(loaded.accept_invalid_certs);
        assert!(loaded.is_configured());

        // A second row is refused by the schema itself: "configured" stays a
        // single fact rather than a question about ordering.
        let error = conn
            .execute("INSERT INTO sync_config (id, url) VALUES (2, 'https://x')", [])
            .unwrap_err();
        assert!(error.to_string().contains("CHECK"), "{error}");

        // Saving again updates in place.
        save_sync_config(
            &conn,
            &SyncConfig {
                url: "https://other.example/dav".into(),
                accept_invalid_certs: false,
                ..config
            },
        )
        .unwrap();
        let rows: i64 = conn
            .query_row("SELECT COUNT(*) FROM sync_config", [], |r| r.get(0))
            .unwrap();
        assert_eq!(rows, 1);
        let loaded = load_sync_config(&conn).unwrap().unwrap();
        assert_eq!(loaded.url, "https://other.example/dav");
        assert!(!loaded.accept_invalid_certs);
    }

    #[test]
    fn an_older_database_gains_the_connection_table_without_a_connection() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("CREATE TABLE folders (id INTEGER PRIMARY KEY, name TEXT NOT NULL);")
            .unwrap();

        init_schema(&conn).unwrap();

        assert!(table_exists(&conn, "sync_config"));
        assert!(load_sync_config(&conn).unwrap().is_none());
    }

    #[test]
    fn an_empty_server_url_is_not_a_configured_connection() {
        let conn = open_memory().unwrap();
        save_sync_config(&conn, &SyncConfig::default()).unwrap();
        let loaded = load_sync_config(&conn).unwrap().unwrap();
        assert!(!loaded.is_configured(), "the form is saved but unusable");
    }

    #[test]
    fn remote_records_belong_to_one_document_url() {
        let conn = open_memory().unwrap();
        let a = "https://dav.example/dav/a.json";
        let b = "https://dav.example/dav/b.json";

        set_remote_etag(&conn, a, Some("\"3\"")).unwrap();
        set_remote_uploaded_fingerprint(&conn, a, Some(&fingerprint("{\"doc_version\":1}"))).unwrap();
        set_remote_status_json(&conn, a, "{\"outcome\":\"synced\"}").unwrap();

        assert_eq!(remote_etag(&conn, a).unwrap().as_deref(), Some("\"3\""));
        assert_eq!(
            remote_uploaded_fingerprint(&conn, a).unwrap().as_deref(),
            Some(fingerprint("{\"doc_version\":1}").as_str())
        );
        assert_eq!(
            remote_status_json(&conn, a).unwrap().as_deref(),
            Some("{\"outcome\":\"synced\"}")
        );

        // Pointing the settings at another document must not inherit anything:
        // otherwise the first sync there would be skipped as "nothing changed".
        assert!(remote_etag(&conn, b).unwrap().is_none());
        assert!(remote_uploaded_fingerprint(&conn, b).unwrap().is_none());
        assert!(remote_status_json(&conn, b).unwrap().is_none());

        // Clearing one record leaves the others.
        set_remote_etag(&conn, a, None).unwrap();
        assert!(remote_etag(&conn, a).unwrap().is_none());
        assert!(remote_uploaded_fingerprint(&conn, a).unwrap().is_some());
    }

    #[test]
    fn the_uploaded_record_is_a_fingerprint_and_migrates_legacy_text() {
        let conn = open_memory().unwrap();
        let url = "https://dav.example/dav/doc.json";
        let text = "{\"doc_version\":1}";

        // A value stored by a build that kept the full text hashes to the
        // same fingerprint the text would have been stored as — pinned to the
        // published SHA-256 digest so this cannot drift with the helper.
        meta_set(&conn, &remote_key("uploaded", url), text).unwrap();
        assert_eq!(
            remote_uploaded_fingerprint(&conn, url).unwrap().as_deref(),
            Some("0f4a3c3d79f307df835d7f5ca88b468c5ccd1e9d77c2ed41142f22e80404ad7b")
        );
        // Reading does not rewrite the value; the next store does.
        assert_eq!(meta_get(&conn, &remote_key("uploaded", url)).unwrap().unwrap(), text);

        // A fingerprint round-trips as itself, in 64 lowercase hex characters.
        let stored = fingerprint(text);
        assert_eq!(stored.len(), 64);
        assert!(stored.bytes().all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase()));
        set_remote_uploaded_fingerprint(&conn, url, Some(&stored)).unwrap();
        assert_eq!(
            remote_uploaded_fingerprint(&conn, url).unwrap().as_deref(),
            Some(stored.as_str())
        );

        // Equal texts fingerprint equal; different texts do not.
        assert_eq!(fingerprint(text), fingerprint(text));
        assert_ne!(fingerprint(text), fingerprint("{}"));
    }

    #[test]
    fn retired_remote_records_are_pruned_by_exact_url() {
        let conn = open_memory().unwrap();
        // Percent-encoding and dots in the URLs: a LIKE pattern built from
        // either would be wrong, which is why matching is a plain comparison.
        let current = "https://dav.example/dav/state%20one.json";
        let retired = "https://dav.example/dav/old%20file.json";
        let other = "http://0.0.0.123/my-timeline-sync.json";

        for kind in ["etag", "baseline", "uploaded", "status"] {
            remote_set(&conn, kind, current, Some("keep")).unwrap();
            remote_set(&conn, kind, retired, Some("drop")).unwrap();
            remote_set(&conn, kind, other, Some("drop")).unwrap();
        }
        meta_set(&conn, "unrelated_key", "keep").unwrap();
        meta_set(&conn, "sync.not-ours", "keep").unwrap();
        meta_set(&conn, "sync.weird.unknown-kind", "keep").unwrap();

        let pruned = prune_retired_remote_records(&conn, current).unwrap();

        assert_eq!(pruned, 8, "four kinds times two retired URLs");
        for kind in ["etag", "baseline", "uploaded", "status"] {
            assert_eq!(
                remote_get(&conn, kind, current).unwrap().as_deref(),
                Some("keep"),
                "the configured document keeps its records"
            );
            assert!(remote_get(&conn, kind, retired).unwrap().is_none());
            assert!(remote_get(&conn, kind, other).unwrap().is_none());
        }
        assert_eq!(meta_get(&conn, "unrelated_key").unwrap().as_deref(), Some("keep"));
        assert_eq!(meta_get(&conn, "sync.not-ours").unwrap().as_deref(), Some("keep"));
        assert_eq!(
            meta_get(&conn, "sync.weird.unknown-kind").unwrap().as_deref(),
            Some("keep"),
            "only the kinds this application writes are pruned"
        );
    }

    #[test]
    fn saving_a_changed_document_retires_the_old_records() {
        let conn = open_memory().unwrap();
        let a = "https://dav.example/one/doc.json";

        let mut config = SyncConfig::default();
        config.url = "https://dav.example/one/".into();
        config.path = "doc.json".into();
        save_sync_config(&conn, &config).unwrap();
        set_remote_etag(&conn, a, Some("\"1\"")).unwrap();
        set_remote_status_json(&conn, a, "{\"outcome\":\"synced\"}").unwrap();

        // Same server and document, different credentials: nothing is
        // retired, so the last status and pending state survive the edit.
        config.username = "reader".into();
        save_sync_config(&conn, &config).unwrap();
        assert!(remote_etag(&conn, a).unwrap().is_some());
        assert!(remote_status_json(&conn, a).unwrap().is_some());

        // A different document: the old one's records go with it. Saving is
        // local-only — this test runs with no server in reach.
        config.url = "https://dav.example/two/".into();
        save_sync_config(&conn, &config).unwrap();
        assert!(remote_etag(&conn, a).unwrap().is_none());
        assert!(remote_status_json(&conn, a).unwrap().is_none());
    }

    #[test]
    fn the_configured_prune_cleans_pollution_and_an_unconfigured_library_is_untouched() {
        // What the application-startup hook calls: a library polluted by
        // switches made before this cleanup existed loses the dead records.
        let conn = open_memory().unwrap();
        let live = "https://dav.example/live/doc.json";
        let dead = "https://dav.example/dead/doc.json";
        let mut config = SyncConfig::default();
        config.url = "https://dav.example/live/".into();
        config.path = "doc.json".into();
        save_sync_config(&conn, &config).unwrap();
        set_remote_etag(&conn, live, Some("\"1\"")).unwrap();
        set_remote_etag(&conn, dead, Some("\"9\"")).unwrap();
        set_remote_status_json(&conn, dead, "{\"outcome\":\"failed\"}").unwrap();

        assert_eq!(prune_retired_remote_records_for_config(&conn).unwrap(), 2);
        assert!(remote_etag(&conn, live).unwrap().is_some());
        assert!(remote_etag(&conn, dead).unwrap().is_none());
        assert!(remote_status_json(&conn, dead).unwrap().is_none());

        // No connection configured: records are kept, so a temporarily
        // disabled connection resumes rather than claiming never-synced.
        let plain = open_memory().unwrap();
        set_remote_etag(&plain, dead, Some("\"9\"")).unwrap();
        assert_eq!(prune_retired_remote_records_for_config(&plain).unwrap(), 0);
        assert!(remote_etag(&plain, dead).unwrap().is_some());
    }

    #[test]
    fn the_configured_prune_rewrites_a_legacy_uploaded_text_as_a_fingerprint() {
        let conn = open_memory().unwrap();
        let live = "https://dav.example/live/doc.json";
        let mut config = SyncConfig::default();
        config.url = "https://dav.example/live/".into();
        config.path = "doc.json".into();
        save_sync_config(&conn, &config).unwrap();

        let legacy = "{\"doc_version\":1,\"marks\":[]}";
        meta_set(&conn, &remote_key("uploaded", live), legacy).unwrap();

        assert_eq!(prune_retired_remote_records_for_config(&conn).unwrap(), 0);
        let raw = meta_get(&conn, &remote_key("uploaded", live)).unwrap().unwrap();
        assert_eq!(raw, fingerprint(legacy), "the record is the fingerprint now");
        assert_eq!(raw.len(), 64);

        // Self-terminating: a second run leaves the fingerprint alone.
        prune_retired_remote_records_for_config(&conn).unwrap();
        assert_eq!(
            meta_get(&conn, &remote_key("uploaded", live)).unwrap().unwrap(),
            raw
        );
    }

    #[test]
    fn the_sync_baseline_belongs_to_one_document_url() {
        let conn = open_memory().unwrap();
        let a = "https://dav.example/dav/a.json";
        let b = "https://dav.example/dav/b.json";

        // Nothing recorded yet: no baseline at all, which is what a document
        // this installation has never synced looks like.
        assert!(remote_baseline(&conn, a).unwrap().is_none());

        set_remote_baseline(&conn, a, Some(41)).unwrap();
        assert_eq!(remote_baseline(&conn, a).unwrap(), Some(41));
        assert!(remote_baseline(&conn, b).unwrap().is_none());

        // It clears like every other remote record, and clearing it must not
        // disturb the etag stored for the same document.
        set_remote_etag(&conn, a, Some("\"3\"")).unwrap();
        set_remote_baseline(&conn, a, None).unwrap();
        assert!(remote_baseline(&conn, a).unwrap().is_none());
        assert_eq!(remote_etag(&conn, a).unwrap().as_deref(), Some("\"3\""));
    }

    #[test]
    fn reading_the_counter_does_not_advance_it() {
        let conn = open_memory().unwrap();
        assert_eq!(current_counter(&conn).unwrap(), 0, "a new database is at zero");

        let taken = next_counter(&conn).unwrap();
        assert_eq!(current_counter(&conn).unwrap(), taken);
        assert_eq!(current_counter(&conn).unwrap(), taken, "reading is not an edit");

        next_counter(&conn).unwrap();
        assert_eq!(current_counter(&conn).unwrap(), taken + 1);
    }

    /// A stored entry with every searched field under the test's control:
    /// title, excerpt, link and body are separate arguments so a test can put a
    /// word in exactly one of them.
    #[allow(clippy::too_many_arguments)]
    fn insert_search_entry(
        conn: &Connection,
        feed_id: i64,
        guid: &str,
        title: &str,
        excerpt: &str,
        link: Option<&str>,
        content_html: &str,
        published_at: Option<&str>,
    ) -> i64 {
        upsert_entry(
            conn,
            feed_id,
            guid,
            title,
            link,
            content_html,
            excerpt,
            None,
            published_at,
            None,
            None,
        )
        .unwrap();
        conn.query_row(
            "SELECT id FROM entries WHERE feed_id = ?1 AND guid = ?2",
            params![feed_id, guid],
            |r| r.get(0),
        )
        .unwrap()
    }

    fn search(query: &str) -> EntryScope {
        EntryScope::Search {
            query: query.to_string(),
        }
    }

    fn search_titles(conn: &Connection, view: &str, query: &str) -> Vec<String> {
        list_all_entries(conn, view, search(query))
            .unwrap()
            .into_iter()
            .map(|e| e.title)
            .collect()
    }

    #[test]
    fn search_matches_titles_and_excerpts_and_skips_body_and_link() {
        let conn = open_memory().unwrap();
        let f = insert_feed(&conn, "a");
        insert_search_entry(
            &conn,
            f,
            "g1",
            "Climate policy",
            "carbon tax details",
            Some("https://a.example/linkword"),
            "<p>bodyword lorem</p>",
            Some("2026-01-01T00:00:00Z"),
        );
        insert_search_entry(
            &conn,
            f,
            "g2",
            "Unrelated title",
            "nothing to see",
            None,
            "<p>plain</p>",
            Some("2026-01-02T00:00:00Z"),
        );

        assert_eq!(search_titles(&conn, "all", "climate"), vec!["Climate policy"]);
        assert_eq!(search_titles(&conn, "all", "carbon"), vec!["Climate policy"]);
        assert!(
            search_titles(&conn, "all", "bodyword").is_empty(),
            "the HTML body is not searched"
        );
        assert!(
            search_titles(&conn, "all", "linkword").is_empty(),
            "the entry link is not searched"
        );
    }

    #[test]
    fn search_terms_are_anded_and_case_insensitive_for_ascii() {
        let conn = open_memory().unwrap();
        let f = insert_feed(&conn, "a");
        insert_search_entry(
            &conn,
            f,
            "g1",
            "DEEP Learning Notes",
            "transformers everywhere",
            None,
            "<p>x</p>",
            Some("2026-01-01T00:00:00Z"),
        );

        assert_eq!(search_titles(&conn, "all", "learning"), vec!["DEEP Learning Notes"]);
        assert_eq!(search_titles(&conn, "all", "deep"), vec!["DEEP Learning Notes"]);
        assert_eq!(
            search_titles(&conn, "all", "learning transformers"),
            vec!["DEEP Learning Notes"],
            "terms may be satisfied by different fields of the same row"
        );
        assert!(search_titles(&conn, "all", "learning missingterm").is_empty());
        // A whitespace-only query contributes no terms and so filters nothing;
        // an empty query is not a search, and the caller does not send one.
        assert_eq!(search_titles(&conn, "all", "   "), vec!["DEEP Learning Notes"]);
    }

    #[test]
    fn search_treats_like_wildcards_as_literal_characters() {
        let conn = open_memory().unwrap();
        let f = insert_feed(&conn, "a");
        for (guid, title) in [
            ("g1", "100% pure"),
            ("g2", "100 pure"),
            ("g3", "a_b"),
            ("g4", "axb"),
        ] {
            insert_search_entry(&conn, f, guid, title, "", None, "<p>x</p>", None);
        }

        assert_eq!(search_titles(&conn, "all", "100%"), vec!["100% pure"]);
        assert_eq!(search_titles(&conn, "all", "a_b"), vec!["a_b"]);
        assert_eq!(
            search_titles(&conn, "all", "%"),
            vec!["100% pure"],
            "a lone % matches only rows that contain a literal %"
        );
    }

    #[test]
    fn search_matches_cjk_text_as_an_ordinary_substring() {
        let conn = open_memory().unwrap();
        let f = insert_feed(&conn, "a");
        insert_search_entry(
            &conn,
            f,
            "g1",
            "美国芯片出口新规",
            "",
            None,
            "<p>x</p>",
            Some("2026-01-01T00:00:00Z"),
        );

        assert_eq!(search_titles(&conn, "all", "芯片"), vec!["美国芯片出口新规"]);
        assert_eq!(search_titles(&conn, "all", "美国"), vec!["美国芯片出口新规"]);
        assert_eq!(search_titles(&conn, "all", "出口 芯片"), vec!["美国芯片出口新规"]);
    }

    #[test]
    fn search_matches_translated_text_only_while_translation_is_displayed() {
        let conn = open_memory().unwrap();
        let f = insert_feed(&conn, "a");
        let id = insert_search_entry(
            &conn,
            f,
            "g1",
            "Rate decision",
            "central bank",
            None,
            "<p>x</p>",
            Some("2026-01-01T00:00:00Z"),
        );
        store_translation(&conn, id, "利率决定", "央行表态", "Rate decision", "central bank").unwrap();

        // Translation off: the stored translation is hidden by the display rule,
        // so it is not searchable either; the original fields still match.
        assert!(search_titles(&conn, "all", "利率").is_empty());
        assert!(search_titles(&conn, "all", "央行").is_empty());
        assert_eq!(search_titles(&conn, "all", "Rate"), vec!["Rate decision"]);

        save_translation_settings(
            &conn,
            &TranslationSettings {
                enabled: true,
                ..Default::default()
            },
        )
        .unwrap();

        assert_eq!(search_titles(&conn, "all", "利率"), vec!["Rate decision"]);
        assert_eq!(search_titles(&conn, "all", "央行"), vec!["Rate decision"]);
        assert_eq!(search_titles(&conn, "all", "利率 央行"), vec!["Rate decision"]);
    }

    #[test]
    fn search_is_above_the_unread_filter_and_finds_read_entries() {
        let conn = open_memory().unwrap();
        let f = insert_feed(&conn, "a");
        let id = insert_search_entry(
            &conn,
            f,
            "g1",
            "Already read needle",
            "",
            None,
            "<p>x</p>",
            Some("2026-01-01T00:00:00Z"),
        );
        insert_search_entry(
            &conn,
            f,
            "g2",
            "Unread needle",
            "",
            None,
            "<p>x</p>",
            Some("2026-01-02T00:00:00Z"),
        );
        set_read(&conn, id, true).unwrap();

        assert_eq!(
            search_titles(&conn, "unread", "needle"),
            vec!["Unread needle", "Already read needle"],
            "a search covers read entries even when the caller asks for the unread view"
        );
        assert_eq!(count_entries(&conn, "unread", search("needle")).unwrap(), 2);
        assert_eq!(count_entries(&conn, "all", search("needle")).unwrap(), 2);
    }

    #[test]
    fn search_pages_through_its_matches_with_no_gaps_or_repeats() {
        let conn = open_memory().unwrap();
        let f = insert_feed(&conn, "a");
        for i in 1..=7 {
            insert_search_entry(
                &conn,
                f,
                &format!("m{i}"),
                &format!("needle {i}"),
                "",
                None,
                "<p>x</p>",
                Some(&format!("2026-01-0{i}T00:00:00Z")),
            );
        }
        insert_search_entry(&conn, f, "other", "haystack", "", None, "<p>x</p>", Some("2026-01-04T00:00:00Z"));

        let expected: Vec<String> = search_titles(&conn, "all", "needle");
        assert_eq!(expected.len(), 7);

        let mut walked: Vec<String> = Vec::new();
        let mut cursor: Option<EntryCursor> = None;
        loop {
            let (rows, more) = page(&conn, "all", search("needle"), cursor.as_ref(), 3);
            assert!(rows.len() <= 3);
            let last = rows.last().map(cursor_of);
            walked.extend(rows.into_iter().map(|r| r.title));
            if !more {
                break;
            }
            cursor = last;
        }
        assert_eq!(walked, expected, "paging walks exactly the matching set, in order");
        assert_eq!(count_entries(&conn, "all", search("needle")).unwrap() as usize, walked.len());
    }

    #[test]
    fn search_feeds_matches_url_titles_and_site_url() {
        let conn = open_memory().unwrap();
        let id = insert_or_update_feed(
            &conn,
            "https://f.example/feed",
            "Original Name",
            Some("https://site.example/"),
            None,
        )
        .unwrap();
        set_feed_title(&conn, id, Some("Custom Display")).unwrap();

        let ids = |q: &str| -> Vec<i64> {
            search_feeds(&conn, q).unwrap().into_iter().map(|f| f.id).collect()
        };
        assert_eq!(ids("f.example"), vec![id], "matched by feed url");
        assert_eq!(ids("original"), vec![id], "matched by the feed's own title under a custom title");
        assert_eq!(ids("custom"), vec![id], "matched by the display title");
        assert_eq!(ids("site.example"), vec![id], "matched by the site url");
        assert!(ids("nomatchxyz").is_empty());
        assert_eq!(ids("f.example site.example").len(), 1, "terms are ANDed");
        assert!(ids("f.example nomatchxyz").is_empty());
    }

    #[test]
    fn full_text_override_is_returned_and_survives_refresh() {
        let conn = open_memory().unwrap();
        let f = insert_or_update_feed(&conn, "https://a.example/feed", "A", None, None).unwrap();
        insert_entry(
            &conn,
            f,
            "g1",
            "T",
            Some("https://a.example/1"),
            "<p>feed body</p>",
            Some("2026-01-01T00:00:00+00:00"),
        )
        .unwrap();

        assert_eq!(
            get_entry(&conn, 1).unwrap().unwrap().content_html,
            "<p>feed body</p>",
            "without a fetched full text the feed body is what the pane gets"
        );
        assert_eq!(
            entry_link(&conn, 1).unwrap(),
            Some(Some("https://a.example/1".into()))
        );
        assert_eq!(
            entry_link(&conn, 2).unwrap(),
            None,
            "an unknown entry is distinguished from one without a link"
        );

        set_entry_full_text(&conn, 1, "<p>full text one</p>").unwrap();
        assert_eq!(
            get_entry(&conn, 1).unwrap().unwrap().content_html,
            "<p>full text one</p>"
        );

        // A later refresh writes the feed's own body again; the override stays
        // what the reading pane displays.
        upsert_entry(
            &conn,
            f,
            "g1",
            "T",
            Some("https://a.example/1"),
            "<p>feed body two</p>",
            "feed excerpt",
            None,
            Some("2026-01-01T00:00:00+00:00"),
            None,
            None,
        )
        .unwrap();
        assert_eq!(
            conn.query_row("SELECT content_html FROM entries WHERE id = 1", [], |r| {
                r.get::<_, String>(0)
            })
            .unwrap(),
            "<p>feed body two</p>",
            "the refresh still updates the feed body"
        );
        assert_eq!(
            get_entry(&conn, 1).unwrap().unwrap().content_html,
            "<p>full text one</p>",
            "the fetched full text wins over the refreshed feed body"
        );

        // A second fetch replaces the previous full text.
        set_entry_full_text(&conn, 1, "<p>full text two</p>").unwrap();
        assert_eq!(
            get_entry(&conn, 1).unwrap().unwrap().content_html,
            "<p>full text two</p>"
        );

        // A placeholder upgraded by a later fetch keeps an override too: the
        // feed body fills content_html while full_text_html stays displayed.
        insert_entry(&conn, f, "g2", "Headline", Some("https://a.example/2"), "", None).unwrap();
        let placeholder = conn.query_row(
            "SELECT id FROM entries WHERE guid = 'g2'",
            [],
            |r| r.get::<_, i64>(0),
        )
        .unwrap();
        set_entry_full_text(&conn, placeholder, "<p>placeholder full</p>").unwrap();
        upsert_entry(
            &conn,
            f,
            "g2",
            "Headline",
            Some("https://a.example/2"),
            "<p>arrived body</p>",
            "arrived excerpt",
            None,
            None,
            None,
            None,
        )
        .unwrap();
        assert_eq!(
            get_entry(&conn, placeholder).unwrap().unwrap().content_html,
            "<p>placeholder full</p>",
            "a star placeholder keeps its fetched full text when the entry arrives"
        );

        assert!(
            set_entry_full_text(&conn, 999, "<p>x</p>").is_err(),
            "an unknown entry cannot be written"
        );
    }

    #[test]
    fn media_url_upgrade_repairs_full_text_and_leaves_null_alone() {
        let conn = open_memory().unwrap();
        let f = insert_or_update_feed(&conn, "https://a.example/feed", "A", None, None).unwrap();
        insert_entry(
            &conn,
            f,
            "g1",
            "T",
            None,
            "<p><img src=\"http://img.example/feed.jpg\"></p>",
            None,
        )
        .unwrap();
        insert_entry(&conn, f, "g2", "T2", None, "<p>plain</p>", None).unwrap();
        set_entry_full_text(
            &conn,
            2,
            "<p><img src=\"http://img.example/full.jpg\"></p>",
        )
        .unwrap();
        conn.execute(
            "DELETE FROM app_meta WHERE key = ?1",
            params![MEDIA_URLS_UPGRADED],
        )
        .unwrap();

        assert_eq!(upgrade_stored_media_urls(&conn).unwrap(), 2);

        let full: String = conn
            .query_row("SELECT full_text_html FROM entries WHERE id = 2", [], |r| r.get(0))
            .unwrap();
        assert!(full.contains("src=\"https://img.example/full.jpg\""), "{full}");
        let still_null: Option<String> = conn
            .query_row("SELECT full_text_html FROM entries WHERE id = 1", [], |r| r.get(0))
            .unwrap();
        assert_eq!(still_null, None, "a row without full text stays NULL, not empty");
    }

}
