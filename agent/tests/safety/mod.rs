//! Ways that a backup could be lost, or fail without anyone knowing.

use super::*;
use fernback_agent::engine::DriveFull;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

const DAY: u64 = 86_400;
const START: u64 = 1_000_000_000;

fn at(now: u64) -> Conditions {
    Conditions { now, connected: true, power: || Power::PluggedIn }
}

#[derive(Default)]
struct Faults {
    backup: Cell<bool>,
    restore: Cell<bool>,
    /// Fail the next listing of snapshots after a failed restore, as a flaky drive would.
    snapshots_once: Cell<bool>,
    lose_new_packs: Cell<bool>,
    prunes: Cell<usize>,
}

struct Faulty(Restic, Rc<Faults>);
impl Engine for Faulty {
    fn init(&self) -> anyhow::Result<()> {
        self.0.init()
    }
    fn backup(&self, t: &[PathBuf], e: &[String], l: &Label) -> anyhow::Result<BackupOutcome> {
        if self.1.backup.get() {
            return Err(DriveFull.into());
        }
        let data = self.0.repo.join("data");
        let before = files_in(&data);
        let outcome = self.0.backup(t, e, l);
        if self.1.lose_new_packs.take() {
            for pack in files_in(&data).into_iter().filter(|f| !before.contains(f)) {
                fs::remove_file(pack).unwrap();
            }
            fs::remove_dir_all(&self.0.cache).unwrap();
        }
        outcome
    }
    fn snapshots(&self) -> anyhow::Result<Vec<Snapshot>> {
        if self.1.snapshots_once.take() {
            anyhow::bail!("listing snapshots failed: input/output error");
        }
        self.0.snapshots()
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
        self.1.prunes.set(self.1.prunes.get() + 1);
        self.0.prune()
    }
    fn repair(&self) -> anyhow::Result<()> {
        self.0.repair()
    }
    fn read(&self, s: &str, p: &str) -> anyhow::Result<Vec<u8>> {
        self.0.read(s, p)
    }
    fn restore(&self, s: &str, d: &str, n: &[String], t: &Path) -> anyhow::Result<()> {
        if self.1.restore.get() {
            self.1.snapshots_once.set(true);
            anyhow::bail!("restore failed: input/output error");
        }
        self.0.restore(s, d, n, t)
    }
}

fn two_sources(s: &Setup) -> Profile {
    Profile { sources: vec![s.source.join("mac"), s.source.join("drive")], ..s.profile() }
}

/// A new version of drive/doc each day for six days. Returns the sizes still in its history.
fn daily_versions(unplug_each_evening: bool) -> Vec<u64> {
    let s = Setup::new();
    s.write("mac/x", "1");
    let dates = Dates::default();
    dates.hour.set(11_500 * 24 + 9);
    let engine = Meddler(s.engine(), || {}, dates.clone());
    s.write("drive/doc", "1");
    let mut app = App::open(engine, two_sources(&s), &s.root.join("home")).unwrap();
    for day in 1..=6 {
        s.write("drive/doc", "v".repeat(day));
        app.backup(true).unwrap();
        dates.wait(8);
        if unplug_each_evening {
            fs::rename(s.source.join("drive"), s.root.join("away")).unwrap();
        }
        app.backup(false).unwrap();
        app.cleanup(false).unwrap();
        if unplug_each_evening {
            fs::rename(s.root.join("away"), s.source.join("drive")).unwrap();
        }
        dates.wait(16);
    }
    app.catalog().history(&s.path("drive/doc")).unwrap().into_iter().map(|e| e.size).collect()
}

#[test]
fn control_daily_versions_are_kept_while_the_drive_stays() {
    assert_eq!(daily_versions(false), (1..=6).rev().collect::<Vec<_>>());
}

#[test]
fn unplugging_a_source_each_evening_keeps_its_daily_versions() {
    assert_eq!(daily_versions(true), (1..=6).rev().collect::<Vec<_>>());
}

