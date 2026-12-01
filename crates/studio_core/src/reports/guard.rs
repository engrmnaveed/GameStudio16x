//! What must never be in a report, checked by code before the producer sees the text.
//!
//! The handover's list: a path of the user's machine; a user name; the name of the user's game,
//! unless they typed it into the report themselves; a file of the user's game that the small
//! project does not need; a key, a token or anything from the system's keychain. The check also
//! refuses an e-mail address. A real name or a postal address is not recognised by code: the
//! producer reads the exact text before anything leaves, and that is the last guard.
//!
//! Every finding stops the report. A finding that is wrong (a game called `test`, a word that
//! happens to be the user's name) is told with its line, so the text can be changed; nothing is
//! sent with a finding in it.

use std::collections::HashSet;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::files::fnv1a;

/// How many lines in a row, the same as in a file of the game, make "a file of the game".
pub const RUN: usize = 6;

/// At most this many findings of one kind are listed; the report is stopped by the first.
const SHOWN_PER_KIND: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LeakKind {
    Path,
    UserName,
    GameName,
    GameFile,
    Secret,
    Address,
}

impl LeakKind {
    pub fn words(self) -> &'static str {
        match self {
            LeakKind::Path => "a path of this computer",
            LeakKind::UserName => "this computer's user name",
            LeakKind::GameName => "the name of your game, which you did not type into the report",
            LeakKind::GameFile => "lines copied from your game's files",
            LeakKind::Secret => "something that looks like a key or a token",
            LeakKind::Address => "an e-mail address",
        }
    }
}

/// One thing found in a report that must not leave the machine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Leak {
    pub kind: LeakKind,
    /// The line of the report's body, from 1.
    pub line: u32,
    /// What it is, in words.
    pub what: String,
    /// The part of the line, shortened; a key shows only its first characters.
    pub shown: String,
}

/// What this machine and this project hold that a report must not carry.
#[derive(Debug, Clone, Default)]
pub struct Private {
    /// Folders whose names must not leave: the home folder, the project's folder.
    places: Vec<String>,
    /// The user's names on this machine, as words.
    user_names: Vec<Vec<String>>,
    /// The game's names: its own and its folder's, as words.
    game_names: Vec<Vec<String>>,
    /// Runs of `RUN` lines of the game's files, hashed, less those of the way's starter project.
    game_runs: HashSet<u64>,
    /// Everything the producer typed into the report, as words.
    typed: String,
}

impl Private {
    /// This machine's home folder and user names, from the process's environment.
    pub fn this_machine() -> Private {
        let mut private = Private::default();
        let home =
            ["HOME", "USERPROFILE"].iter().find_map(|name| std::env::var_os(name).filter(|v| !v.is_empty()));
        if let Some(home) = home {
            let home = Path::new(&home);
            private = private.place(home);
            if let Some(name) = home.file_name() {
                private = private.user_name(&name.to_string_lossy());
            }
        }
        for variable in ["USER", "USERNAME", "LOGNAME"] {
            if let Some(name) = std::env::var_os(variable) {
                private = private.user_name(&name.to_string_lossy());
            }
        }
        private
    }

    /// A folder whose name must not leave, written either way round.
    pub fn place(mut self, folder: &Path) -> Private {
        let text = folder.to_string_lossy().to_lowercase();
        if text.len() > 3 {
            for form in [text.replace('\\', "/"), text.replace('/', "\\")] {
                if !self.places.contains(&form) {
                    self.places.push(form);
                }
            }
        }
        self
    }

    pub fn user_name(mut self, name: &str) -> Private {
        let words = words(name);
        if words.concat().chars().count() >= 3 && !self.user_names.contains(&words) {
            self.user_names.push(words);
        }
        self
    }

    pub fn game_name(mut self, name: &str) -> Private {
        let words = words(name);
        if words.concat().chars().count() >= 3 && !self.game_names.contains(&words) {
            self.game_names.push(words);
        }
        self
    }

    /// The text of a file of the game. Its runs of lines must not be in the report.
    pub fn game_file(mut self, text: &str) -> Private {
        self.game_runs.extend(runs(text));
        self
    }

    /// The text of a file every new project starts with. Its runs of lines are anybody's.
    pub fn common_file(mut self, text: &str) -> Private {
        for run in runs(text) {
            self.game_runs.remove(&run);
        }
        self
    }

    /// Text the producer typed into the report: the name of the game is allowed when it is in here.
    pub fn typed(mut self, text: &str) -> Private {
        self.typed.push(' ');
        self.typed.push_str(&words(text).join(" "));
        self.typed.push(' ');
        self
    }
}

