//! Runs against the real restic. Set FERNBACK_RESTIC, or have restic on PATH.

use fernback_agent::app::{App, BackupResult, Profile, snapshot_path};
use fernback_agent::engine::{Engine, Kind, Password, Restic};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

struct Setup {
    _temp: tempfile::TempDir,
    root: PathBuf,
    source: PathBuf,
}

impl Setup {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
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
        }
    }
    fn app(&self) -> App<Restic> {
        let profile = Profile {
            repo: self.root.join("repo"),
            sources: vec![self.source.clone()],
            excludes: vec!["node_modules".into()],
            password_file: None,
        };
        App::open(self.engine(), profile, &self.root.join("home")).unwrap()
    }
    fn write(&self, name: &str, text: impl AsRef<[u8]>) {
        let path = self.source.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    fn path(&self, name: &str) -> String {
        snapshot_path(&self.source.join(name)).unwrap()
    }
}

fn full(app: &mut App<Restic>) -> String {
    match app.backup(true).unwrap() {
        BackupResult::Done(done) => {
            assert!(done.errors.is_empty(), "{:?}", done.errors);
            done.snapshot_id
        }
        other => panic!("{other:?}"),
    }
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

fn from_catalog(app: &App<Restic>, snapshot: &str) -> Listing {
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

fn assert_catalog_matches(setup: &Setup, app: &App<Restic>) {
    let engine = setup.engine();
    for s in engine.snapshots().unwrap() {
        assert_eq!(from_catalog(app, &s.id), from_engine(&engine, &s.id), "snapshot {}", s.id);
    }
}

#[test]
fn restores_the_right_version() {
    let s = Setup::new();
    s.write("notes.txt", "one");
    s.write("odd [name] *?\\ $HOME.txt", "odd");
    s.write("odd n *?\\ $HOME.txt", "decoy");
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

    let odd = app.restore(&s.path("odd [name] *?\\ $HOME.txt"), None, &out).unwrap();
    assert_eq!(fs::read(odd).unwrap(), b"odd");

    let photos = s.path("photos");
    assert!(app.restore(&photos, None, &out).unwrap_err().to_string().contains("was deleted"));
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
fn skips_the_scan_only_when_nothing_changed() {
    let s = Setup::new();
    s.write("x", "1");
    let mut app = s.app();
    // The first run creates the source, so let its events settle into history.
    std::thread::sleep(std::time::Duration::from_secs(2));
    full(&mut app);
    std::thread::sleep(std::time::Duration::from_secs(2));
    assert!(matches!(app.backup(false).unwrap(), BackupResult::NothingChanged));
    s.write("x", "2");
    assert!(matches!(app.backup(false).unwrap(), BackupResult::Done(_)), "missed an edit made just now");
    assert_eq!(app.catalog().history(&s.path("x")).unwrap().len(), 2);
    fs::remove_file(s.source.join("x")).unwrap();
    assert!(matches!(app.backup(false).unwrap(), BackupResult::Done(_)), "missed a deletion");
}

#[test]
#[cfg(unix)]
fn reports_unreadable_files_and_tries_them_again() {
    use std::os::unix::fs::PermissionsExt;
    let s = Setup::new();
    s.write("ok", "1");
    s.write("secret", "2");
    let secret = s.source.join("secret");
    fs::set_permissions(&secret, fs::Permissions::from_mode(0o000)).unwrap();
    let mut app = s.app();
    let BackupResult::Done(done) = app.backup(false).unwrap() else { panic!() };
    assert!(done.errors.iter().any(|e| e.contains("secret")), "{:?}", done.errors);
    fs::set_permissions(&secret, fs::Permissions::from_mode(0o600)).unwrap();
    let BackupResult::Done(done) = app.backup(false).unwrap() else { panic!("did not try again") };
    assert!(done.errors.is_empty());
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

#[test]
fn proof_passes_for_good_backups_and_fails_for_damaged_ones() {
    let s = Setup::new();
    for n in 0..20 {
        s.write(&format!("d [{}]/f{n}*", n % 3), format!("contents {n}"));
    }
    let mut app = s.app();
    full(&mut app);
    s.write("d [0]/f0*", "changed since");
    let proof = app.prove(50).unwrap();
    assert_eq!((proof.matched, proof.restored, proof.failed.len()), (19, 1, 0), "{:?}", proof.failed);

    // Flip a byte in the middle of every data pack.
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
    fs::remove_dir_all(s.root.join("cache")).unwrap();
    assert!(!app.prove(50).unwrap().failed.is_empty(), "damage was not noticed");
}

#[test]
fn a_second_copy_cannot_run_at_the_same_time() {
    let s = Setup::new();
    let _app = s.app();
    let profile = Profile { repo: s.root.join("repo"), sources: vec![], excludes: vec![], password_file: None };
    assert!(App::open(s.engine(), profile, &s.root.join("home")).is_err());
}