/// On Windows, the whole drive letter goes away instead.
#[test]
#[cfg(unix)]
fn an_empty_mount_point_is_not_a_deletion() {
    let s = Setup::new();
    s.write("mac/x", "1");
    s.write("drive/photo", "precious");
    let dates = Dates::default();
    dates.hour.set(11_500 * 24);
    let engine = Meddler(s.engine(), || {}, dates.clone());
    let mut app = App::open(engine, two_sources(&s), &s.root.join("home")).unwrap();
    full(&mut app);
    // Unmounted: the folder it was mounted on is still there, and empty.
    fs::rename(s.source.join("drive"), s.root.join("unplugged")).unwrap();
    fs::create_dir(s.source.join("drive")).unwrap();
    let mut reported = false;
    for day in 0..4 {
        dates.wait(if day == 0 { 1 } else { 24 });
        s.write("mac/x", "2".repeat(day + 2));
        reported |= !app.backup(true).unwrap().unreadable.is_empty();
        app.cleanup(false).unwrap();
    }
    let copies = app.catalog().history(&s.path("drive/photo")).unwrap().len();
    assert!(reported && copies > 0, "reported: {reported}, copies left: {copies}");
}

#[test]
fn a_backup_that_cannot_be_read_back_is_not_a_success() {
    let s = Setup::new();
    s.write("x", "1");
    let home = s.root.join("home");
    let faults = Rc::new(Faults::default());
    let mut agent = Service::new(&home, || App::open(Faulty(s.engine(), faults.clone()), s.profile(), &home)).unwrap();
    agent.step(at(START)).unwrap();
    s.write("important", "new work");
    // The drive said it saved these, and didn't.
    faults.lose_new_packs.set(true);
    agent.step(at(START + 3600)).unwrap();
    println!("{:#?}", agent.status());
    let is_hidden =
        agent.status().last_backup == Some(START + 3600) && problems(agent.status(), START + 3600).is_empty();
    let shown = s_has(&s, &home, "important");
    // An hour later
    s.write("other", "more");
    agent.step(at(START + 7200)).unwrap();
    println!("{:#?}", agent.status());
    assert!(shown || !is_hidden, "reported as a good backup, but the new file isn't in the timeline");
}

fn s_has(s: &Setup, home: &Path, name: &str) -> bool {
    let app = App::open(s.engine(), s.profile(), home).unwrap();
    app.catalog().get(&s.path(name), None).unwrap().is_some()
}

#[test]
fn a_failed_restore_test_is_not_forgotten_when_its_drive_is_unplugged() {
    let s = Setup::new();
    fs::create_dir(s.source.join("mac")).unwrap();
    s.write("drive/photo", "precious");
    let home = s.root.join("home");
    let mut agent = Service::new(&home, || App::open(s.engine(), two_sources(&s), &home)).unwrap();
    agent.step(at(START)).unwrap();
    let cleaned = agent.status().last_cleanup;
    damage(&s);
    s.write("mac/y", "new and fine");
    agent.step(at(START + DAY)).unwrap();
    assert!(!agent.status().proof_failures.is_empty(), "the test needs a failure");
    fs::rename(s.source.join("drive"), s.root.join("unplugged")).unwrap();
    agent.step(at(START + 2 * DAY)).unwrap();
    println!("{:#?}", agent.status());
    assert_eq!(agent.status().last_cleanup, cleaned, "cleanup ran, but the file never passed");
}

#[test]
fn nothing_is_deleted_when_the_restore_test_cannot_finish() {
    let s = Setup::new();
    s.write("x", "1");
    let home = s.root.join("home");
    let faults = Rc::new(Faults::default());
    let mut agent = Service::new(&home, || App::open(Faulty(s.engine(), faults.clone()), s.profile(), &home)).unwrap();
    agent.step(at(START)).unwrap();
    faults.restore.set(true);
    for day in 1..=5 {
        agent.step(at(START + day * DAY)).unwrap();
    }
    println!("{:#?}", agent.status());
    assert_eq!(agent.status().last_proof, Some(START));
    assert!(!problems(agent.status(), START + 5 * DAY).is_empty(), "no test finished for 5 days, and no problem");
    assert_eq!(agent.status().last_cleanup, Some(START), "deleted old backups without a good test");
}

