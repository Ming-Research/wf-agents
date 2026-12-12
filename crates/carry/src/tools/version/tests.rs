//! The tool `version` on a work of a small flow taken through the engine's loop, in the words beside the repository's
//! flows: what a call gives, what its result keeps, and what a round is given of it.

use std::path::Path;

use context::sim::{Given, Sim};
use flow::{Has, Source};

use super::*;

const FLOW: &str = r#"
name = "versions"
order = ["plan", "review", "merge"]
data = ["request", "notes"]
tools = ["version"]

[limits]
runs = 100
returns = 100
calls = 100

[every_agent]
reads = ["notes"]

[every_agent.kinds]
notes = "latest"

[groups]
made = ["plan", "verdict"]
"#;

const PLAN: &str = r#"
title = "Plan"
kind = "agent"
effort = "high"
line = "engineer"
task = "Write the plan."
watches = ["request", "verdict"]
outputs = ["plan"]

[kinds]
request = "latest"
verdict = "latest"
"#;

const REVIEW: &str = r#"
title = "Review"
kind = "agent"
effort = "high"
line = "reviewer"
task = "Review the plan."
watches = ["made"]
outputs = ["verdict"]

[kinds]
plan = "last_and_latest"
verdict = "latest"
"#;

const MERGE: &str = r#"
title = "Merge"
kind = "engine"
act = "merge"
watches = ["verdict"]
"#;

/// The words beside the repository's flows, the tool's own file among them.
fn beside() -> Agents {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow");
    flow::agents::read(&root).expect("the files beside the flows are read")
}

/// A work of the small flow, laid out one thing to a file: the plan run by the request and the verdict, given the
/// notes as every agent is; the review run by the plan; and the merge after it, so that the review's finish does not
/// end the work.
fn sim() -> Sim {
    let files = [
        ("lines/engineer.toml", ""),
        ("lines/reviewer.toml", ""),
        ("blocks/plan.toml", ""),
        ("blocks/verdict.toml", "values = [\"yes\", \"no\"]\n"),
        ("../data/request.toml", "from = \"owner\"\n"),
        ("../data/notes.toml", "from = \"owner\"\n"),
    ];
    let source = Source {
        flow: FLOW.to_string(),
        cells: [("plan", PLAN), ("review", REVIEW), ("merge", MERGE)]
            .map(|(id, text)| (id.to_string(), text.to_string()))
            .into(),
        files: (files.iter())
            .map(|(path, text)| (path.to_string(), text.to_string()))
            .collect(),
    };
    let has = Has {
        tools: [VERSION.to_string()].into(),
        acts: ["merge".to_string()].into(),
        ..Has::default()
    };
    let flow = flow::compile(&source, &has)
        .unwrap_or_else(|faults| panic!("the flow does not compile: {}", test_support::short(&faults)));
    Sim::of(flow, beside())
}

/// Carries the round under way out: it is tried, and hands these blocks in. Gives the round.
fn carry(sim: &mut Sim, blocks: &[(&str, &str, Option<&str>)]) -> Given {
    let round = (sim.round()).unwrap_or_else(|| {
        let decided = decide::decide(&sim.flow.flow, &sim.work.records);
        panic!("no round is under way: the walk decides {decided:?}")
    });
    sim.tries(&round, 1, Vec::new());
    sim.hands_in(&round, blocks);
    round
}

/// The work as far as the review's second round: the owner's notes and request, two plans and the review's verdict on
/// the first. Gives the plan's second round and the review's.
fn reviewed(second: &str) -> (Sim, Given, Given) {
    let mut sim = sim();
    sim.writes("notes", "Keep it short.");
    sim.writes("request", "Greet the user.");
    carry(&mut sim, &[("plan", "Greet by name.", None)]);
    carry(&mut sim, &[("verdict", "Say why.", Some("no"))]);
    let plan = carry(&mut sim, &[("plan", second, None)]);
    let review = sim.round().expect("the review is entered again");
    assert_eq!(review.cell.as_str(), "review");
    (sim, plan, review)
}

/// The words of the tool, as its file beside the flows defines them.
fn words() -> Words {
    (Words::of(&beside()).expect("the tool's file says what it says")).expect("the files define the tool")
}

/// What the call of this round's run, of this request, gives, as its result keeps it.
fn asked(sim: &Sim, round: &Given, input: &str) -> String {
    words().answer(&sim.flow, &sim.work, round.run, input)
}

