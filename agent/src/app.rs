//! What Fernback does: back up, keep the timeline in step, restore, and prove restores work.

use crate::catalog::{Catalog, Change, Entry};
use crate::changes::{self, Changes, Marker};
use crate::engine::{BackupOutcome, DiffKind, Engine, Kind, Node, Snapshot, escape_pattern};
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
use std::fs::{self, File};
use std::io::{BufReader, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Scan everything at least this often, even if the system reports no changes.
const FULL_SCAN_EVERY: Duration = Duration::from_secs(24 * 60 * 60);
/// With changes in more folders than this, listing the whole snapshot is quicker.
const MAX_DIR_LOOKUPS: usize = 1000;

/// Skipped unless the user says otherwise. Each is a name, or names joined by `/`.
pub const DEFAULT_EXCLUDES: &[&str] =
    &[".DS_Store", ".Trash", ".Spotlight-V100", ".fseventsd", "node_modules", "Library/Caches"];

/// What to back up and where. Saved in the state folder.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Profile {
    pub repo: PathBuf,
    pub sources: Vec<PathBuf>,
    pub excludes: Vec<String>,
    pub password_file: Option<PathBuf>,
}

#[derive(Default, Serialize, Deserialize)]
struct State {
    marker: Option<Marker>,
    last_scan_secs: u64,
}

#[derive(Debug)]
pub enum BackupResult {
    Done(BackupOutcome),
    /// The system reports no changes since the last backup, so no scan was needed.
    NothingChanged,
}

#[derive(Debug, Default)]
pub struct Proof {
    /// Restored, and identical to the file on disk.
    pub matched: usize,
    /// Restored in full, but the file on disk has changed since, so it can't be compared.
    pub restored: usize,
    pub failed: Vec<String>,
}

pub struct App<E: Engine> {
    engine: E,
    profile: Profile,
    state_dir: PathBuf,
    catalog: Catalog,
    /// Held while the app is open, so backup and cleanup never overlap.
    _lock: File,
}

fn write_json(file: &Path, value: &impl Serialize) -> Result<()> {
    let dir = file.parent().context("file has no folder")?;
    let mut temp = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer_pretty(&mut temp, value)?;
    temp.flush()?;
    temp.as_file().sync_all()?;
    temp.persist(file)?;
    Ok(())
}

pub fn save_profile(state_dir: &Path, profile: &Profile) -> Result<()> {
    write_json(&state_dir.join("profile.json"), profile)
}

pub fn load_profile(state_dir: &Path) -> Result<Profile> {
    let file = state_dir.join("profile.json");
    let text = fs::read(&file).with_context(|| format!("Fernback isn't set up yet (no {})", file.display()))?;
    Ok(serde_json::from_slice(&text)?)
}

/// The path restic uses for a file: `/` separated, and `C:\x` becomes `/C/x`.
pub fn snapshot_path(path: &Path) -> Result<String> {
    let mut out = String::new();
    for part in path.components() {
        let name = match part {
            Component::RootDir | Component::CurDir => continue,
            Component::Prefix(p) => p.as_os_str().to_str().map(|s| s.trim_end_matches(':')),
            Component::Normal(name) => name.to_str(),
            Component::ParentDir => bail!("{} must not contain '..'", path.display()),
        };
        out.push('/');
        out.push_str(name.with_context(|| format!("{} is not valid Unicode", path.display()))?);
    }
    Ok(if out.is_empty() { "/".into() } else { out })
}

fn parent(path: &str) -> &str {
    match path.rsplit_once('/') {
        Some(("", _)) | None => "/",
        Some((parent, _)) => parent,
    }
}

fn is_excluded(path: &Path, excludes: &[String]) -> bool {
    let names: Vec<_> = path.components().filter_map(|c| c.as_os_str().to_str()).collect();
    excludes.iter().any(|pattern| {
        let wanted: Vec<_> = pattern.split('/').collect();
        names.windows(wanted.len()).any(|part| part == wanted)
    })
}

