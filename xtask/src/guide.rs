//! `cargo xtask guide`: the user guide in `docs/guide/`, kept as new as the screens.
//!
//! `guide` checks that the pictures and clips were made from the screens, the
//! recorded answers and the script as they are now, and that the guide's links
//! lead somewhere. The gate runs it; it needs Node and installs nothing.
//! `guide pictures` takes them again (it needs the engine, ffmpeg and a
//! browser); `guide build` makes the HTML and the PDF in `target/guide/`. The
//! work is done by the scripts in `docs/guide/tools/`.

use std::path::Path;

use crate::{npm, step};

const TOOLS: &str = "docs/guide/tools";

pub fn run(root: &Path, args: &[String]) -> Result<(), String> {
    match args {
        [] => check(root),
        [what] if what == "pictures" => {
            let ui = root.join("app/ui");
            if !ui.join("node_modules").is_dir() {
                step("screens: install", &ui, npm(), &["ci"])?;
            }
            script(root, "guide: pictures and clips", "capture.mjs")
        }
        [what] if what == "build" => script(root, "guide: HTML and PDF", "build.mjs"),
        _ => Err("usage: cargo xtask guide [pictures|build]".into()),
    }
}

pub fn check(root: &Path) -> Result<(), String> {
    step("guide", root, "node", &["docs/guide/tools/manifest.mjs", "--check"])
}

fn script(root: &Path, name: &str, file: &str) -> Result<(), String> {
    let tools = root.join(TOOLS);
    if !tools.join("node_modules").is_dir() {
        step("guide: install", &tools, npm(), &["ci"])?;
    }
    step(name, &tools, "node", &[file])
}
