//! Runs against the real restic. Set FERNBACK_RESTIC, or have restic on PATH.

#[cfg(unix)]
use fernback_agent::app::BackupReport;
use fernback_agent::app::{App, BackupKind, Profile, snapshot_path};
#[cfg(unix)]
use fernback_agent::engine::Partial;
use fernback_agent::engine::{BackupOutcome, Diff, Engine, Kind, Label, Node, Password, Restic, Snapshot};
use fernback_agent::service::{Conditions, Phase, Power, Service, problems};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::rc::Rc;

mod safety;

/// Windows doesn't allow this in names.
const STAR: &str = if cfg!(windows) { "" } else { "*" };

struct Setup {
    _temp: tempfile::TempDir,
    root: PathBuf,
    source: PathBuf,
}

impl Setup {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let root = dunce::canonicalize(temp.path()).unwrap();
        let source = root.join("source");
        fs::create_dir(&source).unwrap();
        fs::create_dir(root.join("home")).unwrap();
        let setup = Self { _temp: temp, root, source };
        setup.engine().init().unwrap();
        setup
    }
    fn engine(&self) -> Restic {
        Restic {
            binary: std::env::var_os("FERNBACK_RESTIC").map_or_else(|| "restic".into(), PathBuf::from),
            repo: self.root.join("repo"),
            cache: self.root.join("cache"),
            password: Password::Value("test".into()),
            computer: "mac".into(),
            on_progress: None,
        }
    }
    fn profile(&self) -> Profile {
        Profile {
            repo: self.root.join("repo"),
            sources: vec![self.source.clone()],
            excludes: vec!["node_modules".into()],
            password_file: None,
            computer: "mac".into(),
        }
    }
    fn app(&self) -> App<Restic> {
        self.app_with(self.profile())
    }
    fn app_with(&self, profile: Profile) -> App<Restic> {
        App::open(self.engine(), profile, &self.root.join("home")).unwrap()
    }
    fn write(&self, name: &str, text: impl AsRef<[u8]>) {
        let path = self.source.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    fn path(&self, name: &str) -> String {
        snapshot_path(&self.source.join(name)).unwrap().trim_end_matches('/').to_owned()
    }
}

fn full<E: Engine>(app: &mut App<E>) -> String {
    let report = app.backup(true).unwrap();
    assert_eq!(report.kind, BackupKind::Full);
    assert!(report.unreadable.is_empty(), "{:?}", report.unreadable);
    report.snapshot_id.unwrap()
}

#[cfg(target_os = "macos")]
fn quick<E: Engine>(app: &mut App<E>) -> BackupReport {
    let report = app.backup(false).unwrap();
    assert_ne!(report.kind, BackupKind::Full, "fell back to a full backup");
    report
}

type Listing = BTreeMap<String, (Kind, u64)>;

fn from_engine(engine: &Restic, snapshot: &str) -> Listing {
    let mut all = Listing::new();
    engine
        .list(snapshot, None, &mut |n| {
            all.insert(n.path, (n.kind, n.size));
            Ok(())
        })
        .unwrap();
    all
}

fn from_catalog<E: Engine>(app: &App<E>, snapshot: &str) -> Listing {
    let mut all = Listing::new();
    let mut folders = vec!["/".to_owned()];
    while let Some(folder) = folders.pop() {
        for e in app.catalog().children(&folder, Some(snapshot)).unwrap() {
            if e.kind == Kind::Dir {
                folders.push(e.path.clone());
            }
            assert!(all.insert(e.path, (e.kind, e.size)).is_none(), "listed twice");
        }
    }
    all
}

fn assert_catalog_matches<E: Engine>(setup: &Setup, app: &App<E>) {
    let engine = setup.engine();
    for s in engine.snapshots().unwrap().into_iter().filter(|s| s.partial.is_none()) {
        assert_eq!(from_catalog(app, &s.id), from_engine(&engine, &s.id), "snapshot {}", s.id);
    }
}

#[test]
fn restores_the_right_version() {
    let s = Setup::new();
    s.write("notes.txt", "one");
    // Windows doesn't allow some of these.
    let (odd_name, decoy) = if cfg!(windows) {
        ("odd [name] $HOME.txt", "odd n $HOME.txt")
    } else {
        ("odd [name] *?\\ $HOME.txt", "odd n *?\\ $HOME.txt")
    };
    s.write(odd_name, "odd");
    s.write(decoy, "decoy");
    s.write("photos/a/1.jpg", "jpg");
    let mut app = s.app();
    let first = full(&mut app);
    s.write("notes.txt", "two!");
    fs::remove_dir_all(s.source.join("photos")).unwrap();
    full(&mut app);

    let out = s.root.join("out");
    let notes = s.path("notes.txt");
    assert_eq!(fs::read(app.restore(&notes, None, &out).unwrap()).unwrap(), b"two!");
    let old = app.restore(&notes, Some(&first), &out).unwrap();
    assert_eq!(fs::read(&old).unwrap(), b"one");
    assert_eq!(old, out.join("notes (restored).txt"));

    let odd = app.restore(&s.path(odd_name), None, &out).unwrap();
    assert_eq!(fs::read(odd).unwrap(), b"odd");

    let photos = s.path("photos");
    assert!(app.restore(&photos, None, &out).unwrap_err().to_string().contains("isn't in the latest backup"));
    let folder = app.restore(&photos, Some(&first), &out).unwrap();
    assert_eq!(fs::read(folder.join("a/1.jpg")).unwrap(), b"jpg");

    let leftovers = fs::read_dir(&out)
        .unwrap()
        .filter(|e| e.as_ref().unwrap().file_name().to_string_lossy().starts_with(".fernback"));
    assert_eq!(leftovers.count(), 0);
}

