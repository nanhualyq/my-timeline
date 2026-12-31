//! The sync document: what a reader's shared library state looks like outside
//! this installation, and how two copies of it merge back into one.
//!
//! Everything here except `project` and `apply` is a pure function over the
//! document. That is deliberate: order-independence and idempotence are the
//! properties the format exists for, and they are only testable while the merge
//! is separate from the database. A later change puts the same document on a
//! network transport without touching any of this.

use crate::db;
use crate::webdav;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;


/// The only format version this build writes or accepts. It is separate from
/// the application version so that changing the format is a deliberate act.
pub const DOC_VERSION: i64 = 1;

/// A folder as it is shared: identified by a generated uuid, never by a local
/// id, because the ids differ on every installation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FolderRecord {
    pub uuid: String,
    pub name: String,
    pub name_ctr: i64,
    /// The counter this folder was created at. A removal recorded at a higher
    /// counter supersedes it.
    pub sync_ctr: i64,
}

/// A subscription. Entry bodies, fetch times, and errors are deliberately
/// absent: every installation re-acquires those from the feed itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeedRecord {
    pub url: String,
    /// The reader's own title for the feed. A feed-provided title is never
    /// shared, because each installation derives it from its own fetch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_title: Option<String>,
    #[serde(default)]
    pub title_ctr: i64,
    /// The uuid of the folder the feed is filed under, when it is filed at all.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    #[serde(default)]
    pub folder_ctr: i64,
    /// The shortest gap allowed between two fetches of this feed. Shared, unlike
    /// when the feed was last fetched, which is each installation's own record.
    /// The `Option` is only about reading documents written before the field
    /// existed: this build's column is never empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_interval_minutes: Option<i64>,
    #[serde(default)]
    pub min_interval_ctr: i64,
    /// The feed's icon URL. Shared only when set by the user (icon_ctr > 0);
    /// automatic discoveries stay local and are re-derived on each installation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon_url: Option<String>,
    #[serde(default)]
    pub icon_ctr: i64,
    /// Whether fetching this feed is paused. Absent in documents written before
    /// the field existed; the counter orders the choice like the interval.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_paused: Option<bool>,
    #[serde(default)]
    pub is_paused_ctr: i64,
    /// The most entries one fetch may take from the front of the feed, or
    /// absent/None for no limit. Absent in older documents, which had no cap.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_entries_per_fetch: Option<i64>,
    #[serde(default)]
    pub max_entries_per_fetch_ctr: i64,
    pub sync_ctr: i64,
}

/// One entry's shared intent. An absent `read` or `star` means the value was
/// never set, which is what makes an explicit "false" — marking unread or
/// removing a star — survivable, instead of being reinstated by the other side.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarkRecord {
    pub feed: String,
    pub guid: String,
    /// The entry's ordering day, used to bound read marks.
    pub day: String,
    /// The starred entry's headline and link, carried so a star can be shown
    /// before — or without — its entry arriving. Absent in older documents
    /// and on marks that never carried a star.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read: Option<bool>,
    #[serde(default)]
    pub read_ctr: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub star: Option<bool>,
    #[serde(default)]
    pub star_ctr: i64,
}

/// A remembered removal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TombstoneRecord {
    /// `db::TOMBSTONE_FEED` or `db::TOMBSTONE_FOLDER`.
    pub kind: String,
    /// The feed URL, or the folder uuid.
    pub key: String,
    pub ctr: i64,
    pub day: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Document {
    pub doc_version: i64,
    /// The calendar day before which read marks are not shared. Stored in the
    /// document rather than derived from a clock, so two installations always
    /// agree on the window they are applying.
    pub read_horizon_day: String,
    #[serde(default)]
    pub folders: Vec<FolderRecord>,
    #[serde(default)]
    pub feeds: Vec<FeedRecord>,
    #[serde(default)]
    pub marks: Vec<MarkRecord>,
    #[serde(default)]
    pub tombstones: Vec<TombstoneRecord>,
    /// Reserved for reader settings, which this build neither writes nor reads.
    /// Absent means "none", so an older document needs no version bump.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settings: Option<serde_json::Value>,
}

/// What an export produced.
#[derive(Debug, Clone, Serialize)]
pub struct ExportOutcome {
    pub text: String,
    pub feeds_exported: i64,
    pub folders_exported: i64,
    pub marks_exported: i64,
}

/// What an import applied. Every figure counts actual changes, so importing the
/// same document twice reports zero the second time.
#[derive(Debug, Clone, Default, Serialize)]
pub struct ImportSummary {
    pub folders_added: i64,
    pub folders_changed: i64,
    pub folders_removed: i64,
    pub feeds_added: i64,
    pub feeds_changed: i64,
    pub feeds_removed: i64,
    pub stars_applied: i64,
    pub read_marks_applied: i64,
    /// Marks kept for entries this installation has not fetched yet.
    pub marks_recorded_for_later: i64,
}

// --- Merging -------------------------------------------------------------

/// Combine two documents into one that represents the union of both.
///
/// Order-independent and idempotent by construction: every field is resolved
/// by the same symmetric rule, and re-merging a document with itself reproduces
/// it. The result is sorted, so two installations that merged the same inputs
/// produce byte-identical documents.
#[allow(dead_code)]
pub fn merge(a: &Document, b: &Document) -> Document {
    let mut folders: BTreeMap<String, FolderRecord> = BTreeMap::new();
    for record in a.folders.iter().chain(b.folders.iter()) {
        folders
            .entry(record.uuid.clone())
            .and_modify(|current| {
                let (name, name_ctr) = db::pick_field(
                    (Some(current.name.clone()), current.name_ctr),
                    (Some(record.name.clone()), record.name_ctr),
                );
                current.name = name.unwrap_or_default();
                current.name_ctr = name_ctr;
                current.sync_ctr = current.sync_ctr.max(record.sync_ctr);
            })
            .or_insert_with(|| record.clone());
    }

    let mut feeds: BTreeMap<String, FeedRecord> = BTreeMap::new();
    for record in a.feeds.iter().chain(b.feeds.iter()) {
        feeds
            .entry(record.url.clone())
            .and_modify(|current| {
                let (title, title_ctr) = db::pick_field(
                    (current.custom_title.clone(), current.title_ctr),
                    (record.custom_title.clone(), record.title_ctr),
                );
                let (folder, folder_ctr) = db::pick_field(
                    (current.folder.clone(), current.folder_ctr),
                    (record.folder.clone(), record.folder_ctr),
                );
                let (interval, interval_ctr) = db::pick_field(
                    (current.min_interval_minutes, current.min_interval_ctr),
                    (record.min_interval_minutes, record.min_interval_ctr),
                );
                let (paused, paused_ctr) = db::pick_field(
                    (current.is_paused, current.is_paused_ctr),
                    (record.is_paused, record.is_paused_ctr),
                );
                let (max_entries, max_entries_ctr) = db::pick_field(
                    (current.max_entries_per_fetch, current.max_entries_per_fetch_ctr),
                    (record.max_entries_per_fetch, record.max_entries_per_fetch_ctr),
                );
                current.custom_title = title;
                current.title_ctr = title_ctr;
                current.folder = folder;
                current.folder_ctr = folder_ctr;
                current.min_interval_minutes = interval;
                current.min_interval_ctr = interval_ctr;
                current.is_paused = paused;
                current.is_paused_ctr = paused_ctr;
                current.max_entries_per_fetch = max_entries;
                current.max_entries_per_fetch_ctr = max_entries_ctr;
                current.sync_ctr = current.sync_ctr.max(record.sync_ctr);
            })
            .or_insert_with(|| record.clone());
    }

    let mut marks: BTreeMap<(String, String), MarkRecord> = BTreeMap::new();
    for record in a.marks.iter().chain(b.marks.iter()) {
        marks
            .entry((record.feed.clone(), record.guid.clone()))
            .and_modify(|current| {
                let (read, read_ctr) = db::pick_field(
                    (current.read, current.read_ctr),
                    (record.read, record.read_ctr),
                );
                let (star, star_ctr) = db::pick_field(
                    (current.star, current.star_ctr),
                    (record.star, record.star_ctr),
                );
                // The headline and link are descriptive: a value present on
                // either side survives against an absent one regardless of
                // counters, and two present ones resolve by the mark's
                // recorded order — the star's counter, since they carry none
                // of their own.
                let (title, _) = db::pick_field(
                    (current.title.clone(), current.star_ctr),
                    (record.title.clone(), record.star_ctr),
                );
                let (link, _) = db::pick_field(
                    (current.link.clone(), current.star_ctr),
                    (record.link.clone(), record.star_ctr),
                );
                current.read = read;
                current.read_ctr = read_ctr;
                current.star = star;
                current.star_ctr = star_ctr;
                current.title = title;
                current.link = link;
                // The later of the two days keeps a mark inside the window for
                // as long as either side believes it is.
                current.day = current.day.clone().max(record.day.clone());
            })
            .or_insert_with(|| record.clone());
    }

    let mut tombstones: BTreeMap<(String, String), TombstoneRecord> = BTreeMap::new();
    for record in a.tombstones.iter().chain(b.tombstones.iter()) {
        tombstones
            .entry((record.kind.clone(), record.key.clone()))
            .and_modify(|current| {
                current.ctr = current.ctr.max(record.ctr);
                current.day = current.day.clone().max(record.day.clone());
            })
            .or_insert_with(|| record.clone());
    }

    let feed_removals: BTreeMap<&String, i64> = tombstones
        .values()
        .filter(|t| t.kind == db::TOMBSTONE_FEED)
        .map(|t| (&t.key, t.ctr))
        .collect();
    let folder_removals: BTreeMap<&String, i64> = tombstones
        .values()
        .filter(|t| t.kind == db::TOMBSTONE_FOLDER)
        .map(|t| (&t.key, t.ctr))
        .collect();

    // A removal outranks anything created before it. The record stays only when
    // it was created afterwards — that is, when the reader added it again.
    feeds.retain(|url, record| match feed_removals.get(url) {
        Some(removed_at) => record.sync_ctr > *removed_at,
        None => true,
    });
    folders.retain(|uuid, record| match folder_removals.get(uuid) {
        Some(removed_at) => record.sync_ctr > *removed_at,
        None => true,
    });

    Document {
        doc_version: a.doc_version.max(b.doc_version),
        read_horizon_day: a.read_horizon_day.clone().max(b.read_horizon_day.clone()),
        folders: folders.into_values().collect(),
        feeds: feeds.into_values().collect(),
        marks: marks.into_values().collect(),
        tombstones: tombstones.into_values().collect(),
        settings: a.settings.clone().or_else(|| b.settings.clone()),
    }
}

/// Whether a record created at `sync_ctr` survives a removal recorded at
/// `removed_at` (0 meaning "no removal").
pub fn survives_removal(sync_ctr: i64, removed_at: i64) -> bool {
    removed_at == 0 || sync_ctr > removed_at
}

// --- Database bridge -----------------------------------------------------

