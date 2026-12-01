//! The release: what the workflow of a tag (`.github/workflows/release.yml`) makes of what it built.
//! Each step is a command, so that it can be run and tested without GitHub. docs/releasing.md says when.
//!
//! - `release version [--tag TAG | --set VERSION]`: print the workspace's version; with a release's tag,
//!   fail when the tag disagrees with it or the changelog has no section for it; or write another version,
//!   for a dry run that tries it.
//! - `release app --system SYSTEM --bundles FOLDER --out FOLDER`: take the built download of a system,
//!   and for macOS also zip the app, for the install script.
//! - `release engine --system SYSTEM --engine FOLDER --commit SHA --out FOLDER`: pack a built engine.
//! - `release install-script --out FOLDER`: the macOS install script, with this version in it.
//! - `release guide --out FOLDER`: the built guide's PDF, and its HTML as a zip.
//! - `release notes --files FOLDER --out FILE [--tagged]`: the text of the release.
//! - `release check FOLDER`: every file has a checksum that matches; print the sizes.
//!
//! Every file a person downloads gets a `.sha256` beside it, in the form `shasum -a 256 -c` reads.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use sha2::{Digest, Sha256};

/// The workspace's version, which this program was built with.
const VERSION: &str = env!("CARGO_PKG_VERSION");
/// The start of the name of every file of the studio's own.
const STUDIO: &str = "gamestudio16x";
/// The start of the name of an engine's archive.
const ENGINE: &str = "rwgpuengine";

/// A system the studio is released for, and where the bundler leaves its download.
struct App {
    system: &'static str,
    folder: &'static str,
    ends: &'static str,
    extension: &'static str,
}

const APPS: &[App] = &[
    App { system: "macos-universal", folder: "dmg", ends: ".dmg", extension: "dmg" },
    App { system: "windows-x86_64", folder: "nsis", ends: "-setup.exe", extension: "exe" },
    App { system: "linux-x86_64", folder: "deb", ends: ".deb", extension: "deb" },
];

pub fn run(root: &Path, args: &[String]) -> Result<(), String> {
    let rest = args.get(1..).unwrap_or_default();
    match args.first().map(String::as_str) {
        Some("version") => version(root, rest),
        Some("app") => {
            let options = options(rest, &["--system", "--bundles", "--out"], &[])?;
            let (bundles, out) = (root.join(&options["--bundles"]), root.join(&options["--out"]));
            app(root, &bundles, &options["--system"], &out)
        }
        Some("engine") => {
            let options = options(rest, &["--system", "--engine", "--commit", "--out"], &[])?;
            engine(
                root,
                &root.join(&options["--engine"]),
                &options["--system"],
                &options["--commit"],
                &root.join(&options["--out"]),
            )
        }
        Some("install-script") => {
            let options = options(rest, &["--out"], &[])?;
            install_script(root, VERSION, &root.join(&options["--out"]))
        }
        Some("guide") => {
            let options = options(rest, &["--out"], &[])?;
            guide(root, &root.join(&options["--out"]))
        }
        Some("notes") => {
            let options = options(rest, &["--files", "--out"], &["--tagged"])?;
            let changelog = read(&root.join("CHANGELOG.md"))?;
            let template = read(&root.join("packaging/notes.md"))?;
            let files = names(&root.join(&options["--files"]))?;
            let text = notes(VERSION, &changelog, &template, &files, options.contains_key("--tagged"))?;
            write(&root.join(&options["--out"]), text.as_bytes())
        }
        Some("check") => match rest {
            [folder] => check(&root.join(folder)),
            _ => Err("release check takes one folder".into()),
        },
        _ => Err("release takes version, app, engine, install-script, guide, notes or check".into()),
    }
}

