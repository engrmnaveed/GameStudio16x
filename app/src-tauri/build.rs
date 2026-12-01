use std::process::Command;

fn main() {
    commit();
    tauri_build::build();
}

/// The commit the app is built from, for About, so that a tester's report names the build. A build
/// that is told one (`GS16X_COMMIT`) takes it; otherwise git is asked; a build with neither has none.
fn commit() {
    println!("cargo:rerun-if-env-changed=GS16X_COMMIT");
    if let Some(given) = std::env::var("GS16X_COMMIT").ok().filter(|given| !given.trim().is_empty()) {
        println!("cargo:rustc-env=GS16X_COMMIT={}", given.trim());
        return;
    }
    let git = |args: &[&str]| {
        Command::new("git")
            .args(args)
            .output()
            .ok()
            .filter(|output| output.status.success())
            .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_string())
            .filter(|text| !text.is_empty())
    };
    let Some(hash) = git(&["rev-parse", "--short=12", "HEAD"]) else { return };
    println!("cargo:rustc-env=GS16X_COMMIT={hash}");
    // Built again when the commit moves: HEAD, and the branch it names.
    let branch = git(&["rev-parse", "--symbolic-full-name", "HEAD"]).filter(|name| name.starts_with("refs/"));
    let watched = [
        git(&["rev-parse", "--git-path", "HEAD"]),
        branch.and_then(|name| git(&["rev-parse", "--git-path", &name])),
    ];
    for path in watched.into_iter().flatten() {
        println!("cargo:rerun-if-changed={path}");
    }
}
