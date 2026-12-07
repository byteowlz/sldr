//! The headless browser exports render with: which one, and running it with
//! a time limit.
//!
//! Choice, first match wins: `CHROME_BIN`, `[export] browser` in config.toml,
//! a chrome-headless-shell that Playwright installed (made for exactly this
//! and not tied to a desktop Chrome's update cycle), then desktop Chrome,
//! Chromium, Edge or Brave, then Playwright's full Chromium.
//!
//! Every run is bounded by `[export] browser_timeout_seconds` (default 120):
//! a browser that hangs is killed and the export fails with a clear message,
//! instead of blocking forever.

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};
use sldr_core::config::{Config, ExportConfig};

fn settings() -> &'static ExportConfig {
    static SETTINGS: OnceLock<ExportConfig> = OnceLock::new();
    SETTINGS.get_or_init(|| Config::load().map(|c| c.export).unwrap_or_default())
}

/// How long one browser run may take.
pub fn timeout() -> Duration {
    Duration::from_secs(settings().browser_timeout_seconds.max(1))
}

/// Find the browser to render with.
pub fn find() -> Result<PathBuf> {
    let configured = std::env::var("CHROME_BIN")
        .ok()
        .filter(|b| !b.is_empty())
        .map(|b| ("CHROME_BIN", b))
        .or_else(|| settings().browser.clone().map(|b| ("[export] browser", b)));
    if let Some((source, bin)) = configured {
        let path = PathBuf::from(shellexpand_home(&bin));
        if path.is_file() {
            return Ok(path);
        }
        if let Some(found) = which(&bin) {
            return Ok(found);
        }
        bail!("{source} is {bin:?}, which is not an executable browser");
    }
    let home = std::env::var_os("HOME").map(PathBuf::from);
    if let Some(shell) = home.as_deref().and_then(headless_shell) {
        return Ok(shell);
    }
    if let Some(desktop) = desktop_browser(home.as_deref()) {
        return Ok(desktop);
    }
    if let Some(full) = home.as_deref().and_then(tool_chromium) {
        return Ok(full);
    }
    bail!(
        "No Chrome/Chromium browser found (looked for Playwright's chrome-headless-shell, PATH, \
         /Applications, ~/Applications and tool caches). Install Chrome, Chromium, Edge or Brave \
         (or `npx playwright install chromium-headless-shell`), or set CHROME_BIN or \
         [export] browser in config.toml."
    );
}

fn shellexpand_home(s: &str) -> String {
    match (s.strip_prefix("~/"), std::env::var("HOME")) {
        (Some(rest), Ok(home)) => format!("{home}/{rest}"),
        _ => s.to_string(),
    }
}

fn which(name: &str) -> Option<PathBuf> {
    let out = Command::new("which").arg(name).output().ok()?;
    let found = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (out.status.success() && !found.is_empty()).then(|| PathBuf::from(found))
}

/// Playwright's chrome-headless-shell, newest build first.
fn headless_shell(home: &Path) -> Option<PathBuf> {
    [".cache/ms-playwright", "Library/Caches/ms-playwright"].iter().find_map(|dir| {
        newest(&home.join(dir), "chromium_headless_shell-", &[
            "chrome-headless-shell-mac-arm64/chrome-headless-shell",
            "chrome-headless-shell-mac-x64/chrome-headless-shell",
            "chrome-headless-shell-linux64/chrome-headless-shell",
            "chrome-linux/headless_shell",
        ])
    })
}

fn desktop_browser(home: Option<&Path>) -> Option<PathBuf> {
    let mut candidates: Vec<String> =
        ["chromium", "chromium-browser", "google-chrome", "google-chrome-stable"].map(String::from).to_vec();
    #[cfg(unix)]
    candidates.extend(["/usr/bin/chromium", "/usr/bin/google-chrome"].map(String::from));
    candidates.extend(
        [
            "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
            "/Applications/Chromium.app/Contents/MacOS/Chromium",
            "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
            "/Applications/Brave Browser.app/Contents/MacOS/Brave Browser",
            "/Applications/Arc.app/Contents/MacOS/Arc",
            "/Applications/Vivaldi.app/Contents/MacOS/Vivaldi",
            "microsoft-edge",
        ]
        .map(String::from),
    );
    if let Some(h) = home {
        candidates.extend(
            [
                "Google Chrome.app/Contents/MacOS/Google Chrome",
                "Chromium.app/Contents/MacOS/Chromium",
                "Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
                "Brave Browser.app/Contents/MacOS/Brave Browser",
            ]
            .map(|rel| h.join("Applications").join(rel).to_string_lossy().into_owned()),
        );
    }
    candidates.extend(["brave", "brave-browser"].map(String::from));
    candidates.iter().find_map(|c| {
        let path = PathBuf::from(c);
        if path.is_absolute() {
            path.exists().then_some(path)
        } else {
            which(c)
        }
    })
}

/// Full browsers installed by tooling (Playwright, agent-browser).
fn tool_chromium(home: &Path) -> Option<PathBuf> {
    [
        (".cache/ms-playwright", "chromium-", &["chrome-linux64/chrome", "chrome-linux/chrome"][..]),
        ("Library/Caches/ms-playwright", "chromium-", &[
            "chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing",
            "chrome-mac/Chromium.app/Contents/MacOS/Chromium",
        ][..]),
        (".agent-browser/browsers", "chrome-", &["chrome", "Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing"][..]),
    ]
    .iter()
    .find_map(|(dir, prefix, rels)| newest(&home.join(dir), prefix, rels))
}