/// `--name value` for each of `wanted`, all of them needed, and each of `flags` when given.
fn options(args: &[String], wanted: &[&str], flags: &[&str]) -> Result<BTreeMap<String, String>, String> {
    let mut found = BTreeMap::new();
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        if flags.contains(&arg.as_str()) {
            found.insert(arg.clone(), String::new());
        } else if wanted.contains(&arg.as_str()) {
            let value = rest.next().ok_or_else(|| format!("{arg} needs a value"))?;
            found.insert(arg.clone(), value.clone());
        } else {
            return Err(format!("unknown argument `{arg}`"));
        }
    }
    match wanted.iter().find(|name| !found.contains_key(**name)) {
        Some(missing) => Err(format!("{missing} is needed")),
        None => Ok(found),
    }
}

fn version(root: &Path, args: &[String]) -> Result<(), String> {
    match args {
        [] => println!("{VERSION}"),
        [flag, tag] if flag == "--tag" => {
            tag_matches(tag, VERSION)?;
            if section(&read(&root.join("CHANGELOG.md"))?, VERSION).is_none() {
                return Err(format!("CHANGELOG.md has no section `## {VERSION}` with text in it"));
            }
            println!("{VERSION}");
        }
        [flag, other] if flag == "--set" => {
            let manifest = root.join("Cargo.toml");
            let text = with_version(&read(&manifest)?, other)?;
            write(&manifest, text.as_bytes())?;
            println!("{other}");
        }
        _ => return Err("release version takes nothing, `--tag TAG` or `--set VERSION`".into()),
    }
    Ok(())
}

/// A release's tag is `v` and the workspace's version, nothing else.
fn tag_matches(tag: &str, version: &str) -> Result<(), String> {
    if tag.strip_prefix('v') == Some(version) {
        Ok(())
    } else {
        Err(format!(
            "the tag `{tag}` and the workspace's version `{version}` disagree: a release's tag is `v{version}`"
        ))
    }
}

/// `Cargo.toml` with the version of `[workspace.package]` replaced.
fn with_version(manifest: &str, version: &str) -> Result<String, String> {
    let well_formed = !version.is_empty()
        && version.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+'));
    if !well_formed {
        return Err(format!("`{version}` is not a version"));
    }
    let mut section = "";
    let mut replaced = false;
    let mut text = String::new();
    for line in manifest.lines() {
        if line.starts_with('[') {
            section = line.trim();
        }
        if section == "[workspace.package]" && line.starts_with("version = ") {
            text.push_str(&format!("version = \"{version}\"\n"));
            replaced = true;
        } else {
            text.push_str(line);
            text.push('\n');
        }
    }
    if replaced { Ok(text) } else { Err("Cargo.toml has no version under [workspace.package]".into()) }
}

fn app(root: &Path, bundles: &Path, system: &str, out: &Path) -> Result<(), String> {
    let app = APPS
        .iter()
        .find(|app| app.system == system)
        .ok_or_else(|| format!("no download is made for `{system}`"))?;
    let folder = bundles.join(app.folder);
    let found: Vec<String> = names(&folder)?.into_iter().filter(|name| name.ends_with(app.ends)).collect();
    let [one] = found.as_slice() else {
        return Err(format!(
            "{} holds {} files ending in {}; one is needed: {found:?}",
            folder.display(),
            found.len(),
            app.ends
        ));
    };
    let name = format!("{STUDIO}-{VERSION}-{system}.{}", app.extension);
    make_folder(out)?;
    std::fs::copy(folder.join(one), out.join(&name)).map_err(|error| format!("{name}: {error}"))?;
    checksum(out, &name)?;
    if system.starts_with("macos") {
        zip_app(root, &bundles.join("macos/GameStudio16x.app"), system, out)?;
    }
    Ok(())
}

