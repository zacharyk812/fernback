//! Sets up a backup, and changes its settings.

use crate::app::{DEFAULT_EXCLUDES, Profile, lock, save_profile, write_json};
use crate::engine::{Engine, Password, Restic};
use crate::plan::is_excluded;
use crate::service::is_connected;
use anyhow::{Context, Result, bail};
use std::fs;
use std::hash::{BuildHasher, Hasher, RandomState};
use std::io::Write;
use std::path::{Path, PathBuf};

pub fn is_set_up(home: &Path) -> bool {
    home.join("profile.json").exists()
}

/// The chosen folder already has a backup in it.
#[derive(Debug)]
pub struct AlreadyExists;

impl std::fmt::Display for AlreadyExists {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("there is already a backup in this folder")
    }
}

impl std::error::Error for AlreadyExists {}

/// The engine for a backup. FERNBACK_PASSWORD is used only if no password file was chosen.
pub fn engine(binary: &Path, home: &Path, profile: &Profile) -> Result<Restic> {
    let password = match (&profile.password_file, std::env::var("FERNBACK_PASSWORD")) {
        (Some(file), _) => Password::File(file.clone()),
        (None, Ok(value)) if !value.is_empty() => Password::Value(value),
        _ => bail!("set FERNBACK_PASSWORD, or run init with --password-file"),
    };
    Ok(Restic {
        binary: binary.to_owned(),
        repo: profile.repo.clone(),
        cache: home.join("cache"),
        password,
        computer: profile.computer.clone(),
        on_progress: None,
    })
}

/// `known` sources may be missing for now, such as on an unplugged drive.
fn check_sources(sources: &[PathBuf], known: &[PathBuf], repo: &Path, excludes: &[String]) -> Result<Vec<PathBuf>> {
    if sources.is_empty() {
        bail!("choose at least one folder to back up");
    }
    let mut checked = Vec::new();
    for source in sources {
        let real = match dunce::canonicalize(source) {
            Ok(real) => real,
            Err(_) if known.contains(source) => source.clone(),
            Err(error) => return Err(error).with_context(|| format!("can't find {}", source.display())),
        };
        if real.starts_with(repo) {
            bail!("{} is inside the backup folder", source.display());
        }
        if is_excluded(&real, excludes) {
            bail!("{} is inside a folder that Fernback skips", source.display());
        }
        if !checked.contains(&real) {
            checked.push(real);
        }
    }
    Ok(checked)
}

/// Held while changing the setup, so that two apps, or two clicks, can't both do it at once.
fn lock_setup(home: &Path) -> Result<fs::File> {
    lock(&home.join("setup.lock"))
}

fn check_not_set_up(home: &Path) -> Result<()> {
    if is_set_up(home) {
        bail!("a backup is already set up in {}", home.display());
    }
    Ok(())
}

/// Random, so that it's never the same as that of another computer with the same name.
fn new_computer() -> String {
    format!("fernback-{:016x}", RandomState::new().build_hasher().finish())
}

/// Creates a backup in `repo`, or with `use_existing`, carries on with the one that's there. `home` must exist.
pub fn set_up(
    binary: &Path,
    home: &Path,
    repo: &Path,
    sources: &[PathBuf],
    password_file: Option<PathBuf>,
    use_existing: bool,
) -> Result<()> {
    let _lock = lock_setup(home)?;
    check_not_set_up(home)?;
    create(binary, home, repo, sources, password_file, use_existing)
}

fn create(
    binary: &Path,
    home: &Path,
    repo: &Path,
    sources: &[PathBuf],
    password_file: Option<PathBuf>,
    use_existing: bool,
) -> Result<()> {
    let excludes: Vec<_> = DEFAULT_EXCLUDES.iter().map(|s| s.to_string()).collect();
    // Without this check, two computers could end up mixing their files in one backup.
    match (is_connected(repo), use_existing) {
        (true, false) => return Err(AlreadyExists.into()),
        (false, true) => bail!("there is no backup in {}", repo.display()),
        _ => {}
    }
    // Check the sources before creating anything.
    check_sources(sources, &[], repo, &excludes)?;
    fs::create_dir_all(repo).with_context(|| format!("can't create {}", repo.display()))?;
    let repo = dunce::canonicalize(repo)?;
    let sources = check_sources(sources, &[], &repo, &excludes)?;
    let password_file = password_file.map(dunce::canonicalize).transpose().context("can't read the password file")?;
    let profile = Profile { repo, sources, excludes, password_file, computer: new_computer() };
    let engine = engine(binary, home, &profile)?;
    if use_existing {
        // This also checks the password.
        engine.snapshots()?;
    } else {
        engine.init()?;
    }
    save_profile(home, &profile)
}

/// As `set_up`, but keeps the password in a file only the user can read.
pub fn set_up_with_password(
    binary: &Path,
    home: &Path,
    repo: &Path,
    sources: &[PathBuf],
    password: &str,
    use_existing: bool,
) -> Result<()> {
    let _lock = lock_setup(home)?;
    check_not_set_up(home)?;
    if password.is_empty() {
        bail!("choose a password");
    }
    // Restic trims password files, so these would stop the password from working outside Fernback.
    if password.trim() != password || password.contains(['\n', '\r']) {
        bail!("the password can't start or end with a space, or have line breaks");
    }
    let file = home.join("password");
    let mut private = tempfile::NamedTempFile::new_in(home)?;
    private.write_all(password.as_bytes())?;
    private.as_file().sync_all()?;
    private.persist(&file)?;
    let result = create(binary, home, repo, sources, Some(file.clone()), use_existing);
    if result.is_err() {
        fs::remove_file(&file)?;
    }
    result
}

pub fn change_settings(home: &Path, sources: &[PathBuf], excludes: Vec<String>) -> Result<()> {
    let _lock = lock_setup(home)?;
    let mut profile = crate::app::load_profile(home)?;
    let excludes: Vec<_> = excludes.iter().map(|e| e.trim().trim_matches('/').to_owned()).collect();
    if excludes.iter().any(String::is_empty) {
        bail!("a skipped name can't be empty");
    }
    // Small backups match whole names only, so a pattern would work in some backups and not in others.
    if let Some(pattern) = excludes.iter().find(|e| e.contains(['*', '?', '[', '\\'])) {
        bail!(
            "{pattern} can't be skipped, because patterns aren't supported yet. Use a whole name, such as node_modules"
        );
    }
    profile.sources = check_sources(sources, &profile.sources, &profile.repo, &excludes)?;
    profile.excludes = excludes;
    write_json(&home.join("profile.json"), &profile)
}
