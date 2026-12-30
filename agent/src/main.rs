use anyhow::{Context, Result, bail};
use chrono::{DateTime, Local};
use clap::{Parser, Subcommand};
use fernback_agent::app::{self, App, BackupKind, DEFAULT_EXCLUDES, Profile, snapshot_path};
use fernback_agent::catalog::Entry;
use fernback_agent::engine::{Engine, Kind, Password, Restic};
use fernback_agent::plan::is_excluded;
use fernback_agent::service::{self, Conditions, Phase, Service, Status};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

/// Prototype command line for Fernback. Don't use it as your only backup.
#[derive(Parser)]
#[command(version)]
struct Cli {
    /// Where Fernback keeps its settings and timeline
    #[arg(long, env = "FERNBACK_HOME", global = true)]
    home: Option<PathBuf>,
    /// The restic program to use
    #[arg(long, env = "FERNBACK_RESTIC", global = true)]
    restic: Option<PathBuf>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Set up a new backup. Set FERNBACK_PASSWORD or use --password-file
    Init {
        /// Folder to store the backup in
        #[arg(long)]
        repo: PathBuf,
        #[arg(long)]
        password_file: Option<PathBuf>,
        /// Folders to back up
        #[arg(required = true)]
        sources: Vec<PathBuf>,
    },
    /// Back up what changed, or everything once a day
    Backup {
        /// Scan every file, even if the system reports no changes
        #[arg(long)]
        full: bool,
    },
    /// List backups
    Snapshots,
    /// Show a folder as it was
    Ls {
        path: PathBuf,
        /// Snapshot to look in (default: latest)
        #[arg(long)]
        snapshot: Option<String>,
    },
    /// Show every version of a file
    History { path: PathBuf },
    /// Find files by name, including deleted ones
    Search {
        text: String,
        #[arg(long, default_value_t = 50)]
        limit: usize,
    },
    /// Restore a file or folder. Never overwrites anything
    Restore {
        path: PathBuf,
        /// Folder to restore into
        #[arg(long)]
        to: PathBuf,
        #[arg(long)]
        snapshot: Option<String>,
    },
    /// Test-restore random files and compare them with the originals
    Prove {
        #[arg(long, default_value_t = 50)]
        count: usize,
    },
    /// Recreate the timeline from the backup
    Rebuild,
    /// Delete old backups: keeps all from two days, one a day for 30 days, then one a week
    Cleanup {
        /// Only show what would be deleted
        #[arg(long)]
        dry_run: bool,
    },
    /// Show how the background agent is doing
    Status,
    /// Back up every hour in the background
    Agent {
        #[command(subcommand)]
        action: AgentAction,
    },
}

#[derive(Subcommand)]
enum AgentAction {
    /// Run here, until stopped
    Run,
    /// Start now and at every login (Mac only)
    Install,
    /// Stop, and don't start at login
    Uninstall,
}

fn default_home() -> Result<PathBuf> {
    let var = |name| std::env::var_os(name).map(PathBuf::from);
    if cfg!(target_os = "macos") {
        var("HOME").map(|h| h.join("Library/Application Support/Fernback"))
    } else if cfg!(windows) {
        var("LOCALAPPDATA").map(|h| h.join("Fernback"))
    } else {
        var("XDG_STATE_HOME").or_else(|| var("HOME").map(|h| h.join(".local/state"))).map(|h| h.join("fernback"))
    }
    .context("could not find your home folder; use --home")
}

fn restic(cli_path: Option<&Path>, home: &Path, profile: &Profile) -> Result<Restic> {
    let password = match (std::env::var("FERNBACK_PASSWORD"), &profile.password_file) {
        (Ok(value), _) if !value.is_empty() => Password::Value(value),
        (_, Some(file)) => Password::File(file.clone()),
        _ => bail!("set FERNBACK_PASSWORD, or run init with --password-file"),
    };
    Ok(Restic {
        binary: cli_path.unwrap_or(Path::new("restic")).to_owned(),
        repo: profile.repo.clone(),
        cache: home.join("cache"),
        password,
    })
}

fn date(ns: i64) -> String {
    DateTime::from_timestamp_nanos(ns).with_timezone(&Local).format("%Y-%m-%d %H:%M:%S").to_string()
}

fn short(id: &str) -> &str {
    id.get(..8).unwrap_or(id)
}

fn describe(entry: &Entry) -> String {
    let size = match entry.kind {
        Kind::File => format!("{} B", entry.size),
        Kind::Dir => "folder".into(),
        Kind::Symlink => "link".into(),
        Kind::Other => "other".into(),
    };
    format!("{}  {:>14}  modified {}", short(&entry.source), size, date(entry.mtime_ns))
}

/// Accepts relative paths, and paths that no longer exist.
fn lookup(path: &Path) -> Result<String> {
    let path = std::path::absolute(path)?;
    // Resolve links in the part that still exists, as init did for the sources.
    let real =
        path.ancestors().find_map(|a| Some((a.parent()?.canonicalize().ok()?, path.strip_prefix(a.parent()?).ok()?)));
    snapshot_path(&real.map(|(parent, rest)| parent.join(rest)).unwrap_or(path.clone()))
}

