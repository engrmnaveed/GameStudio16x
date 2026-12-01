//! `cargo xtask budgets`: the limits in `budgets.toml` against what was built.
//!
//! It measures the budgets that are files (the built screens, and the bundles of the system it runs on),
//! prints one line for each budget and fails when a number is over its limit. With `--require-bundles` it
//! also fails when something this system should have built is not there; CI passes the flag after
//! building. What only a release builds (the universal macOS download) is measured where it is built and
//! never required. A budget with no limit cannot be over: it is "not set yet", or "watched" when the file
//! says the number is recorded and not limited.
//!
//! The file is read here and not by a TOML library: it holds only `[section]` headers, whole numbers,
//! quoted dates and `watched = true`. Anything else is refused, and so is a section or a key this code
//! does not know, so that a typing mistake cannot switch a budget off.

use std::collections::BTreeMap;
use std::path::Path;

const FILE: &str = "budgets.toml";

/// Where a budget's number comes from.
#[derive(Clone, Copy)]
enum Source {
    /// The bytes of the files under `folder` whose names end with `ending` (every file when it is empty).
    Folder { folder: &'static str, ending: &'static str },
    /// The newest file of `folder` whose name ends with `ending`. Only `system` builds it, and only a
    /// release when `by_release`.
    Bundle { system: &'static str, folder: &'static str, ending: &'static str, by_release: bool },
    /// No file holds it. The app's acceptance run will measure it.
    Run,
}

struct Budget {
    section: &'static str,
    name: &'static str,
    unit: &'static str,
    source: Source,
}

const fn screens(section: &'static str, name: &'static str, ending: &'static str) -> Budget {
    Budget { section, name, unit: "bytes", source: Source::Folder { folder: "app/ui/dist", ending } }
}

const fn download(
    section: &'static str,
    name: &'static str,
    system: &'static str,
    folder: &'static str,
    ending: &'static str,
) -> Budget {
    Budget {
        section,
        name,
        unit: "bytes",
        source: Source::Bundle { system, folder, ending, by_release: false },
    }
}

/// A download that only the release's workflow builds, and only macOS.
const fn released(
    section: &'static str,
    name: &'static str,
    folder: &'static str,
    ending: &'static str,
) -> Budget {
    let source = Source::Bundle { system: "macos", folder, ending, by_release: true };
    Budget { section, name, unit: "bytes", source }
}

const fn run_time(section: &'static str, name: &'static str, unit: &'static str) -> Budget {
    Budget { section, name, unit, source: Source::Run }
}

/// Every budget there is. `budgets.toml` has exactly these sections.
const BUDGETS: &[Budget] = &[
    screens("screens.total", "built screens, all files", ""),
    screens("screens.javascript", "built screens, JavaScript", ".js"),
    download("download.macos_dmg", "download, macOS .dmg", "macos", "target/release/bundle/dmg", ".dmg"),
    released(
        "download.macos_universal_dmg",
        "download, macOS universal .dmg",
        "target/universal-apple-darwin/release/bundle/dmg",
        ".dmg",
    ),
    download(
        "download.windows_nsis",
        "download, Windows installer",
        "windows",
        "target/release/bundle/nsis",
        "-setup.exe",
    ),
    download("download.linux_deb", "download, Linux .deb", "linux", "target/release/bundle/deb", ".deb"),
    download(
        "download.linux_appimage",
        "download, Linux AppImage",
        "linux",
        "target/release/bundle/appimage",
        ".AppImage",
    ),
    run_time("first_window.macos", "first window, macOS", "ms"),
    run_time("first_window.windows", "first window, Windows", "ms"),
    run_time("first_window.linux", "first window, Linux", "ms"),
    run_time("memory_at_rest.macos", "memory at rest, macOS", "MiB"),
    run_time("memory_at_rest.windows", "memory at rest, Windows", "MiB"),
    run_time("memory_at_rest.linux", "memory at rest, Linux", "MiB"),
];

/// What the file says about one budget.
#[derive(Debug, Default)]
struct Entry {
    limit: Option<u64>,
    measured: Option<u64>,
    on: Option<String>,
    watched: bool,
}

struct Report {
    lines: Vec<String>,
    failures: Vec<String>,
}

pub fn run(root: &Path, args: &[String]) -> Result<(), String> {
    let require_bundles = match args {
        [] => false,
        [flag] if flag == "--require-bundles" => true,
        _ => return Err("budgets takes one option: --require-bundles".into()),
    };
    let text = std::fs::read_to_string(root.join(FILE)).map_err(|error| format!("{FILE}: {error}"))?;
    let report = check(root, &parse(&text)?, std::env::consts::OS, require_bundles)?;
    for line in &report.lines {
        println!("budgets: {line}");
    }
    if report.failures.is_empty() {
        println!("xtask: budgets ok");
        Ok(())
    } else {
        Err(format!("budgets failed\n  {}", report.failures.join("\n  ")))
    }
}

fn parse(text: &str) -> Result<BTreeMap<String, Entry>, String> {
    let mut entries: BTreeMap<String, Entry> = BTreeMap::new();
    let mut section: Option<String> = None;
    for (index, line) in text.lines().map(str::trim).enumerate() {
        let wrong = |what: String| format!("{FILE}:{}: {what}", index + 1);
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(header) = line.strip_prefix('[') {
            let name = header
                .split_once(']')
                .filter(|(_, after)| is_comment(after))
                .map(|(name, _)| name)
                .ok_or_else(|| wrong("not a `[section]` line".into()))?;
            if !BUDGETS.iter().any(|budget| budget.section == name) {
                return Err(wrong(format!("there is no budget `{name}`")));
            }
            if entries.insert(name.into(), Entry::default()).is_some() {
                return Err(wrong(format!("`[{name}]` is here twice")));
            }
            section = Some(name.into());
            continue;
        }
        let (key, value) = line
            .split_once('=')
            .map(|(key, value)| (key.trim(), value.trim()))
            .ok_or_else(|| wrong("neither a `[section]` nor `key = value`".into()))?;
        let entry = section
            .as_ref()
            .and_then(|name| entries.get_mut(name))
            .ok_or_else(|| wrong(format!("`{key}` is before the first section")))?;
        let not_a = |what: &str| wrong(format!("`{key}` is not {what}"));
        let twice = match key {
            "limit" => entry.limit.replace(number(value).ok_or_else(|| not_a("a whole number"))?).is_some(),
            "measured" => {
                entry.measured.replace(number(value).ok_or_else(|| not_a("a whole number"))?).is_some()
            }
            "on" => entry.on.replace(quoted(value).ok_or_else(|| not_a("a quoted date"))?).is_some(),
            "watched" => {
                if !value.strip_prefix("true").is_some_and(is_comment) {
                    return Err(not_a("`true`"));
                }
                std::mem::replace(&mut entry.watched, true)
            }
            _ => {
                return Err(wrong(format!(
                    "`{key}` is not a key of a budget (limit, measured, on, watched)"
                )));
            }
        };
        if twice {
            return Err(wrong(format!("`{key}` is here twice")));
        }
    }
    for budget in BUDGETS {
        let name = budget.section;
        let entry = entries.get(name).ok_or_else(|| format!("{FILE}: `[{name}]` is missing"))?;
        if entry.measured.is_some() != entry.on.is_some() {
            return Err(format!("{FILE}: `[{name}]`: `measured` and its date `on` go together"));
        }
        if entry.limit.is_some() && entry.measured.is_none() {
            return Err(format!("{FILE}: `[{name}]`: a limit needs the `measured` number beside it"));
        }
        if entry.watched && (entry.limit.is_some() || entry.measured.is_none()) {
            return Err(format!("{FILE}: `[{name}]`: a watched number is `measured` and has no limit"));
        }
    }
    Ok(entries)
}

/// Nothing, or only a comment.
fn is_comment(rest: &str) -> bool {
    let rest = rest.trim_start();
    rest.is_empty() || rest.starts_with('#')
}

/// A whole number as TOML writes it, `_` between digits, perhaps with a comment after it.
fn number(value: &str) -> Option<u64> {
    let digits = value.split('#').next()?.trim_end();
    let well_formed =
        digits.split('_').all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()));
    if well_formed { digits.replace('_', "").parse().ok() } else { None }
}

