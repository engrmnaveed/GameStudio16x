//! Every call of the engine goes through `call`: a process per call (decision
//! record 0001), the arguments plus `--json`, standard output captured, one
//! JSON object parsed, the envelope checked.
//!
//! A call never panics and never hangs its caller: a program that cannot
//! start, prints no JSON, exits with 2 or runs past its limit is a `Failure`
//! with one line a person can act on. Exit code 1 with JSON is a normal answer:
//! the project has problems.

use std::ffi::OsString;
use std::io::Read;
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Map, Value};
use studio_core::model::{Failure, FailureKind};

/// The one layout of the engine's JSON this studio reads.
pub const LAYOUT: u64 = 2;

/// How long a call may run. `version` is the start-up probe and answers in about 3 ms; every
/// other question answered in 33 ms or less on River Town (decision record 0001), so 30 s is a
/// thousand times that. Playtests run whole games, up to a million frames each, so they get 10
/// minutes.
pub const LIMIT_PROBE: Duration = Duration::from_secs(5);
pub const LIMIT_QUESTION: Duration = Duration::from_secs(30);
pub const LIMIT_PLAYTESTS: Duration = Duration::from_secs(600);

/// How long a pipe of a program that has exited may stay quiet before what it gave is taken as
/// all of it. Everything a program wrote is in its pipes when it exits, so its readers have it
/// within a moment; the end of the pipe can still be far off, because another program may hold
/// its write end (see `run`).
const QUIET: Duration = Duration::from_millis(250);

/// A JSON answer whose envelope was checked.
#[derive(Debug, Clone)]
pub struct Reply {
    /// The whole object, envelope included.
    pub json: Map<String, Value>,
    pub ok: bool,
    /// From the start of the program to its exit, in milliseconds, to 0.1 ms.
    pub took_ms: f64,
}

/// What a finished process left: its exit code and what it printed.
#[derive(Debug, Clone)]
pub struct Output {
    /// `None` when the program was stopped by a signal.
    pub code: Option<i32>,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    pub took_ms: f64,
}

/// Run `program command args… --json` in `folder` and read its answer.
pub fn call(
    program: &Path,
    folder: Option<&Path>,
    command: &str,
    args: &[OsString],
    limit: Duration,
) -> Result<Reply, Failure> {
    let output = run(program, folder, command, args, limit)?;
    read(command, &output)
}

/// Start the program and wait for it, up to `limit`. Only the process is handled here.
pub fn run(
    program: &Path,
    folder: Option<&Path>,
    command: &str,
    args: &[OsString],
    limit: Duration,
) -> Result<Output, Failure> {
    let mut line = Command::new(program);
    line.arg(command).args(args).arg("--json");
    line.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    if let Some(folder) = folder {
        line.current_dir(folder);
    }
    no_console_window(&mut line);

    let started = Instant::now();
    let mut child = line.spawn().map_err(|error| {
        let kind = if error.kind() == std::io::ErrorKind::NotFound {
            FailureKind::EngineMissing
        } else {
            FailureKind::Io
        };
        Failure {
            kind,
            message: format!("The engine's program could not be started: {error}."),
            hint: Some("Choose the engine's program in Settings.".into()),
        }
    })?;

    let mut stdout = Drain::start(child.stdout.take());
    let stderr = Drain::start(child.stderr.take());
    let deadline = started + limit;

    // The program's exit says the call is over, not the end of its pipes. On macOS a pipe is made
    // before it is marked close-on-exec, so a program started at that moment by another thread
    // (the live view's game, an agent, another call) can inherit the write end of this one's
    // output and keep it open long after this program has exited. Waiting for the end of the
    // pipe would then wait for that other program, up to the whole limit. Most often the output
    // ends as the program exits, so that end is waited for, and the program looked at between
    // the waits.
    let mut pause = Duration::from_micros(200);
    let status = loop {
        if stdout.wait_end(pause) {
            // The output ended: the program has exited or closed it.
            match wait_until(&mut child, deadline) {
                Some(status) => break status,
                None => {
                    stop(&mut child);
                    return Err(too_long(command, limit));
                }
            }
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => pause = (pause * 2).min(Duration::from_millis(10)),
            _ => {
                stop(&mut child);
                return Err(too_long(command, limit));
            }
        }
    };
    let took_ms = tenths(started.elapsed());
    let stdout = stdout.finish(deadline);
    let stderr = stderr.finish(deadline);
    Ok(Output { code: status.code(), stdout, stderr, took_ms })
}

