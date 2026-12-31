//! The background agent: decides when to work, does one job at a time, and records how it went.

use crate::app::{App, BackupKind, Failure, lock, write_json};
use crate::engine::{Busy, DriveFull, Engine};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

const MINUTE: u64 = 60;
const HOUR: u64 = 60 * MINUTE;
const DAY: u64 = 24 * HOUR;
const BACKUP_EVERY: u64 = HOUR;
const BACKUP_EVERY_ON_BATTERY: u64 = 3 * HOUR;
const PROVE_EVERY: u64 = DAY;
const CLEAN_EVERY: u64 = DAY;
/// Freeing space rewrites files on the backup drive, so do it less often.
const PRUNE_EVERY: u64 = 7 * DAY;
const PROVE_FILES: usize = 50;
const RETRY_AFTER: [u64; 3] = [5 * MINUTE, 15 * MINUTE, HOUR];
/// Tell the user after this long without a backup, whatever the reason.
const STALE_AFTER: u64 = 3 * DAY;
/// Short enough to notice a drive being plugged in, or the computer waking.
pub const TICK: Duration = Duration::from_secs(30);
const LOW_BATTERY: u32 = 20;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    #[default]
    Idle,
    BackingUp,
    Proving,
    CleaningUp,
    WaitingForDrive,
    WaitingForPower,
    WaitingToRetry,
}

/// Saved for the command line and the apps to show. Times are seconds since 1970.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Status {
    pub phase: Phase,
    /// When the agent first ran, so a backup that never works still counts as overdue.
    pub first_run: Option<u64>,
    /// When the last good backup started. "Nothing changed" counts.
    pub last_backup: Option<u64>,
    pub last_attempt: Option<u64>,
    /// Failures since the last good backup.
    pub failures: usize,
    pub error: Option<String>,
    /// Files missing from the backup because they can't be read.
    pub unreadable: Vec<String>,
    pub warnings: Vec<String>,
    pub last_proof: Option<u64>,
    pub proven_files: usize,
    /// Empty if the last proof passed. Tested again each time, until they pass.
    pub proof_failures: Vec<Failure>,
    pub last_cleanup: Option<u64>,
    pub last_prune: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Power {
    PluggedIn,
    Battery,
    LowBattery,
}

#[derive(Debug, Clone, Copy)]
pub struct Conditions {
    pub now: u64,
    /// The backup drive is plugged in and holds our backup.
    pub connected: bool,
    /// Asked only when a backup is due, since asking starts a program.
    pub power: fn() -> Power,
}

/// What the user asked for, to do as soon as possible.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Orders {
    pub backup: bool,
    pub test: bool,
}

/// True if it never happened, was long enough ago, or is in the future because the clock moved.
fn is_due(last: Option<u64>, every: u64, now: u64) -> bool {
    last.is_none_or(|last| last > now || now - last >= every)
}

/// Why not to back up now, or `None` to go ahead.
pub fn wait_reason(status: &Status, on: Conditions) -> Option<Phase> {
    let retry_after = RETRY_AFTER[status.failures.saturating_sub(1).min(RETRY_AFTER.len() - 1)];
    if !is_due(status.last_backup, BACKUP_EVERY, on.now) {
        return Some(Phase::Idle);
    } else if !on.connected {
        return Some(Phase::WaitingForDrive);
    } else if status.failures > 0 && !is_due(status.last_attempt, retry_after, on.now) {
        return Some(Phase::WaitingToRetry);
    }
    match (on.power)() {
        Power::LowBattery => Some(Phase::WaitingForPower),
        Power::Battery if !is_due(status.last_backup, BACKUP_EVERY_ON_BATTERY, on.now) => Some(Phase::Idle),
        _ => None,
    }
}

/// Something worth interrupting the user for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Problem {
    /// Stays the same, so that apps can tell problems apart. Listed in docs/api.md.
    pub code: &'static str,
    /// Written for the user.
    pub message: String,
}

fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