#[test]
#[cfg(unix)]
fn files_folders_and_links_can_swap_places() {
    use std::os::unix::fs::symlink;
    let s = Setup::new();
    s.write("a/inside/deep.txt", "x");
    s.write("b", "file");
    s.write("target1", "1");
    s.write("target2", "2");
    symlink("target1", s.source.join("link")).unwrap();
    let mut app = s.app();
    full(&mut app);
    fs::remove_dir_all(s.source.join("a")).unwrap();
    s.write("a", "now a file");
    fs::remove_file(s.source.join("b")).unwrap();
    s.write("b/inside/deep.txt", "now a folder");
    fs::remove_file(s.source.join("link")).unwrap();
    symlink("target2", s.source.join("link")).unwrap();
    full(&mut app);
    assert_catalog_matches(&s, &app);
    assert!(app.catalog().get(&s.path("b/inside/deep.txt"), None).unwrap().is_some());
    assert_eq!(app.catalog().history(&s.path("link")).unwrap().len(), 2);
}

/// Small deterministic generator, so a failure can be repeated from its seed.
struct Random(u64);
impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 33) as usize) % n
    }
}

fn random_edits(seed: u64) {
    let s = Setup::new();
    let mut random = Random(seed);
    let mut app = s.app();
    for round in 0..5 {
        for _ in 0..30 {
            // A small set of names, so files, folders, and deletions collide often.
            let depth = 1 + random.below(4);
            let name = (0..depth).map(|_| ["a", "b", "c d", "é"][random.below(4)]).collect::<Vec<_>>().join("/");
            let path = s.source.join(name);
            match random.below(10) {
                0..=5 => {
                    for above in path.ancestors().skip(1).take_while(|p| *p != s.source) {
                        if above.is_file() {
                            fs::remove_file(above).unwrap();
                        }
                    }
                    if path.is_dir() {
                        fs::remove_dir_all(&path).unwrap();
                    }
                    fs::create_dir_all(path.parent().unwrap()).unwrap();
                    fs::write(&path, vec![b'x'; random.below(50)]).unwrap();
                }
                6 if !path.exists() && path.parent().unwrap().is_dir() => fs::create_dir(&path).unwrap(),
                _ if path.is_dir() => fs::remove_dir_all(&path).unwrap(),
                _ if path.is_file() => fs::remove_file(&path).unwrap(),
                _ => {}
            }
        }
        full(&mut app);
        if round == 3 {
            // Clean up some old snapshots, as retention will.
            let ids: Vec<_> = app.catalog().snapshots().unwrap().into_iter().map(|x| x.id).collect();
            forget(&s, &[&ids[1], &ids[2]]);
        }
    }
    println!("seed {seed}");
    assert_eq!(app.catalog().snapshots().unwrap().len(), 3);
    assert_catalog_matches(&s, &app);
    app.rebuild().unwrap();
    assert_catalog_matches(&s, &app);
}

