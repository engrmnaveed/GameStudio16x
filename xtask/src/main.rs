//! GameStudio16x's gate and automation.
//!
//! `cargo xtask ci` is run before every commit and by CI. It fails on the first
//! step that fails and says which.
//!
//! Steps: format; the brand's check (contrast, and the screens' palette is the
//! one the palette file gives); the guide's check (its pictures are as new as
//! the screens, `guide.rs`); the screens' types, tests and build; the notices of
//! what the app ships that others wrote (`notices.rs`); clippy with warnings
//! denied; tests; the boundary check (only `crates/ways/` names the
//! engine); the path check (no absolute path of anyone's machine in a file).

mod budgets;

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

mod accept;
mod drafts;
mod dry_run;
mod fixtures;
mod guide;
mod notices;
mod release;
mod stand_in;

fn main() -> ExitCode {
    // A made-up engine of the dry run is this program under the engine's name.
    if let Some(code) = dry_run::as_made_up_engine() {
        return code;
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let root = root();
    let result = match args.first().map(String::as_str) {
        Some("ci") => ci(&root),
        Some("budgets") => budgets::run(&root, &args[1..]),
        Some("boundary") => boundary(&root),
        Some("paths") => paths(&root),
        Some("accept") => accept::run(&root, &args[1..]),
        Some("guide") => guide::run(&root, &args[1..]),
        Some("notices") => notices::run(&root, &args[1..]),
        Some("fixtures") => fixtures::run(&root, args.get(1).is_some_and(|flag| flag == "--check")),
        Some("dry-run") => dry_run::run(&root, &args[1..]),
        Some("report-drafts") => drafts::run(&root),
        Some("release") => release::run(&root, &args[1..]),
        _ => {
            eprintln!(
                "usage: cargo xtask <ci|boundary|paths|budgets [--require-bundles]|fixtures [--check]|guide [pictures [--all|NAME...]|build]|notices [--check] [--complete]|dry-run [--record]|report-drafts|release <version|app|engine|install-script|guide|notes|check>|accept [--app PROGRAM] [--numbers FILE]>"
            );
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("xtask: {message}");
            ExitCode::FAILURE
        }
    }
}

/// The repository's folder: the parent of this crate's.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("xtask has a parent folder").to_path_buf()
}

fn ci(root: &Path) -> Result<(), String> {
    step("format", root, "cargo", &["fmt", "--all", "--check"])?;
    step("brand", root, "node", &["Branding/generate.mjs", "--check"])?;
    guide::check(root)?;
    // The screens come before the Rust steps: the desktop shell holds the built screens inside it,
    // so it compiles only when they are built.
    let ui = root.join("app/ui");
    if !ui.join("node_modules").is_dir() {
        step("screens: install", &ui, npm(), &["ci"])?;
    }
    step("screens: types, tests, build", &ui, npm(), &["run", "check"])?;
    // After the screens: it reads the licences of their installed packages.
    println!("xtask: notices");
    notices::run(root, &["--check".to_owned()]).map_err(|message| format!("notices failed\n{message}"))?;
    step(
        "clippy",
        root,
        "cargo",
        &["clippy", "--workspace", "--all-targets", "--locked", "--", "-D", "warnings"],
    )?;
    step("tests", root, "cargo", &["test", "--workspace", "--locked", "--quiet"])?;
    named("boundary", boundary(root))?;
    named("paths", paths(root))?;
    println!("xtask: ci ok");
    Ok(())
}

fn npm() -> &'static str {
    if cfg!(windows) { "npm.cmd" } else { "npm" }
}

fn step(name: &str, folder: &Path, program: &str, args: &[&str]) -> Result<(), String> {
    println!("xtask: {name}");
    let status = Command::new(program)
        .args(args)
        .current_dir(folder)
        .status()
        .map_err(|error| format!("{name}: could not start `{program}`: {error}"))?;
    if status.success() { Ok(()) } else { Err(format!("{name} failed")) }
}

