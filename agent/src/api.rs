//! Answers the apps. See docs/api.md.

use crate::app::{Failure, View, drive_space, load_profile};
use crate::catalog::{Entry, Incomplete, Point};
use crate::engine::{Busy, Kind, Progress, Restic};
use crate::service::{Orders, Phase, Problem, is_connected, load_status, next_backup, problems};
use crate::setup;
use anyhow::{Context, Result};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const FAILED: i64 = -32000;
const BUSY: i64 = -32001;
const NOT_SET_UP: i64 = -32002;
const ALREADY_EXISTS: i64 = -32003;
const BAD_JSON: i64 = -32700;
const BAD_REQUEST: i64 = -32600;
const NO_METHOD: i64 = -32601;
const BAD_PARAMS: i64 = -32602;
const MAX_RESULTS: usize = 1000;
const MAX_REQUEST: u64 = 1 << 20;
/// Drives come and go without anyone saying so, so look now and then.
const RECHECK: Duration = Duration::from_secs(5);

/// Counts events, so that a thread can wait for the next one without missing any.
#[derive(Default)]
pub struct Signal {
    count: Mutex<u64>,
    changed: Condvar,
}

fn hold<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl Signal {
    pub fn send(&self) {
        *hold(&self.count) += 1;
        self.changed.notify_all();
    }

    pub fn count(&self) -> u64 {
        *hold(&self.count)
    }

    /// Returns once there's an event after number `seen`, or it takes too long.
    pub fn wait(&self, seen: u64, timeout: Duration) {
        let count = hold(&self.count);
        drop(self.changed.wait_timeout_while(count, timeout, |count| *count == seen));
    }
}