/// Read the local library as a document. The read window is advanced and the
/// ledger and tombstones are pruned first, so the result is what this
/// installation currently believes, not everything it ever recorded.
pub fn project(conn: &Connection) -> Result<Document, String> {
    let horizon = db::advance_read_horizon(conn, None).map_err(|e| e.to_string())?;
    db::prune_marks(conn, &horizon).map_err(|e| e.to_string())?;
    db::prune_tombstones(conn).map_err(|e| e.to_string())?;

    let folders = {
        let mut stmt = conn
            .prepare("SELECT uuid, name, name_ctr, sync_ctr FROM folders ORDER BY uuid")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                Ok(FolderRecord {
                    uuid: r.get(0)?,
                    name: r.get(1)?,
                    name_ctr: r.get(2)?,
                    sync_ctr: r.get(3)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?
    };

    let feeds = {
        // The folder is referenced by uuid so the document survives a copy.
        let mut stmt = conn
            .prepare(
                "SELECT f.url, f.custom_title, f.custom_title_ctr, fo.uuid, f.folder_ctr, f.sync_ctr,
                        f.min_interval_minutes, f.min_interval_ctr,
                        f.icon_url, f.icon_ctr,
                        f.is_paused, f.is_paused_ctr,
                        f.max_entries_per_fetch, f.max_entries_per_fetch_ctr
                 FROM feeds f LEFT JOIN folders fo ON fo.id = f.folder_id
                 ORDER BY f.url",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                Ok(FeedRecord {
                    url: r.get(0)?,
                    custom_title: r.get(1)?,
                    title_ctr: r.get(2)?,
                    folder: r.get(3)?,
                    folder_ctr: r.get(4)?,
                    sync_ctr: r.get(5)?,
                    min_interval_minutes: r.get(6)?,
                    min_interval_ctr: r.get(7)?,
                    icon_url: r.get(8)?,
                    icon_ctr: r.get(9)?,
                    is_paused: Some(r.get::<_, i64>(10)? != 0),
                    is_paused_ctr: r.get(11)?,
                    max_entries_per_fetch: r.get(12)?,
                    max_entries_per_fetch_ctr: r.get(13)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?
    };

    // Marks older than the window are not shared, whether or not they survived
    // pruning above (a starred row keeps its read state, and stays).
    let marks = db::marks_all(conn)
        .map_err(|e| e.to_string())?
        .into_iter()
        .filter(|m| m.day >= horizon || m.star.is_some())
        .map(|m| MarkRecord {
            feed: m.feed_url,
            guid: m.guid,
            day: m.day,
            title: m.title,
            link: m.link,
            read: m.read,
            read_ctr: m.read_ctr,
            star: m.star,
            star_ctr: m.star_ctr,
        })
        .collect();

    let tombstones = db::tombstones_all(conn)
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|t| TombstoneRecord {
            kind: t.kind,
            key: t.key,
            ctr: t.ctr,
            day: t.day,
        })
        .collect();

    Ok(Document {
        doc_version: DOC_VERSION,
        read_horizon_day: horizon,
        folders,
        feeds,
        marks,
        tombstones,
        settings: None,
    })
}

/// Render the current shared state as document text.
pub fn export(conn: &Connection) -> Result<ExportOutcome, String> {
    let document = project(conn)?;
    let text = render(&document)?;
    Ok(ExportOutcome {
        text,
        feeds_exported: document.feeds.len() as i64,
        folders_exported: document.folders.len() as i64,
        marks_exported: document.marks.len() as i64,
    })
}

/// Parse and merge a document into the local library.
///
/// Everything is validated before the first write, so an unreadable document or
/// one from another format version leaves the library untouched.
pub fn import(conn: &Connection, text: &str) -> Result<ImportSummary, String> {
    let document: Document = serde_json::from_str(text)
        .map_err(|e| format!("not a sync document: {e}"))?;
    if document.doc_version != DOC_VERSION {
        return Err(format!(
            "unsupported sync document version {}; this build supports {}",
            document.doc_version, DOC_VERSION
        ));
    }
    apply(conn, &document)
}

/// The highest ordering value the document mentions.
fn highest_counter(document: &Document) -> i64 {
    document
        .folders
        .iter()
        .flat_map(|f| [f.name_ctr, f.sync_ctr])
        .chain(
            document
                .feeds
                .iter()
                .flat_map(|f| {
                    [
                        f.title_ctr,
                        f.folder_ctr,
                        f.min_interval_ctr,
                        f.icon_ctr,
                        f.is_paused_ctr,
                        f.max_entries_per_fetch_ctr,
                        f.sync_ctr,
                    ]
                }),
        )
        .chain(
            document
                .marks
                .iter()
                .flat_map(|m| [m.read_ctr, m.star_ctr]),
        )
        .chain(document.tombstones.iter().map(|t| t.ctr))
        .max()
        .unwrap_or(0)
}

fn apply(conn: &Connection, document: &Document) -> Result<ImportSummary, String> {
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    let mut summary = ImportSummary::default();

    // From here on, any local edit outranks everything the document contains.
    db::raise_counter(&tx, highest_counter(document)).map_err(|e| e.to_string())?;

    // The window the document was written with, advanced by at most a day so a
    // skewed clock on the writing side cannot throw away current marks here.
    let horizon = db::advance_read_horizon(&tx, Some(&document.read_horizon_day))
        .map_err(|e| e.to_string())?;
    db::prune_marks(&tx, &horizon).map_err(|e| e.to_string())?;

    // Removals first: nothing superseded by a removal should be created.
    for removal in &document.tombstones {
        db::raise_tombstone(&tx, &removal.kind, &removal.key, removal.ctr, &removal.day)
            .map_err(|e| e.to_string())?;
        match removal.kind.as_str() {
            db::TOMBSTONE_FEED => {
                summary.feeds_removed += tx
                    .execute(
                        "DELETE FROM feeds WHERE url = ?1 AND sync_ctr <= ?2",
                        params![removal.key, removal.ctr],
                    )
                    .map_err(|e| e.to_string())? as i64;
            }
            db::TOMBSTONE_FOLDER => {
                // Its feeds move to uncategorized, exactly as a local delete
                // would leave them.
                tx.execute(
                    "UPDATE feeds SET folder_id = NULL WHERE folder_id IN
                       (SELECT id FROM folders WHERE uuid = ?1 AND sync_ctr <= ?2)",
                    params![removal.key, removal.ctr],
                )
                .map_err(|e| e.to_string())?;
                summary.folders_removed += tx
                    .execute(
                        "DELETE FROM folders WHERE uuid = ?1 AND sync_ctr <= ?2",
                        params![removal.key, removal.ctr],
                    )
                    .map_err(|e| e.to_string())? as i64;
            }
            _ => {}
        }
    }

    for folder in &document.folders {
        let removed_at = db::tombstone_ctr(&tx, db::TOMBSTONE_FOLDER, &folder.uuid)
            .map_err(|e| e.to_string())?;
        if !survives_removal(folder.sync_ctr, removed_at) {
            continue;
        }
        let existing: Option<(i64, String, i64)> = tx
            .query_row(
                "SELECT id, name, name_ctr FROM folders WHERE uuid = ?1",
                params![folder.uuid],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        match existing {
            None => {
                tx.execute(
                    "INSERT INTO folders (uuid, name, name_ctr, sync_ctr)
                     VALUES (?1, ?2, ?3, ?4)",
                    params![folder.uuid, folder.name, folder.name_ctr, folder.sync_ctr],
                )
                .map_err(|e| e.to_string())?;
                summary.folders_added += 1;
            }
            Some((id, name, name_ctr)) => {
                if folder.name_ctr > name_ctr && folder.name != name {
                    tx.execute(
                        "UPDATE folders SET name = ?1, name_ctr = ?2 WHERE id = ?3",
                        params![folder.name, folder.name_ctr, id],
                    )
                    .map_err(|e| e.to_string())?;
                    summary.folders_changed += 1;
                }
            }
        }
    }

    for feed in &document.feeds {
        let removed_at =
            db::tombstone_ctr(&tx, db::TOMBSTONE_FEED, &feed.url).map_err(|e| e.to_string())?;
        if !survives_removal(feed.sync_ctr, removed_at) {
            continue;
        }
        let folder_id: Option<i64> = match &feed.folder {
            Some(uuid) => tx
                .query_row(
                    "SELECT id FROM folders WHERE uuid = ?1",
                    params![uuid],
                    |r| r.get(0),
                )
                .optional()
                .map_err(|e| e.to_string())?,
            None => None,
        };
        let existing: Option<(
            i64,
            Option<String>,
            i64,
            i64,
            i64,
            Option<String>,
            i64,
            i64,
            i64,
        )> = tx
            .query_row(
                "SELECT id, custom_title, custom_title_ctr, folder_ctr, min_interval_ctr, icon_url, icon_ctr,
                        is_paused_ctr, max_entries_per_fetch_ctr
                 FROM feeds WHERE url = ?1",
                params![feed.url],
                |r| Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                    r.get(8)?,
                )),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        // A document written before the interval existed carries none; the
        // default keeps a feed this installation has never seen from having no
        // interval at all, which no feed in this build can have.
        let interval = feed
            .min_interval_minutes
            .unwrap_or(db::DEFAULT_MIN_INTERVAL_MINUTES);
        let paused = feed.is_paused.unwrap_or(false);
        let max_entries = feed.max_entries_per_fetch.filter(|n| *n >= 1);
        match existing {
            None => {
                // The feed-provided title is unknown until this installation
                // fetches it; the URL is a truthful stand-in until then.
                let title = feed.custom_title.clone().unwrap_or_else(|| feed.url.clone());
                tx.execute(
                    "INSERT INTO feeds
                       (url, title, custom_title, custom_title_ctr, folder_id, folder_ctr, sync_ctr,
                        min_interval_minutes, min_interval_ctr, icon_url, icon_ctr,
                        is_paused, is_paused_ctr, max_entries_per_fetch, max_entries_per_fetch_ctr)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
                    params![
                        feed.url,
                        title,
                        feed.custom_title,
                        feed.title_ctr,
                        folder_id,
                        feed.folder_ctr,
                        feed.sync_ctr,
                        interval,
                        feed.min_interval_ctr,
                        feed.icon_url,
                        feed.icon_ctr,
                        paused as i64,
                        feed.is_paused_ctr,
                        max_entries,
                        feed.max_entries_per_fetch_ctr
                    ],
                )
                .map_err(|e| e.to_string())?;
                summary.feeds_added += 1;
            }
            Some((id, _custom_title, title_ctr, folder_ctr, interval_ctr, _existing_icon_url, existing_icon_ctr, paused_ctr, max_entries_ctr)) => {
                let mut changed = false;
                if feed.title_ctr > title_ctr {
                    tx.execute(
                        "UPDATE feeds SET custom_title = ?1, custom_title_ctr = ?2 WHERE id = ?3",
                        params![feed.custom_title, feed.title_ctr, id],
                    )
                    .map_err(|e| e.to_string())?;
                    changed = true;
                }
                if feed.folder_ctr > folder_ctr && feed.folder.is_some() {
                    tx.execute(
                        "UPDATE feeds SET folder_id = ?1, folder_ctr = ?2 WHERE id = ?3",
                        params![folder_id, feed.folder_ctr, id],
                    )
                    .map_err(|e| e.to_string())?;
                    changed = true;
                }
                if feed.min_interval_ctr > interval_ctr {
                    tx.execute(
                        "UPDATE feeds SET min_interval_minutes = ?1, min_interval_ctr = ?2 WHERE id = ?3",
                        params![interval, feed.min_interval_ctr, id],
                    )
                    .map_err(|e| e.to_string())?;
                    changed = true;
                }
                // A user-set icon outranks automatic discovery; a NULL with a
                // higher counter clears it. Mirroring custom_title's rule.
                if feed.icon_ctr > existing_icon_ctr {
                    tx.execute(
                        "UPDATE feeds SET icon_url = ?1, icon_ctr = ?2 WHERE id = ?3",
                        params![feed.icon_url, feed.icon_ctr, id],
                    )
                    .map_err(|e| e.to_string())?;
                    changed = true;
                }
                if feed.is_paused_ctr > paused_ctr {
                    tx.execute(
                        "UPDATE feeds SET is_paused = ?1, is_paused_ctr = ?2 WHERE id = ?3",
                        params![paused as i64, feed.is_paused_ctr, id],
                    )
                    .map_err(|e| e.to_string())?;
                    changed = true;
                }
                if feed.max_entries_per_fetch_ctr > max_entries_ctr {
                    tx.execute(
                        "UPDATE feeds SET max_entries_per_fetch = ?1, max_entries_per_fetch_ctr = ?2 WHERE id = ?3",
                        params![max_entries, feed.max_entries_per_fetch_ctr, id],
                    )
                    .map_err(|e| e.to_string())?;
                    changed = true;
                }
                if changed {
                    summary.feeds_changed += 1;
                }
            }
        }
    }

    let mut changed_marks: Vec<&MarkRecord> = Vec::new();
    for mark in &document.marks {
        let mut changed = false;
        if mark.read_ctr > 0 {
            changed |= db::write_mark_read(
                &tx, &mark.feed, &mark.guid, &mark.day, mark.read, mark.read_ctr,
            )
            .map_err(|e| e.to_string())?;
        }
        if mark.star_ctr > 0 {
            changed |= db::write_mark_star(
                &tx,
                &mark.feed,
                &mark.guid,
                &mark.day,
                mark.star,
                mark.star_ctr,
                mark.title.as_deref(),
                mark.link.as_deref(),
            )
            .map_err(|e| e.to_string())?;
        }
        if changed {
            changed_marks.push(mark);
        }
    }

    // A star whose entry is absent becomes a placeholder right here, carrying
    // the headline and link the mark brought, so the star is visible without
    // waiting for a fetch that may never return the entry.
    db::materialize_waiting_stars(&tx).map_err(|e| e.to_string())?;

    for mark in changed_marks {
        // Whether the mark landed on an entry — or on the placeholder just
        // materialized for it — decides how the reader is told about it.
        let present: bool = tx
            .query_row(
                "SELECT 1 FROM entries e JOIN feeds f ON f.id = e.feed_id
                 WHERE f.url = ?1 AND e.guid = ?2",
                params![mark.feed, mark.guid],
                |_| Ok(()),
            )
            .optional()
            .map_err(|e| e.to_string())?
            .is_some();
        if present {
            if mark.read_ctr > 0 {
                summary.read_marks_applied += 1;
            }
            if mark.star_ctr > 0 {
                summary.stars_applied += 1;
            }
        } else {
            summary.marks_recorded_for_later += 1;
        }
    }

    db::apply_marks_to_entries(&tx, None).map_err(|e| e.to_string())?;

    // The library changed, so record the change as one. A local edit made after
    // this import still outranks everything that came in, and a document
    // imported from a file — which never passes through a sync cycle — leaves
    // "the server has not seen this" standing instead of vanishing with the
    // session. A sync cycle reads its baseline after this point, so importing
    // from the server never looks like an unsent local change.
    if !nothing_applied(&summary) {
        db::next_counter(&tx).map_err(|e| e.to_string())?;
    }

    tx.commit().map_err(|e| e.to_string())?;
    Ok(summary)
}

// --- Keeping the document on a WebDAV collection -------------------------
//
// The cycle is: read (conditionally), merge into the library, render the merged
// state canonically, and write it back (conditionally). A rejected write means
// another installation wrote in between, so the cycle re-reads and re-merges
// instead of overwriting. Everything here is one function deep because a
// trigger must never be able to observe a half-finished sync.

/// Attempts at reading and writing before giving up. A rejection means someone
/// else wrote first; retrying converges, and three consecutive rejections mean
/// the two installations are fighting rather than racing.
pub const SYNC_ATTEMPTS: usize = 3;

/// How often a focus-driven sync may run. Kept in the backend: a frontend timer
/// would reset on every reload, which is exactly when it matters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncOutcome {
    /// Remote changes were applied and the merged document was written back.
    Synced,
    /// The document did not exist and this installation created it.
    Created,
    /// There was nothing to download, nothing to send, or both.
    NothingChanged,
    /// The cycle did not complete; `detail` says why.
    Failed,
}

/// What the reader is told about the last sync.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncStatus {
    /// RFC3339, so the dialog can say when rather than only what.
    pub ran_at: String,
    /// What happened to the document on the server. Deliberately separate from
    /// `applied`: a download-only sync leaves the document alone while changing
    /// the local library, and a local-only upload is the reverse.
    pub outcome: SyncOutcome,
    pub detail: String,
    /// Whether this sync changed the local library, so the view must refresh.
    /// Absent from statuses recorded by earlier builds, which then read as
    /// "nothing applied" and fall back to their `outcome`.
    #[serde(default)]
    pub applied: bool,
}

