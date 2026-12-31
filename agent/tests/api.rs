//! Drives the real agent the way an app would. Needs restic, as end_to_end.rs does.

use serde_json::{Value, json};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

#[cfg(unix)]
type Stream = std::os::unix::net::UnixStream;
#[cfg(windows)]
type Stream = fs::File;

/// A path as the timeline shows it.
fn timeline(path: &Path) -> String {
    fernback_agent::app::snapshot_path(path).unwrap()
}

struct Agent {
    temp: tempfile::TempDir,
    process: Child,
}

impl Agent {
    fn start() -> Self {
        let temp = tempfile::tempdir().unwrap();
        fs::create_dir(temp.path().join("files")).unwrap();
        fs::write(temp.path().join("files/notes.txt"), "one").unwrap();
        let process = Self::spawn(&temp);
        let agent = Self { temp, process };
        agent.connect();
        agent
    }
    fn spawn(temp: &tempfile::TempDir) -> Child {
        let mut command = Command::new(env!("CARGO_BIN_EXE_fernback"));
        command.args(["agent", "run"]).env("FERNBACK_HOME", temp.path().join("home")).env_remove("FERNBACK_PASSWORD");
        command
            .env("FERNBACK_PIPE", Self::pipe(temp))
            .stderr(fs::File::create(temp.path().join("agent.log")).unwrap())
            .spawn()
            .unwrap()
    }
    fn pipe(temp: &tempfile::TempDir) -> String {
        format!("fernback-test-{}", temp.path().file_name().unwrap().to_str().unwrap())
    }
    #[cfg(unix)]
    fn open(&self) -> std::io::Result<Stream> {
        let stream = Stream::connect(self.temp.path().join("home/agent.sock"))?;
        stream.set_read_timeout(Some(Duration::from_secs(60)))?;
        Ok(stream)
    }
    #[cfg(windows)]
    fn open(&self) -> std::io::Result<Stream> {
        let name = format!(r"\\.\pipe\{}", Self::pipe(&self.temp));
        fs::File::options().read(true).write(true).open(name)
    }
    fn restart(&mut self) {
        self.process.kill().unwrap();
        self.process.wait().unwrap();
        self.process = Self::spawn(&self.temp);
        self.connect();
    }
    fn path(&self, name: &str) -> PathBuf {
        name.split('/').fold(dunce::canonicalize(self.temp.path()).unwrap(), |path, part| path.join(part))
    }
    fn connect(&self) -> App {
        let started = Instant::now();
        loop {
            let error = match self.open() {
                Ok(stream) => return App(BufReader::new(stream)),
                Err(error) => error,
            };
            if started.elapsed() > Duration::from_secs(20) {
                let log = fs::read_to_string(self.temp.path().join("agent.log")).unwrap();
                panic!("the agent didn't start: {error}\n{log}");
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    fn set_up(&self) -> App {
        let mut app = self.connect();
        let params =
            json!({"repo": self.path("drive/Fernback"), "sources": [self.path("files")], "password": "pass word"});
        let status = app.ok("setup", params);
        assert_eq!(status["isSetUp"], true);
        self.wait_until("the first backup", |s| s["phase"] == "idle" && !s["lastCleanup"].is_null());
        app
    }
    fn wait_until(&self, what: &str, is_done: impl Fn(&Value) -> bool) -> Value {
        let mut app = self.connect();
        let mut status = app.ok("subscribe", Value::Null);
        while !is_done(&status) {
            let next = app.read();
            assert_eq!(next["method"], "status", "waiting for {what}");
            status = next["params"].clone();
        }
        status
    }
}

impl Drop for Agent {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

struct App(BufReader<Stream>);

impl App {
    fn read(&mut self) -> Value {
        let mut line = String::new();
        self.0.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap()
    }
    fn send(&mut self, text: &str) -> Value {
        self.0.get_mut().write_all(format!("{text}\n").as_bytes()).unwrap();
        self.read()
    }
    fn call(&mut self, method: &str, params: Value) -> Value {
        self.send(&json!({"jsonrpc": "2.0", "id": 7, "method": method, "params": params}).to_string())
    }
    fn ok(&mut self, method: &str, params: Value) -> Value {
        let reply = self.call(method, params);
        assert!(reply["error"].is_null(), "{method}: {reply}");
        assert_eq!(reply["id"], 7);
        reply["result"].clone()
    }
    fn error(&mut self, method: &str, params: Value) -> (i64, String) {
        let reply = self.call(method, params);
        (reply["error"]["code"].as_i64().expect("no error"), reply["error"]["message"].as_str().unwrap().to_owned())
    }
}

#[test]
fn an_app_can_set_up_back_up_browse_and_restore() {
    let mut agent = Agent::start();
    let mut app = agent.set_up();
    let status = app.ok("status", Value::Null);
    assert_eq!(
        (&status["isConnected"], &status["problems"], &status["provenFiles"]),
        (&json!(true), &json!([]), &json!(1))
    );
    assert!(status["driveTotal"].as_u64() >= status["driveFree"].as_u64() && status["driveFree"].as_u64() > Some(0));
    assert!(status["nextBackup"].as_u64() > status["lastBackup"].as_u64());

    fs::write(agent.path("files/notes.txt"), "version two").unwrap();
    app.ok("backup", Value::Null);
    let notes = timeline(&agent.path("files/notes.txt"));
    let started = Instant::now();
    let versions = loop {
        let versions = app.ok("history", json!({"path": notes}));
        if versions.as_array().unwrap().len() == 2 {
            break versions;
        }
        assert!(started.elapsed() < Duration::from_secs(60), "the backup never came");
        std::thread::sleep(Duration::from_millis(50));
    };
    assert_eq!((&versions[0]["size"], &versions[0]["isCurrent"]), (&json!(11), &json!(true)));
    assert_eq!(
        (&versions[1]["size"], &versions[1]["isCurrent"], &versions[1]["kind"]),
        (&json!(3), &json!(false), &json!("file"))
    );

    let old = json!({"path": notes, "snapshot": versions[1]["snapshot"], "target": agent.path("out")});
    let restored = app.ok("restore", old)["path"].as_str().unwrap().to_owned();
    assert_eq!(fs::read_to_string(restored).unwrap(), "one");

    let snapshots = app.ok("snapshots", Value::Null);
    assert_eq!((snapshots.as_array().unwrap().len(), &snapshots[0]["isFull"]), (2, &json!(true)));
    let listed = app.ok("list", json!({"path": timeline(&agent.path("files")), "snapshot": snapshots[0]["id"]}));
    assert_eq!((&listed[0]["name"], &listed[0]["size"]), (&json!("notes.txt"), &json!(3)));
    assert_eq!(app.ok("search", json!({"text": "note", "limit": 5}))[0]["path"], json!(notes));
    assert_eq!(app.ok("recent", json!({"path": timeline(&agent.path("files")), "limit": 1}))[0]["path"], json!(notes));
    assert_eq!(app.ok("size", json!({"path": timeline(&agent.path("files"))})), json!({"files": 1, "bytes": 11}));

    // A restart keeps everything.
    agent.restart();
    let again = agent.connect().ok("status", Value::Null);
    assert_eq!((&again["isSetUp"], again["lastBackup"].is_null()), (&json!(true), false));
}

#[test]
fn a_test_can_be_asked_for_between_backups() {
    let agent = Agent::start();
    let mut app = agent.set_up();
    let before = app.ok("status", Value::Null);
    fs::write(agent.path("files/more.txt"), "more").unwrap();
    std::thread::sleep(Duration::from_millis(1100));
    app.ok("test", Value::Null);
    let after = agent
        .wait_until("the test", |s| s["phase"] == "idle" && s["lastProof"].as_u64() > before["lastProof"].as_u64());
    assert_eq!(after["lastBackup"], before["lastBackup"], "a test must not count as a backup");
}

#[test]
fn settings_change_what_is_backed_up() {
    let agent = Agent::start();
    let mut app = agent.set_up();
    fs::create_dir(agent.path("more")).unwrap();
    fs::write(agent.path("more/extra.txt"), "extra").unwrap();
    let sources = json!([agent.path("files"), agent.path("more")]);
    let status = app.ok("settings", json!({"sources": sources, "excludes": ["cache", "Library/Logs"]}));
    assert_eq!((&status["sources"], &status["excludes"]), (&sources, &json!(["cache", "Library/Logs"])));
    let started = Instant::now();
    while app.ok("search", json!({"text": "extra", "limit": 5})) == json!([]) {
        assert!(started.elapsed() < Duration::from_secs(60), "the new folder was never backed up");
        std::thread::sleep(Duration::from_millis(50));
    }
    for bad in [json!([]), json!([agent.path("nowhere")]), json!([agent.path("drive/Fernback")])] {
        assert_eq!(app.error("settings", json!({"sources": bad, "excludes": []})).0, -32000);
    }
    assert!(app.error("settings", json!({"sources": sources, "excludes": ["*.tmp"]})).1.contains("patterns"));
    assert_eq!(app.ok("status", Value::Null)["sources"], sources, "a bad change was saved");
}

#[test]
fn setup_mistakes_leave_nothing_behind() {
    let agent = Agent::start();
    let mut app = agent.connect();
    let status = app.ok("status", Value::Null);
    assert_eq!((&status["isSetUp"], &status["problems"]), (&json!(false), &json!([])));
    assert_eq!(app.error("snapshots", Value::Null).0, -32002);
    let files = agent.path("files");
    let repo = agent.path("drive/Fernback");
    for (repo, source, password) in [
        (&repo, &files, ""),
        (&repo, &files, " padded "),
        (&repo, &agent.path("nowhere"), "fine"),
        (&files, &files, "fine"),
    ] {
        let (code, message) = app.error("setup", json!({"repo": repo, "sources": [source], "password": password}));
        assert_eq!(code, -32000, "{message}");
        assert!(!agent.path("home/password").exists() && !agent.path("home/profile.json").exists());
    }
    assert!(!repo.exists(), "a failed setup made the backup folder");
    // The password must not come back in errors.
    let (code, message) = app.error("setup", json!({"password": "hunter2", "sources": "wrong"}));
    assert_eq!(code, -32602);
    assert!(!message.contains("hunter2"));
}

#[test]
fn only_the_user_can_connect_and_nonsense_is_survived() {
    let agent = Agent::start();
    let mut app = agent.set_up();
    #[cfg(unix)]
    for name in ["home/agent.sock", "home/password"] {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(fs::metadata(agent.path(name)).unwrap().permissions().mode() & 0o777, 0o600);
    }
    assert_eq!(app.send("nonsense")["error"]["code"], -32700);
    assert_eq!(app.send("{\"id\": 1}")["error"]["code"], -32600);
    assert_eq!(app.error("explode", Value::Null).0, -32601);
    assert_eq!(app.error("list", json!({"nope": 1})).0, -32602);
    assert_eq!(app.error("restore", json!({"path": "/x", "target": "relative"})).0, -32602);
    assert_eq!(app.error("list", json!({"path": "/", "snapshot": "ffffffff"})).0, -32000);
    // Closing in the middle of a request must not hurt anyone else.
    let mut rude = agent.connect();
    rude.0.get_mut().write_all(b"{\"id\": 1, \"meth").unwrap();
    drop(rude);
    assert_eq!(app.ok("status", Value::Null)["isSetUp"], true);
}

#[test]
fn a_new_computer_can_carry_on_with_an_old_backup() {
    let old = Agent::start();
    let mut app = old.set_up();
    let notes = timeline(&old.path("files/notes.txt"));
    let found = app.ok("history", json!({"path": notes}));

    let new = Agent::start();
    let mut app = new.connect();
    fs::write(new.path("files/fresh.txt"), "fresh").unwrap();
    let repo = old.path("drive/Fernback");
    let mut params = json!({"repo": repo, "sources": [new.path("files")], "password": "pass word"});
    assert_eq!(app.error("setup", params.clone()).0, -32003, "took over a backup without asking");
    params["useExisting"] = json!(true);
    params["password"] = json!("wrong");
    assert_eq!(app.error("setup", params.clone()).0, -32000);
    assert!(!new.path("home/password").exists() && !new.path("home/profile.json").exists());
    params["password"] = json!("pass word");
    app.ok("setup", params.clone());
    new.wait_until("the first backup", |s| s["phase"] == "idle" && !s["lastBackup"].is_null());

    assert_eq!(app.ok("snapshots", Value::Null).as_array().unwrap().len(), 2);
    let restore = json!({"path": notes, "snapshot": found[0]["snapshot"], "target": new.path("out")});
    let restored = app.ok("restore", restore)["path"].as_str().unwrap().to_owned();
    assert_eq!(fs::read_to_string(restored).unwrap(), "one");
    assert_eq!(app.ok("search", json!({"text": "fresh", "limit": 5}))[0]["isCurrent"], true);

    params["repo"] = json!(new.path("empty"));
    let other = Agent::start();
    let (code, message) = other.connect().error("setup", params);
    assert!(code == -32000 && message.contains("no backup"), "{message}");
}

fn restic(agent: &Agent, password: &str) -> bool {
    let binary = std::env::var_os("FERNBACK_RESTIC").unwrap_or_else(|| "restic".into());
    let mut command = Command::new(binary);
    command.args(["--no-cache", "snapshots", "--repo"]).arg(agent.path("drive/Fernback"));
    command.env("RESTIC_PASSWORD", password).stdout(Stdio::null()).stderr(Stdio::null()).status().unwrap().success()
}

#[test]
fn two_setups_at_once_make_one_working_backup() {
    let mut results = Vec::new();
    for delay in [0, 150, 400] {
        let agent = Agent::start();
        let params =
            json!({"repo": agent.path("drive/Fernback"), "sources": [agent.path("files")], "password": "pass word"});
        let replies: Vec<Value> = std::thread::scope(|scope| {
            let calls: Vec<_> = (0..2)
                .map(|n| {
                    let mut app = agent.connect();
                    let params = params.clone();
                    scope.spawn(move || {
                        std::thread::sleep(Duration::from_millis(n * delay));
                        app.call("setup", params)
                    })
                })
                .collect();
            calls.into_iter().map(|c| c.join().unwrap()).collect()
        });
        let worked = replies.iter().filter(|r| r["error"].is_null()).count();
        let keys = fs::read_dir(agent.path("drive/Fernback/keys")).unwrap().count();
        let status = agent.wait_until("a result", |s| !s["lastBackup"].is_null() || !s["error"].is_null());
        println!("delay {delay}: {worked} setups worked, {keys} keys, error: {}", status["error"]);
        results.push((worked, keys, status["error"].is_null()));
    }
    assert!(results.iter().all(|r| *r == (1, 1, true)), "(setups that worked, keys, can back up): {results:?}");
}

#[test]
fn the_password_the_user_chose_is_the_one_that_opens_the_backup() {
    let mut agent = Agent::start();
    agent.process.kill().unwrap();
    agent.process.wait().unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_fernback"));
    command.args(["agent", "run"]).env("FERNBACK_HOME", agent.path("home")).env("FERNBACK_PASSWORD", "from the shell");
    command.env("FERNBACK_PIPE", Agent::pipe(&agent.temp));
    agent.process = command.stderr(Stdio::null()).spawn().unwrap();
    agent.set_up();
    assert!(!restic(&agent, "from the shell") && restic(&agent, "pass word"), "the chosen password doesn't work");
}

#[test]
fn an_app_that_paused_gets_whole_messages_or_a_closed_connection() {
    let agent = Agent::start();
    agent.set_up();
    let mut app = agent.connect();
    app.ok("subscribe", Value::Null);
    // Many unreadable files, as without Full Disk Access. The app is suspended for a while.
    let file = agent.path("home/status.json");
    let mut status: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    status["unreadable"] = (0..2000).map(|n| format!("/Users/ana/Library/Mail/{n}: can't be read")).collect();
    fs::write(&file, status.to_string()).unwrap();
    std::thread::sleep(Duration::from_secs(18));
    // This fails if the connection is already closed.
    let _ = app.0.get_mut().write_all(b"{\"id\": 8, \"method\": \"status\"}\n");
    loop {
        let mut line = String::new();
        // If the connection ends, even halfway through a line, the app knows to connect again.
        if app.0.read_line(&mut line).is_err() || !line.ends_with('\n') {
            return;
        }
        let Ok(message) = serde_json::from_str::<Value>(&line) else {
            panic!("half a message, then another on the same line: ...{}", &line[line.len() - 60..]);
        };
        if message["id"] == 8 {
            return;
        }
    }
}