/// The Mac app with its licence beside it, zipped for the install script. The disk image asks a person to
/// agree to the licence when it is opened, which a script must not answer for them.
fn zip_app(root: &Path, app: &Path, system: &str, out: &Path) -> Result<(), String> {
    let name = format!("{STUDIO}-{VERSION}-{system}.zip");
    let stage = out.join(format!(".{STUDIO}-{system}"));
    let _ = std::fs::remove_dir_all(&stage);
    make_folder(&stage)?;
    // `ditto` keeps the app's signature whole, with its symbolic links and extended attributes.
    succeed(Command::new("ditto").arg(app).arg(stage.join("GameStudio16x.app")), "copying the app")?;
    std::fs::copy(root.join("LICENSE"), stage.join("LICENSE"))
        .map_err(|error| format!("LICENSE: {error}"))?;
    let archive = std::path::absolute(out.join(&name)).map_err(|error| format!("{name}: {error}"))?;
    let _ = std::fs::remove_file(&archive);
    let mut zip = Command::new("ditto");
    zip.args(["-c", "-k", "--norsrc"]).arg(&stage).arg(&archive);
    succeed(&mut zip, "zipping the app")?;
    std::fs::remove_dir_all(&stage).map_err(|error| format!("{}: {error}", stage.display()))?;
    checksum(out, &name)
}

/// The engine's program, its web module and its web player, its licence and a note, as one archive.
fn engine(root: &Path, engine: &Path, system: &str, commit: &str, out: &Path) -> Result<(), String> {
    let built = engine.join("target/release");
    let program = built.join(format!("rwgpu{}", std::env::consts::EXE_SUFFIX));
    let version = engine_version(&program)?;
    let short = commit.get(..7).ok_or_else(|| format!("`{commit}` is not a commit"))?;
    let folder = format!("{ENGINE}-{version}-{short}-{system}");
    make_folder(out)?;
    let stage = out.join(format!(".{folder}"));
    let inside = stage.join(&folder);
    let _ = std::fs::remove_dir_all(&stage);
    make_folder(&inside.join("web-player"))?;
    let copy = |from: PathBuf, to: PathBuf| {
        std::fs::copy(&from, &to).map(|_| ()).map_err(|error| format!("{}: {error}", from.display()))
    };
    let program_name = program.file_name().ok_or("the engine's program has no name")?;
    copy(program.clone(), inside.join(program_name))?;
    // Beside the program, where it looks for them.
    copy(built.join("rwgpuengine_web.wasm"), inside.join("rwgpuengine_web.wasm"))?;
    for file in names(&built.join("web-player"))? {
        copy(built.join("web-player").join(&file), inside.join("web-player").join(&file))?;
    }
    copy(engine.join("LICENSE"), inside.join("LICENSE"))?;
    let readme = read(&root.join("packaging/engine-readme.md"))?
        .replace("{engine_version}", &version)
        .replace("{commit}", commit)
        .replace("{system}", system)
        .replace("{studio_version}", VERSION);
    write(&inside.join("README.md"), readme.as_bytes())?;

    let windows = system.starts_with("windows");
    let name = format!("{folder}.{}", if windows { "zip" } else { "tar.gz" });
    let archive = std::path::absolute(out.join(&name)).map_err(|error| format!("{name}: {error}"))?;
    let _ = std::fs::remove_file(&archive);
    let mut pack = if windows {
        let mut pack = Command::new("7z");
        pack.arg("a").arg("-tzip").arg(&archive).arg(&folder);
        pack
    } else {
        let mut pack = Command::new("tar");
        // macOS would add a `._` file beside each file that has extended attributes.
        pack.env("COPYFILE_DISABLE", "1").arg("-czf").arg(&archive).arg(&folder);
        pack
    };
    succeed(pack.current_dir(&stage), "packing the engine")?;
    std::fs::remove_dir_all(&stage).map_err(|error| format!("{}: {error}", stage.display()))?;
    checksum(out, &name)
}

