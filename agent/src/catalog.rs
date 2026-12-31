//! The timeline: which version of each file existed in which snapshots.
//!
//! Each version is stored once with the range of snapshots it covers, so an hourly
//! backup where nothing changed adds one small row. The catalog holds nothing that
//! can't be rebuilt from the backup itself.

use crate::engine::{Kind, Node, Snapshot};
use anyhow::{Context, Result, bail};
use rusqlite::{Connection, OpenFlags, OptionalExtension, Row, Transaction, params};
use std::collections::{HashMap, HashSet};
use std::path::Path;

const SCHEMA_VERSION: i64 = 4;
const SCHEMA: &str = "
CREATE TABLE snapshots(
    seq INTEGER PRIMARY KEY, id TEXT NOT NULL UNIQUE, time_ns INTEGER NOT NULL,
    full INTEGER NOT NULL  -- 0 if it holds only what changed
);
CREATE TABLE skipped(id TEXT PRIMARY KEY);  -- damaged snapshots
CREATE TABLE whole(yes INTEGER NOT NULL);  -- 0 while snapshots are still being added
INSERT INTO whole VALUES (0);
CREATE TABLE paths(id INTEGER PRIMARY KEY, parent INTEGER, name TEXT NOT NULL, path TEXT NOT NULL UNIQUE);
CREATE INDEX paths_parent ON paths(parent, name);
CREATE TABLE versions(
    id INTEGER PRIMARY KEY,
    path_id INTEGER NOT NULL,
    first INTEGER NOT NULL,  -- first snapshot holding this version
    last INTEGER,            -- last one, or NULL if it is still current
    kind INTEGER NOT NULL,
    size INTEGER NOT NULL,
    mtime_ns INTEGER NOT NULL
);
CREATE INDEX versions_path ON versions(path_id, first);
CREATE UNIQUE INDEX versions_current ON versions(path_id) WHERE last IS NULL;
CREATE VIRTUAL TABLE names USING fts5(name, content='paths', content_rowid='id', tokenize='trigram');
";

/// One difference between a snapshot and the one before it.
#[derive(Debug, Clone)]
pub enum Change {
    /// The path is new, or its contents changed. If it was a folder, everything below is gone.
    Put(Node),
    /// The path looks like this now. Starts a new version only if that's different.
    Sync(Node),
    /// The path and everything below it looks exactly like this now.
    SyncTree(String, Vec<Node>),
    /// The path and everything below it is gone.
    Remove(String),
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub path: String,
    pub name: String,
    pub kind: Kind,
    pub size: u64,
    pub mtime_ns: i64,
    /// First and last remaining snapshots showing this version.
    pub first: Point,
    pub last: Point,
    /// A snapshot that really holds this version. Small backups in between don't.
    pub source: String,
    pub current: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Point {
    pub id: String,
    pub time_ns: i64,
}

/// How to put a folder back together from a full backup and the small ones after it.
#[derive(Debug, Default)]
pub struct FolderPlan {
    /// The full backup to start from, if the folder is in it.
    pub base: Option<String>,
    /// In the base, but not wanted. Deepest first.
    pub stale: Vec<Entry>,
    /// Wanted, but missing from the base or different there.
    pub newer: Vec<Entry>,
}

pub struct Catalog {
    db: Connection,
}

/// The timeline is missing snapshots, so an old version could pass for the latest.
#[derive(Debug)]
pub struct Incomplete;

impl std::fmt::Display for Incomplete {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("Fernback is still putting the timeline together. Try again soon")
    }
}

impl std::error::Error for Incomplete {}

fn kind_code(kind: Kind) -> i64 {
    match kind {
        Kind::File => 0,
        Kind::Dir => 1,
        Kind::Symlink => 2,
        Kind::Other => 3,
    }
}

fn split(path: &str) -> Option<(&str, &str)> {
    if path == "/" {
        return None;
    }
    let (parent, name) = path.rsplit_once('/')?;
    Some((if parent.is_empty() { "/" } else { parent }, name))
}

