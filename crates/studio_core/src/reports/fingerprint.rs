//! The fingerprint of a fault: one fault makes one issue.
//!
//! A SHA-256 over four lines, joined by `\n` with no newline at the end:
//!
//! ```text
//! limit                     the kind
//! 0.8                       the engine's minor version
//! E0103,W0205               the codes, sorted, each once, joined by commas (empty when none)
//! engine check --json       the command, with every path removed
//! ```
//!
//! written as `sha256:` and 64 hexadecimal digits. The same fault seen on two machines, in two
//! folders, on 0.8.1 and 0.8.3, has the same fingerprint. Record 0009 gives this form, so that the
//! engine's intake can compute it too.

use crate::channel::{Kind, minor};

use super::sha256_hex;

pub fn fingerprint(kind: Kind, engine: &str, codes: &[String], command: &str) -> String {
    let text = format!(
        "{}\n{}\n{}\n{}",
        kind.word(),
        minor(engine),
        sorted(codes).join(","),
        without_paths(command)
    );
    format!("sha256:{}", sha256_hex(text.as_bytes()))
}

/// The codes, trimmed, sorted, each once, empty ones left out.
pub fn sorted(codes: &[String]) -> Vec<String> {
    let mut codes: Vec<String> =
        codes.iter().map(|code| code.trim().to_owned()).filter(|code| !code.is_empty()).collect();
    codes.sort();
    codes.dedup();
    codes
}

/// The command with every path removed: the program is named by its file name alone, and every
/// argument that is a path (`.`, `..`, anything with a `/` or `\`, a `~`, a drive) is left out.
/// Quoted arguments are one argument.
pub fn without_paths(command: &str) -> String {
    let words = split(command);
    let mut kept = Vec::new();
    for (index, word) in words.iter().enumerate() {
        if index == 0 {
            let name = word.rsplit(['/', '\\']).next().unwrap_or(word);
            kept.push(name.strip_suffix(".exe").unwrap_or(name).to_owned());
        } else if !is_path(word) {
            kept.push(word.clone());
        }
    }
    kept.join(" ")
}

fn is_path(word: &str) -> bool {
    let value =
        word.split_once('=').map_or(word, |(key, value)| if key.starts_with('-') { value } else { word });
    value == "."
        || value == ".."
        || value.contains('/')
        || value.contains('\\')
        || value.starts_with('~')
        || (value.len() >= 2 && value.as_bytes()[1] == b':' && value.as_bytes()[0].is_ascii_alphabetic())
}

/// Words split on white space, with `"…"` and `'…'` kept together.
fn split(command: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut quote: Option<char> = None;
    let mut started = false;
    for c in command.chars() {
        match quote {
            Some(open) if c == open => quote = None,
            Some(_) => word.push(c),
            None if c == '"' || c == '\'' => {
                quote = Some(c);
                started = true;
            }
            None if c.is_whitespace() => {
                if started {
                    words.push(std::mem::take(&mut word));
                    started = false;
                }
            }
            None => {
                word.push(c);
                started = true;
            }
        }
    }
    if started {
        words.push(word);
    }
    words
}

#[cfg(test)]
mod tests {
    use super::*;

    fn codes(list: &[&str]) -> Vec<String> {
        list.iter().map(|code| (*code).to_owned()).collect()
    }

    #[test]
    fn the_form_is_four_lines_hashed() {
        // The text hashed is "limit\n0.8\nE0103\nengine check --json"; its SHA-256, by `shasum -a 256`.
        let expected = "sha256:f675c8b16fb4e2013373906b62fcdc6454d1dd8529c8952d37c579f9185d0db5";
        assert_eq!(fingerprint(Kind::Limit, "0.8.1", &codes(&["E0103"]), "engine check . --json"), expected);
    }

    #[test]
    fn it_is_stable_across_machines_folders_patches_and_the_order_of_codes() {
        let one = fingerprint(
            Kind::Bug,
            "0.8.1",
            &codes(&["E0202", "E0201", "E0201"]),
            "/Users/name/bin/engine test \"/Users/name/games/My Town\" --json",
        );
        let two = fingerprint(
            Kind::Bug,
            "0.8.3",
            &codes(&[" E0201", "E0202"]),
            "C:\\Tools\\engine.exe test \"C:\\Users\\username\\My Town\" --json",
        );
        let three = fingerprint(Kind::Bug, "0.8", &codes(&["E0201", "E0202"]), "engine test . --json");
        assert_eq!(one, two);
        assert_eq!(two, three);
        assert!(one.starts_with("sha256:") && one.len() == "sha256:".len() + 64);
    }

    #[test]
    fn what_makes_two_faults_different_makes_two_fingerprints() {
        let base = fingerprint(Kind::Limit, "0.8.1", &codes(&["E0103"]), "engine check . --json");
        for other in [
            fingerprint(Kind::Bug, "0.8.1", &codes(&["E0103"]), "engine check . --json"),
            fingerprint(Kind::Limit, "0.9.0", &codes(&["E0103"]), "engine check . --json"),
            fingerprint(Kind::Limit, "0.8.1", &codes(&["E0104"]), "engine check . --json"),
            fingerprint(Kind::Limit, "0.8.1", &codes(&[]), "engine check . --json"),
            fingerprint(Kind::Limit, "0.8.1", &codes(&["E0103"]), "engine test . --json"),
        ] {
            assert_ne!(base, other);
        }
    }

    #[test]
    fn paths_leave_the_command_and_flags_stay() {
        assert_eq!(without_paths("engine check . --json"), "engine check --json");
        assert_eq!(
            without_paths("/opt/x/engine shot --out /tmp/a.png --frame 3"),
            "engine shot --out --frame 3"
        );
        assert_eq!(without_paths("engine shot --out=/tmp/a.png scenes/a.toml"), "engine shot");
        assert_eq!(without_paths("engine test --filter hamlet ~/game"), "engine test --filter hamlet");
        assert_eq!(without_paths("engine check 'D:/my game' ../x"), "engine check");
        assert_eq!(without_paths("  "), "");
    }
}