/// What the engine says its version is, read from its JSON in the one layout this repository reads.
fn engine_version(program: &Path) -> Result<String, String> {
    let output = Command::new(program)
        .args(["version", "--json"])
        .output()
        .map_err(|error| format!("{}: {error}", program.display()))?;
    let answer: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|error| format!("the engine's answer to `version` is not JSON: {error}"))?;
    match (answer["format"].as_u64(), answer["version"].as_str()) {
        (Some(2), Some(version)) => Ok(version.to_owned()),
        (format, _) => Err(format!("the engine answered `version` in a layout not known here: {format:?}")),
    }
}

fn install_script(root: &Path, version: &str, out: &Path) -> Result<(), String> {
    let text = stamped(&read(&root.join("packaging/install.sh"))?, version)?;
    make_folder(out)?;
    let path = out.join("install.sh");
    write(&path, text.as_bytes())?;
    checksum(out, "install.sh")
}

/// The install script with the release's version where it says `@VERSION@`.
fn stamped(script: &str, version: &str) -> Result<String, String> {
    const PLACE: &str = "RELEASE=@VERSION@\n";
    if script.matches(PLACE).count() != 1 {
        return Err(format!("packaging/install.sh must have the line `{}` once", PLACE.trim()));
    }
    Ok(script.replace(PLACE, &format!("RELEASE={version}\n")))
}

fn guide(root: &Path, out: &Path) -> Result<(), String> {
    let built = root.join("target/guide");
    make_folder(out)?;
    let pdf = format!("{STUDIO}-{VERSION}-guide.pdf");
    std::fs::copy(built.join("GameStudio16x-guide.pdf"), out.join(&pdf))
        .map_err(|error| format!("the guide's PDF (cargo xtask guide build makes it): {error}"))?;
    checksum(out, &pdf)?;
    let zip = format!("{STUDIO}-{VERSION}-guide-html.zip");
    let archive = std::path::absolute(out.join(&zip)).map_err(|error| format!("{zip}: {error}"))?;
    let _ = std::fs::remove_file(&archive);
    succeed(
        Command::new("zip").arg("-q").arg(&archive).arg("index.html").current_dir(&built),
        "zipping the guide's HTML",
    )?;
    checksum(out, &zip)
}

/// The section of the changelog under `## version` (or `## [version]`), without its heading.
fn section(changelog: &str, version: &str) -> Option<String> {
    let mut lines = changelog.lines();
    lines.by_ref().find(|line| {
        let Some(title) = line.strip_prefix("## ") else { return false };
        let title = title.strip_prefix('[').unwrap_or(title);
        title
            .strip_prefix(version)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(' ') || rest.starts_with(']'))
    })?;
    let body: Vec<&str> = lines.take_while(|line| !line.starts_with("## ")).collect();
    Some(body.join("\n").trim().to_owned()).filter(|body| !body.is_empty())
}

/// The release's text: the changelog's section for this version, then the fixed part, which names the
/// files that are really there.
fn notes(
    version: &str,
    changelog: &str,
    template: &str,
    files: &[String],
    tagged: bool,
) -> Result<String, String> {
    let changes = match section(changelog, version) {
        Some(changes) => changes,
        None if !tagged => format!(
            "*A dry run: CHANGELOG.md has no section for {version} yet, so this is what it holds as \
             unreleased.*\n\n{}",
            section(changelog, "Unreleased").ok_or("CHANGELOG.md has no `## Unreleased` section")?
        ),
        None => return Err(format!("CHANGELOG.md has no section `## {version}` with text in it")),
    };
    let one = |system: &str, extension: &str| {
        let name = format!("{STUDIO}-{version}-{system}.{extension}");
        files.contains(&name).then_some(name.clone()).ok_or(format!("the file {name} is missing"))
    };
    let engines: Vec<&String> =
        files.iter().filter(|name| name.starts_with(ENGINE) && !name.ends_with(".sha256")).collect();
    let mut fixed = String::new();
    let mut keep = true;
    for line in template.lines() {
        match line {
            "<!-- with the engine -->" => keep = !engines.is_empty(),
            "<!-- without the engine -->" => keep = engines.is_empty(),
            "<!-- end -->" => keep = true,
            _ if keep => {
                fixed.push_str(line);
                fixed.push('\n');
            }
            _ => {}
        }
    }
    let engine_list: String = engines.iter().map(|name| format!("- `{name}`\n")).collect();
    let fixed = fixed
        .replace("{version}", version)
        .replace("{macos}", &one(APPS[0].system, APPS[0].extension)?)
        .replace("{macos_zip}", &one(APPS[0].system, "zip")?)
        .replace("{windows}", &one(APPS[1].system, APPS[1].extension)?)
        .replace("{linux}", &one(APPS[2].system, APPS[2].extension)?)
        .replace("{engines}\n", &engine_list);
    Ok(format!("{}\n\n{}", at_the_tag(&changes, version), fixed.trim_start()))
}