pub fn problems(status: &Status, now: u64) -> Vec<Problem> {
    let mut all = Vec::new();
    let mut add = |code, message| all.push(Problem { code, message });
    if !status.proof_failures.is_empty() {
        let files = count(status.proof_failures.len(), "file failed its", "files failed their");
        add("restore_test_failed", format!("{files} restore test"));
    }
    let since = status.last_backup.or(status.first_run);
    if since.is_some_and(|since| since > now + HOUR) {
        add("clock_wrong", "The last backup is dated in the future. Check this computer's clock".into());
    } else if let Some(since) = since
        && now.saturating_sub(since) >= STALE_AFTER
    {
        add("no_recent_backup", format!("No backup for {} days", (now - since) / DAY));
    } else if status.failures >= RETRY_AFTER.len() {
        add("backups_failing", "The last few backups failed".into());
    }
    // Only while there are backups to test. Otherwise the problem above says enough.
    if let (Some(backup), Some(tested)) = (status.last_backup, status.last_proof.or(status.first_run))
        && backup.saturating_sub(tested) >= STALE_AFTER
    {
        add("restore_test_overdue", format!("No restore test has finished for {} days", (backup - tested) / DAY));
    }
    if !status.unreadable.is_empty() {
        let n = status.unreadable.len();
        let items =
            count(n, "file or folder can't be read, so it isn't", "files or folders can't be read, so they aren't");
        add("unreadable", format!("{items} backed up"));
    }
    all
}

fn status_file(home: &Path) -> PathBuf {
    home.join("status.json")
}

/// The last saved status, or an empty one if there is none.
pub fn load_status(home: &Path) -> Status {
    fs::read(status_file(home)).ok().and_then(|text| serde_json::from_slice(&text).ok()).unwrap_or_default()
}

/// True while an agent is running for this folder.
pub fn is_running(home: &Path) -> bool {
    fs::File::open(home.join("agent.lock")).is_ok_and(|file| file.try_lock_shared().is_err())
}

pub struct Service<E: Engine, F: Fn() -> Result<App<E>>> {
    home: PathBuf,
    /// The app is opened for each job, so the command line can be used in between.
    open: F,
    status: Status,
    orders: Orders,
    on_change: Box<dyn Fn()>,
    _lock: fs::File,
}

impl<E: Engine, F: Fn() -> Result<App<E>>> Service<E, F> {
    pub fn new(home: &Path, open: F) -> Result<Self> {
        let lock = lock(&home.join("agent.lock")).context("the background agent is already running")?;
        Ok(Self {
            home: home.to_owned(),
            open,
            status: load_status(home),
            orders: Orders::default(),
            on_change: Box::new(|| {}),
            _lock: lock,
        })
    }

    /// Calls this each time the saved status changes.
    pub fn on_change(&mut self, f: impl Fn() + 'static) {
        self.on_change = Box::new(f);
    }

    pub fn order(&mut self, orders: Orders) {
        self.orders.backup |= orders.backup;
        self.orders.test |= orders.test;
    }

    pub fn status(&self) -> &Status {
        &self.status
    }

    fn save(&mut self, change: impl FnOnce(&mut Status)) -> Result<()> {
        let before = self.status.clone();
        change(&mut self.status);
        if self.status == before {
            return Ok(());
        }
        write_json(&status_file(&self.home), &self.status)?;
        (self.on_change)();
        Ok(())
    }

    /// Does whatever is due now. An error means the status could not be saved.
    pub fn step(&mut self, on: Conditions) -> Result<()> {
        self.save(|s| s.first_run = s.first_run.or(Some(on.now)))?;
        let orders = self.orders;
        let is_ordered = orders.backup || orders.test;
        // What the user asked for is done as soon as the drive is back.
        let wait =
            if is_ordered && !on.connected { Some(Phase::WaitingForDrive) } else { wait_reason(&self.status, on) };
        if let Some(phase) = wait.filter(|_| !(on.connected && is_ordered)) {
            return self.save(|s| {
                s.phase = phase;
                if phase == Phase::WaitingForDrive {
                    // Unplugging isn't a failure. Try again as soon as it's back.
                    s.failures = 0;
                    s.error = None;
                }
            });
        }
        let mut app = match (self.open)() {
            Ok(app) => app,
            // Someone is using the command line. Try again at the next tick.
            Err(error) if error.is::<Busy>() => return Ok(()),
            Err(error) => {
                self.orders = Orders::default();
                return self.failed(on, error);
            }
        };
        self.orders = Orders::default();
        if wait.is_some() && !orders.backup {
            // A test between backups.
            let error = match app.sync() {
                Ok(()) => self.prove(on, &mut app)?,
                Err(error) => Some(format!("The restore test could not run: {error:#}")),
            };
            return self.save(|s| {
                s.phase = Phase::Idle;
                s.warnings.extend(error);
            });
        }
        self.save(|s| s.phase = Phase::BackingUp)?;
        let report = match app.backup(false) {
            Ok(report) => report,
            Err(error) if error.is::<DriveFull>() => {
                self.failed(on, error)?;
                // Deleting old backups may be the only way to make room for new ones.
                let warnings = self.look_after(on, &mut app, false, true)?;
                return self.save(|s| {
                    s.phase = Phase::WaitingToRetry;
                    s.warnings = warnings;
                });
            }
            Err(error) => return self.failed(on, error),
        };
        let mut warnings = app.take_warnings();
        self.save(|s| {
            s.last_backup = Some(on.now);
            s.last_attempt = Some(on.now);
            s.failures = 0;
            s.error = None;
            s.unreadable = report.unreadable;
        })?;
        warnings.extend(self.look_after(on, &mut app, orders.test, false)?);
        // Keep earlier warnings through quiet hours, so they aren't gone before anyone looks.
        let is_quiet = report.kind == BackupKind::Nothing && warnings.is_empty();
        self.save(|s| {
            s.phase = Phase::Idle;
            if !is_quiet {
                s.warnings = warnings;
            }
        })
    }

