use std::cell::RefCell;
use std::time::{Duration, UNIX_EPOCH};

use super::*;
use crate::test_channel::{self, Scripted};

const DAY: u64 = 1_796_083_200; // 2026-12-01

fn form() -> ReportForm {
    ReportForm {
        kind: Kind::Limit,
        title: "A scene cannot say its mood".into(),
        need: "Each level sets a calm or a tense mood.".into(),
        repro: Repro::Check,
        expected: "The key is accepted.".into(),
        actual: "The key is refused.".into(),
        workaround: Some("The mood is written in the scene's notes.".into()),
        notes: "Found while building a level.".into(),
        template: None,
        limit: None,
    }
}

struct Setup {
    _folders: (tempfile::TempDir, tempfile::TempDir),
    root: PathBuf,
    small: PathBuf,
    desk: Desk,
    way: Scripted,
}

fn setup(at: u64) -> Setup {
    let games = tempfile::tempdir().unwrap();
    let config = tempfile::tempdir().unwrap();
    let root = test_channel::project(games.path(), "moon_base");
    let small = root.join(".gamestudio16x/reports/mood");
    std::fs::create_dir_all(small.join("scenes")).unwrap();
    std::fs::write(small.join("game.toml"), "name = \"repro\"\nengine = \"0.8\"\n").unwrap();
    std::fs::write(small.join("scenes/main.toml"), "[scene]\nmood = \"calm\" # refused\n").unwrap();
    let clock: Clock = Arc::new(move || UNIX_EPOCH + Duration::from_secs(at));
    let installation = Installation { studio: "0.2.0".into(), system: "macos-aarch64".into() };
    let desk = Desk::with(config.path(), clock, installation);
    Setup { _folders: (games, config), root, small, desk, way: Scripted::default() }
}

fn private(setup: &Setup) -> Private {
    private_of(&setup.root, &setup.way, &["moon_base".into()], &form())
}

/// A sender that keeps what it was asked to open.
struct Kept(RefCell<Vec<String>>);

impl Sender for Kept {
    fn send(&self, filing: &Filing) -> Result<Sent, Failure> {
        let browser = Browser {
            open: |address: &str| {
                self.0.borrow_mut().push(address.to_owned());
                Ok(())
            },
        };
        browser.send(filing)
    }
}

#[test]
fn a_draft_holds_the_exact_text_the_codes_the_engine_printed_and_the_fingerprint() {
    let s = setup(DAY);
    let draft = s.desk.draft_from(&s.root, &s.way, &s.small, &form(), &private(&s)).value().unwrap();
    assert_eq!(draft.codes, ["E9"]);
    assert_eq!(draft.command, "engine check . --json");
    assert_eq!(
        draft.fingerprint,
        fingerprint::fingerprint(Kind::Limit, "0.8.1", &["E9".into()], "engine check --json")
    );
    assert!(
        draft.body.contains("```toml file=scenes/main.toml\n[scene]\nmood = \"calm\" # refused\n```"),
        "{}",
        draft.body
    );
    assert!(draft.body.contains("Each level sets a calm or a tense mood."));
    assert_eq!(draft.characters, draft.body.chars().count());
    assert!(
        (draft.leaks.is_empty(), draft.stops.is_empty(), draft.fits_in_address, draft.signed)
            == (true, true, true, false),
        "{draft:?}"
    );
    assert_eq!(draft.channel, "the test engine's issues");
    assert_eq!(s.desk.drafts(&s.root), std::slice::from_ref(&draft));
    assert_eq!(s.desk.get(&draft.id).value().unwrap(), draft);
}

