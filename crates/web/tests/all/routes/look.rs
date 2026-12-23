//! The views of the tool `look`, as the engine's loop asks for them ([`web::look::Looking`]): each worked out from a
//! driver over a store of items added here, in the words of the repository's file of the tool, read as the engine reads
//! the files beside the flows. The trial flow is given a card of its request, as the repository's flows have cards.

use std::path::Path;

use serde_json::Value;
use service::{HostBranch, HostRead, OpenPull, Views};
use store::{ItemNumber, Store, WorkNumber};
use web::look::Looking;

use crate::routes::{START, levels, project_slots, projects, times, trial_dir, trial_has};

const S: u64 = 1000;

/// The file of the tool as the engine reads it beside the repository's flows.
pub(super) fn tool() -> flow::agents::Tool {
    let mut beside = repo_flows::beside();
    beside.tools.remove("look").expect("the tool `look` has a file")
}

/// The views in the words of the tool's file, its bounds changed by `bound`.
pub(super) fn looking(bound: impl FnOnce(&mut flow::agents::ViewBounds)) -> Looking {
    let mut tool = tool();
    bound(tool.bounds.as_mut().expect("the file gives bounds"));
    looking_with(tool)
}

pub(super) fn looking_with(tool: flow::agents::Tool) -> Looking {
    let standing = service::Standing::cell(levels(), projects(), times());
    Looking::live(tool, standing, service::Swap::new(account_programs())).expect("the views are made")
}

/// The model the rounds of the tests ran on.
pub(super) fn opus() -> work::RanOn {
    work::RanOn {
        program: "claude".to_string(),
        level: "2".to_string(),
        model: "opus".to_string(),
        effort: None,
        directory: None,
        account: None,
    }
}

/// A new directory, in memory where the system keeps files there: a store in it waits on no disk, as the driver's own
/// tests keep theirs. A test that writes the store hundreds of times takes this in place of `tempfile::tempdir`.
pub(super) fn in_memory_dir() -> tempfile::TempDir {
    let in_memory = Path::new("/dev/shm");
    let dir = if in_memory.is_dir() {
        tempfile::tempdir_in(in_memory)
    } else {
        tempfile::tempdir()
    };
    dir.expect("a directory for the store")
}

/// The agents' programs the views say of an account's usage by: claude's, which says usage, and codex's, which says it
/// of an account of a login and not of one of an API key.
pub(super) fn account_programs() -> Vec<service::AccountProgram> {
    let program = |name: &str, usage_by_token, usage_by_login| service::AccountProgram {
        name: name.to_string(),
        adding: String::new(),
        life_ms: None,
        login_command: None,
        usage_by_token,
        usage_by_login,
        pricing: service::Pricing {
            written_short: 1.25,
            written_long: 2.0,
            output: Some(5.0),
            read_most: 0.1,
            reports_cost: true,
        },
    };
    vec![program("claude", true, true), program("codex", false, true)]
}

/// A driver over a new store, with the trial flow, its card showing the request, and the flow of what only delivers.
/// The account `in-use` of claude is added and taken.
pub(super) fn opened() -> (tempfile::TempDir, driver::Driver) {
    opened_with(|store| crate::routes::with_account_in_use(store, "claude"))
}

/// [`opened`], over a store that `with` has changed: one with no account, where `with` changes nothing.
pub(super) fn opened_with(with: impl FnOnce(Store) -> Store) -> (tempfile::TempDir, driver::Driver) {
    let dir = tempfile::tempdir().unwrap();
    let store = with(Store::open(dir.path().join("store.sqlite")).unwrap());
    (dir, driver_over(store))
}

pub(super) fn driver_over(store: Store) -> driver::Driver {
    let mut source = flow::read(&trial_dir().join("flow")).unwrap();
    source.flow = source.flow.replacen("order = [", "card = [\"request\"]\norder = [", 1);
    let flow = flow::compile(&source, &trial_has(&flow::Source::default())).unwrap();
    let policy = driver::Policy {
        samples: 2,
        program: Some("claude".to_string()),
        model_of: Box::new(|_, model| model.to_string()),
        model: Box::new(|_, _, _| Some(opus().model)),
        new_session_at: Box::new(|_, _, _| None),
        changed: None,
        warm: Default::default(),
    };
    let (driver, _) = driver::Driver::open(
        Box::new(store),
        vec![flow, repo_flows::home(), repo_flows::deliver()],
        project_slots(10),
        Some(policy),
        work::Time(START),
        driver::Launch::new("test", &["claude"]),
    )
    .unwrap();
    driver
}

/// A root of the project's tree, as the owner adds one, that only delivers.
pub(super) fn home(driver: &mut driver::Driver, project: &str) -> ItemNumber {
    let new = driver::NewItem {
        title: format!("Deliver {project}"),
        level: Some("2".to_string()),
        default_level: "2".to_string(),
        project: project.to_string(),
        flow: "home".to_string(),
        root: true,
        ..driver::NewItem::default()
    };
    driver.add(work::Time(START), new, &work::Actor::Owner).unwrap().0
}

/// An item of the trial flow with this request, added by the owner under these items and depending on those.
pub(super) fn add(
    driver: &mut driver::Driver,
    (title, project, request): (&str, &str, &str),
    under: &[ItemNumber],
    depends_on: &[ItemNumber],
) -> (ItemNumber, WorkNumber) {
    let new = driver::NewItem {
        title: title.to_string(),
        level: Some("2".to_string()),
        default_level: "2".to_string(),
        project: project.to_string(),
        depends_on: depends_on.to_vec(),
        flow: "trial".to_string(),
        writes: vec![driver::FirstWrite {
            block: decide::BlockId("request".to_string()),
            content: request.to_string(),
            value: None,
        }],
        under: under.to_vec(),
        ..driver::NewItem::default()
    };
    let (item, work, _, _) = driver.add(work::Time(START), new, &work::Actor::Owner).unwrap();
    (item, work)
}

/// The driver takes what happened to the work at this time.
pub(super) fn happened(driver: &mut driver::Driver, at: u64, work: WorkNumber, event: engine::Event) {
    driver.happened(work::Time(at), work, event).unwrap();
}

/// The work's item is opened in the running scope, and its plan's round hands in the plan.
pub(super) fn planned(driver: &mut driver::Driver, at: u64, work: WorkNumber) {
    crate::routes::open_work(driver, work::Time(at), work);
    let run = (driver.pending().into_iter())
        .find_map(|todo| match todo.effect {
            engine::Effect::Round { run, .. } if todo.work == work => Some(run),
            _ => None,
        })
        .expect("a round of the plan is given");
    happened(
        driver,
        at,
        work,
        engine::Event::Ran {
            run,
            attempt: 1,
            on: opus(),
        },
    );
    let plan = engine::Handed {
        block: decide::BlockId("plan".to_string()),
        content: "The plan.".to_string(),
        matters: true,
        value: None,
    };
    let returned = engine::Event::Returned {
        run,
        came: engine::Came::hands_in(vec![plan]),
        spent: engine::Spent::NOTHING,
    };
    happened(driver, at + 10 * S, work, returned);
}

