//! Finding an agent's command, and asking it a short question (its version, its help, whether it
//! is signed in).

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// How long a short question may take. An agent's command answers its version in well under a
/// second; asking whether it is signed in may wait on the network.
pub const SHORT: Duration = Duration::from_secs(20);

/// The most of a short answer the studio reads.
const ANSWER_LIMIT: u64 = 1024 * 1024;

/// The command `name` on this machine: on the `PATH`, then in `places`, the folders its maker's
/// installers use. A desktop app does not get the `PATH` of a terminal on every system, so the
/// second list matters.
pub fn locate(name: &str, places: &[PathBuf]) -> Option<PathBuf> {
    let names: Vec<String> = if cfg!(windows) {
        vec![format!("{name}.exe"), format!("{name}.cmd"), name.to_owned()]
    } else {
        vec![name.to_owned()]
    };
    let on_path: Vec<PathBuf> =
        std::env::var_os("PATH").map(|path| std::env::split_paths(&path).collect()).unwrap_or_default();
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

/// The environment an agent is started with: the studio's own, without the variable that tells
/// a program it runs inside a Claude Code session (the agent's maker removes it the same way), so
/// a studio started from such a session can still start its agent.
pub fn prepare(command: &mut Command) {
    command.env_remove("CLAUDECODE");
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
    let read = |pipe: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut text = Vec::new();
            if let Some(pipe) = pipe {
                let _ = pipe.take(ANSWER_LIMIT).read_to_end(&mut text);
            }
            String::from_utf8_lossy(&text).into_owned()
        })
    };
    let stdout = read(child.stdout.take().map(|pipe| Box::new(pipe) as Box<dyn Read + Send>));
    let stderr = read(child.stderr.take().map(|pipe| Box::new(pipe) as Box<dyn Read + Send>));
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
    Ok(Output {
        code: status.code(),
        stdout: stdout.join().unwrap_or_default(),
        stderr: stderr.join().unwrap_or_default(),
    })
}

/// The first line of what a program printed, for a message: at most 120 characters.
pub fn first_line(text: &str) -> String {
    let line = text.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or("");
    crate::clip(line, 120)
}
