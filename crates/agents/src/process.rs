//! A running agent: its process, the lines the studio writes to it and the lines it prints.
//!
//! Both agents speak newline-delimited JSON on standard input and output. This
//! module knows nothing of either stream: it starts the program, writes lines,
//! hands each printed line to the adapter on a thread of its own, keeps the last
//! lines of the agent's error output for a failure message, and makes sure the
//! process ends. Stopping closes the agent's input, waits a moment, and then
//! ends the process.

use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, mpsc};
use std::time::{Duration, Instant};

/// How long a stopped agent has to end by itself before its process is ended.
pub const GRACE: Duration = Duration::from_secs(2);

/// The longest line the studio reads from an agent: 16 MiB. A tool's whole output can be one line.
const LINE_LIMIT: usize = 16 * 1024 * 1024;

/// How many lines of the agent's error output are kept for a failure message.
const LAST_WORDS: usize = 12;

/// How often the stream looks whether the agent's process has ended, while no line arrives.
const POLL: Duration = Duration::from_millis(20);

/// One thing read from the agent's output.
#[derive(Debug)]
pub enum Line {
    Text(String),
    /// A line longer than the studio reads, of this many bytes. It was skipped.
    TooLong(usize),
    /// The agent's output ended and its process is gone.
    End {
        /// Its exit code; `None` when it was ended by a signal.
        code: Option<i32>,
        /// The studio asked it to stop.
        stopped: bool,
        /// The last lines it wrote to its error output.
        last_words: Vec<String>,
    },
}

pub struct Running {
    child: Mutex<Option<Child>>,
    exit: Mutex<Option<Option<i32>>>,
    stdin: Mutex<Option<ChildStdin>>,
    stdout: Mutex<Option<ChildStdout>>,
    last_words: Arc<Mutex<VecDeque<String>>>,
    stopping: AtomicBool,
    pid: u32,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl Running {
    /// Start `program` in `folder` with `env` added to the studio's environment.
    pub fn spawn(
        program: &Path,
        args: &[String],
        folder: &Path,
        env: &[(&str, &str)],
    ) -> std::io::Result<Arc<Running>> {
        let mut command = Command::new(program);
        command
            .args(args)
            .current_dir(folder)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        crate::program::prepare(&mut command);
        for (name, value) in env {
            command.env(name, value);
        }
        let mut child = command.spawn()?;
        let pid = child.id();
        let last_words = Arc::new(Mutex::new(VecDeque::new()));
        if let Some(stderr) = child.stderr.take() {
            let kept = last_words.clone();
            std::thread::spawn(move || {
                for line in BufReader::new(stderr).lines() {
                    let Ok(line) = line else { break };
                    let line = line.trim();
                    if line.is_empty() {
                        continue;
                    }
                    let mut kept = lock(&kept);
                    if kept.len() == LAST_WORDS {
                        kept.pop_front();
                    }
                    kept.push_back(crate::clip(line, 300));
                }
            });
        }
        Ok(Arc::new(Running {
            stdin: Mutex::new(child.stdin.take()),
            stdout: Mutex::new(child.stdout.take()),
            child: Mutex::new(Some(child)),
            exit: Mutex::new(None),
            last_words,
            stopping: AtomicBool::new(false),
            pid,
        }))
    }

    pub fn pid(&self) -> u32 {
        self.pid
    }

    /// Read the agent's output on a thread of its own and hand each line to `on_line`, then
    /// `Line::End` once, when the output has ended and the process is gone.
    pub fn read(self: &Arc<Self>, mut on_line: impl FnMut(Line) + Send + 'static) {
        let Some(stdout) = lock(&self.stdout).take() else { return };
        // The pipe, read on a thread of its own. Its end can be far off after the agent has exited:
        // on macOS a pipe is made before it is marked close-on-exec, so a program started at that
        // moment by another thread (the live view's game, another agent) can inherit it, and so can
        // a program the agent left running. That reader ends when such a program closes the pipe.
        let (send, lines) = mpsc::channel::<Line>();
        std::thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            let mut buffer = Vec::new();
            loop {
                buffer.clear();
                let line = match reader.read_until(b'\n', &mut buffer) {
                    Ok(0) | Err(_) => break,
                    Ok(_) if buffer.len() > LINE_LIMIT => Line::TooLong(buffer.len()),
                    Ok(_) => {
                        let text = String::from_utf8_lossy(&buffer);
                        let text = text.trim();
                        if text.is_empty() {
                            continue;
                        }
                        Line::Text(text.to_owned())
                    }
                };
                if send.send(line).is_err() {
                    break;
                }
            }
        });
        // The lines, handed on in order; and the agent's exit, which ends the stream once the pipe
        // has been quiet for a moment after it, whether or not the pipe has ended.
        let running = self.clone();
        std::thread::spawn(move || {
            let mut exited: Option<Instant> = None;
            let mut last = Instant::now();
            loop {
                match lines.recv_timeout(POLL) {
                    Ok(line) => {
                        last = Instant::now();
                        on_line(line);
                    }
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        if exited.is_none() && running.has_exited() {
                            exited = Some(Instant::now());
                        }
                        if exited.is_some_and(|at| at.max(last).elapsed() >= crate::program::QUIET) {
                            break;
                        }
                    }
                }
            }
            drop(lines);
            let code = running.wait_for_end(Duration::from_secs(5));
            on_line(Line::End {
                code,
                stopped: running.stopping.load(Ordering::SeqCst),
                last_words: lock(&running.last_words).iter().cloned().collect(),
            });
        });
    }

    /// Has the agent's process ended? Its exit code is kept when it has.
    fn has_exited(&self) -> bool {
        let mut child = lock(&self.child);
        let Some(process) = child.as_mut() else { return true };
        match process.try_wait() {
            Ok(Some(status)) => {
                *lock(&self.exit) = Some(status.code());
                *child = None;
                true
            }
            _ => false,
        }
    }

    /// Write one line of JSON to the agent.
    pub fn write(&self, value: &serde_json::Value) -> Result<(), String> {
        let mut stdin = lock(&self.stdin);
        let Some(pipe) = stdin.as_mut() else { return Err("its input is closed".into()) };
        let mut line = value.to_string();
        line.push('\n');
        pipe.write_all(line.as_bytes()).and_then(|()| pipe.flush()).map_err(|error| error.to_string())
    }

    /// Close the agent's input: it reads to the end and stops.
    pub fn close_input(&self) {
        drop(lock(&self.stdin).take());
    }

    /// Stop the agent: close its input, give it `grace` to end, then end its process. Returns
    /// when the process is gone. Calling it again does nothing.
    pub fn stop(&self, grace: Duration) {
        self.stopping.store(true, Ordering::SeqCst);
        self.close_input();
        self.wait_for_end(grace);
    }

    /// Wait for the process to end, at most `patience`, then end it. Its exit code.
    fn wait_for_end(&self, patience: Duration) -> Option<i32> {
        let started = Instant::now();
        loop {
            {
                let mut child = lock(&self.child);
                let Some(process) = child.as_mut() else {
                    return lock(&self.exit).flatten();
                };
                let ended = match process.try_wait() {
                    Ok(Some(status)) => Some(status.code()),
                    Ok(None) if started.elapsed() < patience => None,
                    _ => {
                        let _ = process.kill();
                        Some(process.wait().ok().and_then(|status| status.code()))
                    }
                };
                if let Some(code) = ended {
                    *lock(&self.exit) = Some(code);
                    *child = None;
                    return code;
                }
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.stop(Duration::ZERO);
    }
}
