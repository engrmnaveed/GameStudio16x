//! Paths that come from a screen.
//!
//! A screen names a file by its path relative to a root (the project folder or
//! the studio's cache for the project). Every such path is checked here before
//! anything is read or asked: it is relative, has no `..`, and is still inside
//! its root once symlinks are resolved. Anything else is a bad request.

use std::path::{Component, Path, PathBuf};

use crate::model::{Failure, FailureKind};

/// A checked path: the file on disk, and the same path in the studio's words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checked {
    /// The file, with symlinks resolved. Inside the root.
    pub file: PathBuf,
    /// Relative to the root, with `/` between parts and no `.` parts.
    pub relative: String,
}

/// Check `relative` against `root`, which must already be canonical. The file must exist.
pub fn inside(root: &Path, relative: &str) -> Result<Checked, Failure> {
    let parts = parts(relative)?;
    let tidy = parts.join("/");
    let file = parts.iter().fold(root.to_path_buf(), |path, part| path.join(part));
    let file = file.canonicalize().map_err(|error| {
        if error.kind() == std::io::ErrorKind::NotFound {
            bad(format!("There is no file `{tidy}`."))
        } else {
            Failure {
                kind: FailureKind::Io,
                message: format!("`{tidy}` could not be read: {error}."),
                hint: None,
            }
        }
    })?;
    if !file.starts_with(root) {
        return Err(bad(format!("`{tidy}` leads outside its folder.")));
    }
    Ok(Checked { file, relative: tidy })
}

/// The parts of a relative path, refusing every form that could leave its root or mean
/// something else on another system.
fn parts(relative: &str) -> Result<Vec<&str>, Failure> {
    if relative.is_empty() {
        return Err(bad("No file was named.".into()));
    }
    if relative.contains('\0') {
        return Err(bad("A file's name cannot hold a NUL character.".into()));
    }
    if relative.contains('\\') {
        return Err(bad(format!("`{relative}` must use `/` between its parts.")));
    }
    // A drive (`C:`), a stream (`file:stream`) or a scheme (`file:`) on some system.
    if relative.contains(':') || relative.starts_with('/') || Path::new(relative).has_root() {
        return Err(bad(format!("`{relative}` must be relative to its folder.")));
    }
    let mut parts = Vec::new();
    for component in Path::new(relative).components() {
        match component {
            Component::Normal(part) => parts.push(part.to_str().unwrap_or_default()),
            Component::CurDir => {}
            Component::ParentDir => return Err(bad(format!("`{relative}` may not hold `..`."))),
            Component::RootDir | Component::Prefix(_) => {
                return Err(bad(format!("`{relative}` must be relative to its folder.")));
            }
        }
    }
    if parts.is_empty() || parts.iter().any(|part| part.is_empty()) {
        return Err(bad(format!("`{relative}` names no file.")));
    }
    Ok(parts)
}

fn bad(message: String) -> Failure {
    Failure { kind: FailureKind::BadRequest, message, hint: None }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root() -> (tempfile::TempDir, PathBuf) {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path().join("project");
        std::fs::create_dir_all(root.join("scenes")).unwrap();
        std::fs::write(root.join("scenes/valley.toml"), "x").unwrap();
        std::fs::write(folder.path().join("secret.txt"), "outside").unwrap();
        let root = root.canonicalize().unwrap();
        (folder, root)
    }

    #[test]
    fn a_plain_relative_path_is_checked_and_tidied() {
        let (_folder, root) = root();
        let checked = inside(&root, "scenes/valley.toml").unwrap();
        assert_eq!(checked.relative, "scenes/valley.toml");
        assert_eq!(checked.file, root.join("scenes/valley.toml"));
        assert_eq!(inside(&root, "./scenes/./valley.toml").unwrap().relative, "scenes/valley.toml");
        assert_eq!(inside(&root, "scenes//valley.toml").unwrap().relative, "scenes/valley.toml");
    }

    #[test]
    fn hostile_paths_are_bad_requests() {
        let (folder, root) = root();
        let outside = folder.path().join("secret.txt");
        let hostile = [
            "",
            ".",
            "./",
            "..",
            "../secret.txt",
            "scenes/../../secret.txt",
            "scenes/../scenes/valley.toml",
            "/etc/passwd",
            &outside.to_string_lossy(),
            "\\etc\\passwd",
            "scenes\\valley.toml",
            "..\\secret.txt",
            "C:\\Windows\\win.ini",
            "C:secret.txt",
            "scenes/valley.toml\0.png",
            "file:///etc/passwd",
            "//server/share/x",
            "scenes/nothing.toml",
        ];
        for path in hostile {
            let failure = inside(&root, path).unwrap_err();
            assert_eq!(failure.kind, FailureKind::BadRequest, "{path:?}: {}", failure.message);
            assert!(!failure.message.contains('\n'));
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_symlink_that_leads_out_is_a_bad_request() {
        let (folder, root) = root();
        std::os::unix::fs::symlink(folder.path().join("secret.txt"), root.join("scenes/link.toml")).unwrap();
        std::os::unix::fs::symlink(folder.path(), root.join("up")).unwrap();
        for path in ["scenes/link.toml", "up/secret.txt", "up"] {
            let failure = inside(&root, path).unwrap_err();
            assert_eq!(failure.kind, FailureKind::BadRequest, "{path}");
            assert!(failure.message.contains("outside"), "{path}: {}", failure.message);
        }
        // A link that stays inside, or leads out and back in, is judged by where it ends.
        std::os::unix::fs::symlink(root.join("scenes/valley.toml"), root.join("same.toml")).unwrap();
        assert_eq!(inside(&root, "same.toml").unwrap().file, root.join("scenes/valley.toml"));
        assert_eq!(
            inside(&root, "up/project/scenes/valley.toml").unwrap().file,
            root.join("scenes/valley.toml")
        );
    }
}
