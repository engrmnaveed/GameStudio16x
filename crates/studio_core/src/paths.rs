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

/// The same path in the studio's words, or a bad request: relative, no `..`, `/` between parts.
/// Nothing on disk is looked at.
pub fn tidy(relative: &str) -> Result<String, Failure> {
    parts(relative).map(|parts| parts.join("/"))
}

/// Where to write `relative` inside `root` (canonical), checked part by part on disk: every
/// folder on the way is a real folder inside the root and never a link, and the file itself, if
/// it is there, is not a folder. A link where the file goes is fine: a rename replaces the link
/// and never writes through it. Missing folders are made only when `make` is true.
pub fn writable(root: &Path, relative: &str, make: bool) -> Result<PathBuf, Failure> {
    let parts = parts(relative)?;
    let tidy = parts.join("/");
    let (name, folders) = parts.split_last().ok_or_else(|| bad(format!("`{relative}` names no file.")))?;
    let mut at = root.to_path_buf();
    for folder in folders {
        at.push(folder);
        match std::fs::symlink_metadata(&at) {
            Ok(meta) if meta.file_type().is_symlink() => {
                return Err(bad(format!(
                    "`{tidy}` leads through a link, and the studio does not write through one."
                )));
            }
            Ok(meta) if meta.is_dir() => {}
            Ok(_) => return Err(bad(format!("`{tidy}` needs a folder where there is a file."))),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound && make => {
                std::fs::create_dir(&at).map_err(|error| io(&tidy, &error))?;
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Err(bad(format!("There is no folder for `{tidy}`.")));
            }
            Err(error) => return Err(io(&tidy, &error)),
        }
    }
    // The folders were checked one by one; the folder that holds the file is still inside.
    let parent = at.canonicalize().map_err(|error| io(&tidy, &error))?;
    if !parent.starts_with(root) {
        return Err(bad(format!("`{tidy}` leads outside its folder.")));
    }
    let file = parent.join(name);
    if std::fs::symlink_metadata(&file).is_ok_and(|meta| meta.is_dir()) {
        return Err(bad(format!("`{tidy}` is a folder, not a file.")));
    }
    Ok(file)
}

fn io(tidy: &str, error: &std::io::Error) -> Failure {
    Failure { kind: FailureKind::Io, message: format!("`{tidy}` could not be written: {error}."), hint: None }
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

    #[test]
    fn a_place_to_write_is_inside_and_its_folders_are_made_only_when_asked() {
        let (folder, root) = root();
        assert_eq!(writable(&root, "scenes/valley.toml", false).unwrap(), root.join("scenes/valley.toml"));
        assert_eq!(writable(&root, "./scenes/new.toml", false).unwrap(), root.join("scenes/new.toml"));
        assert_eq!(writable(&root, "a/b/c.toml", false).unwrap_err().kind, FailureKind::BadRequest);
        assert!(!root.join("a").exists());
        assert_eq!(writable(&root, "a/b/c.toml", true).unwrap(), root.join("a/b/c.toml"));
        assert!(root.join("a/b").is_dir());
        for hostile in
            ["../secret.txt", "/etc/passwd", "scenes/../../x", "scenes", "scenes/valley.toml/x", ""]
        {
            assert_eq!(
                writable(&root, hostile, true).unwrap_err().kind,
                FailureKind::BadRequest,
                "{hostile}"
            );
        }
        assert!(!folder.path().join("x").exists());
        assert_eq!(tidy("./a//b.toml").unwrap(), "a/b.toml");
        assert!(tidy("../a").is_err());
    }

    #[cfg(unix)]
    #[test]
    fn the_studio_never_writes_through_a_folder_that_is_a_link() {
        let (folder, root) = root();
        std::os::unix::fs::symlink(folder.path(), root.join("up")).unwrap();
        std::os::unix::fs::symlink(root.join("scenes"), root.join("same")).unwrap();
        for path in ["up/secret.txt", "up/new.txt", "same/valley.toml", "up/deeper/x.txt"] {
            let failure = writable(&root, path, true).unwrap_err();
            assert_eq!(failure.kind, FailureKind::BadRequest, "{path}");
            assert!(failure.message.contains("link"), "{path}: {}", failure.message);
        }
        assert!(!folder.path().join("deeper").exists());
        // A link where the file goes is replaced by a rename, never written through.
        std::os::unix::fs::symlink(folder.path().join("secret.txt"), root.join("scenes/link.toml")).unwrap();
        assert_eq!(writable(&root, "scenes/link.toml", false).unwrap(), root.join("scenes/link.toml"));
    }
}