fn same_contents(a: &Path, b: &Path) -> Result<bool> {
    let (mut a, mut b) = (BufReader::new(File::open(a)?), BufReader::new(File::open(b)?));
    let (mut left, mut right) = ([0; 65536], [0; 65536]);
    loop {
        let n = a.read(&mut left)?;
        if n == 0 {
            return Ok(b.read(&mut right)? == 0);
        }
        if b.read_exact(&mut right[..n]).is_err() || left[..n] != right[..n] {
            return Ok(false);
        }
    }
}

fn mtime_ns(meta: &fs::Metadata) -> Option<i64> {
    let time = meta.modified().ok()?;
    match time.duration_since(UNIX_EPOCH) {
        Ok(after) => i64::try_from(after.as_nanos()).ok(),
        Err(before) => i64::try_from(before.duration().as_nanos()).ok().map(|n| -n),
    }
}

impl<E: Engine> App<E> {
    pub fn open(engine: E, profile: Profile, state_dir: &Path) -> Result<Self> {
        let lock = File::create(state_dir.join("lock"))?;
        lock.try_lock().ok().context("Fernback is already busy with this backup")?;
        let catalog = Catalog::open(&state_dir.join("catalog.db"))?;
        Ok(Self { engine, profile, state_dir: state_dir.to_owned(), catalog, _lock: lock })
    }

    pub fn catalog(&self) -> &Catalog {
        &self.catalog
    }

    fn state_file(&self) -> PathBuf {
        self.state_dir.join("state.json")
    }

    /// True only when the system is certain nothing we back up has changed.
    fn unchanged(&self) -> bool {
        let Some(state) = fs::read(self.state_file()).ok().and_then(|t| serde_json::from_slice::<State>(&t).ok())
        else {
            return false;
        };
        let last = UNIX_EPOCH + Duration::from_secs(state.last_scan_secs);
        // An error here means the clock went backwards.
        if SystemTime::now().duration_since(last).ok().is_none_or(|age| age >= FULL_SCAN_EVERY) {
            return false;
        }
        let Some(marker) = state.marker else { return false };
        match changes::since(&self.profile.sources, &marker) {
            Changes::Unknown => false,
            Changes::Paths(paths) => paths.iter().all(|path| {
                path.starts_with(&self.profile.repo)
                    || path.starts_with(&self.state_dir)
                    || is_excluded(path, &self.profile.excludes)
            }),
        }
    }

    /// Backs up, unless nothing changed. `full` always scans.
    pub fn backup(&mut self, full: bool) -> Result<BackupResult> {
        for source in &self.profile.sources {
            // An unplugged drive must not look like every file was deleted.
            fs::metadata(source).with_context(|| format!("can't read {}", source.display()))?;
        }
        if !full && self.unchanged() {
            // Skipping is only safe if the backup is really still there.
            let stored = self.engine.snapshots()?;
            if !stored.is_empty() {
                self.sync_with(stored)?;
                return Ok(BackupResult::NothingChanged);
            }
        }
        let marker = changes::marker(&self.profile.sources);
        let started = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
        let mut excludes = self.profile.excludes.clone();
        for own in [&self.profile.repo, &self.state_dir] {
            excludes.push(escape_pattern(own.to_str().context("path is not valid Unicode")?));
        }
        let outcome = self.engine.backup(&self.profile.sources, &excludes)?;
        // After a partial backup, forget the marker so the next run tries those files again.
        let state = State { marker: marker.filter(|_| outcome.errors.is_empty()), last_scan_secs: started };
        write_json(&self.state_file(), &state)?;
        self.sync()?;
        Ok(BackupResult::Done(outcome))
    }

    /// Brings the timeline in step with the snapshots that really exist.
    pub fn sync(&mut self) -> Result<()> {
        self.sync_with(self.engine.snapshots()?)
    }

