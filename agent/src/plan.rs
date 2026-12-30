//! Turns the system's list of edits into exactly what a small backup must contain.

use crate::app::snapshot_path;
use crate::catalog::Catalog;
use crate::changes::Edit;
use crate::engine::Kind;
use anyhow::Result;
use std::collections::{BTreeSet, HashMap};
use std::ffi::OsString;
use std::fs::{self, FileType};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;
use unicode_normalization::UnicodeNormalization;

/// With more changes than this, a full backup is simpler. Restic also stores every
/// path in the snapshot's header, which is read each time snapshots are listed.
const MAX_TARGETS: usize = 10_000;

#[derive(Debug, Default)]
pub struct Plan {
    pub files: Vec<PathBuf>,
    /// Folders to back up whole, because they are new or were moved here.
    pub trees: Vec<PathBuf>,
    pub removed: Vec<PathBuf>,
    /// Can't be read right now, so must be tried again next time.
    pub unreadable: Vec<PathBuf>,
}

pub struct Scope<'a> {
    pub sources: &'a [PathBuf],
    pub excludes: &'a [String],
    /// Fernback's own folders, which are never backed up.
    pub own: [&'a Path; 2],
}

enum Found {
    Gone,
    /// The disk treats the name as this one, which differs in case or accents.
    Alias(PathBuf),
    Dir,
    /// A file or link.
    Leaf,
    /// Sockets and the like, which wait for the next full backup.
    Special,
    Unreadable,
}

/// What is on disk, by exact name. Asking for a path directly isn't enough: Mac disks
/// ignore case, and a folder may have become a link to somewhere else.
#[derive(Default)]
struct Disk {
    folders: HashMap<PathBuf, std::result::Result<HashMap<OsString, FileType>, ErrorKind>>,
}

impl Disk {
    fn folder(&mut self, dir: &Path) -> &std::result::Result<HashMap<OsString, FileType>, ErrorKind> {
        self.folders.entry(dir.to_owned()).or_insert_with(|| {
            let read = || -> std::io::Result<_> {
                fs::read_dir(dir)?.map(|e| e.and_then(|e| Ok((e.file_name(), e.file_type()?)))).collect()
            };
            read().map_err(|e| e.kind())
        })
    }

    fn find(&mut self, source: &Path, path: &Path) -> Found {
        let rest = path.strip_prefix(source).expect("path is inside source");
        let mut at = source.to_owned();
        let mut parts = rest.iter().peekable();
        while let Some(name) = parts.next() {
            let kind = match self.folder(&at) {
                Ok(names) => names.get(name).copied(),
                Err(ErrorKind::NotFound | ErrorKind::NotADirectory) => return Found::Gone,
                Err(_) => return Found::Unreadable,
            };
            let Some(kind) = kind else {
                return self.alias(&at, name, parts.collect()).map_or(Found::Gone, Found::Alias);
            };
            at.push(name);
            if parts.peek().is_none() {
                return match kind {
                    k if k.is_dir() => Found::Dir,
                    k if k.is_file() || k.is_symlink() => Found::Leaf,
                    _ => Found::Special,
                };
            }
            if !kind.is_dir() {
                return Found::Gone;
            }
        }
        Found::Dir
    }

    #[cfg(unix)]
    fn alias(&mut self, dir: &Path, name: &std::ffi::OsStr, rest: PathBuf) -> Option<PathBuf> {
        use std::os::unix::fs::MetadataExt;
        let wanted = fs::symlink_metadata(dir.join(name)).ok()?.ino();
        let same = |n: &&OsString| fs::symlink_metadata(dir.join(n)).is_ok_and(|m| m.ino() == wanted);
        let lower = name.to_string_lossy().to_lowercase();
        let names = self.folder(dir).as_ref().ok()?;
        // Hard links share a number, so prefer a name that differs only in case.
        let mut found: Vec<_> = names.keys().filter(same).collect();
        found.sort_by_key(|n| n.to_string_lossy().to_lowercase() != lower);
        let actual = dir.join(found.first()?);
        Some(if rest.as_os_str().is_empty() { actual } else { actual.join(rest) })
    }

    #[cfg(not(unix))]
    fn alias(&mut self, _: &Path, _: &std::ffi::OsStr, _: PathBuf) -> Option<PathBuf> {
        None
    }
}

/// Names a Mac or Windows disk would treat as the same.
fn fold(name: &str) -> String {
    name.nfd().flat_map(char::to_lowercase).collect()
}

/// Finds paths in the latest backup by any spelling. The system may report a change to
/// `Photos` as `photos`, and the backup must still notice that `Photos` is gone.
struct Spellings<'a> {
    catalog: &'a Catalog,
    folders: HashMap<String, HashMap<String, Vec<String>>>,
}