fn named(name: &str, result: Result<(), String>) -> Result<(), String> {
    println!("xtask: {name}");
    result.map_err(|message| format!("{name} failed\n{message}"))
}

/// Every file git knows or would add, relative to the root, with `/` between parts.
fn files(root: &Path) -> Result<Vec<String>, String> {
    let output = Command::new("git")
        .args(["ls-files", "--cached", "--others", "--exclude-standard", "-z"])
        .current_dir(root)
        .output()
        .map_err(|error| format!("could not start `git`: {error}"))?;
    if !output.status.success() {
        return Err("`git ls-files` failed: is this a git repository?".into());
    }
    let text = String::from_utf8(output.stdout).map_err(|_| "a file name is not UTF-8".to_string())?;
    Ok(text.split('\0').filter(|name| !name.is_empty()).map(str::to_owned).collect())
}

/// The lines of the text files among `files` that `wanted` picks, as `file:line: text`.
fn lines_where(root: &Path, files: &[String], wanted: impl Fn(&str) -> bool) -> Vec<String> {
    let mut found = Vec::new();
    for name in files {
        // A file that is not text (a picture) or that was deleted is not read.
        let Ok(text) = std::fs::read_to_string(root.join(name)) else { continue };
        for (index, line) in text.lines().enumerate() {
            if wanted(line) {
                found.push(format!("  {name}:{}: {}", index + 1, line.trim()));
            }
        }
    }
    found
}

/// Only the boundary names the engine.
///
/// Outside this rule: documentation, this gate, CI's configuration, and the
/// recorded answers in `fixtures/`, which are what the engine printed.
fn boundary(root: &Path) -> Result<(), String> {
    const ENGINE: &str = "rwgpu";
    let outside_rule = |name: &str| {
        name.starts_with("crates/ways/")
            || name.starts_with("xtask/")
            || name.starts_with(".github/")
            || name.starts_with("fixtures/")
            || name.starts_with("docs/")
            || name.ends_with(".md")
            || name == ".gitignore"
    };
    let checked: Vec<String> = files(root)?.into_iter().filter(|name| !outside_rule(name)).collect();
    let mut found: Vec<String> = checked
        .iter()
        .filter(|name| name.to_lowercase().contains(ENGINE))
        .map(|name| format!("  {name}: its name"))
        .collect();
    found.extend(lines_where(root, &checked, |line| line.to_lowercase().contains(ENGINE)));
    if found.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "these places name the engine, and only `crates/ways/` may (AGENTS.md):\n{}",
            found.join("\n")
        ))
    }
}

/// No absolute path of anyone's machine in a file.
fn paths(root: &Path) -> Result<(), String> {
    // A home folder on macOS, Linux or Windows, followed by a name. The folder must start the path:
    // `./screens/home/Home` is a relative path that happens to have a folder called `home` in it.
    let has_home = |line: &str| {
        ["/Users/", "/home/", "\\Users\\"].iter().any(|start| {
            line.match_indices(start).any(|(at, _)| {
                let before = line[..at].chars().next_back();
                if before.is_some_and(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.')) {
                    return false;
                }
                // In JSON and in source code the separator is written twice.
                let rest = line[at + start.len()..].trim_start_matches('\\');
                let name: String =
                    rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '-').collect();
                // Words that stand for "some user" in documentation are not a real path.
                !name.is_empty()
                    && !["you", "me", "name", "user", "username", "runner", "Shared"].contains(&name.as_str())
            })
        })
    };
    let checked: Vec<String> = files(root)?.into_iter().filter(|name| name != "xtask/src/main.rs").collect();
    let found = lines_where(root, &checked, has_home);
    if found.is_empty() {
        Ok(())
    } else {
        Err(format!("these lines hold a path of someone's machine (AGENTS.md):\n{}", found.join("\n")))
    }
}
