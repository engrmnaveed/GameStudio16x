//! `cargo xtask dry-run [--record]`: the dry run of the handover's part 3, the acceptance test of
//! the channel for reports, without a person.
//!
//! Made up for it: an engine "0.8.1" that refuses the key `mood` in a scene, an engine "0.8.2" that
//! accepts it, and a "0.8.2" whose playtests fail. Each is this program copied as `rwgpu`, with a
//! file beside it saying which version it plays; it runs the real engine (`GS16X_RWGPU`) on a copy
//! of the project, with the key accepted where its version accepts it. A local stand-in plays the
//! test repository, its issues, the engine's intake and its releases (`stand_in.rs`). A script says
//! yes where the producer and the owner would.
//!
//! Each step says what it proves: the studio, or only the stand-in. The engine's side (the GitHub
//! App, the intake, labels set by trusted accounts) does not exist yet, so what this run shows of it
//! is what the stand-in does, not what the engine will do.
//!
//! With `--record`, the outcomes of the two moves are written to `fixtures/ipc/move.ok.json` and
//! `fixtures/ipc/move.failed.json`, the Engine screen's recorded answers of a move.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use serde_json::Value;
use studio_core::channel::{Kind, Repro};
use studio_core::model::{Answer, Failure};
use studio_core::newer::fetch::LocalHttp;
use studio_core::newer::moving::{self, MoveOutcome, MoveRequest, StepState};
use studio_core::newer::snapshot::StudioSnapshots;
use studio_core::newer::{Watch, When};
use studio_core::project::OpenProject;
use studio_core::reports::{Desk, Filing, ReportForm, Sender, Sent, SentHow};
use studio_core::way::Way;
use studio_core::workarounds::{self, NewWorkaround, Place, Workaround};

use crate::stand_in::StandIn;

/// The file beside a made-up engine that says what it plays.
const MADE_UP: &str = "made-up-engine.txt";
const REPOSITORY: &str = "gs16x-dry-run/test-engine";
const KEY: &str = "mood";