    fn sync_with(&mut self, stored: Vec<Snapshot>) -> Result<()> {
        let known = self.catalog.snapshots()?;
        let is_stored = |id: &str| stored.iter().any(|s| s.id == id);
        let is_known = |id: &str| known.iter().any(|s| s.id == id);
        if let Some(last) = known.last() {
            let out_of_order = stored.iter().any(|s| !is_known(&s.id) && s.time_ns < last.time_ns);
            if out_of_order || !is_stored(&last.id) {
                self.catalog.clear()?;
                return self.sync_with(stored);
            }
        }
        let gone: Vec<_> = known.iter().filter(|s| !is_stored(&s.id)).map(|s| s.id.clone()).collect();
        self.catalog.remove_snapshots(&gone)?;
        let mut previous = known.last().map(|s| s.id.clone());
        for snapshot in stored.iter().filter(|s| !is_known(&s.id)) {
            let engine = &self.engine;
            self.catalog
                .add_snapshot(snapshot, |put| match &previous {
                    None => engine.list(&snapshot.id, None, &mut |node| put(Change::Put(node))),
                    Some(previous) => changes_between(engine, previous, &snapshot.id, put),
                })
                .with_context(|| format!("could not add snapshot {} to the timeline", snapshot.id))?;
            previous = Some(snapshot.id.clone());
        }
        Ok(())
    }

    /// Recreates the timeline from the backup alone.
    pub fn rebuild(&mut self) -> Result<()> {
        self.catalog.clear()?;
        self.sync()
    }

    /// Restores a path into `target`. Never overwrites: returns the name it used.
    pub fn restore(&self, path: &str, snapshot: Option<&str>, target: &Path) -> Result<PathBuf> {
        let entry = match self.catalog.get(path, snapshot)? {
            Some(entry) => entry,
            None if snapshot.is_none() && !self.catalog.history(path)?.is_empty() => {
                bail!("{path} was deleted. Choose a snapshot from its history to restore it")
            }
            None => bail!("{path} is not in that backup"),
        };
        if entry.name == "/" {
            bail!("choose a file or folder to restore");
        }
        fs::create_dir_all(target)?;
        // Restore beside the final location first, so a failure never leaves a half-written file there.
        let staging = tempfile::Builder::new().prefix(".fernback-restore-").tempdir_in(target)?;
        self.engine.restore(&entry.last.id, parent(path), std::slice::from_ref(&entry.name), staging.path())?;
        let restored = staging.path().join(&entry.name);
        fs::symlink_metadata(&restored).with_context(|| format!("restic did not restore {path}"))?;
        let final_path = free_name(target, &entry.name);
        fs::rename(&restored, &final_path)?;
        Ok(final_path)
    }

    /// Restores random files from the latest backup and compares them with the originals.
    pub fn prove(&self, count: usize) -> Result<Proof> {
        let entries = self.catalog.sample_files(count)?;
        let mut proof = Proof::default();
        let Some(snapshot) = entries.first().map(|e| e.last.id.clone()) else { return Ok(proof) };
        let staging = tempfile::tempdir()?;
        // One restore for all of them, since starting restic takes most of a second.
        let names: Vec<_> = entries.iter().map(|e| e.path.trim_start_matches('/').to_owned()).collect();
        let result = self.engine.restore(&snapshot, "/", &names, staging.path());
        for (entry, name) in entries.iter().zip(&names) {
            match self.compare(entry, &staging.path().join(name)) {
                Ok(true) => proof.matched += 1,
                Ok(false) => proof.restored += 1,
                Err(error) => proof.failed.push(format!("{}: {error:#}", entry.path)),
            }
        }
        // Files can look right even though restic reported a problem.
        if let Err(error) = result {
            proof.failed.push(format!("{error:#}"));
        }
        Ok(proof)
    }

    /// Ok(true) if identical to the original, Ok(false) if the original has since changed.
    fn compare(&self, entry: &Entry, restored: &Path) -> Result<bool> {
        let size = fs::metadata(restored).context("was not restored")?.len();
        if size != entry.size {
            bail!("restored {size} bytes, expected {}", entry.size);
        }
        let live = Path::new(&entry.path);
        let is_original = |meta: fs::Metadata| meta.len() == entry.size && mtime_ns(&meta) == Some(entry.mtime_ns);
        if !fs::metadata(live).is_ok_and(is_original) {
            return Ok(false);
        }
        if same_contents(live, restored)? {
            return Ok(true);
        }
        // It may have been edited while we were comparing.
        if fs::metadata(live).is_ok_and(is_original) { bail!("contents differ from the original") } else { Ok(false) }
    }
}