/// A string in double quotes, perhaps with a comment after it.
fn quoted(value: &str) -> Option<String> {
    let (inside, after) = value.strip_prefix('"')?.split_once('"')?;
    is_comment(after).then(|| inside.into())
}

/// One line for each budget, as `system` sees them.
fn check(
    root: &Path,
    entries: &BTreeMap<String, Entry>,
    system: &str,
    require_bundles: bool,
) -> Result<Report, String> {
    let mut report = Report { lines: Vec::new(), failures: Vec::new() };
    for budget in BUDGETS {
        let Budget { section, name, unit, source } = budget;
        let entry = entries.get(*section);
        let limit = entry.and_then(|entry| entry.limit);
        let without_limit =
            if entry.is_some_and(|entry| entry.watched) { "watched, not limited" } else { "not set yet" };
        let state = match limit {
            Some(limit) => format!("limit {} {unit}", grouped(limit)),
            None => without_limit.into(),
        };
        let (built, looked_in) = match *source {
            Source::Run => {
                let why = if limit.is_some() { ", not checked: nothing measures it yet" } else { "" };
                report.lines.push(format!("{name}: {state}{why}"));
                continue;
            }
            Source::Bundle { system: builder, .. } if builder != system => {
                let builder = proper(builder);
                report.lines.push(format!("{name}: {state}; not checked here, only {builder} builds it"));
                continue;
            }
            Source::Bundle { folder, ending, .. } => (newest(&root.join(folder), ending), folder),
            Source::Folder { folder, ending } => (total(&root.join(folder), ending), folder),
        };
        let built = built.map_err(|error| format!("{looked_in}: {error}"))?;
        let Some(size) = built else {
            let by_release = matches!(source, Source::Bundle { by_release: true, .. });
            let whose = if by_release { ", which only a release builds" } else { "" };
            report.lines.push(format!("{name}: not built (looked in {looked_in}{whose}); {state}"));
            if require_bundles && !by_release {
                report.failures.push(format!("{section}: not built, and --require-bundles asks for it"));
            }
            continue;
        };
        let measured = format!("{} {unit}", grouped(size));
        report.lines.push(match limit {
            None => format!("{name}: {measured}; {without_limit}"),
            Some(limit) if size <= limit => {
                let left = limit - size;
                format!("{name}: {measured}, {state}: {} left ({})", grouped(left), share(left, limit))
            }
            Some(limit) => {
                let over = size - limit;
                let words = format!("OVER by {} ({})", grouped(over), share(over, limit));
                report.failures.push(format!("{section}: {measured}, {state}: {words}"));
                format!("{name}: {measured}, {state}: {words}")
            }
        });
    }
    Ok(report)
}

