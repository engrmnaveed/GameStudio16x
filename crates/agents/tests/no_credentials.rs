//! Nothing in this crate reads, stores or sends an agent's credentials.
//!
//! Checked two ways, on the crate's own source (comments aside, so the rule can be written down):
//!
//! 1. No line names a place or a variable where an agent keeps its credentials, a keychain, or a
//!    way to sign in.
//! 2. The library opens exactly one file: the bridge's, inside the project's own folder of the
//!    studio. It writes exactly one: Claude Code's configuration of tool servers for one run, in
//!    the studio's scratch folder. A new place that opens or writes a file fails this test until
//!    it is added here, on purpose, in a reviewed change.
//!
//! Signing in is asked of each agent's own command (`claude auth status`, `codex login status`),
//! which answers with an exit code; the studio never looks at how.

use std::path::{Path, PathBuf};

/// Code lines of a Rust file: without `//` comments.
fn code_lines(path: &Path) -> Vec<(usize, String)> {
    std::fs::read_to_string(path)
        .unwrap()
        .lines()
        .enumerate()
        .map(|(index, line)| (index + 1, line.split("//").next().unwrap_or("").to_owned()))
        .filter(|(_, code)| !code.trim().is_empty())
        .collect()
}

fn sources(folder: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            out.push(path);
        }
    }
}

fn crate_sources(only_library: bool) -> Vec<PathBuf> {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    sources(&source, &mut files);
    files.retain(|file| !only_library || !file.starts_with(source.join("bin")));
    files.sort();
    files
}

#[test]
fn no_line_names_where_credentials_are_kept() {
    let forbidden = [
        ".credentials",
        "credentials.json",
        "auth.json",
        "keychain",
        "keyring",
        "find-generic-password",
        "secret-tool",
        "wincred",
        ".claude.json",
        "CODEX_HOME",
        "CLAUDE_CONFIG_DIR",
        "API_KEY",
        "apiKey",
        "OAUTH",
        "oauth",
        "setup-token",
        "account/login",
        "\"login\", \"start\"",
        "\"auth\", \"login\"",
    ];
    let mut found = Vec::new();
    for file in crate_sources(false) {
        for (line, code) in code_lines(&file) {
            let lower = code.to_lowercase();
            for word in forbidden {
                if lower.contains(&word.to_lowercase()) {
                    found.push(format!("{}:{line}: `{word}` in {}", file.display(), code.trim()));
                }
            }
        }
    }
    assert!(found.is_empty(), "these lines name a place of credentials:\n{}", found.join("\n"));
}

#[test]
fn the_library_opens_one_file_and_writes_one() {
    let reads = ["fs::read", "File::open", "read_to_string(", "read_dir", "OpenOptions"];
    let mut sites = Vec::new();
    for file in crate_sources(true) {
        let name = file.file_name().unwrap().to_string_lossy().into_owned();
        for (_, code) in code_lines(&file) {
            // Tests inside a file may make files of their own; they are not the library.
            if code.contains("#[cfg(test)]") {
                break;
            }
            if let Some(read) = reads.iter().find(|read| code.contains(*read)) {
                sites.push(format!("{name}: {read}"));
            }
        }
    }
    sites.sort();
    assert_eq!(
        sites,
        vec![
            // The bridge's file, `.gamestudio16x/bridge.json`.
            "bridge.rs: fs::read".to_string(),
            // Claude Code's configuration of tool servers for one run, in the scratch folder: the
            // file is opened for writing only, and only the person can read it.
            "claude.rs: OpenOptions".to_string(),
            "claude.rs: OpenOptions".to_string(),
        ]
    );
}