/// For queries that aren't about one moment.
const LATEST: &str = "9223372036854775807";

/// The snapshot to read a version from, when looking at snapshot number `at`. The nearest
/// full one is best, since folders are restored from it too. Failing that, the snapshot
/// that introduced the version. Small ones in between show it, but don't hold it.
fn source(at: &str) -> String {
    format!(
        "coalesce(
            (SELECT seq FROM snapshots WHERE full AND seq BETWEEN v.first AND min(ifnull(v.last, {LATEST}), {at})
             ORDER BY seq DESC LIMIT 1),
            (SELECT seq FROM snapshots WHERE seq = v.first),
            (SELECT min(seq) FROM snapshots WHERE full AND seq BETWEEN v.first AND ifnull(v.last, {LATEST})))"
    )
}

// The snapshots at each end are looked up because cleanup may have removed the originals.
fn entry_sql(at: &str) -> String {
    format!(
        "SELECT p.path, p.name, v.kind, v.size, v.mtime_ns, a.id, a.time_ns, b.id, b.time_ns, v.last IS NULL, c.id
         FROM versions v JOIN paths p ON p.id = v.path_id
         JOIN snapshots a ON a.seq = (SELECT min(seq) FROM snapshots WHERE seq >= v.first)
         JOIN snapshots b ON b.seq = (SELECT max(seq) FROM snapshots WHERE seq <= ifnull(v.last, {LATEST}))
         JOIN snapshots c ON c.seq = {}",
        source(at)
    )
}

const NEWEST: &str = "v.id = (SELECT id FROM versions WHERE path_id = p.id ORDER BY first DESC LIMIT 1)";

const BELOW: &str = "WITH RECURSIVE below(id) AS (
    SELECT id FROM paths WHERE path = ?1 UNION ALL SELECT p.id FROM paths p JOIN below ON p.parent = below.id)";

/// Current files anywhere below folder ?1, which has no slash at the end. Their paths sort
/// between "folder/" and "folder0", since "0" comes right after "/".
const INSIDE: &str = "p.path > ?1 || '/' AND p.path < ?1 || '0' AND v.last IS NULL AND v.kind = 0";

fn kind_from(code: i64) -> Kind {
    match code {
        0 => Kind::File,
        1 => Kind::Dir,
        2 => Kind::Symlink,
        _ => Kind::Other,
    }
}

fn entry(row: &Row) -> rusqlite::Result<Entry> {
    Ok(Entry {
        path: row.get(0)?,
        name: row.get(1)?,
        kind: kind_from(row.get(2)?),
        size: row.get::<_, i64>(3)? as u64,
        mtime_ns: row.get(4)?,
        first: Point { id: row.get(5)?, time_ns: row.get(6)? },
        last: Point { id: row.get(7)?, time_ns: row.get(8)? },
        current: row.get(9)?,
        source: row.get(10)?,
    })
}

/// Finds a path's id, adding it and any missing parents.
fn path_id(tx: &Transaction, parents: &mut HashMap<String, i64>, path: &str) -> Result<i64> {
    if let Some(id) = parents.get(path) {
        return Ok(*id);
    }
    let found = tx.prepare_cached("SELECT id FROM paths WHERE path = ?")?.query_row([path], |r| r.get(0)).optional()?;
    if let Some(id) = found {
        return Ok(id);
    }
    let (parent, name) = match split(path) {
        Some((parent, name)) => {
            let id = path_id(tx, parents, parent)?;
            parents.insert(parent.to_owned(), id);
            (Some(id), name)
        }
        None => (None, path),
    };
    tx.prepare_cached("INSERT INTO paths(parent, name, path) VALUES (?, ?, ?)")?
        .execute(params![parent, name, path])?;
    let id = tx.last_insert_rowid();
    tx.prepare_cached("INSERT INTO names(rowid, name) VALUES (?, ?)")?.execute(params![id, name])?;
    Ok(id)
}