/// The bytes of the files under `folder` that end with `ending`; `None` when there is no such file.
fn total(folder: &Path, ending: &str) -> std::io::Result<Option<u64>> {
    if !folder.is_dir() {
        return Ok(None);
    }
    let mut sum = None;
    for item in std::fs::read_dir(folder)? {
        let item = item?;
        let size = if item.file_type()?.is_dir() {
            total(&item.path(), ending)?
        } else if item.file_name().to_string_lossy().ends_with(ending) {
            Some(item.metadata()?.len())
        } else {
            None
        };
        if let Some(size) = size {
            sum = Some(sum.unwrap_or(0) + size);
        }
    }
    Ok(sum)
}

/// The size of the file of `folder` ending with `ending` that was written last: an earlier version's
/// bundle may still lie beside it.
fn newest(folder: &Path, ending: &str) -> std::io::Result<Option<u64>> {
    if !folder.is_dir() {
        return Ok(None);
    }
    let mut found = None;
    for item in std::fs::read_dir(folder)? {
        let item = item?;
        let meta = item.metadata()?;
        if !meta.is_file() || !item.file_name().to_string_lossy().ends_with(ending) {
            continue;
        }
        let this = (meta.modified()?, meta.len());
        if found.is_none_or(|(written, _)| this.0 > written) {
            found = Some(this);
        }
    }
    Ok(found.map(|(_, size)| size))
}

/// A system's name as people write it.
fn proper(system: &str) -> &str {
    match system {
        "macos" => "macOS",
        "windows" => "Windows",
        "linux" => "Linux",
        other => other,
    }
}