fn now() -> Result<u64> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH).context("this computer's clock is wrong")?.as_secs())
}

fn run_agent(home: &Path, restic_path: Option<&Path>) -> Result<ExitCode> {
    // Settings are read again for each job, so changes need no restart.
    let open = || {
        let profile = app::load_profile(home)?;
        App::open(restic(restic_path, home, &profile)?, profile, home)
    };
    let mut agent = Service::new(home, open)?;
    loop {
        let before = agent.status().error.clone();
        let connected = service::is_connected(&app::load_profile(home)?.repo);
        agent.step(Conditions { now: now()?, connected, power: service::power })?;
        if let Some(error) = agent.status().error.as_ref().filter(|e| before.as_ref() != Some(e)) {
            eprintln!("{}  {error}", Local::now().format("%Y-%m-%d %H:%M:%S"));
        }
        std::thread::sleep(service::TICK);
    }
}

#[cfg(target_os = "macos")]
fn set_up_agent(action: &AgentAction, home: &Path, restic_path: Option<&Path>, profile: &Profile) -> Result<ExitCode> {
    use fernback_agent::launchd;
    if matches!(action, AgentAction::Uninstall) {
        launchd::uninstall()?;
        println!("The background agent is stopped. Your backups are untouched.");
        return Ok(ExitCode::SUCCESS);
    }
    if profile.password_file.is_none() {
        bail!("the background agent needs a password file. Run init with --password-file");
    }
    // The agent doesn't get this terminal's PATH, so find restic now.
    let restic = match restic_path {
        Some(path) => path.canonicalize().with_context(|| format!("can't find {}", path.display()))?,
        None => std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
            .map(|dir| dir.join("restic"))
            .find(|path| path.is_file())
            .context("can't find restic. Use --restic")?,
    };
    let exe = std::env::current_exe()?;
    let text = |path: &Path| path.to_str().map(str::to_owned).context("path is not valid Unicode");
    let (exe, home_text, restic) = (text(&exe)?, text(home)?, text(&restic)?);
    let program = [exe.as_str(), "--home", &home_text, "--restic", &restic, "agent", "run"];
    let file = launchd::install(&program, &home.join("agent.log"))?;
    println!("Backing up every hour from now on. Installed {}", file.display());
    Ok(ExitCode::SUCCESS)
}

#[cfg(not(target_os = "macos"))]
fn set_up_agent(_: &AgentAction, _: &Path, _: Option<&Path>, _: &Profile) -> Result<ExitCode> {
    bail!("this works only on Mac so far. Use `fernback agent run`")
}

fn describe_phase(status: &Status) -> &'static str {
    match status.phase {
        Phase::Idle => "waiting for the next backup",
        Phase::BackingUp => "backing up",
        Phase::Proving => "testing a restore",
        Phase::CleaningUp => "deleting old backups",
        Phase::WaitingForDrive => "waiting for the backup drive",
        Phase::WaitingForPower => "waiting for more battery",
        Phase::WaitingToRetry => "waiting to try again",
    }
}

/// Fails if something needs attention, so scripts can check it.
fn show_status(home: &Path) -> Result<ExitCode> {
    let status = service::load_status(home);
    let when = |secs: Option<u64>| secs.map_or("never".into(), |s| date(s as i64 * 1_000_000_000));
    let is_running = service::is_running(home);
    println!("Agent:        {}", if is_running { describe_phase(&status) } else { "not running" });
    println!("Last backup:  {}", when(status.last_backup));
    println!("Last test:    {} ({} files)", when(status.last_proof), status.proven_files);
    println!("Last cleanup: {}", when(status.last_cleanup));
    if let Some(error) = &status.error {
        println!("Last error:   {error}");
    }
    status.warnings.iter().for_each(|w| println!("Warning: {w}"));
    let problems = service::problems(&status, now()?);
    problems.iter().for_each(|p| println!("PROBLEM: {p}"));
    status.unreadable.iter().for_each(|f| println!("  {f}"));
    status.proof_failures.iter().for_each(|f| println!("  {}: {}", f.path, f.error));
    Ok(if is_running && problems.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE })
}