/// What the apps' connections share with the agent.
pub struct Hub {
    home: PathBuf,
    restic: PathBuf,
    orders: Mutex<Orders>,
    progress: Mutex<Option<Progress>>,
    /// Sent when there's something for the agent to do.
    pub wake: Signal,
    /// Sent when the status has changed.
    pub status: Signal,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct StatusReply {
    api_version: u32,
    is_set_up: bool,
    phase: Phase,
    progress: Option<Progress>,
    repo: Option<PathBuf>,
    is_connected: bool,
    drive_free: Option<u64>,
    drive_total: Option<u64>,
    sources: Vec<PathBuf>,
    excludes: Vec<String>,
    last_backup: Option<u64>,
    next_backup: Option<u64>,
    last_attempt: Option<u64>,
    failures: usize,
    error: Option<String>,
    last_proof: Option<u64>,
    proven_files: usize,
    proof_failures: Vec<Failure>,
    unreadable: Vec<String>,
    warnings: Vec<String>,
    last_cleanup: Option<u64>,
    problems: Vec<Problem>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SnapshotReply {
    id: String,
    time: i64,
    is_full: bool,
}

#[derive(Serialize)]
struct PointReply {
    id: String,
    time: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct EntryReply {
    path: String,
    name: String,
    kind: &'static str,
    size: u64,
    modified: i64,
    first: PointReply,
    last: PointReply,
    snapshot: String,
    is_current: bool,
}

fn seconds(ns: i64) -> i64 {
    ns.div_euclid(1_000_000_000)
}

impl From<Point> for PointReply {
    fn from(point: Point) -> Self {
        Self { id: point.id, time: seconds(point.time_ns) }
    }
}

impl From<Entry> for EntryReply {
    fn from(e: Entry) -> Self {
        let kind = match e.kind {
            Kind::File => "file",
            Kind::Dir => "folder",
            Kind::Symlink => "link",
            Kind::Other => "other",
        };
        Self {
            path: e.path,
            name: e.name,
            kind,
            size: e.size,
            modified: seconds(e.mtime_ns),
            first: e.first.into(),
            last: e.last.into(),
            snapshot: e.source,
            is_current: e.current,
        }
    }
}

fn entries(found: Vec<Entry>) -> Result<Value> {
    Ok(serde_json::to_value(found.into_iter().map(EntryReply::from).collect::<Vec<_>>())?)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SetupParams {
    repo: PathBuf,
    sources: Vec<PathBuf>,
    password: String,
    #[serde(default)]
    use_existing: bool,
}

#[derive(Deserialize)]
struct SettingsParams {
    sources: Vec<PathBuf>,
    excludes: Vec<String>,
}

#[derive(Deserialize)]
struct PathParams {
    path: String,
    snapshot: Option<String>,
}

#[derive(Deserialize)]
struct SearchParams {
    text: String,
    limit: usize,
}

#[derive(Deserialize)]
struct RecentParams {
    path: String,
    limit: usize,
}

#[derive(Deserialize)]
struct SizeParams {
    path: String,
}

#[derive(Deserialize)]
struct RestoreParams {
    path: String,
    snapshot: Option<String>,
    target: PathBuf,
}

/// An error that already has a JSON-RPC code.
#[derive(Debug)]
struct Coded(i64, String);

impl std::fmt::Display for Coded {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.1)
    }
}

impl std::error::Error for Coded {}

fn params<T: DeserializeOwned>(value: Value) -> Result<T> {
    // The value isn't repeated in the error, since it may hold a password.
    serde_json::from_value(value).map_err(|_| Coded(BAD_PARAMS, "wrong params for this method".into()).into())
}

impl Hub {
    /// Both paths must be absolute.
    pub fn new(home: &Path, restic: &Path) -> Arc<Self> {
        Arc::new(Self {
            home: home.to_owned(),
            restic: restic.to_owned(),
            orders: Mutex::default(),
            progress: Mutex::default(),
            wake: Signal::default(),
            status: Signal::default(),
        })
    }

    /// Hands over what the user asked for since last time.
    pub fn take_orders(&self) -> Orders {
        std::mem::take(&mut hold(&self.orders))
    }

    pub fn show_progress(&self, progress: Option<Progress>) {
        *hold(&self.progress) = progress;
        self.status.send();
    }

    fn order(&self, change: impl FnOnce(&mut Orders)) {
        change(&mut hold(&self.orders));
        self.wake.send();
    }

    fn view(&self) -> Result<View<Restic>> {
        let profile = load_profile(&self.home)?;
        View::open(setup::engine(&self.restic, &self.home, &profile)?, &self.home)
    }

    pub fn status(&self) -> Result<Value> {
        let status = load_status(&self.home);
        let profile = if setup::is_set_up(&self.home) { Some(load_profile(&self.home)?) } else { None };
        let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
        let is_connected = profile.as_ref().is_some_and(|p| is_connected(&p.repo));
        let space = profile.as_ref().filter(|_| is_connected).and_then(|p| drive_space(&p.repo));
        let problems = if profile.is_some() { problems(&status, now) } else { vec![] };
        let is_set_up = profile.is_some();
        let (repo, sources, excludes) =
            profile.map_or((None, vec![], vec![]), |p| (Some(p.repo), p.sources, p.excludes));
        Ok(serde_json::to_value(StatusReply {
            api_version: 1,
            is_set_up,
            phase: status.phase,
            progress: hold(&self.progress).clone().filter(|_| status.phase == Phase::BackingUp),
            repo,
            is_connected,
            drive_free: space.map(|s| s.0),
            drive_total: space.map(|s| s.1),
            sources,
            excludes,
            next_backup: next_backup(&status, now),
            last_backup: status.last_backup,
            last_attempt: status.last_attempt,
            failures: status.failures,
            error: status.error,
            last_proof: status.last_proof,
            proven_files: status.proven_files,
            proof_failures: status.proof_failures,
            unreadable: status.unreadable,
            warnings: status.warnings,
            last_cleanup: status.last_cleanup,
            problems,
        })?)
    }

    fn call(&self, method: &str, value: Value) -> Result<Value> {
        let needs_setup = !matches!(method, "status" | "subscribe" | "setup");
        if needs_setup && !setup::is_set_up(&self.home) {
            return Err(Coded(NOT_SET_UP, "Fernback isn't set up yet".into()).into());
        }
        match method {
            "status" | "subscribe" => self.status(),
            "setup" => {
                let p: SetupParams = params(value)?;
                setup::set_up_with_password(
                    &self.restic,
                    &self.home,
                    &p.repo,
                    &p.sources,
                    &p.password,
                    p.use_existing,
                )?;
                self.order(|o| o.backup = true);
                self.status.send();
                self.status()
            }
            "settings" => {
                let p: SettingsParams = params(value)?;
                setup::change_settings(&self.home, &p.sources, p.excludes)?;
                self.order(|o| o.backup = true);
                self.status.send();
                self.status()
            }
            "backup" => {
                self.order(|o| o.backup = true);
                Ok(json!({}))
            }
            "test" => {
                self.order(|o| o.test = true);
                Ok(json!({}))
            }
            // The timeline appears with the first backup. Until then, having none isn't an error.
            "snapshots" if !self.home.join("catalog.db").exists() => Ok(json!([])),
            "snapshots" => {
                let all = self.view()?.catalog().snapshots_with_kind()?;
                let all =
                    all.into_iter().map(|(p, is_full)| SnapshotReply { id: p.id, time: seconds(p.time_ns), is_full });
                Ok(serde_json::to_value(all.collect::<Vec<_>>())?)
            }
            "list" => {
                let p: PathParams = params(value)?;
                entries(self.view()?.catalog().children(&p.path, p.snapshot.as_deref())?)
            }
            "history" => {
                let p: PathParams = params(value)?;
                entries(self.view()?.catalog().history(&p.path)?)
            }
            "search" => {
                let p: SearchParams = params(value)?;
                entries(self.view()?.catalog().search(&p.text, p.limit.min(MAX_RESULTS))?)
            }
            "recent" => {
                let p: RecentParams = params(value)?;
                entries(self.view()?.catalog().recent(&p.path, p.limit.min(MAX_RESULTS))?)
            }
            "size" => {
                let p: SizeParams = params(value)?;
                let (files, bytes) = self.view()?.catalog().size(&p.path)?;
                Ok(json!({ "files": files, "bytes": bytes }))
            }
            "restore" => {
                let p: RestoreParams = params(value)?;
                if !p.target.is_absolute() {
                    return Err(Coded(BAD_PARAMS, "the target must be a full path".into()).into());
                }
                Ok(json!({ "path": self.view()?.restore(&p.path, p.snapshot.as_deref(), &p.target)? }))
            }
            _ => Err(Coded(NO_METHOD, format!("no method {method:?}")).into()),
        }
    }

    /// Answers one line. Returns the reply, if it needs one, and whether to send status changes from now on.
    pub fn answer(&self, line: &str) -> (Option<Value>, bool) {
        let fail = |id: Value, code: i64, message: &str| {
            Some(json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}}))
        };
        let Ok(mut request) = serde_json::from_str::<Value>(line) else {
            return (fail(Value::Null, BAD_JSON, "not valid JSON"), false);
        };
        let id = request.get("id").cloned();
        let value = request.get_mut("params").map(Value::take).unwrap_or(Value::Null);
        let Some(method) = request.get("method").and_then(Value::as_str) else {
            return (fail(id.unwrap_or(Value::Null), BAD_REQUEST, "there is no method"), false);
        };
        let result = self.call(method, value);
        let Some(id) = id else { return (None, false) };
        match result {
            Ok(result) => (Some(json!({"jsonrpc": "2.0", "id": id, "result": result})), method == "subscribe"),
            Err(error) => {
                let code = match error.downcast_ref::<Coded>() {
                    Some(coded) => coded.0,
                    None if error.is::<Busy>() || error.is::<Incomplete>() => BUSY,
                    None if error.is::<setup::AlreadyExists>() => ALREADY_EXISTS,
                    None => FAILED,
                };
                (fail(id, code, &format!("{error:#}")), false)
            }
        }
    }
}

