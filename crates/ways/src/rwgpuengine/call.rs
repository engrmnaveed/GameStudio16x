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
use std::sync::mpsc;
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

    let stdout = drain(child.stdout.take());
    let stderr = drain(child.stderr.take());
    let deadline = started + limit;

    // Standard output closes when the program exits (or closes it); until then, wait for it.
    let Ok(stdout) = stdout.recv_timeout(deadline.saturating_duration_since(Instant::now())) else {
        stop(&mut child);
        return Err(too_long(command, limit));
    };
    let Some(status) = wait_until(&mut child, deadline) else {
        stop(&mut child);
        return Err(too_long(command, limit));
    };
    let took_ms = tenths(started.elapsed());
    // A program that exited has closed its standard error too, unless it left a child behind.
    let stderr = stderr.recv_timeout(Duration::from_millis(200)).unwrap_or_default();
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

fn drain(pipe: Option<impl Read + Send + 'static>) -> mpsc::Receiver<Vec<u8>> {
    let (send, receive) = mpsc::channel();
    if let Some(mut pipe) = pipe {
        thread::spawn(move || {
            let mut bytes = Vec::new();
            // A read error leaves what was read so far; the answer is checked after.
            let _ = pipe.read_to_end(&mut bytes);
            let _ = send.send(bytes);
        });
    } else {
        let _ = send.send(Vec::new());
    }
    receive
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
        use std::os::unix::fs::PermissionsExt;
        let path = folder.join("engine.sh");
        std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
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
        let program = script(folder.path(), "exec 1>&- 2>&-; sleep 30");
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
}