#[test]
fn a_full_drive_still_gets_its_weekly_cleanup() {
    let s = Setup::new();
    s.write("x", "1");
    let home = s.root.join("home");
    let faults = Rc::new(Faults::default());
    let mut agent = Service::new(&home, || App::open(Faulty(s.engine(), faults.clone()), s.profile(), &home)).unwrap();
    agent.step(at(START)).unwrap();
    faults.backup.set(true);
    for day in 1..=9 {
        s.write("x", "2".repeat(day as usize + 1));
        agent.step(at(START + day * DAY)).unwrap();
    }
    assert!(faults.prunes.get() > 1, "space is never freed, so backups can never start again");
}

#[test]
fn one_backup_with_a_future_date_does_not_break_everything_after_it() {
    let s = Setup::new();
    let dates = Dates::default();
    let mut app = dates.app(&s);
    s.write("x", "1");
    full(&mut app);
    dates.wait(24 * 365);
    s.write("x", "22");
    full(&mut app);
    // The clock is put right.
    dates.wait(-24 * 364);
    for day in 0..5 {
        s.write("x", "3".repeat(3 + day));
        app.backup(false).unwrap();
        dates.wait(24);
    }
    let latest = app.catalog().get(&s.path("x"), None).unwrap().unwrap().size;
    let cleanup = app.cleanup(false).map_err(|e| e.to_string());
    assert!(latest == 7 && cleanup.is_ok(), "latest has {latest} bytes instead of 7; cleanup: {cleanup:?}");
}

#[test]
fn a_last_backup_in_the_future_does_not_hide_missing_backups() {
    let status = fernback_agent::service::Status {
        first_run: Some(START),
        last_backup: Some(START + 365 * DAY),
        ..Default::default()
    };
    assert!(!problems(&status, START + 30 * DAY).is_empty());
}

#[test]
#[cfg(unix)]
fn a_backup_folder_we_may_not_read_is_not_an_unplugged_drive() {
    let s = Setup::new();
    s.write("x", "1");
    let (home, repo) = (s.root.join("home"), s.root.join("repo"));
    let mut agent = Service::new(&home, || App::open(s.engine(), s.profile(), &home)).unwrap();
    let mode = |mode| fs::set_permissions(&repo, fs::Permissions::from_mode(mode)).unwrap();
    mode(0o000);
    let connected = fernback_agent::service::is_connected(&repo);
    agent.step(Conditions { connected, ..at(START) }).unwrap();
    mode(0o700);
    assert_ne!(agent.status().phase, Phase::WaitingForDrive, "{:?}", agent.status());
}

/// Not a bug: checks that random edits, permissions, dates, and cleanup never lose an unreadable file's last copy.
#[cfg(unix)]
fn unreadable_files_survive(seed: u64) {
    let s = Setup::new();
    let dates = Dates::default();
    let mut app = dates.app(&s);
    let mut random = Random(seed);
    let names = ["a/1", "a/2", "b/c/1", "b/c/2", "d"];
    let mut saved = HashMap::<&str, Vec<u8>>::new();
    let mut deleted = 0;
    for name in names {
        s.write(name, "0");
    }
    for step in 0..10 {
        for name in names {
            let path = s.source.join(name);
            let locked = fs::File::open(&path).is_err();
            match random.below(6) {
                0 | 1 if !locked => fs::write(&path, vec![b'x'; 2 + step * 50 + random.below(49)]).unwrap(),
                2 => fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap(),
                3 => fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap(),
                _ => {}
            }
        }
        app.backup(random.below(2) == 0).unwrap();
        for name in names {
            if let Ok(bytes) = fs::read(s.source.join(name)) {
                saved.insert(name, bytes);
            }
        }
        dates.wait(8 + random.below(20) as i64);
        let gone = app.cleanup(false).unwrap();
        deleted += gone.partial.len() + gone.full.len();
        for name in names {
            // Those that can be read are in the newest backup, so only the others are at risk.
            if fs::File::open(s.source.join(name)).is_ok() {
                continue;
            }
            let Some(wanted) = saved.get(name) else { continue };
            let newest = app.catalog().history(&s.path(name)).unwrap().into_iter().next();
            let newest = newest.unwrap_or_else(|| panic!("seed {seed} step {step}: no copy of {name}"));
            let out = app.restore(&s.path(name), Some(&newest.source), &s.root.join("out")).unwrap();
            fs::set_permissions(&out, fs::Permissions::from_mode(0o600)).unwrap();
            assert_eq!(&fs::read(out).unwrap(), wanted, "seed {seed} step {step} {name}");
        }
    }
    assert!(deleted > 0, "seed {seed} deleted only {deleted} snapshots, so it proves little");
}
#[test]
#[cfg(unix)]
fn unreadable_files_survive_1() {
    unreadable_files_survive(1)
}
#[test]
#[cfg(unix)]
fn unreadable_files_survive_2() {
    unreadable_files_survive(2)
}
#[test]
#[cfg(unix)]
fn unreadable_files_survive_3() {
    unreadable_files_survive(3)
}