/// `1234567` as `1,234,567`.
fn grouped(number: u64) -> String {
    let digits = number.to_string();
    let mut out = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// `part` as a percentage of the limit.
fn share(part: u64, limit: u64) -> String {
    format!("{:.1}%", part as f64 * 100.0 / limit.max(1) as f64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::time::{Duration, SystemTime};

    /// A temporary folder standing for the repository, removed when dropped.
    struct Tree(PathBuf);

    impl Tree {
        fn new(name: &str) -> Tree {
            let folder = std::env::temp_dir().join(format!("gs16x-budgets-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&folder);
            std::fs::create_dir_all(&folder).unwrap();
            Tree(folder)
        }

        fn file(&self, path: &str, bytes: usize) -> std::fs::File {
            let path = self.0.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, vec![b'x'; bytes]).unwrap();
            std::fs::File::options().write(true).open(path).unwrap()
        }
    }

    impl Drop for Tree {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// A budgets file with every section, empty but for the ones given.
    fn file_with(bodies: &[(&str, &str)]) -> String {
        let body = |section| bodies.iter().find(|(name, _)| *name == section).map_or("", |(_, body)| body);
        BUDGETS.iter().map(|b| format!("[{}]\n{}\n", b.section, body(b.section))).collect()
    }

    const SET: &str = "limit = 1_000 # a comment\nmeasured = 900\non = \"2026-12-01\"";

    #[test]
    fn the_repositorys_own_file_is_read() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let entries = parse(&std::fs::read_to_string(root.join(FILE)).unwrap()).unwrap();
        assert!(entries["screens.total"].limit.is_some());
    }

    #[test]
    fn a_typing_mistake_is_refused_and_switches_nothing_off() {
        let good = file_with(&[("screens.total", SET)]);
        assert_eq!(parse(&good).unwrap()["screens.total"].limit, Some(1000));
        for (right, wrong, said) in [
            ("limit =", "limt =", "`limt` is not a key"),
            ("[screens.total]", "[screens.totals]", "there is no budget `screens.totals`"),
            ("[screens.javascript]\n", "", "`[screens.javascript]` is missing"),
            ("[screens.javascript]", "[screens.total]", "is here twice"),
            ("1_000", "1_000_", "`limit` is not a whole number"),
            ("1_000", "1000 bytes", "`limit` is not a whole number"),
            ("measured = 900\n", "limit = 2\n", "`limit` is here twice"),
            ("measured = 900\n", "", "go together"),
            ("measured = 900\non = \"2026-12-01\"", "", "a limit needs"),
            ("\"2026-12-01\"", "2026-12-01", "`on` is not a quoted date"),
            ("limit = 1_000 # a comment", "watched = yes", "`watched` is not `true`"),
            (
                "measured = 900",
                "watched = true\nmeasured = 900",
                "a watched number is `measured` and has no limit",
            ),
        ] {
            let error = parse(&good.replacen(right, wrong, 1)).unwrap_err();
            assert!(error.contains(said), "{wrong:?}: {error}");
        }
    }

    #[test]
    fn over_fails_and_a_missing_bundle_fails_only_when_it_is_required() {
        let tree = Tree::new("check");
        tree.file("app/ui/dist/index.html", 600);
        tree.file("app/ui/dist/assets/index.js", 500);
        let entries = parse(&file_with(&[
            ("screens.total", SET),
            ("screens.javascript", SET),
            ("download.macos_dmg", SET),
            ("download.windows_nsis", SET),
        ]))
        .unwrap();

        let report = check(&tree.0, &entries, "macos", false).unwrap();
        assert_eq!(report.lines.len(), BUDGETS.len());
        assert_eq!(report.failures, ["screens.total: 1,100 bytes, limit 1,000 bytes: OVER by 100 (10.0%)"]);
        assert_eq!(
            report.lines[1],
            "built screens, JavaScript: 500 bytes, limit 1,000 bytes: 500 left (50.0%)"
        );
        assert!(report.lines[2].contains("not built"), "{}", report.lines[2]);
        assert!(report.lines[3].contains("only a release builds"), "{}", report.lines[3]);
        assert!(report.lines[4].contains("only Windows builds it"), "{}", report.lines[4]);
        assert_eq!(report.lines[7], "first window, macOS: not set yet");

        let report = check(&tree.0, &entries, "macos", true).unwrap();
        assert_eq!(report.failures.len(), 2, "{:?}", report.failures);
        assert!(report.failures[1].starts_with("download.macos_dmg: not built"));

        // Linux has two downloads, with no limit here: required all the same, and never over.
        let report = check(&tree.0, &entries, "linux", true).unwrap();
        assert_eq!(report.failures.len(), 3, "{:?}", report.failures);
        tree.file("target/release/bundle/deb/studio.deb", 5000);
        tree.file("target/release/bundle/appimage/studio.AppImage", 5000);
        let watched = "watched = true\nmeasured = 4_000\non = \"2026-12-01\"";
        let kept = parse(&file_with(&[("download.linux_appimage", watched)])).unwrap();
        let linux = check(&tree.0, &kept, "linux", true).unwrap();
        assert_eq!(linux.lines[6], "download, Linux AppImage: 5,000 bytes; watched, not limited");
        assert!(linux.failures.is_empty(), "{:?}", linux.failures);
        let report = check(&tree.0, &entries, "linux", true).unwrap();
        assert_eq!(report.failures.len(), 1, "{:?}", report.failures);
        assert_eq!(report.lines[5], "download, Linux .deb: 5,000 bytes; not set yet");
    }

    #[test]
    fn the_bundle_written_last_is_the_one_measured() {
        let tree = Tree::new("newest");
        let hour_ago = SystemTime::now() - Duration::from_secs(3600);
        tree.file("target/release/bundle/dmg/Studio_0.2.0.dmg", 800);
        tree.file("target/release/bundle/dmg/Studio_0.1.0.dmg", 2000).set_modified(hour_ago).unwrap();
        tree.file("target/release/bundle/dmg/bundle_dmg.sh", 9000);
        let folder = tree.0.join("target/release/bundle/dmg");
        assert_eq!(newest(&folder, ".dmg").unwrap(), Some(800));
    }

    #[test]
    fn numbers_are_grouped_in_threes() {
        for (number, text) in [(0, "0"), (999, "999"), (1000, "1,000"), (3_201_252, "3,201,252")] {
            assert_eq!(grouped(number), text);
        }
    }
}