#[cfg(unix)]
mod socket {
    use super::*;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::Shutdown;
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::net::{UnixListener, UnixStream};

    fn send(stream: &Mutex<UnixStream>, value: &Value) -> std::io::Result<()> {
        let mut line = value.to_string();
        line.push('\n');
        let mut stream = hold(stream);
        let sent = stream.write_all(line.as_bytes());
        if sent.is_err() {
            // Half a line may be sent. Closing tells the app to connect again and ask for everything.
            let _ = stream.shutdown(Shutdown::Both);
        }
        sent
    }

    fn send_changes(hub: &Hub, stream: &Mutex<UnixStream>, mut last: Value) -> Result<()> {
        loop {
            let seen = hub.status.count();
            let status = hub.status()?;
            if status != last {
                send(stream, &json!({"jsonrpc": "2.0", "method": "status", "params": status}))?;
                last = status;
            } else if hold(stream).peer_addr().is_err() {
                return Ok(());
            }
            hub.status.wait(seen, RECHECK);
        }
    }

    fn talk(hub: &Arc<Hub>, stream: UnixStream) -> Result<()> {
        // Don't let an app that stopped reading hold things up.
        stream.set_write_timeout(Some(Duration::from_secs(10)))?;
        let mut lines = BufReader::new(stream.try_clone()?);
        let stream = Arc::new(Mutex::new(stream));
        let mut is_subscribed = false;
        loop {
            let mut line = String::new();
            if lines.by_ref().take(MAX_REQUEST).read_line(&mut line)? == 0 {
                return Ok(());
            }
            if line.trim().is_empty() {
                continue;
            }
            let (reply, subscribe) = hub.answer(&line);
            let Some(reply) = reply else { continue };
            send(&stream, &reply)?;
            if subscribe && !is_subscribed {
                is_subscribed = true;
                let (hub, stream, last) = (hub.clone(), stream.clone(), reply["result"].clone());
                std::thread::spawn(move || {
                    let _ = send_changes(&hub, &stream, last);
                    // Otherwise the app would take the last status for the current one.
                    let _ = hold(&stream).shutdown(Shutdown::Both);
                });
            }
        }
    }

    /// Starts answering on `agent.sock`. Only call this while holding the agent's lock.
    pub fn serve(hub: Arc<Hub>) -> Result<()> {
        let path = hub.home.join("agent.sock");
        // One left over from before; the lock says no other agent is using it.
        if let Err(error) = std::fs::remove_file(&path)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            return Err(error.into());
        }
        let listener = UnixListener::bind(&path).with_context(|| format!("can't open {}", path.display()))?;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else {
                    std::thread::sleep(Duration::from_millis(100));
                    continue;
                };
                let hub = hub.clone();
                std::thread::spawn(move || {
                    let _ = talk(&hub, stream);
                });
            }
        });
        Ok(())
    }
}

#[cfg(unix)]
pub use socket::serve;

#[cfg(windows)]
#[path = "pipe.rs"]
mod pipe;
#[cfg(windows)]
pub use pipe::serve;