#[test]
fn a_small_project_that_carries_the_games_name_or_its_files_is_stopped_before_it_is_shown() {
    let s = setup(DAY);
    std::fs::write(s.small.join("game.toml"), "name = \"moon_base\"\nengine = \"0.8\"\n").unwrap();
    let draft = s.desk.draft_from(&s.root, &s.way, &s.small, &form(), &private(&s)).value().unwrap();
    assert_eq!(draft.leaks.iter().map(|leak| leak.kind).collect::<Vec<_>>(), [guard::LeakKind::GameName]);
    assert_eq!(draft.stops.len(), 1);
    assert!(draft.stops[0].starts_with("The text holds what must never leave this computer (1 found)"));
    let kept = Kept(RefCell::new(Vec::new()));
    let Answer::Failed { error } = s.desk.send(&draft.id, &draft.body, &s.way, &kept) else { panic!() };
    assert!(error.message.starts_with("The text holds"), "{}", error.message);
    assert!(kept.0.borrow().is_empty(), "nothing was opened");
    // Typed by the producer, the name is theirs to give.
    let mut typed = form();
    typed.notes = "My game moon_base needs this.".into();
    let private = private_of(&s.root, &s.way, &["moon_base".into()], &typed);
    assert!(s.desk.draft_from(&s.root, &s.way, &s.small, &typed, &private).value().unwrap().leaks.is_empty());
}

#[test]
fn nothing_is_sent_unless_the_text_on_the_screen_is_the_reports_text() {
    let s = setup(DAY);
    let draft = s.desk.draft_from(&s.root, &s.way, &s.small, &form(), &private(&s)).value().unwrap();
    let kept = Kept(RefCell::new(Vec::new()));
    let Answer::Failed { error } = s.desk.send(&draft.id, &format!("{} ", draft.body), &s.way, &kept) else {
        panic!()
    };
    assert_eq!(error.message, "The text on the screen is not this report's text, so nothing was sent.");
    assert!(kept.0.borrow().is_empty());
    assert!(matches!(s.desk.send("nothing", &draft.body, &s.way, &kept), Answer::Failed { .. }));

    let sent = s.desk.send(&draft.id, &draft.body, &s.way, &kept).value().unwrap();
    assert_eq!((sent.how, sent.paste, sent.issue.as_deref()), (SentHow::OpenedInBrowser, false, None));
    let opened = kept.0.borrow().clone();
    assert_eq!(opened, [s.way.new_issue_page(&draft.title, &draft.body, Kind::Limit)]);
    let entry = s.desk.ledger().find(&draft.fingerprint).unwrap().unwrap();
    assert_eq!((entry.state, entry.on.as_str()), (EntryState::Opened, "2026-12-01"));
    assert!(s.desk.drafts(&s.root).is_empty(), "a sent report waits no more");
}

#[test]
fn a_text_too_long_for_the_address_goes_by_the_clipboard() {
    let s = setup(DAY);
    let mut long = form();
    long.notes = "word ".repeat(2_000);
    let private = private_of(&s.root, &s.way, &["moon_base".into()], &long);
    let draft = s.desk.draft_from(&s.root, &s.way, &s.small, &long, &private).value().unwrap();
    assert!(!draft.fits_in_address && draft.stops.is_empty());
    let kept = Kept(RefCell::new(Vec::new()));
    let sent = s.desk.send(&draft.id, &draft.body, &s.way, &kept).value().unwrap();
    assert!(sent.paste && sent.said.contains("paste it from the clipboard"));
    let opened = kept.0.borrow()[0].clone();
    assert!(opened.len() <= ADDRESS_LIMIT && opened.contains("clipboard"), "{opened}");
}

