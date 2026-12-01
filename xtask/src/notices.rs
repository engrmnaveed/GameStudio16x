//! `cargo xtask notices`: the licences of what the app ships and others wrote, in one file that is
//! bundled into the app (`app/src-tauri/resources/THIRD-PARTY-NOTICES.txt`).
//!
//! It lists the Rust crates linked into the app on any system it is built for, the npm packages in
//! the screens, the two fonts and the few other parts, each with its licence texts. A text is
//! printed once and numbered. `--check`, which the gate runs, fails when the file is not what this
//! would write now, and when an npm package has a licence that `deny.toml` does not allow or does
//! not come from npm's registry (`cargo deny` checks the crates). `--complete` also fails while a
//! text is missing that cannot be read from this machine: use it before a release.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

const FILE: &str = "app/src-tauri/resources/THIRD-PARTY-NOTICES.txt";
const COMMAND: &str = "cargo xtask notices";
const APP: &str = "gamestudio16x";

/// The systems the app is built for: one file ships in every download. `deny.toml` names the same.
const SYSTEMS: [&str; 4] =
    ["aarch64-apple-darwin", "x86_64-apple-darwin", "x86_64-pc-windows-msvc", "x86_64-unknown-linux-gnu"];

/// The npm packages that are fonts, listed as fonts, and the one licence only they may have.
const FONTS: [(&str, &str); 2] =
    [("@fontsource-variable/inter", "Inter"), ("@fontsource/ibm-plex-mono", "IBM Plex Mono")];
const FONT_LICENCE: &str = "OFL-1.1";

/// The tools that build the screens and leave small pieces of their own code in them.
const BUILDERS: [&str; 2] = ["vite", "rolldown"];

/// Microsoft's licence for the WebView2 loader, which the crate that links it does not carry. It
/// is put here from Microsoft's own package, as it is.
const LOADER_TEXT: &str = "xtask/licences/microsoft-webview2-loader.txt";
const LOADER_CRATE: &str = "webview2-com-sys";

/// One thing the app ships: its name, what it declares, where it is from, and its texts.
struct Part {
    name: String,
    licence: String,
    from: String,
    texts: Vec<String>,
    /// A line said under the entry, when something about it needs saying.
    note: Option<String>,
}

pub fn run(root: &Path, args: &[String]) -> Result<(), String> {
    let (mut check, mut complete) = (false, false);
    for arg in args {
        match arg.as_str() {
            "--check" => check = true,
            "--complete" => complete = true,
            other => return Err(format!("notices: unknown argument `{other}`")),
        }
    }
    let allowed = allowed_licences(root)?;
    let (crates, loader) = crates(root)?;
    let (packages, fonts) = packages(root, &allowed)?;
    let mut others = builders(root)?;
    let loader_missing = loader.as_ref().is_some_and(|part| part.texts.is_empty());
    others.extend(loader);
    others.push(standard_library(root)?);

    let made = write_out(&[
        ("Rust crates linked into the app", &crates),
        ("Packages in the screens", &packages),
        ("Fonts", &fonts),
        ("Other parts", &others),
    ]);
    let path = root.join(FILE);
    if check {
        let kept = std::fs::read_to_string(&path).unwrap_or_default().replace("\r\n", "\n");
        if kept != made {
            return Err(format!(
                "{FILE} is not what the app ships now (run `{COMMAND}`):\n{}",
                differences(&kept, &made)
            ));
        }
        println!("xtask: notices are current ({} crates, {} packages)", crates.len(), packages.len());
    } else {
        std::fs::write(&path, &made).map_err(|error| format!("{FILE}: {error}"))?;
        println!(
            "xtask: wrote {FILE}: {} crates, {} packages, {} bytes",
            crates.len(),
            packages.len(),
            made.len()
        );
    }
    if loader_missing {
        let words = format!(
            "{LOADER_TEXT} is missing: the WebView2 loader's licence is not in the notices yet. \
             Save the LICENSE.txt of Microsoft's package Microsoft.Web.WebView2 there, then run `{COMMAND}`."
        );
        if complete {
            return Err(words);
        }
        println!("xtask: warning: {words}");
    }
    Ok(())
}

