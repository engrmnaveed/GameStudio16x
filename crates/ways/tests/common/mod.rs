//! What the tests of the real engine share: the engine's location, a copy of River Town, and
//! the three situations of `fixtures/README.md`.

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use studio_core::way::Way;

/// Is a real engine given? When it is not, the test says so in one line and passes.
pub fn engine_given(test: &str) -> bool {
    let given = std::env::var_os("GS16X_RWGPU").is_some_and(|value| !value.is_empty());
    if !given {
        println!("skipped {test}: GS16X_RWGPU is not set, so the real engine is not tested (CI sets it)");
    }
    given
}

pub fn ways() -> Vec<Arc<dyn Way>> {
    ways::all()
}

/// The engine's program, for the few checks that compare with what it prints itself.
pub fn program() -> PathBuf {
    PathBuf::from(std::env::var_os("GS16X_RWGPU").expect("GS16X_RWGPU is set"))
}

/// A copy of River Town in a temporary folder, named `river_town`. The engine never runs in
/// `fixtures/projects/`, because it writes into the project it is given.
pub struct Copy {
    pub folder: tempfile::TempDir,
    pub root: PathBuf,
    pub cache: tempfile::TempDir,
}

pub fn river_town() -> Copy {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path().join("river_town");
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/projects/river_town");
    copy_folder(&source, &root);
    Copy { folder, root: root.canonicalize().unwrap(), cache: tempfile::tempdir().unwrap() }
}

pub fn copy_folder(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_folder(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), &target).unwrap();
        }
    }
}

pub const VALLEY: &str = "scenes/valley.toml";
pub const HOUSE: &str = "prefabs/house.toml";

/// The mistake: every `prefab = "house"` of the valley becomes `prefab = "hause"`.
pub fn mistake(text: &str) -> String {
    text.replace("prefab = \"house\"", "prefab = \"hause\"")
}

/// The repaint: the house's first colour becomes magenta.
pub fn repaint(text: &str) -> String {
    text.replacen("color = \"#e8d8b0\"", "color = \"#ff00ff\"", 1)
}

/// Every file of a folder with its bytes, by its path relative to the folder.
pub fn snapshot(root: &Path) -> std::collections::BTreeMap<String, Vec<u8>> {
    fn walk(root: &Path, folder: &Path, into: &mut std::collections::BTreeMap<String, Vec<u8>>) {
        for entry in std::fs::read_dir(folder).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            if entry.file_type().unwrap().is_dir() {
                walk(root, &path, into);
            } else {
                let relative = path.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
                into.insert(relative, std::fs::read(&path).unwrap());
            }
        }
    }
    let mut files = std::collections::BTreeMap::new();
    walk(root, root, &mut files);
    files
}

pub fn median_and_p95(times: &mut [f64]) -> (f64, f64) {
    times.sort_by(f64::total_cmp);
    let at = |share: f64| {
        times[((times.len() as f64 * share).ceil() as usize).saturating_sub(1).min(times.len() - 1)]
    };
    let median = if times.len().is_multiple_of(2) {
        (times[times.len() / 2 - 1] + times[times.len() / 2]) / 2.0
    } else {
        times[times.len() / 2]
    };
    (median, at(0.95))
}