/// Ends the current versions of a path and everything below it, just before snapshot `seq`.
fn close_tree(tx: &Transaction, path_id: i64, seq: i64) -> Result<()> {
    tx.prepare_cached(
        "WITH RECURSIVE below(id) AS (SELECT ?1 UNION ALL SELECT p.id FROM paths p JOIN below ON p.parent = below.id)
         UPDATE versions SET last = ?2 - 1 WHERE last IS NULL AND path_id IN (SELECT id FROM below)",
    )?
    .execute([path_id, seq])?;
    Ok(())
}

fn put(tx: &Transaction, parents: &mut HashMap<String, i64>, seq: i64, node: &Node, always: bool) -> Result<()> {
    let id = path_id(tx, parents, &node.path)?;
    let old: Option<(i64, i64, i64)> = tx
        .prepare_cached("SELECT kind, size, mtime_ns FROM versions WHERE path_id = ? AND last IS NULL")?
        .query_row([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .optional()?;
    if let Some((kind, size, mtime)) = old {
        let kind = kind_from(kind);
        // A folder's own date changes whenever its contents do, so it doesn't count.
        let same = kind == node.kind && (kind == Kind::Dir || (size, mtime) == (node.size as i64, node.mtime_ns));
        if same && !always {
            return Ok(());
        }
        if kind == Kind::Dir && node.kind != Kind::Dir {
            close_tree(tx, id, seq)?;
        } else {
            tx.prepare_cached("UPDATE versions SET last = ? - 1 WHERE path_id = ? AND last IS NULL")?
                .execute([seq, id])?;
        }
        // Two changes to one path in the same snapshot would leave an empty range behind.
        tx.prepare_cached("DELETE FROM versions WHERE path_id = ? AND last < first")?.execute([id])?;
    }
    tx.prepare_cached("INSERT INTO versions(path_id, first, kind, size, mtime_ns) VALUES (?, ?, ?, ?, ?)")?
        .execute(params![id, seq, kind_code(node.kind), node.size as i64, node.mtime_ns])?;
    Ok(())
}

impl Catalog {
    /// Opens the catalog. One from another version of Fernback is cleared, to be rebuilt.
    pub fn open(file: &Path) -> Result<Self> {
        let db = Connection::open(file).with_context(|| format!("could not open {}", file.display()))?;
        db.pragma_update(None, "journal_mode", "WAL")?;
        db.pragma_update(None, "synchronous", "NORMAL")?;
        db.set_prepared_statement_cache_capacity(64);
        let mut catalog = Self { db };
        let version: i64 = catalog.db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version != SCHEMA_VERSION {
            catalog.clear()?;
        }
        Ok(catalog)
    }

    /// Opens the catalog without changing it, even while a backup adds to it.
    pub fn open_to_read(file: &Path) -> Result<Self> {
        if !file.exists() {
            bail!("there are no backups yet");
        }
        // Even a reader has to update the write-ahead log's index, so this can't be a read-only connection.
        let db = Connection::open_with_flags(file, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
        db.pragma_update(None, "query_only", true)?;
        // Until this is closed, it shows the timeline as it is now, whatever is added meanwhile.
        db.execute_batch("BEGIN")?;
        let version: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        // SQLite's own default: the file was made a moment ago, and is still empty.
        if version == 0 {
            return Err(Incomplete.into());
        }
        if version != SCHEMA_VERSION {
            bail!("the timeline is from another version of Fernback. It will be rebuilt by the next backup");
        }
        if !db.query_row("SELECT yes FROM whole", [], |r| r.get::<_, bool>(0))? {
            return Err(Incomplete.into());
        }
        Ok(Self { db })
    }

    pub fn clear(&mut self) -> Result<()> {
        let tx = self.db.transaction()?;
        tx.execute_batch(
            "DROP TABLE IF EXISTS names; DROP TABLE IF EXISTS versions;
             DROP TABLE IF EXISTS paths; DROP TABLE IF EXISTS snapshots; DROP TABLE IF EXISTS skipped;
             DROP TABLE IF EXISTS whole;",
        )?;
        tx.execute_batch(SCHEMA)?;
        tx.pragma_update(None, "user_version", SCHEMA_VERSION)?;
        Ok(tx.commit()?)
    }

    /// Notes whether every snapshot has been added. Until then, the timeline can't be read.
    pub fn set_whole(&self, yes: bool) -> Result<()> {
        self.db.execute("UPDATE whole SET yes = ?1 WHERE yes != ?1", [yes])?;
        Ok(())
    }

    /// Oldest first.
    pub fn snapshots(&self) -> Result<Vec<Point>> {
        let mut query = self.db.prepare("SELECT id, time_ns FROM snapshots ORDER BY seq")?;
        let rows = query.query_map([], |r| Ok(Point { id: r.get(0)?, time_ns: r.get(1)? }))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// As `snapshots`, and whether each one is a full backup.
    pub fn snapshots_with_kind(&self) -> Result<Vec<(Point, bool)>> {
        let mut query = self.db.prepare("SELECT id, time_ns, full FROM snapshots ORDER BY seq")?;
        let rows = query.query_map([], |r| Ok((Point { id: r.get(0)?, time_ns: r.get(1)? }, r.get(2)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Adds a snapshot, given what changed since the previous one. All or nothing.
    pub fn add_snapshot(
        &mut self,
        snapshot: &Snapshot,
        fill: impl FnOnce(&mut dyn FnMut(Change) -> Result<()>) -> Result<()>,
    ) -> Result<()> {
        let tx = self.db.transaction()?;
        let seq: i64 = tx.query_row("SELECT ifnull(max(seq), 0) + 1 FROM snapshots", [], |r| r.get(0))?;
        tx.execute(
            "INSERT INTO snapshots(seq, id, time_ns, full) VALUES (?, ?, ?, ?)",
            params![seq, snapshot.id, snapshot.time_ns, snapshot.partial.is_none()],
        )?;
        let mut parents = HashMap::new();
        fill(&mut |change| {
            match change {
                Change::Put(node) => put(&tx, &mut parents, seq, &node, true)?,
                Change::Sync(node) => put(&tx, &mut parents, seq, &node, false)?,
                Change::Remove(path) => {
                    let id = path_id(&tx, &mut parents, &path)?;
                    close_tree(&tx, id, seq)?;
                }
                Change::SyncTree(path, nodes) => {
                    let mut gone = tx
                        .prepare_cached(&format!(
                            "{BELOW} SELECT p.path, p.id FROM below JOIN paths p ON p.id = below.id
                             JOIN versions v ON v.path_id = p.id AND v.last IS NULL"
                        ))?
                        .query_map([&path], |r| Ok((r.get(0)?, r.get(1)?)))?
                        .collect::<rusqlite::Result<HashMap<String, i64>>>()?;
                    for node in &nodes {
                        gone.remove(&node.path);
                    }
                    for id in gone.into_values() {
                        close_tree(&tx, id, seq)?;
                    }
                    for node in &nodes {
                        put(&tx, &mut parents, seq, node, false)?;
                    }
                }
            }
            Ok(())
        })?;
        Ok(tx.commit()?)
    }

    /// Forgets snapshots that were cleaned up, and versions no remaining snapshot holds.
    pub fn remove_snapshots(&mut self, ids: &[String]) -> Result<()> {
        if ids.is_empty() {
            return Ok(());
        }
        let tx = self.db.transaction()?;
        for id in ids {
            tx.prepare_cached("DELETE FROM snapshots WHERE id = ?")?.execute([id])?;
        }
        tx.execute(&format!("DELETE FROM versions AS v WHERE {} IS NULL", source(LATEST)), [])?;
        Ok(tx.commit()?)
    }

    fn seq(&self, snapshot: Option<&str>) -> Result<i64> {
        let Some(prefix) = snapshot else {
            let latest: Option<i64> = self.db.query_row("SELECT max(seq) FROM snapshots", [], |r| r.get(0))?;
            return latest.context("there are no backups yet");
        };
        let mut query = self.db.prepare("SELECT seq FROM snapshots WHERE substr(id, 1, length(?1)) = ?1 LIMIT 2")?;
        let found = query.query_map([prefix], |r| r.get(0))?.collect::<rusqlite::Result<Vec<i64>>>()?;
        match found[..] {
            [seq] if !prefix.is_empty() => Ok(seq),
            [] => bail!("no snapshot {prefix:?}"),
            _ => bail!("snapshot {prefix:?} is ambiguous"),
        }
    }

    fn entries(&self, at: &str, tail: &str, params: impl rusqlite::Params) -> Result<Vec<Entry>> {
        let mut query = self.db.prepare_cached(&format!("{} {tail}", entry_sql(at)))?;
        let rows = query.query_map(params, entry)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// A folder's contents as of a snapshot, or the latest.
    pub fn children(&self, dir: &str, snapshot: Option<&str>) -> Result<Vec<Entry>> {
        self.entries(
            "?2",
            "WHERE p.parent = (SELECT id FROM paths WHERE path = ?1) AND v.first <= ?2
             AND (v.last IS NULL OR v.last >= ?2) ORDER BY p.name",
            params![dir, self.seq(snapshot)?],
        )
    }

    /// One path as of a snapshot, or the latest.
    pub fn get(&self, path: &str, snapshot: Option<&str>) -> Result<Option<Entry>> {
        let found = self.entries(
            "?2",
            "WHERE p.path = ?1 AND v.first <= ?2 AND (v.last IS NULL OR v.last >= ?2)",
            params![path, self.seq(snapshot)?],
        )?;
        Ok(found.into_iter().next())
    }

    /// The newest full snapshot, and every path that small backups changed after it.
    pub fn since_full(&self) -> Result<Option<(String, HashSet<String>)>> {
        let full = self
            .db
            .query_row("SELECT seq, id FROM snapshots WHERE full ORDER BY seq DESC LIMIT 1", [], |r| {
                Ok((r.get::<_, i64>(0)?, r.get(1)?))
            })
            .optional()?;
        let Some((seq, id)) = full else { return Ok(None) };
        let mut query = self.db.prepare(
            "SELECT p.path FROM versions v JOIN paths p ON p.id = v.path_id WHERE v.first > ?1 OR v.last >= ?1",
        )?;
        let paths = query.query_map([seq], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        Ok(Some((id, paths)))
    }

    /// Works out how to rebuild a folder as of a snapshot, or the latest.
    pub fn folder_plan(&self, path: &str, snapshot: Option<&str>) -> Result<FolderPlan> {
        let seq = self.seq(snapshot)?;
        let base: Option<(i64, String)> = self
            .db
            .query_row("SELECT seq, id FROM snapshots WHERE full AND seq <= ? ORDER BY seq DESC LIMIT 1", [seq], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .optional()?;
        let (base_seq, base) = base.context("the full backup this depends on is missing")?;
        let below = |at: &str, tail: &str, params: &[&dyn rusqlite::ToSql]| -> Result<Vec<Entry>> {
            let mut query =
                self.db.prepare_cached(&format!("{BELOW} {} WHERE v.path_id IN below AND {tail}", entry_sql(at)))?;
            Ok(query.query_map(params, entry)?.collect::<rusqlite::Result<_>>()?)
        };
        const SHOWN_IN_BASE: &str = "v.first <= ?2 AND (v.last IS NULL OR v.last >= ?2)";
        let in_base: bool = self.db.query_row(
            &format!(
                "SELECT EXISTS(SELECT 1 FROM versions v JOIN paths p ON p.id = v.path_id
                 WHERE p.path = ?1 AND v.kind = 1 AND {SHOWN_IN_BASE})"
            ),
            params![path, base_seq],
            |r| r.get(0),
        )?;
        let stale = if in_base {
            below(
                "?2",
                &format!(
                    "{SHOWN_IN_BASE} AND NOT EXISTS (SELECT 1 FROM versions n WHERE n.path_id = v.path_id
                     AND n.kind = v.kind AND n.first <= ?3 AND (n.last IS NULL OR n.last >= ?3))
                     ORDER BY length(p.path) DESC"
                ),
                &[&path, &base_seq, &seq],
            )?
        } else {
            vec![]
        };
        let shown = "v.first <= ?2 AND (v.last IS NULL OR v.last >= ?2)";
        let newer = if in_base {
            below("?2", &format!("{shown} AND v.first > ?3 ORDER BY length(p.path)"), &[&path, &seq, &base_seq])?
        } else {
            below("?2", &format!("{shown} ORDER BY length(p.path)"), &[&path, &seq])?
        };
        Ok(FolderPlan { base: in_base.then_some(base), stale, newer })
    }

    /// Every version of a path, newest first.
    pub fn history(&self, path: &str) -> Result<Vec<Entry>> {
        self.entries(LATEST, "WHERE p.path = ? ORDER BY v.first DESC", [path])
    }

    /// The newest version of each path whose name contains `text`, including deleted files.
    pub fn search(&self, text: &str, limit: usize) -> Result<Vec<Entry>> {
        if text.chars().count() >= 3 {
            let phrase = format!("\"{}\"", text.replace('"', "\"\""));
            self.entries(
                LATEST,
                &format!("WHERE p.id IN (SELECT rowid FROM names WHERE names MATCH ?1) AND {NEWEST} LIMIT ?2"),
                params![phrase, limit as i64],
            )
        } else {
            // The index needs three characters, so shorter searches read every name.
            self.entries(
                LATEST,
                &format!("WHERE instr(lower(p.name), lower(?1)) > 0 AND {NEWEST} LIMIT ?2"),
                params![text, limit as i64],
            )
        }
    }

    /// Snapshots holding the newest version of a path, and of everything ever seen below it.
    pub fn newest_sources(&self, path: &str) -> Result<HashSet<String>> {
        let tail = format!("WHERE p.id IN ({BELOW} SELECT id FROM below) AND {NEWEST}");
        Ok(self.entries(LATEST, &tail, [path])?.into_iter().map(|e| e.source).collect())
    }

    /// The most recently modified files in the latest snapshot.
    pub fn recent_files(&self, since_ns: i64, limit: usize) -> Result<Vec<String>> {
        let mut query = self.db.prepare(
            "SELECT p.path FROM versions v JOIN paths p ON p.id = v.path_id
             WHERE v.last IS NULL AND v.kind = 0 AND v.mtime_ns >= ? ORDER BY v.mtime_ns DESC LIMIT ?",
        )?;
        Ok(query.query_map([since_ns, limit as i64], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?)
    }

    /// The files below a folder that changed last, newest first. Leaves out what programs keep for themselves.
    pub fn recent(&self, folder: &str, limit: usize) -> Result<Vec<Entry>> {
        // Only names below the folder count, so a hidden one can still be asked about.
        let hidden = ["/.", "/Library/", "/AppData/", ".photoslibrary/"]
            .map(|part| format!("AND instr(substr(p.path, length(?1) + 1), '{part}') = 0"))
            .join(" ");
        self.entries(
            LATEST,
            &format!(
                "WHERE v.id IN (
                     SELECT v.id FROM paths p JOIN versions v ON v.path_id = p.id WHERE {INSIDE} {hidden}
                         AND lower(p.name) NOT IN ('desktop.ini', 'thumbs.db') AND p.name NOT LIKE '~$%'
                         -- A date in the future would stay on top forever.
                         AND v.mtime_ns < (SELECT max(time_ns) FROM snapshots) + 1000000000
                     ORDER BY v.mtime_ns DESC LIMIT ?2)
                 ORDER BY v.mtime_ns DESC"
            ),
            params![folder.trim_end_matches('/'), limit as i64],
        )
    }

    /// How many files the latest snapshot has below a folder, and their size together.
    pub fn size(&self, folder: &str) -> Result<(u64, u64)> {
        Ok(self.db.query_row(
            &format!(
                "SELECT count(*), ifnull(sum(v.size), 0) FROM paths p JOIN versions v ON v.path_id = p.id
                 WHERE {INSIDE}"
            ),
            [folder.trim_end_matches('/')],
            |r| Ok((r.get::<_, i64>(0)? as u64, r.get::<_, i64>(1)? as u64)),
        )?)
    }

    /// Damaged snapshots that were left out of the timeline.
    pub fn skipped(&self) -> Result<HashSet<String>> {
        let mut query = self.db.prepare("SELECT id FROM skipped")?;
        Ok(query.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?)
    }

    pub fn skip(&self, snapshot: &str) -> Result<()> {
        self.db.execute("INSERT OR IGNORE INTO skipped(id) VALUES (?)", [snapshot])?;
        Ok(())
    }

    /// Random files from the latest snapshot.
    pub fn sample_files(&self, count: usize) -> Result<Vec<Entry>> {
        self.entries(
            LATEST,
            "WHERE v.id IN (SELECT id FROM versions WHERE last IS NULL AND kind = 0 ORDER BY random() LIMIT ?)",
            [count as i64],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(path: &str, size: u64) -> Change {
        Change::Put(Node { path: path.into(), kind: Kind::File, size, mtime_ns: size as i64 })
    }
    fn folder(path: &str) -> Change {
        Change::Put(Node { path: path.into(), kind: Kind::Dir, size: 0, mtime_ns: 0 })
    }
    fn snap(n: i64) -> Snapshot {
        Snapshot {
            id: format!("snap{n}"),
            time_ns: n,
            number: n as u64,
            computer: "mac".into(),
            sources: vec!["/".into()],
            partial: None,
        }
    }
    fn catalog(days: &[Vec<Change>]) -> (tempfile::TempDir, Catalog) {
        let dir = tempfile::tempdir().unwrap();
        let mut catalog = Catalog::open(&dir.path().join("c.db")).unwrap();
        for (n, day) in days.iter().enumerate() {
            catalog.add_snapshot(&snap(n as i64 + 1), |put| day.iter().cloned().try_for_each(put)).unwrap();
        }
        (dir, catalog)
    }

    #[test]
    fn keeps_versions_through_edits_deletion_and_return() {
        let (_dir, c) = catalog(&[
            vec![file("/a/x.txt", 1)],
            vec![],
            vec![file("/a/x.txt", 2)],
            vec![Change::Remove("/a/x.txt".into())],
            vec![file("/a/x.txt", 3)],
        ]);
        let history: Vec<_> =
            c.history("/a/x.txt").unwrap().into_iter().map(|e| (e.size, e.first.id, e.last.id, e.current)).collect();
        assert_eq!(
            history,
            [
                (3, "snap5".into(), "snap5".into(), true),
                (2, "snap3".into(), "snap3".into(), false),
                (1, "snap1".into(), "snap2".into(), false),
            ]
        );
        assert!(c.get("/a/x.txt", Some("snap4")).unwrap().is_none());
        assert_eq!(c.get("/a/x.txt", Some("snap2")).unwrap().unwrap().size, 1);
    }

    #[test]
    fn cleanup_drops_only_versions_no_snapshot_holds() {
        let (_dir, mut c) = catalog(&[vec![file("/x", 1)], vec![file("/x", 2)], vec![], vec![file("/x", 3)]]);
        c.remove_snapshots(&["snap1".into(), "snap2".into()]).unwrap();
        let history = c.history("/x").unwrap();
        assert_eq!(history.iter().map(|e| e.size).collect::<Vec<_>>(), [3, 2]);
        // snap2 is gone, but snap3 still holds that version.
        assert_eq!(history[1].first.id, "snap3");
    }

    #[test]
    fn replacing_a_folder_ends_everything_below_it() {
        let (_dir, c) = catalog(&[
            vec![folder("/d"), folder("/d/deep"), file("/d/deep/one", 1), file("/dx/two", 1)],
            vec![file("/d", 5)],
        ]);
        assert!(c.get("/d/deep/one", None).unwrap().is_none());
        assert!(c.get("/d/deep/one", Some("snap1")).unwrap().is_some());
        assert!(c.get("/dx/two", None).unwrap().is_some());
    }

    #[test]
    fn a_failed_snapshot_leaves_no_trace() {
        let (_dir, mut c) = catalog(&[vec![file("/x", 1)]]);
        let result = c.add_snapshot(&snap(2), |put| {
            put(file("/x", 2))?;
            bail!("interrupted")
        });
        assert!(result.is_err());
        assert_eq!(c.snapshots().unwrap().len(), 1);
        assert_eq!(c.get("/x", None).unwrap().unwrap().size, 1);
    }

    #[test]
    fn a_timeline_that_is_still_being_made_says_so() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("c.db");
        let is_incomplete = || Catalog::open_to_read(&file).err().is_some_and(|e| e.is::<Incomplete>());
        Connection::open(&file).unwrap().pragma_update(None, "journal_mode", "WAL").unwrap();
        assert!(is_incomplete(), "before its tables exist");
        let catalog = Catalog::open(&file).unwrap();
        assert!(is_incomplete(), "before its snapshots are added");
        catalog.set_whole(true).unwrap();
        assert!(Catalog::open_to_read(&file).is_ok());
    }

    #[test]
    fn search_finds_deleted_files_and_odd_names() {
        let (_dir, c) = catalog(&[
            vec![file("/Tax \"2025\" *.pdf", 1), file("/日本語の本.txt", 1), file("/ab", 1)],
            vec![Change::Remove("/Tax \"2025\" *.pdf".into())],
        ]);
        let names = |q| c.search(q, 10).unwrap().into_iter().map(|e| e.name).collect::<Vec<_>>();
        assert_eq!(names("tax \"2025\" *"), ["Tax \"2025\" *.pdf"]);
        assert_eq!(names("日本語"), ["日本語の本.txt"]);
        assert_eq!(names("AB"), ["ab"]);
        assert!(names("missing").is_empty());
    }

    #[test]
    fn recent_shows_only_what_people_changed() {
        let day = 1_000_000_000;
        let (_dir, c) = catalog(&[
            vec![file("/a/old", 1), file("/a/gone", 2), file("/a/new", 3), folder("/a")],
            vec![file("/a/old", 4), Change::Remove("/a/gone".into())],
            vec![
                file("/a/.git/index", 5),
                file("/Users/ana/Library/x.plist", 6),
                file("/a/from the future", 3 * day),
                file("/a/Desktop.ini", 7),
                file("/a/~$letter.docx", 8),
            ],
        ]);
        let names = |folder, n| c.recent(folder, n).unwrap().into_iter().map(|e| e.name).collect::<Vec<_>>();
        assert_eq!(names("/", 10), ["old", "new"]);
        assert_eq!(names("/a", 1), ["old"]);
        assert_eq!(names("/a/.git", 5), ["index"]);
    }

    #[test]
    fn size_counts_only_what_is_still_there() {
        let (_dir, c) = catalog(&[
            vec![folder("/a"), file("/a/x", 1), file("/a/b/y", 2), file("/a b", 4), file("/a0", 8), file("/a/z", 16)],
            vec![file("/a/x", 32), Change::Remove("/a/z".into())],
        ]);
        assert_eq!(c.size("/a").unwrap(), (2, 34));
        assert_eq!(c.size("/").unwrap(), (4, 46));
        assert_eq!(c.size("/missing").unwrap(), (0, 0));
    }
}