/// Every finding in `body`, in the order of its lines.
pub fn screen(body: &str, private: &Private) -> Vec<Leak> {
    let mut found = Vec::new();
    let lines: Vec<&str> = body.lines().collect();
    for (index, line) in lines.iter().enumerate() {
        let number = (index + 1) as u32;
        let mut add = |kind: LeakKind, shown: String| {
            found.push(Leak { kind, line: number, what: kind.words().into(), shown: shorten(&shown) });
        };
        for shown in paths(line, private) {
            add(LeakKind::Path, shown);
        }
        let normal = format!(" {} ", words(line).join(" "));
        for name in &private.user_names {
            if normal.contains(&format!(" {} ", name.join(" "))) {
                add(LeakKind::UserName, name.join(" "));
            }
        }
        for name in &private.game_names {
            let wanted = format!(" {} ", name.join(" "));
            if normal.contains(&wanted) && !private.typed.contains(&wanted) {
                add(LeakKind::GameName, name.join(" "));
            }
        }
        for shown in secrets(line) {
            add(LeakKind::Secret, shown);
        }
        for shown in addresses(line) {
            add(LeakKind::Address, shown);
        }
    }
    found.extend(copied(&lines, &private.game_runs));
    found.sort_by_key(|leak| (leak.line, leak.kind));
    let mut per_kind = std::collections::BTreeMap::<LeakKind, usize>::new();
    found.retain(|leak| {
        let count = per_kind.entry(leak.kind).or_default();
        *count += 1;
        *count <= SHOWN_PER_KIND
    });
    found
}

/// Lower-case words of letters and digits.
fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect()
}

fn shorten(text: &str) -> String {
    let text = text.trim();
    if text.chars().count() > 60 {
        format!("{}…", text.chars().take(59).collect::<String>())
    } else {
        text.into()
    }
}

/// The runs of `RUN` non-blank lines of a text, each hashed.
fn runs(text: &str) -> Vec<u64> {
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|line| !line.is_empty()).collect();
    lines.windows(RUN).map(|run| fnv1a(run.join("\n").as_bytes())).collect()
}

/// Runs of the body's lines that are runs of a file of the game. Each stretch is told once, at
/// its first line.
fn copied(lines: &[&str], game_runs: &HashSet<u64>) -> Vec<Leak> {
    if game_runs.is_empty() {
        return Vec::new();
    }
    let kept: Vec<(usize, &str)> = lines
        .iter()
        .enumerate()
        .map(|(index, line)| (index, line.trim()))
        .filter(|(_, line)| !line.is_empty())
        .collect();
    let mut found = Vec::new();
    let mut last_hit: Option<usize> = None;
    for (at, run) in kept.windows(RUN).enumerate() {
        let text = run.iter().map(|(_, line)| *line).collect::<Vec<_>>().join("\n");
        if game_runs.contains(&fnv1a(text.as_bytes())) {
            if last_hit.is_none_or(|last| at > last + RUN) {
                let (index, line) = run[0];
                found.push(Leak {
                    kind: LeakKind::GameFile,
                    line: (index + 1) as u32,
                    what: LeakKind::GameFile.words().into(),
                    shown: shorten(line),
                });
            }
            last_hit = Some(at);
        }
    }
    found
}

/// Absolute paths, a home folder written `~`, and the places of this machine named in `private`.
fn paths(line: &str, private: &Private) -> Vec<String> {
    let mut found = Vec::new();
    let lower = line.to_lowercase();
    for place in &private.places {
        if lower.contains(place.as_str()) {
            found.push(place.clone());
        }
    }
    let chars: Vec<char> = line.chars().collect();
    let starts_word =
        |at: usize| at == 0 || !(chars[at - 1].is_alphanumeric() || "._-~/\\".contains(chars[at - 1]));
    let segment_then = |from: usize, separator: char| {
        let mut end = from;
        while end < chars.len() && (chars[end].is_alphanumeric() || "._@- ".contains(chars[end])) {
            if chars[end] == ' ' && (end + 1 >= chars.len() || chars[end + 1] == ' ') {
                break;
            }
            end += 1;
        }
        end > from && end < chars.len() && chars[end] == separator
    };
    let token = |from: usize| -> String {
        chars[from..].iter().take_while(|c| !c.is_whitespace() && !"\"'`)]>,".contains(**c)).collect()
    };
    for at in 0..chars.len() {
        let c = chars[at];
        // `/a/…`, but not the `//` of an address (`https://`).
        let unix = c == '/'
            && starts_word(at)
            && !(at > 0 && chars[at - 1] == ':' && chars.get(at + 1) == Some(&'/'))
            && segment_then(at + 1, '/');
        // `~/…` and `~\…`.
        let home = c == '~' && starts_word(at) && matches!(chars.get(at + 1), Some('/' | '\\'));
        // `C:\…` and `C:/…`, but not the `s:/` of `https:/`.
        let drive = c.is_ascii_alphabetic()
            && starts_word(at)
            && chars.get(at + 1) == Some(&':')
            && matches!(chars.get(at + 2), Some('\\' | '/'))
            && chars.get(at + 3) != Some(&'/');
        // `\\server\share`.
        let share =
            c == '\\' && starts_word(at) && chars.get(at + 1) == Some(&'\\') && segment_then(at + 2, '\\');
        if unix || home || drive || share {
            found.push(token(at));
        }
    }
    // An address of a file.
    if let Some(at) = lower.find("file:/") {
        found.push(line[at..].chars().take_while(|c| !c.is_whitespace()).collect());
    }
    // A home folder anywhere, even inside another word or an address.
    for root in ["/users/", "/home/", "\\users\\"] {
        for (at, _) in lower.match_indices(root) {
            let rest = &lower[at + root.len()..];
            if rest.chars().next().is_some_and(char::is_alphanumeric)
                && !found.iter().any(|f| f.to_lowercase().contains(root))
            {
                found.push(line[at..].chars().take_while(|c| !c.is_whitespace()).collect());
            }
        }
    }
    found
}