pub fn run(root: &Path, args: &[String]) -> Result<(), String> {
    let recording = args.iter().any(|arg| arg == "--record");
    let real = std::env::var_os("GS16X_RWGPU")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .ok_or("set GS16X_RWGPU to the engine's program: the made-up engines run it")?;
    let work = Work::new()?;
    let real_version = version_of(&real)?;
    let engine = |version: &str, accepts: bool, breaks: bool| {
        made_up(&work.0, &real, &real_version, version, accepts, breaks)
    };
    let (old, new, broken) =
        (engine("0.8.1", false, false)?, engine("0.8.2", true, false)?, engine("0.8.2", true, true)?);
    let stand_in = StandIn::start(REPOSITORY)?;
    stand_in.publish(REPOSITORY, "0.8.1", &[], &[], false);
    let way = ways::with_test_sources(Some(REPOSITORY), Some(&stand_in.releases))
        .ok_or("the way with a test repository")?;
    let on = |program: &Path| way.pinned(program).ok_or("this way cannot pin a program".to_string());
    let (way_old, way_new, way_broken) = (on(&old)?, on(&new)?, on(&broken)?);
    let ways: Vec<Arc<dyn Way>> = vec![way_old.clone()];
    println!(
        "dry run: made-up engines 0.8.1, 0.8.2 and a broken 0.8.2 over the real {real_version}; test repository {REPOSITORY}"
    );

    // The game: a new project for 0.8, made by 0.8.1.
    let game = work.0.join("lantern");
    answer(way_old.new_project(&game, Some("lantern")))?;
    let game = game.canonicalize().map_err(|error| error.to_string())?;
    let config = work.0.join("config");
    let desk = Desk::new(&config);
    let watch = Watch::new(&config);
    let t0 = Instant::now();
    let project = OpenProject::open(&game, &ways, &work.0.join("cache")).map_err(|error| error.message)?;
    watch.tick(When::Start, t0, SystemTime::now(), &ways, &LocalHttp);
    watch.tick(When::NewProject, t0, SystemTime::now(), &ways, &LocalHttp);
    let (asked, tagged) = stand_in.requests();
    expect(asked == 2 && tagged == 1, "at start one request, and on a new project one with the known tag")?;

    // 1.
    let scene = game.join("scenes/main.toml");
    let plain = std::fs::read_to_string(&scene).map_err(|error| error.to_string())?;
    std::fs::write(&scene, plain.replacen("[scene]\n", &format!("[scene]\n{KEY} = \"calm\"\n"), 1))
        .map_err(|e| e.to_string())?;
    let refused = match project.problems() {
        Answer::Ok { value } => value.diagnostics.into_iter().find(|d| d.message.contains(KEY)),
        _ => None,
    }
    .ok_or("0.8.1 did not refuse the key")?;
    std::fs::write(&scene, &plain).map_err(|error| error.to_string())?;
    step(
        1,
        "A test engine 0.8.1 refuses one made-up key. A project needs it.",
        "the made-up engine, and that the studio reads its refusal",
        &format!("0.8.1 refuses `{KEY}`: {} {}.", refused.code, refused.message),
    );

    // 2.
    let small = game.join(".gamestudio16x/reports/mood");
    answer(way_old.new_project(&small, Some("repro")))?;
    edit(&small.join("scenes/main.toml"), |text| {
        text.replacen("[scene]\n", &format!("[scene]\n{KEY} = \"calm\"\n"), 1)
    })?;
    let form = ReportForm {
        kind: Kind::Limit,
        title: "A scene cannot say its mood".into(),
        need: "Each level is calm or tense, and its scene should say which.".into(),
        repro: Repro::Check,
        expected: format!("`{KEY} = \"calm\"` in [scene] is accepted."),
        actual: format!("`check` refuses it: unknown key `{KEY}` in [scene]."),
        workaround: Some("The mood is written in the scene's `doc`.".into()),
        notes: "Made up by the dry run of the channel for reports.".into(),
        template: None,
        limit: None,
    };
    let draft = answer(desk.draft(&project, "mood", &form))?;
    expect(
        draft.leaks.is_empty() && draft.stops.is_empty(),
        &format!("the report is clean and nothing stops it: {:?} {:?}", draft.leaks, draft.stops),
    )?;
    // The script reads the text the screen shows, and approves exactly that text.
    let shown = draft.body.clone();
    let sent =
        answer(desk.send(&draft.id, &shown, way_old.as_ref(), &ThroughTheApp { stand_in: &stand_in }))?;
    let issue_address = sent.issue.clone().ok_or("the channel gave no issue")?;
    let number = way
        .channel()
        .and_then(|channel| channel.issue_number(&issue_address))
        .ok_or("not an issue address")?;
    let issue = stand_in.issue(number).ok_or("the issue is not there")?;
    expect(issue.body == shown, "the issue holds exactly the text the producer approved")?;
    expect(issue.via_app, "the issue carries the channel's proof")?;
    let entry = desk.ledger().find(&draft.fingerprint).map_err(|e| e.message)?.ok_or("not in the ledger")?;
    step(
        2,
        "The studio writes the report, a script approves it in place of the user, and the issue appears with the channel's proof.",
        "the studio (the report, its check, the exact text, the ledger); the channel's proof only proves the stand-in",
        &format!(
            "Issue {number}: {} characters, codes {:?}, {}; ledger: {:?}.",
            draft.characters, draft.codes, draft.fingerprint, entry.state
        ),
    );

    // 3.
    let workaround = workarounds::add(
        &game,
        NewWorkaround {
            need: "Each level is calm or tense, and its scene says which.".into(),
            limit: format!("`{KEY}` in [scene] is refused: {} {}.", refused.code, refused.message),
            engine: "0.8.1".into(),
            by: String::new(),
            issue: issue_address.clone(),
            fingerprint: draft.fingerprint.clone(),
            what: "The mood is written in the scene's `doc`.".into(),
            files: vec!["scenes/main.toml".into()],
            proof: "tests/smoke.toml".into(),
        },
    )
    .map_err(|error| error.message)?;
    let marks = way.channel().ok_or("no channel")?.marks(&workaround.id, Some(number));
    let doc = "doc = \"Step on the plate to open the door.\"\n";
    edit(&scene, |text| {
        text.replacen(
            doc,
            &workarounds::marked(&marks, "doc = \"Step on the plate to open the door. Mood: calm.\""),
            1,
        )
    })?;
    let places = workarounds::find(&game, &workaround, &marks).map_err(|error| error.message)?;
    let proof = proof_passes(way_old.as_ref(), &game, &workaround)?;
    step(
        3,
        "The studio adds a marked workaround and its proof passes.",
        "the studio",
        &format!(
            "{} at {} lines {} to {}; {proof}.",
            workaround.id, places[0].file, places[0].begin, places[0].end
        ),
    );

    // 4.
    let engines = BTreeMap::from([("0.8.1".to_owned(), old.clone())]);
    intake(&stand_in, number, &engines)?;
    let forged = stand_in.file(&issue.title, &issue.body, false);
    intake(&stand_in, forged, &engines)?;
    let labels = |n: u64| {
        stand_in
            .issue(n)
            .map(|issue| issue.labels.iter().map(|(label, _)| label.clone()).collect::<Vec<_>>())
            .unwrap_or_default()
    };
    expect(
        labels(number).contains(&"from:studio".into()) && labels(number).contains(&"state:reproduced".into()),
        "the studio's issue is reproduced",
    )?;
    expect(
        !labels(forged).iter().any(|l| l == "from:studio" || l == "state:reproduced"),
        "the forged issue gets neither",
    )?;
    step(
        4,
        "The intake sets from:studio and state:reproduced. A second, forged issue with the same text and no channel gets neither.",
        "only the stand-in's intake; that the body's small project and command reproduce the fault proves the studio's report",
        &format!(
            "Issue {number}: {}. Forged issue {forged}: {}.",
            labels(number).join(", "),
            labels(forged).join(", ")
        ),
    );

    // 5.
    stand_in.label(number, "state:accepted", "the owner, with write access (a script)");
    stand_in.publish(REPOSITORY, "0.8.2", &[number], &["`mood` in [scene]"], false);
    step(
        5,
        "A script sets state:accepted in place of the owner. A test release 0.8.2 is published with fixes = [the issue].",
        "only the stand-in",
        &format!("Issue {number} accepted; release 0.8.2 fixes [{number}]."),
    );

    // 6.
    let before = stand_in.requests().0;
    let ticked_early =
        watch.tick(When::Tick, t0 + Duration::from_secs(30 * 60), SystemTime::now(), &ways, &LocalHttp);
    expect(!ticked_early && stand_in.requests().0 == before, "nothing is asked within the hour")?;
    let ticked =
        watch.tick(When::Tick, t0 + Duration::from_secs(60 * 60), SystemTime::now(), &ways, &LocalHttp);
    expect(ticked && stand_in.requests().0 == before + 1, "one request when the hour is up")?;
    let page = answer(studio_core::engine_page::page(&project, &desk, &watch))?;
    let newer = page.newer.ok_or("the studio did not notice 0.8.2")?;
    expect(newer.fixes_here == [workaround.id.clone()], "it tells what 0.8.2 fixes for this project")?;
    println!("         the studio asks: {}", newer.prompt);
    println!("         the script says yes.");
    step(
        6,
        "The studio notices the release within its hour, asks, and a script says yes.",
        "the studio",
        &format!(
            "Asked at 30 min: no request; at 60 min: one request with the known tag; 0.8.2 fixes {}.",
            newer.fixes_here.join(", ")
        ),
    );

    // 7, and 8 on a copy made before the move.
    let copy = work.0.join("lantern-for-8");
    copy_folder(&game, &copy)?;
    let copy = copy.canonicalize().map_err(|error| error.to_string())?;
    let notes = newer.notes.clone();
    // As in the app, the move is given nothing to put in the workaround's place: it keeps it, and
    // the Engine page then offers the producer one prepared request for the agent.
    let replace = |_: &Workaround, _: &Place| None;
    // The state is saved with the studio's own snapshots, as in the app: the move is the studio's
    // own change in Changes.
    let saves = StudioSnapshots::new(&project);
    let moved = moving::run(&MoveRequest {
        project: &game,
        old: way_old.as_ref(),
        new: way_new.as_ref(),
        notes: &notes,
        snapshots: &saves,
        replace: &replace,
        running: Some(project.playtests_lock()),
    });
    saves.end();
    expect(moved.ok, &format!("the move to 0.8.2: {}", moved.said))?;
    let same = moved
        .playtests
        .iter()
        .all(|row| row.before.as_ref().map(|r| &r.state_hash) == row.after.as_ref().map(|r| &r.state_hash));
    expect(
        same && moved.kept.len() == 1 && moved.removed.is_empty(),
        "the same state hashes, the workaround kept",
    )?;
    // From now on the studio runs the program of 0.8.2 for this way.
    project.close();
    let ways_new: Vec<Arc<dyn Way>> = vec![way_new.clone()];
    let project =
        OpenProject::open(&game, &ways_new, &work.0.join("cache")).map_err(|error| error.message)?;
    let page = answer(studio_core::engine_page::page(&project, &desk, &watch))?;
    let offer = page.replace_offer.ok_or("the Engine page offers no request for the agent")?;
    expect(
        offer.words.contains(&marks.begin_prefix) && offer.words.contains("tests/smoke.toml"),
        &format!("the request says where the lines are and the proof: {}", offer.words),
    )?;
    println!(
        "         the studio prepares a request for the agent; the script plays the agent and does what it says:"
    );
    println!("         {}", offer.words.lines().next().unwrap_or_default());
    // The script, playing the agent, does what the request says.
    let text = std::fs::read_to_string(&scene).map_err(|error| error.to_string())?;
    let begin = text.find(&marks.begin_prefix).ok_or("no first mark")?;
    let end_mark = text.find(&marks.end).ok_or("no last mark")?;
    let after = text[end_mark..].find('\n').map_or(text.len(), |at| end_mark + at + 1);
    let replaced = format!(
        "{}doc = \"Step on the plate to open the door.\"\n{KEY} = \"calm\"\n{}",
        &text[..begin],
        &text[after..]
    );
    std::fs::write(&scene, replaced).map_err(|error| error.to_string())?;
    // The producer closes it: the studio runs the check and the proof first.
    let closed = answer(studio_core::engine_page::close_workaround(&project, &workaround.id))?;
    let text = std::fs::read_to_string(&scene).map_err(|error| error.to_string())?;
    let entries = workarounds::read(&game).map_err(|error| error.message)?;
    expect(
        !text.contains(&marks.begin_prefix)
            && text.contains(&format!("{KEY} = \"calm\""))
            && entries.is_empty(),
        "its lines and entry are gone",
    )?;
    let proof = proof_passes(way_new.as_ref(), &game, &workaround)?;
    let changes = answer(project.changes())?;
    let shown =
        changes.groups.iter().any(|group| group.files.iter().any(|file| file.path == "scenes/main.toml"));
    expect(shown, "Changes shows the replaced lines")?;
    step(
        7,
        "The project runs on 0.8.2, its playtests pass with the same state hashes, the workaround's lines and its entry are gone, and its proof still passes.",
        "the studio (the move, the request it prepares, closing the workaround after its proof); the agent is played by the script",
        &format!("{} {closed} On 0.8.2, {proof}. Changes lists scenes/main.toml.", moved.said),
    );

    let copied = OpenProject::open(&copy, &ways, &work.0.join("cache-8")).map_err(|error| error.message)?;
    answer(copied.ensure_accepted())?;
    let files_before = files_of(&copy)?;
    let saves = StudioSnapshots::new(&copied);
    let failed = moving::run(&MoveRequest {
        project: &copy,
        old: way_old.as_ref(),
        new: way_broken.as_ref(),
        notes: &notes,
        snapshots: &saves,
        replace: &replace,
        running: Some(copied.playtests_lock()),
    });
    saves.end();
    copied.close();
    expect(
        !failed.ok && failed.restored && failed.failed_at == Some(4),
        &format!("the broken move: {}", failed.said),
    )?;
    expect(files_of(&copy)? == files_before, "every file as it was, byte for byte")?;
    let kept = workarounds::read(&copy).map_err(|error| error.message)?;
    let record = studio_core::files::project_record(&copy).map(|record| record.engine).unwrap_or_default();
    expect(kept.len() == 1 && record == "0.8.1", "back on 0.8.1 with its workaround")?;
    let failed_step = failed
        .steps
        .iter()
        .find(|s| s.state == StepState::Failed)
        .map(|s| s.said.clone())
        .unwrap_or_default();
    step(
        8,
        "With a release whose playtests fail instead, the project is back on 0.8.1 with its workaround in place.",
        "the studio",
        &format!(
            "Step 4 failed: {failed_step} Every file put back; {} in place; the project's record says {record}.",
            kept[0].id
        ),
    );

    if recording {
        write_outcome(root, "move.ok.json", &moved)?;
        write_outcome(root, "move.failed.json", &failed)?;
        println!("dry run: recorded fixtures/ipc/move.ok.json and fixtures/ipc/move.failed.json");
    }
    project.close();
    println!("dry run: the eight steps pass");
    Ok(())
}