fn free_name(dir: &Path, name: &str) -> PathBuf {
    let taken = |p: &Path| fs::symlink_metadata(p).is_ok();
    let plain = dir.join(name);
    if !taken(&plain) {
        return plain;
    }
    let (stem, extension) = match name.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() => (stem, format!(".{extension}")),
        _ => (name, String::new()),
    };
    (1..)
        .map(|n| {
            dir.join(if n == 1 {
                format!("{stem} (restored){extension}")
            } else {
                format!("{stem} (restored {n}){extension}")
            })
        })
        .find(|p| !taken(p))
        .expect("some name is free")
}

/// Works out what changed between two neighbouring snapshots.
fn changes_between(
    engine: &impl Engine,
    from: &str,
    to: &str,
    put: &mut dyn FnMut(Change) -> Result<()>,
) -> Result<()> {
    let mut wanted = HashMap::new();
    let mut replaced = Vec::new();
    for diff in engine.diff(from, to)? {
        match diff.kind {
            DiffKind::Removed => put(Change::Remove(diff.path))?,
            DiffKind::Added | DiffKind::Modified | DiffKind::Metadata => {
                wanted.insert(diff.path, diff.kind);
            }
            DiffKind::TypeChanged => {
                // The engine doesn't report children here, so handle the whole tree ourselves.
                put(Change::RemoveTree(diff.path.clone()))?;
                replaced.push(diff.path);
            }
        }
    }
    let mut missing: BTreeSet<String> =
        wanted.iter().filter(|(_, kind)| **kind != DiffKind::Metadata).map(|(path, _)| path.clone()).collect();
    let mut each = |node: Node| {
        match wanted.get(&node.path) {
            None => return Ok(()),
            // A new date or permission isn't a new version, but a link pointing elsewhere is.
            Some(DiffKind::Metadata) if node.kind != Kind::Symlink => return Ok(()),
            Some(DiffKind::Metadata) => {}
            // Overlapping folder listings can mention a path twice.
            Some(_) if !missing.remove(&node.path) => return Ok(()),
            Some(_) => {}
        }
        put(Change::Put(node))
    };
    let dirs: BTreeSet<_> = wanted.keys().map(|path| parent(path).to_owned()).collect();
    if dirs.contains("/") || dirs.len() > MAX_DIR_LOOKUPS {
        engine.list(to, None, &mut each)?;
    } else if !dirs.is_empty() {
        engine.list_dirs(to, &dirs.into_iter().collect::<Vec<_>>(), &mut each)?;
    }
    if let Some(path) = missing.first() {
        bail!("{} changed paths were not found in the snapshot, such as {path}", missing.len());
    }
    for path in replaced {
        engine.list(to, Some(&path), &mut |node| {
            // The listing also includes the folders above.
            let inside = node.path == path || node.path.strip_prefix(&path).is_some_and(|rest| rest.starts_with('/'));
            if inside { put(Change::Put(node)) } else { Ok(()) }
        })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn excludes_match_whole_names() {
        let excludes = vec!["node_modules".to_owned(), "Library/Caches".to_owned()];
        let check = |p: &str| is_excluded(Path::new(p), &excludes);
        assert!(check("/u/app/node_modules/x/y.js"));
        assert!(check("/u/Library/Caches/a"));
        assert!(!check("/u/Library/Mail/Caches"));
        assert!(!check("/u/my_node_modules/x"));
    }

    #[test]
    fn restored_names_never_collide() {
        let dir = tempfile::tempdir().unwrap();
        for expected in ["a.tar.gz", "a.tar (restored).gz", "a.tar (restored 2).gz"] {
            let path = free_name(dir.path(), "a.tar.gz");
            assert_eq!(path, dir.path().join(expected));
            fs::write(path, "").unwrap();
        }
        fs::write(dir.path().join(".env"), "").unwrap();
        assert_eq!(free_name(dir.path(), ".env"), dir.path().join(".env (restored)"));
    }
}