/// Keys and tokens: the prefixes the large services give theirs, private keys, signed tokens, a
/// secret given a value, and a long run of mixed letters and digits that reads like noise.
fn secrets(line: &str) -> Vec<String> {
    const PREFIXES: [(&str, usize); 18] = [
        ("ghp_", 20),
        ("gho_", 20),
        ("ghu_", 20),
        ("ghs_", 20),
        ("ghr_", 20),
        ("github_pat_", 20),
        ("glpat-", 20),
        ("xoxb-", 15),
        ("xoxp-", 15),
        ("xoxa-", 15),
        ("xoxs-", 15),
        ("sk-", 20),
        ("sk_live_", 16),
        ("rk_live_", 16),
        ("AKIA", 16),
        ("ASIA", 16),
        ("AIza", 30),
        ("npm_", 30),
    ];
    let mut found = Vec::new();
    let mask = |token: &str| format!("{}…", token.chars().take(4).collect::<String>());
    for token in line.split(|c: char| !(c.is_ascii_alphanumeric() || "_-.+/".contains(c))) {
        let bare = token.trim_matches('.');
        for (prefix, rest) in PREFIXES {
            if bare.starts_with(prefix) && bare.len() >= prefix.len() + rest {
                found.push(mask(bare));
            }
        }
        // A signed token: three parts of base64, the first starting `eyJ`.
        let parts: Vec<&str> = bare.split('.').collect();
        if bare.starts_with("eyJ") && parts.len() == 3 && parts.iter().all(|part| part.len() >= 8) {
            found.push(mask(bare));
        }
        for run in bare.split(['.', '/']) {
            if looks_random(run) {
                found.push(mask(run));
            }
        }
    }
    if line.contains("-----BEGIN ") && (line.contains("PRIVATE KEY") || line.contains("OPENSSH")) {
        found.push("-----BEGIN …".into());
    }
    let lower = line.to_lowercase();
    for name in [
        "password",
        "passwd",
        "secret",
        "token",
        "api_key",
        "apikey",
        "api-key",
        "access_key",
        "private_key",
        "authorization",
        "bearer",
    ] {
        for (at, _) in lower.match_indices(name) {
            let rest = lower[at + name.len()..].trim_start_matches(|c: char| c.is_alphanumeric() || c == '_');
            let rest = rest.trim_start_matches([' ', '"', '\'']);
            let Some(value) = rest.strip_prefix(['=', ':']).or_else(|| (name == "bearer").then_some(rest))
            else {
                continue;
            };
            let value: String = value
                .trim_start_matches([' ', '"', '\''])
                .chars()
                .take_while(|c| !c.is_whitespace() && !"\"'".contains(*c))
                .collect();
            if value.chars().count() >= 8 {
                found.push(format!("{name} = {}", mask(&value)));
            }
        }
    }
    found.dedup();
    found
}