/// Work saved on an old computer after its last full backup, then a new computer carries on.
#[test]
#[cfg(target_os = "macos")]
fn carrying_on_with_a_backup_keeps_the_old_computers_newest_work() {
    let s = Setup::new();
    let dates = Dates::default();
    s.write("thesis", "draft");
    let mut old = dates.app(&s);
    full(&mut old);
    dates.wait(8);
    s.write("thesis", "a whole day of work");
    quick(&mut old);
    drop(old);
    // The new computer has other folders. The old files haven't been restored yet.
    let home = s.root.join("new home");
    fs::create_dir(&home).unwrap();
    fs::create_dir(s.root.join("new")).unwrap();
    let profile = Profile { sources: vec![s.root.join("new")], ..s.profile() };
    let engine = Meddler(s.engine(), || {}, dates.clone());
    let mut new = App::open(engine, profile, &home).unwrap();
    for day in 0..3 {
        dates.wait(24);
        fs::write(s.root.join("new/x"), "x".repeat(day + 1)).unwrap();
        new.backup(true).unwrap();
        new.cleanup(false).unwrap();
    }
    let sizes: Vec<_> = new.catalog().history(&s.path("thesis")).unwrap().iter().map(|e| e.size).collect();
    assert_eq!(sizes, [19, 5], "the newest version is gone for good");
}