/// `<dir>/<prefix>*/<rel>` for the highest-numbered version directory.
fn newest(dir: &Path, prefix: &str, rels: &[&str]) -> Option<PathBuf> {
    let mut versions: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(prefix)))
        .collect();
    versions.sort_by_key(|p| {
        p.file_name()
            .and_then(|n| n.to_str())
            .map(|n| n[prefix.len()..].split(['.', '-']).map(|x| x.parse::<u64>().unwrap_or(0)).collect::<Vec<_>>())
            .unwrap_or_default()
    });
    versions.iter().rev().flat_map(|v| rels.iter().map(move |r| v.join(r))).find(|p| p.is_file())
}

/// Run a browser command to completion within [`timeout`]. Standard output
/// and error are captured. A browser still running at the limit is killed
/// (with its process group on Unix, so helper processes go too) and the run
/// fails with `what` in the message.
pub fn run(cmd: Command, what: &str) -> Result<Output> {
    run_within(cmd, what, timeout())
}

pub fn run_within(mut cmd: Command, what: &str, limit: Duration) -> Result<Output> {
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    let program = cmd.get_program().to_string_lossy().into_owned();
    let mut child = cmd.spawn().with_context(|| format!("could not start the browser {program} ({what})"))?;
    // Drain both pipes on their own threads so a chatty browser cannot block.
    let drain = |pipe: Option<Box<dyn std::io::Read + Send>>| {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            if let Some(mut p) = pipe {
                let _ = p.read_to_end(&mut buf);
            }
            buf
        })
    };
    let out = drain(child.stdout.take().map(|p| Box::new(p) as Box<dyn std::io::Read + Send>));
    let err = drain(child.stderr.take().map(|p| Box::new(p) as Box<dyn std::io::Read + Send>));
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if started.elapsed() >= limit {
            kill_tree(&mut child);
            bail!(
                "the browser did not finish {what} within {} s and was stopped ({program}). \
                 Try another browser (CHROME_BIN or [export] browser in config.toml; \
                 Playwright's chrome-headless-shell is the most reliable), or raise \
                 [export] browser_timeout_seconds.",
                limit.as_secs()
            );
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    Ok(Output { status, stdout: out.join().unwrap_or_default(), stderr: err.join().unwrap_or_default() })
}

fn kill_tree(child: &mut std::process::Child) {
    #[cfg(unix)]
    if let Ok(pid) = i32::try_from(child.id()) {
        // The group leader is the browser; its helpers share the group.
        let _ = Command::new("kill").args(["-KILL", &format!("-{pid}")]).status();
    }
    let _ = child.kill();
    let _ = child.wait();
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::ensure;

    #[test]
    #[cfg(unix)]
    fn a_hanging_browser_is_killed_at_the_limit() -> Result<()> {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir()?;
        let pids = dir.path().join("pids");
        let fake = dir.path().join("hanging-browser");
        // Like a stuck Chrome: a parent that never exits and a helper child.
        std::fs::write(
            &fake,
            format!("#!/bin/sh\nsleep 300 &\necho $$ $! > '{}'\necho printing\nwait\n", pids.display()),
        )?;
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755))?;

        let started = Instant::now();
        let err = match run_within(Command::new(&fake), "printing the PDF", Duration::from_millis(600)) {
            Ok(_) => bail!("a hanging browser must not succeed"),
            Err(e) => e.to_string(),
        };
        ensure!(started.elapsed() < Duration::from_secs(10), "returned after {:?}", started.elapsed());
        ensure!(err.contains("did not finish printing the PDF within"), "{err}");
        let alive = |pid: &str| Command::new("kill").args(["-0", pid]).status().is_ok_and(|s| s.success());
        std::thread::sleep(Duration::from_millis(200));
        for pid in std::fs::read_to_string(&pids)?.split_whitespace() {
            ensure!(!alive(pid), "process {pid} still runs after the timeout");
        }
        Ok(())
    }

    #[test]
    #[cfg(unix)]
    fn a_finishing_browser_returns_its_output() -> Result<()> {
        let mut cmd = Command::new("sh");
        cmd.args(["-c", "echo out; echo err >&2; exit 3"]);
        let out = run_within(cmd, "a test", Duration::from_secs(10))?;
        ensure!(out.status.code() == Some(3));
        ensure!(out.stdout == b"out\n" && out.stderr == b"err\n");
        Ok(())
    }

    #[test]
    fn headless_shell_is_found_newest_first() -> Result<()> {
        let home = tempfile::tempdir()?;
        for v in ["1208", "1255", "999"] {
            let bin = home
                .path()
                .join(format!("Library/Caches/ms-playwright/chromium_headless_shell-{v}/chrome-headless-shell-mac-arm64"));
            std::fs::create_dir_all(&bin)?;
            std::fs::write(bin.join("chrome-headless-shell"), "")?;
        }
        let found = headless_shell(home.path()).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        ensure!(found.contains("chromium_headless_shell-1255/"), "{found}");
        Ok(())
    }
}
