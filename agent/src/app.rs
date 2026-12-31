//! What Fernback does: back up, keep the timeline in step, restore, and prove restores work.

use crate::catalog::{Catalog, Change, Entry};
use crate::changes::{self, Changes, Edit, Marker};
use crate::cleanup::{self, Removal};
use crate::engine::{
    BackupOutcome, Busy, DiffKind, Engine, Kind, Label, NoRoom, Node, Partial, Snapshot, escape_pattern,
};
use crate::plan::{self, Plan, Scope, is_excluded, mtime_ns};
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs::{self, File, TryLockError};
use std::io::{BufReader, ErrorKind, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Scan everything at least this often, to catch anything the system didn't report.
const FULL_SCAN_EVERY: Duration = Duration::from_secs(24 * 60 * 60);
/// Clocks on two computers sharing a backup can differ a little.
const FUTURE_LIMIT: Duration = Duration::from_secs(10 * 60);
/// With changes in more folders than this, listing the whole snapshot is quicker.
const MAX_DIR_LOOKUPS: usize = 1000;
/// The system reports an edit only when the file is closed. So files changed this recently are
/// checked directly, to catch those that stay open, such as databases and logs.
const RECENT: Duration = Duration::from_secs(7 * 24 * 60 * 60);
const MAX_RECENT: usize = 20_000;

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
    /// Tells this computer's backups from those of others in the same place. Never changes.
    #[serde(default = "default_computer")]
    pub computer: String,
}

fn default_computer() -> String {
    "computer".into()
}

#[derive(Serialize, Deserialize)]
struct State {
    /// The snapshot that was newest when `marker` was taken. Without it, the marker means nothing.
    snapshot: String,
    marker: Marker,
    /// What was being backed up. If any of it differs, the marker means nothing.
    scope: ScopeId,
    last_full_secs: u64,
    /// Files that couldn't be read, to try again.
    unreadable: Vec<PathBuf>,
}

