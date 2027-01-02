//! The backup engine. Everything that touches backup storage goes through [`Engine`].

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;

/// Marks the snapshots Fernback made, so other restic snapshots in the repo are left alone.
const TAG: &str = "fernback";
/// Tags on small backups: what they build on, and the file listing their changes.
const BASE_TAG: &str = "fernback-base:";
const CHANGES_TAG: &str = "fernback-changes:";
/// Tag that puts snapshots in order, since a computer's clock can be wrong.
const NUMBER_TAG: &str = "fernback-number:";
/// Most arguments of one kind to pass to a single restic call.
const ARG_CHUNK: usize = 200;
/// Most data to rewrite at once when freeing space, so backups aren't held up for hours.
const MAX_REPACK: &str = "20G";
/// Restic's exit code when another restic, running or crashed, has locked the backup.
const LOCKED: i32 = 11;

/// Another Fernback, or restic, is using this backup right now.
#[derive(Debug)]
pub struct Busy;

impl std::fmt::Display for Busy {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("Fernback is already busy with this backup. Try again in a moment")
    }
}

impl std::error::Error for Busy {}

/// There is no space left on the drive being written to.
#[derive(Debug)]
pub struct DriveFull;

impl std::fmt::Display for DriveFull {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("the backup drive is full")
    }
}

impl std::error::Error for DriveFull {}

/// There is no space to restore into. This says nothing about the backup.
#[derive(Debug)]
pub struct NoRoom;

impl std::fmt::Display for NoRoom {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("there isn't enough free space where the files are being restored")
    }
}

impl std::error::Error for NoRoom {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    File,
    Dir,
    Symlink,
    Other,
}

/// A file or folder inside a snapshot. Paths always use `/`.
#[derive(Debug, Clone)]
pub struct Node {
    pub path: String,
    pub kind: Kind,
    pub size: u64,
    pub mtime_ns: i64,
}

