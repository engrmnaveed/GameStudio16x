//! The person's `PATH`, as their login shell gives it.
//!
//! An app opened from the Finder, the Dock or a `.dmg` on macOS, or from a desktop launcher on Linux,
//! gets the system's short `PATH` (`/usr/bin:/bin:/usr/sbin:/sbin`), not the one the person's terminal
//! has. An agent installed through npm, Homebrew or a version manager is then not found, or found and
//! unable to start (`#!/usr/bin/env node`), and the engine is not found on `PATH`.
//!
//! So, once at start, the studio asks the person's login shell for its `PATH`, in the background, with
//! a time limit and marked output (a shell's own greeting is never taken for it). If the shell does
//! not answer, the folders the installers use are added to the studio's own `PATH` instead. Only
//! `PATH` is taken, never the rest of the shell's environment. The agents are looked for on it and
//! started with it, and a way to build looks for its engine on it (`path`).
//!
//! On Windows an app gets the person's `PATH`, and nothing is asked.

use std::ffi::{OsStr, OsString};
use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// How long the login shell may take to answer. A shell with a heavy setup answers in about a second.
pub const LIMIT: Duration = Duration::from_secs(5);

/// The marks around the `PATH` in what the shell prints.
const BEGIN: &str = "__GS16X_PATH_BEGIN__";
const END: &str = "__GS16X_PATH_END__";

/// Where the `PATH` came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// The person's login shell answered.
    Shell,
    /// The shell did not answer, for this reason; the installers' folders were added to the studio's own.
    Fallback(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoginPath {
    pub path: OsString,
    pub source: Source,
}

enum State {
    NotStarted,
    Asking,
    Known(LoginPath),
}

static STATE: Mutex<State> = Mutex::new(State::NotStarted);
static KNOWN: Condvar = Condvar::new();

fn lock() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Ask once, in the background, and give the answer to the agents when it comes. Starting again does
/// nothing. On Windows nothing is asked.
pub fn start() {
    if cfg!(windows) {
        return;
    }
    {
        let mut state = lock();
        if !matches!(*state, State::NotStarted) {
            return;
        }
        *state = State::Asking;
    }
    std::thread::spawn(|| {
        let found = find();
        agents::set_search_path(Some(found.path.clone()));
        *lock() = State::Known(found);
        KNOWN.notify_all();
    });
}

/// The person's `PATH`, once known: waits for the shell's answer (at most a little over `LIMIT`).
/// `None` when nothing was asked (the tests, Windows): the studio's own `PATH` stands.
pub fn wait() -> Option<LoginPath> {
    let mut state = lock();
    let deadline = Instant::now() + LIMIT + Duration::from_secs(1);
    loop {
        match &*state {
            State::NotStarted => return None,
            State::Known(found) => return Some(found.clone()),
            State::Asking => {
                let left = deadline.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    return None;
                }
                state = KNOWN.wait_timeout(state, left).unwrap_or_else(|poisoned| poisoned.into_inner()).0;
            }
        }
    }
}

/// The `PATH` to look for programs on: the person's once known, else the studio's own.
pub fn path() -> Option<OsString> {
    wait().map(|found| found.path).or_else(|| std::env::var_os("PATH"))
}

/// Ask the login shell; if it does not answer, the studio's own `PATH` with the installers' folders.
pub fn find() -> LoginPath {
    match ask_shell(&shell(), LIMIT) {
        Ok(path) => LoginPath { path, source: Source::Shell },
        Err(why) => {
            LoginPath { path: with_installers(std::env::var_os("PATH")), source: Source::Fallback(why) }
        }
    }
}

/// The person's login shell: `SHELL`, else the system's usual one.
pub fn shell() -> PathBuf {
    std::env::var_os("SHELL")
        .filter(|shell| !shell.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(if cfg!(target_os = "macos") { "/bin/zsh" } else { "/bin/sh" }))
}

/// Ask `shell`, started as a login and interactive shell as a terminal starts it, for its `PATH`,
/// between marks, within `limit`. Its input is closed and its errors are not read.
pub fn ask_shell(shell: &std::path::Path, limit: Duration) -> Result<OsString, String> {
    ask_shell_in(shell, limit, None)
}