/// What the views give at this time, asked by a work of an item of this project.
pub(super) fn look(driver: &driver::Driver, looking: &Looking, at: u64, project: &str, input: &str) -> String {
    looking.look(driver, work::Time(at), (WorkNumber(1), Some(project)), input, None)
}

/// What the views give at this time, asked by a work of an item of this project, with what its host said.
fn look_hosted(driver: &driver::Driver, looking: &Looking, at: u64, host: &HostRead, input: &str) -> String {
    let asking = (WorkNumber(1), Some(host.project.as_str()));
    looking.look(driver, work::Time(at), asking, input, Some(host))
}

/// What a result gives under the heading of its first view.
pub(super) fn first_view(result: &str) -> &str {
    let (_, after) = result.split_once("\n## ").expect("a view is given");
    let (_, view) = after.split_once('\n').expect("the view has a heading");
    view
}

/// The view a note that says what is cut asks for the rest by, as a request of one view.
pub(super) fn asked_in(text: &str) -> Option<String> {
    let (_, after) = text.rsplit_once("ask `")?;
    let (ask, _) = after.split_once('`')?;
    Some(format!("[{ask}]"))
}

/// The view of the request, as the result names it.
fn named(view: &str) -> String {
    serde_json::from_str::<Value>(view).unwrap().to_string()
}