/// What a round is given of a call of the tool with this result, the call's whole kept in `dir`.
async fn given_of(sim: &Sim, result: &str, dir: &Path) -> String {
    let mut work = sim.work.clone();
    let ask = Ask::Tool {
        name: VERSION.to_string(),
        input: String::new(),
    };
    work.halts.insert(HaltId(900), Halt::Asked(ask));
    work.results.insert(HaltId(900), result.to_string().into());
    let given = super::given(&sim.flow, &beside(), &work, dir, [HaltId(900)])
        .await
        .expect("the results are given");
    given[&HaltId(900)].full.clone()
}

// A request for a version of a datum the asking cell is given, by its number among the datum's versions, keeps that
// version by the place that wrote it, not its content; and a round is given it under the heading a message gives a
// datum given `latest`: a block the cell watches, a choice with its value and its why, and a block every agent cell
// reads. Fails where the tool does not exist, keeps the content, counts the versions otherwise than a message does, or
// gives a version under other words.
#[tokio::test]
async fn a_version_of_a_datum_the_cell_is_given_is_kept_by_its_place_and_given_as_a_message_gives_it() {
    let (sim, plan, review) = reviewed("Greet by name, and say why.");
    let dir = tempfile::tempdir().expect("a directory");
    let plans = sim.versions("plan");
    let kept = asked(&sim, &review, r#"{"block": "plan", "version": 1}"#);
    let first = Gave::Version {
        block: BlockId::from("plan"),
        at: plans[0],
    };
    assert_eq!(Gave::read(&kept), Some(first));
    assert!(!kept.contains("Greet by name"), "{kept}");
    assert_eq!(
        given_of(&sim, &kept, dir.path()).await,
        "## `plan`, version 1, written on the line `engineer`\n\n```\nGreet by name.\n```"
    );
    let verdict = asked(&sim, &plan, r#"{"block": "verdict", "version": 1}"#);
    assert_eq!(
        given_of(&sim, &verdict, dir.path()).await,
        "## `verdict`, version 1, with the value `no`, written on the line `reviewer`\n\n```\nSay why.\n```"
    );
    let notes = asked(&sim, &review, r#"{"block": "notes", "version": 1}"#);
    assert_eq!(
        given_of(&sim, &notes, dir.path()).await,
        "## `notes`, version 1, written by the owner\n\n```\nKeep it short.\n```"
    );
}

// A request that names a datum the cell is not given, a number no version of the datum has, at either end, or that is
// not of the tool's shape, gives no version: the round is told why in the tool's own words, and nothing of any
// version. Fails where any of them gives a version, or says it otherwise.
#[tokio::test]
async fn a_request_for_a_datum_not_given_a_number_no_version_has_or_of_another_shape_is_told_why() {
    let (sim, _, review) = reviewed("Greet by name, and say why.");
    let dir = tempfile::tempdir().expect("a directory");
    let said = |input: &str| {
        let kept = asked(&sim, &review, input);
        let dir = dir.path().to_path_buf();
        let sim = &sim;
        async move { given_of(sim, &kept, &dir).await }
    };
    let not_given = said(r#"{"block": "request", "version": 1}"#).await;
    assert!(
        not_given.starts_with("No version was given: this cell is not given `request`. It is given ")
            && not_given.contains("`plan`")
            && not_given.contains("`notes`"),
        "{not_given}"
    );
    for number in [0, 3] {
        let none = said(&format!(r#"{{"block": "plan", "version": {number}}}"#)).await;
        assert_eq!(
            none,
            format!("No version was given: `plan` has no version {number}; it has 2.")
        );
    }
    for unread in [
        r#"{"block": "plan"}"#,
        r#"{"block": "plan", "version": 1, "more": 2}"#,
        "plan 1",
    ] {
        let told = said(unread).await;
        assert!(
            told.starts_with("No version was given: the request is not `{\"block\": \"...\", \"version\": n}`"),
            "{told}"
        );
    }
}

// A group the cell watches is no datum of its own: asked for by its name, with a number among anything, it gives no
// version and the round is told which blocks the cell is given, the group's block among them, which it asks for by its
// own number, as the line of a message that tells it new gives. Fails where the tool takes a group's name.
#[tokio::test]
async fn a_group_the_cell_watches_is_not_given_and_its_block_is_given_by_the_blocks_own_number() {
    let (sim, _, review) = reviewed("Greet by name, and say why.");
    let dir = tempfile::tempdir().expect("a directory");
    let group = asked(&sim, &review, r#"{"block": "made", "version": 1}"#);
    assert_eq!(
        Gave::read(&group).map(|g| matches!(g, Gave::Said(_))),
        Some(true),
        "{group}"
    );
    let said = given_of(&sim, &group, dir.path()).await;
    assert!(
        said.starts_with("No version was given: this cell is not given `made`. It is given ")
            && said.contains("`plan`")
            && said.contains("`verdict`"),
        "{said}"
    );
    let block = asked(&sim, &review, r#"{"block": "plan", "version": 2}"#);
    let second = Gave::Version {
        block: BlockId::from("plan"),
        at: sim.versions("plan")[1],
    };
    assert_eq!(Gave::read(&block), Some(second));
}

// A version as long as a plan of twenty thousand bytes is given whole, as a message gives one; one longer than a message
// gives a version whole is given cut after exactly that many bytes of its content, its heading and fence before them,
// with the file that holds it whole. Fails where the tool cuts at a bound of its own below the message's, counts its
// heading against the bound, or gives a long version whole.
#[tokio::test]
async fn a_version_is_given_whole_as_far_as_a_message_gives_one_and_past_that_cut_with_its_file() {
    let bound = beside().given.bound.content_bytes;
    let dir = tempfile::tempdir().expect("a directory");
    let line = "A line of the plan.\n";
    let middle = line.repeat(20_000 / line.len());
    let (sim, _, review) = reviewed(&middle);
    let kept = asked(&sim, &review, r#"{"block": "plan", "version": 2}"#);
    let whole = given_of(&sim, &kept, dir.path()).await;
    assert!(
        whole.ends_with(&format!("{}\n```", middle.trim_end())) && !whole.contains("cut here"),
        "{}",
        &whole[whole.len() - 200..]
    );
    let long = line.repeat(bound / line.len() + 100);
    let (sim, _, review) = reviewed(&long);
    let kept = asked(&sim, &review, r#"{"block": "plan", "version": 2}"#);
    let given = given_of(&sim, &kept, dir.path()).await;
    let file = super::super::file_of(dir.path(), HaltId(900));
    assert!(given.len() < bound + 1_000, "{} bytes", given.len());
    let heading = "## `plan`, version 2, written on the line `engineer`\n\n```\n";
    assert!(
        given.starts_with(&format!("{heading}A line of the plan.\n"))
            && given.ends_with(&format!(
                "(The version is cut here: {} of its {} bytes are given. The whole is in the file {}.)",
                heading.len() + bound,
                std::fs::metadata(&file).expect("the file holds the whole").len(),
                file.display()
            )),
        "{}",
        &given[given.len() - 300..]
    );
    let held = std::fs::read_to_string(&file).expect("the file is read");
    assert!(
        held.ends_with(&format!("{}\n```", long.trim_end())),
        "the file holds the version whole"
    );
}

// A version exactly as long as a message gives a version whole (`given.toml [bound] content_bytes`) is given whole by the
// tool too, with no cut words and no file: the tool's file says it gives a version "whole as far as a message gives a
// version whole", and the message gives one of these bytes whole (the context test
// `message::a_version_at_the_bytes_allowed_is_whole_and_one_byte_more_is_cut_and_said_to_be_given_whole_by_version`).
// Fails where the tool counts its heading and fence against the bound, and so cuts a version a message gives whole.
#[tokio::test]
async fn a_version_as_long_as_a_message_gives_whole_is_given_whole_by_the_tool() {
    let bound = beside().given.bound.content_bytes;
    let dir = tempfile::tempdir().expect("a directory");
    let line = "A line of the plan.\n";
    let mut at = line.repeat(bound / line.len() + 1);
    at.truncate(bound - 1);
    at.push('.');
    assert_eq!(at.len(), bound);
    let (sim, _, review) = reviewed(&at);
    let kept = asked(&sim, &review, r#"{"block": "plan", "version": 2}"#);
    let given = given_of(&sim, &kept, dir.path()).await;
    let file = super::super::file_of(dir.path(), HaltId(900));
    assert!(
        !given.contains("cut here") && given.ends_with(&format!("{at}\n```")),
        "{}",
        &given[given.len().saturating_sub(300)..]
    );
    assert!(!file.exists(), "no file holds a version given whole");
    // The tool keeps no result, so the sentence a round is given in its place where the round's results leave it out
    // tells it to be asked for again, and names no file.
    let mut work = sim.work.clone();
    work.halts.insert(
        HaltId(900),
        Halt::Asked(Ask::Tool {
            name: VERSION.to_string(),
            input: String::new(),
        }),
    );
    work.results.insert(HaltId(900), kept.into());
    let given = super::given(&sim.flow, &beside(), &work, dir.path(), [HaltId(900)])
        .await
        .expect("the results are given");
    let words = &beside().results;
    assert_eq!(
        given[&HaltId(900)].left_out,
        flow::agents::fill(&words.not_given, &[("most", &words.bytes.to_string())])
    );
}
