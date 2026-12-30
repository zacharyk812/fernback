//! The timeline: which version of each file existed in which snapshots.
//!
//! Each version is stored once with the range of snapshots it covers, so an hourly
//! backup where nothing changed adds one small row. The catalog holds nothing that
//! can't be rebuilt from the backup itself.

use crate::engine::{Kind, Node, Snapshot};
use anyhow::{Context, Result, bail};
use rusqlite::{Connection, OptionalExtension, Row, Transaction, params};
use std::collections::HashMap;
use std::path::Path;

const SCHEMA_VERSION: i64 = 1;
const SCHEMA: &str = "
CREATE TABLE snapshots(seq INTEGER PRIMARY KEY, id TEXT NOT NULL UNIQUE, time_ns INTEGER NOT NULL);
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
    /// The path is new, or its contents changed.
    Put(Node),
    Remove(String),
    /// The path and everything below it is gone. Used when a folder becomes a file.
    RemoveTree(String),
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub path: String,
    pub name: String,
    pub kind: Kind,
    pub size: u64,
    pub mtime_ns: i64,
    /// First and last remaining snapshots holding this version.
    pub first: Snapshot,
    pub last: Snapshot,
    pub current: bool,
}

pub struct Catalog {
    db: Connection,
}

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

// The snapshots at each end are looked up because cleanup may have removed the originals.
const ENTRY: &str = "
SELECT p.path, p.name, v.kind, v.size, v.mtime_ns, a.id, a.time_ns, b.id, b.time_ns, v.last IS NULL
FROM versions v JOIN paths p ON p.id = v.path_id
JOIN snapshots a ON a.seq = (SELECT min(seq) FROM snapshots WHERE seq >= v.first)
JOIN snapshots b ON b.seq = (SELECT max(seq) FROM snapshots WHERE seq <= ifnull(v.last, 9223372036854775807))
";