/// A link of the changelog to a file of the repository, as it reads in a release: there a relative link
/// leads nowhere, so it points at the file at the release's tag.
fn at_the_tag(text: &str, version: &str) -> String {
    let base = format!("https://github.com/engrmnaveed/GameStudio16x/blob/v{version}/");
    let mut parts = text.split("](");
    let mut result = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let target = part.split(')').next().unwrap_or_default();
        let relative = !target.contains("://") && !target.starts_with('#') && !target.starts_with("mailto:");
        result.push_str("](");
        if relative {
            result.push_str(&base);
        }
        result.push_str(part);
    }
    result
}

/// Write `name.sha256` beside `name`.
fn checksum(folder: &Path, name: &str) -> Result<(), String> {
    let line = checksum_line(&digest(&folder.join(name))?, name);
    write(&folder.join(format!("{name}.sha256")), line.as_bytes())?;
    println!("xtask: {name}");
    Ok(())
}

fn checksum_line(digest: &str, name: &str) -> String {
    format!("{digest}  {name}\n")
}

fn digest(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect())
}

/// Every file of the folder has a checksum beside it that matches, and every checksum has its file.
fn check(folder: &Path) -> Result<(), String> {
    let all = names(folder)?;
    let mut wrong = Vec::new();
    let mut sizes = Vec::new();
    for name in &all {
        if let Some(of) = name.strip_suffix(".sha256") {
            if !all.iter().any(|other| other == of) {
                wrong.push(format!("{name}: there is no {of}"));
            }
            continue;
        }
        let size = std::fs::metadata(folder.join(name)).map_err(|error| format!("{name}: {error}"))?.len();
        sizes.push((name, size));
        let said = std::fs::read_to_string(folder.join(format!("{name}.sha256")));
        match said {
            Ok(said) if said == checksum_line(&digest(&folder.join(name))?, name) => {}
            Ok(_) => wrong.push(format!("{name}: its checksum does not match")),
            Err(_) => wrong.push(format!("{name}: it has no checksum")),
        }
    }
    println!("| file | bytes |\n| --- | ---: |");
    for (name, size) in &sizes {
        println!("| {name} | {size} |");
    }
    if sizes.is_empty() {
        wrong.push("there is no file".into());
    }
    if wrong.is_empty() { Ok(()) } else { Err(wrong.join("\n")) }
}

/// The names of the files (not folders) in `folder`, in order.
fn names(folder: &Path) -> Result<Vec<String>, String> {
    let entries = std::fs::read_dir(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    let mut names = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| format!("{}: {error}", folder.display()))?;
        if entry.file_type().is_ok_and(|kind| kind.is_file()) {
            names.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
    names.sort();
    Ok(names)
}

fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    std::fs::write(path, bytes).map_err(|error| format!("{}: {error}", path.display()))
}

fn make_folder(folder: &Path) -> Result<(), String> {
    std::fs::create_dir_all(folder).map_err(|error| format!("{}: {error}", folder.display()))
}