/// Read what a finished call printed: one JSON object in the known layout.
pub fn read(command: &str, output: &Output) -> Result<Reply, Failure> {
    let (json, ok) = envelope(command, output)?;
    match output.code {
        Some(0 | 1) => Ok(Reply { json, ok, took_ms: output.took_ms }),
        Some(2) => {
            let first = first_diagnostic(&json);
            Err(Failure {
                kind: FailureKind::BadRequest,
                message: first
                    .as_ref()
                    .map(|(message, _)| message.clone())
                    .unwrap_or_else(|| format!("The engine did not understand the request `{command}`.")),
                hint: first.and_then(|(_, hint)| hint),
            })
        }
        code => Err(bad_answer(
            format!("The engine stopped while answering `{command}` ({}).", exit_words(code)),
            "Run the same command in a terminal to see what the engine printed.",
        )),
    }
}

/// The JSON object a finished call printed, with its envelope checked (the layout, the command,
/// `ok`), whatever its exit code. `read` adds what the exit code means.
pub fn envelope(command: &str, output: &Output) -> Result<(Map<String, Value>, bool), Failure> {
    let text = String::from_utf8_lossy(&output.stdout);
    if text.trim().is_empty() {
        return Err(bad_answer(
            format!(
                "The engine printed no JSON for `{command}` ({}){}",
                exit_words(output.code),
                first_line(&output.stderr).map(|line| format!(": {line}")).unwrap_or_else(|| ".".into())
            ),
            "Check that the engine's program works: run it with `version --json` in a terminal.",
        ));
    }
    let value: Value = serde_json::from_str(&text).map_err(|error| {
        let what = if error.is_eof() { "is cut off" } else { "is not JSON" };
        bad_answer(
            format!("The engine's answer to `{command}` {what} ({}; {error}).", exit_words(output.code)),
            "Run the same command in a terminal to see what the engine printed.",
        )
    })?;
    let Value::Object(json) = value else {
        return Err(bad_answer(
            format!("The engine's answer to `{command}` is not a JSON object."),
            "Run the same command in a terminal to see what the engine printed.",
        ));
    };
    match json.get("format").and_then(Value::as_u64) {
        Some(LAYOUT) => {}
        Some(other) => {
            return Err(Failure {
                kind: FailureKind::UnknownLayout,
                message: format!(
                    "The engine answered in layout {other}; this studio reads layout {LAYOUT} only."
                ),
                hint: Some(format!(
                    "Use an engine version that writes layout {LAYOUT}, or a studio that reads layout {other}."
                )),
            });
        }
        None => {
            return Err(bad_answer(
                format!("The engine's answer to `{command}` has no layout number."),
                "This engine is older or newer than the studio knows. Use an engine that writes layout 2.",
            ));
        }
    }
    let answered = json.get("command").and_then(Value::as_str).unwrap_or("");
    if answered != command {
        return Err(bad_answer(
            format!("The engine was asked `{command}` and answered `{answered}`."),
            "Run the same command in a terminal to see what the engine printed.",
        ));
    }
    let Some(ok) = json.get("ok").and_then(Value::as_bool) else {
        return Err(bad_answer(
            format!("The engine's answer to `{command}` does not say whether it is ok."),
            "Run the same command in a terminal to see what the engine printed.",
        ));
    };
    Ok((json, ok))
}