/// The same, with only `environment` given to the shell when it is given (as an app opened from the
/// Finder has it). A login shell's `PATH` is built on the one it is given, so this is how a run checks
/// what the app was told.
pub fn ask_shell_in(
    shell: &std::path::Path,
    limit: Duration,
    environment: Option<&[(String, OsString)]>,
) -> Result<OsString, String> {
    let fish = shell.file_name().is_some_and(|name| name == OsStr::new("fish"));
    let script = if fish {
        format!("printf '%s%s%s' {BEGIN} (string join : $PATH) {END}")
    } else {
        format!("printf '%s%s%s' {BEGIN} \"$PATH\" {END}")
    };
    let mut command = Command::new(shell);
    if let Some(environment) = environment {
        command.env_clear().envs(environment.iter().map(|(name, value)| (name, value)));
    }
    let mut child = command
        .args(["-l", "-i", "-c", &script])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("the login shell {} could not be started: {error}", shell.display()))?;
    // Read on a thread of its own: the shell may leave a program holding its output.
    let heard = Arc::new(Mutex::new(Vec::new()));
    if let Some(mut out) = child.stdout.take() {
        let into = heard.clone();
        std::thread::spawn(move || {
            let mut chunk = [0u8; 4096];
            while let Ok(read @ 1..) = out.read(&mut chunk) {
                if let Ok(mut heard) = into.lock() {
                    heard.extend_from_slice(&chunk[..read]);
                }
            }
        });
    }
    let started = Instant::now();
    let answer = loop {
        let text = heard.lock().map(|heard| String::from_utf8_lossy(&heard).into_owned()).unwrap_or_default();
        if let Some(path) = between(&text) {
            break Ok(path);
        }
        let exited = matches!(child.try_wait(), Ok(Some(_)));
        if exited && started.elapsed() > Duration::from_millis(300) {
            break Err("the login shell ended without saying its PATH".to_string());
        }
        if started.elapsed() > limit {
            break Err(format!("the login shell did not say its PATH within {} s", limit.as_secs()));
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    let _ = child.kill();
    let _ = child.wait();
    answer
}

/// The `PATH` between the marks, if the shell printed both and something that looks like a `PATH`.
fn between(text: &str) -> Option<OsString> {
    let start = text.find(BEGIN)? + BEGIN.len();
    let end = start + text[start..].find(END)?;
    let path = text[start..end].trim();
    (path.contains('/') && !path.contains('\n')).then(|| OsString::from(path))
}

/// The studio's own `PATH` with the folders the installers use, those that exist, after it.
pub fn with_installers(own: Option<OsString>) -> OsString {
    let mut folders: Vec<PathBuf> =
        own.as_deref().map(|own| std::env::split_paths(own).collect()).unwrap_or_default();
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let mut more = vec![PathBuf::from("/opt/homebrew/bin"), PathBuf::from("/usr/local/bin")];
    if let Some(home) = &home {
        for place in
            [".local/bin", ".cargo/bin", ".npm-global/bin", ".volta/bin", ".bun/bin", ".claude/local"]
        {
            more.push(home.join(place));
        }
    }
    for folder in more {
        if folder.is_dir() && !folders.contains(&folder) {
            folders.push(folder);
        }
    }
    std::env::join_paths(folders).unwrap_or_default()
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    /// A shell of the test's own, that prints `body` around what it was asked.
    fn fake_shell(body: &str) -> (tempfile::TempDir, PathBuf) {
        let folder = tempfile::tempdir().unwrap();
        let shell = folder.path().join("sh");
        std::fs::write(&shell, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&shell, std::fs::Permissions::from_mode(0o755)).unwrap();
        (folder, shell)
    }

    #[test]
    fn the_path_is_read_between_its_marks_whatever_the_shell_says_around_it() {
        let (_folder, shell) = fake_shell(&format!(
            "echo 'Welcome! Last login yesterday.'\nprintf '%s%s%s' {BEGIN} /opt/tools/bin:/usr/bin:/bin {END}\necho 'bye'"
        ));
        assert_eq!(ask_shell(&shell, LIMIT), Ok(OsString::from("/opt/tools/bin:/usr/bin:/bin")));
    }

    #[test]
    fn a_real_login_shell_gives_a_path() {
        let path = ask_shell(std::path::Path::new("/bin/sh"), LIMIT).unwrap();
        assert!(path.to_string_lossy().contains("/bin"), "{path:?}");
    }

    #[test]
    fn a_shell_that_says_nothing_or_hangs_is_given_up_on() {
        let (_quiet, quiet) = fake_shell("echo 'no path here'");
        assert!(ask_shell(&quiet, LIMIT).unwrap_err().contains("ended without"));
        let (_slow, slow) = fake_shell("sleep 30");
        let asked = Instant::now();
        assert!(ask_shell(&slow, Duration::from_millis(400)).unwrap_err().contains("within"));
        assert!(asked.elapsed() < Duration::from_secs(3));
        let missing = ask_shell(std::path::Path::new("/no/such/shell"), LIMIT).unwrap_err();
        assert!(missing.contains("could not be started"), "{missing}");
    }

    #[test]
    fn the_fallback_keeps_the_studios_path_first() {
        let path = with_installers(Some(OsString::from("/usr/bin:/bin")));
        let folders: Vec<PathBuf> = std::env::split_paths(&path).collect();
        assert_eq!(&folders[..2], &[PathBuf::from("/usr/bin"), PathBuf::from("/bin")]);
    }

    #[test]
    fn nothing_asked_means_the_studios_own_path() {
        // The tests never call `start`.
        assert_eq!(wait(), None);
        assert_eq!(path(), std::env::var_os("PATH"));
    }
}