    /// Tests restores and deletes old backups, whichever is due. Returns warnings.
    fn look_after(&mut self, on: Conditions, app: &mut App<E>, test: bool, is_full: bool) -> Result<Vec<String>> {
        let mut warnings = Vec::new();
        if is_due(self.status.last_proof, PROVE_EVERY, on.now) || !self.status.proof_failures.is_empty() || test {
            warnings.extend(self.prove(on, app)?);
        }
        // Old backups may be all that's left if new ones can't be restored, so only delete after a good test.
        let is_proven = !is_due(self.status.last_proof, PROVE_EVERY, on.now) && self.status.proof_failures.is_empty();
        if is_proven && is_due(self.status.last_cleanup, CLEAN_EVERY, on.now) {
            self.save(|s| s.phase = Phase::CleaningUp)?;
            match app.cleanup(false) {
                Ok(_) => self.save(|s| s.last_cleanup = Some(on.now))?,
                Err(error) => warnings.push(format!("Old backups could not be cleaned up: {error:#}")),
            }
            if is_due(self.status.last_prune, if is_full { DAY } else { PRUNE_EVERY }, on.now) {
                match app.free_space() {
                    Ok(()) => self.save(|s| s.last_prune = Some(on.now))?,
                    Err(error) => warnings.push(format!("Space could not be freed: {error:#}")),
                }
            }
            warnings.extend(app.take_warnings());
        }
        Ok(warnings)
    }

    /// Restores some files to test them. Returns a warning if the test couldn't run.
    fn prove(&mut self, on: Conditions, app: &mut App<E>) -> Result<Option<String>> {
        self.save(|s| s.phase = Phase::Proving)?;
        let again: Vec<_> = self.status.proof_failures.iter().map(|f| f.path.clone()).collect();
        let proof = app.prove(PROVE_FILES, &again).and_then(|proof| {
            if !proof.failed.is_empty() {
                // If the drive was just unplugged, that isn't the backup's fault, and this fails too.
                app.sync()?;
            }
            Ok(proof)
        });
        match proof {
            Ok(proof) => self.save(|s| {
                s.last_proof = Some(on.now);
                s.proven_files = proof.matched + proof.restored;
                s.proof_failures = proof.failed;
            })?,
            Err(error) => return Ok(Some(format!("The restore test could not run: {error:#}"))),
        }
        Ok(None)
    }

    fn failed(&mut self, on: Conditions, error: anyhow::Error) -> Result<()> {
        self.save(|s| {
            s.phase = Phase::WaitingToRetry;
            s.last_attempt = Some(on.now);
            s.failures += 1;
            s.error = Some(format!("{error:#}"));
        })
    }
}

/// Reads the output of `pmset -g batt`.
fn parse_power(pmset: &str) -> Power {
    if !pmset.contains("'Battery Power'") {
        return Power::PluggedIn;
    }
    let before = pmset.split_once('%').map_or("", |(before, _)| before);
    let level = before.rsplit(|c: char| !c.is_ascii_digit()).next().and_then(|digits| digits.parse::<u32>().ok());
    if level.is_some_and(|level| level < LOW_BATTERY) { Power::LowBattery } else { Power::Battery }
}

/// Mac only for now. Elsewhere this says it's plugged in.
pub fn power() -> Power {
    if !cfg!(target_os = "macos") {
        return Power::PluggedIn;
    }
    let output = std::process::Command::new("/usr/bin/pmset").args(["-g", "batt"]).output();
    output.map_or(Power::PluggedIn, |out| parse_power(&String::from_utf8_lossy(&out.stdout)))
}

