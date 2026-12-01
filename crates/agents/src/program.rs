//! Finding an agent's command, and asking it a short question (its version, its help, whether it
//! is signed in).

use std::ffi::OsString;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, RwLock, mpsc};
use std::time::{Duration, Instant};

/// How long a short question may take. An agent's command answers its version in well under a
/// second; asking whether it is signed in may wait on the network.
pub const SHORT: Duration = Duration::from_secs(20);

/// The most of a short answer the studio keeps.
const ANSWER_LIMIT: usize = 1024 * 1024;

/// How long a pipe of a program that has exited may stay quiet before what it gave is taken as all
/// of it. Everything a program wrote is in its pipes when it exits; the end of a pipe can be far
/// off, because another program may hold its write end (see `ask`). The boundary waits the same.
pub const QUIET: Duration = Duration::from_millis(250);

/// The person's `PATH`, as their login shell gives it, once the studio has asked it (see
/// `studio_core::login_path`). An app opened from the Finder, the Dock or a desktop launcher gets the
/// system's short `PATH`, not the terminal's: agents are looked for on this one, and started with it.
static SEARCH_PATH: RwLock<Option<OsString>> = RwLock::new(None);

/// Give the person's `PATH`; `None` goes back to the studio's own.
pub fn set_search_path(path: Option<OsString>) {
    if let Ok(mut held) = SEARCH_PATH.write() {
        *held = path;
    }
}

/// The `PATH` agents are looked for on and started with: the person's, once known, else the studio's.
pub fn search_path() -> Option<OsString> {
    SEARCH_PATH.read().ok().and_then(|held| held.clone()).or_else(|| std::env::var_os("PATH"))
}

/// The command `name` on this machine: on the person's `PATH`, then in `places`, the folders its
/// maker's installers use.
pub fn locate(name: &str, places: &[PathBuf]) -> Option<PathBuf> {
    let names: Vec<String> = if cfg!(windows) {
        vec![format!("{name}.exe"), format!("{name}.cmd"), name.to_owned()]
    } else {
        vec![name.to_owned()]
    };
    let on_path: Vec<PathBuf> =
        search_path().map(|path| std::env::split_paths(&path).collect()).unwrap_or_default();
    on_path
        .iter()
        .chain(places)
        .flat_map(|folder| names.iter().map(move |name| folder.join(name)))
        .find(|candidate| candidate.is_file())
}

/// The person's home folder, for the places installers use.
pub fn home() -> Option<PathBuf> {
    let variable = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    std::env::var_os(variable).filter(|home| !home.is_empty()).map(PathBuf::from)
}

/// What a short question was answered with.
#[derive(Debug)]
pub struct Output {
    /// The exit code. `None` when the program was ended by a signal.
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

/// The environment an agent is started with: the studio's own, with the person's `PATH` once known
/// (`set_search_path`), and without the variable that tells a program it runs inside a Claude Code
/// session (the agent's maker removes it the same way), so a studio started from such a session can
/// still start its agent.
pub fn prepare(command: &mut Command) {
    command.env_remove("CLAUDECODE");
    // Only `PATH` of the person's shell, never the rest of its environment.
    if let Some(path) = search_path() {
        command.env("PATH", path);
    }
}

/// Run `program args` and wait for its answer, at most `timeout`. It runs in the system's
/// temporary folder, so it is handed nothing of any project.
pub fn ask(program: &Path, args: &[&str], timeout: Duration) -> Result<Output, String> {
    let mut command = Command::new(program);
    command
        .args(args)
        .current_dir(std::env::temp_dir())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    prepare(&mut command);
    let mut child = command.spawn().map_err(|error| format!("it could not be started: {error}"))?;
    let stdout = Drain::start(child.stdout.take());
    let stderr = Drain::start(child.stderr.take());
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() < timeout => std::thread::sleep(Duration::from_millis(5)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("it did not answer within {} seconds", timeout.as_secs()));
            }
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("it could not be waited for: {error}"));
            }
        }
    };
    // The program's exit ends the question, not the end of its pipes. On macOS a pipe is made before
    // it is marked close-on-exec, so a program started at that moment by another thread (the live
    // view's game, an agent) can inherit this one's output and hold it open after this program has
    // exited; so can a program this one left running. Its output is taken once it is quiet.
    let deadline = Instant::now() + QUIET * 4;
    Ok(Output { code: status.code(), stdout: stdout.finish(deadline), stderr: stderr.finish(deadline) })
}

/// A pipe read on a thread of its own, into a buffer that can be taken before the pipe ends.
struct Drain {
    bytes: Arc<Mutex<Vec<u8>>>,
    /// Hears once, when the pipe has ended or failed.
    ended: mpsc::Receiver<()>,
    done: bool,
}

impl Drain {
    fn start(pipe: Option<impl Read + Send + 'static>) -> Drain {
        let bytes = Arc::new(Mutex::new(Vec::new()));
        let (send, ended) = mpsc::channel();
        match pipe {
            Some(mut pipe) => {
                let into = bytes.clone();
                std::thread::spawn(move || {
                    let mut chunk = [0u8; 16 * 1024];
                    // Read to the end, keeping at most the limit, so the program never waits on a full pipe.
                    while let Ok(read @ 1..) = pipe.read(&mut chunk) {
                        if let Ok(mut bytes) = into.lock() {
                            let room = ANSWER_LIMIT.saturating_sub(bytes.len());
                            bytes.extend_from_slice(&chunk[..read.min(room)]);
                        }
                    }
                    let _ = send.send(());
                });
            }
            None => {
                let _ = send.send(());
            }
        }
        Drain { bytes, ended, done: false }
    }

    fn wait_end(&mut self, wait: Duration) -> bool {
        if !self.done {
            self.done = !matches!(self.ended.recv_timeout(wait), Err(mpsc::RecvTimeoutError::Timeout));
        }
        self.done
    }

    fn length(&self) -> usize {
        self.bytes.lock().map(|bytes| bytes.len()).unwrap_or(0)
    }

    /// What the pipe gave, once its program has exited: all of it when the pipe ends, or what it gave
    /// before it went quiet for `QUIET`, at most until `deadline`. A reader left on a pipe another
    /// program holds ends when that program closes it.
    fn finish(mut self, deadline: Instant) -> String {
        let mut seen = self.length();
        while !self.wait_end(QUIET.min(deadline.saturating_duration_since(Instant::now()))) {
            let now = self.length();
            if now == seen || Instant::now() >= deadline {
                break;
            }
            seen = now;
        }
        let bytes = self.bytes.lock().map(|mut bytes| std::mem::take(&mut *bytes)).unwrap_or_default();
        String::from_utf8_lossy(&bytes).into_owned()
    }
}

/// The first line of what a program printed, for a message: at most 120 characters.
pub fn first_line(text: &str) -> String {
    let line = text.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or("");
    crate::clip(line, 120)
}