#[test]
fn the_address_limit_is_2000_bytes_on_windows_and_8192_elsewhere() {
    assert_eq!((address_limit(true), address_limit(false)), (2_000, 8_192));
    assert_eq!(ADDRESS_LIMIT, address_limit(cfg!(windows)));
    // A report between the two: opened whole on macOS and Linux, by the clipboard on Windows. The
    // gate runs this on all three systems.
    let s = setup(DAY);
    // The report of the other tests is short enough to open whole on every system.
    let short = s.desk.draft_from(&s.root, &s.way, &s.small, &form(), &private(&s)).value().unwrap();
    let page = s.way.new_issue_page(&short.title, &short.body, Kind::Limit);
    assert!(page.len() <= address_limit(true), "{} bytes", page.len());
    let mut middling = form();
    middling.notes = "word ".repeat(300);
    let private = private_of(&s.root, &s.way, &["moon_base".into()], &middling);
    let draft = s.desk.draft_from(&s.root, &s.way, &s.small, &middling, &private).value().unwrap();
    let whole = s.way.new_issue_page(&draft.title, &draft.body, Kind::Limit);
    assert!((2_000..8_192).contains(&whole.len()), "{} bytes", whole.len());
    assert_eq!(draft.fits_in_address, !cfg!(windows));
    let kept = Kept(RefCell::new(Vec::new()));
    let sent = s.desk.send(&draft.id, &draft.body, &s.way, &kept).value().unwrap();
    assert_eq!(sent.paste, cfg!(windows));
    let opened = kept.0.borrow()[0].clone();
    assert!(opened.len() <= ADDRESS_LIMIT, "{} bytes", opened.len());
    assert_eq!(opened == whole, !cfg!(windows));
}

#[test]
fn a_desk_given_another_address_limit_drafts_and_sends_by_it() {
    // On any system: the Windows limit and the limit of macOS and Linux, each held to by the draft
    // and by the send.
    for (limit, whole) in [(address_limit(true), false), (address_limit(false), true)] {
        let Setup { _folders, root, small, desk, way } = setup(DAY);
        let desk = desk.with_address_limit(limit);
        let mut middling = form();
        middling.notes = "word ".repeat(300);
        let private = private_of(&root, &way, &["moon_base".into()], &middling);
        let draft = desk.draft_from(&root, &way, &small, &middling, &private).value().unwrap();
        assert_eq!(draft.fits_in_address, whole, "limit {limit}");
        let kept = Kept(RefCell::new(Vec::new()));
        let sent = desk.send(&draft.id, &draft.body, &way, &kept).value().unwrap();
        assert_eq!(sent.paste, !whole, "limit {limit}");
        let opened = kept.0.borrow()[0].clone();
        assert_eq!(opened == way.new_issue_page(&draft.title, &draft.body, Kind::Limit), whole);
        assert!(opened.len() <= limit, "{} bytes", opened.len());
    }
}

#[test]
fn a_body_over_the_limit_is_stopped() {
    let s = setup(DAY);
    let mut huge = form();
    huge.notes = "x".repeat(BODY_LIMIT);
    let private = private_of(&s.root, &s.way, &["moon_base".into()], &huge);
    let draft = s.desk.draft_from(&s.root, &s.way, &s.small, &huge, &private).value().unwrap();
    assert!(draft.characters > BODY_LIMIT);
    assert!(draft.stops.iter().any(|stop| stop.contains("a report stays under 60000")), "{:?}", draft.stops);
}

#[test]
fn a_few_a_day_and_the_count_starts_again_the_next_day() {
    let config = tempfile::tempdir().unwrap();
    let ledger = Ledger::new(config.path());
    for n in 0..PER_DAY {
        ledger
            .record(Entry {
                fingerprint: format!("sha256:{n}"),
                title: "t".into(),
                state: EntryState::Opened,
                on: "2026-12-01".into(),
                issue: String::new(),
                project: String::new(),
            })
            .unwrap();
    }
    for (at, stopped) in [(DAY + 3600, true), (DAY + 86_400, false)] {
        let mut s = setup(at);
        s.desk = Desk::with(
            config.path(),
            Arc::new(move || UNIX_EPOCH + Duration::from_secs(at)),
            Installation::here(),
        );
        let draft = s.desk.draft_from(&s.root, &s.way, &s.small, &form(), &private(&s)).value().unwrap();
        assert_eq!(
            draft.stops.iter().any(|stop| stop.contains("the most it sends in a day")),
            stopped,
            "{:?}",
            draft.stops
        );
    }
}