#[derive(Debug, Clone)]
pub struct Snapshot {
    pub id: String,
    pub time_ns: i64,
    /// Goes up with each backup.
    pub number: u64,
    /// Which computer made it.
    pub computer: String,
    /// What was backed up, as named on that computer. For a small backup, only what changed.
    pub sources: Vec<String>,
    /// Set if this holds only what changed since another snapshot.
    pub partial: Option<Partial>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Partial {
    /// The snapshot just before this one. Without it, this one can't show whole folders.
    pub base: String,
    /// Name of the file inside this snapshot that lists its changes.
    pub changes: String,
}

/// What to note on a new snapshot.
#[derive(Debug, Clone, Default)]
pub struct Label {
    pub number: u64,
    /// An earlier full snapshot. Files with the same size and dates as there aren't read again.
    pub parent: Option<String>,
    /// Marks a backup that holds only changes.
    pub partial: Option<Partial>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffKind {
    Added,
    Removed,
    /// File contents changed.
    Modified,
    /// Only metadata changed. A symlink's target counts as metadata.
    Metadata,
    /// Became a different kind of thing. The engine does not report children for these.
    TypeChanged,
}

#[derive(Debug, Clone)]
pub struct Diff {
    pub path: String,
    pub kind: DiffKind,
}

#[derive(Debug)]
pub struct BackupOutcome {
    pub snapshot_id: String,
    pub files: u64,
    pub bytes_added: u64,
    /// Problems reading the source. The snapshot exists but is missing these files.
    pub errors: Vec<ReadError>,
}

/// How far a full backup has come.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    /// Looked at so far, whether or not they had changed.
    pub files: u64,
    pub bytes: u64,
    /// `None` while still counting, since a half-counted total would make it look nearly done.
    pub total_files: Option<u64>,
    pub total_bytes: Option<u64>,
    pub seconds_left: Option<u64>,
}

/// Told about once a second during a full backup, and with `None` when it ends.
pub type OnProgress = Arc<dyn Fn(Option<Progress>) + Send + Sync>;

#[derive(Debug, Clone)]
pub struct ReadError {
    pub path: Option<PathBuf>,
    pub message: String,
}

pub trait Engine {
    fn init(&self) -> Result<()>;
    /// Backs up `targets` whole.
    fn backup(&self, targets: &[PathBuf], excludes: &[String], label: &Label) -> Result<BackupOutcome>;
    /// Fernback's snapshots, oldest first.
    fn snapshots(&self) -> Result<Vec<Snapshot>>;
    /// Every node in a snapshot, or everything at and below `under`.
    fn list(&self, snapshot: &str, under: Option<&str>, each: &mut dyn FnMut(Node) -> Result<()>) -> Result<()>;
    /// The given folders and their direct children.
    fn list_dirs(&self, snapshot: &str, dirs: &[String], each: &mut dyn FnMut(Node) -> Result<()>) -> Result<()>;
    fn diff(&self, from: &str, to: &str) -> Result<Vec<Diff>>;
    /// Removes snapshots. Their space stays in use until `prune`.
    fn forget(&self, snapshots: &[String]) -> Result<()>;
    /// Frees the space that no snapshot needs.
    fn prune(&self) -> Result<()>;
    /// Notes which data is really there, so that anything lost is saved again by the next full backup.
    fn repair(&self) -> Result<()>;
    /// The contents of one small file.
    fn read(&self, snapshot: &str, path: &str) -> Result<Vec<u8>>;
    /// Restores `names`, which are paths relative to the folder `dir`, into `target`.
    fn restore(&self, snapshot: &str, dir: &str, names: &[String], target: &Path) -> Result<()>;
}

#[derive(Debug, Clone)]
pub enum Password {
    Value(String),
    File(PathBuf),
}

pub struct Restic {
    pub binary: PathBuf,
    pub repo: PathBuf,
    pub cache: PathBuf,
    pub password: Password,
    /// Tells this computer's snapshots from those of others in the same backup.
    pub computer: String,
    pub on_progress: Option<OnProgress>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct RawStatus {
    total_files: u64,
    files_done: u64,
    total_bytes: u64,
    bytes_done: u64,
    seconds_remaining: u64,
}

#[derive(Deserialize)]
struct RawNode {
    path: String,
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    size: u64,
    mtime: Option<String>,
}

#[derive(Deserialize)]
struct RawSnapshot {
    id: String,
    time: String,
    #[serde(default)]
    hostname: String,
    #[serde(default)]
    paths: Vec<String>,
    #[serde(default)]
    tags: Vec<String>,
}

#[derive(Deserialize)]
struct RawDiff {
    path: String,
    modifier: String,
}

#[derive(Deserialize)]
struct RawSummary {
    snapshot_id: String,
    total_files_processed: u64,
    data_added: u64,
}

/// Reads restic's progress. `is_counted` stays true once restic knows the totals.
fn progress(line: &str, is_counted: &mut bool) -> Option<Progress> {
    let raw: RawStatus = serde_json::from_str(line).ok()?;
    // Restic doesn't say when it's done counting, but only then does it guess the time left.
    *is_counted |= raw.seconds_remaining > 0;
    let total = |total: u64, done: u64| is_counted.then_some(total.max(done));
    Some(Progress {
        files: raw.files_done,
        bytes: raw.bytes_done,
        total_files: total(raw.total_files, raw.files_done),
        total_bytes: total(raw.total_bytes, raw.bytes_done),
        seconds_left: Some(raw.seconds_remaining).filter(|s| *s > 0),
    })
}

/// Restic reports most problems as JSON, but some as plain text.
fn read_error(line: &str) -> Option<ReadError> {
    if line.trim().is_empty() || message_type(line).as_deref() == Some("exit_error") {
        return None;
    }
    if let Some(path) = line.strip_suffix(" does not exist, skipping") {
        return Some(ReadError { path: Some(path.into()), message: line.to_owned() });
    }
    let json: serde_json::Value = serde_json::from_str(line).unwrap_or_default();
    let path = json["item"].as_str().filter(|p| !p.is_empty()).map(PathBuf::from);
    Some(ReadError { path, message: json["error"]["message"].as_str().unwrap_or(line).to_owned() })
}

pub fn parse_time(text: &str) -> Result<i64> {
    let time = chrono::DateTime::parse_from_rfc3339(text).with_context(|| format!("bad time {text:?}"))?;
    // Dates outside 1677-2262 do not fit in nanoseconds; clamp instead of failing a backup.
    Ok(time.timestamp_nanos_opt().unwrap_or(if time.timestamp() < 0 { i64::MIN } else { i64::MAX }))
}

/// Makes a literal name safe to use in a restic pattern.
pub fn escape_pattern(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for c in name.chars() {
        match c {
            '*' | '?' | '[' => out.extend(['[', c, ']']),
            '\\' if cfg!(unix) => out.push_str("\\\\"),
            c => out.push(c),
        }
    }
    out
}

fn failure(what: &str, errors: &str) -> anyhow::Error {
    if errors.contains("no space left on device") || errors.contains("not enough space on the disk") {
        return anyhow::Error::new(DriveFull).context(format!("{what} failed"));
    }
    anyhow::anyhow!("{what} failed: {}", summarize(errors))
}

/// Restic can print pages of errors. This picks the one that made it stop.
fn summarize(errors: &str) -> String {
    let fatal = errors.lines().rev().find(|line| message_type(line).as_deref() == Some("exit_error"));
    let json: serde_json::Value = fatal.and_then(|line| serde_json::from_str(line).ok()).unwrap_or_default();
    json["message"].as_str().map_or(errors.trim(), |message| message.trim_start_matches("Fatal: ")).to_owned()
}

fn message_type(line: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(line).ok()?;
    Some(value.get("message_type")?.as_str()?.to_owned())
}

impl Restic {
    fn command(&self) -> Command {
        let mut cmd = Command::new(&self.binary);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        // The user's own restic settings must not redirect Fernback to another repo.
        for (key, _) in std::env::vars_os() {
            if key.to_string_lossy().starts_with("RESTIC_") {
                cmd.env_remove(key);
            }
        }
        match &self.password {
            Password::Value(value) => cmd.env("RESTIC_PASSWORD", value),
            Password::File(path) => cmd.env("RESTIC_PASSWORD_FILE", path),
        };
        cmd.arg("--repo").arg(&self.repo).arg("--cache-dir").arg(&self.cache);
        cmd.arg("--json").stdin(Stdio::null());
        cmd
    }

