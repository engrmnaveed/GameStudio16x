//! Versions as an agent's command prints them, and the versions the studio knows.
//!
//! An agent's flags and stream change between versions. The studio reads the
//! version the installed command prints and refuses one it does not know, with
//! one line that says what was found and what is known.

use std::fmt;

/// `major.minor.patch`. Anything after the patch (`-beta`, `+build`) is not compared.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub u64, pub u64, pub u64);

impl Version {
    /// The first `a.b.c` among the words of a line, such as `2.1.330 (Claude Code)` or
    /// `codex-cli 0.162.1`. A word may start with `v`.
    pub fn find(line: &str) -> Option<Version> {
        line.split(|c: char| c.is_whitespace() || matches!(c, '(' | ')' | ',' | ';')).find_map(|word| {
            let word = word.strip_prefix('v').unwrap_or(word);
            let core = word.split(['-', '+']).next()?;
            let mut parts = core.split('.');
            let number = |part: Option<&str>| -> Option<u64> {
                let part = part?;
                if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
                    return None;
                }
                part.parse().ok()
            };
            let version = Version(number(parts.next())?, number(parts.next())?, number(parts.next())?);
            parts.next().is_none().then_some(version)
        })
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

/// The versions of one agent the studio knows: from `from`, up to and not including `below`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Known {
    pub from: Version,
    pub below: Version,
}

impl Known {
    pub fn contains(&self, version: Version) -> bool {
        self.from <= version && version < self.below
    }

    /// "2.1.268 and later 2.1 versions", "0.162.0 and later 0.x versions".
    pub fn words(&self) -> String {
        let Version(major, minor, _) = self.from;
        if self.below == Version(major, minor + 1, 0) {
            format!("{} and later {major}.{minor} versions", self.from)
        } else if self.below == Version(major + 1, 0, 0) {
            format!("{} and later {major}.x versions", self.from)
        } else {
            format!("{} up to, not including, {}", self.from, self.below)
        }
    }
}

/// The version in what `<agent> --version` printed, if the studio knows it; else one clear line.
pub fn check(agent: &str, printed: &str, known: Known) -> Result<Version, String> {
    let line = printed.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or("");
    let Some(version) = Version::find(line) else {
        let shown: String = line.chars().take(80).collect();
        return Err(if shown.is_empty() {
            format!("{agent} printed no version. The studio knows {agent} {}.", known.words())
        } else {
            format!(
                "{agent} printed `{shown}` as its version, which the studio cannot read. The studio knows {agent} {}.",
                known.words()
            )
        });
    };
    if known.contains(version) {
        Ok(version)
    } else {
        Err(format!("{agent} {version} is installed. The studio knows {agent} {}.", known.words()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLAUDE: Known = Known { from: Version(2, 1, 268), below: Version(2, 2, 0) };
    const CODEX: Known = Known { from: Version(0, 162, 0), below: Version(1, 0, 0) };

    #[test]
    fn a_version_is_found_among_the_words_of_a_line() {
        for (line, version) in [
            ("2.1.330 (Claude Code)", Version(2, 1, 330)),
            ("codex-cli 0.162.1", Version(0, 162, 1)),
            ("v2.1.300", Version(2, 1, 300)),
            ("Claude Code 2.1.330-beta.2", Version(2, 1, 330)),
            ("codex-cli 0.170.0+abc", Version(0, 170, 0)),
        ] {
            assert_eq!(Version::find(line), Some(version), "{line}");
        }
        for line in ["", "Claude Code", "2.1", "2.1.x", "1.2.3.4", "version: two"] {
            assert_eq!(Version::find(line), None, "{line}");
        }
    }

    #[test]
    fn a_known_version_passes() {
        assert_eq!(check("Claude Code", "2.1.330 (Claude Code)\n", CLAUDE), Ok(Version(2, 1, 330)));
        assert_eq!(check("Claude Code", "2.1.268 (Claude Code)", CLAUDE), Ok(Version(2, 1, 268)));
        assert_eq!(check("Codex", "codex-cli 0.162.1", CODEX), Ok(Version(0, 162, 1)));
        assert_eq!(check("Codex", "\n  codex-cli 0.199.4\n", CODEX), Ok(Version(0, 199, 4)));
    }

    #[test]
    fn an_unknown_version_is_refused_with_what_was_found_and_what_is_known() {
        assert_eq!(
            check("Claude Code", "2.2.0 (Claude Code)", CLAUDE),
            Err("Claude Code 2.2.0 is installed. The studio knows Claude Code 2.1.268 and later 2.1 versions.".into())
        );
        assert_eq!(
            check("Claude Code", "2.1.267 (Claude Code)", CLAUDE),
            Err("Claude Code 2.1.267 is installed. The studio knows Claude Code 2.1.268 and later 2.1 versions.".into())
        );
        assert_eq!(
            check("Codex", "codex-cli 1.0.0", CODEX),
            Err("Codex 1.0.0 is installed. The studio knows Codex 0.162.0 and later 0.x versions.".into())
        );
        assert_eq!(
            check("Codex", "codex-cli 0.98.0", CODEX),
            Err("Codex 0.98.0 is installed. The studio knows Codex 0.162.0 and later 0.x versions.".into())
        );
    }

    #[test]
    fn a_line_that_is_not_a_version_is_refused_and_shown() {
        assert_eq!(
            check("Codex", "error: unknown flag --version", CODEX),
            Err("Codex printed `error: unknown flag --version` as its version, which the studio cannot read. The studio knows Codex 0.162.0 and later 0.x versions.".into())
        );
        assert_eq!(
            check("Claude Code", "  \n", CLAUDE),
            Err("Claude Code printed no version. The studio knows Claude Code 2.1.268 and later 2.1 versions.".into())
        );
    }

    #[test]
    fn known_ranges_are_said_in_words() {
        let odd = Known { from: Version(1, 2, 3), below: Version(1, 5, 0) };
        assert_eq!(odd.words(), "1.2.3 up to, not including, 1.5.0");
    }
}