/// Files missing from the newest snapshot because they couldn't be read. Cleanup keeps their last copy.
#[derive(Serialize, Deserialize)]
struct Unreadable {
    snapshot: String,
    /// `None` if the engine didn't say which files.
    paths: Option<Vec<PathBuf>>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
struct ScopeId {
    sources: Vec<PathBuf>,
    excludes: Vec<String>,
    /// Which folders these really are, in case one is swapped for another of the same name.
    ids: Vec<(u64, u64)>,
}

/// Saved inside each small backup, so the timeline can be rebuilt from the backup alone.
#[derive(Serialize, Deserialize)]
struct ChangeList {
    version: u32,
    files: Vec<String>,
    trees: Vec<String>,
    removed: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackupKind {
    /// Scanned everything.
    Full,
    /// Saved only what the system said had changed.
    Changes,
    /// Nothing had changed, so there is no new snapshot.
    Nothing,
}

#[derive(Debug)]
pub struct BackupReport {
    pub kind: BackupKind,
    pub snapshot_id: Option<String>,
    pub files: u64,
    pub bytes_added: u64,
    /// Files that are NOT backed up because they can't be read.
    pub unreadable: Vec<String>,
}

#[derive(Debug, Default)]
pub struct Proof {
    /// Restored, and identical to the file on disk.
    pub matched: usize,
    /// Restored in full, but the file on disk has changed since, so it can't be compared.
    pub restored: usize,
    pub failed: Vec<Failure>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Failure {
    /// Empty if the problem isn't about one file.
    pub path: String,
    pub error: String,
}

/// Reads the timeline and restores. Needs no lock, so it works during a backup.
pub struct View<E: Engine> {
    engine: E,
    catalog: Catalog,
}

pub struct App<E: Engine> {
    view: View<E>,
    profile: Profile,
    state_dir: PathBuf,
    warnings: Vec<String>,
    /// Sources that the current backup has to leave out, and why.
    missing: Vec<(PathBuf, String)>,
    /// For the next snapshot.
    next_number: u64,
    /// Held while the app is open, so backup and cleanup never overlap.
    _lock: File,
}

/// Locks a file until it's dropped, or fails with [`Busy`].
pub(crate) fn lock(path: &Path) -> Result<File> {
    let file = File::create(path)?;
    let started = Instant::now();
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(file),
            // A process that is just starting briefly shares the locks of the one that started it.
            Err(TryLockError::WouldBlock) if started.elapsed() < Duration::from_secs(1) => {
                std::thread::sleep(Duration::from_millis(20))
            }
            Err(TryLockError::WouldBlock) => return Err(Busy.into()),
            Err(TryLockError::Error(error)) => return Err(error.into()),
        }
    }
}

pub(crate) fn write_json(file: &Path, value: &impl Serialize) -> Result<()> {
    let dir = file.parent().context("file has no folder")?;
    let mut temp = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer_pretty(&mut temp, value)?;
    temp.flush()?;
    temp.as_file().sync_all()?;
    let mut tries = 0;
    loop {
        match temp.persist(file) {
            Ok(_) => return Ok(()),
            // Windows refuses while someone is reading the old file, which takes only a moment.
            Err(error) if cfg!(windows) && tries < 50 => {
                tries += 1;
                temp = error.file;
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(error) => return Err(error.into()),
        }
    }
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

/// The opposite of [`snapshot_path`].
fn disk_path(path: &str) -> PathBuf {
    if cfg!(windows)
        && let Some((drive, rest)) = path.trim_start_matches('/').split_once('/')
    {
        return PathBuf::from(format!("{drive}:\\{}", rest.replace('/', "\\")));
    }
    path.into()
}

fn parent(path: &str) -> &str {
    match path.rsplit_once('/') {
        Some(("", _)) | None => "/",
        Some((parent, _)) => parent,
    }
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

/// Identifies a folder. A file is often replaced when saved, so only its disk counts.
#[cfg(unix)]
fn folder_id(meta: &fs::Metadata) -> (u64, u64) {
    use std::os::unix::fs::MetadataExt;
    (meta.dev(), if meta.is_dir() { meta.ino() } else { 0 })
}

#[cfg(not(unix))]
fn folder_id(_: &fs::Metadata) -> (u64, u64) {
    (0, 0)
}

fn source_id(source: &Path) -> std::io::Result<(u64, u64)> {
    let meta = fs::metadata(source)?;
    if meta.is_dir() {
        fs::read_dir(source)?;
    }
    Ok(folder_id(&meta))
}

/// True if there's nothing in a folder that would be backed up.
fn is_empty(folder: &Path, excludes: &[String]) -> bool {
    fs::read_dir(folder)
        .is_ok_and(|items| items.filter_map(std::io::Result::ok).all(|item| is_excluded(&item.path(), excludes)))
}

/// Free and total bytes on the drive that holds `path`, if known.
#[cfg(unix)]
pub(crate) fn drive_space(path: &Path) -> Option<(u64, u64)> {
    let stats = rustix::fs::statvfs(path).ok()?;
    Some((stats.f_bavail * stats.f_frsize, stats.f_blocks * stats.f_frsize))
}

#[cfg(windows)]
pub(crate) fn drive_space(path: &Path) -> Option<(u64, u64)> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let path: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let (mut free, mut total) = (0, 0);
    // SAFETY: `path` ends with a zero, and everything outlives the call.
    let found = unsafe { GetDiskFreeSpaceExW(path.as_ptr(), &mut free, &mut total, std::ptr::null_mut()) };
    (found != 0).then_some((free, total))
}

fn is_full_due(state: &State) -> bool {
    let last_full = UNIX_EPOCH + Duration::from_secs(state.last_full_secs);
    // An error here means the clock went backwards.
    SystemTime::now().duration_since(last_full).ok().is_none_or(|age| age >= FULL_SCAN_EVERY)
}

/// Leaves out small backups whose base is missing. Their files are safe, but they can't show whole folders.
fn usable(stored: Vec<Snapshot>) -> Vec<Snapshot> {
    let mut keep: Vec<Snapshot> = Vec::with_capacity(stored.len());
    for snapshot in stored {
        let fits = match &snapshot.partial {
            None => true,
            Some(partial) => keep.last().is_some_and(|previous| previous.id == partial.base),
        };
        if fits {
            keep.push(snapshot);
        }
    }
    keep
}

impl<E: Engine> View<E> {
    pub fn open(engine: E, state_dir: &Path) -> Result<Self> {
        Ok(Self { engine, catalog: Catalog::open_to_read(&state_dir.join("catalog.db"))? })
    }

    pub fn catalog(&self) -> &Catalog {
        &self.catalog
    }

    /// Restores a path into `target`. Never overwrites: returns the name it used.
    pub fn restore(&self, path: &str, snapshot: Option<&str>, target: &Path) -> Result<PathBuf> {
        let entry = match self.catalog.get(path, snapshot)? {
            Some(entry) => entry,
            None if snapshot.is_none() && !self.catalog.history(path)?.is_empty() => {
                bail!("{path} isn't in the latest backup. Choose a snapshot from its history to restore it")
            }
            None => bail!("{path} is not in that backup"),
        };
        if entry.name == "/" {
            bail!("choose a file or folder to restore");
        }
        fs::create_dir_all(target)?;
        // Restore beside the final location first, so a failure never leaves a half-written file there.
        let staging = tempfile::Builder::new().prefix(".fernback-restore-").tempdir_in(target)?;
        let mut locked = Locked::default();
        if entry.kind == Kind::Dir {
            self.restore_folder(&entry, snapshot, staging.path(), &mut locked)?;
        } else {
            self.engine.restore(&entry.source, parent(path), std::slice::from_ref(&entry.name), staging.path())?;
        }
        let restored = staging.path().join(&entry.name);
        fs::symlink_metadata(&restored).with_context(|| format!("restic did not restore {path}"))?;
        let final_path = free_name(target, &entry.name);
        fs::rename(&restored, &final_path)?;
        locked.relock(&final_path)?;
        Ok(final_path)
    }

    /// Restores a folder from the last full backup, then applies what small backups changed since.
    fn restore_folder(&self, folder: &Entry, snapshot: Option<&str>, target: &Path, locked: &mut Locked) -> Result<()> {
        let root = target.join(&folder.name);
        let plan = self.catalog.folder_plan(&folder.path, snapshot)?;
        let above = parent(&folder.path);
        let inside = |entry: &Entry| entry.path[above.trim_end_matches('/').len() + 1..].to_owned();
        if let Some(base) = &plan.base {
            let restored = self.engine.restore(base, above, std::slice::from_ref(&folder.name), target);
            locked.unlock(&root)?;
            restored?;
        }
        for old in &plan.stale {
            let path = target.join(inside(old));
            if old.kind == Kind::Dir { fs::remove_dir(&path) } else { fs::remove_file(&path) }
                .with_context(|| format!("could not take out {}, which was deleted", old.path))?;
        }
        let mut by_source = BTreeMap::<&str, Vec<String>>::new();
        for entry in plan.newer.iter().filter(|e| e.kind != Kind::Dir) {
            by_source.entry(&entry.source).or_default().push(inside(entry));
        }
        for (source, names) in &by_source {
            let restored = self.engine.restore(source, above, names, target);
            locked.unlock(&root)?;
            restored?;
        }
        for entry in &plan.newer {
            let path = target.join(inside(entry));
            if entry.kind == Kind::Dir {
                // Only empty folders are still missing. Naming them to the engine could bring back deleted files.
                fs::create_dir_all(&path)?;
            }
            fs::symlink_metadata(&path).with_context(|| format!("restic did not restore {}", entry.path))?;
        }
        Ok(())
    }
}

impl<E: Engine> App<E> {
    pub fn open(engine: E, profile: Profile, state_dir: &Path) -> Result<Self> {
        let lock = lock(&state_dir.join("lock"))?;
        let catalog = Catalog::open(&state_dir.join("catalog.db"))?;
        Ok(Self {
            view: View { engine, catalog },
            profile,
            state_dir: state_dir.to_owned(),
            warnings: vec![],
            missing: vec![],
            next_number: 1,
            _lock: lock,
        })
    }

    pub fn catalog(&self) -> &Catalog {
        &self.view.catalog
    }

    pub fn restore(&self, path: &str, snapshot: Option<&str>, target: &Path) -> Result<PathBuf> {
        self.view.restore(path, snapshot, target)
    }

    /// Problems that didn't stop the work, but that the user should know about.
    pub fn take_warnings(&mut self) -> Vec<String> {
        std::mem::take(&mut self.warnings)
    }

    /// Finds the sources that are there and readable, and notes the others. An unplugged drive, or a
    /// folder we lost permission to, must not look like every file was deleted.
    fn check_sources(&mut self) -> Result<ScopeId> {
        let (mut sources, mut ids, mut missing, mut emptied) = (vec![], vec![], vec![], vec![]);
        let seen = self.load_seen();
        for source in &self.profile.sources {
            if is_excluded(source, &self.profile.excludes) {
                bail!("{} is inside a folder that Fernback skips", source.display());
            }
            match source_id(source) {
                // Where a drive was connected, an empty folder can stay behind.
                Ok(id)
                    if seen.get(source).is_some_and(|old| *old != id) && is_empty(source, &self.profile.excludes) =>
                {
                    emptied.push((source.clone(), "it was replaced by an empty folder. Is its drive connected?".into()))
                }
                Ok(id) => {
                    sources.push(source.clone());
                    ids.push(id);
                }
                Err(error) => missing.push((source.clone(), format!("not connected, or can't be read ({error})"))),
            }
        }
        // Inside another source, a missing folder is an ordinary deletion.
        missing.retain(|(path, _)| !sources.iter().any(|s| path.starts_with(s)));
        missing.extend(emptied);
        if sources.is_empty() {
            let Some((path, why)) = missing.first() else { bail!("there are no folders to back up") };
            bail!("can't read {}: {why}", path.display());
        }
        self.missing = missing;
        Ok(ScopeId { sources, excludes: self.profile.excludes.clone(), ids })
    }

    fn missing_messages(&self) -> Vec<String> {
        self.missing.iter().map(|(path, why)| format!("{}: {why}", path.display())).collect()
    }

    fn seen_file(&self) -> PathBuf {
        self.state_dir.join("sources.json")
    }

    /// Which folder each source was when it last had something in it.
    fn load_seen(&self) -> BTreeMap<PathBuf, (u64, u64)> {
        fs::read(self.seen_file()).ok().and_then(|text| serde_json::from_slice(&text).ok()).unwrap_or_default()
    }

    fn save_seen(&self, scope: &ScopeId) -> Result<()> {
        let mut seen = self.load_seen();
        let before = seen.clone();
        for (source, id) in scope.sources.iter().zip(&scope.ids) {
            if !is_empty(source, &self.profile.excludes) {
                seen.insert(source.clone(), *id);
            }
        }
        if seen != before { write_json(&self.seen_file(), &seen) } else { Ok(()) }
    }

    fn state_file(&self) -> PathBuf {
        self.state_dir.join("state.json")
    }

    fn load_state(&self) -> Option<State> {
        serde_json::from_slice(&fs::read(self.state_file()).ok()?).ok()
    }

    /// Backs up what changed, or everything if that's the only safe choice. `full` always scans.
    pub fn backup(&mut self, full: bool) -> Result<BackupReport> {
        let scope = self.check_sources()?;
        // This also makes sure the backup is really still there.
        self.sync()?;
        // Take the marker first, so changes made during the backup are seen next time.
        let marker = changes::marker(&scope.sources);
        let state = self.load_state();
        let full = full || state.as_ref().is_none_or(is_full_due);
        // A full backup is compared by size and date with files that small backups touched. Saving the
        // latest edits first covers any that kept both. Without small backups, contents are compared.
        let save_first = full && self.view.catalog.since_full()?.is_some_and(|(_, touched)| !touched.is_empty());
        if (!full || save_first)
            && let (Some(marker), Some(state)) = (&marker, state)
            && let Some(plan) = self.plan(&state, &scope)?
        {
            let report = self.backup_changes(state, plan, marker.clone())?;
            if !full {
                return Ok(report);
            }
        }
        self.recheck_skipped()?;
        let started = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
        let mut excludes = self.profile.excludes.clone();
        for own in [&self.profile.repo, &self.state_dir] {
            excludes.push(escape_pattern(own.to_str().context("path is not valid Unicode")?));
        }
        let parent = self.view.catalog.since_full()?.map(|(id, _)| id);
        let label = Label { number: self.next_number, parent, partial: None };
        let outcome = self.view.engine.backup(&scope.sources, &excludes, &label)?;
        self.finish(BackupKind::Full, outcome, marker, scope, started, vec![])
    }

    /// What a small backup needs to hold, or `None` if only a full one is safe.
    fn plan(&self, state: &State, scope: &ScopeId) -> Result<Option<Plan>> {
        // Changes since the marker only make sense on top of the snapshot it belongs to.
        let is_newest = self.view.catalog.snapshots()?.last().is_some_and(|s| s.id == state.snapshot);
        // The list of changes is stored in the state folder, so that must not be skipped.
        // A renamed source reports changes under its new name.
        let is_renamed = scope.sources.iter().any(|s| dunce::canonicalize(s).ok().as_ref() != Some(s));
        if !is_newest || state.scope != *scope || is_renamed || is_excluded(&self.state_dir, &self.profile.excludes) {
            return Ok(None);
        }
        let Changes::Edits(mut edits) = changes::since(&scope.sources, &state.marker) else { return Ok(None) };
        let recent = SystemTime::now().checked_sub(RECENT).and_then(|t| t.duration_since(UNIX_EPOCH).ok());
        let recent_ns = recent.map_or(0, |t| t.as_nanos() as i64);
        edits.extend(self.view.catalog.recent_files(recent_ns, MAX_RECENT)?.into_iter().map(|path| Edit {
            path: path.into(),
            renamed: false,
            created: false,
            metadata_only: true,
        }));
        let scope = Scope {
            sources: &scope.sources,
            excludes: &self.profile.excludes,
            own: [&self.profile.repo, &self.state_dir],
        };
        plan::plan(&scope, edits, &state.unreadable, &self.view.catalog)
    }

    fn backup_changes(&mut self, state: State, plan: Plan, marker: Marker) -> Result<BackupReport> {
        if plan.files.is_empty() && plan.trees.is_empty() && plan.removed.is_empty() {
            // Keep the old marker, so an edit that was slow to be reported is still seen next time.
            let mut unreadable = self.missing_messages();
            unreadable.extend(plan.unreadable.iter().map(|p| format!("{}: can't be read", p.display())));
            self.save_unreadable(&state.snapshot, Some(&plan.unreadable))?;
            write_json(&self.state_file(), &State { unreadable: plan.unreadable, ..state })?;
            return Ok(BackupReport {
                kind: BackupKind::Nothing,
                snapshot_id: None,
                files: 0,
                bytes_added: 0,
                unreadable,
            });
        }
        let names = |paths: &[PathBuf]| paths.iter().map(|p| snapshot_path(p)).collect::<Result<Vec<_>>>();
        let list = ChangeList {
            version: 1,
            files: names(&plan.files)?,
            trees: names(&plan.trees)?,
            removed: names(&plan.removed)?,
        };
        let mut file =
            tempfile::Builder::new().prefix("fernback-changes-").suffix(".json").tempfile_in(&self.state_dir)?;
        serde_json::to_writer(&mut file, &list)?;
        file.flush()?;
        let name = file.path().file_name().and_then(|n| n.to_str()).context("bad file name")?.to_owned();
        let partial = Some(Partial { base: state.snapshot, changes: name });
        let label = Label { number: self.next_number, parent: None, partial };
        let mut targets = plan.files;
        targets.extend(plan.trees);
        targets.push(file.path().to_owned());
        let mut outcome = self.view.engine.backup(&targets, &self.profile.excludes, &label)?;
        outcome.files = outcome.files.saturating_sub(1);
        self.finish(BackupKind::Changes, outcome, Some(marker), state.scope, state.last_full_secs, plan.unreadable)
    }

    fn finish(
        &mut self,
        kind: BackupKind,
        outcome: BackupOutcome,
        marker: Option<Marker>,
        scope: ScopeId,
        last_full_secs: u64,
        mut unreadable: Vec<PathBuf>,
    ) -> Result<BackupReport> {
        // If a source went away meanwhile, its files look deleted in this snapshot.
        let is_same = |(source, id): (&PathBuf, &_)| source_id(source).is_ok_and(|now| now == *id);
        if !scope.sources.iter().zip(&scope.ids).all(is_same) {
            self.view.engine.forget(std::slice::from_ref(&outcome.snapshot_id))?;
            bail!("a folder being backed up was disconnected or replaced, so this backup was thrown away");
        }
        let mut messages = self.missing_messages();
        messages.extend(unreadable.iter().map(|p| format!("{}: can't be read", p.display())));
        let mut can_retry = true;
        for error in outcome.errors {
            match error.path {
                // Temporary files often vanish mid-backup. Their removal is reported next time.
                Some(path) if fs::symlink_metadata(&path).is_err_and(|e| e.kind() == ErrorKind::NotFound) => continue,
                Some(path) => unreadable.push(path),
                None => can_retry = false,
            }
            messages.push(error.message);
        }
        self.save_seen(&scope)?;
        self.save_unreadable(&outcome.snapshot_id, can_retry.then_some(&unreadable))?;
        match marker {
            Some(marker) if can_retry => {
                let snapshot = outcome.snapshot_id.clone();
                write_json(&self.state_file(), &State { snapshot, marker, scope, last_full_secs, unreadable })?;
            }
            // Without a marker, the next backup is a full one.
            _ => self.forget_state()?,
        }
        self.sync()?;
        if self.view.catalog.skipped()?.contains(&outcome.snapshot_id) {
            // The drive didn't really save it. The next backup must send everything that's missing.
            self.forget_state()?;
            self.view.engine.forget(std::slice::from_ref(&outcome.snapshot_id))?;
            self.view.engine.repair()?;
            bail!("the backup drive lost some of what was just saved to it. It may be failing");
        }
        Ok(BackupReport {
            kind,
            snapshot_id: Some(outcome.snapshot_id),
            files: outcome.files,
            bytes_added: outcome.bytes_added,
            unreadable: messages,
        })
    }

    /// Makes the next backup a full one.
    fn forget_state(&self) -> Result<()> {
        match fs::remove_file(self.state_file()) {
            Err(e) if e.kind() != ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        }
    }

    fn unreadable_file(&self) -> PathBuf {
        self.state_dir.join("unreadable.json")
    }

    fn save_unreadable(&self, snapshot: &str, paths: Option<&Vec<PathBuf>>) -> Result<()> {
        let paths = paths.map(|paths| {
            let missing = self.missing.iter().map(|(path, _)| path);
            paths.iter().chain(missing).cloned().collect()
        });
        write_json(&self.unreadable_file(), &Unreadable { snapshot: snapshot.to_owned(), paths })
    }

    /// Deletes old snapshots that are no longer worth keeping. Their space is freed by `free_space`.
    pub fn cleanup(&mut self, dry_run: bool) -> Result<Removal> {
        self.sync()?;
        let known = self.view.catalog.snapshots()?;
        let Some(newest) = known.last() else { return Ok(Removal::default()) };
        let unreadable: Option<Unreadable> =
            fs::read(self.unreadable_file()).ok().and_then(|text| serde_json::from_slice(&text).ok());
        let Some(unreadable) = unreadable.filter(|u| u.snapshot == newest.id) else {
            bail!("nothing was deleted, because this computer didn't make the newest backup. Back up first");
        };
        let Some(paths) = unreadable.paths else {
            bail!("nothing was deleted, because some files couldn't be read and it isn't clear which");
        };
        // Damaged snapshots must not count as a day's good backup.
        let skipped = self.view.catalog.skipped()?;
        let stored: Vec<_> = self.view.engine.snapshots()?.into_iter().filter(|s| !skipped.contains(&s.id)).collect();
        let mut protected = HashSet::new();
        for path in &paths {
            protected.extend(self.view.catalog.newest_sources(&snapshot_path(path)?)?);
        }
        if !paths.is_empty() {
            // The timeline can't tell what these hold, so they may have a last copy too.
            let is_known = |s: &Snapshot| known.iter().any(|k| k.id == s.id);
            protected.extend(stored.iter().filter(|s| !is_known(s)).map(|s| s.id.clone()));
        }
        let removal = cleanup::choose(&stored, &protected);
        if !dry_run && !removal.is_empty() {
            self.view.engine.forget(&removal.partial)?;
            self.view.engine.forget(&removal.full)?;
            self.sync()?;
        }
        Ok(removal)
    }

    /// Frees the space used by deleted snapshots. This can take a while.
    pub fn free_space(&self) -> Result<()> {
        self.view.engine.prune()
    }

    /// Brings the timeline in step with the snapshots that really exist.
    pub fn sync(&mut self) -> Result<()> {
        self.sync_with(self.view.engine.snapshots()?)
    }

    fn sync_with(&mut self, all: Vec<Snapshot>) -> Result<()> {
        let skipped = self.view.catalog.skipped()?;
        let stored = usable(all.iter().filter(|s| !skipped.contains(&s.id)).cloned().collect());
        let known = self.view.catalog.snapshots()?;
        self.next_number = all.iter().map(|s| s.number).max().unwrap_or(0) + 1;
        let is_stored = |id: &str| stored.iter().any(|s| s.id == id);
        let is_known = |id: &str| known.iter().any(|s| s.id == id);
        if let Some(last) = known.last() {
            let at = stored.iter().position(|s| s.id == last.id);
            // The timeline can only be added to at the end.
            if at.is_none_or(|at| stored[..at].iter().any(|s| !is_known(&s.id))) {
                self.view.catalog.clear()?;
                return self.sync_with(all);
            }
        }
        let gone: Vec<_> = known.iter().filter(|s| !is_stored(&s.id)).map(|s| s.id.clone()).collect();
        self.view.catalog.remove_snapshots(&gone)?;
        let new: Vec<_> = stored.iter().filter(|s| !is_known(&s.id)).collect();
        // While older ones are added, those must not pass for the latest.
        if new.len() > 1 {
            self.view.catalog.set_whole(false)?;
        }
        for snapshot in new {
            let engine = &self.view.engine;
            let since_full = self.view.catalog.since_full()?;
            let added = self.view.catalog.add_snapshot(snapshot, |put| match (&snapshot.partial, since_full) {
                (Some(partial), _) => add_changes(engine, &snapshot.id, partial, put),
                (None, None) => engine.list(&snapshot.id, None, &mut |node| put(Change::Put(node))),
                (None, Some((full, touched))) => add_full(engine, &full, touched, &snapshot.id, put),
            });
            if let Err(error) = added {
                // If storage is unreachable this fails too, and the snapshot itself may be fine.
                self.view.engine.snapshots()?;
                self.view.catalog.skip(&snapshot.id)?;
                self.warnings.push(format!("Snapshot {} is damaged and was left out: {error:#}", snapshot.id));
                // Start again without it, since later small backups may depend on it.
                return self.sync_with(all);
            }
        }
        self.view.catalog.set_whole(true)?;
        if let Some(last) = stored.last()
            && UNIX_EPOCH + Duration::from_nanos(last.time_ns.max(0) as u64) > SystemTime::now() + FUTURE_LIMIT
        {
            self.warnings.push("The newest snapshot is dated in the future. Check this computer's clock.".into());
        }
        Ok(())
    }

    /// Looks again at snapshots that couldn't be read, since the drive may only have hiccuped.
    fn recheck_skipped(&mut self) -> Result<()> {
        let skipped = self.view.catalog.skipped()?;
        if skipped.is_empty() {
            return Ok(());
        }
        let engine = &self.view.engine;
        let is_readable = |s: &Snapshot| match &s.partial {
            Some(partial) => add_changes(engine, &s.id, partial, &mut |_| Ok(())).is_ok(),
            None => engine.list(&s.id, None, &mut |_| Ok(())).is_ok(),
        };
        if engine.snapshots()?.iter().any(|s| skipped.contains(&s.id) && is_readable(s)) {
            self.rebuild()?;
        }
        Ok(())
    }

    /// Recreates the timeline from the backup alone.
    pub fn rebuild(&mut self) -> Result<()> {
        self.view.catalog.clear()?;
        self.sync()
    }

    /// Restores random files from the latest backup, plus the newest copies of those in `again`, and
    /// compares them with the originals. An error means the test couldn't run, not that it failed.
    pub fn prove(&self, count: usize, again: &[String]) -> Result<Proof> {
        let mut entries = BTreeMap::new();
        // Leave some space for everything else on this computer.
        let mut room = drive_space(&std::env::temp_dir()).map_or(u64::MAX, |(free, _)| free / 2);
        for path in again {
            // It may have left the latest backup, but that doesn't make its last copy good.
            let newest = self.view.catalog.history(path)?.into_iter().next();
            if let Some(entry) = newest.filter(|e| e.kind == Kind::File) {
                room = room.checked_sub(entry.size).ok_or(NoRoom)?;
                entries.insert(path.clone(), entry);
            }
        }
        let sample = self.view.catalog.sample_files(count)?;
        let had_files = !sample.is_empty();
        for entry in sample {
            if !entries.contains_key(&entry.path)
                && let Some(left) = room.checked_sub(entry.size)
            {
                room = left;
                entries.insert(entry.path.clone(), entry);
            }
        }
        if had_files && entries.is_empty() {
            return Err(NoRoom.into());
        }
        let mut by_source = BTreeMap::<String, Vec<Entry>>::new();
        for entry in entries.into_values() {
            by_source.entry(entry.source.clone()).or_default().push(entry);
        }
        let mut proof = Proof::default();
        for (snapshot, entries) in by_source {
            let staging = tempfile::tempdir()?;
            // One restore for all of them, since starting restic takes most of a second.
            let names: Vec<_> = entries.iter().map(|e| e.path.trim_start_matches('/').to_owned()).collect();
            let result = self.view.engine.restore(&snapshot, "/", &names, staging.path());
            if result.as_ref().is_err_and(|error| error.is::<NoRoom>()) {
                return Err(NoRoom.into());
            }
            for (entry, name) in entries.iter().zip(&names) {
                match self.compare(entry, &staging.path().join(name)) {
                    Ok(true) => proof.matched += 1,
                    Ok(false) => proof.restored += 1,
                    Err(error) => proof.failed.push(Failure { path: entry.path.clone(), error: format!("{error:#}") }),
                }
            }
            // Files can look right even though restic reported a problem.
            if let Err(error) = result {
                proof.failed.push(Failure { path: String::new(), error: format!("{error:#}") });
            }
        }
        Ok(proof)
    }

    /// Ok(true) if identical to the original, Ok(false) if the original has since changed.
    fn compare(&self, entry: &Entry, restored: &Path) -> Result<bool> {
        let size = fs::metadata(restored).context("was not restored")?.len();
        if size != entry.size {
            bail!("restored {size} bytes, expected {}", entry.size);
        }
        let live = &disk_path(&entry.path);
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

/// Folders without write permission can't be moved or changed, so it's added while restoring.
#[derive(Default)]
struct Locked(BTreeMap<PathBuf, fs::Permissions>);

impl Locked {
    #[cfg(unix)]
    fn unlock(&mut self, root: &Path) -> Result<()> {
        use std::os::unix::fs::PermissionsExt;
        let mut folders = vec![root.to_owned()];
        while let Some(folder) = folders.pop() {
            let Ok(meta) = fs::symlink_metadata(&folder) else { continue };
            if !meta.is_dir() {
                continue;
            }
            let mode = meta.permissions().mode();
            if mode & 0o700 != 0o700 {
                fs::set_permissions(&folder, fs::Permissions::from_mode(mode | 0o700))?;
                self.0.insert(folder.strip_prefix(root)?.to_owned(), meta.permissions());
            }
            for item in fs::read_dir(&folder)? {
                let item = item?;
                if item.file_type()?.is_dir() {
                    folders.push(item.path());
                }
            }
        }
        Ok(())
    }

    #[cfg(not(unix))]
    fn unlock(&mut self, _: &Path) -> Result<()> {
        Ok(())
    }

    /// Puts permissions back, deepest first.
    fn relock(self, root: &Path) -> Result<()> {
        for (path, permissions) in self.0.into_iter().rev() {
            let path = if path.as_os_str().is_empty() { root.to_owned() } else { root.join(path) };
            // It may have been a folder that was deleted later.
            if fs::symlink_metadata(&path).is_ok_and(|m| m.is_dir()) {
                fs::set_permissions(path, permissions)?;
            }
        }
        Ok(())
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

fn is_inside(path: &str, folder: &str) -> bool {
    folder == "/" || path == folder || path.strip_prefix(folder).is_some_and(|rest| rest.starts_with('/'))
}

/// Everything at and below a path. Restic also lists the folders above, which are left out.
fn list_tree(engine: &impl Engine, snapshot: &str, path: &str) -> Result<Vec<Node>> {
    let mut nodes = Vec::new();
    engine.list(snapshot, Some(path), &mut |node| {
        if is_inside(&node.path, path) {
            nodes.push(node);
        }
        Ok(())
    })?;
    Ok(nodes)
}

type Put<'a> = &'a mut dyn FnMut(Change) -> Result<()>;

/// Adds a small backup, following the list of changes stored inside it.
fn add_changes(engine: &impl Engine, snapshot: &str, partial: &Partial, put: Put) -> Result<()> {
    let mut nodes = Vec::new();
    engine.list(snapshot, None, &mut |node| {
        nodes.push(node);
        Ok(())
    })?;
    let list_path = nodes
        .iter()
        .find(|n| n.path.rsplit('/').next() == Some(partial.changes.as_str()))
        .map(|n| n.path.clone())
        .context("its list of changes is missing")?;
    let list: ChangeList = serde_json::from_slice(&engine.read(snapshot, &list_path)?)?;
    if list.version != 1 {
        bail!("it was made by a newer version of Fernback");
    }
    for path in list.removed {
        put(Change::Remove(path))?;
    }
    let files: HashSet<_> = list.files.into_iter().collect();
    let mut trees: HashMap<_, Vec<Node>> = list.trees.into_iter().map(|path| (path, vec![])).collect();
    // The folders above each change, but not those above Fernback's own list.
    let mut above = HashSet::new();
    for path in files.iter().chain(trees.keys()) {
        let mut at = parent(path);
        while at != "/" && above.insert(at.to_owned()) {
            at = parent(at);
        }
    }
    let mut single = Vec::new();
    for node in nodes {
        if files.contains(&node.path) {
            single.push(Change::Put(node));
        } else if above.contains(&node.path) {
            put(Change::Sync(node))?;
        } else {
            let mut at = node.path.as_str();
            while at != "/" && !trees.contains_key(at) {
                at = parent(at);
            }
            let at = at.to_owned();
            if let Some(tree) = trees.get_mut(&at) {
                tree.push(node);
            }
        }
    }
    single.into_iter().try_for_each(&mut *put)?;
    for (path, nodes) in trees {
        // A folder that vanished before it was read is reported again next time.
        if !nodes.is_empty() {
            put(Change::SyncTree(path, nodes))?;
        }
    }
    Ok(())
}

enum Wanted {
    /// The engine compared the contents, and they differ.
    Changed,
    /// Only metadata changed.
    Metadata,
    /// Small backups touched it since the last full one, so compare it with the timeline.
    Check,
}

/// Adds a full backup, given the last full one and the paths small backups touched in between.
fn add_full(engine: &impl Engine, from: &str, touched: HashSet<String>, to: &str, put: Put) -> Result<()> {
    let has_touched = !touched.is_empty();
    let mut wanted: HashMap<String, Wanted> = touched.into_iter().map(|path| (path, Wanted::Check)).collect();
    let mut replaced = Vec::new();
    let Ok(diffs) = engine.diff(from, to) else {
        // The older one may be damaged. This one can still be read by itself.
        return put(Change::SyncTree("/".into(), list_tree(engine, to, "/")?));
    };
    for diff in diffs {
        if diff.kind == DiffKind::TypeChanged {
            // The engine doesn't report what is inside here, so go through the whole tree.
            replaced.push(diff.path);
        } else if diff.kind == DiffKind::Removed {
            if !wanted.contains_key(&diff.path) {
                put(Change::Remove(diff.path))?;
            }
        } else {
            let kind = if diff.kind == DiffKind::Metadata { Wanted::Metadata } else { Wanted::Changed };
            wanted.entry(diff.path).or_insert(kind);
        }
    }
    let mut missing: BTreeSet<String> =
        wanted.iter().filter(|(_, kind)| !matches!(kind, Wanted::Metadata)).map(|(path, _)| path.clone()).collect();
    let mut each = |node: Node| {
        match wanted.get(&node.path) {
            // A new date or permission isn't a new version, but a link pointing elsewhere is.
            Some(Wanted::Metadata) if node.kind == Kind::Symlink => put(Change::Put(node)),
            Some(Wanted::Metadata) | None => Ok(()),
            // Overlapping folder listings can mention a path twice.
            Some(_) if !missing.remove(&node.path) => Ok(()),
            Some(Wanted::Check) => put(Change::Sync(node)),
            Some(Wanted::Changed) => put(Change::Put(node)),
        }
    };
    let dirs: BTreeSet<_> = wanted.keys().map(|path| parent(path).to_owned()).collect();
    // Folders that small backups touched may be gone, so they can't be asked for by name.
    if has_touched || dirs.contains("/") || dirs.len() > MAX_DIR_LOOKUPS {
        engine.list(to, None, &mut each)?;
    } else if !dirs.is_empty() {
        engine.list_dirs(to, &dirs.into_iter().collect::<Vec<_>>(), &mut each)?;
    }
    for path in missing {
        match wanted[&path] {
            Wanted::Check => put(Change::Remove(path))?,
            _ => bail!("changed paths were not found in the snapshot, such as {path}"),
        }
    }
    for path in replaced {
        let nodes = list_tree(engine, to, &path)?;
        put(Change::SyncTree(path, nodes))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(windows)]
    fn paths_survive_the_round_trip() {
        let path = Path::new(r"C:\Users\Ana\a.txt");
        assert_eq!(snapshot_path(path).unwrap(), "/C/Users/Ana/a.txt");
        assert_eq!(disk_path("/C/Users/Ana/a.txt"), path);
    }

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