    /// Runs restic, handing over stdout line by line. Returns the exit code and stderr.
    fn run(&self, mut cmd: Command, each: &mut dyn FnMut(&str) -> Result<()>) -> Result<(i32, String)> {
        let result = self.run_once(&mut cmd, each)?;
        if result.0 != LOCKED {
            return Ok(result);
        }
        // This removes only locks left behind by a crash, never those still in use.
        let mut unlock = self.command();
        unlock.arg("unlock");
        self.run_once(&mut unlock, &mut |_| Ok(()))?;
        match self.run_once(&mut cmd, each)? {
            (LOCKED, _) => Err(Busy.into()),
            result => Ok(result),
        }
    }

    fn run_once(&self, cmd: &mut Command, each: &mut dyn FnMut(&str) -> Result<()>) -> Result<(i32, String)> {
        let mut child = cmd
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .with_context(|| format!("could not start restic at {}", self.binary.display()))?;
        let mut stderr = child.stderr.take().expect("stderr is piped");
        let errors = std::thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = stderr.read_to_end(&mut bytes);
            String::from_utf8_lossy(&bytes).into_owned()
        });
        let mut result = Ok(());
        for line in BufReader::new(child.stdout.take().expect("stdout is piped")).lines() {
            result = line.map_err(Into::into).and_then(|line| each(&line));
            if result.is_err() {
                let _ = child.kill();
                break;
            }
        }
        let status = child.wait()?;
        let errors = errors.join().unwrap_or_default();
        result?;
        Ok((status.code().unwrap_or(-1), errors))
    }