macro_rules! random_edits {
    ($($name:ident = $seed:literal)*) => { $(#[test] fn $name() { random_edits($seed) })* };
}
// Separate tests, so they run side by side.
random_edits! { random_edits_1 = 1 random_edits_2 = 2 random_edits_3 = 3 random_edits_4 = 4 random_edits_5 = 5 random_edits_6 = 6 }

fn forget(s: &Setup, ids: &[&str]) {
    let e = s.engine();
    let status = Command::new(&e.binary)
        .env("RESTIC_PASSWORD", "test")
        .args(["--quiet", "--repo"])
        .arg(&e.repo)
        .arg("--cache-dir")
        .arg(&e.cache)
        .arg("forget")
        .args(ids)
        .status()
        .unwrap();
    assert!(status.success());
}

#[test]
fn survives_the_newest_snapshot_being_removed() {
    let s = Setup::new();
    let mut app = s.app();
    s.write("x", "1");
    full(&mut app);
    s.write("x", "22");
    let second = full(&mut app);
    forget(&s, &[&second]);
    s.write("x", "333");
    full(&mut app);
    assert_catalog_matches(&s, &app);
}

#[test]
#[cfg(target_os = "macos")]
fn backs_up_only_what_changed() {
    let s = Setup::new();
    s.write("keep", "1");
    s.write("edit", "1");
    s.write("remove", "1");
    let mut app = s.app();
    full(&mut app);
    std::thread::sleep(std::time::Duration::from_secs(1));
    // These are skipped, so they must not cause a backup.
    s.write("node_modules/x", "1");
    assert_eq!(quick(&mut app).kind, BackupKind::Nothing);

    s.write("edit", "22");
    fs::remove_file(s.source.join("remove")).unwrap();
    let report = quick(&mut app);
    assert_eq!((report.kind, report.files), (BackupKind::Changes, 1));
    assert_eq!(quick(&mut app).kind, BackupKind::Nothing);

    let sizes = |app: &App<Restic>| {
        let list = app.catalog().children(&s.path(""), None).unwrap();
        list.into_iter().map(|e| (e.name, e.size)).collect::<Vec<_>>()
    };
    assert_eq!(sizes(&app), [("edit".into(), 2), ("keep".into(), 1)]);
    let proof = app.prove(10, &[]).unwrap();
    assert_eq!((proof.matched, proof.failed.len()), (2, 0), "{:?}", proof.failed);
    // The next full backup must agree, without inventing new versions.
    full(&mut app);
    assert_eq!(app.catalog().history(&s.path("edit")).unwrap().len(), 2);
    assert_eq!(app.catalog().history(&s.path("keep")).unwrap().len(), 1);
    assert_catalog_matches(&s, &app);
}

#[test]
#[cfg(target_os = "macos")]
fn losing_a_small_backup_forces_a_full_one() {
    let s = Setup::new();
    s.write("x", "1");
    let mut app = s.app();
    full(&mut app);
    s.write("x", "22");
    let lost = quick(&mut app).snapshot_id.unwrap();
    s.write("y", "1");
    let orphan = quick(&mut app).snapshot_id.unwrap();
    forget(&s, &[&lost]);
    // The orphan can't show whole folders any more, and the edit to x is gone from the backup.
    let report = app.backup(false).unwrap();
    assert_eq!(report.kind, BackupKind::Full);
    assert!(app.catalog().snapshots().unwrap().iter().all(|p| p.id != orphan));
    assert_eq!(app.catalog().get(&s.path("x"), None).unwrap().unwrap().size, 2);
}

#[cfg(target_os = "macos")]
type DiskState = BTreeMap<PathBuf, Option<Vec<u8>>>;

/// Everything on disk: contents of files, targets of links, and `None` for folders.
#[cfg(target_os = "macos")]
fn on_disk(root: &Path) -> DiskState {
    use std::os::unix::ffi::OsStrExt;
    let mut all = BTreeMap::new();
    let mut folders = vec![root.to_owned()];
    while let Some(folder) = folders.pop() {
        for item in fs::read_dir(folder).unwrap() {
            let path = item.unwrap().path();
            let kind = fs::symlink_metadata(&path).unwrap();
            let contents = if kind.is_dir() {
                folders.push(path.clone());
                None
            } else if kind.is_symlink() {
                Some(fs::read_link(&path).unwrap().as_os_str().as_bytes().to_owned())
            } else {
                Some(fs::read(&path).unwrap())
            };
            all.insert(path.strip_prefix(root).unwrap().to_owned(), contents);
        }
    }
    all
}

#[cfg(target_os = "macos")]
fn assert_view<E: Engine>(s: &Setup, app: &App<E>, snapshot: &str, disk: &DiskState, seed: u64) {
    let root = s.path("");
    let view: BTreeMap<_, _> = from_catalog(app, snapshot)
        .into_iter()
        .filter_map(|(path, (kind, size))| {
            let rest = path.strip_prefix(&root)?.strip_prefix('/')?.to_owned();
            Some((PathBuf::from(rest), if kind == Kind::File { Some(size) } else { None }))
        })
        .collect();
    let is_link = |p: &PathBuf| {
        app.catalog().get(&s.path(p.to_str().unwrap()), Some(snapshot)).unwrap().unwrap().kind == Kind::Symlink
    };
    let real: BTreeMap<_, _> = disk
        .iter()
        .map(|(p, c)| (p.clone(), c.as_ref().filter(|_| view.contains_key(p) && !is_link(p)).map(|c| c.len() as u64)))
        .collect();
    assert_eq!(view, real, "seed {seed}, snapshot {snapshot}");
}

/// Random changes, seen only through the system's own events, checked against the disk.
#[cfg(target_os = "macos")]
fn random_changes(seed: u64) {
    use std::os::unix::fs::{PermissionsExt, symlink};
    const NAMES: [&str; 4] = ["a", "b", "c d", "é"];
    let s = Setup::new();
    let mut random = Random(seed);
    let dates = Dates::default();
    let mut app = dates.app(&s);
    s.write("a/b/c d", "start");
    let mut saved = vec![(full(&mut app), on_disk(&s.source))];
    for round in 0..5 {
        for _ in 0..12 {
            let mut pick = || {
                let depth = 1 + random.below(3);
                (0..depth).fold(s.source.clone(), |p, _| p.join(NAMES[random.below(4)]))
            };
            let (path, other) = (pick(), pick());
            let meta = fs::symlink_metadata(&path);
            let is_dir = meta.as_ref().is_ok_and(|m| m.is_dir());
            let is_file = meta.as_ref().is_ok_and(|m| m.is_file());
            // Many of these fail, such as moving a folder into itself, which is fine.
            let _ = match random.below(14) {
                0..=4 => {
                    if is_dir {
                        let _ = fs::remove_dir_all(&path);
                    }
                    let _ = fs::create_dir_all(path.parent().unwrap());
                    fs::write(&path, format!("{}", random.below(100_000)))
                }
                5 if is_dir => fs::remove_dir_all(&path),
                5 => fs::remove_file(&path),
                6 => fs::create_dir_all(&path),
                7 | 8 => fs::rename(&path, &other),
                9 => symlink(NAMES[random.below(4)], &path),
                10 => {
                    let name = path.file_name().unwrap().to_str().unwrap().to_uppercase();
                    fs::rename(&path, path.with_file_name(name))
                }
                11 if is_file => fs::set_permissions(&path, fs::Permissions::from_mode(0o600)),
                12 if is_file => {
                    // Same size and same date, but different contents.
                    let old = fs::read(&path).unwrap();
                    fs::write(&path, old.iter().map(|b| b ^ 1).collect::<Vec<_>>()).unwrap();
                    fs::File::options().write(true).open(&path).unwrap().set_modified(meta.unwrap().modified().unwrap())
                }
                _ => Command::new("cp").arg("-Rc").args([&path, &other]).output().map(|_| ()),
            };
        }
        let disk = on_disk(&s.source);
        dates.wait(12 + random.below(40) as i64);
        if round == 2 {
            saved.push((full(&mut app), disk));
        } else if let Some(id) = quick(&mut app).snapshot_id {
            saved.push((id, disk));
        } else {
            assert_eq!(saved.last().unwrap().1, disk, "seed {seed}: missed a change");
        }
        let (id, disk) = saved.last().unwrap();
        assert_view(&s, &app, id, disk, seed);
    }
    let check = |app: &App<_>, saved: &[(String, DiskState)]| {
        for (id, disk) in saved {
            assert_view(&s, app, id, disk, seed);
        }
    };
    check(&app, &saved);
    let ids = |app: &App<_>| app.catalog().snapshots().unwrap().into_iter().map(|p| p.id).collect::<Vec<_>>();
    let mut expected = ids(&app);
    let removal = app.cleanup(false).unwrap();
    let is_kept = |id: &String| !removal.partial.contains(id) && !removal.full.contains(id);
    expected.retain(is_kept);
    assert_eq!(ids(&app), expected, "seed {seed}: lost more than chosen");
    println!("seed {seed}: cleanup deleted {} small, {} full", removal.partial.len(), removal.full.len());
    saved.retain(|(id, _)| is_kept(id));
    app.free_space().unwrap();
    check(&app, &saved);
    for pick in [saved.len() / 3, saved.len() - 1] {
        let (id, disk) = &saved[pick];
        let restored = app.restore(&s.path(""), Some(id), &s.root.join("out")).unwrap();
        assert_eq!(&on_disk(&restored), disk, "seed {seed}: restored folder differs");
    }
    let proof = app.prove(20, &[]).unwrap();
    assert!(proof.failed.is_empty(), "seed {seed}: {:?}", proof.failed);

    // Drop the oldest full backup and the small ones that depend on it.
    let keep = saved.iter().position(|(id, _)| app.catalog().since_full().unwrap().unwrap().0 == *id).unwrap();
    forget(&s, &saved[..keep].iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>());
    app.sync().unwrap();
    let left = app.catalog().snapshots().unwrap();
    assert_eq!(left[0].id, saved[keep].0, "seed {seed}: kept a small backup without its base");
    check(&app, &saved[keep..]);
    app.rebuild().unwrap();
    check(&app, &saved[keep..]);
}

#[cfg(target_os = "macos")]
macro_rules! random_changes {
    ($($name:ident = $seed:literal)*) => { $(#[test] fn $name() { random_changes($seed) })* };
}
#[cfg(target_os = "macos")]
random_changes! { random_changes_1 = 1 random_changes_2 = 2 random_changes_3 = 3 random_changes_4 = 4 random_changes_5 = 5 random_changes_6 = 6 random_changes_7 = 7 random_changes_8 = 8 random_changes_9 = 9 random_changes_10 = 10 }

#[test]
#[cfg(unix)]
fn reports_unreadable_files_and_tries_them_again() {
    use std::os::unix::fs::PermissionsExt;
    let s = Setup::new();
    s.write("ok", "1");
    s.write("secret", "2");
    let secret = s.source.join("secret");
    let allow = |mode| fs::set_permissions(&secret, fs::Permissions::from_mode(mode)).unwrap();
    allow(0o000);
    let mut app = s.app();
    let is_reported = |r: &BackupReport| r.unreadable.iter().any(|e| e.contains("secret"));
    assert!(is_reported(&app.backup(false).unwrap()));
    // It must keep being reported, even when nothing else happens.
    assert!(is_reported(&app.backup(false).unwrap()));
    allow(0o600);
    assert!(app.backup(false).unwrap().unreadable.is_empty());
    assert!(app.catalog().get(&s.path("secret"), None).unwrap().is_some());
}

#[test]
fn a_missing_source_is_an_error_not_a_deletion() {
    let s = Setup::new();
    s.write("x", "1");
    let mut app = s.app();
    full(&mut app);
    fs::rename(&s.source, s.root.join("unplugged")).unwrap();
    assert!(app.backup(true).is_err());
    assert!(app.catalog().get(&s.path("x"), None).unwrap().is_some());
}

fn files_in(dir: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(dir).unwrap().map(|e| e.unwrap().path());
    entries.flat_map(|p| if p.is_dir() { files_in(&p) } else { vec![p] }).collect()
}

/// Flips a byte in the middle of every data pack.
fn damage(s: &Setup) {
    for pack in files_in(&s.root.join("repo/data")) {
        let mut bytes = fs::read(&pack).unwrap();
        let middle = bytes.len() / 3;
        bytes[middle] ^= 0xff;
        let mut permissions = fs::metadata(&pack).unwrap().permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        permissions.set_readonly(false);
        fs::set_permissions(&pack, permissions).unwrap();
        fs::write(&pack, bytes).unwrap();
    }
}

#[test]
fn proof_passes_for_good_backups_and_fails_for_damaged_ones() {
    let s = Setup::new();
    for n in 0..20 {
        s.write(&format!("d [{}]/f{n}{STAR}", n % 3), format!("contents {n}"));
    }
    let mut app = s.app();
    full(&mut app);
    s.write(&format!("d [0]/f0{STAR}"), "changed since");
    let proof = app.prove(50, &[]).unwrap();
    assert_eq!((proof.matched, proof.restored, proof.failed.len()), (19, 1, 0), "{:?}", proof.failed);

    damage(&s);
    fs::remove_dir_all(s.root.join("cache")).unwrap();
    assert!(!app.prove(50, &[]).unwrap().failed.is_empty(), "damage was not noticed");
}

#[test]
fn a_second_copy_cannot_run_at_the_same_time() {
    let s = Setup::new();
    let _app = s.app();
    let profile = Profile { sources: vec![], excludes: vec![], ..s.profile() };
    assert!(App::open(s.engine(), profile, &s.root.join("home")).is_err());
}

#[test]
#[cfg(target_os = "macos")]
fn notices_a_folder_renamed_only_by_case_then_replaced() {
    let s = Setup::new();
    s.write("photos/one", "1");
    let mut app = s.app();
    full(&mut app);
    fs::rename(s.source.join("photos"), s.source.join("Photos")).unwrap();
    quick(&mut app);
    assert!(app.catalog().get(&s.path("photos"), None).unwrap().is_none());
    assert!(app.catalog().get(&s.path("Photos/one"), None).unwrap().is_some());
    // Removed by its old spelling, which is how the system then reports it.
    fs::remove_dir_all(s.source.join("photos")).unwrap();
    s.write("photos", "now a file");
    quick(&mut app);
    let names: Vec<_> = app.catalog().children(&s.path(""), None).unwrap().into_iter().map(|e| e.name).collect();
    assert_eq!(names, ["photos"]);
}

#[test]
#[cfg(target_os = "macos")]
fn full_backup_notices_edits_that_kept_size_and_date() {
    let s = Setup::new();
    s.write("x", "one");
    let mut app = s.app();
    full(&mut app);
    s.write("x", "two");
    quick(&mut app);
    let file = s.source.join("x");
    let date = fs::metadata(&file).unwrap().modified().unwrap();
    s.write("x", "six");
    fs::File::options().write(true).open(&file).unwrap().set_modified(date).unwrap();
    full(&mut app);
    let restored = app.restore(&s.path("x"), None, &s.root.join("out")).unwrap();
    assert_eq!(fs::read(restored).unwrap(), b"six");
}

/// More of the same, for a longer check: `FERNBACK_SEEDS=100..140 cargo test -- --ignored`
#[test]
#[ignore = "slow"]
#[cfg(target_os = "macos")]
fn random_changes_with_many_seeds() {
    let range = std::env::var("FERNBACK_SEEDS").unwrap_or_else(|_| "100..110".into());
    let (from, to) = range.split_once("..").unwrap();
    let next = std::sync::atomic::AtomicU64::new(from.parse().unwrap());
    let to: u64 = to.parse().unwrap();
    std::thread::scope(|scope| {
        for _ in 0..16 {
            scope.spawn(|| {
                loop {
                    let seed = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if seed >= to {
                        break;
                    }
                    random_changes(seed);
                }
            });
        }
    });
}

/// Pretends snapshots were made at other times, to test cleanup without waiting for weeks.
#[derive(Clone, Default)]
struct Dates {
    hour: Rc<Cell<i64>>,
    seen: Rc<RefCell<HashMap<String, i64>>>,
}

impl Dates {
    fn wait(&self, hours: i64) {
        self.hour.set(self.hour.get() + hours);
    }
    fn app(&self, s: &Setup) -> App<Meddler<fn()>> {
        // Some day in 2001, at midnight.
        self.hour.set(11_500 * 24);
        App::open(Meddler(s.engine(), (|| {}) as fn(), self.clone()), s.profile(), &s.root.join("home")).unwrap()
    }
}

/// Runs something right after each backup, before Fernback sees the result.
struct Meddler<F: Fn()>(Restic, F, Dates);
impl<F: Fn()> Engine for Meddler<F> {
    fn backup(&self, t: &[PathBuf], e: &[String], l: &Label) -> anyhow::Result<BackupOutcome> {
        let outcome = self.0.backup(t, e, l);
        (self.1)();
        outcome
    }
    fn init(&self) -> anyhow::Result<()> {
        self.0.init()
    }
    fn snapshots(&self) -> anyhow::Result<Vec<Snapshot>> {
        let mut all = self.0.snapshots()?;
        if self.2.hour.get() > 0 {
            let mut seen = self.2.seen.borrow_mut();
            for s in &mut all {
                s.time_ns = *seen.entry(s.id.clone()).or_insert(self.2.hour.get() * 3_600_000_000_000);
            }
        }
        Ok(all)
    }
    fn list(&self, s: &str, u: Option<&str>, f: &mut dyn FnMut(Node) -> anyhow::Result<()>) -> anyhow::Result<()> {
        self.0.list(s, u, f)
    }
    fn list_dirs(&self, s: &str, d: &[String], f: &mut dyn FnMut(Node) -> anyhow::Result<()>) -> anyhow::Result<()> {
        self.0.list_dirs(s, d, f)
    }
    fn diff(&self, a: &str, b: &str) -> anyhow::Result<Vec<Diff>> {
        self.0.diff(a, b)
    }
    fn forget(&self, s: &[String]) -> anyhow::Result<()> {
        self.0.forget(s)
    }
    fn prune(&self) -> anyhow::Result<()> {
        self.0.prune()
    }
    fn repair(&self) -> anyhow::Result<()> {
        self.0.repair()
    }
    fn read(&self, s: &str, p: &str) -> anyhow::Result<Vec<u8>> {
        self.0.read(s, p)
    }
    fn restore(&self, s: &str, d: &str, n: &[String], t: &Path) -> anyhow::Result<()> {
        self.0.restore(s, d, n, t)
    }
}

#[test]
fn a_source_lost_during_a_backup_is_not_a_deletion() {
    let s = Setup::new();
    s.write("x", "1");
    full(&mut s.app());
    let pull = || fs::rename(&s.source, s.root.join("unplugged")).unwrap();
    let mut app = App::open(Meddler(s.engine(), pull, Dates::default()), s.profile(), &s.root.join("home")).unwrap();
    let error = app.backup(true).unwrap_err().to_string();
    assert!(error.contains("disconnected"), "{error}");
    assert_eq!(s.engine().snapshots().unwrap().len(), 1, "kept a bad snapshot");
    assert!(app.catalog().get(&s.path("x"), None).unwrap().is_some());
}

#[test]
#[cfg(unix)]
fn an_unreadable_source_is_an_error() {
    use std::os::unix::fs::PermissionsExt;
    let s = Setup::new();
    s.write("x", "1");
    let mut app = s.app();
    full(&mut app);
    fs::set_permissions(&s.source, fs::Permissions::from_mode(0o000)).unwrap();
    let result = app.backup(true);
    fs::set_permissions(&s.source, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(result.is_err());
    assert!(app.catalog().get(&s.path("x"), None).unwrap().is_some());
}

#[test]
fn a_source_inside_a_skipped_folder_is_an_error() {
    let s = Setup::new();
    s.write("node_modules/x", "1");
    let mut app = s.app_with(Profile { sources: vec![s.source.join("node_modules")], ..s.profile() });
    assert!(app.backup(true).unwrap_err().to_string().contains("skips"));
}

/// Each of these once made small backups see nothing at all.
#[test]
#[cfg(target_os = "macos")]
fn changes_to_the_sources_themselves_force_a_full_backup() {
    let s = Setup::new();
    s.write("p/src/x", "1");
    s.write("q/src/x", "22");
    s.write("p/src/node_modules/y", "1");
    let folder = |name: &str| s.source.join(name);
    let profile = Profile { sources: vec![folder("p/src")], ..s.profile() };
    let size = |app: &App<Restic>| app.catalog().get(&s.path("p/src/x"), None).unwrap().map(|e| e.size);
    let mut app = s.app_with(profile.clone());
    full(&mut app);

    // The folder above is swapped for another.
    fs::rename(folder("p"), folder("old")).unwrap();
    fs::rename(folder("q"), folder("p")).unwrap();
    assert_eq!(app.backup(false).unwrap().kind, BackupKind::Full);
    assert_eq!(size(&app), Some(2));

    // The folder above is renamed by case only.
    fs::rename(folder("p"), folder("P")).unwrap();
    s.write("P/src/x", "333");
    app.backup(false).unwrap();
    assert_eq!(size(&app), Some(3));
    fs::rename(folder("P"), folder("p")).unwrap();
    app.backup(false).unwrap();
    drop(app);

    // The settings change.
    let mut app = s.app_with(Profile { excludes: vec![], ..profile.clone() });
    s.write("p/src/node_modules/y", "1");
    assert_eq!(app.backup(false).unwrap().kind, BackupKind::Full);
    assert!(app.catalog().get(&s.path("p/src/node_modules/y"), None).unwrap().is_some());
    drop(app);
    let mut app = s.app_with(Profile { sources: vec![folder("old")], ..profile });
    assert_eq!(app.backup(false).unwrap().kind, BackupKind::Full);
}

#[test]
#[cfg(target_os = "macos")]
fn notices_edits_to_files_that_stay_open() {
    use std::io::Write;
    let s = Setup::new();
    s.write("log", "1");
    let mut app = s.app();
    full(&mut app);
    std::thread::sleep(std::time::Duration::from_secs(1));
    let mut open = fs::File::options().append(true).open(s.source.join("log")).unwrap();
    open.write_all(b" and more").unwrap();
    open.sync_all().unwrap();
    assert_eq!(quick(&mut app).kind, BackupKind::Changes);
    assert_eq!(app.catalog().get(&s.path("log"), None).unwrap().unwrap().size, 10);
}

#[test]
#[cfg(target_os = "macos")]
fn restores_folders_without_write_permission() {
    use std::os::unix::fs::PermissionsExt;
    let s = Setup::new();
    let mode = |path: &Path, mode| fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    s.write("top/locked/keep", "1");
    s.write("top/locked/remove", "1");
    let (top, locked) = (s.source.join("top"), s.source.join("top/locked"));
    mode(&locked, 0o555);
    mode(&top, 0o555);
    let mut app = s.app();
    full(&mut app);
    mode(&locked, 0o755);
    fs::remove_file(locked.join("remove")).unwrap();
    s.write("top/locked/new", "1");
    mode(&locked, 0o555);
    quick(&mut app);
    let out = s.root.join("out");
    let restored = app.restore(&s.path("top"), None, &out).unwrap();
    assert_eq!(on_disk(&restored), on_disk(&top));
    assert_eq!(fs::read_dir(&out).unwrap().count(), 1, "left something behind");
    for (path, wanted) in [(restored.join("locked"), 0o555), (restored.clone(), 0o555)] {
        assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o777, wanted);
        mode(&path, 0o755);
    }
    mode(&top, 0o755);
    mode(&locked, 0o755);
}

#[test]
#[cfg(target_os = "macos")]
fn file_and_folder_restores_agree_after_lost_state() {
    let s = Setup::new();
    s.write("d/x", "one");
    let mut app = s.app();
    full(&mut app);
    s.write("d/x", "two");
    let second = quick(&mut app).snapshot_id.unwrap();
    // As after a crash: nobody knows what changed since, and the edit hides itself.
    fs::remove_file(s.root.join("home/state.json")).unwrap();
    let file = s.source.join("d/x");
    let date = fs::metadata(&file).unwrap().modified().unwrap();
    s.write("d/x", "six");
    fs::File::options().write(true).open(&file).unwrap().set_modified(date).unwrap();
    full(&mut app);
    let read = |path: &str, at| {
        let out = app.restore(&s.path(path), at, &s.root.join("out")).unwrap();
        fs::read(if out.is_dir() { out.join("x") } else { out }).unwrap()
    };
    assert_eq!((read("d/x", None), read("d", None)), (b"six".to_vec(), b"six".to_vec()));
    assert_eq!((read("d/x", Some(&second)), read("d", Some(&second))), (b"two".to_vec(), b"two".to_vec()));
}

#[test]
#[cfg(target_os = "macos")]
fn a_damaged_small_backup_does_not_block_others() {
    let s = Setup::new();
    s.write("x", "1");
    let mut app = s.app();
    let first = full(&mut app);
    let fake = Some(Partial { base: first, changes: "missing.json".into() });
    let label = Label { number: 2, parent: None, partial: fake };
    s.engine().backup(&[s.source.join("x")], &[], &label).unwrap();
    s.write("x", "22");
    assert_eq!(app.backup(false).unwrap().kind, BackupKind::Changes);
    assert_eq!(app.take_warnings().len(), 1);
    assert_eq!(app.catalog().get(&s.path("x"), None).unwrap().unwrap().size, 2);
    app.rebuild().unwrap();
    assert_eq!(app.take_warnings().len(), 1);
    assert_eq!(app.catalog().get(&s.path("x"), None).unwrap().unwrap().size, 2);
}

#[test]
fn cleanup_thins_out_old_backups_and_frees_space() {
    let s = Setup::new();
    let dates = Dates::default();
    let mut app = dates.app(&s);
    let mut random = Random(1);
    let mut saved = Vec::new();
    for _ in 0..8 {
        let big: Vec<u8> = (0..300_000).map(|_| random.below(256) as u8).collect();
        s.write("big", &big);
        saved.push((full(&mut app), big));
        dates.wait(12);
    }
    let size = || files_in(&s.root.join("repo/data")).iter().map(|f| fs::metadata(f).unwrap().len()).sum::<u64>();
    let before = size();
    let planned = app.cleanup(true).unwrap();
    assert_eq!(app.catalog().snapshots().unwrap().len(), 8, "a dry run deleted something");
    // Four days of two backups. Both are kept for the newest two days, and the later one before that.
    let gone: Vec<_> = [2, 0].iter().map(|n| saved[*n].0.clone()).collect();
    assert_eq!(planned.full, gone);
    assert_eq!(app.cleanup(false).unwrap(), planned);
    app.free_space().unwrap();
    assert!(size() < before * 9 / 10, "{before} bytes became {}", size());
    assert_catalog_matches(&s, &app);
    for (id, big) in saved.iter().filter(|(id, _)| !gone.contains(id)).take(2) {
        let restored = app.restore(&s.path("big"), Some(id), &s.root.join("out")).unwrap();
        assert!(fs::read(restored).unwrap() == *big);
    }
}

#[test]
#[cfg(unix)]
fn cleanup_keeps_the_last_copy_of_files_that_became_unreadable() {
    use std::os::unix::fs::PermissionsExt;
    let s = Setup::new();
    let dates = Dates::default();
    let mut app = dates.app(&s);
    s.write("private/deep/letter", "dear");
    s.write("other", "1");
    let precious = full(&mut app);
    let allow = |mode| fs::set_permissions(s.source.join("private"), fs::Permissions::from_mode(mode)).unwrap();
    allow(0o000);
    for day in 0..5 {
        dates.wait(if day == 0 { 1 } else { 24 });
        s.write("other", format!("{day}"));
        assert!(!app.backup(true).unwrap().unreadable.is_empty());
        app.cleanup(false).unwrap();
    }
    let letter = s.path("private/deep/letter");
    assert!(app.catalog().get(&letter, None).unwrap().is_none(), "the test should hide it from the newest backup");
    let restored = app.restore(&letter, Some(&precious), &s.root.join("out")).unwrap();
    assert_eq!(fs::read(restored).unwrap(), b"dear");
    // Once it can be read again, the old copy is no longer special.
    allow(0o700);
    full(&mut app);
    assert_eq!(app.cleanup(false).unwrap().full, [precious]);
}

#[test]
fn cleanup_refuses_when_it_cannot_know_what_was_unreadable() {
    let s = Setup::new();
    s.write("x", "1");
    let mut app = s.app();
    full(&mut app);
    fs::remove_file(s.root.join("home/unreadable.json")).unwrap();
    assert!(app.cleanup(false).unwrap_err().to_string().contains("nothing was deleted"));
}

#[test]
fn recovers_from_the_lock_a_crash_leaves_behind() {
    let s = Setup::new();
    s.write("x", "1");
    let mut app = s.app();
    full(&mut app);
    let e = s.engine();
    let mut crashed = Command::new(&e.binary)
        .env("RESTIC_PASSWORD", "test")
        .arg("--repo")
        .arg(&e.repo)
        .arg("--cache-dir")
        .arg(&e.cache)
        .args(["backup", "--stdin"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    // Restic writes a lock under a temporary name first, and ignores any left under that name.
    let locks = s.root.join("repo/locks");
    fs::write(locks.join(format!("{}-tmp-1", "0".repeat(64))), "half").unwrap();
    let is_locked = || files_in(&locks).iter().any(|f| !f.to_str().unwrap().contains("-tmp-"));
    while !is_locked() {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    crashed.kill().unwrap();
    crashed.wait().unwrap();
    // To Windows, a process exists for as long as anyone holds on to it.
    drop(crashed);
    assert!(is_locked(), "the test should leave a lock behind");
    app.free_space().unwrap();
    assert!(!is_locked());
}

#[test]
fn the_agent_works_waits_and_recovers() {
    let s = Setup::new();
    s.write("x", "1");
    let home = s.root.join("home");
    let repo = s.root.join("repo");
    let mut agent = Service::new(&home, || App::open(s.engine(), s.profile(), &home)).unwrap();
    assert!(Service::new(&home, || App::open(s.engine(), s.profile(), &home)).is_err(), "two agents at once");
    const HOUR: u64 = 3600;
    let start = 1_000_000_000;
    let at = |now| Conditions { now, connected: repo.join("config").is_file(), power: || Power::PluggedIn };

    agent.step(at(start)).unwrap();
    let status = agent.status().clone();
    assert_eq!((status.phase, status.error.clone(), status.failures), (Phase::Idle, None, 0));
    assert_eq!((status.last_backup, status.last_proof, status.proven_files), (Some(start), Some(start), 1));
    assert_eq!((status.last_cleanup, status.last_prune), (Some(start), Some(start)), "{:?}", status.warnings);
    assert_eq!(fernback_agent::service::load_status(&home), status);

    // Not due yet. Then due, but the drive is unplugged.
    agent.step(at(start + HOUR / 2)).unwrap();
    assert_eq!(agent.status().last_backup, Some(start));
    let away = s.root.join("away");
    fs::rename(&repo, &away).unwrap();
    agent.step(at(start + HOUR)).unwrap();
    assert_eq!((agent.status().phase, agent.status().failures), (Phase::WaitingForDrive, 0));
    assert!(problems(agent.status(), start + HOUR).is_empty(), "an unplugged drive is normal");
    assert!(!problems(agent.status(), start + 80 * HOUR).is_empty(), "but not for days");
    assert!(!repo.exists(), "made a new backup folder where the drive was");
    fs::rename(&away, &repo).unwrap();
    agent.step(at(start + 80 * HOUR)).unwrap();
    assert_eq!(agent.status().last_backup, Some(start + 80 * HOUR));

    // Someone is using the command line: not a failure, and tried again at the next tick.
    let app = s.app();
    agent.step(at(start + 81 * HOUR)).unwrap();
    assert_eq!((agent.status().failures, agent.status().last_backup), (0, Some(start + 80 * HOUR)));
    drop(app);

    // A missing source is a failure, and the last good backup still counts.
    fs::rename(&s.source, &away).unwrap();
    agent.step(at(start + 81 * HOUR)).unwrap();
    let status = agent.status();
    assert_eq!((status.phase, status.failures), (Phase::WaitingToRetry, 1));
    assert_eq!(status.last_backup, Some(start + 80 * HOUR));
    assert!(status.error.as_ref().unwrap().contains("can't read"));
    fs::rename(&away, &s.source).unwrap();
    agent.step(at(start + 81 * HOUR + 60)).unwrap();
    assert_eq!(agent.status().phase, Phase::WaitingToRetry);
    agent.step(at(start + 81 * HOUR + 300)).unwrap();
    assert_eq!((agent.status().failures, agent.status().error.clone()), (0, None));
}

#[test]
fn the_agent_stops_deleting_when_a_restore_test_fails() {
    let s = Setup::new();
    s.write("x", "some contents");
    let home = s.root.join("home");
    let mut agent = Service::new(&home, || App::open(s.engine(), s.profile(), &home)).unwrap();
    let at = |day: u64| Conditions { now: 1_000_000_000 + day * 86_400, connected: true, power: || Power::PluggedIn };
    agent.step(at(0)).unwrap();
    let cleaned = agent.status().last_cleanup;
    assert!(cleaned.is_some());

    // Restic's cache still has the folder structure, so only file contents are lost.
    let packs: Vec<_> = files_in(&s.root.join("repo/data")).into_iter().map(|p| (fs::read(&p).unwrap(), p)).collect();
    damage(&s);
    s.write("y", "new and fine");
    for day in 1..4 {
        agent.step(at(day)).unwrap();
        let failures = &agent.status().proof_failures;
        assert!(failures.iter().any(|f| f.path == s.path("x")), "day {day}: {failures:?}");
        assert_eq!(agent.status().last_cleanup, cleaned, "deleted old backups when new ones may be bad");
        assert!(problems(agent.status(), at(day).now)[0].code == "restore_test_failed");
    }
    for (bytes, pack) in packs {
        fs::write(pack, bytes).unwrap();
    }
    agent.step(at(4)).unwrap();
    assert!(agent.status().proof_failures.is_empty(), "{:?}", agent.status().proof_failures);
    assert_eq!(agent.status().last_cleanup, Some(at(4).now));
}

#[test]
fn a_missing_source_does_not_stop_the_others() {
    let s = Setup::new();
    s.write("mac/x", "1");
    s.write("drive/photo", "precious");
    let folder = |name: &str| s.source.join(name);
    let dates = Dates::default();
    dates.hour.set(11_500 * 24);
    let profile = Profile { sources: vec![folder("mac"), folder("drive")], ..s.profile() };
    let engine = Meddler(s.engine(), || {}, dates.clone());
    let mut app = App::open(engine, profile, &s.root.join("home")).unwrap();
    let first = full(&mut app);

    fs::rename(folder("drive"), s.root.join("unplugged")).unwrap();
    for day in 0..4 {
        dates.wait(if day == 0 { 1 } else { 24 });
        s.write("mac/x", "2".repeat(day + 2));
        let report = app.backup(day % 2 == 0).unwrap();
        assert!(report.unreadable.iter().any(|m| m.contains("drive")), "{:?}", report.unreadable);
        assert_eq!(app.catalog().get(&s.path("mac/x"), None).unwrap().unwrap().size, day as u64 + 2);
        app.cleanup(false).unwrap();
    }
    let photo = s.path("drive/photo");
    let restored = app.restore(&photo, Some(&first), &s.root.join("out")).unwrap();
    assert_eq!(fs::read(restored).unwrap(), b"precious");
    // Nothing else changed, but it must still be reported.
    assert!(!app.backup(false).unwrap().unreadable.is_empty());

    fs::rename(s.root.join("unplugged"), folder("drive")).unwrap();
    dates.wait(1);
    assert!(app.backup(false).unwrap().unreadable.is_empty());
    assert!(app.catalog().get(&photo, None).unwrap().is_some());
}

#[test]
fn a_source_deleted_inside_another_is_just_deleted() {
    let s = Setup::new();
    s.write("inner/x", "1");
    let profile = Profile { sources: vec![s.source.clone(), s.source.join("inner")], ..s.profile() };
    let mut app = s.app_with(profile);
    full(&mut app);
    fs::remove_dir_all(s.source.join("inner")).unwrap();
    assert!(app.backup(false).unwrap().unreadable.is_empty());
    assert!(app.catalog().get(&s.path("inner/x"), None).unwrap().is_none());
}

/// A stand-in for restic, since a real backup would need to be big to be slow enough.
#[cfg(unix)]
#[test]
fn a_full_backup_tells_how_far_it_is() {
    use std::os::unix::fs::PermissionsExt;
    let s = Setup::new();
    let binary = s.root.join("restic");
    let script = r#"#!/bin/sh
[ "$RESTIC_PROGRESS_FPS" = 1 ] && echo '{"message_type":"status","seconds_remaining":5,"total_files":4,"files_done":1,"total_bytes":40,"bytes_done":10}'
echo '{"message_type":"summary","snapshot_id":"abc","total_files_processed":4,"data_added":40}'
"#;
    fs::write(&binary, script).unwrap();
    fs::set_permissions(&binary, fs::Permissions::from_mode(0o755)).unwrap();
    let told = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let listener = told.clone();
    let on_progress: fernback_agent::engine::OnProgress =
        std::sync::Arc::new(move |progress| listener.lock().unwrap().push(progress));
    let engine = Restic { binary, on_progress: Some(on_progress), ..s.engine() };

    engine.backup(std::slice::from_ref(&s.source), &[], &Label::default()).unwrap();
    let seen = std::mem::take(&mut *told.lock().unwrap());
    assert_eq!(seen.len(), 2);
    let progress = seen[0].as_ref().unwrap();
    assert_eq!((progress.bytes, progress.total_bytes, progress.seconds_left), (10, Some(40), Some(5)));
    assert!(seen[1].is_none(), "the bar must go away when the backup ends");

    let partial = Some(Partial { base: "a".into(), changes: "b".into() });
    engine.backup(std::slice::from_ref(&s.source), &[], &Label { partial, ..Label::default() }).unwrap();
    assert!(told.lock().unwrap().is_empty(), "small backups needn't count files first");
}