/// When the next backup is due, if that's all it's waiting for.
pub fn next_backup(status: &Status, now: u64) -> Option<u64> {
    let next = status.last_backup? + BACKUP_EVERY;
    (status.phase == Phase::Idle && next > now).then_some(next)
}

/// True if the drive is plugged in and really holds the backup. Also if we may not look, since
/// then trying to use it gives an error worth showing.
pub fn is_connected(repo: &Path) -> bool {
    match fs::metadata(repo.join("config")) {
        Ok(meta) => meta.is_file(),
        Err(error) => error.kind() == std::io::ErrorKind::PermissionDenied,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const READY: Conditions = Conditions { now: 100 * DAY, connected: true, power: || Power::PluggedIn };

    #[test]
    fn backs_up_hourly_and_catches_up_after_sleep() {
        let status = |ago| Status { last_backup: Some(READY.now - ago), ..Status::default() };
        assert_eq!(wait_reason(&Status::default(), READY), None);
        assert_eq!(wait_reason(&status(59 * MINUTE), READY), Some(Phase::Idle));
        assert_eq!(wait_reason(&status(HOUR), READY), None);
        assert_eq!(wait_reason(&status(9 * DAY), READY), None);
        // The clock moved back.
        let ahead = Status { last_backup: Some(READY.now + DAY), ..Status::default() };
        assert_eq!(wait_reason(&ahead, READY), None);
    }

    #[test]
    fn waits_for_the_drive_and_power_only_when_due() {
        let away = Conditions { connected: false, ..READY };
        let low = Conditions { power: || Power::LowBattery, ..READY };
        assert_eq!(wait_reason(&Status::default(), away), Some(Phase::WaitingForDrive));
        assert_eq!(wait_reason(&Status::default(), low), Some(Phase::WaitingForPower));
        let fresh = Status { last_backup: Some(READY.now), ..Status::default() };
        assert_eq!(wait_reason(&fresh, away), Some(Phase::Idle));
        let battery = Conditions { power: || Power::Battery, ..READY };
        let ago = |hours| Status { last_backup: Some(READY.now - hours * HOUR), ..Status::default() };
        assert_eq!(wait_reason(&ago(2), battery), Some(Phase::Idle));
        assert_eq!(wait_reason(&ago(3), battery), None);
    }

    #[test]
    fn retries_less_often_each_time() {
        for (failures, wait) in [(1, 5 * MINUTE), (2, 15 * MINUTE), (3, HOUR), (50, HOUR)] {
            let status = |ago| Status { failures, last_attempt: Some(READY.now - ago), ..Status::default() };
            assert_eq!(wait_reason(&status(wait - 1), READY), Some(Phase::WaitingToRetry));
            assert_eq!(wait_reason(&status(wait), READY), None);
        }
    }

    #[test]
    fn speaks_up_when_backups_stop_for_any_reason() {
        let quiet =
            Status { first_run: Some(0), last_backup: Some(10 * DAY), last_proof: Some(9 * DAY), ..Status::default() };
        assert!(problems(&quiet, 12 * DAY).is_empty());
        let found = |status: &Status, now| {
            let all = problems(status, now).into_iter();
            all.map(|p| (p.code, p.message)).collect::<Vec<_>>()
        };
        assert_eq!(found(&quiet, 13 * DAY), [("no_recent_backup", "No backup for 3 days".into())]);
        let never = Status { first_run: Some(0), ..Status::default() };
        assert_eq!(found(&never, 4 * DAY), [("no_recent_backup", "No backup for 4 days".into())]);
        let one = Status { unreadable: vec!["x".into()], ..Status::default() };
        let message = "1 file or folder can't be read, so it isn't backed up".into();
        assert_eq!(found(&one, 0), [("unreadable", message)]);
    }

    #[test]
    fn reads_the_battery_level() {
        let battery = |source, level| {
            format!("Now drawing from '{source}'\n -InternalBattery-0 (id=123)\t{level}%; discharging; 1:02")
        };
        assert_eq!(parse_power(&battery("Battery Power", 9)), Power::LowBattery);
        assert_eq!(parse_power(&battery("Battery Power", 100)), Power::Battery);
        assert_eq!(parse_power(&battery("AC Power", 9)), Power::PluggedIn);
        assert_eq!(parse_power("Now drawing from 'AC Power'\n"), Power::PluggedIn);
    }
}