    fn run_ok(&self, what: &str, cmd: Command, each: &mut dyn FnMut(&str) -> Result<()>) -> Result<()> {
        let (code, errors) = self.run(cmd, each)?;
        if code != 0 {
            return Err(failure(what, &errors));
        }
        Ok(())
    }

    fn list_with(&self, cmd: Command, each: &mut dyn FnMut(Node) -> Result<()>) -> Result<()> {
        self.run_ok("listing a snapshot", cmd, &mut |line| {
            if message_type(line).as_deref() != Some("node") {
                return Ok(());
            }
            let raw: RawNode = serde_json::from_str(line)?;
            each(Node {
                kind: match raw.kind.as_str() {
                    "file" => Kind::File,
                    "dir" => Kind::Dir,
                    "symlink" => Kind::Symlink,
                    _ => Kind::Other,
                },
                mtime_ns: raw.mtime.as_deref().map(parse_time).transpose()?.unwrap_or(0),
                path: raw.path,
                size: raw.size,
            })
        })
    }
}

impl Engine for Restic {
    fn init(&self) -> Result<()> {
        let mut cmd = self.command();
        cmd.arg("init");
        self.run_ok("creating the backup", cmd, &mut |_| Ok(()))
    }

    fn backup(&self, targets: &[PathBuf], excludes: &[String], label: &Label) -> Result<BackupOutcome> {
        let mut cmd = self.command();
        cmd.args(["backup", "--tag", TAG, "--host", &self.computer]);
        cmd.arg("--tag").arg(format!("{NUMBER_TAG}{}", label.number));
        match &label.parent {
            Some(parent) => cmd.arg("--parent").arg(parent),
            None => cmd.arg("--force"),
        };
        if let Some(Partial { base, changes }) = &label.partial {
            cmd.arg("--tag").arg(format!("{BASE_TAG}{base},{CHANGES_TAG}{changes}"));
        }
        for pattern in excludes {
            cmd.arg(format!("--exclude={pattern}"));
        }
        // Thousands of paths don't fit on a command line, and this format needs no escaping.
        let mut list = tempfile::NamedTempFile::new()?;
        for target in targets {
            list.write_all(target.to_str().context("path is not valid Unicode")?.as_bytes())?;
            list.write_all(&[0])?;
        }
        list.flush()?;
        // Counting everything first takes a while, and a backup of only changes is soon done.
        let on_progress = self.on_progress.as_ref().filter(|_| label.partial.is_none());
        if on_progress.is_some() {
            cmd.env("RESTIC_PROGRESS_FPS", "1");
        } else {
            cmd.args(["--quiet", "--no-scan"]);
        }
        cmd.arg("--files-from-raw").arg(list.path());
        let mut summary = None;
        let mut is_counted = false;
        let result = self.run(cmd, &mut |line| {
            match (message_type(line).as_deref(), on_progress) {
                (Some("summary"), _) => summary = Some(serde_json::from_str::<RawSummary>(line)?),
                (Some("status"), Some(tell)) => {
                    if let Some(progress) = progress(line, &mut is_counted) {
                        tell(Some(progress));
                    }
                }
                _ => {}
            }
            Ok(())
        });
        if let Some(tell) = on_progress {
            tell(None);
        }
        let (code, errors) = result?;
        // Exit code 3 means a snapshot was made, but some files could not be read.
        let Some(summary) = summary.filter(|_| code == 0 || code == 3) else {
            return Err(failure("backup", &errors));
        };
        let mut errors: Vec<_> = errors.lines().filter_map(read_error).collect();
        if code == 3 && errors.is_empty() {
            errors.push(ReadError { path: None, message: "restic could not read some files".into() });
        }
        Ok(BackupOutcome {
            snapshot_id: summary.snapshot_id,
            files: summary.total_files_processed,
            bytes_added: summary.data_added,
            errors,
        })
    }

