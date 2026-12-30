//! Starts the agent at login, using macOS's own launch system.

use anyhow::{Context, Result, bail};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const LABEL: &str = "io.github.zacharyk812.fernback";

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn plist(program: &[&str], log: &str) -> String {
    let arguments: String = program.iter().map(|a| format!("    <string>{}</string>\n", escape(a))).collect();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>{}</string>
  <key>ProgramArguments</key>
  <array>
{arguments}  </array>
  <key>RunAtLoad</key><true/>
  <key>KeepAlive</key><true/>
  <key>ThrottleInterval</key><integer>60</integer>
  <key>ProcessType</key><string>Background</string>
  <key>LowPriorityIO</key><true/>
  <key>StandardErrorPath</key><string>{}</string>
</dict>
</plist>
"#,
        LABEL,
        escape(log)
    )
}

fn plist_file() -> Result<PathBuf> {
    let home = std::env::var_os("HOME").context("could not find your home folder")?;
    Ok(Path::new(&home).join("Library/LaunchAgents").join(format!("{LABEL}.plist")))
}

fn launchctl(arguments: &[&str]) -> Result<()> {
    let output = Command::new("/bin/launchctl").args(arguments).output()?;
    if !output.status.success() {
        bail!("launchctl {} failed: {}", arguments[0], String::from_utf8_lossy(&output.stderr).trim());
    }
    Ok(())
}

fn domain() -> Result<String> {
    let output = Command::new("/usr/bin/id").arg("-u").output()?;
    Ok(format!("gui/{}", String::from_utf8(output.stdout)?.trim()))
}

/// Starts `program` now and at every login.
pub fn install(program: &[&str], log: &Path) -> Result<PathBuf> {
    let file = plist_file()?;
    if file.exists() {
        bail!("the agent is already installed. Uninstall it first");
    }
    fs::create_dir_all(file.parent().context("no LaunchAgents folder")?)?;
    fs::write(&file, plist(program, log.to_str().context("path is not valid Unicode")?))?;
    if let Err(error) = launchctl(&["bootstrap", &domain()?, file.to_str().context("path is not valid Unicode")?]) {
        fs::remove_file(&file)?;
        return Err(error);
    }
    Ok(file)
}

pub fn uninstall() -> Result<()> {
    let file = plist_file()?;
    if !file.exists() {
        bail!("the agent isn't installed");
    }
    // It may already be stopped, so remove the file either way.
    let stopped = launchctl(&["bootout", &format!("{}/{LABEL}", domain()?)]);
    fs::remove_file(&file)?;
    stopped
}

#[cfg(test)]
mod tests {
    #[test]
    fn makes_a_valid_file() {
        assert!(super::plist(&["/a & b/<c>"], "log").contains("<string>/a &amp; b/&lt;c&gt;</string>"));
        let file = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(&file, super::plist(&["/a & b/<c>", "agent"], "/log")).unwrap();
        let check = std::process::Command::new("/usr/bin/plutil").arg("-lint").arg(file.path()).status();
        assert!(check.unwrap().success());
    }
}