impl Spellings<'_> {
    fn find(&mut self, source: &Path, path: &Path) -> Result<Vec<String>> {
        let mut matches = vec![snapshot_path(source)?];
        for name in snapshot_path(path.strip_prefix(source)?)?.split('/').skip(1).filter(|n| !n.is_empty()) {
            let mut deeper = Vec::new();
            for dir in matches {
                if !self.folders.contains_key(&dir) {
                    let mut names = HashMap::<String, Vec<String>>::new();
                    for entry in self.catalog.children(&dir, None)? {
                        names.entry(fold(&entry.name)).or_default().push(entry.path);
                    }
                    self.folders.insert(dir.clone(), names);
                }
                deeper.extend(self.folders[&dir].get(&fold(name)).into_iter().flatten().cloned());
            }
            matches = deeper;
        }
        Ok(matches)
    }
}

pub fn is_excluded(path: &Path, excludes: &[String]) -> bool {
    let names: Vec<_> = path.components().filter_map(|c| c.as_os_str().to_str()).collect();
    excludes.iter().any(|pattern| {
        let wanted: Vec<_> = pattern.split('/').collect();
        names.windows(wanted.len()).any(|part| part == wanted)
    })
}

pub fn mtime_ns(meta: &fs::Metadata) -> Option<i64> {
    let time = meta.modified().ok()?;
    match time.duration_since(UNIX_EPOCH) {
        Ok(after) => i64::try_from(after.as_nanos()).ok(),
        Err(before) => i64::try_from(before.duration().as_nanos()).ok().map(|n| -n),
    }
}

fn can_open(path: &Path) -> bool {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() => fs::read_dir(path).is_ok(),
        Ok(meta) if meta.is_file() => fs::File::open(path).is_ok(),
        Ok(_) => true,
        // A file that went away needs handling, not another try.
        Err(e) => e.kind() == ErrorKind::NotFound,
    }
}

fn below_any(path: &Path, set: &BTreeSet<PathBuf>) -> bool {
    path.ancestors().skip(1).any(|above| set.contains(above))
}

/// Works out a small backup, or `None` if only a full one is safe.
/// `catalog` must show the backup that `edits` came after.
pub fn plan(scope: &Scope, edits: Vec<Edit>, retry: &[PathBuf], catalog: &Catalog) -> Result<Option<Plan>> {
    let known = |path: &Path| catalog.get(&snapshot_path(path)?, None);
    let mut spellings = Spellings { catalog, folders: HashMap::new() };
    let mut seen = BTreeSet::new();
    let (mut files, mut trees, mut removed) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
    let mut unreadable = BTreeSet::new();
    let mut disk = Disk::default();
    let mut todo = edits;
    for path in retry {
        if can_open(path) {
            todo.push(Edit { path: path.clone(), renamed: false, created: true, metadata_only: false });
        } else {
            unreadable.insert(path.clone());
        }
    }
    while let Some(edit) = todo.pop() {
        let path = edit.path;
        // A path we can't place may be a source under another name, so don't ignore it.
        let Some(source) = scope.sources.iter().find(|s| path.starts_with(s)) else { return Ok(None) };
        if is_excluded(&path, scope.excludes) || scope.own.iter().any(|own| path.starts_with(own)) {
            continue;
        }
        if path == *source {
            let is_dir = fs::symlink_metadata(source)?.is_dir();
            if edit.renamed && is_dir {
                return Ok(None);
            }
            if !is_dir {
                files.insert(path);
            }
            continue;
        }
        if cfg!(any(target_os = "macos", windows)) && seen.insert(path.clone()) {
            for other in spellings.find(source, &path)? {
                let other = PathBuf::from(other);
                if !seen.contains(&other) {
                    todo.push(Edit { path: other, renamed: false, created: false, metadata_only: true });
                }
            }
        }
        match disk.find(source, &path) {
            Found::Unreadable => {
                unreadable.insert(path);
            }
            Found::Alias(actual) => {
                if known(&path)?.is_some() {
                    removed.insert(path);
                }
                todo.push(Edit { path: actual, ..edit });
            }
            Found::Gone => {
                if known(&path)?.is_some() {
                    removed.insert(path);
                }
            }
            Found::Dir => {
                // A folder that was moved here reports only itself, not what is inside.
                if edit.renamed || edit.created || known(&path)?.is_none_or(|e| e.kind != Kind::Dir) {
                    trees.insert(path);
                }
            }
            Found::Leaf => {
                let same = edit.metadata_only
                    && match (known(&path)?, fs::symlink_metadata(&path)) {
                        (Some(old), Ok(now)) => {
                            old.kind == Kind::File && old.size == now.len() && Some(old.mtime_ns) == mtime_ns(&now)
                        }
                        _ => false,
                    };
                if !same {
                    files.insert(path);
                }
            }
            Found::Special => {}
        }
    }
    let plan = Plan {
        files: files.into_iter().filter(|p| !below_any(p, &trees)).collect(),
        removed: removed.iter().filter(|p| !below_any(p, &trees) && !below_any(p, &removed)).cloned().collect(),
        trees: trees.iter().filter(|p| !below_any(p, &trees)).cloned().collect(),
        unreadable: unreadable.into_iter().collect(),
    };
    // Small backups can't exclude Fernback's own folders, since the list of changes is stored there.
    let holds_own = plan.trees.iter().any(|tree| scope.own.iter().any(|own| own.starts_with(tree)));
    Ok((!holds_own && plan.files.len() + plan.trees.len() <= MAX_TARGETS).then_some(plan))
}