#[test]
fn a_declined_fault_is_not_asked_about_again_and_a_filed_one_is_not_filed_twice() {
    let s = setup(DAY);
    let draft = s.desk.draft_from(&s.root, &s.way, &s.small, &form(), &private(&s)).value().unwrap();
    s.desk.decline(&draft.id).value().unwrap();
    assert!(s.desk.drafts(&s.root).is_empty());
    let Answer::Failed { error } = s.desk.draft_from(&s.root, &s.way, &s.small, &form(), &private(&s)) else {
        panic!()
    };
    assert_eq!(
        error.message,
        "The producer declined this report on 2026-12-01. The studio does not ask again for this fault."
    );

    let s = setup(DAY);
    let draft = s.desk.draft_from(&s.root, &s.way, &s.small, &form(), &private(&s)).value().unwrap();
    let kept = Kept(RefCell::new(Vec::new()));
    s.desk.send(&draft.id, &draft.body, &s.way, &kept).value().unwrap();
    // Opened, not known to be filed: it may be opened again, and the draft says when it was.
    let again = s.desk.draft_from(&s.root, &s.way, &s.small, &form(), &private(&s)).value().unwrap();
    assert_eq!(again.before.as_ref().map(|entry| entry.state), Some(EntryState::Opened));
    assert!(again.stops.is_empty());
    // The producer gives the issue's address: it is filed, and the workaround links to it.
    crate::workarounds::add(
        &s.root,
        crate::workarounds::NewWorkaround {
            need: "The producer's need, in words.".into(),
            limit: "What the engine cannot do, in words.".into(),
            engine: String::new(),
            by: String::new(),
            issue: String::new(),
            fingerprint: draft.fingerprint.clone(),
            what: "notes".into(),
            files: vec!["scenes/main.toml".into()],
            proof: "tests/walk.toml".into(),
        },
    )
    .unwrap();
    let Answer::Failed { error } =
        s.desk.record_issue(&s.root, &s.way, &draft.fingerprint, "https://elsewhere.org/issues/3")
    else {
        panic!()
    };
    assert!(error.message.starts_with("That is not the address of an issue of"));
    let issue = s
        .desk
        .record_issue(&s.root, &s.way, &draft.fingerprint, " https://example.org/engine/issues/41 ")
        .value()
        .unwrap();
    assert_eq!(issue, "https://example.org/engine/issues/41");
    assert_eq!(crate::workarounds::read(&s.root).unwrap()[0].issue, issue);
    let filed = s.desk.draft_from(&s.root, &s.way, &s.small, &form(), &private(&s)).value().unwrap();
    assert_eq!(
        filed.stops,
        [
            "This fault is already filed as https://example.org/engine/issues/41. The studio files nothing new for it."
        ]
    );
    assert!(matches!(s.desk.send(&filed.id, &filed.body, &s.way, &kept), Answer::Failed { .. }));
    assert_eq!(kept.0.borrow().len(), 1, "opened once, never again");
}

#[test]
fn a_report_about_a_reported_limit_ties_the_limit_to_its_fingerprint_and_then_its_issue() {
    let s = setup(DAY);
    let limit = crate::workarounds::add(
        &s.root,
        crate::workarounds::NewWorkaround {
            need: "Each level sets a mood.".into(),
            limit: "A scene cannot say its mood.".into(),
            engine: "0.8.1".into(),
            by: String::new(),
            issue: String::new(),
            fingerprint: String::new(),
            what: "notes".into(),
            files: vec!["scenes/main.toml".into()],
            proof: "tests/walk.toml".into(),
        },
    )
    .unwrap();
    let about = ReportForm { limit: Some(limit.id.clone()), ..form() };
    let private = private_of(&s.root, &s.way, &["moon_base".into()], &about);
    let draft = s.desk.draft_from(&s.root, &s.way, &s.small, &about, &private).value().unwrap();
    assert_eq!(crate::workarounds::read(&s.root).unwrap()[0].fingerprint, draft.fingerprint);
    let kept = Kept(RefCell::new(Vec::new()));
    s.desk.send(&draft.id, &draft.body, &s.way, &kept).value().unwrap();
    s.desk
        .record_issue(&s.root, &s.way, &draft.fingerprint, "https://example.org/engine/issues/7")
        .value()
        .unwrap();
    assert_eq!(crate::workarounds::read(&s.root).unwrap()[0].issue, "https://example.org/engine/issues/7");
    let nothing = ReportForm { limit: Some("l-0099".into()), ..form() };
    let Answer::Failed { error } = s.desk.draft_from(&s.root, &s.way, &s.small, &nothing, &private) else {
        panic!()
    };
    assert_eq!(error.message, "There is no reported limit `l-0099`.");
}