fn run() -> Result<ExitCode> {
    let cli = Cli::parse();
    let home = cli.home.map_or_else(default_home, Ok)?;
    if let Command::Init { repo, password_file, sources } = cli.command {
        std::fs::create_dir_all(&home)?;
        let home = home.canonicalize()?;
        if home.join("profile.json").exists() {
            bail!("a backup is already set up in {}", home.display());
        }
        let sources = sources
            .iter()
            .map(|s| s.canonicalize().with_context(|| format!("can't find {}", s.display())))
            .collect::<Result<Vec<_>>>()?;
        std::fs::create_dir_all(&repo)?;
        let repo = repo.canonicalize()?;
        if let Some(source) = sources.iter().find(|s| s.starts_with(&repo)) {
            bail!("{} is inside the backup folder", source.display());
        }
        let excludes: Vec<_> = DEFAULT_EXCLUDES.iter().map(|s| s.to_string()).collect();
        if let Some(source) = sources.iter().find(|s| is_excluded(s, &excludes)) {
            bail!("{} is inside a folder that Fernback skips", source.display());
        }
        let password_file =
            password_file.map(|p| p.canonicalize()).transpose().context("can't read the password file")?;
        let profile = Profile { repo, sources, excludes, password_file };
        restic(cli.restic.as_deref(), &home, &profile)?.init()?;
        app::save_profile(&home, &profile)?;
        println!("Ready. Skipping: {}", DEFAULT_EXCLUDES.join(", "));
        println!("Keep your password safe. Without it, nobody can open this backup.");
        return Ok(ExitCode::SUCCESS);
    }

    let profile = app::load_profile(&home)?;
    let home = home.canonicalize()?;
    match &cli.command {
        Command::Status => return show_status(&home),
        Command::Agent { action: AgentAction::Run } => return run_agent(&home, cli.restic.as_deref()),
        Command::Agent { action } => return set_up_agent(action, &home, cli.restic.as_deref(), &profile),
        _ => {}
    }
    let mut app = App::open(restic(cli.restic.as_deref(), &home, &profile)?, profile, &home)?;
    match cli.command {
        Command::Init { .. } | Command::Status | Command::Agent { .. } => unreachable!("handled above"),
        Command::Backup { full } => {
            let report = app.backup(full)?;
            app.take_warnings().iter().for_each(|w| eprintln!("Warning: {w}"));
            let id = short(report.snapshot_id.as_deref().unwrap_or_default());
            match report.kind {
                BackupKind::Nothing => println!("Nothing has changed since the last backup."),
                BackupKind::Changes => {
                    println!(
                        "Backed up {} changed files, {} new bytes. Snapshot {id}",
                        report.files, report.bytes_added
                    )
                }
                BackupKind::Full => {
                    println!("Backed up all {} files, {} new bytes. Snapshot {id}", report.files, report.bytes_added)
                }
            }
            if !report.unreadable.is_empty() {
                eprintln!("Some files are NOT backed up:");
                report.unreadable.iter().for_each(|e| eprintln!("  {e}"));
                return Ok(ExitCode::from(3));
            }
        }
        Command::Snapshots => {
            for s in app.catalog().snapshots()? {
                println!("{}  {}", short(&s.id), date(s.time_ns));
            }
        }
        Command::Ls { path, snapshot } => {
            for e in app.catalog().children(&lookup(&path)?, snapshot.as_deref())? {
                println!("{}  {}", describe(&e), e.name);
            }
        }
        Command::History { path } => {
            let versions = app.catalog().history(&lookup(&path)?)?;
            if versions.is_empty() {
                bail!("{} has never been backed up", path.display());
            }
            for e in versions {
                let state = if e.current { "current" } else { "older" };
                println!("{}  backed up {} to {}  {state}", describe(&e), date(e.first.time_ns), date(e.last.time_ns));
            }
        }
        Command::Search { text, limit } => {
            for e in app.catalog().search(&text, limit)? {
                println!("{}  {}{}", describe(&e), e.path, if e.current { "" } else { "  (deleted)" });
            }
        }
        Command::Restore { path, to, snapshot } => {
            println!("Restored to {}", app.restore(&lookup(&path)?, snapshot.as_deref(), &to)?.display());
        }
        Command::Prove { count } => {
            let proof = app.prove(count, &[])?;
            println!("{} restored and identical, {} restored but changed on disk since", proof.matched, proof.restored);
            if !proof.failed.is_empty() {
                eprintln!("{} FAILED:", proof.failed.len());
                proof.failed.iter().for_each(|f| eprintln!("  {}: {}", f.path, f.error));
                return Ok(ExitCode::FAILURE);
            }
            if proof.matched + proof.restored == 0 {
                bail!("there were no files to test");
            }
        }
        Command::Rebuild => {
            app.rebuild()?;
            app.take_warnings().iter().for_each(|w| eprintln!("Warning: {w}"));
            println!("Timeline rebuilt from {} snapshots.", app.catalog().snapshots()?.len());
        }
        Command::Cleanup { dry_run } => {
            let known = app.catalog().snapshots()?;
            let removal = app.cleanup(dry_run)?;
            let gone: Vec<_> = removal.partial.iter().chain(&removal.full).collect();
            for s in known.iter().filter(|s| gone.contains(&&s.id)) {
                println!("{}  {}", short(&s.id), date(s.time_ns));
            }
            if dry_run {
                println!("Would delete {} of these backups.", gone.len());
            } else {
                app.free_space()?;
                println!("Deleted {} old backups.", gone.len());
            }
            app.take_warnings().iter().for_each(|w| eprintln!("Warning: {w}"));
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn main() -> ExitCode {
    run().unwrap_or_else(|error| {
        eprintln!("Error: {error:#}");
        ExitCode::FAILURE
    })
}
