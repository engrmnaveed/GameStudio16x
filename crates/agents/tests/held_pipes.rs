//! A program that leaves another holding its output must not hold the studio.
//!
//! On macOS a pipe is made before it is marked close-on-exec, so a program started at that moment by
//! another thread can inherit the write end of an agent's output and keep it open after the agent has
//! exited; so does a program the agent itself leaves running. Here a script answers and leaves
//! `sleep 30 &` holding its output. Before the fix, asking its version waited for the `sleep` (30 s),
//! and the end of an agent's stream was never told until then. Each `sleep` is ended afterwards.

#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use agents::{Adapter, ClaudeCode, Event, Found, Installed, Start, bridge};

/// A script called `claude` in a folder of its own, and the file where it writes each `sleep`'s pid.
fn script(body: &str) -> (tempfile::TempDir, PathBuf, PathBuf) {
    let folder = tempfile::tempdir().unwrap();
    let held = folder.path().join("held.pid");
    let program = folder.path().join("claude");
    let text = format!("#!/bin/sh\n{body}\nsleep 30 &\necho $! >> '{}'\n", held.display());
    // Written by a shell: a file this process holds open for writing, Linux may refuse to run while
    // another test starts a program ("Text file busy").
    let written = std::process::Command::new("/bin/sh")
        .args(["-c", r#"printf '%s' "$1" > "$0" && chmod 755 "$0""#])
        .arg(&program)
        .arg(text)
        .status()
        .unwrap();
    assert!(written.success());
    (folder, program, held)
}

/// End every `sleep` the scripts left, so the test leaves nothing running.
fn end_held(held: &Path) {
    for pid in std::fs::read_to_string(held).unwrap_or_default().lines() {
        let _ = std::process::Command::new("kill").arg(pid.trim()).status();
    }
}

const HELP: &str = "--print --output-format --input-format --verbose --mcp-config --strict-mcp-config --permission-mode --permission-prompt-tool --resume";

#[test]
fn asking_an_agent_ends_with_the_program_asked() {
    let (_folder, program, held) = script(&format!("echo '2.1.330 (Claude Code)'\necho '{HELP}'"));
    let claude = ClaudeCode::default();
    claude.use_program(Some(&program));
    let asked = Instant::now();
    let found = claude.find();
    let took = asked.elapsed();
    end_held(&held);
    assert_eq!(found, Found::Installed(Installed { program: program.clone(), version: "2.1.330".into() }));
    // Two questions (its version, its help), each over a moment after its program exits.
    assert!(
        took < Duration::from_secs(5),
        "asking took {took:?}: it waited for the program holding the output"
    );
}

#[test]
fn the_stream_ends_when_the_agent_exits() {
    let line = r#"{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"Working."}]}}"#;
    let (folder, program, held) =
        script(&format!("echo '{line}'\necho 'made-up agent: something broke' >&2"));
    // After leaving the `sleep`, the agent dies.
    let text = std::fs::read_to_string(&program).unwrap();
    std::fs::write(&program, format!("{text}exit 3\n")).unwrap();

    let project = folder.path().join("tiny");
    std::fs::create_dir_all(project.join(".gamestudio16x")).unwrap();
    std::fs::write(project.join(bridge::FILE), r#"{"format":1,"url":"http://127.0.0.1:9/mcp","token":"t"}"#)
        .unwrap();
    let project = project.canonicalize().unwrap();

    let heard: Arc<(Mutex<Vec<Event>>, Condvar)> = Arc::default();
    let into = heard.clone();
    let start = Start {
        project: project.clone(),
        bridge: bridge::read(&project).unwrap(),
        scratch: folder.path().join("scratch"),
        resume: None,
        on_event: Box::new(move |event| {
            into.0.lock().unwrap().push(event);
            into.1.notify_all();
        }),
    };
    let started = Instant::now();
    let installed = Installed { program, version: "2.1.330".into() };
    let session = ClaudeCode::default().start(&installed, start).unwrap();

    let deadline = started + Duration::from_secs(5);
    let mut events = heard.0.lock().unwrap();
    while !events.iter().any(|event| matches!(event, Event::Ended { .. })) {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break;
        }
        events = heard.1.wait_timeout(events, left).unwrap().0;
    }
    let events = events.clone();
    drop(session);
    end_held(&held);

    assert!(events.contains(&Event::Said { text: "Working.".into() }), "{events:#?}");
    let reason = events.iter().find_map(|event| match event {
        Event::Ended { reason } => Some(reason.clone()),
        _ => None,
    });
    let reason =
        reason.unwrap_or_else(|| panic!("the end of the agent was not told within 5 s: {events:#?}"));
    let reason = reason.expect("a crash has a reason");
    assert!(reason.contains("exit code 3") && reason.contains("something broke"), "{reason}");
}