/// Looks at the timeline the way an app does, in the middle of building it.
struct Peek<F: Fn()>(Restic, F);
impl<F: Fn()> Engine for Peek<F> {
    fn init(&self) -> anyhow::Result<()> {
        self.0.init()
    }
    fn backup(&self, t: &[PathBuf], e: &[String], l: &Label) -> anyhow::Result<BackupOutcome> {
        self.0.backup(t, e, l)
    }
    fn snapshots(&self) -> anyhow::Result<Vec<Snapshot>> {
        self.0.snapshots()
    }
    fn list(&self, s: &str, u: Option<&str>, f: &mut dyn FnMut(Node) -> anyhow::Result<()>) -> anyhow::Result<()> {
        self.0.list(s, u, f)
    }
    fn list_dirs(&self, s: &str, d: &[String], f: &mut dyn FnMut(Node) -> anyhow::Result<()>) -> anyhow::Result<()> {
        self.0.list_dirs(s, d, f)
    }
    fn diff(&self, a: &str, b: &str) -> anyhow::Result<Vec<Diff>> {
        (self.1)();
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
fn a_timeline_being_rebuilt_does_not_pass_off_an_old_version_as_the_latest() {
    use fernback_agent::app::View;
    let s = Setup::new();
    let mut app = s.app();
    s.write("x", "old");
    full(&mut app);
    s.write("x", "the latest");
    full(&mut app);
    drop(app);
    let home = s.root.join("home");
    let seen = RefCell::new(None);
    let peek = || {
        let restored =
            View::open(s.engine(), &home).and_then(|view| view.restore(&s.path("x"), None, &s.root.join("out")));
        *seen.borrow_mut() = Some(restored.map(|path| fs::read_to_string(path).unwrap()).map_err(|e| e.to_string()));
    };
    let mut app = App::open(Peek(s.engine(), peek), s.profile(), &home).unwrap();
    app.rebuild().unwrap();
    drop(app);
    let seen = seen.into_inner().expect("the test should look");
    assert_ne!(seen, Ok("old".to_owned()), "restoring the latest version gave an old one, and called it a success");
}

#[test]
fn asking_for_a_backup_without_the_drive_is_not_silently_dropped() {
    use fernback_agent::service::Orders;
    let s = Setup::new();
    s.write("x", "1");
    let home = s.root.join("home");
    let mut agent = Service::new(&home, || App::open(s.engine(), s.profile(), &home)).unwrap();
    agent.step(at(START)).unwrap();
    // The user adds a folder or clicks "Back up now" with the drive unplugged, then plugs it in.
    agent.order(Orders { backup: true, test: false });
    agent.step(Conditions { connected: false, ..at(START + 60) }).unwrap();
    let phase = agent.status().phase;
    agent.step(at(START + 120)).unwrap();
    let backed_up = agent.status().last_backup == Some(START + 120);
    assert!(phase == Phase::WaitingForDrive && backed_up, "phase {phase:?}, backed up later: {backed_up}");
}

/// Two Macs often have the same user name, so the same folders.
#[test]
#[cfg(target_os = "macos")]
fn a_new_computer_with_the_same_folders_keeps_the_old_ones_newest_work() {
    let s = Setup::new();
    let dates = Dates::default();
    s.write("thesis", "draft");
    let mut old = dates.app(&s);
    full(&mut old);
    dates.wait(8);
    s.write("thesis", "a whole day of work");
    quick(&mut old);
    drop(old);
    fs::remove_file(s.source.join("thesis")).unwrap();
    let home = s.root.join("new home");
    fs::create_dir(&home).unwrap();
    let engine = Meddler(Restic { computer: "new mac".into(), ..s.engine() }, || {}, dates.clone());
    let mut new = App::open(engine, Profile { computer: "new mac".into(), ..s.profile() }, &home).unwrap();
    for day in 0..4 {
        dates.wait(24);
        s.write("x", "x".repeat(day + 1));
        new.backup(true).unwrap();
        new.cleanup(false).unwrap();
    }
    let sizes: Vec<_> = new.catalog().history(&s.path("thesis")).unwrap().iter().map(|e| e.size).collect();
    assert_eq!(sizes, [19, 5]);
}

#[test]
fn what_the_drive_lost_is_saved_again() {
    let s = Setup::new();
    s.write("x", "1");
    let home = s.root.join("home");
    let faults = Rc::new(Faults::default());
    let mut agent = Service::new(&home, || App::open(Faulty(s.engine(), faults.clone()), s.profile(), &home)).unwrap();
    agent.step(at(START)).unwrap();
    s.write("important", "new work");
    faults.lose_new_packs.set(true);
    agent.step(at(START + 3600)).unwrap();
    assert_eq!((agent.status().failures, agent.status().last_backup), (1, Some(START)));
    agent.step(at(START + 3600 + 300)).unwrap();
    assert_eq!((agent.status().failures, agent.status().error.clone()), (0, None));
    let restored = s.app().restore(&s.path("important"), None, &s.root.join("out")).unwrap();
    assert_eq!(fs::read(restored).unwrap(), b"new work");
}

#[test]
fn a_folder_the_user_emptied_is_not_a_missing_drive() {
    let s = Setup::new();
    s.write("mac/x", "1");
    s.write("drive/x", "1");
    let mut app = s.app_with(two_sources(&s));
    full(&mut app);
    fs::remove_file(s.source.join("drive/x")).unwrap();
    full(&mut app);
    assert!(app.catalog().get(&s.path("drive/x"), None).unwrap().is_none());
}

#[test]
fn a_snapshot_that_was_only_briefly_unreadable_comes_back() {
    let s = Setup::new();
    s.write("x", "1");
    let mut app = s.app();
    let first = full(&mut app);
    s.write("x", "22");
    full(&mut app);
    app.catalog().skip(&first).unwrap();
    app.sync().unwrap();
    assert_eq!(app.catalog().snapshots().unwrap().len(), 1);
    s.write("x", "333");
    full(&mut app);
    assert_eq!(app.catalog().snapshots().unwrap().len(), 3);
}