impl SyncStatus {
    /// A status for a cycle that applied nothing locally: every path before the
    /// merge, because nothing reached the library yet.
    fn now(outcome: SyncOutcome, detail: impl Into<String>) -> SyncStatus {
        SyncStatus::with_applied(outcome, detail, false)
    }

    /// A status from a point where the merge has already run, so the caller
    /// knows whether the library changed.
    fn with_applied(
        outcome: SyncOutcome,
        detail: impl Into<String>,
        applied: bool,
    ) -> SyncStatus {
        SyncStatus {
            ran_at: chrono::Utc::now().to_rfc3339(),
            outcome,
            detail: detail.into(),
            applied,
        }
    }
}

/// One canonical rendering. Export and the "is anything different" comparison
/// both go through here, so they cannot drift into two formats.
pub fn render(document: &Document) -> Result<String, String> {
    serde_json::to_string_pretty(document).map_err(|e| e.to_string())
}

/// A one-line account of what an import applied.
pub fn describe_summary(summary: &ImportSummary) -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut push = |count: i64, noun: &str| {
        if count > 0 {
            parts.push(format!("{count} {noun}"));
        }
    };
    push(summary.feeds_added, "feed(s) added");
    push(summary.feeds_changed, "feed(s) updated");
    push(summary.feeds_removed, "feed(s) removed");
    push(summary.folders_added, "folder(s) added");
    push(summary.folders_changed, "folder(s) renamed");
    push(summary.folders_removed, "folder(s) removed");
    push(summary.stars_applied, "star(s)");
    push(summary.read_marks_applied, "read mark(s)");
    push(summary.marks_recorded_for_later, "mark(s) waiting for their feed");
    if parts.is_empty() {
        "no changes to apply".to_string()
    } else {
        parts.join(", ")
    }
}

/// Owns the "only one sync at a time" rule. Held by the application, so a
/// startup sync and a focus event cannot interleave.
pub struct SyncEngine {
    running: std::sync::atomic::AtomicBool,
}

impl Default for SyncEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl SyncEngine {
    pub fn new() -> SyncEngine {
        SyncEngine {
            running: std::sync::atomic::AtomicBool::new(false),
        }
    }

    /// Run a sync, or explain why none ran.
    ///
    /// A connection that is not configured is an error rather than a status:
    /// nothing was attempted, and the reader needs to fill the form in. Every
    /// other outcome — including failure — is a status, because a status is
    /// what the reader is shown afterwards.
    ///
    /// There is no throttle and no queued trigger: the only reason to run is
    /// that the reader asked, so asking again right after a sync runs again.
    /// The one thing that is refused is a second cycle while one is in flight.
    pub async fn sync(
        self: &std::sync::Arc<Self>,
        conn: &crate::reader::SharedConn,
    ) -> Result<SyncStatus, String> {
        let config = {
            let guard = conn.lock().map_err(|e| e.to_string())?;
            db::load_sync_config(&guard).map_err(|e| e.to_string())?
        };
        let Some(config) = config.filter(db::SyncConfig::is_configured) else {
            return Err("the WebDAV connection is not configured".into());
        };
        let target = webdav::Target::from_config(&config)?;

        if !self.enter() {
            // Dropped rather than queued: the running cycle will report its own
            // outcome, and a queue of activations would only repeat it.
            return Ok(self.previous(conn, &target)?.unwrap_or_else(|| {
                SyncStatus::now(SyncOutcome::NothingChanged, "a sync is already running")
            }));
        }
        let status = cycle(conn, &target).await;
        self.leave();
        self.record(conn, &target, &status)?;
        Ok(status)
    }

    fn enter(&self) -> bool {
        self.running
            .compare_exchange(
                false,
                true,
                std::sync::atomic::Ordering::AcqRel,
                std::sync::atomic::Ordering::Acquire,
            )
            .is_ok()
    }

    fn leave(&self) {
        self.running
            .store(false, std::sync::atomic::Ordering::Release);
    }

    fn previous(
        &self,
        conn: &crate::reader::SharedConn,
        target: &webdav::Target,
    ) -> Result<Option<SyncStatus>, String> {
        let guard = conn.lock().map_err(|e| e.to_string())?;
        let stored = db::remote_status_json(&guard, &target.document_url)
            .map_err(|e| e.to_string())?;
        Ok(stored.and_then(|json| serde_json::from_str(&json).ok()))
    }

    fn record(
        &self,
        conn: &crate::reader::SharedConn,
        target: &webdav::Target,
        status: &SyncStatus,
    ) -> Result<(), String> {
        let json = serde_json::to_string(status).map_err(|e| e.to_string())?;
        let guard = conn.lock().map_err(|e| e.to_string())?;
        db::set_remote_status_json(&guard, &target.document_url, &json)
            .map_err(|e| e.to_string())
    }
}

/// One read / merge / write cycle. Never panics on a transport problem: every
/// failure comes back as a `Failed` status carrying the reason.
///
/// A `304` means the *server* has nothing new — it does not mean the cycle is
/// over, because the local library may have changes the server has never seen.
/// The two sides are judged separately.
async fn cycle(conn: &crate::reader::SharedConn, target: &webdav::Target) -> SyncStatus {
    let key = target.document_url.as_str();
    let (mut known_etag, uploaded) = {
        let guard = match conn.lock() {
            Ok(guard) => guard,
            Err(e) => return SyncStatus::now(SyncOutcome::Failed, e.to_string()),
        };
        let etag = match db::remote_etag(&guard, key) {
            Ok(etag) => etag,
            Err(e) => return SyncStatus::now(SyncOutcome::Failed, e.to_string()),
        };
        let uploaded = match db::remote_uploaded_fingerprint(&guard, key) {
            Ok(uploaded) => uploaded,
            Err(e) => return SyncStatus::now(SyncOutcome::Failed, e.to_string()),
        };
        (etag, uploaded)
    };

    let mut attempt = 0;
    // Carried across attempts: a rejected write re-reads and re-merges, and by
    // then the first attempt's import reports no changes of its own, so the
    // library change would otherwise be forgotten.
    let mut applied = false;
    loop {
        attempt += 1;
        let fetched = match webdav::get_document(target, known_etag.as_deref()).await {
            Ok(fetched) => fetched,
            Err(e) => return SyncStatus::now(SyncOutcome::Failed, e),
        };

        let (remote, etag, creating) = match fetched {
            // Nothing to download; the library still gets compared below.
            webdav::GetOutcome::NotModified => (None, known_etag.clone(), false),
            webdav::GetOutcome::Missing => (None, None, true),
            webdav::GetOutcome::Fetched { text, etag } => (Some(text), etag, false),
        };

        // Merge into the library, then render what the library now holds: the
        // canonical form of the union is what gets uploaded.
        //
        // The counter is read here, with the same lock that renders the text, so
        // the baseline records what the upload actually saw. Reading it earlier
        // would count the merge's own `raise_counter` as a pending edit; reading
        // it later, after the write, would swallow an edit that arrived while the
        // upload was in flight and call a download that missed it clean.
        let (merged, summary, baseline) = {
            let guard = match conn.lock() {
                Ok(guard) => guard,
                Err(e) => return SyncStatus::with_applied(SyncOutcome::Failed, e.to_string(), applied),
            };
            let summary = match &remote {
                Some(text) => match import(&guard, text) {
                    Ok(summary) => summary,
                    Err(e) => return SyncStatus::with_applied(SyncOutcome::Failed, e, applied),
                },
                None => ImportSummary::default(),
            };
            let document = match project(&guard) {
                Ok(document) => document,
                Err(e) => return SyncStatus::with_applied(SyncOutcome::Failed, e, applied),
            };
            let baseline = match db::current_counter(&guard) {
                Ok(counter) => counter,
                Err(e) => return SyncStatus::with_applied(SyncOutcome::Failed, e.to_string(), applied),
            };
            match render(&document) {
                Ok(rendered) => (rendered, summary, baseline),
                Err(e) => return SyncStatus::with_applied(SyncOutcome::Failed, e, applied),
            }
        };
        applied |= !nothing_applied(&summary);

        // The server already holding this exact text is the same "nothing to
        // send" as having uploaded it a minute ago, so compare against both the
        // version just read and the fingerprint of the one last written.
        //
        // A server that has lost the document (creating) must never take the
        // short-circuit: reporting "nothing changed" while the server holds
        // nothing would leave the document unrecreated until the render next
        // differs. The comparison is about a server that demonstrably holds
        // our document.
        let unchanged = !creating
            && (Some(merged.as_str()) == remote.as_deref()
                || Some(db::fingerprint(&merged)) == uploaded);

        if unchanged {
            if let Err(e) = store_remote_state(conn, key, etag.as_deref(), &merged, baseline) {
                return SyncStatus::with_applied(SyncOutcome::Failed, e, applied);
            }
            // The document is untouched, but the library may not be: this is
            // the download-only case, and the caller must still refresh.
            return SyncStatus::with_applied(
                SyncOutcome::NothingChanged,
                detail_for(&summary, remote.is_some(), false),
                applied,
            );
        }

        let write = if creating {
            webdav::put_document(target, &merged, None).await
        } else {
            webdav::put_document(target, &merged, etag.as_deref()).await
        };

        match write {
            Ok(webdav::PutOutcome::Written { etag: new_etag }) => {
                if let Err(e) = store_remote_state(conn, key, new_etag.as_deref(), &merged, baseline) {
                    return SyncStatus::with_applied(SyncOutcome::Failed, e, applied);
                }
                let detail = detail_for(&summary, remote.is_some(), true);
                return if creating {
                    SyncStatus::with_applied(
                        SyncOutcome::Created,
                        format!("created the document; {detail}"),
                        applied,
                    )
                } else {
                    SyncStatus::with_applied(SyncOutcome::Synced, detail, applied)
                };
            }
            Ok(webdav::PutOutcome::PreconditionFailed) => {
                if attempt >= SYNC_ATTEMPTS {
                    return SyncStatus::with_applied(
                        SyncOutcome::Failed,
                        format!(
                            "the document kept changing on the server; gave up after {SYNC_ATTEMPTS} attempts"
                        ),
                        applied,
                    );
                }
                // Re-read from the version just read, so the next read returns
                // the body rather than another 304.
                known_etag = etag;
            }
            Err(e) => return SyncStatus::with_applied(SyncOutcome::Failed, e, applied),
        }
    }
}

/// Whether an import changed anything.
fn nothing_applied(summary: &ImportSummary) -> bool {
    summary.feeds_added == 0
        && summary.feeds_changed == 0
        && summary.feeds_removed == 0
        && summary.folders_added == 0
        && summary.folders_changed == 0
        && summary.folders_removed == 0
        && summary.stars_applied == 0
        && summary.read_marks_applied == 0
        && summary.marks_recorded_for_later == 0
}

/// What to say about a cycle: what came down, and whether anything went up.
fn detail_for(summary: &ImportSummary, downloaded: bool, uploaded: bool) -> String {
    match (nothing_applied(summary), downloaded, uploaded) {
        (true, _, false) => "no changes on either side".to_string(),
        (true, false, true) => "uploaded local changes".to_string(),
        (true, true, true) => "uploaded the merged document".to_string(),
        (false, _, true) => describe_summary(summary),
        (false, true, false) => describe_summary(summary),
        (false, false, false) => describe_summary(summary),
    }
}

/// Record what the server now holds, together with the library state that text
/// described. The baseline is only ever written from here, so a cycle that
/// fails before reaching this point leaves the previous claim standing.
fn store_remote_state(
    conn: &crate::reader::SharedConn,
    key: &str,
    etag: Option<&str>,
    text: &str,
    baseline: i64,
) -> Result<(), String> {
    let guard = conn.lock().map_err(|e| e.to_string())?;
    db::set_remote_etag(&guard, key, etag).map_err(|e| e.to_string())?;
    db::set_remote_baseline(&guard, key, Some(baseline)).map_err(|e| e.to_string())?;
    // The fingerprint, not the text: the stored comparison value stays 32
    // bytes no matter how large the document grows.
    db::set_remote_uploaded_fingerprint(&guard, key, Some(&db::fingerprint(text)))
        .map_err(|e| e.to_string())
}

/// The last sync's status for the configured connection, for the dialog to show
/// after a sync that ran before it was opened.
pub fn last_status(
    conn: &Connection,
    config: &db::SyncConfig,
) -> Result<Option<SyncStatus>, String> {
    if !config.is_configured() {
        return Ok(None);
    }
    let url = webdav::document_url(&config.url, &config.path)?;
    let stored = db::remote_status_json(conn, &url).map_err(|e| e.to_string())?;
    Ok(stored.and_then(|json| serde_json::from_str(&json).ok()))
}

