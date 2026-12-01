//! `cargo xtask report-drafts`: the drafts of real reports to the engine in `docs/reports/`, written by
//! the studio's own code, so that each is the exact text the report screen would show.
//!
//! Each case is a folder `docs/reports/<case>/` with `form.json` (what the producer says: the
//! `ReportForm` of the core, and `system` when the fault is another system's) and `project/`, the
//! small project made for it. The text goes to `docs/reports/<case>.md`. Nothing is filed: the owner
//! reads the drafts and decides.

use std::path::Path;

use serde_json::Value;
use studio_core::model::Answer;
use studio_core::reports::guard::Private;
use studio_core::reports::{Desk, Installation, ReportForm, system_clock};

pub fn run(root: &Path) -> Result<(), String> {
    if std::env::var_os("GS16X_RWGPU").is_none_or(|value| value.is_empty()) {
        return Err("set GS16X_RWGPU to the engine's program: a report runs its small project".into());
    }
    let folder = root.join("docs/reports");
    let way = ways::all().into_iter().next().ok_or("no way to build")?;
    let mut cases: Vec<_> = std::fs::read_dir(&folder)
        .map_err(|error| format!("{}: {error}", folder.display()))?
        .flatten()
        .filter(|entry| entry.path().join("form.json").is_file())
        .map(|entry| entry.path())
        .collect();
    cases.sort();
    for case in cases {
        let name = case.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let text =
            std::fs::read_to_string(case.join("form.json")).map_err(|error| format!("{name}: {error}"))?;
        let json: Value =
            serde_json::from_str(&text).map_err(|error| format!("{name}/form.json: {error}"))?;
        let form: ReportForm =
            serde_json::from_value(json.clone()).map_err(|error| format!("{name}/form.json: {error}"))?;
        let mut installation = Installation::here();
        if let Some(system) = json.get("system").and_then(Value::as_str) {
            installation.system = system.to_owned();
        }
        let config = tempdir(&name)?;
        let desk = Desk::with(&config, system_clock(), installation);
        let small =
            case.join("project").canonicalize().map_err(|error| format!("{name}/project: {error}"))?;
        let private = Private::this_machine().place(root);
        let answer = desk.draft_from(&small, way.as_ref(), &small, &form, &private);
        let _ = std::fs::remove_dir_all(&config);
        let draft = match answer {
            Answer::Ok { value } => value,
            Answer::Unanswered { reason } => return Err(format!("{name}: {reason}")),
            Answer::Failed { error } => return Err(format!("{name}: {}", error.message)),
        };
        if !draft.leaks.is_empty() || !draft.stops.is_empty() {
            return Err(format!("{name}: the report would be stopped: {:?} {:?}", draft.leaks, draft.stops));
        }
        std::fs::write(folder.join(format!("{name}.md")), &draft.body)
            .map_err(|error| format!("{name}: {error}"))?;
        println!(
            "xtask: docs/reports/{name}.md: {} characters, codes {:?}, {}",
            draft.characters, draft.codes, draft.fingerprint
        );
    }
    Ok(())
}

fn tempdir(name: &str) -> Result<std::path::PathBuf, String> {
    let folder = std::env::temp_dir().join(format!("gs16x-drafts-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    Ok(folder)
}