fn succeed(command: &mut Command, what: &str) -> Result<(), String> {
    let status = command.status().map_err(|error| format!("{what}: {error}"))?;
    if status.success() { Ok(()) } else { Err(format!("{what} failed")) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHANGELOG: &str = "# Changelog\n\n## Unreleased\n\nNext.\n\n## [0.2.0] - 2026-12-09\n\nFinal.\n\n\
                             ## 0.2.0-beta.1\n\nFirst offered.\n\n### Added\n\n- A thing.\n\n## 0.1.0\n\nOld.\n";

    #[test]
    fn a_tag_must_be_v_and_the_version() {
        assert!(tag_matches("v0.2.0-beta.1", "0.2.0-beta.1").is_ok());
        for tag in ["v0.2.0", "0.2.0-beta.1", "v0.2.0-beta.2", "vv0.2.0-beta.1", ""] {
            let refused = tag_matches(tag, "0.2.0-beta.1").unwrap_err();
            assert!(refused.contains("`v0.2.0-beta.1`"), "{refused}");
        }
    }

    #[test]
    fn only_the_workspace_version_is_rewritten() {
        let manifest = "[workspace.package]\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\nversion = \"1\"\n";
        let new = with_version(manifest, "0.2.0-beta.1").unwrap();
        assert_eq!(new, manifest.replace("\"0.1.0\"", "\"0.2.0-beta.1\""));
        assert!(with_version(manifest, "0.2.0\"\nx = \"1").is_err());
        assert!(with_version("[package]\nversion = \"1\"\n", "2").is_err());
    }

    #[test]
    fn the_changelog_section_is_the_one_of_exactly_that_version() {
        assert_eq!(section(CHANGELOG, "0.2.0-beta.1").unwrap(), "First offered.\n\n### Added\n\n- A thing.");
        assert_eq!(section(CHANGELOG, "0.2.0").unwrap(), "Final.");
        assert_eq!(section(CHANGELOG, "Unreleased").unwrap(), "Next.");
        assert_eq!(section(CHANGELOG, "0.2"), None);
        assert_eq!(section("## 1.0.0\n\n## 0.9.0\n\nx\n", "1.0.0"), None);
    }

    fn files(version: &str, engine: bool) -> Vec<String> {
        let ends = ["macos-universal.dmg", "windows-x86_64.exe", "linux-x86_64.deb", "macos-universal.zip"];
        let mut files: Vec<String> =
            ends.iter().map(|end| format!("gamestudio16x-{version}-{end}")).collect();
        if engine {
            files.push("rwgpuengine-0.1.0-a9a9524-linux-x86_64.tar.gz".into());
            files.push("rwgpuengine-0.1.0-a9a9524-linux-x86_64.tar.gz.sha256".into());
        }
        files
    }

    #[test]
    fn the_notes_are_the_changes_and_then_the_fixed_part() {
        let template = "## Downloads of {version}\n{macos} {windows} {linux}\n<!-- with the engine -->\n\
                        Engines:\n{engines}\n<!-- end -->\n<!-- without the engine -->\nBuild one.\n<!-- end -->\n";
        let text = notes("0.2.0-beta.1", CHANGELOG, template, &files("0.2.0-beta.1", true), true).unwrap();
        assert!(text.starts_with("First offered.\n"), "{text}");
        assert!(
            text.contains("## Downloads of 0.2.0-beta.1\ngamestudio16x-0.2.0-beta.1-macos-universal.dmg ")
        );
        assert!(text.contains("Engines:\n- `rwgpuengine-0.1.0-a9a9524-linux-x86_64.tar.gz`\n"), "{text}");
        assert!(!text.contains("Build one.") && !text.contains("<!--") && !text.contains(".sha256`"));
        let text = notes("0.2.0-beta.1", CHANGELOG, template, &files("0.2.0-beta.1", false), true).unwrap();
        assert!(text.contains("Build one.") && !text.contains("Engines:"), "{text}");
    }

    #[test]
    fn a_relative_link_of_the_changelog_points_at_the_tag() {
        let text =
            "See [the plan](docs/roadmap.md#a) and [it](https://example.org/x), [here](#b), `a[0](x)`.";
        let linked = at_the_tag(text, "1.2.3");
        assert!(
            linked.contains("](https://github.com/engrmnaveed/GameStudio16x/blob/v1.2.3/docs/roadmap.md#a)")
        );
        assert!(linked.contains("[it](https://example.org/x), [here](#b)"), "{linked}");
        assert_eq!(at_the_tag("no link at all", "1.2.3"), "no link at all");
    }

    #[test]
    fn a_tagged_release_needs_its_section_and_every_download() {
        let refused = notes("0.3.0", CHANGELOG, "", &files("0.3.0", false), true).unwrap_err();
        assert!(refused.contains("## 0.3.0"), "{refused}");
        let dry =
            notes("0.3.0", CHANGELOG, "{macos}{windows}{linux}", &files("0.3.0", false), false).unwrap();
        assert!(dry.starts_with("*A dry run") && dry.contains("Next."), "{dry}");
        let mut some = files("0.2.0", false);
        some.remove(1);
        let missing = notes("0.2.0", CHANGELOG, "", &some, true).unwrap_err();
        assert!(missing.contains("windows-x86_64.exe is missing"), "{missing}");
    }

    #[test]
    fn the_download_is_renamed_and_its_checksum_checks() {
        let folder = std::env::temp_dir().join(format!("xtask-release-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let bundles = folder.join("bundle/deb");
        std::fs::create_dir_all(&bundles).unwrap();
        std::fs::write(bundles.join("GameStudio16x_9_amd64.deb"), "abc").unwrap();
        let out = folder.join("out");
        app(&folder, &folder.join("bundle"), "linux-x86_64", &out).unwrap();
        let name = format!("gamestudio16x-{VERSION}-linux-x86_64.deb");
        let said = std::fs::read_to_string(out.join(format!("{name}.sha256"))).unwrap();
        // The SHA-256 of "abc", from FIPS 180-2.
        assert_eq!(
            said,
            format!("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  {name}\n")
        );
        check(&out).unwrap();
        std::fs::write(out.join(&name), "abd").unwrap();
        assert!(check(&out).unwrap_err().contains("does not match"));
        std::fs::write(out.join("alone"), "x").unwrap();
        assert!(check(&out).unwrap_err().contains("alone: it has no checksum"));
        std::fs::write(bundles.join("second.deb"), "x").unwrap();
        let refused = app(&folder, &folder.join("bundle"), "linux-x86_64", &out).unwrap_err();
        assert!(refused.contains("one is needed"), "{refused}");
        std::fs::remove_dir_all(&folder).unwrap();
    }

    /// The release is built with the engine CI tests the studio against, and the scripts and templates
    /// the commands read are in the repository in the form they expect.
    #[test]
    fn the_release_uses_what_ci_tests_and_its_templates_are_whole() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let commit = |workflow: &str| {
            let text = read(&root.join(".github/workflows").join(workflow)).unwrap();
            text.lines()
                .find_map(|line| line.trim().strip_prefix("ENGINE_COMMIT: "))
                .unwrap_or_else(|| panic!("{workflow} names no ENGINE_COMMIT"))
                .to_owned()
        };
        assert_eq!(commit("release.yml"), commit("ci.yml"));
        stamped(&read(&root.join("packaging/install.sh")).unwrap(), "1.2.3").unwrap();
        let template = read(&root.join("packaging/notes.md")).unwrap();
        let text = notes(VERSION, "## Unreleased\n\nx\n", &template, &files(VERSION, true), false).unwrap();
        assert!(!text.contains('{') && !text.contains("<!--"), "a placeholder was left:\n{text}");
    }
}