/// Whether the local library holds changes the recorded document does not.
///
/// The baseline is the counter the successful cycle saw when it rendered the
/// text it uploaded, so anything the library did afterwards is pending —
/// including an edit made while that cycle was still uploading, which is the
/// conservative direction: it costs one redundant upload rather than a false
/// claim that the server already has everything.
///
/// A document with no baseline reads as pending. It cannot honestly claim the
/// server has these changes, and being wrong in that direction loses work.
pub fn pending(conn: &Connection, config: &db::SyncConfig) -> Result<bool, String> {
    if !config.is_configured() {
        return Ok(false);
    }
    let url = webdav::document_url(&config.url, &config.path)?;
    let baseline = db::remote_baseline(conn, &url).map_err(|e| e.to_string())?;
    let current = db::current_counter(conn).map_err(|e| e.to_string())?;
    Ok(match baseline {
        Some(baseline) => current > baseline,
        None => true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{self, EntryScope};
    use chrono::Utc;

    fn stamp_days_ago(days: i64) -> String {
        (Utc::now() - chrono::Duration::days(days)).to_rfc3339()
    }

    fn days_before(days: i64) -> String {
        (Utc::now() - chrono::Duration::days(days))
            .format("%Y-%m-%d")
            .to_string()
    }

    fn entry_id(conn: &Connection, guid: &str) -> i64 {
        conn.query_row(
            "SELECT id FROM entries WHERE guid = ?1",
            params![guid],
            |r| r.get(0),
        )
        .unwrap()
    }

    fn folder_id_for_uuid(conn: &Connection, uuid: &str) -> i64 {
        conn.query_row(
            "SELECT id FROM folders WHERE uuid = ?1",
            params![uuid],
            |r| r.get(0),
        )
        .unwrap()
    }

    /// A library with one feed, one recent entry, one star, one read mark, and
    /// one folder: enough state to exercise every record kind.
    fn seeded_library() -> Connection {
        let conn = db::open_memory().unwrap();
        let folder = db::create_folder(&conn, "Tech").unwrap();
        let feed = db::insert_or_update_feed(&conn, "https://a.example/feed", "A", None, None).unwrap();
        db::move_feed_to_folder(&conn, feed, Some(folder.id)).unwrap();
        db::upsert_entry(
            &conn,
            feed,
            "g1",
            "Headline",
            Some("https://a.example/1"),
            "<p>body text</p>",
            "body text",
            None,
            Some(&stamp_days_ago(0)),
            None,
            None,
        )
        .unwrap();
        let id = entry_id(&conn, "g1");
        db::set_starred(&conn, id, true).unwrap();
        db::set_read(&conn, id, true).unwrap();
        conn
    }

    fn parse(text: &str) -> Document {
        serde_json::from_str(text).unwrap()
    }

    // --- Removal rules ---------------------------------------------------

    #[test]
    fn a_record_survives_unless_a_removal_outranks_it() {
        assert!(survives_removal(1, 0), "no removal means it stays");
        assert!(survives_removal(5, 4), "created after the removal, it survives");
        assert!(!survives_removal(4, 4), "the same counter is not newer");
        assert!(!survives_removal(3, 9), "recorded later, the removal wins");
    }

    #[test]
    fn a_removal_is_not_undone_by_a_stale_document() {
        let conn = db::open_memory().unwrap();
        let feed = db::insert_or_update_feed(&conn, "https://a.example/feed", "A", None, None).unwrap();
        let stale = export(&conn).unwrap().text;
        db::delete_feed(&conn, feed).unwrap();
        let current = export(&conn).unwrap().text;

        let merged = merge(&parse(&current), &parse(&stale));
        assert!(merged.feeds.is_empty(), "the removal outranks the stale listing");

        import(&conn, &stale).unwrap();
        assert!(
            db::list_feeds(&conn).unwrap().is_empty(),
            "importing the stale copy does not resurrect the feed"
        );
    }

    #[test]
    fn a_feed_added_again_after_its_removal_survives_the_merge() {
        let conn = db::open_memory().unwrap();
        let first = db::insert_or_update_feed(&conn, "https://a.example/feed", "A", None, None).unwrap();
        db::delete_feed(&conn, first).unwrap();
        db::insert_or_update_feed(&conn, "https://a.example/feed", "A", None, None).unwrap();
        let current = export(&conn).unwrap().text;

        // A document written between the removal and the re-add.
        let stale = Document {
            doc_version: DOC_VERSION,
            read_horizon_day: days_before(7),
            folders: vec![],
            feeds: vec![],
            marks: vec![],
            tombstones: vec![TombstoneRecord {
                kind: db::TOMBSTONE_FEED.into(),
                key: "https://a.example/feed".into(),
                ctr: 2,
                day: days_before(1),
            }],
            settings: None,
        };
        let merged = merge(&parse(&current), &stale);
        assert_eq!(merged.feeds.len(), 1, "the newer re-add wins");
    }

    // --- Document shape --------------------------------------------------

    #[test]
    fn the_document_keys_by_copyable_identity_and_carries_no_content() {
        let conn = seeded_library();
        let outcome = export(&conn).unwrap();

        assert!(!outcome.text.contains("body text"), "entry content is not shared");

        let document = parse(&outcome.text);
        assert_eq!(document.doc_version, DOC_VERSION);
        assert_eq!(document.feeds.len(), 1);
        assert_eq!(document.feeds[0].url, "https://a.example/feed");
        let uuid = document.folders[0].uuid.clone();
        assert_eq!(
            document.feeds[0].folder.as_deref(),
            Some(uuid.as_str()),
            "a feed names its folder by uuid, not by a local id"
        );
        assert_eq!(document.marks.len(), 1);
        assert_eq!(document.marks[0].feed, "https://a.example/feed");
        assert_eq!(document.marks[0].guid, "g1");
        assert_eq!(document.marks[0].star, Some(true));
        assert_eq!(document.marks[0].read, Some(true));
        assert_eq!(
            document.marks[0].title.as_deref(),
            Some("Headline"),
            "a star carries its headline so it can be shown before its entry arrives"
        );
        assert_eq!(document.marks[0].link.as_deref(), Some("https://a.example/1"));
        assert_eq!(document.settings, None, "settings are reserved, not written");
    }

    #[test]
    fn a_document_round_trips_through_its_own_text() {
        let conn = seeded_library();
        let text = export(&conn).unwrap().text;
        let reparsed = parse(&text);
        assert_eq!(reparsed, project(&conn).unwrap());
        let again = serde_json::to_string(&reparsed).unwrap();
        assert_eq!(parse(&again), reparsed);
    }

    #[test]
    fn an_older_document_without_optional_sections_still_parses() {
        let document = parse(r#"{"doc_version": 1, "read_horizon_day": "2026-01-01"}"#);
        assert!(document.feeds.is_empty());
        assert!(document.marks.is_empty());
        assert!(document.tombstones.is_empty());
        assert_eq!(document.settings, None);
    }

    /// The X cookie is device-local: it lives in `app_meta`, which the document
    /// never reads, and `settings` is reserved. Pinned at the document rather
    /// than at the table, because carrying it there is what the settings
    /// specification forbids — another installation must not gain the ability
    /// to collect X by syncing with this one.
    #[test]
    fn a_stored_cookie_never_reaches_the_sync_document() {
        let conn = seeded_library();
        db::save_x_cookie(&conn, "auth_token=abc; ct0=xyz").unwrap();

        let text = export(&conn).unwrap().text;

        for secret in ["ct0", "auth_token", "x_cookie"] {
            assert!(!text.contains(secret), "{secret} leaked into: {text}");
        }
    }

    /// The natfrp access key is device-local for the same reason as the X
    /// cookie: another installation must not gain the ability to read the
    /// reader's SakuraFrp account by syncing with this one.
    #[test]
    fn a_stored_natfrp_token_never_reaches_the_sync_document() {
        let conn = seeded_library();
        db::save_natfrp_token(&conn, "wdnmdtoken666666").unwrap();

        let text = export(&conn).unwrap().text;

        for secret in ["wdnmdtoken666666", "natfrp_token"] {
            assert!(!text.contains(secret), "{secret} leaked into: {text}");
        }
    }

    // --- Merge properties ------------------------------------------------

    /// Small deterministic generator: the properties below need many document
    /// pairs, not realistic ones, and a dependency for that is not worth it.
    struct Rng(u64);

    impl Rng {
        fn below(&mut self, n: u64) -> u64 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (self.0 >> 33) % n.max(1)
        }
    }

    fn random_document(rng: &mut Rng) -> Document {
        let day = format!("2026-01-0{}", rng.below(9) + 1);
        let folders = (0..rng.below(3))
            .map(|i| FolderRecord {
                uuid: format!("f{i}"),
                name: format!("Folder {}", rng.below(2)),
                name_ctr: rng.below(4) as i64,
                sync_ctr: rng.below(3) as i64,
            })
            .collect();
        let feeds = (0..rng.below(4))
            .map(|i| FeedRecord {
                url: format!("https://f{i}.example/feed"),
                custom_title: if rng.below(2) == 0 {
                    Some(format!("Title {}", rng.below(2)))
                } else {
                    None
                },
                title_ctr: rng.below(4) as i64,
                folder: if rng.below(2) == 0 {
                    Some(format!("f{}", rng.below(3)))
                } else {
                    None
                },
                folder_ctr: rng.below(4) as i64,
                min_interval_minutes: if rng.below(2) == 0 {
                    Some(60 * (1 + rng.below(3)) as i64)
                } else {
                    None
                },
                min_interval_ctr: rng.below(4) as i64,
                icon_url: None,
                icon_ctr: 0,
                is_paused: if rng.below(2) == 0 {
                    Some(rng.below(2) == 0)
                } else {
                    None
                },
                is_paused_ctr: rng.below(4) as i64,
                max_entries_per_fetch: if rng.below(2) == 0 {
                    Some(1 + rng.below(50) as i64)
                } else {
                    None
                },
                max_entries_per_fetch_ctr: rng.below(4) as i64,
                sync_ctr: rng.below(3) as i64,
            })
            .collect();
        let marks = (0..rng.below(4))
            .map(|i| MarkRecord {
                feed: format!("https://f{}.example/feed", rng.below(4)),
                guid: format!("g{i}"),
                day: day.clone(),
                title: None,
                link: None,
                read: if rng.below(3) == 0 {
                    None
                } else {
                    Some(rng.below(2) == 0)
                },
                read_ctr: rng.below(4) as i64,
                star: if rng.below(3) == 0 {
                    None
                } else {
                    Some(rng.below(2) == 0)
                },
                star_ctr: rng.below(4) as i64,
            })
            .collect();
        let tombstones = (0..rng.below(2))
            .map(|i| TombstoneRecord {
                kind: if rng.below(2) == 0 {
                    db::TOMBSTONE_FEED.into()
                } else {
                    db::TOMBSTONE_FOLDER.into()
                },
                key: format!("k{i}"),
                ctr: rng.below(3) as i64,
                day: day.clone(),
            })
            .collect();
        Document {
            doc_version: DOC_VERSION,
            read_horizon_day: day,
            folders,
            feeds,
            marks,
            tombstones,
            settings: None,
        }
    }

    #[test]
    fn merging_is_order_independent_and_idempotent() {
        let mut rng = Rng(42);
        for _ in 0..300 {
            let a = random_document(&mut rng);
            let b = random_document(&mut rng);
            assert_eq!(
                merge(&a, &b),
                merge(&b, &a),
                "argument order must not change the result"
            );

            let ab = merge(&a, &b);
            assert_eq!(merge(&ab, &ab), ab, "a merged document is its own fixed point");
            assert_eq!(merge(&ab, &a), ab, "re-merging one input changes nothing");
            assert_eq!(merge(&ab, &b), ab, "re-merging the other input changes nothing");
        }
    }

    #[test]
    fn a_conflict_is_decided_by_the_recorded_order() {
        let conn = db::open_memory().unwrap();
        let feed = db::insert_or_update_feed(&conn, "https://a.example/feed", "A", None, None).unwrap();
        db::set_feed_title(&conn, feed, Some("Old name")).unwrap();
        let earlier = parse(&export(&conn).unwrap().text);

        db::set_feed_title(&conn, feed, Some("New name")).unwrap();
        let later = parse(&export(&conn).unwrap().text);

        let merged = merge(&earlier, &later);
        assert_eq!(merged.feeds[0].custom_title.as_deref(), Some("New name"));
        assert_eq!(merged.feeds[0].title_ctr, later.feeds[0].title_ctr);
    }

    #[test]
    fn clearing_a_field_can_win_over_a_set_value() {
        let conn = db::open_memory().unwrap();
        let feed = db::insert_or_update_feed(&conn, "https://a.example/feed", "A", None, None).unwrap();
        db::set_feed_title(&conn, feed, Some("Mine")).unwrap();
        let with_title = parse(&export(&conn).unwrap().text);

        db::set_feed_title(&conn, feed, None).unwrap();
        let cleared = parse(&export(&conn).unwrap().text);

        let merged = merge(&with_title, &cleared);
        assert_eq!(
            merged.feeds[0].custom_title, None,
            "clearing is an edit, not an absence"
        );
    }

    #[test]
    fn user_set_icon_url_is_shared_in_sync_document() {
        let conn = db::open_memory().unwrap();
        let feed = db::insert_or_update_feed(&conn, "https://a.example/feed", "A", None, None).unwrap();
        db::set_feed_icon(&conn, feed, Some("https://a.example/icon.png")).unwrap();

        let document = parse(&export(&conn).unwrap().text);
        assert_eq!(
            document.feeds[0].icon_url.as_deref(),
            Some("https://a.example/icon.png"),
            "exported document carries the user-set icon URL"
        );
        assert!(document.feeds[0].icon_ctr > 0, "user-set icon carries a counter");

        // Import into a fresh installation: the icon lands and is user-owned.
        let other = db::open_memory().unwrap();
        let summary = apply(&other, &document).unwrap();
        assert_eq!(summary.feeds_added, 1);

        let imported = db::list_feeds(&other).unwrap();
        assert_eq!(imported[0].icon_url.as_deref(), Some("https://a.example/icon.png"));
    }

    #[test]
    fn automatically_discovered_icon_is_not_exported() {
        let conn = db::open_memory().unwrap();
        let feed = db::insert_or_update_feed(&conn, "https://a.example/feed", "A", None, None).unwrap();
        // icon_url is NULL, icon_ctr is 0: nothing to export for the icon.
        let document = parse(&export(&conn).unwrap().text);
        assert_eq!(
            document.feeds[0].icon_url, None,
            "auto-discovered (null) icon is not exported"
        );
        assert_eq!(document.feeds[0].icon_ctr, 0);
    }

    #[test]
    fn clearing_icon_url_syncs_as_null() {
        let conn = db::open_memory().unwrap();
        let feed = db::insert_or_update_feed(&conn, "https://a.example/feed", "A", None, None).unwrap();
        db::set_feed_icon(&conn, feed, Some("https://a.example/icon.png")).unwrap();
        db::set_feed_icon(&conn, feed, None).unwrap();

        let document = parse(&export(&conn).unwrap().text);
        assert_eq!(document.feeds[0].icon_url, None, "cleared icon is exported as NULL");
        assert!(document.feeds[0].icon_ctr > 0, "clearing carries a counter");

        // Import into an installation that had the icon set: the clear wins.
        let other = db::open_memory().unwrap();
        let other_feed = db::insert_or_update_feed(&other, "https://a.example/feed", "A", None, None).unwrap();
        db::set_feed_icon(&other, other_feed, Some("https://a.example/old.png")).unwrap();
        let summary = apply(&other, &document).unwrap();
        assert_eq!(summary.feeds_changed, 1);

        let imported = db::list_feeds(&other).unwrap();
        assert_eq!(imported[0].icon_url, None, "imported clear removes the icon");
    }

    #[test]
    fn removing_a_star_can_win_over_a_set_star() {
        let conn = seeded_library();
        let starred = parse(&export(&conn).unwrap().text);
        let id = entry_id(&conn, "g1");
        db::set_starred(&conn, id, false).unwrap();
        let unstarred = parse(&export(&conn).unwrap().text);

        let merged = merge(&starred, &unstarred);
        assert_eq!(merged.marks[0].star, Some(false));
    }

    // --- Import ----------------------------------------------------------

    #[test]
    fn an_exported_document_reproduces_itself_in_an_empty_library() {
        let source = seeded_library();
        let first = export(&source).unwrap().text;

        let target = db::open_memory().unwrap();
        let summary = import(&target, &first).unwrap();
        assert_eq!(summary.folders_added, 1);
        assert_eq!(summary.feeds_added, 1);
        assert_eq!(summary.stars_applied, 1, "the star lands as a placeholder");
        assert_eq!(summary.read_marks_applied, 1, "so does its read state");
        assert_eq!(
            summary.marks_recorded_for_later, 0,
            "the placeholder makes the star visible without a fetch"
        );

        assert_eq!(
            export(&target).unwrap().text,
            first,
            "the same shared state comes back out"
        );
    }

    #[test]
    fn importing_the_same_document_twice_reports_no_further_changes() {
        let source = seeded_library();
        let text = export(&source).unwrap().text;
        let target = db::open_memory().unwrap();

        let first = import(&target, &text).unwrap();
        assert!(first.feeds_added > 0 && first.folders_added > 0);

        let second = import(&target, &text).unwrap();
        assert_eq!(second.folders_added, 0);
        assert_eq!(second.folders_changed, 0);
        assert_eq!(second.folders_removed, 0);
        assert_eq!(second.feeds_added, 0);
        assert_eq!(second.feeds_changed, 0);
        assert_eq!(second.feeds_removed, 0);
        assert_eq!(second.stars_applied, 0);
        assert_eq!(second.read_marks_applied, 0);
        assert_eq!(second.marks_recorded_for_later, 0);
    }

    #[test]
    fn an_unsupported_version_or_unreadable_text_changes_nothing() {
        let conn = seeded_library();
        let before = export(&conn).unwrap().text;

        let wrong_version =
            import(&conn, r#"{"doc_version": 99, "read_horizon_day": "2026-01-01"}"#).unwrap_err();
        assert!(wrong_version.contains("version 99"), "{wrong_version}");

        let garbage = import(&conn, "not a document").unwrap_err();
        assert!(garbage.contains("not a sync document"), "{garbage}");

        assert_eq!(export(&conn).unwrap().text, before, "the library is untouched");
    }

    #[test]
    fn imported_marks_apply_to_entries_that_already_exist() {
        let source = seeded_library();
        let text = export(&source).unwrap().text;

        // The same feed and entry, fetched independently and not yet starred.
        let target = db::open_memory().unwrap();
        let feed = db::insert_or_update_feed(&target, "https://a.example/feed", "A", None, None).unwrap();
        db::upsert_entry(
            &target,
            feed,
            "g1",
            "Headline",
            None,
            "<p>body text</p>",
            "body text",
            None,
            Some(&stamp_days_ago(0)),
            None,
            None,
        )
        .unwrap();

        let summary = import(&target, &text).unwrap();
        assert_eq!(summary.stars_applied, 1);
        assert_eq!(summary.read_marks_applied, 1);
        assert_eq!(summary.marks_recorded_for_later, 0);

        let id = entry_id(&target, "g1");
        let (read, starred): (i64, i64) = target
            .query_row(
                "SELECT is_read, is_starred FROM entries WHERE id = ?1",
                params![id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!((read, starred), (1, 1));
    }

    #[test]
    fn the_refresh_log_is_device_local() {
        let source = db::open_memory().unwrap();
        let feed = db::insert_or_update_feed(&source, "https://a.example/feed", "A", None, None).unwrap();
        db::record_refresh_attempt(&source, feed, "2026-03-04T05:06:07+00:00", 5, None, None)
            .unwrap();

        let text = export(&source).unwrap().text;
        assert!(!text.contains("2026-03-04"), "an attempt does not travel: {text}");
        assert!(!text.contains("attempted_at"), "{text}");

        // A second installation keeps its own log for the same subscription.
        let target = db::open_memory().unwrap();
        import(&target, &text).unwrap();
        let target_feed = db::feed_id_by_url(&target, "https://a.example/feed")
            .unwrap()
            .unwrap();
        db::record_refresh_attempt(
            &target,
            target_feed,
            "2026-03-05T00:00:00+00:00",
            1,
            None,
            None,
        )
        .unwrap();

        // Syncing back neither adds, alters, nor removes an attempt on either.
        let back = export(&target).unwrap().text;
        import(&source, &back).unwrap();
        let source_rows = db::list_refresh_log(&source, None, false, None, 10).unwrap();
        assert_eq!(source_rows.len(), 1);
        assert_eq!(source_rows[0].attempted_at, "2026-03-04T05:06:07+00:00");
        assert_eq!(source_rows[0].new_entries, 5);
        let target_rows = db::list_refresh_log(&target, None, false, None, 10).unwrap();
        assert_eq!(target_rows.len(), 1);
        assert_eq!(target_rows[0].attempted_at, "2026-03-05T00:00:00+00:00");
    }

    /// The interval is shared state; when a feed was last fetched is not. A
    /// document written before the interval existed carries neither field and
    /// must still parse.
    #[test]
    fn the_interval_travels_but_the_last_fetch_does_not() {
        let conn = db::open_memory().unwrap();
        let feed = db::insert_or_update_feed(&conn, "https://a.example/feed", "A", None, None).unwrap();
        db::set_feed_interval(&conn, feed, 1440).unwrap();
        db::record_refresh_attempt(&conn, feed, "2026-03-04T05:06:07+00:00", 0, None, None)
            .unwrap();

        let document = project(&conn).unwrap();
        assert_eq!(document.feeds[0].min_interval_minutes, Some(1440));
        assert!(
            document.feeds[0].min_interval_ctr > 0,
            "the edit is ordered like any other shared value"
        );

        let text = render(&document).unwrap();
        assert!(text.contains("min_interval_minutes"), "{text}");
        assert!(
            !text.contains("2026-03-04"),
            "when it was last fetched is this installation's own record: {text}"
        );

        let older = parse(
            r#"{"doc_version":1,"read_horizon_day":"2026-01-01",
                "feeds":[{"url":"https://b.example/feed","sync_ctr":3}]}"#,
        );
        assert_eq!(older.feeds[0].min_interval_minutes, None);
        assert_eq!(older.feeds[0].min_interval_ctr, 0);
    }

    #[test]
    fn an_imported_interval_applies_only_when_it_is_newer() {
        let conn = db::open_memory().unwrap();
        let feed = db::insert_or_update_feed(&conn, "https://a.example/feed", "A", None, None).unwrap();
        db::set_feed_interval(&conn, feed, 1440).unwrap();
        let mine = db::current_counter(&conn).unwrap();

        let document = |ctr: i64, minutes: i64| {
            format!(
                r#"{{"doc_version":1,"read_horizon_day":"2000-01-01","feeds":[{{
                    "url":"https://a.example/feed","sync_ctr":1,
                    "min_interval_minutes":{minutes},"min_interval_ctr":{ctr}}}]}}"#
            )
        };

        import(&conn, &document(mine - 1, 60)).unwrap();
        assert_eq!(
            db::get_feed(&conn, feed).unwrap().unwrap().min_interval_minutes,
            1440,
            "an edit older than the local one does not overwrite it"
        );

        import(&conn, &document(mine + 10, 10080)).unwrap();
        assert_eq!(
            db::get_feed(&conn, feed).unwrap().unwrap().min_interval_minutes,
            10080,
            "a later edit wins"
        );
    }

    #[test]
    fn an_imported_feed_carries_its_interval_or_the_default() {
        let conn = db::open_memory().unwrap();
        import(
            &conn,
            r#"{"doc_version":1,"read_horizon_day":"2000-01-01","feeds":[
                 {"url":"https://b.example/feed","sync_ctr":3},
                 {"url":"https://c.example/feed","sync_ctr":4,
                  "min_interval_minutes":525600,"min_interval_ctr":2}]}"#,
        )
        .unwrap();

        let feeds = db::list_feeds(&conn).unwrap();
        let interval = |url: &str| {
            feeds
                .iter()
                .find(|f| f.url == url)
                .unwrap()
                .min_interval_minutes
        };
        assert_eq!(interval("https://b.example/feed"), db::DEFAULT_MIN_INTERVAL_MINUTES);
        assert_eq!(interval("https://c.example/feed"), 525600);
    }

    /// Pausing and the per-fetch cap are shared state with their own ordering
    /// counters, exactly like the interval. An older document lacks both and
    /// imports as "not paused, no limit".
    #[test]
    fn pause_and_entry_cap_travel_and_an_older_document_defaults_them() {
        let conn = db::open_memory().unwrap();
        let feed = db::insert_or_update_feed(&conn, "https://a.example/feed", "A", None, None).unwrap();
        db::set_feed_paused(&conn, feed, true).unwrap();
        db::set_feed_max_entries(&conn, feed, Some(25)).unwrap();

        let document = project(&conn).unwrap();
        assert_eq!(document.feeds[0].is_paused, Some(true));
        assert!(document.feeds[0].is_paused_ctr > 0);
        assert_eq!(document.feeds[0].max_entries_per_fetch, Some(25));
        assert!(document.feeds[0].max_entries_per_fetch_ctr > 0);

        let other = db::open_memory().unwrap();
        let summary = import(&other, &render(&document).unwrap()).unwrap();
        assert_eq!(summary.feeds_added, 1);
        let imported = db::list_feeds(&other).unwrap();
        assert!(imported[0].is_paused);
        assert_eq!(imported[0].max_entries_per_fetch, Some(25));

        // An older document has neither field.
        import(
            &other,
            r#"{"doc_version":1,"read_horizon_day":"2000-01-01","feeds":[
                 {"url":"https://b.example/feed","sync_ctr":3}]}"#,
        )
        .unwrap();
        let b = db::list_feeds(&other)
            .unwrap()
            .into_iter()
            .find(|f| f.url == "https://b.example/feed")
            .unwrap();
        assert!(!b.is_paused, "no pause field means not paused");
        assert_eq!(b.max_entries_per_fetch, None, "no cap field means no limit");

        // Clearing the cap wins over an earlier set value in either merge order.
        let earlier = parse(
            r#"{"doc_version":1,"read_horizon_day":"2000-01-01","feeds":[{
                "url":"https://a.example/feed","sync_ctr":1,
                "max_entries_per_fetch":25,"max_entries_per_fetch_ctr":2}]}"#,
        );
        let cleared = parse(
            r#"{"doc_version":1,"read_horizon_day":"2000-01-01","feeds":[{
                "url":"https://a.example/feed","sync_ctr":1,"max_entries_per_fetch_ctr":5}]}"#,
        );
        for merged in [merge(&earlier, &cleared), merge(&cleared, &earlier)] {
            assert_eq!(merged.feeds[0].max_entries_per_fetch, None);
            assert_eq!(merged.feeds[0].max_entries_per_fetch_ctr, 5);
        }
    }

    #[test]
    fn the_later_interval_edit_wins_whichever_way_the_merge_runs() {
        let record = |minutes: i64, ctr: i64| {
            format!(
                r#"{{"doc_version":1,"read_horizon_day":"2026-01-01","feeds":[{{
                    "url":"https://a.example/feed","sync_ctr":1,
                    "min_interval_minutes":{minutes},"min_interval_ctr":{ctr}}}]}}"#
            )
        };
        let earlier = parse(&record(60, 2));
        let later = parse(&record(1440, 5));

        for merged in [merge(&earlier, &later), merge(&later, &earlier)] {
            assert_eq!(merged.feeds[0].min_interval_minutes, Some(1440));
            assert_eq!(merged.feeds[0].min_interval_ctr, 5);
        }
    }

    #[test]
    fn an_imported_mark_becomes_a_placeholder_and_upgrades_when_the_feed_is_fetched() {
        let conn = db::open_memory().unwrap();
        let url = "https://a.example/feed";
        let document = Document {
            doc_version: DOC_VERSION,
            read_horizon_day: days_before(7),
            folders: vec![],
            feeds: vec![FeedRecord {
                url: url.into(),
                custom_title: None,
                title_ctr: 0,
                folder: None,
                folder_ctr: 0,
                min_interval_minutes: None,
                min_interval_ctr: 0,
                icon_url: None,
                icon_ctr: 0,
                is_paused: None,
                is_paused_ctr: 0,
                max_entries_per_fetch: None,
                max_entries_per_fetch_ctr: 0,
                sync_ctr: 1,
            }],
            marks: vec![MarkRecord {
                feed: url.into(),
                guid: "g1".into(),
                day: stamp_days_ago(0)[..10].to_string(),
                title: Some("Headline".into()),
                link: Some("https://a.example/1".into()),
                read: Some(true),
                read_ctr: 3,
                star: Some(true),
                star_ctr: 4,
            }],
            tombstones: vec![],
            settings: None,
        };
        let summary = import(&conn, &serde_json::to_string(&document).unwrap()).unwrap();
        assert_eq!(summary.stars_applied, 1, "the star lands as a placeholder");
        assert_eq!(summary.read_marks_applied, 1, "so does its read state");
        assert_eq!(
            summary.marks_recorded_for_later, 0,
            "nothing waits: the star is visible now"
        );

        // Before any fetch, the placeholder is already there.
        let (title, link, read, starred): (String, Option<String>, i64, i64) = conn
            .query_row(
                "SELECT title, link, is_read, is_starred FROM entries WHERE guid = 'g1'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .unwrap();
        assert_eq!(title, "Headline");
        assert_eq!(link.as_deref(), Some("https://a.example/1"));
        assert_eq!((read, starred), (1, 1), "the mark's state travels with it");

        // The feed is fetched for the first time and delivers the entry.
        let parsed = crate::fetch::ParsedFeed {
            title: "A".into(),
            site_url: None,
            icon_url: None,
            entries: vec![crate::fetch::ParsedEntry {
                guid: "g1".into(),
                title: "Headline".into(),
                link: None,
                content_html: "<p>x</p>".into(),
                excerpt: "x".into(),
                image_url: None,
                published_at: Some(stamp_days_ago(0)),
                categories: Vec::new(),
                author: None,
                author_avatar_url: None,
            }],
        };
        crate::fetch::store_feed(&conn, url, &parsed).unwrap();

        let id = entry_id(&conn, "g1");
        let (read, starred, content): (i64, i64, String) = conn
            .query_row(
                "SELECT is_read, is_starred, content_html FROM entries WHERE id = ?1",
                params![id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!((read, starred), (1, 1), "the waiting mark survives the arrival");
        assert_eq!(content, "<p>x</p>", "the real body replaces the placeholder's");
        let rows: i64 = conn
            .query_row("SELECT COUNT(*) FROM entries WHERE guid = 'g1'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(rows, 1, "one row, upgraded in place");
    }

    // --- Two installations ----------------------------------------------

    #[test]
    fn two_installations_converge_and_each_keeps_its_own_field() {
        let a = db::open_memory().unwrap();
        let b = db::open_memory().unwrap();
        let url = "https://a.example/feed";

        let feed_a = db::insert_or_update_feed(&a, url, "A", None, None).unwrap();
        db::create_folder(&a, "Tech").unwrap();
        db::upsert_entry(
            &a,
            feed_a,
            "g1",
            "Headline",
            None,
            "<p>x</p>",
            "x",
            None,
            Some(&stamp_days_ago(0)),
            None,
            None,
        )
        .unwrap();
        let entry_a = entry_id(&a, "g1");
        db::set_starred(&a, entry_a, true).unwrap();
        db::set_read(&a, entry_a, true).unwrap();

        // B has its own copy of the same feed and entry.
        let feed_b = db::insert_or_update_feed(&b, url, "A", None, None).unwrap();
        db::upsert_entry(
            &b,
            feed_b,
            "g1",
            "Headline",
            None,
            "<p>x</p>",
            "x",
            None,
            Some(&stamp_days_ago(0)),
            None,
            None,
        )
        .unwrap();

        // First exchange: B learns the folder, the star, and the read state.
        import(&b, &export(&a).unwrap().text).unwrap();

        // Both sides now edit a different field of the same feed.
        let document_a = export(&a).unwrap().text;
        let folder_uuid = parse(&document_a).folders[0].uuid.clone();
        db::set_feed_title(&a, feed_a, Some("Mine")).unwrap();
        let folder_b = folder_id_for_uuid(&b, &folder_uuid);
        db::move_feed_to_folder(&b, feed_b, Some(folder_b)).unwrap();

        // Second exchange: merge what each side has.
        let merged = merge(
            &parse(&export(&a).unwrap().text),
            &parse(&export(&b).unwrap().text),
        );
        let text = serde_json::to_string(&merged).unwrap();
        import(&a, &text).unwrap();
        import(&b, &text).unwrap();

        for (conn, feed) in [(&a, feed_a), (&b, feed_b)] {
            let listed = db::list_feeds(conn).unwrap();
            assert_eq!(listed.len(), 1);
            let renamed = listed.iter().find(|f| f.id == feed).unwrap();
            assert_eq!(renamed.title, "Mine", "the rename reached both sides");
            assert_eq!(
                renamed.folder_id,
                Some(folder_id_for_uuid(conn, &folder_uuid)),
                "the folder assignment reached both sides"
            );
            assert!(
                db::get_entry(conn, entry_id(conn, "g1"))
                    .unwrap()
                    .unwrap()
                    .is_starred,
                "the star reached both sides"
            );
            assert_eq!(
                db::count_entries(conn, "unread", EntryScope::All).unwrap(),
                0,
                "the read mark reached both sides"
            );
        }
    }

    #[test]
    fn two_installations_creating_a_same_named_folder_keep_both() {
        let a = db::open_memory().unwrap();
        let b = db::open_memory().unwrap();
        db::create_folder(&a, "Tech").unwrap();
        db::create_folder(&b, "Tech").unwrap();

        let merged = merge(
            &parse(&export(&a).unwrap().text),
            &parse(&export(&b).unwrap().text),
        );
        assert_eq!(
            merged.folders.len(),
            2,
            "matching by name would silently merge two real folders"
        );

        import(&a, &serde_json::to_string(&merged).unwrap()).unwrap();
        assert_eq!(db::list_folders(&a).unwrap().len(), 2);
    }

    #[test]
    fn a_removal_on_one_installation_reaches_the_other() {
        let a = db::open_memory().unwrap();
        let b = db::open_memory().unwrap();
        let feed = db::insert_or_update_feed(&a, "https://a.example/feed", "A", None, None).unwrap();
        import(&b, &export(&a).unwrap().text).unwrap();
        assert_eq!(db::list_feeds(&b).unwrap().len(), 1);

        db::delete_feed(&a, feed).unwrap();
        let summary = import(&b, &export(&a).unwrap().text).unwrap();

        assert_eq!(summary.feeds_removed, 1);
        assert!(db::list_feeds(&b).unwrap().is_empty());
    }
    // --- Canonical rendering ---------------------------------------------

    #[test]
    fn a_library_renders_the_same_text_every_time() {
        let conn = seeded_library();
        let first = export(&conn).unwrap().text;
        let second = export(&conn).unwrap().text;
        assert_eq!(first, second);
    }

    #[test]
    fn exporting_and_merging_the_same_state_render_identical_text() {
        // Marks created in an order that differs from the order they render in:
        // the point is that the two renderers agree on one canonical order.
        let conn = db::open_memory().unwrap();
        for (i, url) in ["https://c.example/feed", "https://a.example/feed", "https://b.example/feed"]
            .iter()
            .enumerate()
        {
            let feed = db::insert_or_update_feed(&conn, url, "F", None, None).unwrap();
            db::upsert_entry(
                &conn,
                feed,
                &format!("g{i}"),
                "T",
                None,
                "<p>x</p>",
                "x",
                None,
                Some(&stamp_days_ago(0)),
                None,
                None,
            )
            .unwrap();
            let id = entry_id(&conn, &format!("g{i}"));
            db::set_starred(&conn, id, true).unwrap();
            db::set_read(&conn, id, true).unwrap();
        }

        let document = project(&conn).unwrap();
        let merged = merge(&document, &document);

        assert_eq!(render(&merged).unwrap(), render(&document).unwrap());
    }

    // --- The sync cycle ---------------------------------------------------

    use crate::reader::SharedConn;
    use crate::webdav::stub::Stub;
    use std::sync::atomic::Ordering;
    use std::sync::{Arc, Mutex};

    fn shared(conn: Connection) -> SharedConn {
        Arc::new(Mutex::new(conn))
    }

    fn configure(conn: &SharedConn, stub: &Stub) {
        let guard = conn.lock().unwrap();
        db::save_sync_config(
            &guard,
            &db::SyncConfig {
                url: stub.base_url.clone(),
                path: "state.json".into(),
                username: "me".into(),
                password: "secret".into(),
                accept_invalid_certs: false,
            },
        )
        .unwrap();
    }

    fn stored_config(conn: &SharedConn) -> db::SyncConfig {
        let guard = conn.lock().unwrap();
        db::load_sync_config(&guard).unwrap().unwrap()
    }

    /// A document as another installation would have written it.
    fn document_from(urls: &[&str]) -> String {
        let other = db::open_memory().unwrap();
        for url in urls {
            db::insert_or_update_feed(&other, url, "F", None, None).unwrap();
        }
        export(&other).unwrap().text
    }

    fn local_urls(conn: &SharedConn) -> Vec<String> {
        let guard = conn.lock().unwrap();
        db::list_feeds(&guard)
            .unwrap()
            .into_iter()
            .map(|f| f.url)
            .collect()
    }

    #[tokio::test]
    async fn an_unconfigured_connection_attempts_nothing() {
        let conn = shared(seeded_library());
        let engine = Arc::new(SyncEngine::new());

        let error = engine.sync(&conn).await.unwrap_err();

        assert!(error.contains("not configured"), "{error}");
    }

    #[tokio::test]
    async fn a_missing_document_is_created() {
        let stub = Stub::start();
        let conn = shared(seeded_library());
        configure(&conn, &stub);
        let engine = Arc::new(SyncEngine::new());

        let status = engine.sync(&conn).await.unwrap();

        assert_eq!(status.outcome, SyncOutcome::Created);
        let body = stub.body().expect("the document now exists");
        assert!(body.contains("a.example"), "{body}");
        // Created without any version to replace.
        assert_eq!(stub.requests().last().unwrap().method, "PUT");
        assert_eq!(stub.requests().last().unwrap().if_match, None);
    }

    #[tokio::test]
    async fn a_second_sync_downloads_nothing_and_uploads_nothing() {
        let stub = Stub::start();
        let conn = shared(seeded_library());
        configure(&conn, &stub);
        let engine = Arc::new(SyncEngine::new());
        engine.sync(&conn).await.unwrap();
        let puts = stub.put_count();
        let requests = stub.requests().len();

        let status = engine.sync(&conn).await.unwrap();

        assert_eq!(status.outcome, SyncOutcome::NothingChanged);
        assert_eq!(stub.put_count(), puts, "an unchanged library is not uploaded");
        let after = stub.requests();
        assert_eq!(after.len(), requests + 1, "one conditional read, no write");
        assert!(
            after.last().unwrap().if_none_match.is_some(),
            "the read asked the server whether anything changed"
        );
    }

    #[tokio::test]
    async fn a_document_the_server_already_holds_is_not_uploaded_again() {
        let stub = Stub::start();
        let conn = shared(seeded_library());
        configure(&conn, &stub);
        let engine = Arc::new(SyncEngine::new());
        engine.sync(&conn).await.unwrap();
        let puts = stub.put_count();

        // The server's version tag moved on without the content changing, as a
        // re-upload or a different server would leave it.
        {
            let guard = conn.lock().unwrap();
            db::set_remote_etag(&guard, &stub.document_url(), Some("\"older\"")).unwrap();
        }
        let status = engine.sync(&conn).await.unwrap();

        assert_eq!(status.outcome, SyncOutcome::NothingChanged);
        assert_eq!(stub.put_count(), puts, "nothing needed sending");
    }

    /// The stored comparison value is the fingerprint, not the document: in
    /// the production library the full text measured 424 KB against a 32-byte
    /// hash, and the document keeps growing while the record must not.
    #[tokio::test]
    async fn the_uploaded_record_is_stored_as_a_fingerprint() {
        let stub = Stub::start();
        let conn = shared(seeded_library());
        configure(&conn, &stub);
        let engine = Arc::new(SyncEngine::new());
        engine.sync(&conn).await.unwrap();

        // Read the raw record, not through the getter — the getter would hash
        // a legacy value into the same shape and prove nothing about storage.
        let raw = {
            let guard = conn.lock().unwrap();
            db::meta_get(&guard, &format!("sync.uploaded.{}", stub.document_url()))
                .unwrap()
                .expect("the uploaded record exists")
        };
        assert_eq!(raw.len(), 64, "the stored value is a fingerprint: {raw}");
        assert!(
            raw.bytes().all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase()),
            "64 lowercase hex characters"
        );

        // …and an unchanged library still reports nothing changed, with no
        // write to the server.
        let puts = stub.put_count();
        let status = engine.sync(&conn).await.unwrap();
        assert_eq!(status.outcome, SyncOutcome::NothingChanged);
        assert_eq!(stub.put_count(), puts, "an unchanged library is not uploaded");
    }

    /// The server loses the document while the library has not changed since
    /// the last upload. The "nothing to send" short-circuit must not fire: the
    /// server holds nothing, so there is something to send.
    #[tokio::test]
    async fn a_missing_document_is_recreated_even_when_the_library_is_unchanged() {
        let stub = Stub::start();
        let conn = shared(seeded_library());
        configure(&conn, &stub);
        let engine = Arc::new(SyncEngine::new());
        engine.sync(&conn).await.unwrap();
        let puts = stub.put_count();

        stub.delete_document();
        let status = engine.sync(&conn).await.unwrap();

        assert_eq!(status.outcome, SyncOutcome::Created, "it is reported as created, not as nothing changed");
        assert_eq!(stub.put_count(), puts + 1, "the document is uploaded again");
        assert!(stub.body().is_some(), "the server holds the document");
        let requests = stub.requests();
        let last = requests.last().unwrap();
        assert_eq!(last.method, "PUT");
        assert_eq!(last.if_match, None, "created without any version to replace");
    }

    /// A build that stored the full text leaves that text behind; the read
    /// hashes it, so the first cycle after the upgrade uploads nothing extra
    /// and rewrites the record as a fingerprint.
    #[tokio::test]
    async fn a_legacy_uploaded_text_costs_no_redundant_upload() {
        let stub = Stub::start();
        let conn = shared(seeded_library());
        configure(&conn, &stub);
        let engine = Arc::new(SyncEngine::new());
        engine.sync(&conn).await.unwrap();

        // The record exactly as a pre-upgrade build wrote it: the text it
        // uploaded, which for an unchanged library is the current render.
        let legacy = export(&conn.lock().unwrap()).unwrap().text;
        let puts = {
            let guard = conn.lock().unwrap();
            db::meta_set(
                &guard,
                &format!("sync.uploaded.{}", stub.document_url()),
                &legacy,
            )
            .unwrap();
            stub.put_count()
        };

        let status = engine.sync(&conn).await.unwrap();

        assert_eq!(status.outcome, SyncOutcome::NothingChanged);
        assert_eq!(
            stub.put_count(),
            puts,
            "the legacy value fingerprints equal; nothing needs resending"
        );
        let raw = {
            let guard = conn.lock().unwrap();
            db::meta_get(&guard, &format!("sync.uploaded.{}", stub.document_url()))
                .unwrap()
                .unwrap()
        };
        assert_eq!(raw.len(), 64, "the record is rewritten as a fingerprint");
        assert_ne!(raw, legacy);
    }

    /// The shape that used to go unreported: the document on the server already
    /// holds the merged state, so nothing is uploaded, while the library did
    /// change. The outcome alone would say "nothing happened".
    #[tokio::test]
    async fn a_download_only_sync_reports_the_library_change() {
        let stub = Stub::start();
        let conn = shared(db::open_memory().unwrap());
        let url = "https://a.example/feed";

        // The other installation knows this entry and has starred it.
        let other = db::open_memory().unwrap();
        let other_feed = db::insert_or_update_feed(&other, url, "A", None, None).unwrap();
        db::upsert_entry(
            &other,
            other_feed,
            "g1",
            "Headline",
            None,
            "<p>x</p>",
            "x",
            None,
            Some(&stamp_days_ago(0)),
            None,
            None,
        )
        .unwrap();
        db::set_starred(&other, entry_id(&other, "g1"), true).unwrap();
        stub.set_body(&export(&other).unwrap().text);
        configure(&conn, &stub);

        // This installation has the entry, but not the star.
        {
            let guard = conn.lock().unwrap();
            let feed = db::insert_or_update_feed(&guard, url, "A", None, None).unwrap();
            db::upsert_entry(
                &guard,
                feed,
                "g1",
                "Headline",
                None,
                "<p>x</p>",
                "x",
                None,
                Some(&stamp_days_ago(0)),
                None,
                None,
            )
            .unwrap();
        }

        let engine = Arc::new(SyncEngine::new());
        let status = engine.sync(&conn).await.unwrap();

        assert_eq!(
            status.outcome,
            SyncOutcome::NothingChanged,
            "the document on the server was already the merged state"
        );
        assert!(status.applied, "the library changed, so the view must refresh");
        assert!(status.detail.contains("1 star(s)"), "{}", status.detail);
        assert_eq!(stub.put_count(), 0, "nothing needed sending");
        assert_eq!(stub.requests().len(), 1, "one read, no write");

        let guard = conn.lock().unwrap();
        let starred: i64 = guard
            .query_row(
                "SELECT is_starred FROM entries WHERE id = ?1",
                params![entry_id(&guard, "g1")],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(starred, 1, "the star landed in the library");
    }

    /// A rejected write re-reads and re-merges, and the second import reports no
    /// changes of its own. The library change from the first attempt must not be
    /// forgotten.
    #[tokio::test]
    async fn a_conflict_retry_still_reports_the_library_change() {
        let stub = Stub::start();
        stub.set_body(&document_from(&["https://b.example/feed"]));
        stub.always_conflict();
        let conn = shared(db::open_memory().unwrap());
        // A local subscription the server has never seen forces a write attempt
        // on every attempt, so the rejections keep coming.
        {
            let guard = conn.lock().unwrap();
            db::insert_or_update_feed(&guard, "https://c.example/feed", "C", None, None).unwrap();
        }
        configure(&conn, &stub);

        let engine = Arc::new(SyncEngine::new());
        let status = engine.sync(&conn).await.unwrap();

        assert_eq!(status.outcome, SyncOutcome::Failed);
        assert!(status.detail.contains("gave up"), "{}", status.detail);
        assert!(
            status.applied,
            "the first attempt had already merged the remote subscription in"
        );
        assert!(local_urls(&conn).contains(&"https://b.example/feed".to_string()));
    }

    /// Uploading is not applying: the library already held what was sent, so
    /// there is nothing to refresh.
    #[tokio::test]
    async fn uploading_local_changes_reports_no_library_change() {
        let stub = Stub::start();
        let conn = shared(seeded_library());
        configure(&conn, &stub);
        let engine = Arc::new(SyncEngine::new());

        let created = engine.sync(&conn).await.unwrap();
        assert_eq!(created.outcome, SyncOutcome::Created);
        assert!(!created.applied, "creating the document applied nothing locally");

        {
            let guard = conn.lock().unwrap();
            db::insert_or_update_feed(&guard, "https://d.example/feed", "D", None, None).unwrap();
        }
        let synced = engine.sync(&conn).await.unwrap();

        assert_eq!(synced.outcome, SyncOutcome::Synced);
        assert!(!synced.applied, "the library already held the uploaded change");
    }

    // --- The pending statement --------------------------------------------

    fn is_pending(conn: &SharedConn) -> bool {
        let guard = conn.lock().unwrap();
        pending(&guard, &db::load_sync_config(&guard).unwrap().unwrap()).unwrap()
    }

    #[tokio::test]
    async fn a_sync_leaves_nothing_pending_and_an_edit_after_it_does() {
        let stub = Stub::start();
        let conn = shared(seeded_library());
        configure(&conn, &stub);
        let engine = Arc::new(SyncEngine::new());

        // A configured document nothing has ever been written to cannot claim
        // the server has these changes.
        assert!(is_pending(&conn), "no baseline yet");

        engine.sync(&conn).await.unwrap();
        assert!(!is_pending(&conn), "the upload carried everything the library had");

        {
            let guard = conn.lock().unwrap();
            db::insert_or_update_feed(&guard, "https://e.example/feed", "E", None, None).unwrap();
        }
        assert!(is_pending(&conn), "the subscription arrived after the upload");

        engine.sync(&conn).await.unwrap();
        assert!(!is_pending(&conn), "the next sync carried it");
    }

    /// The merge lifts the counter above everything the incoming document
    /// mentions. A baseline taken before that would make every download-only
    /// sync look like an unsent local change, forever.
    #[tokio::test]
    async fn a_download_only_sync_leaves_nothing_pending() {
        let stub = Stub::start();
        stub.set_body(&document_from(&["https://b.example/feed", "https://c.example/feed"]));
        // An empty library, so the union of "nothing" and the document is the
        // document: this sync downloads and merges without needing to upload.
        let conn = shared(db::open_memory().unwrap());
        configure(&conn, &stub);
        let engine = Arc::new(SyncEngine::new());
        let before = {
            let guard = conn.lock().unwrap();
            db::current_counter(&guard).unwrap()
        };

        let status = engine.sync(&conn).await.unwrap();
        assert_eq!(status.outcome, SyncOutcome::NothingChanged, "{}", status.detail);

        let (after, baseline) = {
            let guard = conn.lock().unwrap();
            let config = db::load_sync_config(&guard).unwrap().unwrap();
            let url = webdav::document_url(&config.url, &config.path).unwrap();
            (
                db::current_counter(&guard).unwrap(),
                db::remote_baseline(&guard, &url).unwrap().unwrap(),
            )
        };
        assert!(after > before, "the import lifted the counter");
        assert_eq!(baseline, after, "the baseline is the counter the render saw");
        assert!(!is_pending(&conn), "nothing came from this installation");
    }

    /// A file import changes the shared library, so the server has not been
    /// given those changes either.
    #[tokio::test]
    async fn a_file_import_is_pending() {
        let stub = Stub::start();
        let conn = shared(seeded_library());
        configure(&conn, &stub);
        let engine = Arc::new(SyncEngine::new());
        engine.sync(&conn).await.unwrap();
        assert!(!is_pending(&conn));

        let text = document_from(&["https://b.example/feed"]);
        {
            let guard = conn.lock().unwrap();
            import(&guard, &text).unwrap();
        }
        assert!(is_pending(&conn), "an imported document is not on the server yet");
    }

    /// A cycle that fails never reaches `store_remote_state`, so the previous
    /// claim stands — including one that had already merged remote changes.
    #[tokio::test]
    async fn a_failed_sync_leaves_the_previous_baseline_standing() {
        let stub = Stub::start();
        let conn = shared(seeded_library());
        configure(&conn, &stub);
        let engine = Arc::new(SyncEngine::new());
        engine.sync(&conn).await.unwrap();
        assert!(!is_pending(&conn));

        {
            let guard = conn.lock().unwrap();
            db::insert_or_update_feed(&guard, "https://e.example/feed", "E", None, None).unwrap();
        }
        stub.force_status(500);
        let failed = engine.sync(&conn).await.unwrap();
        assert_eq!(failed.outcome, SyncOutcome::Failed);
        assert!(is_pending(&conn), "the upload never happened");

        // And a failure that could not even read the document changes nothing.
        stub.force_status(500);
        let unread = engine.sync(&conn).await.unwrap();
        assert_eq!(unread.outcome, SyncOutcome::Failed);
        assert!(is_pending(&conn));
    }

    #[test]
    fn an_unconfigured_connection_has_nothing_pending() {
        let conn = db::open_memory().unwrap();
        let config = db::SyncConfig::default();
        assert!(!pending(&conn, &config).unwrap());
    }

    #[tokio::test]
    async fn a_dropped_sync_replays_the_recorded_library_change() {
        let stub = Stub::start();
        stub.set_body(&document_from(&["https://b.example/feed"]));
        let conn = shared(db::open_memory().unwrap());
        configure(&conn, &stub);
        let engine = Arc::new(SyncEngine::new());

        let first = engine.sync(&conn).await.unwrap();
        assert!(first.applied);

        // An activation that arrives during a cycle reports that cycle's status,
        // including the fact that it changed the library.
        engine.running.store(true, Ordering::Release);
        let dropped = engine.sync(&conn).await.unwrap();
        engine.running.store(false, Ordering::Release);
        assert_eq!(dropped.ran_at, first.ran_at);
        assert!(dropped.applied, "a replay keeps the recorded fact");
    }

    #[test]
    fn a_status_recorded_before_the_field_existed_reads_as_unapplied() {
        let old = r#"{"ran_at":"2026-11-28T10:00:00+00:00","outcome":"synced","detail":"uploaded local changes"}"#;
        let parsed: SyncStatus = serde_json::from_str(old).unwrap();
        assert!(!parsed.applied, "an older status makes no claim about the library");

        let fresh = SyncStatus::with_applied(
            SyncOutcome::NothingChanged,
            "1 feed(s) added",
            true,
        );
        let text = serde_json::to_string(&fresh).unwrap();
        assert!(text.contains("\"applied\":true"), "{text}");
        assert!(serde_json::from_str::<SyncStatus>(&text).unwrap().applied);
    }

    #[tokio::test]
    async fn a_write_that_loses_the_race_is_re_read_and_merged() {
        let stub = Stub::start();
        let conn = shared(seeded_library());
        configure(&conn, &stub);
        let engine = Arc::new(SyncEngine::new());
        engine.sync(&conn).await.unwrap();

        // Another installation replaces the document between our read and write,
        // and the local library gains a subscription of its own. The stored
        // version is deliberately stale: that is what a write by someone else
        // looks like from here.
        {
            let guard = conn.lock().unwrap();
            db::set_remote_etag(&guard, &stub.document_url(), Some("\"older\"")).unwrap();
        }
        stub.interfere_on_next_put(&document_from(&["https://b.example/feed"]));
        {
            let guard = conn.lock().unwrap();
            db::insert_or_update_feed(&guard, "https://c.example/feed", "C", None, None).unwrap();
        }

        let status = engine.sync(&conn).await.unwrap();

        assert_eq!(status.outcome, SyncOutcome::Synced);
        let body = stub.body().unwrap();
        assert!(body.contains("b.example"), "the other installation's feed survived: {body}");
        assert!(body.contains("c.example"), "the local feed reached the server: {body}");
        assert!(body.contains("a.example"), "the original subscription survived: {body}");
        let local = local_urls(&conn);
        assert!(local.contains(&"https://b.example/feed".to_string()));
        assert!(local.contains(&"https://c.example/feed".to_string()));
    }

    #[tokio::test]
    async fn an_exhausted_retry_budget_reports_failure_and_keeps_the_library() {
        let stub = Stub::start();
        let conn = shared(seeded_library());
        configure(&conn, &stub);
        let engine = Arc::new(SyncEngine::new());
        engine.sync(&conn).await.unwrap();
        let before = stub.body();
        let families = local_urls(&conn).len();

        // Every write is rejected: the two installations are fighting.
        stub.always_conflict();
        {
            let guard = conn.lock().unwrap();
            db::insert_or_update_feed(&guard, "https://c.example/feed", "C", None, None).unwrap();
        }

        let status = engine.sync(&conn).await.unwrap();

        assert_eq!(status.outcome, SyncOutcome::Failed);
        assert!(status.detail.contains("gave up"), "{}", status.detail);
        assert_eq!(stub.put_count() > 3, true, "it kept trying before giving up");
        assert_eq!(stub.body(), before, "the server document was not overwritten");
        assert!(
            local_urls(&conn).len() > families,
            "nothing local was lost"
        );
    }

    #[tokio::test]
    async fn a_failed_sync_is_reported_afterwards() {
        let stub = Stub::start();
        stub.force_status(500);
        let conn = shared(seeded_library());
        configure(&conn, &stub);
        let engine = Arc::new(SyncEngine::new());

        let status = engine.sync(&conn).await.unwrap();
        assert_eq!(status.outcome, SyncOutcome::Failed);

        let config = stored_config(&conn);
        let guard = conn.lock().unwrap();
        let stored = last_status(&guard, &config).unwrap().expect("the failure is kept");
        assert_eq!(stored.outcome, SyncOutcome::Failed);
        assert!(stored.detail.contains("500"), "{}", stored.detail);
    }

    #[tokio::test]
    async fn a_trigger_during_a_running_sync_is_dropped() {
        let stub = Stub::start();
        let conn = shared(seeded_library());
        configure(&conn, &stub);
        let engine = Arc::new(SyncEngine::new());

        // Pretend a cycle is in flight.
        engine.running.store(true, Ordering::Release);
        let dropped = engine.sync(&conn).await.unwrap();
        assert_eq!(stub.requests().len(), 0, "no request was made");
        assert!(dropped.detail.contains("already running"), "{}", dropped.detail);

        engine.running.store(false, Ordering::Release);
        let real = engine.sync(&conn).await.unwrap();
        assert_eq!(real.outcome, SyncOutcome::Created, "the engine recovered");
    }

    /// Nothing may decline a sync the reader asked for: two activations in a row
    /// are two cycles, not one cycle and a replayed status.
    #[tokio::test]
    async fn an_activation_right_after_a_sync_runs_again() {
        let stub = Stub::start();
        let conn = shared(seeded_library());
        configure(&conn, &stub);
        let engine = Arc::new(SyncEngine::new());
        let created = engine.sync(&conn).await.unwrap();
        assert_eq!(created.outcome, SyncOutcome::Created);
        let requests = stub.requests().len();

        let again = engine.sync(&conn).await.unwrap();
        assert!(stub.requests().len() > requests, "the second activation reached the server");
        assert_eq!(again.outcome, SyncOutcome::NothingChanged);
        assert_ne!(again.ran_at, created.ran_at, "a new cycle, not the previous status");
    }

    #[tokio::test]
    async fn syncing_reaches_both_installations() {
        // The end-to-end shape: each side stars or subscribes, both sync, and
        // both end up with the union while the server holds it.
        let stub = Stub::start();
        stub.set_body(&document_from(&["https://shared.example/feed"]));
        let a = shared(seeded_library());
        let b = shared(db::open_memory().unwrap());
        configure(&a, &stub);
        configure(&b, &stub);
        let engine = Arc::new(SyncEngine::new());

        // B subscribes to something the other side has never heard of.
        {
            let guard = b.lock().unwrap();
            db::insert_or_update_feed(&guard, "https://b-only.example/feed", "B", None, None).unwrap();
        }
        // A stars something.
        {
            let guard = a.lock().unwrap();
            db::insert_or_update_feed(&guard, "https://shared.example/feed", "S", None, None).unwrap();
            let feed = db::feed_id_by_url(&guard, "https://shared.example/feed")
                .unwrap()
                .unwrap();
            db::upsert_entry(
                &guard,
                feed,
                "g-shared",
                "T",
                None,
                "<p>x</p>",
                "x",
                None,
                Some(&stamp_days_ago(0)),
                None,
                None,
            )
            .unwrap();
            let id = entry_id(&guard, "g-shared");
            db::set_starred(&guard, id, true).unwrap();
        }

        engine.sync(&a).await.unwrap();
        // B fetches the shared feed itself, as it would on its own refresh.
        {
            let guard = b.lock().unwrap();
            let feed = db::insert_or_update_feed(&guard, "https://shared.example/feed", "S", None, None)
                .unwrap();
            db::upsert_entry(
                &guard,
                feed,
                "g-shared",
                "T",
                None,
                "<p>x</p>",
                "x",
                None,
                Some(&stamp_days_ago(0)),
                None,
                None,
            )
            .unwrap();
        }
        engine.sync(&b).await.unwrap();
        engine.sync(&a).await.unwrap();

        assert!(local_urls(&a).contains(&"https://b-only.example/feed".to_string()));
        assert!(local_urls(&b).contains(&"https://b-only.example/feed".to_string()));
        let guard = b.lock().unwrap();
        let starred: i64 = guard
            .query_row(
                "SELECT COUNT(*) FROM entries WHERE guid = 'g-shared' AND is_starred = 1",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(starred, 1, "the star reached the other installation");
        let body = stub.body().unwrap();
        assert!(body.contains("b-only.example") && body.contains("shared.example"));
    }

    #[tokio::test]
    async fn an_unreachable_server_leaves_the_library_unchanged() {
        let conn = shared(seeded_library());
        {
            let guard = conn.lock().unwrap();
            db::save_sync_config(
                &guard,
                &db::SyncConfig {
                    url: "http://127.0.0.1:1/dav".into(),
                    path: "state.json".into(),
                    ..Default::default()
                },
            )
            .unwrap();
        }
        let engine = Arc::new(SyncEngine::new());
        let before = {
            let guard = conn.lock().unwrap();
            export(&guard).unwrap().text
        };

        let status = engine.sync(&conn).await.unwrap();

        assert_eq!(status.outcome, SyncOutcome::Failed);
        assert!(!status.applied, "nothing reached the library");
        assert!(
            status.detail.contains("cannot reach"),
            "the reason names the cause: {}",
            status.detail
        );
        let after = {
            let guard = conn.lock().unwrap();
            export(&guard).unwrap().text
        };
        assert_eq!(after, before, "an unreachable server changes nothing locally");

        let config = stored_config(&conn);
        let guard = conn.lock().unwrap();
        let recorded = last_status(&guard, &config).unwrap().unwrap();
        assert_eq!(recorded.outcome, SyncOutcome::Failed);
    }

    // --- Starred placeholders -------------------------------------------

    #[test]
    fn a_starred_entry_travels_with_its_headline_and_link() {
        let conn = seeded_library();
        let doc = parse(&export(&conn).unwrap().text);
        let mark = doc.marks.iter().find(|m| m.guid == "g1").unwrap();
        assert_eq!(mark.title.as_deref(), Some("Headline"));
        assert_eq!(mark.link.as_deref(), Some("https://a.example/1"));
    }

    #[test]
    fn a_read_only_mark_carries_no_headline() {
        let conn = db::open_memory().unwrap();
        let url = "https://a.example/feed";
        let feed = db::insert_or_update_feed(&conn, url, "A", None, None).unwrap();
        db::upsert_entry(
            &conn,
            feed,
            "g1",
            "Headline",
            Some("https://a.example/1"),
            "<p>body text</p>",
            "body text",
            None,
            Some(&stamp_days_ago(0)),
            None,
            None,
        )
        .unwrap();
        let id = entry_id(&conn, "g1");
        db::set_read(&conn, id, true).unwrap();

        let doc = parse(&export(&conn).unwrap().text);
        let mark = doc.marks.iter().find(|m| m.guid == "g1").unwrap();
        assert_eq!(mark.star, None, "never starred");
        assert!(mark.title.is_none(), "no headline travels without a star");
        assert!(mark.link.is_none());
    }

    #[test]
    fn an_older_document_without_headlines_still_lists_its_star() {
        let conn = db::open_memory().unwrap();
        let url = "https://a.example/feed";
        let document = Document {
            doc_version: DOC_VERSION,
            read_horizon_day: days_before(7),
            folders: vec![],
            feeds: vec![FeedRecord {
                url: url.into(),
                custom_title: None,
                title_ctr: 0,
                folder: None,
                folder_ctr: 0,
                min_interval_minutes: None,
                min_interval_ctr: 0,
                icon_url: None,
                icon_ctr: 0,
                is_paused: None,
                is_paused_ctr: 0,
                max_entries_per_fetch: None,
                max_entries_per_fetch_ctr: 0,
                sync_ctr: 1,
            }],
            marks: vec![MarkRecord {
                feed: url.into(),
                guid: "g1".into(),
                day: stamp_days_ago(0)[..10].to_string(),
                title: None,
                link: None,
                read: Some(true),
                read_ctr: 3,
                star: Some(true),
                star_ctr: 4,
            }],
            tombstones: vec![],
            settings: None,
        };
        let text = serde_json::to_string(&document).unwrap();
        assert!(!text.contains("\"title\""), "the text is an older document: {text}");

        let summary = import(&conn, &text).unwrap();
        assert_eq!(summary.stars_applied, 1, "counted as applied, not waiting");
        assert_eq!(summary.marks_recorded_for_later, 0);

        let (title, link, read, starred): (String, Option<String>, i64, i64) = conn
            .query_row(
                "SELECT title, link, is_read, is_starred FROM entries WHERE guid = 'g1'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .unwrap();
        assert_eq!(title, "g1", "the identifier stands in for the missing headline");
        assert!(link.is_none(), "nothing to fall back to");
        assert_eq!((read, starred), (1, 1), "the mark's state travels with it");
    }

    #[test]
    fn a_star_for_a_feed_this_library_lacks_waits_without_a_placeholder() {
        let conn = db::open_memory().unwrap();
        let document = Document {
            doc_version: DOC_VERSION,
            read_horizon_day: days_before(7),
            folders: vec![],
            feeds: vec![],
            marks: vec![MarkRecord {
                feed: "https://elsewhere.example/feed".into(),
                guid: "g1".into(),
                day: days_before(1),
                title: Some("Headline".into()),
                link: Some("https://elsewhere.example/1".into()),
                read: None,
                read_ctr: 0,
                star: Some(true),
                star_ctr: 4,
            }],
            tombstones: vec![],
            settings: None,
        };

        let summary = import(&conn, &serde_json::to_string(&document).unwrap()).unwrap();
        assert_eq!(summary.stars_applied, 0, "nothing to show it on");
        assert_eq!(summary.marks_recorded_for_later, 1, "it waits for its feed");
        let entries: i64 = conn
            .query_row("SELECT COUNT(*) FROM entries", [], |r| r.get(0))
            .unwrap();
        assert_eq!(entries, 0, "no placeholder without a feed");

        // When the feed and entry arrive later, the star is applied to it.
        let feed = db::insert_or_update_feed(&conn, "https://elsewhere.example/feed", "E", None, None)
            .unwrap();
        db::upsert_entry(
            &conn,
            feed,
            "g1",
            "Headline",
            Some("https://elsewhere.example/1"),
            "<p>x</p>",
            "x",
            None,
            Some(&stamp_days_ago(0)),
            None,
            None,
        )
        .unwrap();
        assert_eq!(db::apply_marks_to_entries(&conn, None).unwrap(), 1);
        let starred: i64 = conn
            .query_row("SELECT is_starred FROM entries WHERE guid = 'g1'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(starred, 1);
    }

    #[test]
    fn a_headline_present_on_only_one_side_survives_merge_in_either_order() {
        let base = || Document {
            doc_version: DOC_VERSION,
            read_horizon_day: days_before(7),
            folders: vec![],
            feeds: vec![],
            marks: vec![MarkRecord {
                feed: "https://a.example/feed".into(),
                guid: "g1".into(),
                day: days_before(1),
                title: Some("Headline".into()),
                link: Some("https://a.example/1".into()),
                read: None,
                read_ctr: 0,
                star: Some(true),
                star_ctr: 4,
            }],
            tombstones: vec![],
            settings: None,
        };
        let with_headline = base();
        let mut without = base();
        without.marks[0].title = None;
        without.marks[0].link = None;

        let ab = merge(&with_headline, &without);
        let ba = merge(&without, &with_headline);
        assert_eq!(ab.marks[0].title.as_deref(), Some("Headline"));
        assert_eq!(ba.marks[0].title.as_deref(), Some("Headline"));
        assert_eq!(ab.marks[0].link.as_deref(), Some("https://a.example/1"));
        assert_eq!(render(&ab).unwrap(), render(&ba).unwrap(), "symmetric rendering");

        // Merging the result again changes nothing.
        assert_eq!(render(&merge(&ab, &ba)).unwrap(), render(&ab).unwrap());
    }

}