fn step(number: u8, what: &str, proves: &str, said: &str) {
    println!("step {number}: ok. {what}\n         {said}\n         proves: {proves}");
}

fn expect(holds: bool, what: &str) -> Result<(), String> {
    if holds { Ok(()) } else { Err(format!("dry run failed: {what}")) }
}

fn answer<T>(answer: Answer<T>) -> Result<T, String> {
    match answer {
        Answer::Ok { value } => Ok(value),
        Answer::Unanswered { reason } => Err(reason),
        Answer::Failed { error } => Err(error.message),
    }
}

fn edit(path: &Path, change: impl FnOnce(&str) -> String) -> Result<(), String> {
    let text = std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    std::fs::write(path, change(&text)).map_err(|error| format!("{}: {error}", path.display()))
}

fn proof_passes(way: &dyn Way, project: &Path, workaround: &Workaround) -> Result<String, String> {
    let ran = answer(way.playtests(project, Some("smoke")))?;
    let proof = ran.playtests.iter().find(|p| p.path == workaround.proof).ok_or("the proof did not run")?;
    expect(proof.ok, "the proof passes")?;
    Ok(format!("its proof {} passes, state {}", proof.path, proof.state_hash.clone().unwrap_or_default()))
}

fn write_outcome(root: &Path, name: &str, outcome: &MoveOutcome) -> Result<(), String> {
    let text =
        serde_json::to_string_pretty(&Answer::ok(outcome.clone())).map_err(|error| error.to_string())?;
    std::fs::write(root.join("fixtures/ipc").join(name), format!("{text}\n"))
        .map_err(|error| error.to_string())
}