/// The licences `deny.toml` allows: the quoted names of the list `allow` under `[licenses]`.
fn allowed_licences(root: &Path) -> Result<BTreeSet<String>, String> {
    let text = read(&root.join("deny.toml"))?;
    let after = text.split_once("[licenses]").and_then(|(_, rest)| rest.split_once("allow = ["));
    let list = after.and_then(|(_, rest)| rest.split_once("\n]")).map(|(list, _)| list);
    let list = list.ok_or("deny.toml has no `allow = [` list under [licenses]")?;
    let names: BTreeSet<String> = list
        .lines()
        .filter_map(|line| line.trim().strip_prefix('"')?.split_once('"').map(|(name, _)| name.to_owned()))
        .collect();
    Ok(names)
}

/// Is an expression such as `(MIT OR Apache-2.0) AND Unicode-3.0` or `Apache-2.0 OR MIT` met by
/// the allowed licences? Every `AND` part must have one allowed choice.
fn is_allowed(expression: &str, allowed: &BTreeSet<String>) -> bool {
    expression.split(" AND ").all(|part| {
        part.trim_matches(['(', ')', ' '])
            .split(" OR ")
            .any(|choice| allowed.contains(choice.trim_matches(['(', ')', ' '])))
    })
}

/// The registry crates linked into the app on any system, and the WebView2 loader if it is among
/// what they link.
fn crates(root: &Path) -> Result<(Vec<Part>, Option<Part>), String> {
    let mut linked: BTreeMap<(String, String), Value> = BTreeMap::new();
    for system in SYSTEMS {
        let output = Command::new("cargo")
            .args(["metadata", "--format-version", "1", "--locked", "--filter-platform", system])
            .current_dir(root)
            .output()
            .map_err(|error| format!("could not start `cargo metadata`: {error}"))?;
        if !output.status.success() {
            return Err(format!(
                "`cargo metadata` failed for {system}:\n{}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }
        let metadata: Value =
            serde_json::from_slice(&output.stdout).map_err(|error| format!("cargo metadata: {error}"))?;
        let packages: BTreeMap<&str, &Value> = list(&metadata["packages"])
            .filter_map(|package| Some((package["id"].as_str()?, package)))
            .collect();
        let nodes: BTreeMap<&str, &Value> = list(&metadata["resolve"]["nodes"])
            .filter_map(|node| Some((node["id"].as_str()?, node)))
            .collect();
        let app = packages.iter().find(|(_, package)| package["name"] == APP).map(|(id, _)| *id);
        let mut waiting = vec![app.ok_or("cargo metadata names no app")?];
        let mut seen = BTreeSet::new();
        while let Some(id) = waiting.pop() {
            if !seen.insert(id) {
                continue;
            }
            // A dependency with no kind is a normal one: what is built into the app. What only
            // builds it or tests it is not shipped.
            for dependency in list(&nodes[id]["deps"]) {
                if list(&dependency["dep_kinds"]).any(|kind| kind["kind"].is_null()) {
                    waiting.extend(dependency["pkg"].as_str());
                }
            }
        }
        for id in seen {
            let package = packages[id];
            if !package["source"].is_null() {
                linked.insert((word(&package["name"]), word(&package["version"])), package.clone());
            }
        }
    }

    let mut parts = Vec::new();
    let mut loader = None;
    for ((name, version), package) in &linked {
        let manifest = PathBuf::from(word(&package["manifest_path"]));
        let folder = manifest.parent().ok_or("a manifest has no folder")?;
        let licence = word(&package["license"]);
        let mut files = licence_files(folder)?;
        if let Some(named) = package["license_file"].as_str() {
            files.insert(folder.join(named));
        }
        let mut texts = files.iter().map(|file| tidy_file(file)).collect::<Result<Vec<_>, _>>()?;
        let from = package["repository"]
            .as_str()
            .map_or_else(|| format!("https://crates.io/crates/{name}/{version}"), str::to_owned);
        let mut notes = Vec::new();
        if texts.is_empty() {
            let (chosen, file) = standard_text(name, &licence)?;
            let authors: Vec<&str> = list(&package["authors"]).filter_map(Value::as_str).collect();
            let authors = if authors.is_empty() { "its authors".to_owned() } else { authors.join(", ") };
            notes.push(format!(
                "Its package holds no licence file. Copyright belongs to {authors}. The standard text of {chosen} is given."
            ));
            texts.push(tidy_file(&root.join("xtask/licences").join(file))?);
        }
        if licence.contains("MPL-2.0") {
            notes.push(format!("Its source: https://crates.io/crates/{name}/{version}"));
        }
        if name == LOADER_CRATE {
            loader = Some(webview2_loader(root, folder)?);
        }
        parts.push(Part {
            name: format!("{name} {version}"),
            licence,
            from,
            texts,
            note: (!notes.is_empty()).then(|| notes.join(" ")),
        });
    }
    Ok((parts, loader))
}

/// The standard text for a crate that carries none: of the licences it offers, the first of these.
fn standard_text(name: &str, expression: &str) -> Result<(&'static str, &'static str), String> {
    let choices = [("Apache-2.0", "Apache-2.0.txt"), ("MIT", "MIT.txt"), ("MPL-2.0", "MPL-2.0.txt")];
    if !expression.contains(" AND ") {
        if let Some(found) = choices.iter().find(|(licence, _)| expression.contains(licence)) {
            return Ok(*found);
        }
        // The one crate of this licence without its file is by the authors of the crate whose file this is.
        if expression == "BSD-3-Clause" && name == "alloc-stdlib" {
            return Ok(("BSD-3-Clause", "BSD-3-Clause-dropbox.txt"));
        }
    }
    Err(format!("{name} holds no licence file and `{expression}` has no standard text in xtask/licences/"))
}

/// Microsoft's loader, which `webview2-com-sys` carries as a library and links into the Windows app.
fn webview2_loader(root: &Path, folder: &Path) -> Result<Part, String> {
    // The crate says which SDK it took the library from, in its changelog; the newest comes first.
    let changelog = read(&folder.join("CHANGELOG.md")).unwrap_or_default();
    let version = changelog
        .lines()
        .find_map(|line| line.split_once("WebView2 SDK to ").map(|(_, rest)| rest.trim().to_owned()))
        .unwrap_or_else(|| "(version not said)".to_owned());
    let text = root.join(LOADER_TEXT);
    let texts = if text.is_file() { vec![tidy_file(&text)?] } else { Vec::new() };
    let licence_page = "https://www.nuget.org/packages/Microsoft.Web.WebView2";
    Ok(Part {
        name: format!("Microsoft Edge WebView2 loader, SDK {version}"),
        licence: "Microsoft's licence for the WebView2 SDK".to_owned(),
        from: licence_page.to_owned(),
        note: Some(if texts.is_empty() {
            format!("Linked into the app on Windows. Its text is not in this file yet: see {licence_page}")
        } else {
            "Linked into the app on Windows.".to_owned()
        }),
        texts,
    })
}

fn standard_library(root: &Path) -> Result<Part, String> {
    Ok(Part {
        name: "The Rust standard library".to_owned(),
        licence: "MIT OR Apache-2.0".to_owned(),
        from: "https://github.com/rust-lang/rust".to_owned(),
        texts: vec![tidy_file(&root.join("xtask/licences/Apache-2.0.txt"))?],
        note: Some("Linked into the app. Copyright belongs to The Rust Project Developers.".to_owned()),
    })
}

/// The npm packages the screens ship (their dependencies, not the tools'), the fonts apart.
fn packages(root: &Path, allowed: &BTreeSet<String>) -> Result<(Vec<Part>, Vec<Part>), String> {
    let screens = root.join("app/ui");
    let manifest = json(&screens.join("package.json"))?;
    let lock = json(&screens.join("package-lock.json"))?;
    let mut waiting: Vec<String> = keys(&manifest["dependencies"]);
    let mut seen = BTreeSet::new();
    while let Some(name) = waiting.pop() {
        if !seen.insert(name.clone()) {
            continue;
        }
        let entry = &lock["packages"][format!("node_modules/{name}")];
        if entry.is_null() {
            return Err(format!("app/ui/package-lock.json has no entry for {name}"));
        }
        waiting.extend(keys(&entry["dependencies"]));
        let optional = &entry["peerDependenciesMeta"];
        waiting.extend(
            keys(&entry["peerDependencies"]).into_iter().filter(|peer| optional[peer]["optional"] != true),
        );
    }

    let (mut packages, mut fonts) = (Vec::new(), Vec::new());
    let mut refused = Vec::new();
    for name in &seen {
        let entry = &lock["packages"][format!("node_modules/{name}")];
        let (licence, version) = (word(&entry["license"]), word(&entry["version"]));
        let font = FONTS.iter().find(|(package, _)| package == name);
        if !(is_allowed(&licence, allowed) || (font.is_some() && licence == FONT_LICENCE)) {
            refused.push(format!("  {name} {version}: the licence `{licence}` is not allowed (deny.toml)"));
        }
        let resolved = word(&entry["resolved"]);
        if !resolved.starts_with("https://registry.npmjs.org/") {
            refused.push(format!("  {name} {version}: it does not come from npm's registry: {resolved}"));
        }
        let folder = screens.join("node_modules").join(name);
        let texts =
            licence_files(&folder)?.iter().map(|file| tidy_file(file)).collect::<Result<Vec<_>, _>>()?;
        if texts.is_empty() {
            return Err(format!("{name} holds no licence file (run `npm ci` in app/ui)"));
        }
        let from = format!("https://www.npmjs.com/package/{name}/v/{version}");
        match font {
            Some((_, face)) => fonts.push(Part {
                name: format!("{face} ({name} {version})"),
                licence,
                from,
                texts,
                note: None,
            }),
            None => {
                packages.push(Part { name: format!("{name} {version}"), licence, from, texts, note: None })
            }
        }
    }
    if !refused.is_empty() {
        return Err(format!("these packages of the screens are not allowed:\n{}", refused.join("\n")));
    }
    Ok((packages, fonts))
}

/// The licences of the tools whose helpers are in the built screens. Vite's file goes on with the
/// licences of what Vite itself bundles, which the screens do not hold: only its own is taken.
fn builders(root: &Path) -> Result<Vec<Part>, String> {
    let screens = root.join("app/ui");
    let lock = json(&screens.join("package-lock.json"))?;
    BUILDERS
        .iter()
        .map(|name| {
            let folder = screens.join("node_modules").join(name);
            let mut texts = Vec::new();
            for file in licence_files(&folder)? {
                let whole = tidy_file(&file)?;
                texts
                    .push(tidy(whole.split("# Licenses of bundled dependencies").next().unwrap_or_default()));
            }
            if texts.is_empty() {
                return Err(format!("{name} holds no licence file (run `npm ci` in app/ui)"));
            }
            let entry = &lock["packages"][format!("node_modules/{name}")];
            let version = word(&entry["version"]);
            Ok(Part {
                name: format!("{name} {version}"),
                licence: word(&entry["license"]),
                from: format!("https://www.npmjs.com/package/{name}/v/{version}"),
                texts,
                note: Some("Builds the screens; small helpers of its own are part of them.".to_owned()),
            })
        })
        .collect()
}

/// The licence files at the top of a package's folder.
fn licence_files(folder: &Path) -> Result<BTreeSet<PathBuf>, String> {
    let entries = std::fs::read_dir(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    let mut found = BTreeSet::new();
    for entry in entries {
        let entry = entry.map_err(|error| error.to_string())?;
        let name = entry.file_name().to_string_lossy().to_uppercase();
        let is_licence = ["LICENSE", "LICENCE", "COPYING", "COPYRIGHT", "NOTICE", "UNLICENSE", "OFL"]
            .iter()
            .any(|start| name.starts_with(start));
        if is_licence && entry.path().is_file() {
            found.insert(entry.path());
        }
    }
    Ok(found)
}

/// A text with `\n` line ends, no space at a line's end and no empty line at either end, so that
/// the file comes out the same on every system.
fn tidy(text: &str) -> String {
    let lines: Vec<&str> = text.lines().map(str::trim_end).collect();
    let from = lines.iter().position(|line| !line.is_empty()).unwrap_or(0);
    let to = lines.iter().rposition(|line| !line.is_empty()).map_or(0, |last| last + 1);
    lines[from.min(to)..to].join("\n")
}

fn tidy_file(file: &Path) -> Result<String, String> {
    let bytes = std::fs::read(file).map_err(|error| format!("{}: {error}", file.display()))?;
    Ok(tidy(String::from_utf8_lossy(&bytes).trim_start_matches('\u{feff}')))
}

/// The file's words: what is shipped, section by section, then each licence text once.
fn write_out(sections: &[(&str, &Vec<Part>)]) -> String {
    let mut out = String::from(
        "Third-party notices of GameStudio16x\n\
         ====================================\n\n\
         GameStudio16x is licensed under Apache-2.0; its own licence is in the file LICENSE of its\n\
         source. The app also contains the work of others. This file lists it, with the licences it\n\
         is under. The numbers in brackets name the licence texts at the end.\n\n\
         This file is made by `cargo xtask notices`. Do not edit it.\n",
    );
    let mut texts: Vec<&str> = Vec::new();
    // Two texts of the same words are one text, however they are spaced and wrapped.
    let mut words: Vec<String> = Vec::new();
    let mut used: Vec<Vec<&str>> = Vec::new();
    for (title, parts) in sections {
        out.push_str(&format!("\n\n{title} ({})\n{}\n", parts.len(), "-".repeat(title.len() + 6)));
        for part in parts.iter() {
            let numbers: Vec<String> = part
                .texts
                .iter()
                .map(|text| {
                    let its_words = text.split_whitespace().collect::<Vec<_>>().join(" ");
                    let at = words.iter().position(|known| *known == its_words).unwrap_or_else(|| {
                        texts.push(text);
                        words.push(its_words);
                        used.push(Vec::new());
                        texts.len() - 1
                    });
                    used[at].push(&part.name);
                    format!("[{}]", at + 1)
                })
                .collect();
            out.push_str(&format!(
                "\n{}\n  {}  {}\n  {}\n",
                part.name,
                part.licence,
                numbers.join(" "),
                part.from
            ));
            if let Some(note) = &part.note {
                out.push_str(&format!("  {note}\n"));
            }
        }
    }
    out.push_str("\n\nLicence texts\n-------------\n");
    for (at, text) in texts.iter().enumerate() {
        let mut names = used[at].clone();
        names.dedup();
        out.push_str(&format!(
            "\n{}\n[{}] {}\n{}\n\n{text}\n",
            "=".repeat(78),
            at + 1,
            names.join(", "),
            "=".repeat(78)
        ));
    }
    out
}

/// The entries one file has and the other has not, to say what changed.
fn differences(kept: &str, made: &str) -> String {
    let entries = |text: &str| -> BTreeSet<String> {
        let lines: Vec<&str> = text.split("\nLicence texts\n").next().unwrap_or_default().lines().collect();
        lines
            .windows(3)
            .filter(|three| three[0].is_empty() && !three[1].is_empty() && three[2].starts_with("  "))
            .map(|three| three[1].to_owned())
            .collect()
    };
    let (before, after) = (entries(kept), entries(made));
    let mut lines: Vec<String> = after.difference(&before).map(|name| format!("  new: {name}")).collect();
    lines.extend(before.difference(&after).map(|name| format!("  gone: {name}")));
    if lines.is_empty() {
        lines.push("  the same packages, but a text or a line of the file differs".to_owned());
    }
    lines.truncate(12);
    lines.join("\n")
}

fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))
}

fn json(path: &Path) -> Result<Value, String> {
    serde_json::from_str(&read(path)?).map_err(|error| format!("{}: {error}", path.display()))
}

fn list(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

fn keys(value: &Value) -> Vec<String> {
    value.as_object().map(|object| object.keys().cloned().collect()).unwrap_or_default()
}

fn word(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(list: &[&str]) -> BTreeSet<String> {
        list.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn an_expression_is_allowed_when_every_part_has_an_allowed_choice() {
        let allowed = names(&["MIT", "Unicode-3.0"]);
        assert!(is_allowed("MIT", &allowed));
        assert!(is_allowed("Apache-2.0 OR MIT", &allowed));
        assert!(is_allowed("(MIT OR Apache-2.0) AND Unicode-3.0", &allowed));
        assert!(!is_allowed("GPL-3.0", &allowed));
        assert!(!is_allowed("MIT AND GPL-3.0", &allowed));
        assert!(!is_allowed("", &allowed));
    }

    #[test]
    fn deny_toml_names_the_licences_allowed_and_the_systems_built_for() {
        let root = crate::root();
        let allowed = allowed_licences(&root).unwrap();
        assert!(allowed.contains("MIT") && allowed.contains("Apache-2.0"), "{allowed:?}");
        assert!(
            !allowed.iter().any(|name| name.starts_with("GPL") || name.starts_with("AGPL")),
            "{allowed:?}"
        );
        let deny = read(&root.join("deny.toml")).unwrap();
        for system in SYSTEMS {
            assert!(deny.contains(&format!("\"{system}\"")), "deny.toml does not name {system}");
        }
    }

    #[test]
    fn a_text_written_two_ways_is_one_text_and_is_printed_once() {
        assert_eq!(tidy("\r\n  A licence.  \r\nSecond line.\r\n\r\n"), "  A licence.\nSecond line.");
        let part = |name: &str, text: &str| Part {
            name: name.to_owned(),
            licence: "MIT".to_owned(),
            from: "somewhere".to_owned(),
            texts: vec![tidy(text)],
            note: None,
        };
        let parts =
            vec![part("a 1", "The same.\n"), part("b 2", "  The\r\nsame.\r\n"), part("c 3", "Other.")];
        let made = write_out(&[("Crates", &parts)]);
        assert_eq!(made.matches("\nThe same.\n").count(), 1);
        assert!(!made.contains("\nsame."), "{made}");
        assert!(made.contains("[1] a 1, b 2\n"), "{made}");
        assert!(made.contains("[2] c 3\n"), "{made}");
        assert_eq!(
            differences(&write_out(&[("Crates", &vec![part("a 1", "Same.")])]), &made),
            "  new: b 2\n  new: c 3"
        );
    }

    #[test]
    fn a_crate_without_a_licence_file_gets_a_standard_text_or_stops_the_run() {
        assert_eq!(standard_text("a", "Zlib OR Apache-2.0 OR MIT").unwrap().0, "Apache-2.0");
        assert_eq!(standard_text("a", "MIT").unwrap().0, "MIT");
        assert_eq!(standard_text("alloc-stdlib", "BSD-3-Clause").unwrap().0, "BSD-3-Clause");
        assert!(standard_text("a", "BSD-3-Clause").is_err());
        assert!(standard_text("a", "MIT AND Unicode-3.0").is_err());
    }
}