/// The message and hint of the first diagnostic of an answer, as the engine wrote them.
pub fn first_diagnostic(json: &Map<String, Value>) -> Option<(String, Option<String>)> {
    let first = json.get("diagnostics")?.as_array()?.first()?;
    let message = first.get("message")?.as_str()?.to_owned();
    let hint = first.get("hint").and_then(Value::as_str).map(str::to_owned);
    Some((message, hint))
}

/// Milliseconds to 0.1 ms.
pub fn tenths(elapsed: Duration) -> f64 {
    (elapsed.as_secs_f64() * 10_000.0).round() / 10.0
}

/// A pipe read on a thread of its own, into a buffer that can be taken before the pipe ends.
struct Drain {
    bytes: Arc<Mutex<Vec<u8>>>,
    /// Hears once, when the pipe has ended or failed.
    ended: mpsc::Receiver<()>,
    /// The end was heard.
    done: bool,
}

impl Drain {
    fn start(pipe: Option<impl Read + Send + 'static>) -> Drain {
        let bytes = Arc::new(Mutex::new(Vec::new()));
        let (send, ended) = mpsc::channel();
        if let Some(mut pipe) = pipe {
            let into = bytes.clone();
            thread::spawn(move || {
                let mut chunk = [0u8; 64 * 1024];
                // A read error leaves what was read so far; the answer is checked after.
                while let Ok(read @ 1..) = pipe.read(&mut chunk) {
                    if let Ok(mut bytes) = into.lock() {
                        bytes.extend_from_slice(&chunk[..read]);
                    }
                }
                let _ = send.send(());
            });
        } else {
            let _ = send.send(());
        }
        Drain { bytes, ended, done: false }
    }

    /// True once the pipe has ended, waiting for that at most `wait`.
    fn wait_end(&mut self, wait: Duration) -> bool {
        if !self.done {
            self.done = !matches!(self.ended.recv_timeout(wait), Err(mpsc::RecvTimeoutError::Timeout));
        }
        self.done
    }

    /// What the pipe gave, once its program has exited: all of it when the pipe ends, or what
    /// it gave before it went quiet for `QUIET`, if another program keeps it open. A reader left
    /// waiting on such a pipe ends when that program closes it.
    fn finish(mut self, deadline: Instant) -> Vec<u8> {
        let mut seen = self.length();
        while !self.wait_end(QUIET.min(deadline.saturating_duration_since(Instant::now()))) {
            let now = self.length();
            if now == seen || Instant::now() >= deadline {
                break;
            }
            seen = now;
        }
        self.bytes.lock().map(|mut bytes| std::mem::take(&mut *bytes)).unwrap_or_default()
    }

    fn length(&self) -> usize {
        self.bytes.lock().map(|bytes| bytes.len()).unwrap_or(0)
    }
}

fn wait_until(child: &mut Child, deadline: Instant) -> Option<ExitStatus> {
    let mut pause = Duration::from_micros(200);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Some(status),
            Ok(None) if Instant::now() < deadline => {
                thread::sleep(pause);
                pause = (pause * 2).min(Duration::from_millis(10));
            }
            _ => return None,
        }
    }
}

/// Stop a program and reap it. Neither can fail in a way the caller could act on.
pub fn stop(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}