// A question the architect took back is read with that and the reason, not as one the owner still owes an answer.
// Fails where the talk gives the question alone.
#[test]
fn an_items_talk_says_a_withdrawn_question_with_its_reason() {
    let (_dir, mut driver) = opened();
    let trial = home(&mut driver, "trial");
    let (a, work) = add(
        &mut driver,
        ("Write the greeting", "trial", "Greet the user."),
        &[trial],
        &[],
    );
    let architect = work::Acted::by(work::Actor::Architect {
        project: "trial".to_string(),
        work: 1,
        run: decide::RunId(2),
        call: decide::HaltId(3),
    });
    let question = serde_json::from_value(serde_json::json!({
        "version": 1,
        "ask": "Which greeting?",
        "options": [
            {"does": "Say hello", "follows": "Short."},
            {"does": "Say good morning", "follows": "Longer."}
        ],
        "recommends": 1,
        "why": "Short reads well."
    }))
    .expect("the question reads");
    let events = [
        engine::Event::AskedInTalk { question },
        engine::Event::WithdrewInTalk {
            message: 1,
            reason: "Another answer settled it.".to_string(),
        },
    ];
    for (n, event) in (1..).zip(events) {
        driver
            .happened_by(work::Time(START + n * S), work, Some(&architect), event)
            .unwrap();
    }
    let input = format!(r#"[{{"item": {}, "part": "talk"}}]"#, a.0);
    let result = look(&driver, &looking(|_| {}), START + 100 * S, "trial", &input);
    assert!(
        result.contains("Which greeting? (withdrawn: Another answer settled it.)"),
        "{result}"
    );
}

// The view of an item gives its parts in the design's order, each worked out as the page works it out: the head, what
// it does now, its talk numbered, the card's request, its other blocks with who wrote them, what depends on it, marking
// another project's item, its open questions, none here, its course, its pull request, none, and its runs; and its
// talk asked on its own from a byte goes on from there. Fails where a part is missing or out of order, or where a part
// asked from a byte gives what stands before it.
#[test]
fn an_items_view_gives_its_parts_in_order_and_a_part_asked_from_a_byte_goes_on_from_there() {
    let (_dir, mut driver) = opened();
    let trial = home(&mut driver, "trial");
    let other = home(&mut driver, "other");
    let (a, work) = add(
        &mut driver,
        ("Write the greeting", "trial", "Greet the user, please."),
        &[trial],
        &[],
    );
    let (b, _) = add(&mut driver, ("Use the greeting", "other", "Use it."), &[other], &[a]);
    let talked = |who, after, text: &str| engine::Event::Talked {
        to: if who == work::talk::Who::Owner {
            work::talk::Who::Architect
        } else {
            work::talk::Who::Owner
        },
        who,
        after,
        text: text.to_string(),
    };
    let owner = work::Acted::by(work::Actor::Owner);
    let session = work::Acted::by(work::Actor::Session("architect".to_string()));
    let architect = work::Acted::by(work::Actor::Architect {
        project: "trial".to_string(),
        work: 1,
        run: decide::RunId(2),
        call: decide::HaltId(3),
    });
    for (n, actor, side, after, text) in [
        (1, Some(&owner), work::talk::Who::Owner, 0, "Is this the right order?"),
        (2, Some(&session), work::talk::Who::Architect, 1, "Yes, it is."),
        (
            3,
            Some(&architect),
            work::talk::Who::Architect,
            1,
            "The plan can go on.",
        ),
        (
            4,
            None,
            work::talk::Who::Architect,
            1,
            "A message from before authors were kept.",
        ),
    ] {
        driver
            .happened_by(work::Time(START + n * S), work, actor, talked(side, after, text))
            .unwrap();
    }
    planned(&mut driver, START + 5 * S, work);
    let looking = looking(|_| {});
    let now = START + 100 * S;
    let result = look(&driver, &looking, now, "trial", &format!(r#"[{{"item": {}}}]"#, a.0));
    assert!(result.starts_with("Worked out at 2026-11-10T00:01:40Z."), "{result}");
    let view = first_view(&result);
    let head = format!(
        "#{} \"Write the greeting\": project trial, level 2, flow trial, tags none. Added by ",
        a.0
    );
    assert!(view.starts_with(&head), "{view}");
    let parts = [
        "\nNow: ",
        "\nTalk, 4 messages:\n- 1. the owner at 2026-11-10T00:00:01Z (1m 39s ago), having read to 0: owner to architect: Is this",
        "\n- 2. the session architect at ",
        "having read to 1: architect to owner: Yes, it is.",
        "\n- 3. the architect of trial at ",
        "\n- 4. someone who was not kept at ",
        "\nCard:\n### request, version 1, by ",
        "\nGreet the user, please.",
        "\nOther blocks:\n",
        "- plan: 1 versions, the latest 9 characters, by plan in run ",
        "\nDepends on:\n- none\nDepended on by:\n",
        &format!("- #{} \"Use the greeting\", of other", b.0),
        "\nOpen questions:\n- none",
        "\nCourse, ",
        "added, by the owner",
        "request written, by the owner",
        "\nPull request: none.\nFiles changed: not known",
        "\nRuns, ",
        ", plan: finished at ",
    ];
    let mut from = 0;
    for part in parts {
        let at = view[from..]
            .find(part)
            .unwrap_or_else(|| panic!("{part:?} is not after byte {from}: {view}"));
        from += at + part.len();
    }
    // The talk asked on its own, whole, and then from the byte of its second message on.
    let talk = |from: usize| {
        let input = format!(r#"[{{"item": {}, "part": "talk", "from": {from}}}]"#, a.0);
        look(&driver, &looking, now, "trial", &input)
    };
    let whole = talk(0);
    let whole = first_view(&whole);
    let body = whole.strip_prefix("Talk, 4 messages:\n").expect("the talk's head");
    let second = body.find("- 2. ").expect("the second message");
    let on = talk(second);
    let on = first_view(&on);
    assert!(
        on.starts_with("Talk, 4 messages:\n- 2. the session architect at "),
        "{on}"
    );
    assert!(!on.contains("Is this the right order?"), "{on}");
}

// A card datum longer than the bound of a datum is cut there, saying how many bytes are left and the part that gives
// the rest, so that the talk before it is given whole and the parts after it still have room; asked from there, the
// card goes on where the cut was. Fails where the card pushes the talk or the later parts out, passes its bound, or
// where the rest is asked from another byte.
#[test]
fn a_long_card_datum_is_cut_at_its_bound_after_the_whole_talk_and_the_rest_is_asked_from_there() {
    let (_dir, mut driver) = opened();
    let trial = home(&mut driver, "trial");
    let request: String = (1..=600)
        .map(|n| format!("Line {n:03} of the request, which is long enough to be cut.\n"))
        .collect();
    let (a, work) = add(&mut driver, ("Write the greeting", "trial", &request), &[trial], &[]);
    let said = engine::Event::Talked {
        to: work::talk::Who::Architect,
        who: work::talk::Who::Owner,
        after: 0,
        text: "Is this the right order?".to_string(),
    };
    happened(&mut driver, START + S, work, said);
    let looking = looking(|_| {});
    let datum = tool().bounds.expect("the file gives bounds").datum;
    let now = START + 10 * S;
    let result = look(&driver, &looking, now, "trial", &format!(r#"[{{"item": {}}}]"#, a.0));
    let view = first_view(&result);
    let talk = view.find("Is this the right order?").expect("the talk is given");
    let card = view.find("\nCard:\n").expect("the card is given");
    assert!(talk < card, "{view}");
    let given = &view[card..];
    let (piece, note) = given.split_once("\n(Cut here, ").expect("the card is cut");
    assert!(piece.len() <= datum + "\nCard:\n".len(), "{} bytes", piece.len());
    assert!(view.contains("\nOther blocks:\n"), "{view}");
    let next = asked_in(note).expect("the cut asks for the rest");
    let asked: Value = serde_json::from_str(&next).unwrap();
    assert_eq!(asked[0]["part"].as_str(), Some("card"), "{next}");
    let rest = look(&driver, &looking, now, "trial", &next);
    let rest = first_view(&rest);
    assert!(piece.contains("Line 001 ") && !rest.contains("Line 001 "), "{rest}");
    assert!(!piece.contains("Line 300 ") && rest.contains("Line 300 "), "{rest}");
}

// An item of another project than the asking work's gives no talk and no remark: its head says so, and its talk, asked
// on its own, says it again and gives no message; its title is marked with its project wherever another view names it.
// Fails where a message of another project's talk is given to the architect of this one.
#[test]
fn an_item_of_another_project_gives_no_talk_and_says_so() {
    let (_dir, mut driver) = opened();
    let trial = home(&mut driver, "trial");
    let (a, work) = add(
        &mut driver,
        ("Write the greeting", "trial", "Greet the user, please."),
        &[trial],
        &[],
    );
    let said = engine::Event::Talked {
        to: work::talk::Who::Architect,
        who: work::talk::Who::Owner,
        after: 0,
        text: "Keep this between us.".to_string(),
    };
    happened(&mut driver, START + S, work, said);
    let looking = looking(|_| {});
    let not_own = "Its talk and the remarks on its questions are not given: it is of another project.";
    for input in [
        format!(r#"[{{"item": {}}}]"#, a.0),
        format!(r#"[{{"item": {}, "part": "talk"}}]"#, a.0),
    ] {
        let result = look(&driver, &looking, START + 10 * S, "other", &input);
        assert!(result.contains(not_own), "{result}");
        assert!(!result.contains("Keep this between us."), "{result}");
    }
    let own = look(
        &driver,
        &looking,
        START + 10 * S,
        "trial",
        &format!(r#"[{{"item": {}}}]"#, a.0),
    );
    assert!(own.contains("Keep this between us.") && !own.contains(not_own), "{own}");
    let tree = look(
        &driver,
        &looking,
        START + 10 * S,
        "other",
        &format!(r#"[{{"items": {}}}]"#, a.0),
    );
    assert!(
        tree.contains(&format!("- #{} \"Write the greeting\", of trial: ", a.0)),
        "{tree}"
    );
}

// Automatic context gives the same bounded work details as an explicit item view.
// Only a deliberate read can include the talk. Another project's talk stays private.
#[test]
fn an_item_named_by_an_entry_is_given_as_the_view_gives_it_to_the_asking_works_project_or_to_another() {
    let (_dir, mut driver) = opened();
    let trial = home(&mut driver, "trial");
    let (a, work) = add(
        &mut driver,
        ("Write the greeting", "trial", "Greet the user, please."),
        &[trial],
        &[],
    );
    let said = engine::Event::Talked {
        to: work::talk::Who::Architect,
        who: work::talk::Who::Owner,
        after: 0,
        text: "Keep this between us.".to_string(),
    };
    happened(&mut driver, START + S, work, said);
    let looking = looking(|_| {});
    let now = START + 10 * S;
    let request = serde_json::json!([{ "item": a.0 }]).to_string();
    let given = |project: &str| looking.item(&driver, work::Time(now), (WorkNumber(1), Some(project)), a);
    let own = given("trial");
    assert!(own.starts_with("Worked out at 2026-11-10T00:00:10Z."), "{own}");
    assert!(
        own.contains("Write the greeting") && !own.contains("Keep this between us."),
        "{own}"
    );
    let explicit = look(&driver, &looking, now, "trial", &request);
    assert!(explicit.contains("Keep this between us."), "{explicit}");
    assert_eq!(given("other"), look(&driver, &looking, now, "other", &request));
    let not_own = "Its talk and the remarks on its questions are not given: it is of another project.";
    let other = given("other");
    assert!(
        other.contains(not_own) && !other.contains("Keep this between us."),
        "{other}"
    );
}

// A text past the bound of its view is cut, saying how many bytes are left and the view that gives the rest; asked by
// that view, the next piece goes on where the first ended, and the pieces together are the version whole. Fails where a
// piece passes the bound, where a byte is lost or given twice between pieces, or where a cut says a wrong count.
#[test]
fn a_view_past_its_bound_is_cut_and_says_how_to_go_on_and_the_next_request_goes_on_from_there() {
    let (_dir, mut driver) = opened();
    let trial = home(&mut driver, "trial");
    let request: String = (1..=200)
        .map(|n| format!("Line {n:03} of the request, which is long enough to be cut into pieces.\n"))
        .collect();
    let (a, _) = add(&mut driver, ("Write the greeting", "trial", &request), &[trial], &[]);
    let looking = looking(|bounds| bounds.text = 3000);
    let mut input = format!(r#"[{{"text": {}, "block": "request"}}]"#, a.0);
    let mut pieces = String::new();
    for asked in 1.. {
        assert!(asked < 20, "the pieces end");
        let result = look(&driver, &looking, START + 10 * S, "trial", &input);
        let view = first_view(&result);
        assert!(view.len() <= 3000, "{} bytes", view.len());
        let (head, body) = view.split_once('\n').expect("a head");
        let size = request.len();
        assert!(
            head.starts_with(&format!(
                "`request` of #{} \"Write the greeting\", version 1 of 1, by ",
                a.0
            )) && head.ends_with(&format!(", {size} bytes:")),
            "{head}"
        );
        let Some((piece, note)) = body.rsplit_once("\n(Cut here, ") else {
            pieces.push_str(body);
            break;
        };
        pieces.push_str(piece);
        let next = asked_in(note).expect("the cut asks for the rest");
        let from = serde_json::from_str::<Value>(&next).unwrap()[0]["from"]
            .as_u64()
            .expect("a byte") as usize;
        assert_eq!(from, pieces.len(), "the rest is asked from where the piece ended");
        assert!(
            note.starts_with(&format!("{} more bytes: ask `", size - from)),
            "{note}"
        );
        input = next;
    }
    assert_eq!(pieces, request.trim_end());
}

// A request of more views than one request holds runs the first ten and names the rest; and views past the bytes one
// request gives are not run and are named, the result within that bound. Fails where a view past either bound is run,
// or dropped unnamed.
#[test]
fn a_request_past_ten_views_or_past_its_bytes_names_what_it_did_not_run() {
    let (_dir, mut driver) = opened();
    let trial = home(&mut driver, "trial");
    let request: String = (1..=200).map(|n| format!("Line {n:03} of a long request.\n")).collect();
    let (a, _) = add(&mut driver, ("Write the greeting", "trial", &request), &[trial], &[]);
    let looking_all = looking(|_| {});
    let twelve = format!("[{}]", [r#"{"items": 0}"#; 12].join(", "));
    let result = look(&driver, &looking_all, START, "trial", &twelve);
    assert_eq!(result.matches("\n## ").count(), 10, "{result}");
    let view = named(r#"{"items": 0}"#);
    assert!(
        result.ends_with(&format!(
            "Not run, as one request gives at most 10 views: {view}, {view}."
        )),
        "{result}"
    );
    let looking = looking(|bounds| {
        bounds.total = 7000;
        bounds.text = 4000;
    });
    let texts = [
        format!(r#"{{"text": {}, "block": "request"}}"#, a.0),
        format!(r#"{{"text": {}, "block": "request", "from": 100}}"#, a.0),
        format!(r#"{{"item": {}}}"#, a.0),
    ];
    let result = look(&driver, &looking, START, "trial", &format!("[{}]", texts.join(", ")));
    assert!(result.len() <= 7000, "{} bytes: {result}", result.len());
    assert_eq!(result.matches("\n## ").count(), 2, "{result}");
    let not_run = format!(
        "Not run, as the views before them came to the 7000 bytes one request gives: {}. Ask for them in another \
         request.",
        named(&texts[2])
    );
    assert!(result.ends_with(&not_run), "{result}");
}

// The tree draws an item two items wait for once, whole, under its main dependent, and points to it under the other;
// another project's item one of them depends on is pointed to, marked, where it is drawn whole; and past its bound the
// tree folds its deepest levels, each folded item saying the view of the tree under it, which gives what was folded.
// Fails where an item is drawn whole twice or nowhere, where a view of the tree passes its bound, or where a folded
// item cannot be reached.
#[test]
fn the_tree_draws_an_item_several_wait_for_once_points_to_it_elsewhere_and_folds_past_its_bound() {
    let (_dir, mut driver) = opened();
    let trial = home(&mut driver, "trial");
    let other = home(&mut driver, "other");
    let (x, _) = add(&mut driver, ("Make the font", "other", "A font."), &[other], &[]);
    let (a, _) = add(&mut driver, ("Write the greeting", "trial", "Greet."), &[trial], &[x]);
    let (b, _) = add(&mut driver, ("Write the farewell", "trial", "Part."), &[trial], &[]);
    let (c, _) = add(&mut driver, ("Choose the words", "trial", "Words."), &[a, b], &[]);
    let (d, _) = add(&mut driver, ("List the words", "trial", "A list."), &[c], &[]);
    let main = driver.main_dependent(c).expect("the item has a main dependent");
    assert!(main == a || main == b, "{main}");
    let now = START + 60 * S;
    let looking_all = looking(|_| {});
    let result = look(&driver, &looking_all, now, "trial", r#"[{"items": 0}]"#);
    let view = first_view(&result);
    let lines: Vec<&str> = view.lines().collect();
    let item_line = |item: ItemNumber, title: &str| format!("- #{} \"{title}\": ", item.0);
    let whole_c: Vec<usize> = (0..lines.len())
        .filter(|at| lines[*at].contains(&item_line(c, "Choose the words")) && !lines[*at].contains(": drawn under "))
        .collect();
    assert_eq!(whole_c.len(), 1, "{view}");
    let main_title = if main == a {
        "Write the greeting"
    } else {
        "Write the farewell"
    };
    let pointer = format!(
        "{}drawn under #{} \"{main_title}\"",
        item_line(c, "Choose the words"),
        main.0
    );
    assert_eq!(lines.iter().filter(|line| line.contains(&pointer)).count(), 1, "{view}");
    let indent = |line: &str| line.len() - line.trim_start().len();
    let main_line = (lines.iter())
        .position(|line| line.contains(&item_line(main, main_title)))
        .expect("the main dependent's line");
    // Drawn whole under its main dependent, among the pointers beside it in that item's order: under the greeting,
    // after the pointer to the font, which the greeting came to depend on first.
    assert!(whole_c[0] > main_line, "{view}");
    let child = indent(lines[main_line]) + 2;
    assert_eq!(indent(lines[whole_c[0]]), child, "{view}");
    let before = &lines[main_line + 1..whole_c[0]];
    assert!(
        (before.iter()).all(|line| indent(line) == child && line.contains(": drawn under ")),
        "{view}"
    );
    let font = format!(
        "- #{} \"Make the font\", of other: drawn under #{} \"Deliver other\", of other",
        x.0, other.0
    );
    assert!(view.contains(&font), "{view}");
    assert_eq!(view.matches(&item_line(d, "List the words")).count(), 1, "{view}");
    // Bound one byte short of the whole tree, it folds, and each fold says the view that gives what it holds.
    let bound = view.len() - 1;
    let folding = looking(|bounds| bounds.items = bound);
    let result = look(&driver, &folding, now, "trial", r#"[{"items": 0}]"#);
    let folded = first_view(&result);
    assert!(folded.len() <= bound, "{} bytes", folded.len());
    assert!(!folded.contains(&item_line(d, "List the words")), "{folded}");
    let note = (folded.lines())
        .find(|line| line.contains("items under it folded: ask `"))
        .expect("a fold says how to ask for what it holds");
    let under = look(&driver, &looking_all, now, "trial", &asked_in(note).expect("a view"));
    assert!(under.contains(&item_line(d, "List the words")), "{under}");
}

/// A pull request open on the host of the project, updated at `updated`.
fn open_pull(number: u64, title: &str, branch: &str, draft: bool, updated: u64) -> OpenPull {
    OpenPull {
        number,
        title: title.to_string(),
        url: format!("https://github.com/o/r/pull/{number}"),
        branch: branch.to_string(),
        draft,
        updated,
    }
}

/// A branch on the host, at a commit named by forty times this letter, the branch of this work where its name is one.
fn host_branch(name: &str, letter: char, work: Option<WorkNumber>) -> HostBranch {
    HostBranch {
        name: name.to_string(),
        commit: letter.to_string().repeat(40),
        work,
    }
}

// The view of the host gives each open pull request, the smallest number first, with its branch, how long the host has
// seen nothing happen to it and the item whose work keeps it as its own; then the branches with no pull request and no
// item, each with the start of its commit's name. A work's own branch and a branch a pull request is on are not among
// them; the branch of a work the driver does not hold is. Fails where a branch with an item or a pull request is
// listed, or where the item of a pull request is not named.
#[test]
fn the_view_of_the_host_gives_the_open_pull_requests_with_their_items_and_the_branches_no_item_has() {
    let (_dir, mut driver) = opened();
    let trial = home(&mut driver, "trial");
    let (a, work) = add(&mut driver, ("Write the greeting", "trial", "Greet."), &[trial], &[]);
    let pulled = engine::Event::Pulled {
        number: 12,
        url: "https://github.com/o/r/pull/12".to_string(),
    };
    happened(&mut driver, START + S, work, pulled);
    let now = START + 3 * 86_400 * S;
    let host = HostRead {
        project: "trial".to_string(),
        pulls: Ok(Some(vec![
            open_pull(13, "Try a farewell", "farewell", true, now - 2 * 86_400 * S),
            open_pull(12, "Greet the user", "greet", false, now - 3_600 * S),
        ])),
        branches: Ok(Some(vec![
            host_branch("farewell", 'f', None),
            host_branch("greet", 'a', None),
            host_branch("old-idea", 'b', None),
            host_branch("work-1-0a1b2c3d", 'c', Some(work)),
            host_branch("work-99-0a1b2c3d", 'd', Some(WorkNumber(99))),
        ])),
    };
    let looking = looking(|_| {});
    let result = look_hosted(&driver, &looking, now, &host, r#"[{"pulls": 0}]"#);
    assert_eq!(
        first_view(&result),
        format!(
            "Open pull requests of trial, as its host said now, 2:\n\
             - PR12 \"Greet the user\", branch greet, still for 1h 00m: continued by {a} \"Write the greeting\"\n\
             - PR13 \"Try a farewell\" (draft), branch farewell, still for 2d 00h: no item continues it\n\
             Branches of trial on its host with no pull request and no item, 2:\n\
             - old-idea, at bbbbbbbbbbbb\n\
             - work-99-0a1b2c3d, at dddddddddddd"
        )
    );
}

// What the host could not say is said with why, never as none: the open pull requests not known, and then every
// branch with no item, with or without a pull request; a host with no pull requests and no branches apart from the
// local repository says so; a host not read for the request is said not read; and the view takes no number but 0.
// Fails where what the host could not say is read as none.
#[test]
fn the_view_of_the_host_says_what_the_host_could_not_say_and_never_takes_it_for_none() {
    let (_dir, mut driver) = opened();
    home(&mut driver, "trial");
    let looking = looking(|_| {});
    let refused = HostRead {
        project: "trial".to_string(),
        pulls: Err("HTTP 403: API rate limit exceeded".to_string()),
        branches: Ok(Some(vec![host_branch("greet", 'a', None)])),
    };
    let result = look_hosted(&driver, &looking, START, &refused, r#"[{"pulls": 0}]"#);
    assert_eq!(
        first_view(&result),
        "Open pull requests of trial: not known, as its host could not say: HTTP 403: API rate limit exceeded.\n\
         Branches of trial on its host with no item, 1, with or without a pull request:\n\
         - greet, at aaaaaaaaaaaa"
    );
    let local = HostRead {
        project: "trial".to_string(),
        pulls: Ok(None),
        branches: Ok(None),
    };
    let result = look_hosted(&driver, &looking, START, &local, r#"[{"pulls": 0}]"#);
    assert_eq!(
        first_view(&result),
        "The host of trial has no pull requests, as the local repository.\n\
         The host of trial keeps no branches apart from the local repository."
    );
    let result = look(&driver, &looking, START, "trial", r#"[{"pulls": 0}]"#);
    assert_eq!(
        first_view(&result),
        "Not given: the host of trial was not read for this request."
    );
    let result = look(&driver, &looking, START, "trial", r#"[{"main": 2}]"#);
    assert_eq!(
        first_view(&result),
        "Not given: `main` holds 2, which it does not take."
    );
}

// Under any bound that holds a line, following the view's notes gives every pull request and every branch no item has
// once, those on a pull request's branch never, whatever the titles' and names' bytes (oracle: the lists the host said).
// Fails where a piece passes the bound, or one is lost, given twice or given out of order.
#[test]
fn the_view_of_the_host_gives_each_once_under_any_bound() {
    let (_dir, mut driver) = opened();
    home(&mut driver, "trial");
    let pulls = (1..=7)
        .map(|n| {
            open_pull(
                n * 3,
                &"试一试".repeat(usize::try_from(n).expect("small")),
                &format!("分支-{n}"),
                n % 2 == 0,
                START,
            )
        })
        .collect();
    let mut branches: Vec<HostBranch> = (1..=7).map(|n| host_branch(&format!("分支-{n}"), 'a', None)).collect();
    let free: Vec<String> = (0..11)
        .map(|n| format!("想法-{}-{n:02}", "长".repeat(n % 4 * 5)))
        .collect();
    branches.extend(free.iter().map(|name| host_branch(name, 'b', None)));
    branches.reverse();
    let host = HostRead {
        project: "trial".to_string(),
        pulls: Ok(Some(pulls)),
        branches: Ok(Some(branches)),
    };
    let mut names = free.clone();
    names.sort();
    let expected: Vec<String> = ((1..=7).map(|n| format!("PR{}", n * 3))).chain(names).collect();
    for bound in (700..2000).step_by(47) {
        let looking = looking(|bounds| bounds.pulls = bound);
        let mut input = r#"[{"pulls": 0}]"#.to_string();
        let mut given = Vec::new();
        for asked in 1.. {
            assert!(asked < 40, "bound {bound}: the pieces end");
            let result = look_hosted(&driver, &looking, START, &host, &input);
            let view = first_view(&result);
            assert!(view.len() <= bound, "bound {bound}: {} bytes: {view}", view.len());
            given.extend(
                (view.lines())
                    .filter(|line| line.starts_with("- PR") || line.starts_with("- 想法"))
                    .map(|line| line[2..].split([' ', ',']).next().expect("a name").to_string()),
            );
            match (view.lines().last()).and_then(asked_in) {
                Some(next) => input = next,
                None => break,
            }
        }
        assert_eq!(given, expected, "bound {bound}");
    }
}

// The view of the host past its bound gives the lines that fit and the view that gives the rest: asked in turn, the
// pieces give every pull request, the smallest number first, and every branch no item has, by name, once. A branch
// listed out of order by the host is given in its place. Fails where a piece passes the bound, no view is asked for,
// or a pull request or branch is lost or given twice.
#[test]
fn the_view_of_the_host_past_its_bound_goes_on_and_gives_each_pull_request_and_branch_once() {
    let (_dir, mut driver) = opened();
    home(&mut driver, "trial");
    let pulls = (1..=40)
        .map(|n| open_pull(n, "Try it", &format!("try-{n}"), false, START))
        .collect();
    let branches = (0..100)
        .rev()
        .map(|n| host_branch(&format!("idea-{n:03}"), 'b', None))
        .collect();
    let host = HostRead {
        project: "trial".to_string(),
        pulls: Ok(Some(pulls)),
        branches: Ok(Some(branches)),
    };
    let looking = looking(|bounds| bounds.pulls = 1500);
    let mut input = r#"[{"pulls": 0}]"#.to_string();
    let mut given = Vec::new();
    for asked in 1.. {
        assert!(asked < 40, "the pieces end");
        let result = look_hosted(&driver, &looking, START, &host, &input);
        let view = first_view(&result);
        assert!(view.len() <= 1500, "{} bytes: {view}", view.len());
        given.extend(
            (view.lines())
                .filter(|line| line.starts_with("- PR") || line.starts_with("- idea-"))
                .map(|line| line[2..].split([' ', ',']).next().expect("a name").to_string()),
        );
        match (view.lines().last()).and_then(asked_in) {
            Some(next) => input = next,
            None => break,
        }
    }
    let expected: Vec<String> = ((1..=40).map(|n| format!("PR{n}")))
        .chain((0..100).map(|n| format!("idea-{n:03}")))
        .collect();
    assert_eq!(given, expected);
    let input = r#"[{"pulls": 0, "after": 1, "after_branch": "a"}]"#;
    let result = look_hosted(&driver, &looking, START, &host, input);
    assert!(
        result.ends_with("Not given: `pulls` takes no `after` with `after_branch`."),
        "{result}"
    );
}

/// A reading of a nightly workflow of the project `trial`, read at `read`, of the run of this number on the commit
/// named by forty times this letter, at `at`.
fn nightly(
    workflow: &str,
    state: store::NightlyState,
    (id, letter, at): (u64, char, u64),
    read: u64,
) -> store::NightlyRead {
    store::NightlyRead {
        project: "trial".to_string(),
        workflow: workflow.to_string(),
        read_at: work::Time(read),
        state,
        run: Some(store::NightlyRun {
            id,
            url: format!("https://github.com/o/r/actions/runs/{id}"),
            commit: letter.to_string().repeat(40),
            at: work::Time(at),
        }),
        why: None,
        held: false,
        found: None,
    }
}

// The view of main says what the engine knows of the project's main: its head not known where no work of it is told
// one, why the watch could not read it, red since the end of the nightly run that failed, no work waiting, and each
// nightly workflow the project declares with its latest run and result, the failed one with its failed jobs and tests,
// and one never read as not read yet. Fails where a workflow never read is left out, or main is said green or with no
// state.
#[test]
fn the_view_of_main_gives_its_head_its_red_and_each_nightly_workflows_latest_run() {
    let (_dir, mut driver) = opened();
    home(&mut driver, "trial");
    let declared = ["bench.yml", "docs.yml", "nightly.yml"].map(str::to_string);
    driver.declare_nightly("trial", &declared);
    let mut failed = nightly(
        "nightly.yml",
        store::NightlyState::Failed,
        (7, 'b', START + 10 * S),
        START + 20 * S,
    );
    failed.found = Some(store::NightlyFound {
        jobs: vec![store::NightlyJob {
            name: "slow tests".to_string(),
            url: None,
            tail: None,
        }],
        jobs_unreadable: None,
        tests: store::NightlyTests::Read {
            failed: vec![store::NightlyTest {
                unit: "engine".to_string(),
                name: "a_long_test".to_string(),
            }],
            unbuilt: Vec::new(),
            more: 2,
        },
    });
    driver.keep_nightly(failed).unwrap();
    let passed = nightly(
        "bench.yml",
        store::NightlyState::Passed,
        (8, 'c', START + 5 * S),
        START + 20 * S,
    );
    driver.keep_nightly(passed).unwrap();
    driver.main_unreadable(work::Time(START + 30 * S), "trial", "git fetch failed");
    let looking = looking(|_| {});
    let result = look(&driver, &looking, START + 60 * S, "trial", r#"[{"main": 0}]"#);
    let lines: Vec<&str> = first_view(&result).lines().collect();
    assert_eq!(
        lines[..5],
        [
            "Main of trial: its head is not known, as no work of it that has not ended is told main's head.",
            "Its head could not be read since 2026-11-10T00:00:30Z (30s ago): git fetch failed.",
            "Red since 2026-11-10T00:00:10Z (50s ago).",
            "Works waiting for main: none.",
            "Nightly workflows:",
        ],
        "{lines:#?}"
    );
    assert_eq!(
        lines[5],
        "- bench.yml: passed, run https://github.com/o/r/actions/runs/8 on cccccccccccc at 2026-11-10T00:00:05Z (55s \
         ago)"
    );
    assert_eq!(lines[6], "- docs.yml: not read yet");
    // The line ends with the ID of the failure the engine confirms on main, the one an item names in `repairs_main`.
    let ids: Vec<String> = driver.main_failure_ids("trial").into_iter().collect();
    assert_eq!(ids.len(), 1, "{ids:#?}");
    assert_eq!(
        lines[7],
        format!(
            "- nightly.yml: failed, run https://github.com/o/r/actions/runs/7 on bbbbbbbbbbbb at 2026-11-10T00:00:10Z \
             (50s ago); main red by it since 2026-11-10T00:00:10Z (50s ago). Failure ID `{}`.",
            ids[0]
        )
    );
    assert_eq!(
        lines[8..],
        [
            "  Failed jobs: slow tests.",
            "  Failed tests: test a_long_test of engine, and 2 more."
        ]
    );
}

// The view of main says a nightly workflow the owner turned off on GitHub is turned off, and one whose first scheduled run
// is not due yet is not run yet, with the time it is due: each has a line of its own, in the order the project declares
// them, and neither is said as not known. Fails where either line is left out, or is said as the engine cannot say.
#[test]
fn the_view_of_main_says_a_workflow_turned_off_is_turned_off_and_one_not_yet_due_is_due_at_its_first_run() {
    let (_dir, mut driver) = opened();
    home(&mut driver, "trial");
    let declared = ["nightly.yml", "whole-rebuild.yml"].map(str::to_string);
    driver.declare_nightly("trial", &declared);
    let mut due = nightly("nightly.yml", store::NightlyState::NotDue, (0, 'a', 0), START + 20 * S);
    due.run = None;
    due.why = Some("its first scheduled run is due at 2026-12-04 16:41 UTC".to_string());
    driver.keep_nightly(due).unwrap();
    let mut off = nightly(
        "whole-rebuild.yml",
        store::NightlyState::Off,
        (0, 'a', 0),
        START + 20 * S,
    );
    off.run = None;
    driver.keep_nightly(off).unwrap();
    let looking = looking(|_| {});
    let result = look(&driver, &looking, START + 60 * S, "trial", r#"[{"main": 0}]"#);
    let lines: Vec<&str> = first_view(&result).lines().collect();
    let first = lines
        .iter()
        .position(|line| *line == "Nightly workflows:")
        .unwrap_or_else(|| panic!("{lines:#?}"))
        + 1;
    assert_eq!(
        lines[first..],
        [
            "- nightly.yml: not run yet, its first scheduled run is due at 2026-12-04 16:41 UTC",
            "- whole-rebuild.yml: turned off on GitHub",
        ],
        "{lines:#?}"
    );
}

// The view of main past its bound gives the lines that fit and says how many it left out, within the bound; cut by
// the room the other views of the request left it, it says to ask it alone. Fails where the view passes its bound, or
// drops lines without saying so.
#[test]
fn the_view_of_main_past_its_bound_says_how_many_lines_it_left_out() {
    let (_dir, mut driver) = opened();
    home(&mut driver, "trial");
    let workflows: Vec<String> = (0..300).map(|n| format!("check-{n:03}.yml")).collect();
    driver.declare_nightly("trial", &workflows);
    let bounded = looking(|bounds| bounds.main = 3000);
    let result = look(&driver, &bounded, START, "trial", r#"[{"main": 0}]"#);
    let view = first_view(&result);
    assert!(view.len() <= 3000, "{} bytes", view.len());
    assert!(view.contains("\nNot known, as its head is not known.\n"), "{view}");
    let given = view.lines().filter(|line| line.starts_with("- check-")).count();
    assert!(given > 0, "{view}");
    assert!(
        view.ends_with(&format!(
            "({} more lines not given, past the 3000 bytes this view gives.)",
            300 - given
        )),
        "{view}"
    );
    // Cut by the room the request left it, below its own bound, it says to ask it alone.
    let crowded = looking(|bounds| bounds.total = 4000);
    let result = look(&driver, &crowded, START, "trial", r#"[{"main": 0}]"#);
    assert!(result.len() <= 4000, "{} bytes", result.len());
    assert!(result.ends_with(": ask it alone in a request.)"), "{result}");
}

/// The owner retitles the item at this time, saying why: a person's act of the item's record.
fn retitled(driver: &mut driver::Driver, at: u64, item: ItemNumber) {
    let title = store::ItemChange::Title("Write the greeting plainly".to_string());
    (driver.change(
        work::Time(at),
        Some("A plainer title."),
        &work::Actor::Owner,
        vec![(item, driver::Asked::Item(title))],
    ))
    .unwrap();
}

// An item's course is its record, its adding and what a person did to it and its work, and besides what the engine did
// of its own that an architect judges an item by: here the add and its request, the owner's retitling of it, then the
// engine's pause with why, in the order they happened. Fails where the course leaves out the engine's pause, so that a
// person's act stands with nothing after it to say why the work stopped, or gives them out of their order.
#[test]
fn an_items_course_holds_its_record_and_the_engines_own_pauses_in_order() {
    let (_dir, mut driver) = opened();
    let trial = home(&mut driver, "trial");
    let (item, work) = add(
        &mut driver,
        ("Write the greeting", "trial", "Greet the user, please."),
        &[trial],
        &[],
    );
    crate::routes::open_work(&mut driver, work::Time(START + S), work);
    retitled(&mut driver, START + S, item);
    let paused = engine::Event::Paused {
        by: decide::Pauser::Engine,
        why: Some("It spent more than it may.".to_string()),
        waits_for: Vec::new(),
        batch: None,
    };
    happened(&mut driver, START + 2 * S, work, paused);
    let input = format!(r#"[{{"item": {}, "part": "course", "from": 0}}]"#, item.0);
    let result = look(&driver, &looking(|_| {}), START + 100 * S, "trial", &input);
    let course = first_view(&result);
    let whats: Vec<&str> = (course.lines().skip(1))
        .map(|line| line.split_once(": ").map_or(line, |(_, rest)| rest))
        .collect();
    assert!(course.starts_with("Course, 4 entries:\n"), "{course}");
    let order = [
        "added, by ",
        "request written, by ",
        "titled \"Write the greeting plainly\", by ",
        "paused, by the engine",
    ];
    for (line, begins) in whats.iter().zip(order) {
        assert!(line.starts_with(begins), "{line:?} is not {begins:?}: {course}");
    }
    assert!(
        course.contains("paused, by the engine: It spent more than it may."),
        "{course}"
    );
}

// An item's course says that the item was linked to a failure of main, naming the failure, and that the link was taken
// off, in the order they were made. Reference: the words of the tool's file (`course_repairs_main` and
// `course_repairs_main_not` in flow/agents/tools/look.toml), read as the engine reads them. Fails where a link or its
// removal is left out of the course, the failure is not named, or the two come in the other order.
#[test]
fn an_items_course_names_the_failure_of_main_it_was_linked_to_and_says_the_link_was_taken_off() {
    let (_dir, mut driver) = opened();
    let trial = home(&mut driver, "trial");
    let (item, _work) = add(
        &mut driver,
        ("Mend the test", "trial", "Make it pass again."),
        &[trial],
        &[],
    );
    for (at, failure) in [(START + S, Some("f3a9")), (START + 2 * S, None)] {
        let change = store::ItemChange::RepairsMain(failure.map(str::to_string));
        (driver.change(
            work::Time(at),
            Some("It repairs main."),
            &work::Actor::Owner,
            vec![(item, driver::Asked::Item(change))],
        ))
        .unwrap();
    }
    let input = format!(r#"[{{"item": {}, "part": "course", "from": 0}}]"#, item.0);
    let result = look(&driver, &looking(|_| {}), START + 100 * S, "trial", &input);
    let course = first_view(&result);
    let linked = course
        .find("linked to the main failure `f3a9` for measurement priority")
        .unwrap_or_else(|| panic!("the link is not in the course: {course}"));
    let taken_off = course
        .find("no longer linked to a main failure")
        .unwrap_or_else(|| panic!("the removal is not in the course: {course}"));
    assert!(linked < taken_off, "{course}");
}

// The course gives a page of its lines, found back from the latest over the record and the engine's pauses together,
// and counts every line, saying how many come before the page and the view that gives the page before it: here the
// latest two of five, the owner's retitling and the engine's pause, then, before the time of the retitling, the three
// lines of the add, its tagging and its request, which share one time, so the page holds every line of that time past
// its bound and nothing comes before it. A time to read before is taken with the course alone. Fails where the course
// takes the latest of the record and of the engine's pauses apart, counts only what it gives, leaves lines out without
// saying how to get them, or leaves out or repeats a line at a page's edge.
#[test]
fn an_items_course_gives_a_page_of_its_lines_and_the_view_that_gives_the_page_before() {
    let (_dir, mut driver) = opened();
    let trial = home(&mut driver, "trial");
    let (item, work) = add(
        &mut driver,
        ("Write the greeting", "trial", "Greet the user, please."),
        &[trial],
        &[],
    );
    let tagged = store::ItemChange::Tagged("greeting".to_string());
    (driver.change(
        work::Time(START),
        Some("It greets."),
        &work::Actor::Owner,
        vec![(item, driver::Asked::Item(tagged))],
    ))
    .unwrap();
    crate::routes::open_work(&mut driver, work::Time(START + S), work);
    retitled(&mut driver, START + S, item);
    let paused = engine::Event::Paused {
        by: decide::Pauser::Engine,
        why: Some("It spent more than it may.".to_string()),
        waits_for: Vec::new(),
        batch: None,
    };
    happened(&mut driver, START + 2 * S, work, paused);
    let two = looking(|bounds| bounds.course = 2);
    let lines = |course: &str, skip: usize| -> Vec<String> {
        (course.lines().skip(skip))
            .map(|line| line.split_once(": ").map_or(line, |(_, rest)| rest).to_string())
            .collect()
    };
    let begins = |got: &[String], want: &[&str], course: &str| {
        assert_eq!(got.len(), want.len(), "{course}");
        for (line, start) in got.iter().zip(want) {
            assert!(line.starts_with(start), "{line:?} is not {start:?}: {course}");
        }
    };
    let input = format!(r#"[{{"item": {}, "part": "course", "from": 0}}]"#, item.0);
    let result = look(&driver, &two, START + 100 * S, "trial", &input);
    let latest = first_view(&result);
    let mut head = latest.lines();
    assert_eq!(head.next(), Some("Course, 5 entries:"), "{latest}");
    let note = head.next().expect("the note of what comes before the page");
    assert!(note.starts_with("(3 earlier not given: ask `"), "{latest}");
    begins(&lines(latest, 2), &["titled ", "paused, by the engine"], latest);
    // The note asks for the course before the time of the page's oldest line, the retitling.
    let asked = asked_in(note).expect("the note names a view");
    let view: Value = serde_json::from_str(&asked).expect("the view is a request");
    assert_eq!(view[0]["item"], item.0, "{asked}");
    assert_eq!(view[0]["part"], "course", "{asked}");
    assert_eq!(view[0]["before"], START + S, "{asked}");
    let result = look(&driver, &two, START + 100 * S, "trial", &asked);
    let earliest = first_view(&result);
    assert!(earliest.starts_with("Course, 5 entries:\n- "), "{earliest}");
    begins(
        &lines(earliest, 1),
        &["added, by ", "tagged greeting, by ", "request written, by "],
        earliest,
    );
    // A time to read before is taken with the course alone.
    for view in [
        format!(r#"[{{"item": {}, "before": 1}}]"#, item.0),
        format!(r#"[{{"item": {}, "part": "talk", "before": 1}}]"#, item.0),
    ] {
        let result = look(&driver, &two, START + 100 * S, "trial", &view);
        assert!(
            result.contains("`item` takes no `before` without the part `course`"),
            "{view}: {result}"
        );
    }
}

// A time still to come is said as one, not as one already past: the engine's wait before a round that failed in passing
// is tried again. Fails where the view says of it that it was no time ago.
#[test]
fn the_view_of_an_item_says_a_wait_still_to_come_as_a_time_to_come() {
    let (_dir, mut driver) = opened();
    let root = home(&mut driver, "trial");
    let (item, work) = add(&mut driver, ("Write the greeting", "trial", "Say hello."), &[root], &[]);
    crate::routes::open_work(&mut driver, work::Time(START), work);
    let run = (driver.pending().into_iter())
        .find_map(|todo| match todo.effect {
            engine::Effect::Round { run, .. } if todo.work == work => Some(run),
            _ => None,
        })
        .expect("a round of the plan is given");
    let failed = engine::Event::Failed {
        run,
        why: "The answer was cut off.".to_string(),
        failure: decide::run::Failure::Passing,
        resets: None,
        hindrance: None,
        spent: engine::Spent::NOTHING,
        stopped_after_ms: None,
    };
    happened(&mut driver, START, work, failed);
    let request = format!(r#"[{{"item": {}}}]"#, item.0);
    let result = look(&driver, &looking(|_| {}), START, "trial", &request);
    let line = (result.lines())
        .find(|line| line.contains("the engine's wait until"))
        .unwrap_or_else(|| panic!("no wait is said: {result}"));
    assert!(line.contains("(in "), "{line}");
}