    fn snapshots(&self) -> Result<Vec<Snapshot>> {
        let mut cmd = self.command();
        cmd.args(["snapshots", "--tag", TAG]);
        let mut text = String::new();
        self.run_ok("listing snapshots", cmd, &mut |line| {
            text.push_str(line);
            Ok(())
        })?;
        let raw: Vec<RawSnapshot> = serde_json::from_str(&text)?;
        let mut all = raw
            .into_iter()
            .map(|s| {
                let tag = |prefix| s.tags.iter().find_map(|t| t.strip_prefix(prefix)).map(str::to_owned);
                let partial = match (tag(BASE_TAG), tag(CHANGES_TAG)) {
                    (Some(base), Some(changes)) => Some(Partial { base, changes }),
                    (None, None) => None,
                    // Never mistake a damaged small backup for a full one.
                    _ => Some(Partial { base: String::new(), changes: String::new() }),
                };
                Ok(Snapshot {
                    time_ns: parse_time(&s.time)?,
                    number: tag(NUMBER_TAG).and_then(|n| n.parse().ok()).unwrap_or(0),
                    id: s.id,
                    computer: s.hostname,
                    sources: s.paths,
                    partial,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        all.sort_by_key(|s| (s.number, s.time_ns));
        Ok(all)
    }

    fn list(&self, snapshot: &str, under: Option<&str>, each: &mut dyn FnMut(Node) -> Result<()>) -> Result<()> {
        let mut cmd = self.command();
        cmd.args(["ls", "--recursive", "--", snapshot]).args(under);
        self.list_with(cmd, each)
    }

    fn list_dirs(&self, snapshot: &str, dirs: &[String], each: &mut dyn FnMut(Node) -> Result<()>) -> Result<()> {
        for chunk in dirs.chunks(ARG_CHUNK) {
            let mut cmd = self.command();
            cmd.args(["ls", "--", snapshot]).args(chunk);
            self.list_with(cmd, each)?;
        }
        Ok(())
    }

    fn diff(&self, from: &str, to: &str) -> Result<Vec<Diff>> {
        let mut cmd = self.command();
        cmd.args(["diff", "--metadata", "--", from, to]);
        let mut out = Vec::new();
        let mut finished = false;
        self.run_ok("comparing snapshots", cmd, &mut |line| {
            let message = message_type(line);
            finished |= message.as_deref() == Some("statistics");
            if message.as_deref() == Some("change") {
                let raw: RawDiff = serde_json::from_str(line)?;
                let has = |c| raw.modifier.contains(c);
                let kind = if has('T') {
                    DiffKind::TypeChanged
                } else if has('+') {
                    DiffKind::Added
                } else if has('-') {
                    DiffKind::Removed
                } else if has('M') {
                    DiffKind::Modified
                } else if has('U') {
                    DiffKind::Metadata
                } else {
                    bail!("restic reported an unknown change {:?}", raw.modifier);
                };
                let path = if raw.path.len() > 1 { raw.path.trim_end_matches('/') } else { &raw.path };
                out.push(Diff { path: path.to_owned(), kind });
            }
            Ok(())
        })?;
        // The closing statistics are the only sign that the list of changes is whole.
        if !finished {
            bail!("restic's list of changes was cut short");
        }
        Ok(out)
    }

    fn forget(&self, snapshots: &[String]) -> Result<()> {
        for chunk in snapshots.chunks(ARG_CHUNK) {
            let mut cmd = self.command();
            cmd.args(["forget", "--"]).args(chunk);
            self.run_ok("removing snapshots", cmd, &mut |_| Ok(()))?;
        }
        Ok(())
    }

    fn prune(&self) -> Result<()> {
        let prune = |max_repack| {
            let mut cmd = self.command();
            cmd.args(["prune", "--max-unused", "10%", "--max-repack-size", max_repack]);
            self.run_ok("freeing space", cmd, &mut |_| Ok(()))
        };
        match prune(MAX_REPACK) {
            // Rewriting files needs some space first. Deleting whole ones needs hardly any.
            Err(error) if error.is::<DriveFull>() => prune("0"),
            result => result,
        }
    }

    fn repair(&self) -> Result<()> {
        let mut cmd = self.command();
        cmd.args(["repair", "index"]);
        self.run_ok("repairing the backup", cmd, &mut |_| Ok(()))
    }

    fn read(&self, snapshot: &str, path: &str) -> Result<Vec<u8>> {
        let mut cmd = self.command();
        cmd.args(["dump", "--", snapshot, path]);
        let output = cmd.output()?;
        if !output.status.success() {
            bail!("could not read {path} from the backup: {}", String::from_utf8_lossy(&output.stderr).trim());
        }
        Ok(output.stdout)
    }

    fn restore(&self, snapshot: &str, dir: &str, names: &[String], target: &Path) -> Result<()> {
        for chunk in names.chunks(ARG_CHUNK) {
            let restore = |options: &[&str]| {
                let mut cmd = self.command();
                cmd.arg("restore").args(options).arg("--target").arg(target);
                for name in chunk {
                    cmd.arg(format!("--include=/{}", escape_pattern(name)));
                }
                cmd.arg("--").arg(format!("{snapshot}:{dir}"));
                self.run_ok("restore", cmd, &mut |_| Ok(()))
            };
            let result = match restore(&[]) {
                // Freeing space can take an hour, and a full drive has no room for a lock. Neither should
                // hold up a restore. Without a lock, data may be moved meanwhile, but then restic fails.
                Err(error) if error.is::<Busy>() => restore(&["--no-lock"]).map_err(|_| Busy.into()),
                Err(error) if error.is::<DriveFull>() => restore(&["--no-lock"]),
                result => result,
            };
            result.map_err(|error| if error.is::<DriveFull>() { NoRoom.into() } else { error })?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_pattern_characters() {
        assert_eq!(escape_pattern("a[1]*?.txt"), "a[[]1][*][?].txt");
        assert_eq!(escape_pattern("plain name.txt"), "plain name.txt");
    }

    #[test]
    fn shortens_errors() {
        let fatal = r#"{"message_type":"exit_error","code":1,"message":"Fatal: wrong password"}"#;
        assert_eq!(summarize(&format!("noise\n{fatal}\n")), "wrong password");
        assert_eq!(summarize("plain text\n"), "plain text");
        let full = failure("backup", "write x: no space left on device");
        assert!(full.is::<DriveFull>());
        assert_eq!(format!("{full:#}"), "backup failed: the backup drive is full");
    }

    #[test]
    fn progress_has_totals_only_once_everything_is_counted() {
        let mut is_counted = false;
        let mut read = |line| progress(line, &mut is_counted).unwrap();
        let counting = r#"{"message_type":"status","percent_done":0.9,"total_files":10,"files_done":9,"total_bytes":100,"bytes_done":90}"#;
        let early = read(counting);
        assert_eq!((early.files, early.bytes, early.total_files, early.total_bytes), (9, 90, None, None));
        let counted = r#"{"message_type":"status","seconds_remaining":60,"total_files":1000,"files_done":20,"total_bytes":9000,"bytes_done":200}"#;
        let later = read(counted);
        assert_eq!((later.total_files, later.total_bytes, later.seconds_left), (Some(1000), Some(9000), Some(60)));
        // A file grew after it was counted, and restic has no more guesses.
        let end = read(r#"{"total_files":1000,"files_done":1000,"total_bytes":9000,"bytes_done":9100}"#);
        assert_eq!((end.total_bytes, end.seconds_left), (Some(9100), None));
    }

    #[test]
    fn parses_times_with_offsets() {
        assert_eq!(parse_time("1970-01-01T01:00:00.000000005+01:00").unwrap(), 5);
        assert!(parse_time("yesterday").is_err());
    }
}