/// On Windows a program started from a window app opens a console window unless told not to.
#[cfg(windows)]
pub fn no_console_window(line: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    line.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
pub fn no_console_window(_line: &mut Command) {}

fn too_long(command: &str, limit: Duration) -> Failure {
    Failure {
        kind: FailureKind::Io,
        message: format!(
            "The engine did not answer `{command}` within {}, so it was stopped.",
            seconds(limit)
        ),
        hint: Some("Try again. If it happens again, run the same command in a terminal.".into()),
    }
}

/// A limit in words: "30 s", "0.3 s".
pub fn seconds(limit: Duration) -> String {
    if limit.subsec_millis() == 0 {
        format!("{} s", limit.as_secs())
    } else {
        format!("{:.1} s", limit.as_secs_f64())
    }
}

fn bad_answer(message: String, hint: &str) -> Failure {
    Failure { kind: FailureKind::BadAnswer, message, hint: Some(hint.into()) }
}

fn exit_words(code: Option<i32>) -> String {
    match code {
        Some(code) => format!("exit code {code}"),
        None => "stopped by a signal".into(),
    }
}

fn first_line(bytes: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(bytes);
    let line = text.lines().map(str::trim).find(|line| !line.is_empty())?;
    Some(line.chars().take(200).collect())
}

/// Write a program a test will run, by way of a shell. Had this process the file open for writing, a
/// program another test starts at that moment would hold the same handle until it became itself, and
/// Linux does not run a file that anything holds open for writing ("Text file busy").
#[cfg(all(test, unix))]
pub(super) fn write_program(path: &Path, text: &str) {
    let written = Command::new("/bin/sh")
        .args(["-c", r#"printf '%s' "$1" > "$0" && chmod 755 "$0""#])
        .arg(path)
        .arg(text)
        .status()
        .expect("a shell to write the program");
    assert!(written.success(), "{} was not written", path.display());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn output(code: i32, stdout: &str) -> Output {
        Output { code: Some(code), stdout: stdout.as_bytes().to_vec(), stderr: Vec::new(), took_ms: 1.0 }
    }

    fn data(name: &str) -> String {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data").join(name);
        std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
    }

    #[test]
    fn exit_code_1_with_json_is_a_normal_answer() {
        let reply = read("check", &output(1, &data("check.mistake.json"))).unwrap();
        assert!(!reply.ok);
        assert_eq!(reply.json["errors"], 3);
    }

    #[test]
    fn an_unknown_layout_is_refused_with_one_line_naming_both() {
        let failure = read("version", &output(0, &data("version.format3.json"))).unwrap_err();
        assert_eq!(failure.kind, FailureKind::UnknownLayout);
        assert_eq!(failure.message, "The engine answered in layout 3; this studio reads layout 2 only.");
        assert!(!failure.message.contains('\n'));
    }

    #[test]
    fn a_cut_off_answer_is_a_bad_answer() {
        let failure = read("check", &output(0, &data("check.truncated.json"))).unwrap_err();
        assert_eq!(failure.kind, FailureKind::BadAnswer);
        assert!(
            failure.message.starts_with("The engine's answer to `check` is cut off"),
            "{}",
            failure.message
        );
    }

    #[test]
    fn no_json_at_all_says_so_with_what_the_program_printed() {
        let mut printed = output(101, "");
        printed.stderr = b"\n  thread 'main' panicked at somewhere\nmore\n".to_vec();
        let failure = read("check", &printed).unwrap_err();
        assert_eq!(failure.kind, FailureKind::BadAnswer);
        assert_eq!(
            failure.message,
            "The engine printed no JSON for `check` (exit code 101): thread 'main' panicked at somewhere"
        );
        let failure = read("check", &output(0, "not json")).unwrap_err();
        assert!(failure.message.contains("is not JSON"), "{}", failure.message);
        let failure = read("check", &output(0, "[1, 2]")).unwrap_err();
        assert!(failure.message.contains("not a JSON object"), "{}", failure.message);
    }

    #[test]
    fn exit_code_2_is_a_bad_request_with_the_engines_words() {
        let failure = read("explain", &output(2, &data("explain.unknown.json"))).unwrap_err();
        assert_eq!(failure.kind, FailureKind::BadRequest);
        assert_eq!(failure.message, "nothing to explain for `nonsense_xyz`");
        assert_eq!(
            failure.hint.as_deref(),
            Some("try a code like E0201, a component like sprite, or a command like shot")
        );
        let failure = read("check", &output(2, "")).unwrap_err();
        assert_eq!(failure.kind, FailureKind::BadAnswer);
    }

    #[test]
    fn the_envelope_is_checked() {
        let failure = read("check", &output(0, r#"{"ok": true, "command": "check"}"#)).unwrap_err();
        assert!(failure.message.contains("no layout number"), "{}", failure.message);
        let failure = read("check", &output(0, &data("version.json"))).unwrap_err();
        assert_eq!(failure.message, "The engine was asked `check` and answered `version`.");
        let failure = read("check", &output(0, r#"{"format": 2, "command": "check"}"#)).unwrap_err();
        assert!(failure.message.contains("whether it is ok"), "{}", failure.message);
        let failure = read("check", &output(139, &data("check.clean.json"))).unwrap_err();
        assert_eq!(failure.message, "The engine stopped while answering `check` (exit code 139).");
    }

    #[test]
    fn a_program_that_is_not_there_is_engine_missing() {
        let folder = tempfile::tempdir().unwrap();
        let failure = call(&folder.path().join("nothing"), None, "version", &[], LIMIT_PROBE).unwrap_err();
        assert_eq!(failure.kind, FailureKind::EngineMissing);
    }

    #[cfg(unix)]
    fn script(folder: &Path, body: &str) -> std::path::PathBuf {
        let path = folder.join("engine.sh");
        write_program(&path, &format!("#!/bin/sh\n{body}\n"));
        path
    }

    #[cfg(unix)]
    #[test]
    fn a_program_past_its_limit_is_stopped_and_the_caller_is_not_held() {
        let folder = tempfile::tempdir().unwrap();
        let program = script(folder.path(), "exec sleep 30");
        let started = Instant::now();
        let failure = call(&program, None, "check", &[], Duration::from_millis(300)).unwrap_err();
        assert!(started.elapsed() < Duration::from_secs(5), "took {:?}", started.elapsed());
        assert_eq!(failure.kind, FailureKind::Io);
        assert_eq!(failure.message, "The engine did not answer `check` within 0.3 s, so it was stopped.");
    }

    #[cfg(unix)]
    #[test]
    fn a_program_that_closes_its_output_and_hangs_is_stopped_too() {
        let folder = tempfile::tempdir().unwrap();
        // `exec`, so that stopping the program stops the sleep too: a sleep left behind would hold
        // whatever pipes it inherited from the other tests, for 30 s.
        let program = script(folder.path(), "exec 1>&- 2>&-; exec sleep 30");
        let started = Instant::now();
        let failure = call(&program, None, "check", &[], Duration::from_millis(300)).unwrap_err();
        assert!(started.elapsed() < Duration::from_secs(5));
        assert_eq!(failure.kind, FailureKind::Io);
    }

    #[cfg(unix)]
    #[test]
    fn the_arguments_end_with_json_and_run_in_the_folder() {
        let folder = tempfile::tempdir().unwrap();
        let program = script(
            folder.path(),
            r#"printf '{"format": 2, "command": "%s", "ok": true, "args": "%s", "here": "%s"}' "$1" "$*" "$(pwd -P)""#,
        );
        let reply = call(&program, Some(folder.path()), "check", &[".".into()], LIMIT_QUESTION).unwrap();
        assert_eq!(reply.json["args"], "check . --json");
        let here = folder.path().canonicalize().unwrap();
        assert_eq!(reply.json["here"], here.to_string_lossy().as_ref());
    }

    /// A program that exits while another process holds its output open. On macOS that other
    /// process is one that another thread started while this call's pipe was being made, and it
    /// inherited the pipe's write end; here the program leaves it behind itself, which is the
    /// same to the reader. The call ends when the program does, not when the pipe does.
    #[cfg(unix)]
    #[test]
    fn a_program_whose_output_another_holds_open_is_answered_when_it_exits() {
        let folder = tempfile::tempdir().unwrap();
        let holder = folder.path().join("holder.pid");
        let program = script(
            folder.path(),
            &format!(
                r#"printf '{{"format": 2, "command": "%s", "ok": true}}' "$1"; sleep 30 & echo $! > "{}""#,
                holder.display()
            ),
        );
        let started = Instant::now();
        let answered = call(&program, None, "check", &[], Duration::from_secs(10));
        let took = started.elapsed();
        // Stop what the script left behind, whatever the call gave.
        if let Ok(pid) = std::fs::read_to_string(&holder) {
            let _ = std::process::Command::new("kill").arg(pid.trim()).status();
        }
        let reply = answered.unwrap();
        assert!(reply.ok);
        // About 0.8 s here: the new script's first run (0.3 s on macOS), then a quiet moment on each
        // of the two pipes. Up to 1.8 s with 32 runs at once on 15 cores. Without the fix the call
        // waits its whole limit, 10 s.
        assert!(took < Duration::from_secs(5), "took {took:?}");
    }

    /// The race itself, by hand: `cargo test -p ways -- --ignored many_calls_beside_programs`.
    /// Calls run on eight threads while eight others start programs that leave a `sleep` behind
    /// for 3 s; on macOS some of those inherit a call's output. No call may wait for them.
    /// `GS16X_STRESS_SECONDS` sets how long it runs (default 30).
    #[cfg(unix)]
    #[test]
    #[ignore = "a stress run of 30 s, by hand"]
    fn many_calls_beside_programs_that_start_and_linger() {
        use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
        let seconds =
            std::env::var("GS16X_STRESS_SECONDS").ok().and_then(|text| text.parse().ok()).unwrap_or(30);
        let folder = tempfile::tempdir().unwrap();
        let program =
            Arc::new(script(folder.path(), r#"printf '{"format": 2, "command": "%s", "ok": true}' "$1""#));
        let stopping = Arc::new(AtomicBool::new(false));
        let (calls, slow, lingered) =
            (Arc::new(AtomicU64::new(0)), Arc::new(AtomicU64::new(0)), Arc::new(AtomicU64::new(0)));
        let mut threads = Vec::new();
        for _ in 0..8 {
            let (program, stopping, calls, slow, lingered) =
                (program.clone(), stopping.clone(), calls.clone(), slow.clone(), lingered.clone());
            threads.push(thread::spawn(move || {
                while !stopping.load(Ordering::SeqCst) {
                    let started = Instant::now();
                    let reply = call(&program, None, "check", &[], Duration::from_secs(10));
                    let took = started.elapsed();
                    assert!(reply.is_ok_and(|reply| reply.ok), "a call failed");
                    calls.fetch_add(1, Ordering::SeqCst);
                    if took > Duration::from_secs(1) {
                        slow.fetch_add(1, Ordering::SeqCst);
                    } else if took >= QUIET {
                        lingered.fetch_add(1, Ordering::SeqCst);
                    }
                }
            }));
        }
        for _ in 0..8 {
            let stopping = stopping.clone();
            threads.push(thread::spawn(move || {
                while !stopping.load(Ordering::SeqCst) {
                    let mut child = std::process::Command::new("/bin/sh")
                        .args(["-c", "exec 1>&- 2>&-; sleep 3"])
                        .stdin(std::process::Stdio::null())
                        .stdout(std::process::Stdio::piped())
                        .stderr(std::process::Stdio::piped())
                        .spawn()
                        .unwrap();
                    thread::sleep(Duration::from_millis(20));
                    stop(&mut child);
                }
            }));
        }
        thread::sleep(Duration::from_secs(seconds));
        stopping.store(true, Ordering::SeqCst);
        threads.into_iter().for_each(|thread| thread.join().unwrap());
        let (calls, slow, lingered) =
            (calls.load(Ordering::SeqCst), slow.load(Ordering::SeqCst), lingered.load(Ordering::SeqCst));
        println!(
            "{calls} calls in {seconds} s; {lingered} met a held pipe and ended in under 1 s; {slow} took longer"
        );
        assert_eq!(slow, 0);
    }
}