/// The dry run's channel: files the issue through the stand-in's "App". This is the one function
/// that the engine's real channel will replace.
struct ThroughTheApp<'a> {
    stand_in: &'a StandIn,
}

impl Sender for ThroughTheApp<'_> {
    fn send(&self, filing: &Filing) -> Result<Sent, Failure> {
        let number = self.stand_in.file(filing.title, filing.body, true);
        Ok(Sent {
            how: SentHow::Filed,
            issue: Some(filing.channel.issue_address(number)),
            paste: false,
            said: format!("Filed as issue {number} of the test repository."),
        })
    }
}

/// The stand-in's intake: no channel, no trust; then reproduce from the block and the files alone,
/// with the engine version the report names, in an empty folder.
fn intake(stand_in: &StandIn, number: u64, engines: &BTreeMap<String, PathBuf>) -> Result<(), String> {
    let issue = stand_in.issue(number).ok_or("no such issue")?;
    if !issue.via_app {
        stand_in.label(number, "state:needs-info", "the intake");
        return Ok(());
    }
    stand_in.label(number, "from:studio", "the intake");
    let block = issue
        .body
        .split("```toml rwgpu-report\n")
        .nth(1)
        .and_then(|rest| rest.split("\n```\n").next())
        .ok_or("no block")?;
    let field = |key: &str| {
        block.lines().find_map(|line| {
            line.strip_prefix(key)?.trim_start().strip_prefix('=').map(|v| v.trim().to_owned())
        })
    };
    let unquote = |value: String| value.trim_matches('"').to_owned();
    let engine = field("engine").map(unquote).ok_or("no engine")?;
    let codes: Vec<String> =
        serde_json::from_str(&field("codes").ok_or("no codes")?).map_err(|e| e.to_string())?;
    let command = field("command").map(unquote).ok_or("no command")?;
    let folder = std::env::temp_dir().join(format!("gs16x-intake-{}-{number}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let mut rest = issue.body.as_str();
    while let Some(at) = rest.find("```toml file=") {
        let after = &rest[at + "```toml file=".len()..];
        let (path, after) = after.split_once('\n').ok_or("a file block is cut off")?;
        let (text, after) = after.split_once("\n```\n").ok_or("a file block is not closed")?;
        if path.contains("..") || path.starts_with('/') {
            return Err("a file path leaves the folder".into());
        }
        let target = folder.join(path);
        std::fs::create_dir_all(target.parent().ok_or("no parent")?).map_err(|e| e.to_string())?;
        std::fs::write(target, format!("{text}\n")).map_err(|e| e.to_string())?;
        rest = after;
    }
    let program = engines.get(&engine).ok_or("the report names an engine the intake does not have")?;
    let words: Vec<&str> = command.split_whitespace().skip(1).collect();
    let output =
        Command::new(program).args(&words).current_dir(&folder).output().map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(&folder);
    let json: Value = serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())?;
    let mut printed: Vec<String> = json["diagnostics"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|d| d["code"].as_str().map(str::to_owned))
        .collect();
    printed.sort();
    printed.dedup();
    if json["ok"] == Value::Bool(false) && printed == codes {
        stand_in.label(number, "state:reproduced", "the intake");
        stand_in.label(number, &format!("engine:{engine}"), "the intake");
    } else {
        stand_in.label(number, "state:needs-info", "the intake");
    }
    Ok(())
}

/// Copy this program as a made-up engine `version`, which runs `real` and accepts `mood` when told.
fn made_up(
    work: &Path,
    real: &Path,
    real_version: &str,
    version: &str,
    accepts: bool,
    breaks: bool,
) -> Result<PathBuf, String> {
    let folder = work.join(format!("engine-{version}{}", if breaks { "-broken" } else { "" }));
    std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    let program = folder.join(format!("rwgpu{}", std::env::consts::EXE_SUFFIX));
    let me = std::env::current_exe().map_err(|error| error.to_string())?;
    std::fs::copy(&me, &program).map_err(|error| format!("copying this program: {error}"))?;
    let minor: String = real_version.split('.').take(2).collect::<Vec<_>>().join(".");
    let accepts = if accepts { KEY } else { "" };
    std::fs::write(
        folder.join(MADE_UP),
        format!("real={}\nreal_version={real_version}\nreal_minor={minor}\nversion={version}\naccepts={accepts}\nbreaks={breaks}\n", real.display()),
    )
    .map_err(|error| error.to_string())?;
    Ok(program)
}

fn version_of(real: &Path) -> Result<String, String> {
    let output =
        Command::new(real).args(["version", "--json"]).output().map_err(|error| error.to_string())?;
    let json: Value = serde_json::from_slice(&output.stdout).map_err(|error| error.to_string())?;
    json["version"].as_str().map(str::to_owned).ok_or("the engine did not say its version".into())
}

/// When this program is a made-up engine (its name is `rwgpu` and the file beside it says what it
/// plays), play it and say how it ended. Otherwise None, and the program is xtask.
pub fn as_made_up_engine() -> Option<ExitCode> {
    let me = std::env::current_exe().ok()?;
    if me.file_stem()? != "rwgpu" {
        return None;
    }
    let text = std::fs::read_to_string(me.with_file_name(MADE_UP)).ok()?;
    let field = |key: &str| {
        text.lines()
            .find_map(|line| line.strip_prefix(&format!("{key}=")).map(str::to_owned))
            .unwrap_or_default()
    };
    let args: Vec<String> = std::env::args().skip(1).collect();
    let command = args.first().cloned().unwrap_or_default();
    let real = PathBuf::from(field("real"));
    let on_project = matches!(command.as_str(), "check" | "test" | "inspect" | "shot" | "run");
    let here = std::env::current_dir().ok()?;
    let copy = std::env::temp_dir().join(format!("gs16x-made-up-{}", std::process::id()));
    let folder = if on_project {
        let _ = std::fs::remove_dir_all(&copy);
        if copy_project(&here, &copy, &field("accepts"), &field("real_minor")).is_err() {
            return Some(ExitCode::from(2));
        }
        copy.clone()
    } else {
        here
    };
    let output = Command::new(&real).args(&args).current_dir(&folder).output().ok()?;
    let _ = std::fs::remove_dir_all(&copy);
    let Ok(mut json) = serde_json::from_slice::<Value>(&output.stdout) else {
        print!("{}", String::from_utf8_lossy(&output.stdout));
        return Some(ExitCode::from(output.status.code().unwrap_or(2) as u8));
    };
    let version = field("version");
    // A project it makes asks for its own version, as the real one's asks for the real one's.
    if command == "new"
        && output.status.success()
        && let Some(made) = args.get(1)
    {
        let file = Path::new(made).join("rwgpu.toml");
        if let Ok(text) = std::fs::read_to_string(&file) {
            let minor: String = version.split('.').take(2).collect::<Vec<_>>().join(".");
            let wanted = format!("engine = \"{}\"", field("real_minor"));
            let _ = std::fs::write(&file, text.replacen(&wanted, &format!("engine = \"{minor}\""), 1));
        }
    }
    json["rwgpu"] = Value::String(version.clone());
    if command == "version" {
        json["version"] = Value::String(version);
    }
    let mut code = output.status.code().unwrap_or(2) as u8;
    if command == "test" && field("breaks") == "true" {
        let count = json["tests"].as_array().map_or(0, Vec::len);
        for test in json["tests"].as_array_mut().into_iter().flatten() {
            test["ok"] = Value::Bool(false);
        }
        json["passed"] = Value::from(0);
        json["failed"] = Value::from(count);
        json["ok"] = Value::Bool(false);
        code = 1;
    }
    println!("{}", serde_json::to_string_pretty(&json).unwrap_or_default());
    Some(ExitCode::from(code))
}

/// The project without the engine's output and the studio's folder, with the accepted key made a
/// comment (the line kept, so line numbers stay) and the engine's version the real one's.
fn copy_project(from: &Path, to: &Path, accepts: &str, real_minor: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name == "out" || name.starts_with('.') {
            continue;
        }
        let target = to.join(&name);
        if entry.file_type()?.is_dir() {
            copy_project(&entry.path(), &target, accepts, real_minor)?;
        } else if name.ends_with(".toml") {
            let text = std::fs::read_to_string(entry.path())?;
            let lines: Vec<String> = text
                .lines()
                .map(|line| {
                    let key = line.split('=').next().unwrap_or("").trim();
                    if !accepts.is_empty() && key == accepts && line.contains('=') {
                        format!("# {accepts}: accepted by the made-up engine")
                    } else if name == "rwgpu.toml" && key == "engine" {
                        format!("engine = \"{real_minor}\"")
                    } else {
                        line.to_owned()
                    }
                })
                .collect();
            std::fs::write(&target, lines.join("\n") + "\n")?;
        } else {
            std::fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

/// Every file of a project with its bytes, the engine's output and the studio's snapshots aside.
fn files_of(root: &Path) -> Result<BTreeMap<String, Vec<u8>>, String> {
    fn walk(root: &Path, folder: &Path, into: &mut BTreeMap<String, Vec<u8>>) -> std::io::Result<()> {
        for entry in std::fs::read_dir(folder)? {
            let entry = entry?;
            let path = entry.path();
            let relative =
                path.strip_prefix(root).map(|r| r.to_string_lossy().replace('\\', "/")).unwrap_or_default();
            // The engine's own output, and the studio's snapshots, which record the move.
            if relative == "out" || relative == ".gamestudio16x/snapshots" {
                continue;
            }
            if entry.file_type()?.is_dir() {
                walk(root, &path, into)?;
            } else {
                into.insert(relative, std::fs::read(&path)?);
            }
        }
        Ok(())
    }
    let mut files = BTreeMap::new();
    walk(root, root, &mut files).map_err(|error| error.to_string())?;
    Ok(files)
}

fn copy_folder(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::create_dir_all(to).map_err(|error| error.to_string())?;
    for entry in std::fs::read_dir(from).map_err(|error| error.to_string())? {
        let entry = entry.map_err(|error| error.to_string())?;
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_folder(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), &target).map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}

/// A temporary folder of this run, removed when it ends.
struct Work(PathBuf);

impl Work {
    fn new() -> Result<Work, String> {
        let stamp = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_nanos();
        let folder = std::env::temp_dir().join(format!("gs16x-dry-run-{}-{stamp}", std::process::id()));
        std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
        folder.canonicalize().map(Work).map_err(|error| error.to_string())
    }
}

impl Drop for Work {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