#[test]
fn a_form_without_a_title_or_a_need_is_refused() {
    let s = setup(DAY);
    for broken in [
        ReportForm { title: " ".into(), ..form() },
        ReportForm { title: "two\nlines".into(), ..form() },
        ReportForm { need: String::new(), ..form() },
    ] {
        assert!(matches!(
            s.desk.draft_from(&s.root, &s.way, &s.small, &broken, &private(&s)),
            Answer::Failed { .. }
        ));
    }
}

#[test]
fn a_page_that_is_not_https_is_not_opened() {
    struct Plain;
    let opened = RefCell::new(0);
    let browser = Browser {
        open: |_: &str| {
            *opened.borrow_mut() += 1;
            Ok(())
        },
    };
    let way = Scripted::default();
    let _ = Plain;
    let filing =
        Filing { title: "t", body: "b", kind: Kind::Bug, channel: &way, address_limit: ADDRESS_LIMIT };
    assert!(browser.send(&filing).is_ok());
    struct Http(Scripted);
    impl Channel for Http {
        fn name(&self) -> String {
            self.0.name()
        }
        fn command(&self, repro: Repro) -> String {
            self.0.command(repro)
        }
        fn report_files(&self, folder: &Path) -> Result<Vec<String>, Failure> {
            self.0.report_files(folder)
        }
        fn body(&self, report: &Report) -> String {
            self.0.body(report)
        }
        fn new_issue_page(&self, _: &str, _: &str, _: Kind) -> String {
            "http://example.org/new".into()
        }
        fn issue_address(&self, number: u64) -> String {
            self.0.issue_address(number)
        }
        fn issue_number(&self, address: &str) -> Option<u64> {
            self.0.issue_number(address)
        }
        fn marks(&self, id: &str, issue: Option<u64>) -> crate::channel::Marks {
            self.0.marks(id, issue)
        }
        fn releases(&self) -> Result<String, String> {
            self.0.releases()
        }
        fn release(&self, answer: &str) -> Result<crate::channel::ReleaseNotes, Failure> {
            self.0.release(answer)
        }
        fn satisfies(&self, installed: &str, wanted: &str) -> bool {
            self.0.satisfies(installed, wanted)
        }
        fn set_engine(&self, project: &Path, version: &str) -> Result<bool, Failure> {
            self.0.set_engine(project, version)
        }
    }
    let http = Http(Scripted::default());
    let filing =
        Filing { title: "t", body: "b", kind: Kind::Bug, channel: &http, address_limit: ADDRESS_LIMIT };
    assert!(browser.send(&filing).is_err());
    assert_eq!(*opened.borrow(), 1);
}

#[test]
fn the_draft_of_a_small_project_under_the_studios_folder_by_name() {
    let s = setup(DAY);
    let cache = tempfile::tempdir().unwrap();
    let ways: Vec<Arc<dyn Way>> = vec![Arc::new(Scripted::default())];
    let project = OpenProject::open(&s.root, &ways, cache.path()).unwrap();
    let draft = s.desk.draft(&project, "mood", &form()).value().unwrap();
    assert_eq!(draft.codes, ["E9"]);
    for bad in ["../x", "", "a b", "none"] {
        assert!(matches!(s.desk.draft(&project, bad, &form()), Answer::Failed { .. }), "{bad}");
    }
}