/// 32 characters or more, upper and lower case letters and digits mixed, and as varied as noise.
fn looks_random(run: &str) -> bool {
    if run.len() < 32 || !run.chars().all(|c| c.is_ascii_alphanumeric() || "_-+=".contains(c)) {
        return false;
    }
    let (upper, lower, digit) = (
        run.chars().any(|c| c.is_ascii_uppercase()),
        run.chars().any(|c| c.is_ascii_lowercase()),
        run.chars().any(|c| c.is_ascii_digit()),
    );
    if !(upper && lower && digit) {
        return false;
    }
    let mut counts = std::collections::HashMap::<char, f64>::new();
    for c in run.chars() {
        *counts.entry(c).or_default() += 1.0;
    }
    let length = run.chars().count() as f64;
    let entropy: f64 = counts.values().map(|count| -(count / length) * (count / length).log2()).sum();
    entropy >= 4.2
}

fn addresses(line: &str) -> Vec<String> {
    let mut found = Vec::new();
    for (at, _) in line.match_indices('@') {
        let local: String = line[..at]
            .chars()
            .rev()
            .take_while(|c| c.is_ascii_alphanumeric() || "._%+-".contains(*c))
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        let domain: String =
            line[at + 1..].chars().take_while(|c| c.is_ascii_alphanumeric() || ".-".contains(*c)).collect();
        let domain = domain.trim_end_matches('.');
        let top = domain.rsplit('.').next().unwrap_or("");
        if !local.is_empty()
            && domain.contains('.')
            && top.len() >= 2
            && top.chars().all(|c| c.is_ascii_alphabetic())
        {
            found.push(format!("{local}@{domain}"));
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(body: &str, private: &Private) -> Vec<LeakKind> {
        screen(body, private).into_iter().map(|leak| leak.kind).collect()
    }

    fn clean(body: &str, private: &Private) {
        let found = screen(body, private);
        assert!(found.is_empty(), "{body:?} → {found:?}");
    }

    /// The paths gate of the repository refuses a real home folder in a file, so the hostile
    /// paths here are built from parts.
    fn home_of(user: &str) -> String {
        format!("/{}/{user}", "Users")
    }

    #[test]
    fn a_report_of_plain_words_and_engine_output_passes() {
        let private =
            Private::default().user_name("ana").game_name("River Town").place(Path::new("/srv/ana/games"));
        clean(
            "```toml report\nkind = \"limit\"\ncommand = \"engine test . --json\"\nfingerprint = \"sha256:6f1c00a0b1c2d3e4f5a6b7c8d9e0f1a2b3c4d5e6f7a8b9c0d1e2f3a4b5c6d7e8\"\nstate_hash = \"7641be113609588e\"\n```\n\
             ```toml file=scenes/main.toml\npos = [3, 4]\ndoc = \"Step on the plate.\"\n```\n\
             See https://github.com/someone/engine/issues/123 and docs/guide.md, 1/2 of the time.",
            &private,
        );
    }

    #[test]
    fn every_form_of_an_absolute_path_is_found() {
        let private = Private::default();
        for line in [
            format!("file = \"{}/games/x.toml\"", home_of("name")),
            "ran in /tmp/build/x".to_owned(),
            "at /var/folders/xy/T/abc".to_owned(),
            "see ~/games/town".to_owned(),
            "see ~\\games\\town".to_owned(),
            "path = 'C:\\Games\\Town\\game.toml'".to_owned(),
            "path = \"D:/games/town\"".to_owned(),
            "(\\\\server\\share\\town)".to_owned(),
            "file:///opt/games/x".to_owned(),
            format!("joined{}/name/x", "/Users"),
        ] {
            assert!(kinds(&line, &private).contains(&LeakKind::Path), "{line}");
        }
    }

    #[test]
    fn this_machines_folders_are_found_inside_other_text_and_either_way_round() {
        let project = Path::new("/srv/work/secret-game");
        let private = Private::default().place(project);
        assert_eq!(kinds("the folder srv/work/secret-game/x", &private), Vec::<LeakKind>::new());
        assert!(kinds("at=/srv/work/secret-game/scenes", &private).contains(&LeakKind::Path));
        assert!(kinds("at \\SRV\\Work\\secret-game\\scenes", &private).contains(&LeakKind::Path));
    }

    #[test]
    fn the_user_name_is_found_as_a_word_in_any_case() {
        let private = Private::default().user_name("muhammad").user_name("al");
        assert_eq!(kinds("made by Muhammad on a Sunday", &private), [LeakKind::UserName]);
        assert_eq!(kinds("muhammad_test = 1", &private), [LeakKind::UserName]);
        // Too short to tell from a word, and not a whole word.
        clean("al is all; muhammadan", &private);
    }

    #[test]
    fn the_games_name_is_found_unless_the_producer_typed_it() {
        let private = Private::default().game_name("river-town").game_name("river_town");
        assert_eq!(kinds("[project]\nname = \"River Town\"", &private), [LeakKind::GameName]);
        assert_eq!(kinds("a river and a town", &private), Vec::<LeakKind>::new());
        let typed = private.clone().typed("My game River Town needs this.");
        clean("[project]\nname = \"river_town\"", &typed);
    }

    #[test]
    fn lines_copied_from_the_game_are_found_and_the_starters_are_not() {
        let game = "[scene]\nname = \"Valley of Secrets\"\n\n[[entity]]\nname = \"boss\"\nprefab = \"dragon\"\npos = [9, 9]\nhp = 4000\nloot = \"crown\"\n";
        let starter = "[display]\nwidth = 640\nheight = 480\nbackground = \"#1d2330\"\n[sim]\ntick_rate = 60\nseed = 1\n";
        let private = Private::default().game_file(game).game_file(starter).common_file(starter);
        let copied = format!("```toml file=scenes/a.toml\n{game}```");
        let found = screen(&copied, &private);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!((found[0].kind, found[0].line), (LeakKind::GameFile, 2));
        clean(&format!("```toml file=project.toml\n{starter}```"), &private);
        // Five lines in a row are not a file.
        clean("[[entity]]\nname = \"boss\"\nprefab = \"dragon\"\npos = [9, 9]\nhp = 4000\n", &private);
    }

    #[test]
    fn keys_and_tokens_are_found_and_shown_only_by_their_start() {
        let private = Private::default();
        for line in [
            "token = ghp_0123456789abcdefABCDEF0123456789abcd",
            "key: github_pat_11ABCDEFG0123456789_abcdefghijklmnopqrstuvwxyz",
            "ANTHROPIC_API_KEY=sk-ant-api03-abcdefghijklmnopqrstuvwxyz0123456789",
            "aws = AKIAIOSFODNN7EXAMPLE",
            "slack xoxb-123456789012-abcdefghijkl",
            "auth: eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.dozjgNryP4J3jVmNHl0w5N_XgL0n3I9PlFUP0THsR8U",
            "-----BEGIN OPENSSH PRIVATE KEY-----",
            "password = \"hunter2hunter2\"",
            "Authorization: Bearer abcdefgh12345678",
            "blob = \"q8Zr3VnX0pLk7TbW2yHc9MfJ4dGs6AeUo1iQ5wRx\"",
        ] {
            let found = screen(line, &private);
            assert!(found.iter().any(|leak| leak.kind == LeakKind::Secret), "{line} → {found:?}");
            for leak in found.iter().filter(|leak| leak.kind == LeakKind::Secret) {
                assert!(leak.shown.chars().count() < 30, "{line}: shows {}", leak.shown);
                assert!(!line.contains(leak.shown.trim_end_matches('…')) || leak.shown.len() <= 24);
            }
        }
        // A fingerprint, a state hash, a long name and a short value are not secrets.
        clean(
            "fingerprint = \"sha256:e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855\"",
            &private,
        );
        clean("name = \"Step_on_the_plate_to_open_the_door_2\"\ntoken = 5\nskill = sk-learn", &private);
    }

    #[test]
    fn an_email_address_is_found() {
        let private = Private::default();
        assert_eq!(kinds("contact: pat.lee+games@example.co.uk", &private), [LeakKind::Address]);
        clean("engine#123 and @mention and a@b", &private);
    }

    #[test]
    fn a_hostile_report_is_stopped_on_every_line_that_leaks() {
        let private = Private::default()
            .user_name("ana")
            .place(Path::new("/srv/ana"))
            .game_name("Moon Base")
            .game_file("a = 1\nb = 2\nc = 3\nd = 4\ne = 5\nf = 6\n");
        let body = format!(
            "title = \"Moon Base crashes\"\nran by ana at {}/ana/moon\nkey = sk-proj-abcdefghij0123456789KLMNOP\n\
             a = 1\nb = 2\nc = 3\nd = 4\ne = 5\nf = 6\nmail ana@example.org\n",
            "/home"
        );
        let found = screen(&body, &private);
        let kinds: HashSet<LeakKind> = found.iter().map(|leak| leak.kind).collect();
        assert_eq!(
            kinds,
            HashSet::from([
                LeakKind::GameName,
                LeakKind::UserName,
                LeakKind::Path,
                LeakKind::Secret,
                LeakKind::GameFile,
                LeakKind::Address
            ]),
            "{found:?}"
        );
        assert!(found.iter().all(|leak| leak.line >= 1 && leak.line <= 10));
    }

    #[test]
    fn this_machine_gives_its_home_and_user_name() {
        let private = Private::this_machine();
        if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
            let line = format!("at {}/x", home.to_string_lossy());
            assert!(kinds(&line, &private).contains(&LeakKind::Path));
        }
    }
}