fn entry(row: &Row) -> rusqlite::Result<Entry> {
    Ok(Entry {
        path: row.get(0)?,
        name: row.get(1)?,
        kind: match row.get(2)? {
            0i64 => Kind::File,
            1 => Kind::Dir,
            2 => Kind::Symlink,
            _ => Kind::Other,
        },
        size: row.get::<_, i64>(3)? as u64,
        mtime_ns: row.get(4)?,
        first: Snapshot { id: row.get(5)?, time_ns: row.get(6)? },
        last: Snapshot { id: row.get(7)?, time_ns: row.get(8)? },
        current: row.get(9)?,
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

/// Ends the current version of a path just before snapshot `seq`.
fn close(tx: &Transaction, path_id: i64, seq: i64) -> Result<()> {
    tx.prepare_cached("UPDATE versions SET last = ? - 1 WHERE path_id = ? AND last IS NULL")?
        .execute([seq, path_id])?;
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

    pub fn clear(&mut self) -> Result<()> {
        let tx = self.db.transaction()?;
        tx.execute_batch(
            "DROP TABLE IF EXISTS names; DROP TABLE IF EXISTS versions;
             DROP TABLE IF EXISTS paths; DROP TABLE IF EXISTS snapshots;",
        )?;
        tx.execute_batch(SCHEMA)?;
        tx.pragma_update(None, "user_version", SCHEMA_VERSION)?;
        Ok(tx.commit()?)
    }

    /// Oldest first.
    pub fn snapshots(&self) -> Result<Vec<Snapshot>> {
        let mut query = self.db.prepare("SELECT id, time_ns FROM snapshots ORDER BY seq")?;
        let rows = query.query_map([], |r| Ok(Snapshot { id: r.get(0)?, time_ns: r.get(1)? }))?;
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
            "INSERT INTO snapshots(seq, id, time_ns) VALUES (?, ?, ?)",
            params![seq, snapshot.id, snapshot.time_ns],
        )?;
        let mut parents = HashMap::new();
        fill(&mut |change| {
            match change {
                Change::Put(node) => {
                    let id = path_id(&tx, &mut parents, &node.path)?;
                    close(&tx, id, seq)?;
                    tx.prepare_cached(
                        "INSERT INTO versions(path_id, first, kind, size, mtime_ns) VALUES (?, ?, ?, ?, ?)",
                    )?
                    .execute(params![
                        id,
                        seq,
                        kind_code(node.kind),
                        node.size as i64,
                        node.mtime_ns
                    ])?;
                }
                Change::Remove(path) => {
                    let id = path_id(&tx, &mut parents, &path)?;
                    close(&tx, id, seq)?;
                }
                Change::RemoveTree(path) => {
                    let id = path_id(&tx, &mut parents, &path)?;
                    tx.prepare_cached(
                        "WITH RECURSIVE below(id) AS (
                             SELECT ?1 UNION ALL SELECT p.id FROM paths p JOIN below ON p.parent = below.id)
                         UPDATE versions SET last = ?2 - 1 WHERE last IS NULL AND path_id IN (SELECT id FROM below)",
                    )?
                    .execute([id, seq])?;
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
        tx.execute(
            "DELETE FROM versions WHERE NOT EXISTS (
                 SELECT 1 FROM snapshots WHERE seq BETWEEN first AND ifnull(last, 9223372036854775807))",
            [],
        )?;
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

    fn entries(&self, tail: &str, params: impl rusqlite::Params) -> Result<Vec<Entry>> {
        let mut query = self.db.prepare_cached(&format!("{ENTRY} {tail}"))?;
        let rows = query.query_map(params, entry)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// A folder's contents as of a snapshot, or the latest.
    pub fn children(&self, dir: &str, snapshot: Option<&str>) -> Result<Vec<Entry>> {
        self.entries(
            "WHERE p.parent = (SELECT id FROM paths WHERE path = ?1) AND v.first <= ?2
             AND (v.last IS NULL OR v.last >= ?2) ORDER BY p.name",
            params![dir, self.seq(snapshot)?],
        )
    }

    /// One path as of a snapshot, or the latest.
    pub fn get(&self, path: &str, snapshot: Option<&str>) -> Result<Option<Entry>> {
        let found = self.entries(
            "WHERE p.path = ?1 AND v.first <= ?2 AND (v.last IS NULL OR v.last >= ?2)",
            params![path, self.seq(snapshot)?],
        )?;
        Ok(found.into_iter().next())
    }

    /// Every version of a path, newest first.
    pub fn history(&self, path: &str) -> Result<Vec<Entry>> {
        self.entries("WHERE p.path = ? ORDER BY v.first DESC", [path])
    }

    /// The newest version of each path whose name contains `text`, including deleted files.
    pub fn search(&self, text: &str, limit: usize) -> Result<Vec<Entry>> {
        const NEWEST: &str = "v.id = (SELECT id FROM versions WHERE path_id = p.id ORDER BY first DESC LIMIT 1)";
        if text.chars().count() >= 3 {
            let phrase = format!("\"{}\"", text.replace('"', "\"\""));
            self.entries(
                &format!("WHERE p.id IN (SELECT rowid FROM names WHERE names MATCH ?1) AND {NEWEST} LIMIT ?2"),
                params![phrase, limit as i64],
            )
        } else {
            // The index needs three characters, so shorter searches read every name.
            self.entries(
                &format!("WHERE instr(lower(p.name), lower(?1)) > 0 AND {NEWEST} LIMIT ?2"),
                params![text, limit as i64],
            )
        }
    }

    /// Random files from the latest snapshot.
    pub fn sample_files(&self, count: usize) -> Result<Vec<Entry>> {
        self.entries(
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
    fn snap(n: i64) -> Snapshot {
        Snapshot { id: format!("snap{n}"), time_ns: n }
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
            vec![file("/d/deep/one", 1), file("/dx/two", 1)],
            vec![Change::RemoveTree("/d".into()), file("/d", 5)],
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
}
