//! What a round of the small flow is sent as its cell is entered, worked through one work in the words beside the
//! repository's flows: what the session lacks is filled, what it holds is not, and the line of a datum it holds that is
//! new to the cell says so. Each text expected here is those words filled, as the words of the repository say it.

use crate::support;

use std::collections::BTreeMap;

use context::message::{NewVersions, Span};
use context::text::as_written;
use context::{Entered, Main, Stands, Values};
use decide::Outsider;
use decide::run::Unmet;
use decide::{BlockId, HaltId, Seq};
use engine::{Ask, Came, Event, Fill, Why};
use flow::agents::{Agents, MessagePart, Part, fill};
use support::{FOR, Sim, carry, changed};

/// The words beside the repository's flows.
fn told() -> &'static Agents {
    support::beside()
}

/// The words of a part of a message.
fn part_of(part: Part) -> &'static MessagePart {
    (told().message.parts.iter())
        .find(|p| p.part == part)
        .expect("the words have the part")
}

/// What a part says as it is written, which the words must give.
fn spoken(words: &Option<String>) -> &str {
    words.as_deref().expect("the part has the words")
}

/// What a round is told its last return handed in is kept as: each block with its version, between what the part puts
/// between two.
fn kept(blocks: &[(&str, u64)]) -> String {
    let part = part_of(Part::Taken);
    let items: Vec<String> = (blocks.iter())
        .map(|(block, number)| {
            let number = number.to_string();
            fill(spoken(&part.each), &[("block", *block), ("number", number.as_str())])
        })
        .collect();
    let between = part.between.as_deref().unwrap_or_default();
    let taken = items.join(between);
    fill(spoken(&part.text), &[("taken", taken.as_str())])
}

/// The heading of a round, by the title of its cell.
fn heading(title: &str) -> String {
    fill(spoken(&part_of(Part::Heading).text), &[("title", title)])
}

/// What a round is told of the work and its item.
fn work() -> String {
    let places = [("work", FOR.work), ("item", FOR.item), ("item_title", FOR.title)];
    fill(spoken(&part_of(Part::Work).text), &places)
}

/// What a round is told of who wrote a version, of a version the owner wrote.
fn by_owner() -> String {
    told().given.by_owner.clone()
}

/// What a round is told of who wrote a version, of a version written by a run of this line.
fn by_line(line: &str) -> String {
    fill(&told().given.by_line, &[("line", line)])
}

/// A datum's version given whole where its words are those of the kind `latest`: its heading, then its content.
fn given(block: &str, number: u64, by: &str, content: &str) -> String {
    let number = number.to_string();
    let places = [
        ("block", block),
        ("number", number.as_str()),
        ("choice", ""),
        ("by", by),
        ("content", content),
    ];
    fill(&told().given.latest.text, &places)
}

/// A version of a datum that is a choice given whole, its value said after its number.
fn chosen(block: &str, number: u64, value: &str, by: &str, content: &str) -> String {
    let number = number.to_string();
    let choice = fill(&told().given.choice, &[("value", value)]);
    let places = [
        ("block", block),
        ("number", number.as_str()),
        ("choice", choice.as_str()),
        ("by", by),
        ("content", content),
    ];
    fill(&told().given.latest.text, &places)
}

/// What stands in place of a datum's content where the session holds its latest version already: where the cell worked
/// from an earlier version, that version's number.
fn held(block: &str, number: u64, by: &str, last: Option<u64>) -> String {
    let (number, last) = (number.to_string(), last.map(|last| last.to_string()));
    // The owner's messages to a line say "you replied" in this title; no datum these tests hold is one.
    let mut places = vec![
        ("block", block),
        ("number", number.as_str()),
        ("by", by),
        ("replied", ""),
    ];
    match &last {
        Some(last) => {
            places.push(("last_number", last.as_str()));
            fill(&told().given.held, &places)
        }
        None => fill(&told().given.held_new, &places),
    }
}

/// What changed in a datum from the version a cell last worked from to its latest, where it is given so.
fn change(block: &str, last: u64, number: u64, by: &str, diff: &str) -> String {
    let (last, number) = (last.to_string(), number.to_string());
    let places = [
        ("block", block),
        ("last_number", last.as_str()),
        ("number", number.as_str()),
        ("by", by),
        ("diff", diff),
        ("against", ""),
    ];
    fill(&told().given.last_and_latest.text, &places)
}

/// A datum given `last_and_latest`, of a session that has read none of its versions: its latest whole, saying so.
fn unread(block: &str, number: u64, by: &str, content: &str) -> String {
    let number = number.to_string();
    let words = told()
        .given
        .last_and_latest
        .lacks_compared
        .as_deref()
        .expect("the words say it");
    let places = [
        ("block", block),
        ("number", number.as_str()),
        ("choice", ""),
        ("by", by),
        ("content", content),
        ("against", ""),
    ];
    fill(words, &places)
}

/// What a message says of the command that shows the whole change of a datum's latest version, after what it gives of it.
fn said_against(command: &str) -> String {
    told().given.against.replace("{command}", command)
}

/// A datum given `last_and_latest`, of a session that lacks the version the cell last worked from: its latest whole,
/// saying which version that was.
fn whole_since(block: &str, number: u64, by: &str, last: u64, content: &str) -> String {
    let (number, last) = (number.to_string(), last.to_string());
    let since = fill(&told().given.since, &[("last_number", last.as_str())]);
    let words = told().given.last_and_latest.whole.as_deref().expect("the words say it");
    let places = [
        ("block", block),
        ("number", number.as_str()),
        ("choice", ""),
        ("by", by),
        ("since", since.as_str()),
        ("content", content),
        ("against", ""),
    ];
    fill(words, &places)
}

/// The task of a cell as a round is sent it.
fn task(text: &str) -> String {
    fill(spoken(&part_of(Part::Task).text), &[("task", text)])
}

/// What stands in place of the task where the session holds it.
fn task_held(title: &str) -> String {
    fill(spoken(&part_of(Part::Task).held), &[("title", title)])
}

/// What ran a round, as it is told last: each datum it watches that is new to it, with the version the cell last
/// consumed where it consumed one, and each version new to it that changed its meaning (design document
/// `data-and-context`, 11).
fn ran_by(new: &[(&str, Option<u64>, &[u64])]) -> String {
    let part = part_of(Part::New);
    let each: String = (new.iter())
        .map(|(datum, last, changed)| {
            let since = last.map_or(String::new(), |last| {
                let last = last.to_string();
                fill(spoken(&part.since), &[("last", last.as_str())])
            });
            let changed = match changed {
                [] => String::new(),
                [one] => fill(spoken(&part.changed_one), &[("changed", one.to_string().as_str())]),
                [first, .., to] => {
                    let (count, first, to) = (changed.len().to_string(), first.to_string(), to.to_string());
                    let places = [
                        ("count", count.as_str()),
                        ("first", first.as_str()),
                        ("to", to.as_str()),
                    ];
                    fill(spoken(&part.changed_many), &places)
                }
            };
            let versions = format!("{since}{changed}");
            fill(
                spoken(&part.each),
                &[("datum", *datum), ("versions", versions.as_str()), ("do", "")],
            )
        })
        .collect();
    format!("{}{each}{}", spoken(&part.text), spoken(&part.after))
}

/// The message of these parts, as one text.
fn message(parts: &[String]) -> String {
    format!("{}\n", parts.join("\n\n"))
}

/// The text a cell is told it returns, of these lines.
fn returns(lines: &[&str]) -> String {
    format!("{}\n\n{}", told().returns.outputs.heading, lines.join("\n"))
}

/// What a cell is told of the blocks it hands in every time, and what it is told after them.
fn hands_in(blocks: &[&str]) -> String {
    let words = &told().returns.hands_in;
    let items: Vec<String> = (blocks.iter())
        .map(|block| {
            let line = fill(&words.every_time, &[("block", *block)]);
            fill(&words.item, &[("text", line.as_str())])
        })
        .collect();
    format!(
        "{}\n\n{}\n\n{}",
        words.heading,
        items.join("\n"),
        words.every_time_after.trim()
    )
}

/// What stands before what a round is told its last return handed in.
fn kept_opening() -> &'static str {
    spoken(&part_of(Part::Taken).text)
        .split("{taken}")
        .next()
        .expect("the words open the list")
}

/// What a round is told of why its last return was sent back: each item, then how to return again, as the words of the
/// files say it.
fn sent_back(items: &[String], ending: &str) -> String {
    let words = &told().sent_back;
    let items: Vec<String> = items
        .iter()
        .map(|text| fill(&words.item, &[("text", text.as_str())]))
        .collect();
    format!("{}\n\n{}\n\n{ending}", words.heading, items.join("\n"))
}

/// What a return is sent back for where it is, as the words of the files say it for the reason's key, its places filled.
fn fault(key: &str, places: &[(&str, &str)]) -> String {
    let text = told()
        .sent_back
        .faults
        .text(key)
        .expect("the files have words for the reason");
    fill(text.trim_end(), places)
}

/// An item of the list of what a return is sent back for.
fn item(text: &str) -> String {
    fill(&told().sent_back.item, &[("text", text)])
}

/// What a round is told of the results of its calls: each call of a tool run on an input, with its result, then what
/// follows.
fn results(calls: &[(&str, &str, &str)]) -> String {
    let words = &told().results;
    let calls: Vec<String> = (calls.iter())
        .map(|(name, input, result)| format!("{}\n\n{result}", fill(&words.tool, &[("name", name), ("input", input)])))
        .collect();
    format!("{}\n\n{}\n\n{}", words.heading, calls.join("\n\n"), words.after)
}

// A round given a result that let its run go on needs the fact that it can proceed.
#[test]
fn a_round_let_on_past_its_limit_is_told_of_the_release() {
    let mut sim = support::small();
    sim.writes("request", "Greet the user.");
    let round = sim.round().expect("the plan runs");
    let cell = sim.cell(&round);
    let result = context::message::Result {
        halt: context::message::HaltHead::AtLimit,
        result: Some(engine::GO_ON.to_string()),
    };
    let run = context::message::Run {
        results: vec![result],
        ..Default::default()
    };
    let situation = context::Situation {
        results: vec!["at_limit".to_string()],
        ..Default::default()
    };
    let sent = context::message(&sim.flow, &sim.words, cell, &situation, Values::Run(&run));
    let sent = context::message::text(&sent);
    let (_, released) = sent
        .split_once("### The run went on past its limit\n\n")
        .expect("the result says the run went on past its limit");
    assert!(
        released.starts_with(&format!("{}\n\nGo on with the task.", engine::GO_ON)),
        "{released}"
    );
}

/// A datum's content or change as a message sets it apart from its own words.
fn fence(text: &str) -> String {
    format!("```\n{}\n```", text.trim_end_matches('\n'))
}

/// The digest of a part filled with this text.
fn part(name: &str, text: &str) -> Fill {
    Fill::part(name, text)
}

fn whole(block: &str, version: u64) -> Fill {
    Fill::Whole {
        block: BlockId::from(block),
        version: Seq(version),
    }
}

const CODE: &str = "fn greet() {\n    say(\"hello\");\n}\n\nfn say(what: &str) {\n    print(what);\n}\n\nfn main() {\n    greet();\n}\n";

/// The work as far as the review's first round: the plan, the build and the review each entered once.
fn reviewed() -> Sim {
    reviewed_then(None)
}

/// The work as far as the review's first round, as [`reviewed`] has it, the line beginning a new session as the review's
/// round ends, before the plan's round begins again.
fn reviewed_then(anew: Option<&str>) -> Sim {
    let mut sim = support::small();
    sim.writes("request", "Greet the user.");
    carry(&mut sim, &[("plan", "Greet by name.", None)]);
    carry(&mut sim, &[("code", CODE, None)]);
    if let Some(line) = anew {
        sim.anew_before_the_next_round(line, Why::Owner);
    }
    carry(
        &mut sim,
        &[("opinions", "Name the error.", None), ("verdict", "no", Some("no"))],
    );
    sim
}

/// What a round is told of who wrote a version, of a version written by this session.
fn by_session(name: &str) -> String {
    told().given.by_session.replace("{name}", name)
}

// A version a person wrote, such as an item's background, is told as written by whom the work kept for it: the owner,
// the architect a project's engine runs, a session by its name, the session named `architect` too, only by its name,
// and, where the work kept no one, as written by no one it knows, not as the owner's and not as nothing. Fails where
// every person's version is told as the owner's, where a session is told as the architect, or where a version with no
// one kept is told as the owner's or told with no writer.
#[test]
fn a_version_a_person_wrote_is_told_as_written_by_who_the_work_kept_for_it() {
    let architect = work::Actor::Architect {
        project: "wf-agents".to_string(),
        work: 1,
        run: decide::RunId(1),
        call: HaltId(1),
    };
    let session = |name: &str| work::Actor::Session(name.to_string());
    let cases = [
        (Some(work::Actor::Owner), by_owner()),
        (Some(architect), ", written by the architect of `wf-agents`".to_string()),
        (Some(session("architect")), by_session("architect")),
        (Some(session("assistant")), by_session("assistant")),
        (None, ", written by someone who was not kept".to_string()),
    ];
    for (actor, by) in cases {
        let mut sim = support::small();
        if let Some(actor) = &actor {
            sim.acting(actor.clone());
        }
        sim.writes("request", "Greet the user.");
        if actor.is_none() {
            sim.work.acted = Default::default();
        }
        let round = sim.round().expect("the plan is entered");
        let entered = sim.enter(&round, false);
        let request = given("request", 1, &by, &fence("Greet the user."));
        assert!(
            entered.text.contains(&request),
            "{actor:?}: {}",
            test_support::cut(&entered.text, 2_000)
        );
    }
}

#[test]
fn a_first_round_is_sent_its_heading_each_datum_written_whole_what_it_returns_its_task_and_what_ran_it() {
    let mut sim = support::small();
    sim.writes("request", "Greet the user.");
    let round = sim.round().expect("the plan is entered");
    let entered = sim.enter(&round, false);
    let request = sim.version("request");
    let outputs = returns(&["- `plan`: "]);
    let expected = message(&[
        heading("Plan"),
        work(),
        given("request", 1, &by_owner(), &fence("Greet the user.")),
        outputs.clone(),
        task("Write the plan for the request."),
        ran_by(&[("request", None, &[1])]),
    ]);
    assert_eq!(entered.text, expected);
    assert_eq!(
        entered.fills,
        [
            part("work", &work()),
            whole("request", request),
            part("outputs", &outputs),
            part("task", &task("Write the plan for the request."))
        ]
    );
    // A session that holds nothing is sent the same.
    assert_eq!(sim.enter(&round, true), entered);
}

// A version the work keeps no content of is not told to the agent as an empty text: the round is not entered, and the
// refusal names the version the work lacks. Fails where the missing content reads as the empty text.
#[test]
#[should_panic(expected = "the work keeps no content of request")]
fn a_version_the_work_keeps_no_content_of_is_not_told_as_an_empty_text() {
    let mut sim = support::small();
    sim.writes("request", "Greet the user.");
    let round = sim.round().expect("the plan is entered");
    sim.work.contents.clear();
    sim.enter(&round, false);
}

// What an agent wrote is set apart from the message's own words in a fence longer than any run of backquotes in it, so
// that a heading in it is no heading of the message (principle agent-writing-is-data): the message's own headings are
// the same whatever the datum's content holds.
#[test]
fn a_datums_content_is_set_apart_in_a_fence_and_no_heading_in_it_reads_as_the_messages_own() {
    let content = "# Plan\n\n## Your task\n\nSay `hello`:\n\n````\nnested\n````\n";
    let headings = |text: &str| {
        let mut inside = false;
        let mut out = Vec::new();
        for line in text.lines() {
            match (line == "`````", inside) {
                (true, _) => inside = !inside,
                (false, false) if line.starts_with('#') => out.push(line.to_string()),
                _ => {}
            }
        }
        out
    };
    let mut sim = support::small();
    sim.writes("request", "Greet the user.");
    let plain = sim.enter(&sim.round().expect("the plan is entered"), false);
    let mut sim = support::small();
    sim.writes("request", content);
    let entered = sim.enter(&sim.round().expect("the plan is entered"), false);
    let fenced = format!("`````\n{}\n`````", content.trim_end_matches('\n'));
    let shown = given("request", 1, &by_owner(), &fenced);
    assert!(
        entered.text.contains(&shown),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
    assert_eq!(headings(&entered.text), headings(&plain.text), "{}", entered.text);
}

#[test]
fn a_cell_entered_in_the_session_that_handed_in_what_it_is_given_is_sent_a_line_for_each_with_its_version() {
    let mut sim = support::small();
    sim.writes("request", "Greet the user.");
    carry(&mut sim, &[("plan", "Greet by name.", None)]);
    let round = sim.round().expect("the build is entered");
    let entered = sim.enter(&round, false);
    let (plan, request) = (sim.number("plan"), sim.number("request"));
    let outputs = returns(&["- `code`: "]);
    // The build never worked from either: each is new to it, and the session holds it already.
    let expected = message(&[
        kept(&[("plan", plan)]),
        heading("Build"),
        held("request", request, &by_owner(), None),
        held("plan", plan, &by_line("engineer"), None),
        outputs.clone(),
        task("Build what the plan says."),
        ran_by(&[("plan", None, &[plan])]),
    ]);
    assert_eq!(entered.text, expected);
    assert_eq!(
        entered.fills,
        [
            part("outputs", &outputs),
            part("task", &task("Build what the plan says."))
        ]
    );
    assert_eq!(entered.situation.data["request"], Stands::HoldsNew);
}

#[test]
fn a_cell_of_another_line_is_sent_whole_what_its_session_lacks() {
    let mut sim = support::small();
    sim.writes("request", "Greet the user.");
    carry(&mut sim, &[("plan", "Greet by name.", None)]);
    carry(&mut sim, &[("code", CODE, None)]);
    let round = sim.round().expect("the review is entered");
    let entered = sim.enter(&round, false);
    let (code, plan) = (sim.number("code"), sim.number("plan"));
    // What a block marked so is is told in the rules of what a return holds, after the task.
    let outputs = returns(&[
        "- `opinions`: ",
        "- `verdict`, a choice, one of `yes`, `no` (hand it in every time): ",
    ]);
    let expected = message(&[
        heading("Review"),
        work(),
        given("plan", plan, &by_line("engineer"), &fence("Greet by name.")),
        given("code", code, &by_line("engineer"), &fence(CODE)),
        outputs.clone(),
        task("Review the code."),
        hands_in(&["verdict"]),
        ran_by(&[("code", None, &[code])]),
    ]);
    assert_eq!(entered.text, expected);
    let (code, plan) = (sim.version("code"), sim.version("plan"));
    // The line is new to the session, so what the work is comes first, then each datum whole in the order it is given.
    assert_eq!(entered.fills[0], part("work", &work()));
    assert_eq!(entered.fills[1..3], [whole("plan", plan), whole("code", code)]);
}

#[test]
fn a_cell_entered_again_is_sent_what_is_new_and_its_task_by_its_held_line() {
    let sim = reviewed();
    let round = sim.round().expect("the plan is entered again");
    let entered = sim.enter(&round, false);
    let (code, opinions) = (sim.number("code"), sim.number("opinions"));
    let expected = message(&[
        kept(&[("code", code)]),
        heading("Plan"),
        given("opinions", opinions, &by_line("reviewer"), &fence("Name the error.")),
        task_held("Plan"),
        ran_by(&[("opinions", None, &[opinions])]),
    ]);
    assert_eq!(entered.text, expected);
    assert_eq!(entered.fills, [whole("opinions", sim.version("opinions"))]);
}

#[test]
fn a_datum_the_session_holds_that_is_new_to_the_cell_is_sent_its_held_line() {
    let mut sim = reviewed();
    let first = sim.number("plan");
    carry(&mut sim, &[("plan", "Greet by name, and say why.", None)]);
    let round = sim.round().expect("the build is entered again");
    let entered = sim.enter(&round, false);
    let plan = sim.number("plan");
    let expected = message(&[
        kept(&[("plan", plan)]),
        heading("Build"),
        held("plan", plan, &by_line("engineer"), Some(first)),
        task_held("Build"),
        ran_by(&[("plan", Some(first), &[plan])]),
    ]);
    assert_eq!(entered.text, expected);
    assert_eq!(entered.fills, []);
    assert_eq!(entered.situation.data["plan"], Stands::HoldsLatest);
}

// A version is told by its number among the versions of its datum, never by its place in the work's records: the
// plan's second version, with the code, the opinions and the verdict written between its first and it, is version 2,
// and the first, which the build last worked from, version 1 (decision a-version-is-numbered-within-its-datum).
#[test]
fn a_datum_s_second_version_is_told_as_version_2_whatever_was_written_between_its_versions() {
    let mut sim = reviewed();
    carry(&mut sim, &[("plan", "Greet by name, and say why.", None)]);
    let places = sim.versions("plan");
    assert!(
        places[1].0 > places[0].0 + 2,
        "other data were written between: {places:?}"
    );
    let round = sim.round().expect("the build is entered again");
    let entered = sim.enter(&round, false);
    let text = &entered.text;
    assert!(
        text.starts_with(&format!("{}\n", kept(&[("plan", 2)]))),
        "{}",
        test_support::cut(text, 2_000)
    );
    let line = held("plan", 2, &by_line("engineer"), Some(1));
    assert!(text.contains(&line), "{}", test_support::cut(text, 2_000));
    assert!(
        text.contains(&ran_by(&[("plan", Some(1), &[2])])),
        "{}",
        test_support::cut(text, 2_000)
    );
}

// The line of a datum new to the cell says the version the cell last consumed where it consumed one, and the versions
// new to it that changed its meaning, one by its number and more by the first, the last and how many, as the words
// beside the flows say them; where none did it says no more (design document `data-and-context`, 11). The same
// message is built from the numbers the cell is told, each way they can stand.
#[test]
fn a_datum_s_line_names_the_versions_that_changed_the_meaning_and_no_clause_where_none_did() {
    let mut sim = support::small();
    sim.writes("request", "Greet the user.");
    let round = sim.round().expect("the plan is entered");
    let entered = sim.enter(&round, false);
    let told = |last: Option<u64>, changed: &[u64]| {
        let mut run = entered.run.clone();
        let new = NewVersions {
            last,
            changed: match changed {
                [] => None,
                [first, ..] => Some(Span {
                    first: *first,
                    // default: a list that is not empty has a last.
                    to: changed.last().copied().unwrap_or(*first),
                    count: changed.len(),
                }),
            },
        };
        run.new
            .insert("request".to_string(), vec![(BlockId::from("request"), new)]);
        let cell = sim.cell(&round);
        let sent = context::message(&sim.flow, &sim.words, cell, &entered.situation, Values::Run(&run));
        context::message::text(&sent)
    };
    // The part is the last of the message, and says each way the numbers can stand in the words of the part.
    let cases: [(Option<u64>, &[u64]); 6] = [
        (None, &[1]),
        (None, &[1, 3, 4]),
        (Some(2), &[3]),
        (Some(2), &[3, 5]),
        (Some(2), &[]),
        (None, &[]),
    ];
    for (last, changed) in cases {
        let text = told(last, changed);
        let part = ran_by(&[("request", last, changed)]);
        assert!(
            text.ends_with(&format!("{part}\n")),
            "{last:?} {changed:?}: {}",
            test_support::cut(&text, 2_000)
        );
    }
}

#[test]
fn a_datum_given_latest_is_sent_whole_where_the_session_lacks_it_and_its_held_line_where_it_holds_it_new() {
    let mut sim = support::small();
    sim.writes("request", "Greet the user.");
    carry(&mut sim, &[("plan", "Greet by name.", None)]);
    carry(&mut sim, &[("code", CODE, None)]);
    let first = sim.number("request");
    // The build worked from the first request; the plan, run by the new one, takes it into the line's session, while
    // the review goes on beside it.
    sim.writes("request", "Greet the user by name.");
    let round = loop {
        let round = sim.round().expect("a round is given");
        match sim.cell(&round).id.as_str() {
            "build" => break round,
            "plan" => carry(&mut sim, &[("plan", "Greet by name, and say why.", None)]),
            _ => carry(
                &mut sim,
                &[("opinions", "Fine.", None), ("verdict", "yes", Some("yes"))],
            ),
        };
    };
    let (lacking, holding) = (sim.enter(&round, true), sim.enter(&round, false));
    let request = sim.number("request");
    assert_eq!(lacking.situation.data["request"], Stands::Lacks);
    assert_eq!(holding.situation.data["request"], Stands::HoldsLatest);
    let sent = |entered: &Entered| {
        (entered.sent.iter())
            .find(|s| s.block.as_deref() == Some("request"))
            .map(|s| as_written(&s.pieces))
    };
    assert_eq!(
        sent(&lacking),
        Some(given(
            "request",
            request,
            &by_owner(),
            &fence("Greet the user by name.")
        ))
    );
    assert_eq!(sent(&holding), Some(held("request", request, &by_owner(), Some(first))));
    assert_ne!(lacking.text, holding.text);
}

#[test]
fn what_changed_since_the_version_the_session_holds_is_sent_as_a_change_that_rebuilds_the_latest() {
    let mut sim = reviewed();
    let first = Seq(sim.version("code"));
    carry(&mut sim, &[("plan", "Greet by name, and say why.", None)]);
    sim.writes("notes", "first");
    sim.writes("notes", "second");
    let changed = CODE.replace("print(what)", "print(what, \"!\")");
    carry(&mut sim, &[("code", &changed, None)]);
    let round = sim.round().expect("the review is entered again");
    let entered = sim.enter(&round, false);
    let (code, plan) = (Seq(sim.version("code")), sim.version("plan"));
    let notes = sim.versions("notes");
    let diff = entered.run.data[&BlockId::from("code")].diff.clone().expect("a change");
    assert_eq!(context::diff::apply(CODE, &diff).as_deref(), Some(changed.as_str()));
    let fills = [
        whole("plan", plan),
        whole("notes", notes[0].0),
        whole("notes", notes[1].0),
        Fill::Change {
            block: BlockId::from("code"),
            version: code,
            since: first,
        },
    ];
    assert_eq!(entered.fills, fills);
    // Each told by its number among its block's versions: the code's first and second, the notes' first and second.
    let text = &entered.text;
    let line = change("code", 1, 2, &by_line("engineer"), &fence(&diff));
    assert!(text.contains(&line), "{}", test_support::cut(text, 2_000));
    let notes = format!(
        "{}\n\n{}\n\n",
        given("notes", 1, &by_owner(), &fence("first")),
        given("notes", 2, &by_owner(), &fence("second"))
    );
    assert!(text.contains(&notes), "{}", test_support::cut(text, 2_000));
}

#[test]
fn a_session_reopened_is_filled_from_the_top_and_holds_no_return() {
    let sim = reviewed_then(Some("engineer"));
    let round = sim.round().expect("the plan is entered again");
    let entered = sim.enter(&round, false);
    let blocks: Vec<&str> = (entered.fills.iter())
        .filter_map(|f| match f {
            Fill::Whole { block, .. } => Some(block.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(blocks, ["plan", "request", "opinions"]);
    assert!(
        entered
            .fills
            .contains(&Fill::part("task", &task("Write the plan for the request.")))
    );
    assert!(
        !entered.text.starts_with(kept_opening()),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
    assert_eq!(sim.enter(&round, true), entered);
}

#[test]
fn compaction_repeats_neither_the_request_given_before_it_nor_the_plan_returned_after_it() {
    let mut sim = support::small();
    sim.writes("request", "Greet the user.");
    let round = sim.round().expect("the plan is entered");
    let entered = sim.enter(&round, false);
    sim.tries(&round, 1, entered.fills);
    let came = Came::hands_in(vec![engine::Handed {
        block: BlockId::from("plan"),
        content: "Greet by name.".to_string(),
        matters: true,
        value: None,
    }]);
    sim.returns(&round, came, 2);
    let round = sim.round().expect("the build is entered");
    let entered = sim.enter(&round, false);
    let request = sim.version("request");
    assert!(!entered.fills.contains(&part("work", &work())));
    assert!(!entered.fills.contains(&whole("request", request)));
    assert!(!entered.text.contains("Greet the user."));
    assert!(!entered.fills.contains(&whole("plan", sim.version("plan"))));
    assert!(
        entered.text.starts_with(&kept(&[("plan", sim.number("plan"))])),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
}

#[test]
fn a_run_entered_for_the_results_of_its_calls_is_sent_them_once() {
    let mut sim = reviewed();
    carry(&mut sim, &[("plan", "Greet by name, and say why.", None)]);
    carry(&mut sim, &[("code", CODE, None)]);
    let round = sim.round().expect("the review is entered again");
    let entered = sim.enter(&round, false);
    sim.tries(&round, 1, entered.fills);
    let ask = Ask::Tool {
        name: "query".to_string(),
        input: "{\"sql\": \"select 1\"}".to_string(),
    };
    sim.returns(&round, Came::asks(vec![ask]), 0);
    let call = sim.calls()[0];
    sim.done(call, "1");
    let round = sim.round().expect("the review is entered for the result");
    let entered = sim.enter(&round, false);
    let results = results(&[("query", "{\"sql\": \"select 1\"}", "1")]);
    assert!(
        entered.text.contains(&results),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
    assert_eq!(entered.fills.last(), Some(&Fill::Results(vec![call])));
    // The code, which the run that asked dealt with nothing of, is new to the cell still, and held by the session.
    assert_eq!(entered.situation.data["code"], Stands::HoldsLatest);
}

/// A request of a tool, numbered.
fn asked(name: &str, n: usize) -> Ask {
    Ask::Tool {
        name: name.to_string(),
        input: format!("{{\"n\": {n}}}"),
    }
}

/// The review asks for `n` calls of the tool `query` in one return, each on an input of its own, and is given each its
/// result (`sizes`, in the order asked, a result of that many bytes each), so that it is entered for the results.
fn asked_calls(sizes: &[usize]) -> (Sim, support::Given, Vec<HaltId>) {
    let mut sim = reviewed();
    carry(&mut sim, &[("plan", "Greet by name, and say why.", None)]);
    carry(&mut sim, &[("code", CODE, None)]);
    let round = sim.round().expect("the review is entered again");
    let entered = sim.enter(&round, false);
    sim.tries(&round, 1, entered.fills);
    let asks = (0..sizes.len())
        .map(|n| Ask::Tool {
            name: "query".to_string(),
            input: format!("{{\"sql\": \"select {n}\"}}"),
        })
        .collect();
    sim.returns(&round, Came::asks(asks), 0);
    let calls = sim.calls();
    assert_eq!(calls.len(), sizes.len());
    for (call, size) in calls.iter().zip(sizes) {
        sim.done(*call, &"r".repeat(*size));
    }
    let round = sim.round().expect("the review is entered for the results");
    (sim, round, calls)
}

/// What the carrier gives of the result of each call: the result as it is, and the sentence that stands in its place,
/// which names the call.
fn given_results(calls: &[HaltId], sizes: &[usize]) -> BTreeMap<HaltId, context::GivenResult> {
    (calls.iter().zip(sizes))
        .map(|(call, size)| {
            let given = context::GivenResult {
                full: "r".repeat(*size),
                left_out: format!("(Left out: call {}.)", call.0),
            };
            (*call, given)
        })
        .collect()
}

/// What the round is sent, its results given as `given` says.
fn entered_with_results(sim: &Sim, round: &support::Given, given: &BTreeMap<HaltId, context::GivenResult>) -> Entered {
    entered_anew_with_results(sim, round, given, false)
}

/// What the round is sent, its results given as `given` says, in a session begun anew where `anew` says so.
fn entered_anew_with_results(
    sim: &Sim,
    round: &support::Given,
    given: &BTreeMap<HaltId, context::GivenResult>,
    anew: bool,
) -> Entered {
    let changes = sim.changes(round);
    let carried = context::Carried {
        project_notice: None,
        about: context::sim::FOR,
        main: None,
        compared: &sim.compared,
        changes: &changes,
        against: &BTreeMap::new(),
        given_as: &BTreeMap::new(),
        added: &BTreeMap::new(),
        named: &sim.named,
        results: given,
    };
    context::enter(
        &sim.flow,
        &sim.words,
        &sim.work,
        round.run,
        round.number,
        &carried,
        anew,
    )
    .expect("the round is entered")
}

/// What a round is told of the results of the calls `asked_calls` made, the results of the first `left` of them given as
/// `given` says they are left out, the others as they are.
fn told_results(calls: &[HaltId], sizes: &[usize], left: usize) -> String {
    let given = given_results(calls, sizes);
    let said: Vec<(String, String, String)> = (calls.iter().enumerate())
        .map(|(n, call)| {
            let result = match n < left {
                true => given[call].left_out.clone(),
                false => given[call].full.clone(),
            };
            ("query".to_string(), format!("{{\"sql\": \"select {n}\"}}"), result)
        })
        .collect();
    results(
        &said
            .iter()
            .map(|(a, b, c)| (a.as_str(), b.as_str(), c.as_str()))
            .collect::<Vec<_>>(),
    )
}

// The results a round is given are given whole within `bytes` of `results.toml`, counted from the latest call, and each
// older one is given under its heading as the sentence the carrier made of it, which says where its whole is. Fails
// where the round is given every result whole, gives the oldest ones whole and the latest left out, or leaves a heading
// out.
#[test]
fn the_results_a_round_is_given_are_whole_within_the_bytes_counted_from_the_latest_and_the_older_stand_as_their_sentences()
 {
    let bytes = told().results.bytes;
    let size = bytes / 4 + 1;
    let sizes = [size; 6];
    let (sim, round, calls) = asked_calls(&sizes);
    let given = given_results(&calls, &sizes);
    let entered = entered_with_results(&sim, &round, &given);
    // Three of them are within `bytes`, and the fourth from the latest would pass it.
    let expected = told_results(&calls, &sizes, 3);
    assert!(
        entered.text.contains(&expected),
        "{}",
        test_support::cut(&entered.text, 3_000)
    );
    assert_eq!(
        entered.fills.last(),
        Some(&Fill::Results(calls)),
        "the session holds all six as given, the sentences among them"
    );
}

// A round whose results together are within `bytes` is given every one whole, as it was before there was a bound.
#[test]
fn the_results_a_round_is_given_within_the_bytes_are_all_given_whole() {
    let bytes = told().results.bytes;
    let sizes = [bytes / 4; 4];
    let (sim, round, calls) = asked_calls(&sizes);
    let entered = entered_with_results(&sim, &round, &given_results(&calls, &sizes));
    let expected = told_results(&calls, &sizes, 0);
    assert!(
        entered.text.contains(&expected),
        "{}",
        test_support::cut(&entered.text, 3_000)
    );
}

// The latest result is given whole though it alone passes `bytes`, and each older one is left out.
#[test]
fn the_latest_result_is_given_whole_though_it_alone_passes_the_bytes() {
    let bytes = told().results.bytes;
    let sizes = [bytes / 2, bytes + 10];
    let (sim, round, calls) = asked_calls(&sizes);
    let entered = entered_with_results(&sim, &round, &given_results(&calls, &sizes));
    let expected = told_results(&calls, &sizes, 1);
    assert!(
        entered.text.contains(&expected),
        "{}",
        test_support::cut(&entered.text, 3_000)
    );
}

// Once a result would pass `bytes`, it and every older one is left out, however small the older one is: a later, smaller
// result is not taken into the room the one left out would have taken.
#[test]
fn once_a_result_is_left_out_every_older_one_is_left_out_though_it_would_fit() {
    let bytes = told().results.bytes;
    // Oldest first: one byte, then a result that does not fit beside the latest, then the latest.
    let sizes = [1, bytes / 2 + 10, bytes / 2];
    let (sim, round, calls) = asked_calls(&sizes);
    let entered = entered_with_results(&sim, &round, &given_results(&calls, &sizes));
    let expected = told_results(&calls, &sizes, 2);
    assert!(
        entered.text.contains(&expected),
        "{}",
        test_support::cut(&entered.text, 3_000)
    );
}

// Forty-four results of 20 KB are given in the bytes the words allow and the sentences of the rest, and the owner's word
// or a call the work does not hold, which has no result of the carrier's, is given whole and counted by its text.
#[test]
fn forty_four_results_are_given_within_the_bytes_and_a_call_the_carrier_gave_nothing_of_is_given_whole() {
    let bytes = told().results.bytes;
    let sizes = vec![20_000; 44];
    let (mut sim, round, calls) = asked_calls(&sizes);
    // The first call is one the work does not hold: its result is the records' own, and the carrier gives none.
    sim.work.halts.remove(&calls[0]);
    let mut given = given_results(&calls, &sizes);
    given.remove(&calls[0]);
    let entered = entered_with_results(&sim, &round, &given);
    let heading = told().results.heading.clone();
    let after = told().results.after.clone();
    let part = under_results(&entered.text, &heading, &after);
    let whole = bytes / 20_000;
    assert_eq!(
        part.matches(&"r".repeat(20_000)).count(),
        whole + 1,
        "{whole} whole and the one the work does not hold"
    );
    let sentences = part.matches("(Left out: call ").count();
    assert_eq!(sentences, 44 - whole - 1);
    assert!(
        part.len() <= bytes + 20_000 + 44 * 300,
        "{} bytes for {bytes} allowed",
        part.len()
    );
}

/// What a message holds of the results, from their heading to what follows them.
fn under_results<'a>(text: &'a str, heading: &str, after: &str) -> &'a str {
    let from = text
        .find(heading)
        .unwrap_or_else(|| panic!("{heading} is in {}", test_support::cut(text, 2_000)));
    let rest = &text[from..];
    let to = rest.rfind(after).expect("the words after the results are in it");
    &rest[..to]
}

/// The review asks three queries and a run of the tests, each query's result half of what a message gives of results
/// whole and the tests' a quarter, together past it by a query's: gives the work, the round entered for the results, the
/// four results in the order they were asked, and what the carrier gives of each, the queries told to be asked again
/// where they are left out and the tests' named by the file that holds them.
fn past_the_results_bound() -> (Sim, support::Given, [String; 4], BTreeMap<HaltId, context::GivenResult>) {
    let mut sim = reviewed();
    carry(&mut sim, &[("plan", "Greet by name, and say why.", None)]);
    carry(&mut sim, &[("code", CODE, None)]);
    let round = sim.round().expect("the review is entered again");
    let entered = sim.enter(&round, false);
    sim.tries(&round, 1, entered.fills);
    let asks = vec![
        asked("query", 1),
        asked("query", 2),
        asked("query", 3),
        asked("run_tests", 4),
    ];
    sim.returns(&round, Came::asks(asks), 0);
    let words = &told().results;
    let (half, quarter) = (words.bytes / 2, words.bytes / 4);
    let results = [
        "a".repeat(half),
        "b".repeat(half),
        "c".repeat(half),
        "d".repeat(quarter),
    ];
    let calls = sim.calls();
    for (call, result) in calls.iter().zip(&results) {
        sim.done(*call, result);
    }
    let given = (calls.iter().zip(&results).enumerate())
        .map(|(n, (call, result))| {
            let left_out = match n {
                3 => format!("(The tests' result is in the file of call {}.)", call.0),
                _ => not_given(),
            };
            let given = context::GivenResult {
                full: result.clone(),
                left_out,
            };
            (*call, given)
        })
        .collect();
    let round = sim.round().expect("the review is entered for the results");
    (sim, round, results, given)
}

/// What stands in place of a result of a tool that keeps none, which the bound of a message's results leaves out.
fn not_given() -> String {
    let words = &told().results;
    fill(&words.not_given, &[("most", &words.bytes.to_string())])
}

/// That the message gives the last query's result and the tests', and leaves out the first two queries', each told to
/// be asked again.
fn leaves_out_the_first_two(text: &str, results: &[String; 4]) {
    assert_eq!(
        text.matches(&not_given()).count(),
        2,
        "{}",
        test_support::cut(text, 2_000)
    );
    assert!(
        !text.contains(&results[0]) && !text.contains(&results[1]),
        "the earliest two are left out"
    );
    assert!(
        text.contains(&results[2]) && text.contains(&results[3]),
        "the latest query and the tests are given"
    );
}

// The results a round is given are given whole within what a message gives of them (`results.toml`), counted from the
// latest: three queries and a run of the tests past it leave out the first two queries, each in the sentence the
// carrier made of it, which tells a result of a tool that keeps none to be asked for again. Fails where the bound is
// passed, where a later result is left out before an earlier one, or where a result left out is given whole.
#[test]
fn the_results_past_what_a_message_gives_leave_out_the_earliest_in_the_sentence_the_carrier_made_of_each() {
    let (sim, round, results, given) = past_the_results_bound();
    let entered = entered_with_results(&sim, &round, &given);
    leaves_out_the_first_two(&entered.text, &results);
}

// The round after one whose return was sent back, in a session that holds nothing, as one begun again under it, is
// given every result of its run again, which the bound holds as it held the first: the earliest left out, each said.
// Fails where results given again pass the bound, or where a session that holds nothing is given none.
#[test]
fn results_given_again_in_a_session_begun_anew_are_held_to_the_bound_as_the_first_time() {
    let (mut sim, round, results, given) = past_the_results_bound();
    let entered = entered_with_results(&sim, &round, &given);
    sim.tries(&round, 1, entered.fills);
    let mut came = Came::hands_in(Vec::new());
    came.found = vec![Unmet::NotATool {
        name: "browse".to_string(),
    }];
    sim.returns(&round, came, 0);
    let again = sim.round().expect("the review is entered again after it was sent back");
    let entered = entered_anew_with_results(&sim, &again, &given, true);
    assert!(
        entered.situation.sent_back,
        "{}",
        test_support::short(&entered.situation)
    );
    leaves_out_the_first_two(&entered.text, &results);
}

// A result left out is asked for again as any call is, and the round entered for it is given it, as it fits now.
// Fails where a call asked again is answered as left out, or where its result is not given.
#[test]
fn a_result_left_out_and_asked_for_again_is_given_in_the_next_round() {
    let (mut sim, round, results, mut given) = past_the_results_bound();
    let entered = entered_with_results(&sim, &round, &given);
    leaves_out_the_first_two(&entered.text, &results);
    sim.tries(&round, 1, entered.fills);
    sim.returns(&round, Came::asks(vec![asked("query", 1)]), 0);
    let call = *sim.calls().last().expect("the query is asked again");
    sim.done(call, &results[0]);
    given.insert(
        call,
        context::GivenResult {
            full: results[0].clone(),
            left_out: not_given(),
        },
    );
    let round = sim.round().expect("the review is entered for the result asked again");
    let entered = entered_with_results(&sim, &round, &given);
    assert!(
        entered.text.contains(&results[0]),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
    assert!(
        !entered.text.contains(&not_given()),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
}

// A result the work holds no halt for is headed by its number, as the words of `results.toml` say, filled in the place
// the words name.
#[test]
fn a_run_entered_for_the_result_of_a_halt_the_work_does_not_hold_is_headed_by_its_number() {
    let mut sim = reviewed();
    carry(&mut sim, &[("plan", "Greet by name, and say why.", None)]);
    carry(&mut sim, &[("code", CODE, None)]);
    let round = sim.round().expect("the review is entered again");
    let entered = sim.enter(&round, false);
    sim.tries(&round, 1, entered.fills);
    let ask = Ask::Tool {
        name: "query".to_string(),
        input: "{\"sql\": \"select 1\"}".to_string(),
    };
    sim.returns(&round, Came::asks(vec![ask]), 0);
    let halt = sim.calls()[0];
    sim.done(halt, "1");
    sim.work.halts.remove(&halt);
    let round = sim.round().expect("the review is entered for the result");
    let entered = sim.enter(&round, false);
    let head = fill(&told().results.unknown, &[("halt", &halt.0.to_string())]);
    assert!(
        entered.text.contains(&format!("{head}\n\n1")),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
    assert!(
        !entered.text.contains("{halt}"),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
}

#[test]
fn a_round_after_its_return_was_sent_back_is_sent_why() {
    let mut sim = support::small();
    sim.writes("request", "Greet the user.");
    carry(&mut sim, &[("plan", "Greet by name.", None)]);
    carry(&mut sim, &[("code", CODE, None)]);
    carry(&mut sim, &[("opinions", "Name the error.", None)]);
    let round = sim.round().expect("the review's next round");
    assert_eq!(round.number, 2);
    let entered = sim.enter(&round, false);
    let missing = fault("not_handed_in", &[("block", "verdict")]);
    assert!(
        entered.text.contains(&sent_back(&[missing], &told().sent_back.again)),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
    assert_eq!(entered.fills, [Fill::SentBack { round: 2 }]);
    assert!(
        !entered.situation.whole,
        "a return that did the cell's work is not given whole again"
    );
    assert_eq!(
        entered.run.sent_back,
        [(
            None,
            vec![Unmet::NotHandedIn {
                block: "verdict".into()
            }]
        )]
    );
    // In a session that holds nothing, the run's task and data come again, with why.
    let anew = sim.enter(&round, true);
    assert!(anew.fills.contains(&Fill::part("task", &task("Review the code."))));
    assert!(
        anew.text.contains(&told().sent_back.heading),
        "{}",
        test_support::cut(&anew.text, 2_000)
    );
}

// A return that asked for calls holds nothing the next completes, so the round after it is told to give it whole: its
// situation says so, and what the page shows for that situation ends the reasons as the round does, where a return that
// did the cell's work ends them in `again`. The page also shows the text of each ending, as the files define it.
#[test]
fn a_round_told_to_give_a_return_whole_again_says_so_in_its_situation_and_the_page_ends_its_reasons_as_the_round_does()
{
    let (only_what_is_listed, whole_again) = (told().sent_back.again.as_str(), told().sent_back.again_whole.as_str());
    let ends_in = |sent: &[context::Sent], ending: &str| {
        let part = (sent.iter().find(|s| s.part == flow::agents::Part::SentBack.name())).expect("the reasons are sent");
        let text = as_written(&part.pieces);
        assert!(text.ends_with(ending), "{ending:?} is not the end of {text:?}");
    };
    let mut sim = support::small();
    sim.writes("request", "Greet the user.");
    carry(&mut sim, &[("plan", "Greet by name.", None)]);
    let round = sim.round().expect("the build is entered");
    let entered = sim.enter(&round, sim.begins(&round));
    sim.tries(&round, 1, entered.fills);
    let asks = Ask::Tool {
        name: "query".to_string(),
        input: "{}".to_string(),
    };
    let mut came = Came::asks(vec![asks]);
    came.found = vec![Unmet::NotATool {
        name: "query".to_string(),
    }];
    sim.returns(&round, came, 0);
    let again = sim.round().expect("the build's round after it was sent back");
    let entered = sim.enter(&again, false);
    assert!(
        entered.situation.sent_back && entered.situation.whole,
        "{}",
        test_support::short(&entered.situation)
    );
    ends_in(&entered.sent, whole_again);
    let cell = sim.cell(&again);
    let page = |situation: &context::Situation| {
        context::message(&sim.flow, &sim.words, cell, situation, Values::Slots(&sim.named))
    };
    ends_in(&page(&entered.situation), whole_again);
    let plain = context::Situation {
        whole: false,
        completes: true,
        ..entered.situation.clone()
    };
    ends_in(&page(&plain), only_what_is_listed);
    // The two endings are two lines the written situations are held to, and a situation stands in one of them, so that
    // a situation is written for each.
    let given = |situation: &context::Situation| -> Vec<String> {
        (context::situations::stood(cell, situation).into_iter())
            .filter(|line| line.contains("given why a return was sent back"))
            .collect()
    };
    assert_eq!(given(&entered.situation).len(), 1, "{:?}", given(&entered.situation));
    assert_eq!(given(&plain).len(), 1, "{:?}", given(&plain));
    assert_ne!(given(&entered.situation), given(&plain));
    // The files' definition of the message shows both endings.
    let defined = context::defined(&sim.flow, &sim.words, cell);
    let reasons = (defined.iter().find(|d| d.part == flow::agents::Part::SentBack)).expect("the part is defined");
    assert!(
        as_written(&reasons.pieces).ends_with(only_what_is_listed),
        "{:?}",
        reasons.pieces
    );
    assert!(as_written(&reasons.whole).ends_with(whole_again), "{:?}", reasons.whole);
}

// Each thing a return is sent back for, as one sample of it and the key its words have in `[faults]` of
// `agents/return/sent_back.toml`, written here by hand. The one list makes `reasons()`, the samples, and `written()`, a
// match with no wildcard over `Unmet`: a reason added to `Unmet` does not compile until it is listed here with its key.
macro_rules! reasons {
    ($($variant:ident $({ $($field:ident: $value:expr),* })? => $key:literal,)*) => {
        fn reasons() -> Vec<Unmet> {
            let named = Unmet::NotATest { path: "x".into(), from: Some("abc".into()), agents: None };
            let restored = Unmet::NotATest { path: "x".into(), from: None, agents: Some("abc".into()) };
            vec![$(Unmet::$variant $({ $($field: $value),* })?,)* named, restored]
        }

        fn written(unmet: &Unmet) -> &'static str {
            match unmet {
                // The one variant with three sentences: one names the object to restore from, one the commit that holds
                // the run's version where the engine put the file back.
                Unmet::NotATest { agents: Some(_), .. } => "not_a_test_restored",
                Unmet::NotATest { from: Some(_), .. } => "not_a_test_from",
                $(Unmet::$variant $({ $($field: _),* })? => $key),*
            }
        }
    };
}

reasons! {
    AsksNothing => "asks_nothing",
    NotAnOutput { block: BlockId::from("b") } => "not_an_output",
    WrittenTwice { block: BlockId::from("b") } => "written_twice",
    NoValue { block: BlockId::from("b") } => "no_value",
    NotAValue { block: BlockId::from("b"), value: "v".into() } => "not_a_value",
    NotAChoice { block: BlockId::from("b") } => "not_a_choice",
    NotHandedIn { block: BlockId::from("b") } => "not_handed_in",
    NothingBut { block: BlockId::from("b"), value: "v".into(), besides: vec![] } => "nothing_but",
    Unreadable { why: "x".into() } => "unreadable",
    NotRunBy { block: BlockId::from("b") } => "not_run_by",
    DealtWithTwice { block: BlockId::from("b") } => "dealt_with_twice",
    DealtWithNothing => "dealt_with_nothing",
    WrittenOver { block: BlockId::from("b"), version: Seq(1) } => "written_over",
    ChoiceChanged { block: BlockId::from("b") } => "choice_changed",
    UnchangedDialogue { block: BlockId::from("b") } => "unchanged_dialogue",
    UnchangedFirst { block: BlockId::from("b") } => "unchanged_first",
    AsksAndWorks => "asks_and_works",
    NotWatched { name: "x".into() } => "not_watched",
    NotATool { name: "x".into() } => "not_a_tool",
    TooManyRequests { name: "x".into(), count: 2, most: 1 } => "too_many_requests",
    TooManyLines { block: BlockId::from("b"), lines: 21, most: 20 } => "too_many_lines",
    UnchangedNotWritten { block: BlockId::from("b") } => "unchanged_not_written",
    QuestionTaken { name: "x".into() } => "question_taken",
    NoSuchQuestion { name: "x".into() } => "no_such_question",
    QuestionAnswered { name: "x".into() } => "question_answered",
    QuestionTwice { name: "x".into() } => "question_twice",
    NotAnOption { name: "x".into() } => "not_an_option",
    NotAnswerable { name: "x".into() } => "not_answerable",
    NotAnswered { name: "x".into() } => "not_answered",
    NotReplied { block: BlockId::from("b"), reference: "#4/3".into() } => "not_replied",
    Unexplained { path: "x".into() } => "unexplained",
    Refused { path: "x".into() } => "refused",
    UnexplainedExpected { path: "x".into() } => "unexplained_expected",
    NotATest { path: "x".into(), from: None, agents: None } => "not_a_test",
    NotByIdentity { commit: "c".into(), author: "a".into(), committer: "a".into(), identity: "i".into() } => "not_by_identity",
    Uncommitted { changes: "x".into() } => "uncommitted",
    Merging { changes: "x".into() } => "merging",
    TreeUnchanged { name: "x".into(), blocks: vec![] } => "tree_unchanged",
    NotAnEntry { block: None, line: "x".into() } => "not_an_entry",
    TreeForm { lines: vec![] } => "tree_form",
    Unanswered { block: BlockId::from("b"), runs: vec![] } => "unanswered",
    WordOwed { name: BlockId::from("b"), watched: vec![BlockId::from("c")] } => "word_owed",
    WordOwedAlone { name: BlockId::from("b") } => "word_owed_alone",
    NoPoint { block: BlockId::from("b"), value: "v".into(), name: BlockId::from("b") } => "no_point",
    WouldStall { blocks: vec![BlockId::from("b")] } => "would_stall",
    ChangedWhileHeldBack { blocks: vec![BlockId::from("b")] } => "changed_while_held_back",
    WaitStands { block: BlockId::from("b"), reference: "r".into() } => "wait_stands",
    OwnerMessage { block: BlockId::from("b"), reference: "#4/3".into() } => "owner_message",
    NoSuchWait { name: "q".into() } => "no_such_wait",
    NothingLeftToWait => "nothing_left_to_wait",
    WaitAnswerable { block: BlockId::from("b"), reference: "r".into() } => "wait_answerable",
}

// Each reason a return is sent back for has the key its words have in `[faults]` of the file, which the owner's page
// shows beside the values recorded of it, and the file has no key that is no reason's: a key given to the wrong
// reason, a reason with none and a key of the file no reason has each fail.
#[test]
fn each_reason_for_sending_a_return_back_has_its_key_in_the_file_and_its_words_there() {
    let agents = support::beside();
    let mut listed: Vec<&str> = Vec::new();
    for unmet in &reasons() {
        let key = written(unmet);
        assert_eq!(unmet.key(), key);
        assert!(
            agents.sent_back.faults.text(key).is_some_and(|words| !words.is_empty()),
            "`{key}` has no words in `[faults]`"
        );
        listed.push(key);
    }
    let file_text =
        std::fs::read_to_string(support::root().join("agents/return/sent_back.toml")).expect("the file is read");
    let in_faults = file_text.lines().skip_while(|line| *line != "[faults]").skip(1);
    let mut file: Vec<&str> = (in_faults.take_while(|line| !line.starts_with('[')))
        .filter_map(|line| line.split_once(" = ").map(|(key, _)| key))
        .collect();
    listed.sort_unstable();
    file.sort_unstable();
    assert_eq!(
        listed, file,
        "the keys of `[faults]` are those of the reasons, each once"
    );
}

// One return tried to withdraw 1,606 questions that never stood. Keep the count and a sample beside other faults.
#[test]
fn many_missing_questions_share_one_correction_without_hiding_other_faults() {
    let mut sim = support::small();
    sim.writes("request", "Greet the user.");
    carry(&mut sim, &[("plan", "Greet by name.", None)]);
    let round = sim.round().expect("the build is entered");
    let entered = sim.enter(&round, sim.begins(&round));
    sim.tries(&round, 1, entered.fills);
    let mut came = Came::hands_in(Vec::new());
    came.found = (0..1606)
        .map(|i| Unmet::NoSuchQuestion {
            name: format!("question-{i}"),
        })
        .collect();
    came.found.insert(
        1,
        Unmet::Unexplained {
            path: "AGENTS.md".into(),
        },
    );
    sim.returns(&round, came, 0);
    let again = sim.round().expect("the correction");
    let entered = sim.enter(&again, false);
    let words = &told().sent_back;
    let sample = fill(
        words.missing_questions.as_deref().unwrap(),
        &[("count", "1606"), ("names", "`question-0`, `question-1`, `question-2`")],
    );
    assert_eq!(entered.text.matches(&sample).count(), 1);
    assert_eq!(entered.text.matches("question-").count(), 3);
    assert!(entered.text.contains(&fault("unexplained", &[("path", "AGENTS.md")])));
}

// A return the engine found leaving files the project protects changed with nothing to say why is sent back naming
// each, in the words of the files beside the flows.
#[test]
fn a_return_that_leaves_a_protected_file_changed_and_says_not_why_is_sent_back_naming_it() {
    let mut sim = support::small();
    sim.writes("request", "Greet the user.");
    carry(&mut sim, &[("plan", "Greet by name.", None)]);
    let round = sim.round().expect("the build is entered");
    let entered = sim.enter(&round, sim.begins(&round));
    sim.tries(&round, 1, entered.fills);
    let mut came = Came::hands_in(Vec::new());
    came.found = ["AGENTS.md", "flow/cell.toml"]
        .map(|path| Unmet::Unexplained { path: path.to_string() })
        .to_vec();
    sim.returns(&round, came, 0);
    let again = sim.round().expect("the build's round after it was sent back");
    assert_eq!((again.run, again.number), (round.run, 2));
    let entered = sim.enter(&again, false);
    let said = sent_back(
        &["AGENTS.md", "flow/cell.toml"].map(|path| fault("unexplained", &[("path", path)])),
        &told().sent_back.again,
    );
    assert!(
        entered.text.contains(&said),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
}

// A return the engine found changing, in its run, files that are none of the project's tests, on a line that changes
// only them, is sent back naming each, in the words of the files beside the flows.
#[test]
fn a_return_whose_run_changed_a_file_that_is_no_test_on_a_line_of_tests_is_sent_back_naming_it() {
    let mut sim = support::small();
    sim.writes("request", "Greet the user.");
    carry(&mut sim, &[("plan", "Greet by name.", None)]);
    let round = sim.round().expect("the build is entered");
    let entered = sim.enter(&round, sim.begins(&round));
    sim.tries(&round, 1, entered.fills);
    let mut came = Came::hands_in(Vec::new());
    came.found = ["src/greeting.rs", "Cargo.lock"]
        .map(|path| Unmet::NotATest {
            path: path.to_string(),
            from: None,
            agents: None,
        })
        .to_vec();
    sim.returns(&round, came, 0);
    let again = sim.round().expect("the build's round after it was sent back");
    assert_eq!((again.run, again.number), (round.run, 2));
    let entered = sim.enter(&again, false);
    let said = sent_back(
        &["src/greeting.rs", "Cargo.lock"].map(|path| fault("not_a_test", &[("path", path)])),
        &told().sent_back.again,
    );
    assert!(
        entered.text.contains(&said),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
}

// A return kept as sent back because its change left out of the design tree the answer to a question marked to go there,
// while questions said so, is told in the next round naming the question, in the words of the files beside the flows.
#[test]
fn a_return_kept_as_sent_back_for_an_answer_not_in_the_tree_is_told_naming_the_question() {
    let mut sim = support::small();
    sim.writes("request", "Greet the user.");
    carry(&mut sim, &[("plan", "Greet by name.", None)]);
    let round = sim.round().expect("the build is entered");
    let entered = sim.enter(&round, sim.begins(&round));
    sim.tries(&round, 1, entered.fills);
    let mut came = Came::hands_in(Vec::new());
    came.found = vec![Unmet::TreeUnchanged {
        name: "placement".to_string(),
        blocks: Vec::new(),
    }];
    sim.returns(&round, came, 0);
    let again = sim.round().expect("the build's round after it was sent back");
    assert_eq!((again.run, again.number), (round.run, 2));
    let entered = sim.enter(&again, false);
    let said = sent_back(
        &[fault("tree_unchanged", &[("name", "placement")])],
        &told().sent_back.again,
    );
    assert!(
        entered.text.contains(&said),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
}

// A return the engine found leaving the files of the design tree out of their forms is sent back as one thing wrong,
// which lists each fault the engine worded, a line to a fault, in the words of the files beside the flows. Well under a
// second alone, in memory; it catches a variant of the return's faults left without words.
#[test]
fn a_return_that_leaves_the_design_tree_out_of_its_forms_is_sent_back_with_each_fault_on_a_line_of_its_own() {
    let mut sim = support::small();
    sim.writes("request", "Greet the user.");
    carry(&mut sim, &[("plan", "Greet by name.", None)]);
    let round = sim.round().expect("the build is entered");
    let entered = sim.enter(&round, sim.begins(&round));
    sim.tries(&round, 1, entered.fills);
    let mut came = Came::hands_in(Vec::new());
    came.found = vec![Unmet::TreeForm {
        lines: vec!["design/a.md:5: one".to_string(), "design/a.md:9: two".to_string()],
    }];
    sim.returns(&round, came, 0);
    let again = sim.round().expect("the build's round after it was sent back");
    let entered = sim.enter(&again, false);
    let said = sent_back(
        &[fault(
            "tree_form",
            &[("faults", "design/a.md:5: one\ndesign/a.md:9: two")],
        )],
        &told().sent_back.again,
    );
    assert!(
        entered.text.contains(&said),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
}

// A return the engine found owing the answer its dialogue asks for, naming what its cell does not run on, or handing in
// a verdict that does not pass with no point of its dialogue, is sent back saying which, with the names filled in, in
// the words of the files beside the flows.
#[test]
fn a_return_found_owing_its_answer_naming_what_does_not_run_it_or_holding_a_verdict_with_no_point_is_sent_back_saying_which()
 {
    let mut sim = support::small();
    sim.writes("request", "Greet the user.");
    carry(&mut sim, &[("plan", "Greet by name.", None)]);
    let round = sim.round().expect("the build is entered");
    let entered = sim.enter(&round, sim.begins(&round));
    sim.tries(&round, 1, entered.fills);
    let mut came = Came::hands_in(Vec::new());
    came.found = vec![
        Unmet::NotWatched {
            name: "opinions".to_string(),
        },
        Unmet::WordOwed {
            name: "review".into(),
            watched: vec!["plan".into(), "code".into()],
        },
        Unmet::NoPoint {
            block: "verdict".into(),
            value: "no".to_string(),
            name: "review".into(),
        },
    ];
    sim.returns(&round, came, 0);
    let again = sim.round().expect("the build's round after it was sent back");
    let entered = sim.enter(&again, false);
    let watched = format!("`plan`{}`code`", told().sent_back.between);
    for said in [
        fault("not_watched", &[("name", "opinions")]),
        fault("word_owed", &[("name", "review"), ("watched", &watched)]),
        fault("no_point", &[("block", "verdict"), ("value", "no"), ("name", "review")]),
    ] {
        let said = format!("{}\n", item(&said));
        assert!(
            entered.text.contains(&said),
            "{said:?} is not in {}",
            test_support::cut(&entered.text, 2_000)
        );
    }
}

/// What the round after a return, which dealt with what an act of the engine's wrote and was sent back for `unmet`, is
/// sent as the reason, whole.
fn told_after_a_return_sent_back_for(unmet: Unmet) -> String {
    let mut sim = support::small();
    sim.writes("request", "Greet the user.");
    carry(&mut sim, &[("plan", "Greet by name.", None)]);
    let round = sim.round().expect("the build is entered");
    let entered = sim.enter(&round, sim.begins(&round));
    sim.tries(&round, 1, entered.fills);
    let mut came = Came::hands_in(Vec::new());
    came.found = vec![unmet];
    sim.returns(&round, came, 0);
    let again = sim.round().expect("the build's round after it was sent back");
    sim.enter(&again, false).text
}

// A return that says it dealt with what ran it, committing nothing and asking nothing, is sent back in the words of
// `unanswered`, the block and the blocks the act reads filled in, whichever act it is: the sentence names the blocks the
// act of this return reads, the head and main of the check, and the conclusion of the act that concludes a study. The
// names are looked for as written, not as the words' own fill makes them, so that words that leave `{runs}` out fail.
// Well under a millisecond alone; no other test holds the sentence a round is told.
#[test]
fn a_return_that_dealt_with_what_ran_it_and_did_nothing_is_sent_back_in_its_words() {
    let text = told_after_a_return_sent_back_for(Unmet::Unanswered {
        block: "check".into(),
        runs: vec!["head".into(), "main".into()],
    });
    let said = format!(
        "{}\n",
        item(&fault("unanswered", &[("block", "check"), ("runs", "`head`, `main`")]))
    );
    assert!(
        text.contains(&said),
        "{said:?} is not in {}",
        test_support::cut(&text, 2_000)
    );
    assert!(text.contains("`head`, `main`"), "the blocks the check reads are named");
}

// A word owed where the other side watches nothing the cell's round can change is sent back in words that ask only for
// the answer or a question: no empty list of blocks, and no telling to change what the dialogue is about.
#[test]
fn a_word_owed_where_the_other_side_watches_nothing_the_cell_can_change_is_sent_back_for_an_answer_or_a_question_alone()
{
    let text = told_after_a_return_sent_back_for(Unmet::WordOwedAlone { name: "testing".into() });
    let said = format!("{}\n", item(&fault("word_owed_alone", &[("name", "testing")])));
    assert!(
        text.contains(&said),
        "{said:?} is not in {}",
        test_support::cut(&text, 2_000)
    );
    for left_out in ["changes none of", "change what it is about"] {
        assert!(!said.contains(left_out), "{left_out:?} is in {said:?}");
    }
}

#[test]
fn a_return_sent_back_for_the_act_that_concludes_names_the_block_that_act_reads_and_not_the_heads() {
    let text = told_after_a_return_sent_back_for(Unmet::Unanswered {
        block: "concluded".into(),
        runs: vec!["conclusion".into()],
    });
    assert!(
        text.contains("`concluded` is dealt with"),
        "{}",
        test_support::cut(&text, 2_000)
    );
    assert!(
        text.contains("none of `conclusion`,"),
        "{}",
        test_support::cut(&text, 2_000)
    );
    assert!(
        !text.contains("none of `head`"),
        "the head is no part of what that act reads"
    );
}

#[test]
fn files_set_aside_to_take_main_in_are_told_where_they_stand_in_the_line_of_main_taken_in() {
    let mut sim = support::small();
    for cell in &mut std::sync::Arc::make_mut(&mut sim.flow).cells {
        cell.takes_main = cell.id.as_str() == "plan";
    }
    sim.writes("request", "Greet the user.");
    let round = sim.round().expect("the plan is entered");
    let took_in = Main::TookIn {
        name: "main".to_string(),
        main: "beef".to_string(),
        merge: "c0ffee".to_string(),
        set_aside: vec![
            "/d/1.aside/beef/a.txt".to_string(),
            "/d/1.aside/beef/b/c.txt".to_string(),
        ],
    };
    let entered = sim.enter_with(&round, Some(took_in), false);
    let main = part_of(Part::Main);
    let files = ["/d/1.aside/beef/a.txt", "/d/1.aside/beef/b/c.txt"].join(main.between.as_deref().unwrap_or_default());
    let said = fill(
        spoken(&main.set_aside),
        &[
            ("name", "main"),
            ("main", "beef"),
            ("merge", "c0ffee"),
            ("files", files.as_str()),
        ],
    );
    assert!(
        entered.text.contains(&said),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
    assert!(
        entered
            .text
            .contains("was merged into the work's branch as the commit c0ffee;"),
        "the merge is told too: {}",
        test_support::cut(&entered.text, 2_000)
    );
}

#[test]
fn main_taken_in_is_told_to_a_cell_that_takes_it_in_in_one_line_in_the_words_of_its_part() {
    let mut sim = support::small();
    for cell in &mut std::sync::Arc::make_mut(&mut sim.flow).cells {
        cell.takes_main = cell.id.as_str() == "plan";
    }
    sim.writes("request", "Greet the user.");
    let round = sim.round().expect("the plan is entered");
    let name = "main".to_string();
    let took_in = Main::TookIn {
        name: name.clone(),
        main: "beef".to_string(),
        merge: "c0ffee".to_string(),
        set_aside: Vec::new(),
    };
    let entered = sim.enter_with(&round, Some(took_in), false);
    let main = part_of(Part::Main);
    let merged = fill(
        spoken(&main.text),
        &[("name", "main"), ("main", "beef"), ("merge", "c0ffee")],
    );
    let opening = format!("{}\n\n{}\n\n{merged}\n\n{}", heading("Plan"), work(), opens("request"));
    assert!(
        entered.text.starts_with(&opening),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
    // A list is one line, its items apart as `between` says.
    let conflict = Main::Conflict {
        name: name.clone(),
        main: "beef".to_string(),
        files: vec!["a.rs".to_string(), "b.rs".to_string()],
    };
    let entered = sim.enter_with(&round, Some(conflict), false);
    let files = ["a.rs", "b.rs"].join(main.between.as_deref().unwrap_or_default());
    let conflicts = fill(
        spoken(&main.conflict),
        &[("name", "main"), ("main", "beef"), ("files", files.as_str())],
    );
    assert!(
        entered.text.contains(&format!("\n{conflicts}\n")),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
    let left_out = Main::LeftOut {
        name: name.clone(),
        main: "beef".to_string(),
    };
    let entered = sim.enter_with(&round, Some(left_out), false);
    let left = fill(spoken(&main.left_out), &[("name", "main"), ("main", "beef")]);
    assert!(
        entered.text.contains(&format!("\n{left}\n")),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
    let entered = sim.enter_with(&round, Some(Main::Failed { name }), false);
    let failed = fill(spoken(&main.failed), &[("name", "main")]);
    assert!(
        entered.text.contains(&format!("\n{failed}\n")),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
    assert!(
        !sim.enter(&round, false).text.contains("merged"),
        "nothing where the branch held main"
    );
}

#[test]
fn what_the_page_shows_for_the_situation_is_what_the_engine_sends_in_it_with_its_places_open() {
    let mut sim = reviewed();
    sim.writes("notes", "first");
    carry(&mut sim, &[("plan", "Greet by name, and say why.", None)]);
    let round = sim.round().expect("the build is entered again");
    let entered = sim.enter(&round, false);
    let cell = sim.cell(&round);
    let open = context::message(
        &sim.flow,
        &sim.words,
        cell,
        &entered.situation,
        Values::Slots(&sim.named),
    );
    let shape = |sent: &[context::Sent]| -> Vec<(String, Option<String>, context::Form)> {
        sent.iter().map(|s| (s.part.clone(), s.block.clone(), s.form)).collect()
    };
    assert_eq!(shape(&open), shape(&entered.sent));
    let taken = context::text::as_written(&open[0].pieces);
    assert_eq!(taken, spoken(&part_of(Part::Taken).text));
}

#[test]
fn the_tree_changed_since_the_session_read_it_is_sent_as_the_files_the_carrier_says_changed() {
    let mut sim = support::small();
    sim.writes("tree", "c1 t1");
    sim.writes("request", "Greet the user.");
    let round = sim.round().expect("the plan is entered");
    let plan = sim.enter(&round, false);
    let first = sim.version("tree");
    assert!(
        plan.fills.contains(&whole("tree", first)),
        "{}",
        test_support::short(&plan.fills)
    );
    // A session that has read none of the tree is told so (design document `data-and-context`, 23).
    let unread_first = unread("tree", 1, &by_owner(), &fence("c1 t1"));
    assert!(
        plan.text.contains(&unread_first),
        "{}",
        test_support::cut(&plan.text, 2_000)
    );
    assert_eq!(plan.situation.data["tree"], Stands::LacksCompared);
    sim.tries(&round, 1, plan.fills);
    // The tree changes while the plan's round is under way, as where it takes main in, so that the build is entered on
    // its new version.
    sim.writes("tree", "c2 t2");
    sim.hands_in(&round, &[("plan", "Greet by name.", None)]);
    let round = sim.round().expect("the build is entered");
    let entered = sim.enter(&round, false);
    let latest = sim.version("tree");
    // The build worked from no version of the tree, and its session read the first: what changed since is the files the
    // carrier says, whatever their length.
    let files = changed(Seq(first), Seq(latest));
    let line = change("tree", 1, 2, &by_owner(), &fence(&files));
    assert!(
        entered.text.contains(&line),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
    let filled = Fill::Change {
        block: BlockId::from("tree"),
        version: Seq(latest),
        since: Seq(first),
    };
    assert!(
        entered.fills.contains(&filled),
        "{}",
        test_support::short(&entered.fills)
    );
    // Where the session lacks every version, the latest is sent whole, saying the session has read none of it.
    let anew = sim.enter(&round, true);
    let unread_latest = unread("tree", 2, &by_owner(), &fence("c2 t2"));
    assert!(
        anew.text.contains(&unread_latest),
        "{}",
        test_support::cut(&anew.text, 2_000)
    );
}

/// The command the carrier says shows the whole change of the tree's latest version in the tests below.
const WHOLE: &str = "`git diff main-commit tree-commit`";

// The command for the whole change of a compared datum's latest version is said with the latest where that is sent
// whole, once. Fails where it is not said, or said twice.
#[test]
fn the_whole_change_of_a_compared_datums_latest_is_said_once_after_it_where_it_is_sent_whole() {
    let mut sim = support::small();
    sim.against.insert(BlockId::from("tree"), WHOLE.to_string());
    sim.writes("tree", "c1 t1");
    sim.writes("request", "Greet the user.");
    let round = sim.round().expect("the plan is entered");
    let plan = sim.enter(&round, false);
    let said = unread("tree", 1, &by_owner(), &fence("c1 t1")) + &said_against(WHOLE);
    assert!(plan.text.contains(&said), "{}", test_support::cut(&plan.text, 2_000));
    assert_eq!(plan.text.matches(WHOLE).count(), 1, "{}", plan.text);
}

// Where the latest is sent only as what changed since a version the session holds, the command is said after what
// changed. Fails where it is left out of that part, or said where the change already holds it.
#[test]
fn the_whole_change_of_a_compared_datums_latest_is_said_after_what_changed_where_that_alone_is_sent() {
    let mut sim = support::small();
    sim.writes("tree", "c1 t1");
    sim.writes("request", "Greet the user.");
    let round = sim.round().expect("the plan is entered");
    let plan = sim.enter(&round, false);
    let first = Seq(sim.version("tree"));
    sim.tries(&round, 1, plan.fills);
    sim.writes("tree", "c2 t2");
    sim.hands_in(&round, &[("plan", "Greet by name.", None)]);
    let round = sim.round().expect("the build is entered");
    let latest = Seq(sim.version("tree"));
    let files = changed(first, latest);
    sim.against.insert(BlockId::from("tree"), WHOLE.to_string());
    let build = sim.enter(&round, false);
    let said = change("tree", 1, 2, &by_owner(), &fence(&files)) + &said_against(WHOLE);
    assert!(build.text.contains(&said), "{}", test_support::cut(&build.text, 2_000));
    assert_eq!(build.text.matches(WHOLE).count(), 1, "{}", build.text);
    // What changed holds the command already, as where the two cannot be compared: it is not said again.
    sim.against.insert(BlockId::from("tree"), files.clone());
    let again = sim.enter(&round, false);
    assert!(
        again.text.contains(&change("tree", 1, 2, &by_owner(), &fence(&files))),
        "{}",
        test_support::cut(&again.text, 2_000)
    );
    assert!(
        !again.text.contains(&said_against(&files)),
        "{}",
        test_support::cut(&again.text, 2_000)
    );
}

// A session that holds none of a compared datum, whose cell last worked from an earlier version, is given its latest
// whole and what changed since: the command is said once, after the latest, and not after what changed. A cell entered
// next in a session that holds the latest is given it no more. Fails where it is said twice, or again.
#[test]
fn the_whole_change_of_a_compared_datums_latest_is_said_once_where_the_latest_and_what_changed_are_sent_together() {
    let mut sim = support::small();
    sim.writes("tree", "c1 t1");
    sim.writes("request", "Greet the user.");
    carry(&mut sim, &[("plan", "Greet by name.", None)]);
    carry(&mut sim, &[("code", CODE, None)]);
    let first = Seq(sim.version("tree"));
    sim.writes("tree", "c2 t2");
    sim.against.insert(BlockId::from("tree"), WHOLE.to_string());
    sim.anew_before_the_next_round("engineer", Why::Owner);
    carry(
        &mut sim,
        &[("opinions", "Name the error.", None), ("verdict", "no", Some("no"))],
    );
    let round = sim.round().expect("the plan is entered again");
    let entered = sim.enter(&round, sim.begins(&round));
    let latest = Seq(sim.version("tree"));
    assert_eq!(
        entered.situation.data["tree"],
        Stands::LacksComparedAndLast,
        "{}",
        entered.text
    );
    let shown = format!(
        "{}{}\n\n{}",
        unread("tree", 2, &by_owner(), &fence("c2 t2")),
        said_against(WHOLE),
        change("tree", 1, 2, &by_owner(), &fence(&changed(first, latest)))
    );
    assert!(
        entered.text.contains(&shown),
        "{}",
        test_support::cut(&entered.text, 3_000)
    );
    assert_eq!(entered.text.matches(WHOLE).count(), 1, "{}", entered.text);
    sim.tries(&round, 1, entered.fills.clone());
    sim.hands_in(&round, &[("plan", "Greet by name, and say why.", None)]);
    let round = sim.round().expect("the build is entered again");
    let build = sim.enter(&round, false);
    assert_eq!(build.situation.data["tree"], Stands::HoldsLatest, "{}", build.text);
    assert!(!build.text.contains(WHOLE), "{}", test_support::cut(&build.text, 2_000));
}

// A round whose session holds the latest version of a compared datum already, and not the version its cell last worked
// from, is given what changed since that one and not the command for the whole change of the latest: the message that
// gave the latest said it. Fails where the command is said again after what changed.
#[test]
fn the_whole_change_of_a_compared_datums_latest_is_not_said_again_to_a_session_that_holds_the_latest() {
    let mut sim = support::small();
    sim.against.insert(BlockId::from("tree"), WHOLE.to_string());
    sim.writes("request", "Greet the user.");
    sim.writes("tree", "c1 t1");
    carry(&mut sim, &[("plan", "Greet by name.", None)]);
    carry(&mut sim, &[("code", CODE, None)]);
    let first = Seq(sim.version("tree"));
    sim.writes("tree", "c2 t2");
    sim.anew_before_the_next_round("engineer", Why::Owner);
    carry(
        &mut sim,
        &[("opinions", "Name the error.", None), ("verdict", "no", Some("no"))],
    );
    // The plan's round, entered in the new session, is given the latest whole and what changed, and the command once.
    let plan = carry(&mut sim, &[("plan", "Greet by name, and say why.", None)]);
    assert_eq!(
        plan.text.matches(WHOLE).count(),
        1,
        "the plan's message gives the latest whole: {}",
        test_support::cut(&plan.text, 3_000)
    );
    let round = sim.round().expect("the build is entered again");
    let entered = sim.enter(&round, false);
    let latest = Seq(sim.version("tree"));
    assert_eq!(
        entered.situation.data["tree"],
        Stands::HoldsLatestLacksLast,
        "{}",
        entered.text
    );
    let line = change("tree", 1, 2, &by_owner(), &fence(&changed(first, latest)));
    assert!(
        entered.text.contains(&line),
        "{}",
        test_support::cut(&entered.text, 3_000)
    );
    assert!(
        !entered.text.contains(WHOLE),
        "{}",
        test_support::cut(&entered.text, 3_000)
    );
}

// A cell is given a block it writes only where its file reads or watches it (design document `data-and-context`, 21):
// the review writes `opinions` and `verdict` and reads neither, so a session begun anew is not given them, and its
// message does not open them.
#[test]
fn a_round_whose_session_lacks_what_its_cell_writes_and_does_not_read_is_not_given_it() {
    let mut sim = reviewed();
    carry(&mut sim, &[("plan", "Greet by name, and say why.", None)]);
    sim.anew_before_the_next_round("reviewer", Why::Owner);
    carry(&mut sim, &[("code", CODE, None)]);
    let round = sim.round().expect("the review is entered again");
    assert_eq!(sim.cell(&round).id.as_str(), "review");
    let entered = sim.enter(&round, false);
    let data: Vec<Fill> = (entered.fills.iter())
        .filter(|f| matches!(f, Fill::Whole { .. }))
        .cloned()
        .collect();
    let (plan, code) = (sim.version("plan"), sim.version("code"));
    assert_eq!(data, vec![whole("plan", plan), whole("code", code)]);
    for written in ["opinions", "verdict"] {
        assert!(
            !entered.text.contains(&opens(written)),
            "{written} is in:\n{}",
            test_support::cut(&entered.text, 2_000)
        );
    }
}

// Where the cell reads what it writes, as the build reads `code`, a session begun anew is given the latest of it, and
// a session that holds it is sent it again by no entry.
#[test]
fn a_round_whose_session_lacks_what_its_cell_writes_and_reads_is_given_it_and_one_that_holds_it_is_not() {
    let mut sim = reviewed();
    sim.anew_before_the_next_round("engineer", Why::Owner);
    carry(&mut sim, &[("plan", "Greet by name, and say why.", None)]);
    let round = sim.round().expect("the build is entered again");
    assert_eq!(sim.cell(&round).id.as_str(), "build");
    let entered = sim.enter(&round, false);
    let code = sim.version("code");
    assert!(
        entered.fills.contains(&whole("code", code)),
        "{}",
        test_support::short(&entered.fills)
    );
    // Entered again in the session that holds it, the build is sent it by no entry.
    let mut sim = reviewed();
    carry(&mut sim, &[("plan", "Greet by name, and say why.", None)]);
    let round = sim.round().expect("the build is entered again");
    assert_eq!(sim.cell(&round).id.as_str(), "build");
    let entered = sim.enter(&round, false);
    let code = sim.version("code");
    assert!(
        !entered.fills.contains(&whole("code", code)),
        "{}",
        test_support::short(&entered.fills)
    );
}

#[test]
fn a_datum_given_last_and_latest_whose_session_holds_its_latest_and_not_the_version_last_worked_from_is_not_sent_again()
{
    let mut sim = reviewed();
    let first = sim.version("code");
    carry(&mut sim, &[("plan", "Greet by name, and say why.", None)]);
    let changed = CODE.replace("print(what)", "print(what, \"!\")");
    // The reviewer's line begins a new session, which the review's next round fills with the latest code and what
    // changed since the version the review last worked from; its return is sent back, and the round after it runs in
    // that session, which holds the latest and that change, and not the version the review last worked from.
    sim.anew_before_the_next_round("reviewer", Why::Owner);
    carry(&mut sim, &[("code", &changed, None)]);
    carry(&mut sim, &[("opinions", "Name it.", None)]);
    let round = sim.round().expect("the review's round after it was sent back");
    let entered = sim.enter(&round, false);
    let code = sim.version("code");
    assert!(first < code);
    assert_eq!(entered.situation.data["code"], Stands::HoldsLatest);
    let sent = (entered.sent.iter())
        .find(|s| s.block.as_deref() == Some("code"))
        .expect("the code's line is sent");
    assert_eq!(sent.form, context::Form::Held);
    assert!(
        !entered.fills.contains(&whole("code", code)),
        "{}",
        test_support::short(&entered.fills)
    );
}

/// Whether the fill is of this block, whole or as a change.
fn of_block(fill: &Fill, name: &str) -> bool {
    matches!(fill, Fill::Whole { block, .. } | Fill::Change { block, .. } if block.as_str() == name)
}

// A round in a session begun anew, of a cell that last worked from an earlier version of a datum given
// `last_and_latest`, is given the latest whole, saying which version the cell last worked from, and then what changed
// since that one. The run that the result of `version` it asked for begins, in the same session, is given neither
// again, and is given the version it asked for. Fails where the round is given the latest alone, as a session begun
// anew was before, where the change is given again, or where the result is given as it is kept.
#[test]
fn a_round_in_a_new_session_is_given_what_changed_since_the_version_its_cell_last_worked_from_once() {
    let mut sim = reviewed();
    let first = Seq(sim.version("code"));
    carry(&mut sim, &[("plan", "Greet by name, and say why.", None)]);
    let changed = CODE.replace("print(what)", "print(what, \"!\")");
    sim.anew_before_the_next_round("reviewer", Why::Owner);
    carry(&mut sim, &[("code", &changed, None)]);
    let round = sim.round().expect("the review is entered again");
    assert_eq!(round.cell.as_str(), "review");
    let entered = sim.enter(&round, sim.begins(&round));
    assert_eq!(entered.situation.data["code"], Stands::LacksLast, "{}", entered.text);
    let code = Seq(sim.version("code"));
    let diff = entered.run.data[&BlockId::from("code")].diff.clone().expect("a change");
    assert_eq!(context::diff::apply(CODE, &diff).as_deref(), Some(changed.as_str()));
    let by = by_line("engineer");
    let shown = format!(
        "{}\n\n{}",
        whole_since("code", 2, &by, 1, &fence(&changed)),
        change("code", 1, 2, &by, &fence(&diff))
    );
    assert!(
        entered.text.contains(&shown),
        "{}",
        test_support::cut(&entered.text, 3_000)
    );
    let of_code: Vec<&Fill> = entered.fills.iter().filter(|f| of_block(f, "code")).collect();
    let changes = Fill::Change {
        block: BlockId::from("code"),
        version: code,
        since: first,
    };
    assert_eq!(of_code, [&whole("code", code.0), &changes]);
    shown_as_sent(&sim, &round, &entered);
    // The round asks for the version it last worked from; the run the result begins runs in the same session, which
    // holds the latest and the change. With no result given by a carrier, it is given the version's content, not what
    // the result keeps in its place.
    sim.tries(&round, 1, entered.fills);
    let ask = Ask::Tool {
        name: work::VERSION.to_string(),
        input: r#"{"block": "code", "version": 1}"#.to_string(),
    };
    sim.returns(&round, Came::asks(vec![ask]), 0);
    let gave = work::Gave::Version {
        block: BlockId::from("code"),
        at: first,
    };
    sim.done(sim.calls()[0], &gave.kept());
    let next = sim.round().expect("the review is entered for the result of its call");
    assert_eq!(next.cell.as_str(), "review");
    assert!(!sim.begins(&next), "the review goes on in the session it began");
    let again = sim.enter(&next, false);
    assert_eq!(again.situation.data["code"], Stands::HoldsLatest, "{}", again.text);
    assert!(
        !again.fills.iter().any(|f| of_block(f, "code")),
        "{}",
        test_support::short(&again.fills)
    );
    assert!(
        again.text.contains(CODE.trim_end()) && !again.text.contains(&gave.kept()),
        "{}",
        test_support::cut(&again.text, 3_000)
    );
}

// A round whose session holds the latest version of a datum given `last_and_latest`, filled for another cell of its
// line that never worked from it, and not the version its cell last worked from, is given what changed since that one,
// and not the latest again: here the design tree, what changed in which the carrier says. The plan's first round
// begins before the tree is written, so the plan worked from none of it. Fails where it is given nothing of the datum,
// as it was before.
#[test]
fn a_round_whose_session_holds_the_latest_and_not_the_version_last_worked_from_is_given_what_changed_since() {
    let mut sim = support::small();
    sim.writes("request", "Greet the user.");
    sim.writes("tree", "c1 t1");
    carry(&mut sim, &[("plan", "Greet by name.", None)]);
    carry(&mut sim, &[("code", CODE, None)]);
    let first = Seq(sim.version("tree"));
    sim.writes("tree", "c2 t2");
    // The engineer's line begins a new session as the plan's round begins, which is filled with the latest tree.
    sim.anew_before_the_next_round("engineer", Why::Owner);
    carry(
        &mut sim,
        &[("opinions", "Name the error.", None), ("verdict", "no", Some("no"))],
    );
    carry(&mut sim, &[("plan", "Greet by name, and say why.", None)]);
    let round = sim.round().expect("the build is entered again");
    assert_eq!(round.cell.as_str(), "build");
    let entered = sim.enter(&round, false);
    let latest = Seq(sim.version("tree"));
    assert_eq!(
        entered.situation.data["tree"],
        Stands::HoldsLatestLacksLast,
        "{}",
        entered.text
    );
    let line = change("tree", 1, 2, &by_owner(), &fence(&changed(first, latest)));
    assert!(
        entered.text.contains(&line),
        "{}",
        test_support::cut(&entered.text, 3_000)
    );
    let of_tree: Vec<&Fill> = entered.fills.iter().filter(|f| of_block(f, "tree")).collect();
    let changes = Fill::Change {
        block: BlockId::from("tree"),
        version: latest,
        since: first,
    };
    assert_eq!(of_tree, [&changes]);
    shown_as_sent(&sim, &round, &entered);
}

// A round in a session begun anew, which holds none of a datum the carrier compares itself, of a cell that last worked
// from an earlier version of it, is given its latest whole, saying the session has read none of it, and then what the
// carrier says changed since that version: here the design tree, as a review of the head would be given the commits
// since the one it last reviewed. The build, entered next in the same session, which last worked from the same version,
// is given neither again. Fails where the round is given the latest alone, or the build is given the change again.
#[test]
fn a_round_in_a_new_session_holding_none_of_a_compared_datum_is_given_its_latest_and_what_changed_since_last_worked() {
    let mut sim = support::small();
    sim.writes("tree", "c1 t1");
    sim.writes("request", "Greet the user.");
    carry(&mut sim, &[("plan", "Greet by name.", None)]);
    carry(&mut sim, &[("code", CODE, None)]);
    let first = Seq(sim.version("tree"));
    sim.writes("tree", "c2 t2");
    // The engineer's line begins a new session as the plan's round begins: the session holds none of the tree.
    sim.anew_before_the_next_round("engineer", Why::Owner);
    carry(
        &mut sim,
        &[("opinions", "Name the error.", None), ("verdict", "no", Some("no"))],
    );
    let round = sim.round().expect("the plan is entered again");
    assert_eq!(round.cell.as_str(), "plan");
    let entered = sim.enter(&round, sim.begins(&round));
    let latest = Seq(sim.version("tree"));
    assert_eq!(
        entered.situation.data["tree"],
        Stands::LacksComparedAndLast,
        "{}",
        entered.text
    );
    let shown = format!(
        "{}\n\n{}",
        unread("tree", 2, &by_owner(), &fence("c2 t2")),
        change("tree", 1, 2, &by_owner(), &fence(&changed(first, latest)))
    );
    assert!(
        entered.text.contains(&shown),
        "{}",
        test_support::cut(&entered.text, 3_000)
    );
    let of_tree: Vec<&Fill> = entered.fills.iter().filter(|f| of_block(f, "tree")).collect();
    let changes = Fill::Change {
        block: BlockId::from("tree"),
        version: latest,
        since: first,
    };
    assert_eq!(of_tree, [&whole("tree", latest.0), &changes]);
    shown_as_sent(&sim, &round, &entered);
    sim.tries(&round, 1, entered.fills.clone());
    sim.hands_in(&round, &[("plan", "Greet by name, and say why.", None)]);
    let round = sim.round().expect("the build is entered again");
    assert_eq!(round.cell.as_str(), "build");
    assert!(!sim.begins(&round), "the build goes on in the session the plan began");
    let build = sim.enter(&round, false);
    assert_eq!(build.situation.data["tree"], Stands::HoldsLatest, "{}", build.text);
    assert!(
        !build.fills.iter().any(|f| of_block(f, "tree")),
        "{}",
        test_support::short(&build.fills)
    );
}

// Where what changed since the version the cell last worked from would be longer than the latest, a session that lacks
// both is given the latest whole, its heading saying which version the cell last worked from by that block's own
// number, as the line of why the cell is run, which names the group and its blocks, does; the group's number for it
// would be another. Fails where the heading or the line does not say it, or says a group's number.
#[test]
fn a_latest_given_whole_in_place_of_a_longer_change_says_the_number_of_the_version_last_worked_from() {
    let mut sim = support::sim_of(support::grouped(), support::words());
    sim.writes("request", "Greet the user.");
    carry(&mut sim, &[("plan", "Greet by name.", None)]);
    carry(&mut sim, &[("code", CODE, None)]);
    carry(
        &mut sim,
        &[("opinions", "Name the error.", None), ("verdict", "no", Some("no"))],
    );
    carry(&mut sim, &[("plan", "Greet by name, and say why.", None)]);
    let short = "fn main() {}\n";
    sim.anew_before_the_next_round("reviewer", Why::Owner);
    carry(&mut sim, &[("code", short, None)]);
    let round = sim.round().expect("the review is entered again");
    assert_eq!(round.cell.as_str(), "review");
    let entered = sim.enter(&round, sim.begins(&round));
    assert_eq!(entered.situation.data["code"], Stands::Lacks, "{}", entered.text);
    // The review last worked from the code's first version, which is the second among the group's.
    assert!(
        entered.text.contains(&ran_since("change", "code", 1)),
        "{}",
        test_support::cut(&entered.text, 3_000)
    );
    let shown = whole_since("code", 2, &by_line("engineer"), 1, &fence(short));
    assert!(
        entered.text.contains(&shown),
        "{}",
        test_support::cut(&entered.text, 3_000)
    );
    assert!(
        !entered.text.contains(&opens_change("code")),
        "{}",
        test_support::cut(&entered.text, 3_000)
    );
    let of_code: Vec<&Fill> = entered.fills.iter().filter(|f| of_block(f, "code")).collect();
    assert_eq!(of_code, [&whole("code", sim.version("code"))]);
    shown_as_sent(&sim, &round, &entered);
}

#[test]
fn a_return_that_would_write_over_a_version_it_never_saw_is_sent_back_with_that_version() {
    let mut sim = support::small();
    sim.writes("request", "Greet the user.");
    carry(&mut sim, &[("plan", "Greet by name.", None)]);
    carry(&mut sim, &[("code", CODE, None)]);
    let round = sim.round().expect("the review is entered");
    let entered = sim.enter(&round, false);
    sim.tries(&round, 1, entered.fills);
    // A person gives the verdict while the review's round is under way, and its return writes over it.
    sim.take(Event::Wrote {
        block: "verdict".into(),
        by: Outsider::Person,
        content: "yes".to_string(),
        matters: true,
        value: Some("yes".to_string()),
    });
    let over = sim.version("verdict");
    sim.hands_in(&round, &[("verdict", "no", Some("no"))]);
    let round = sim.round().expect("the review's round after it was sent back");
    assert_eq!(round.number, 2);
    let put_in = (sim.work.records.put_in.iter()).any(|p| p.run == round.run && p.version.0 == over);
    assert!(put_in, "the version is put into the round");
    let entered = sim.enter(&round, false);
    // The review writes the verdict and reads it not, so the context gives it no verdict: the version it would write over
    // is given with the reasons for sending its return back, once, after them and before the words that end them.
    let shown = chosen("verdict", 1, "yes", &by_owner(), &fence("yes"));
    let written_over = fault("written_over", &[("block", "verdict"), ("version", "1")]);
    let reasons = sent_back(&[written_over], &format!("{shown}\n\n{}", told().sent_back.again));
    assert!(
        entered.text.contains(&reasons),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
    assert_eq!(
        entered.text.matches(&shown).count(),
        1,
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
    assert_eq!(entered.fills, [Fill::SentBack { round: 2 }, whole("verdict", over)]);
}

#[test]
fn a_round_whose_program_said_it_took_its_message_in_holds_it_whatever_it_failed_of_and_one_that_said_nothing_does_not()
{
    use decide::run::Failure;
    // A crash before the program read its input fails in passing as one after it does: only what the stream said tells.
    for (failure, received) in [
        (Failure::Passing, true),
        (Failure::Passing, false),
        (Failure::UsageLimit, true),
        (Failure::UsageLimit, false),
    ] {
        let mut sim = support::small();
        sim.writes("request", "Greet the user.");
        let round = sim.round().expect("the plan is entered");
        let first = sim.enter(&round, sim.begins(&round));
        sim.tries(&round, 1, first.fills.clone());
        sim.fails_as(&round, failure, received);
        if failure == Failure::Passing {
            let wait = *sim.calls().last().expect("the wait before it is tried again");
            sim.done(wait, "over");
        }
        let again = sim.round().expect("the plan's round is tried again");
        assert_eq!((again.run, again.number), (round.run, 2));
        assert_eq!(sim.begins(&again), !received, "{failure:?}, {received}");
        let entered = sim.enter(&again, sim.begins(&again));
        let request = whole("request", sim.version("request"));
        assert_eq!(
            entered.fills.contains(&request),
            !received,
            "{failure:?}: {:?}",
            entered.fills
        );
    }
}

#[test]
fn a_version_that_says_what_an_earlier_one_said_is_new_and_sent_and_no_repeat() {
    let mut sim = reviewed();
    let held = sim.version("plan");
    // The plan changes and changes back; the review, whose session holds the first, is sent the third whole, though it
    // says what the first said.
    carry(&mut sim, &[("plan", "Greet by name, kindly.", None)]);
    carry(&mut sim, &[("code", "fn greet() {}\n", None)]);
    carry(
        &mut sim,
        &[("opinions", "Kinder.", None), ("verdict", "no", Some("no"))],
    );
    carry(&mut sim, &[("plan", "Greet by name.", None)]);
    // The owner says the same twice while the build runs: each is given.
    sim.writes("notes", "Keep it short.");
    sim.writes("notes", "Keep it short.");
    carry(&mut sim, &[("code", "fn greet(name: &str) {}\n", None)]);
    let round = sim.round().expect("the review is entered again");
    assert_eq!(round.cell.as_str(), "review");
    let latest = sim.version("plan");
    assert_eq!(sim.content("plan", Seq(latest)), sim.content("plan", Seq(held)));
    let entered = sim.enter(&round, sim.begins(&round));
    assert!(
        entered.fills.contains(&whole("plan", latest)),
        "{}",
        test_support::short(&entered.fills)
    );
    let notes = sim.versions("notes");
    assert_eq!(notes.len(), 2);
    for version in notes {
        assert!(
            entered.fills.contains(&whole("notes", version.0)),
            "{}",
            test_support::short(&entered.fills)
        );
    }
}

#[test]
fn a_setting_the_task_what_a_cell_does_for_a_datum_or_a_block_s_words_name_is_sent_with_its_value_beside_it() {
    let mut sim = support::small();
    let language = |key: &str| (key == "owner.language").then(|| "Chinese".to_string());
    sim.named = flow::system::Settings::of(None, &sim.words.installation, language);
    let flow = std::sync::Arc::make_mut(&mut sim.flow);
    let code = flow.blocks.get_mut(&BlockId::from("code")).expect("the code");
    code.what = Some("The code, its comments in `owner.language`.".to_string());
    let build = (flow.cells.iter_mut())
        .find(|c| c.id.as_str() == "build")
        .expect("the build");
    build.task = Some("Build what the plan says, in `owner.language`.".to_string());
    build.watches[0].does = Some("Say why in `owner.language`.".to_string());
    sim.writes("request", "Greet the user.");
    carry(&mut sim, &[("plan", "Greet by name.", None)]);
    let round = sim.round().expect("the build is entered");
    let entered = sim.enter(&round, false);
    let plan = format!(
        "- `plan`, version {} changed its meaning: Say why in `owner.language` (Chinese).",
        sim.number("plan")
    );
    for line in [
        "- `code`: The code, its comments in `owner.language` (Chinese).",
        "Build what the plan says, in `owner.language` (Chinese).",
        plan.as_str(),
    ] {
        assert!(
            entered.text.contains(line),
            "{line} is not in:\n{}",
            test_support::cut(&entered.text, 2_000)
        );
    }
    // The page shows them as the files write them.
    let cell = sim.cell(&round);
    let defined = context::defined(&sim.flow, &sim.words, cell);
    let task = defined
        .iter()
        .find(|d| d.part == flow::agents::Part::Task)
        .expect("the task");
    assert_eq!(
        as_written(&task.pieces),
        self::task("Build what the plan says, in `owner.language`.")
    );
}

// What is read of the branch as a round takes main in is written from outside and put into that round: no round's
// (decision a-version-read-at-a-rounds-end-is-that-rounds), so that a round given it is told it by no line, as any
// other version the outside wrote.
#[test]
fn a_version_put_into_a_round_from_outside_is_told_by_no_line() {
    let mut sim = support::sim_of(support::branched(), support::words());
    sim.writes("request", "Greet the user.");
    let round = sim.round().expect("the plan is entered");
    let entered = sim.enter(&round, false);
    sim.tries(&round, 1, entered.fills);
    sim.take(Event::WroteForRound {
        value: None,
        run: round.run,
        block: "branch".into(),
        content: "Keep it short.".to_string(),
    });
    let put = sim.version("branch");
    assert!(
        (sim.work.records.put_in.iter()).any(|p| p.run == round.run && p.version.0 == put),
        "the version is put into the round"
    );
    // The request, written again while the round is under way, runs the plan again once it ends; its next round, in a
    // session that holds nothing, is given the version whole, by no line.
    sim.writes("request", "Greet the user by name.");
    sim.hands_in(&round, &[("plan", "Greet by name.", None)]);
    let first = round.run;
    let round = sim.round().expect("the plan is entered again, for the request");
    assert_eq!(sim.cell(&round).id.as_str(), "plan");
    assert_ne!(round.run, first);
    let entered = sim.enter(&round, true);
    let shown = given("branch", 1, "", &fence("Keep it short."));
    assert!(
        entered.text.contains(&shown),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
}

/// Whether the message fills the datum whole, at any version.
fn fills_whole(entered: &Entered, block: &str) -> bool {
    (entered.fills.iter()).any(|f| matches!(f, Fill::Whole { block: b, .. } if b.as_str() == block))
}

// A session that goes on through a move holds what it took in before it only under a name the move left as it was: a
// move here reads what was written as the request as the code, as a renumbering reads T2's questions, `t2_questions`, as
// `t4_questions`, and leaves the plan as it was. The build reads the code, and its session holds the request, filled into
// the plan's round, and the plan, which the session handed in.
#[test]
fn a_datum_a_move_renamed_is_given_whole_once_and_held_after_and_one_it_left_as_it_was_is_still_held() {
    let mut sim = support::small();
    sim.writes("request", "Greet the user.");
    carry(&mut sim, &[("plan", "Greet by name.", None)]);
    let round = sim.round().expect("the build is entered");
    // Before the move, the engineer's session holds the plan it handed in and the request it was given.
    let before = sim.enter(&round, false);
    assert!(
        !fills_whole(&before, "plan") && !fills_whole(&before, "request"),
        "{}",
        test_support::cut(&before.text, 2_000)
    );
    sim.moves(&[("request", "code")]);
    assert!(sim.versions("request").is_empty(), "the request reads as the code");
    let code = sim.version("code");
    let entered = sim.enter(&round, false);
    assert!(
        entered.fills.contains(&whole("code", code)),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
    assert!(
        !fills_whole(&entered, "plan"),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
    // Given whole once, after the move, it is held: the round, tried again in the session after its program took its
    // message in, is not given it again.
    sim.tries(&round, 1, entered.fills.clone());
    sim.fails_as(&round, decide::run::Failure::UsageLimit, true);
    let again = sim.round().expect("the build's round is tried again");
    assert_eq!((again.run, again.number), (round.run, 2));
    assert!(!sim.begins(&again), "the session goes on");
    let entered = sim.enter(&again, false);
    assert!(
        !fills_whole(&entered, "code") && !fills_whole(&entered, "plan"),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
}

// A datum a move gives the name of another the session held, as a new T2's `t2_questions` after T2 was renumbered T4, is
// given whole as it is written after the move, never as a change of what the session held under that name.
#[test]
fn a_datum_written_after_a_move_under_a_name_the_move_took_from_another_is_given_whole() {
    let mut sim = support::small();
    sim.writes("request", "Greet the user.");
    // The plan's round fills the request into the engineer's session; the review hands in its verdict alone, so that
    // nothing runs after it.
    carry(&mut sim, &[("plan", "Greet by name.", None)]);
    carry(&mut sim, &[("code", CODE, None)]);
    carry(&mut sim, &[("verdict", "yes", Some("yes"))]);
    // The move reads what was written as the request as the notes, and the name `request` is another datum's, which is
    // written after it and runs the plan again, in the session that holds the request as it was filled.
    sim.moves(&[("request", "notes"), ("notes", "request")]);
    sim.writes("request", "Greet the user by name.");
    let round = sim.round().expect("the plan is entered again");
    assert_eq!(sim.cell(&round).id.as_str(), "plan");
    let entered = sim.enter(&round, false);
    let latest = sim.version("request");
    assert_eq!(sim.versions("request"), [Seq(latest)]);
    assert!(
        entered.fills.contains(&whole("request", latest)),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
    let changed = |f: &Fill| matches!(f, Fill::Change { block, .. } if block.as_str() == "request");
    assert!(
        !entered.fills.iter().any(changed),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
}

/// A maker and its judge on one line, the judge's verdict read by the test the flow's last cell requires, so that the
/// judge's points are its dialogue with the maker, and the owner may rule in the judge's place.
fn judged() -> flow::Compiled {
    let flow = "name = \"judged\"\norder = [\"make\", \"judge\", \"close\"]\n\n[limits]\nruns = 1000\nreturns = 1000\n\
                calls = 1000\nleaves = 1000\n";
    let parts = [
        ("lines/one.toml", ""),
        ("blocks/request.toml", "from = \"owner\"\n"),
        ("blocks/work.toml", ""),
        ("blocks/talk.toml", ""),
        ("blocks/ok.toml", "values = [\"yes\", \"no\"]\nfrom = \"owner\"\n"),
        (
            "tests/settled.toml",
            "says = \"The judge is content\"\nkind = \"none_standing\"\nreads = [\"ok\"]\nis = \"no\"\n",
        ),
    ];
    let cell = |task: &str, rest: &str| {
        format!("title = \"{task}\"\nkind = \"agent\"\nline = \"one\"\ntask = \"{task}\"\n{rest}")
    };
    let cells = [
        (
            "make",
            cell(
                "Make it.",
                "watches = [\"request\", \"talk\"]\noutputs = [\"work\", \"talk\"]\n\n[kinds]\nrequest = \"latest\"\ntalk = \"all\"\n",
            ),
        ),
        (
            "judge",
            cell(
                "Judge it.",
                "watches = [\"work\", \"talk\"]\noutputs = [\"talk\", \"ok\"]\n\n[kinds]\nwork = \"latest\"\ntalk = \"all\"\n",
            ),
        ),
        (
            "close",
            cell(
                "Close it.",
                "requires = { test = \"settled\" }\nwatches = [\"work\"]\noutputs = []\n\n[kinds]\nwork = \"latest\"\n",
            ),
        ),
    ];
    let source = flow::Source {
        flow: flow.to_string(),
        cells: cells.into_iter().map(|(id, text)| (id.to_string(), text)).collect(),
        files: test_support::texts(&parts),
    };
    flow::compile(&source, &flow::Has::default()).expect("the judged flow compiles")
}

// The owner's ruling in a judge's place (design document `data-and-context`, 39): the points the judge wrote before it
// are new to no cell, in what a round is given as in what runs it. The maker, run again by a new request after the
// owner ruled on the judge's second point, holds that point in its session and last worked from the first: the point
// is no change to it.
#[test]
fn a_judge_s_point_the_owner_ruled_on_is_held_as_no_change_to_its_maker() {
    let mut sim = support::sim_of(judged(), support::words());
    let next = |sim: &mut Sim, cell: &str, blocks: &[(&str, &str, Option<&str>)]| {
        let round = sim.round().expect("a round is given");
        assert_eq!(sim.cell(&round).id.as_str(), cell);
        let entered = sim.enter(&round, sim.begins(&round));
        sim.tries(&round, 1, entered.fills);
        sim.hands_in(&round, blocks);
    };
    sim.writes("request", "Greet the user.");
    next(&mut sim, "make", &[("work", "Hello.", None)]);
    next(
        &mut sim,
        "judge",
        &[("ok", "", Some("no")), ("talk", "Name the user.", None)],
    );
    next(&mut sim, "make", &[("work", "Hello, Ann.", None)]);
    // The engine pauses the work while the judge judges again, as after a fault, so that its point runs nothing before
    // the owner rules.
    let round = sim.round().expect("the judge is entered again");
    assert_eq!(sim.cell(&round).id.as_str(), "judge");
    let entered = sim.enter(&round, sim.begins(&round));
    sim.tries(&round, 1, entered.fills);
    sim.take(Event::Paused {
        by: decide::Pauser::Engine,
        why: None,
        waits_for: Vec::new(),
        batch: None,
    });
    sim.hands_in(&round, &[("ok", "", Some("no")), ("talk", "Greet warmly.", None)]);
    sim.wrote("ok", "", Some("yes"), Outsider::Person);
    sim.writes("request", "Greet the user warmly.");
    sim.take(Event::Resumed);
    let round = loop {
        let round = sim.round().expect("a round is given");
        if sim.cell(&round).id.as_str() == "make" {
            break round;
        }
        carry(&mut sim, &[]);
    };
    let entered = sim.enter(&round, sim.begins(&round));
    assert_eq!(entered.situation.data["talk"], Stands::Holds, "{}", entered.text);
}

/// The bytes a version is given in, in the words: `content_bytes` of `given.toml`.
fn bound() -> usize {
    told().given.bound.content_bytes
}

/// How many lines of [`lines_of`] fill the bytes a version is given in.
fn full() -> usize {
    bound() / 10
}

/// Lines of ten bytes each, each different.
fn lines_of(n: usize) -> String {
    (0..n).map(|i| format!("ln{i:07}\n")).collect()
}

/// What a message holds under this heading: the text in its fence, and the first line after the fence.
fn under<'a>(text: &'a str, heading: &str) -> (&'a str, &'a str) {
    let from = text
        .find(heading)
        .unwrap_or_else(|| panic!("{heading} is in {}", test_support::cut(text, 2_000)))
        + heading.len();
    let rest = text[from..].strip_prefix("\n\n```\n").expect("a fence follows");
    let (body, after) = rest.split_once("\n```").expect("the fence ends");
    (body, after.lines().find(|l| !l.is_empty()).unwrap_or_default())
}

/// What the heading of a datum begins with, whichever kind it is given in: the words of `latest` up to the datum's name.
fn opens(block: &str) -> String {
    let words = &told().given.latest.text;
    format!(
        "{}{block}",
        words.split("{block}").next().expect("the words begin with their text")
    )
}

/// What the heading of what changed in a datum begins with: the words of `last_and_latest` up to the version the cell
/// last worked from.
fn opens_change(block: &str) -> String {
    let words = told().given.last_and_latest.text.replace("{block}", block);
    words
        .split("{last_number}")
        .next()
        .expect("the words begin with their text")
        .to_string()
}

/// The line of what ran a round that names a group the cell watches and says its first listed block is new since a
/// version the cell last worked from, as far as that.
fn ran_since(group: &str, block: &str, last: u64) -> String {
    let part = part_of(Part::New);
    let last = last.to_string();
    let since = fill(spoken(&part.since), &[("last", last.as_str())]);
    let member = fill(spoken(&part.member), &[("block", block), ("versions", since.as_str())]);
    // default: the words of a group's line begin with what comes before its blocks, which is all this keeps of them.
    let opens = spoken(&part.group).split("{members}").next().unwrap_or_default();
    format!("- `{group}`{opens}{member}")
}

/// The heading of a datum's version given whole, as the words of the kind `latest` have it.
fn latest_heading(block: &str, number: u64, by: &str) -> String {
    given(block, number, by, "").trim_end().to_string()
}

/// The heading of what changed in a datum, as the words of the kind `last_and_latest` have it.
fn change_heading(block: &str, last: u64, number: u64, by: &str) -> String {
    change(block, last, number, by, "").trim_end().to_string()
}

/// The line after a fence that says how many of the bytes of a version the records hold are left out of it, and that
/// the tool `version` gives it whole.
fn cut(block: &str, number: u64, left: usize, size: usize) -> String {
    let (number, left, size) = (number.to_string(), left.to_string(), size.to_string());
    let places = [
        ("block", block),
        ("number", number.as_str()),
        ("left", left.as_str()),
        ("size", size.as_str()),
    ];
    fill(&told().given.bound.cut, &places)
}

/// The line after a fence where what is given in place of a version's own is cut.
fn cut_given(block: &str, number: u64, left: usize, size: usize) -> String {
    let (number, left, size) = (number.to_string(), left.to_string(), size.to_string());
    let places = [
        ("block", block),
        ("number", number.as_str()),
        ("left", left.as_str()),
        ("size", size.as_str()),
    ];
    fill(&told().given.bound.cut_given, &places)
}

/// The line after a fence where what changed in a datum is cut.
fn cut_change(block: &str, left: usize, size: usize) -> String {
    let (left, size) = (left.to_string(), size.to_string());
    let places = [("block", block), ("left", left.as_str()), ("size", size.as_str())];
    fill(&told().given.bound.cut_change, &places)
}

/// The line the cut of a text puts where it left bytes out, filled: how many whole lines and how many bytes.
fn marker(lines: usize, bytes: usize) -> String {
    let (lines, bytes) = (lines.to_string(), bytes.to_string());
    fill(
        &told().given.bound.inside,
        &[("lines", lines.as_str()), ("bytes", bytes.as_str())],
    )
}

/// How many whole lines and how many bytes the marker in a cut text says were left out, read by the words of the marker.
fn left_out_with_lines(body: &str) -> (usize, usize) {
    let words = &told().given.bound.inside;
    let (open, rest) = words.split_once("{lines}").expect("the marker says the lines");
    let (between, close) = rest.split_once("{bytes}").expect("the marker says the bytes");
    (body.lines())
        .find_map(|l| {
            let (lines, bytes) = l.strip_prefix(open)?.strip_suffix(close)?.split_once(between)?;
            Some((lines.parse().ok()?, bytes.parse().ok()?))
        })
        .expect("a marker says how many lines and bytes were left out")
}

/// How many bytes the marker in a cut text says were left out.
fn left_out(body: &str) -> usize {
    left_out_with_lines(body).1
}

// A version longer than the bytes the words allow is given as its beginning and its end, with the bytes left out said
// where they were, and after the fence, as the message's own words, how many and that the tool `version` gives it
// whole, however long. The session is filled with the version as before: the records hold it whole.
#[test]
fn a_version_longer_than_the_bound_is_given_as_its_beginning_and_its_end_and_a_line_says_what_was_left_out() {
    // The second is of the size of the check that no round could take: three and a half million bytes.
    for lines in [full() * 7 / 4, 350_000] {
        let long = lines_of(lines);
        let mut sim = support::small();
        sim.writes("request", &long);
        let round = sim.round().expect("the plan is entered");
        let entered = sim.enter(&round, false);
        let place = sim.version("request");
        let (body, after) = under(&entered.text, &latest_heading("request", 1, &by_owner()));
        assert!(body.len() <= bound(), "{} bytes", body.len());
        assert!(
            body.starts_with("ln0000000\n") && body.ends_with(&format!("ln{:07}", lines - 1)),
            "{body}"
        );
        let (left, size) = (left_out(body), long.trim_end_matches('\n').len());
        let said = marker(left_out_with_lines(body).0, left);
        assert_eq!(
            body.len() - said.len() - 2 + left,
            size,
            "what is kept and left out is the version"
        );
        // The marker is on a line of its own: the other lines kept and the lines it says were left out are the version's.
        assert_eq!(
            body.lines().count() - 1 + left_out_with_lines(body).0,
            lines,
            "what is kept and left out is the version, line by line"
        );
        assert_eq!(after, cut("request", 1, left, size));
        assert!(
            entered.fills.contains(&whole("request", place)),
            "{}",
            test_support::short(&entered.fills)
        );
    }
}

// What an agent wrote in a version cannot pass for the line of what was left out: the engine's line is after the fence
// the version is set apart in, and the same words inside it stay what the agent wrote.
#[test]
fn a_line_in_a_version_that_reads_as_the_line_of_what_was_left_out_stays_inside_its_fence() {
    let fake = cut("request", 1, 5, 6);
    let long = format!("{fake}\n{}", lines_of(full() * 7 / 4));
    let mut sim = support::small();
    sim.writes("request", &long);
    let entered = sim.enter(&sim.round().expect("the plan is entered"), false);
    let (body, after) = under(&entered.text, &latest_heading("request", 1, &by_owner()));
    assert!(body.starts_with(&fake), "{body}");
    let (left, size) = (left_out(body), long.trim_end_matches('\n').len());
    assert_ne!(after, fake);
    assert_eq!(after, cut("request", 1, left, size));
}

// A version no longer than the words allow is given as it was written, with no line after its fence.
#[test]
fn a_version_no_longer_than_the_bound_is_given_whole_and_no_line_follows_it() {
    let exact = lines_of(full());
    let mut sim = support::small();
    sim.writes("request", &exact);
    let entered = sim.enter(&sim.round().expect("the plan is entered"), false);
    let (body, after) = under(&entered.text, &latest_heading("request", 1, &by_owner()));
    assert_eq!(body, exact.trim_end_matches('\n'));
    assert!(!after.starts_with('('), "{after}");
}

// A datum given as all its versions is given each version within the bytes allowed, each with its own line after it.
#[test]
fn each_version_of_a_datum_given_as_all_is_given_within_the_bound_with_its_own_line() {
    let mut sim = support::small();
    sim.writes("notes", &lines_of(full() * 7 / 4));
    sim.writes("notes", &lines_of(full() * 2));
    sim.writes("request", "Greet the user.");
    let entered = sim.enter(&sim.round().expect("the plan is entered"), false);
    for (number, lines) in [(1, full() * 7 / 4), (2, full() * 2)] {
        let (body, after) = under(&entered.text, &latest_heading("notes", number, &by_owner()));
        assert!(
            body.len() <= bound() && body.ends_with(&format!("ln{:07}", lines - 1)),
            "{body}"
        );
        let (left, size) = (left_out(body), lines * 10 - 1);
        assert_eq!(after, cut("notes", number, left, size));
    }
}

// What changed in a version, where it is longer than the words allow, is given as its beginning and its end, with the
// bytes left out said after the fence; the version itself is not given then, so the line says no place.
#[test]
fn what_changed_in_a_version_is_given_within_the_bound_with_a_line_saying_what_was_left_out() {
    // The cut of a change does not depend on how many bytes the words allow, so the words are copied with a bound of a
    // few hundred bytes and a short change passes it; the real bound is held where a version is exactly that long
    // (`a_version_at_the_bytes_allowed_is_whole_and_one_byte_more_is_cut_and_said_to_be_given_whole_by_version`). The
    // change is more bytes than the bound allows, and fewer than the whole.
    let bound = 600;
    let long: String = (0..200).map(|n| format!("let value{n:04} = 1;\n")).collect();
    let mut sim = support::small();
    std::sync::Arc::make_mut(&mut sim.words).given.bound.content_bytes = bound;
    sim.writes("request", "Greet the user.");
    carry(&mut sim, &[("plan", "Greet by name.", None)]);
    carry(&mut sim, &[("code", &long, None)]);
    carry(
        &mut sim,
        &[("opinions", "Name the error.", None), ("verdict", "no", Some("no"))],
    );
    carry(&mut sim, &[("plan", "Greet by name, and say why.", None)]);
    let changed = long.replacen("= 1;", "= 2;", 50);
    carry(&mut sim, &[("code", &changed, None)]);
    let entered = sim.enter(&sim.round().expect("the review is entered again"), false);
    let diff = entered.run.data[&BlockId::from("code")].diff.clone().expect("a change");
    let size = diff.trim_end_matches('\n').len();
    assert!(size > bound && size < long.len(), "{size} bytes");
    let heading = change_heading("code", 1, 2, &by_line("engineer"));
    let (body, after) = under(&entered.text, &heading);
    assert!(
        body.len() <= bound && body.starts_with(diff.lines().next().unwrap()),
        "{body}"
    );
    let left = left_out(body);
    assert_eq!(after, cut_change("code", left, size));
}

// Where the carrier gives each version of a datum in place of its own, what changed from one to the next is what changed
// in what it gave, not between the versions the records hold: the session holds what it was given, and the records'
// versions may be of another length altogether.
#[test]
fn what_changed_in_versions_given_in_place_of_their_own_is_what_changed_in_what_was_given() {
    let long: String = (0..2000).map(|n| format!("let value{n:04} = 1;\n")).collect();
    let mut sim = support::small();
    sim.writes("request", "Greet the user.");
    carry(&mut sim, &[("plan", "Greet by name.", None)]);
    carry(&mut sim, &[("code", &long, None)]);
    carry(
        &mut sim,
        &[("opinions", "Name the error.", None), ("verdict", "no", Some("no"))],
    );
    carry(&mut sim, &[("plan", "Greet by name, and say why.", None)]);
    carry(&mut sim, &[("code", &long.replacen("= 1;", "= 2;", 300), None)]);
    let round = sim.round().expect("the review is entered again");
    let places = sim.versions("code");
    // What was given of each version is short and differs in one line; the versions the records hold are long.
    let given = |line: &str| -> String {
        (0..30)
            .map(|n| {
                if n == 15 {
                    format!("{line}\n")
                } else {
                    format!("kept {n}\n")
                }
            })
            .collect()
    };
    let given_as = BTreeMap::from([
        ((BlockId::from("code"), places[0]), given("first")),
        ((BlockId::from("code"), places[1]), given("second")),
    ]);
    let changes = sim.changes(&round);
    let carried = context::Carried {
        project_notice: None,
        about: context::sim::FOR,
        main: None,
        compared: &sim.compared,
        changes: &changes,
        against: &BTreeMap::new(),
        given_as: &given_as,
        added: &BTreeMap::new(),
        named: &sim.named,
        results: &BTreeMap::new(),
    };
    let entered = context::enter(
        &sim.flow,
        &sim.words,
        &sim.work,
        round.run,
        round.number,
        &carried,
        false,
    )
    .expect("the round is entered");
    let diff = entered.run.data[&BlockId::from("code")].diff.clone().expect("a change");
    assert!(diff.contains("-first") && diff.contains("+second"), "{diff}");
    assert!(
        !diff.contains("value0001"),
        "the change is not between the records' versions: {diff}"
    );
}

// What the carrier gives in place of a version's own content, the entries of the design tree a block names, is given
// within the bytes allowed too, and its line sends the agent to the tree, not to a record that holds only the names.
#[test]
fn what_is_given_in_place_of_a_versions_content_is_given_within_the_bound_and_its_line_names_no_record() {
    let mut sim = support::small();
    sim.writes("tree", "names");
    sim.writes("request", "Greet the user.");
    let round = sim.round().expect("the plan is entered");
    let place = sim.version("tree");
    let long = lines_of(full() * 5 / 2);
    let given_as = BTreeMap::from([((BlockId::from("tree"), Seq(place)), long.clone())]);
    let changes = sim.changes(&round);
    let carried = context::Carried {
        project_notice: None,
        about: context::sim::FOR,
        main: None,
        compared: &sim.compared,
        changes: &changes,
        against: &BTreeMap::new(),
        given_as: &given_as,
        added: &BTreeMap::new(),
        named: &sim.named,
        results: &BTreeMap::new(),
    };
    let entered = context::enter(
        &sim.flow,
        &sim.words,
        &sim.work,
        round.run,
        round.number,
        &carried,
        false,
    )
    .expect("the round is entered");
    let heading = unread("tree", 1, &by_owner(), "").trim_end().to_string();
    let (body, after) = under(&entered.text, &heading);
    assert!(body.len() <= bound(), "{} bytes", body.len());
    let (left, size) = (left_out(body), long.trim_end_matches('\n').len());
    assert_eq!(after, cut_given("tree", 1, left, size));
}

// A version of a block that holds test results, which the carrier gives with what each test said cut, is told as the
// version the records hold whole, not as the text given: wherever the bytes given are fewer than the bytes the records
// hold, a line after the fence says how many are left out and that the tool `version` gives it whole, by the bytes
// the records hold; and where what is given is cut at the bound too, the bytes left out are those of both. A version
// no cut touches has no line, as before.
#[test]
fn a_version_given_with_what_each_test_said_cut_says_how_much_the_records_hold_and_where() {
    // (the lines the records hold, the lines given): the given text is in the bytes allowed, of a smaller and a larger
    // version the records hold; and the given text is longer than the bound too.
    let full = full();
    for (held, given) in [
        (full * 3 / 2, full / 8),
        (full * 9 / 4, full / 8),
        (full * 5 / 2, full * 7 / 4),
    ] {
        let mut sim = support::small();
        let stored = lines_of(held);
        sim.writes("request", &stored);
        let round = sim.round().expect("the plan is entered");
        let place = sim.version("request");
        let shorter = lines_of(given);
        let given_as = BTreeMap::from([((BlockId::from("request"), Seq(place)), shorter.clone())]);
        // The text given is a part of the records' with no marker in it.
        let added = BTreeMap::from([((BlockId::from("request"), Seq(place)), Vec::new())]);
        let changes = sim.changes(&round);
        let carried = context::Carried {
            project_notice: None,
            about: context::sim::FOR,
            main: None,
            compared: &sim.compared,
            changes: &changes,
            against: &BTreeMap::new(),
            given_as: &given_as,
            added: &added,
            named: &sim.named,
            results: &BTreeMap::new(),
        };
        let entered = context::enter(
            &sim.flow,
            &sim.words,
            &sim.work,
            round.run,
            round.number,
            &carried,
            false,
        )
        .expect("the round is entered");
        let (body, after) = under(&entered.text, &latest_heading("request", 1, &by_owner()));
        assert!(body.len() <= bound(), "{} bytes", body.len());
        let (size, shorter) = (stored.trim_end_matches('\n').len(), shorter.trim_end_matches('\n'));
        let cut_at_bound = shorter.len() > bound();
        let shown = shorter.len() - if cut_at_bound { left_out(body) } else { 0 };
        assert_eq!(cut_at_bound, given == full * 7 / 4, "the third is cut at the bound too");
        let left = size - shown;
        assert_eq!(
            after,
            cut("request", 1, left, size),
            "the records hold {held} lines, {given} are given"
        );
    }
}

// A version of one very long line, which has no whole line to leave out, is given as the beginning and the end of that
// line cut at characters, in the bytes allowed, with no line of it counted as left out, and the line after the fence says
// the tool `version` gives it whole.
#[test]
fn a_version_of_one_line_of_three_and_a_half_million_bytes_is_given_as_two_ends_of_it_at_characters() {
    let long = "é".repeat(1_750_000);
    let mut sim = support::small();
    sim.writes("request", &long);
    let entered = sim.enter(&sim.round().expect("the plan is entered"), false);
    let (body, after) = under(&entered.text, &latest_heading("request", 1, &by_owner()));
    assert!(body.len() <= bound(), "{} bytes", body.len());
    let (lines, left) = left_out_with_lines(body);
    assert_eq!(lines, 0, "the only line is kept in part");
    let parts: Vec<&str> = body.split('\n').collect();
    assert_eq!(parts.len(), 3, "{body}");
    assert!(parts[0].starts_with('é') && parts[2].ends_with('é'), "{body}");
    assert_eq!(parts[0].len() + left + parts[2].len(), long.len());
    assert_eq!(after, cut("request", 1, left, long.len()));
}

// The edge of the words: a version of exactly the bytes allowed is given whole, one byte more is cut, and the line after
// the fence says the tool `version` gives it whole.
#[test]
fn a_version_at_the_bytes_allowed_is_whole_and_one_byte_more_is_cut_and_said_to_be_given_whole_by_version() {
    let at = |bytes: usize| {
        let mut sim = support::small();
        sim.writes("request", &"x".repeat(bytes));
        let entered = sim.enter(&sim.round().expect("the plan is entered"), false);
        let (body, after) = under(&entered.text, &latest_heading("request", 1, &by_owner()));
        (body.to_string(), after.to_string())
    };
    let (body, after) = at(bound());
    assert_eq!(body.len(), bound());
    assert!(!after.starts_with('('), "{after}");
    let (body, after) = at(bound() + 1);
    assert!(body.len() <= bound() && left_out(&body) > 0, "{body}");
    assert_eq!(after, cut("request", 1, left_out(&body), bound() + 1));
}

// The line after the fence says how many of the bytes the records hold are not in the message. What the carrier gave of
// a block that holds test results has, in place of what each test said and was cut, a marker of its own, whose bytes are
// not the records': so the bytes of the records that are in the message are those of the text given less its markers,
// and the line says the bytes of the rest, which are the same the marker in the fence says it left out. Here the records
// hold 500 lines of ten bytes; the text given has the first fifty, a marker, and the last fifty. The cut that made it
// leaves out the lines 50 to 449, four thousand bytes, and the line break that ends line 49, which the break before the
// marker takes the place of: four thousand and one bytes, as its marker says.
#[test]
fn the_line_after_the_fence_counts_the_bytes_of_the_records_that_are_not_in_the_message_not_the_bytes_the_markers_add()
{
    let mut sim = support::small();
    let stored = lines_of(500);
    sim.writes("request", &stored);
    let round = sim.round().expect("the plan is entered");
    let place = sim.version("request");
    let lines: Vec<&str> = stored.lines().collect();
    let marker = "[400 lines, 4001 bytes of what it said are left out]";
    let given = format!("{}\n{marker}\n{}", lines[..50].join("\n"), lines[450..].join("\n"));
    // The marker, with the line break before it and the one after it, begins after the first fifty lines, which are 499
    // bytes, the last of them with no break after it.
    let added = BTreeMap::from([(
        (BlockId::from("request"), Seq(place)),
        vec![(499, 499 + 1 + marker.len() + 1)],
    )]);
    let given_as = BTreeMap::from([((BlockId::from("request"), Seq(place)), given)]);
    let changes = sim.changes(&round);
    let carried = context::Carried {
        project_notice: None,
        about: context::sim::FOR,
        main: None,
        compared: &sim.compared,
        changes: &changes,
        against: &BTreeMap::new(),
        given_as: &given_as,
        added: &added,
        named: &sim.named,
        results: &BTreeMap::new(),
    };
    let entered = context::enter(
        &sim.flow,
        &sim.words,
        &sim.work,
        round.run,
        round.number,
        &carried,
        false,
    )
    .expect("the round is entered");
    let (body, after) = under(&entered.text, &latest_heading("request", 1, &by_owner()));
    assert!(body.contains(marker), "{body}");
    // The records hold 4999 bytes (the line break at their end is not counted); the message has the first fifty lines,
    // of which the last is nine bytes, as the break after it is left out, and the last fifty, of which the last is nine
    // bytes: 998. The lines 50 to 449 and that break are not in it.
    let (size, left) = (stored.trim_end_matches('\n').len(), 400 * 10 + 1);
    assert_eq!(size, 4999);
    assert_eq!(after, cut("request", 1, left, size));
}

// Where the cuts of what each test said and the bound of a version both leave something out of a version the records
// hold, the line after the fence counts the bytes of the records that are not in the fence, whichever marker of the
// cuts of each test the bound keeps and whichever it leaves out with the middle: here the first marker is kept in the
// beginning, the second is left out. The count is made from the fence alone, as what is not a line of a marker.
#[test]
fn the_bytes_left_out_are_counted_where_the_bound_keeps_the_marker_of_one_cut_and_leaves_out_that_of_another() {
    let mut sim = support::small();
    let stored = lines_of(full() * 5 / 2);
    sim.writes("request", &stored);
    let round = sim.round().expect("the plan is entered");
    let place = sim.version("request");
    let lines: Vec<&str> = stored.lines().collect();
    // What two tests said and were cut, as the lines they stood at: the first is in the beginning of what the bound
    // keeps, the second in what it leaves out with the middle. Each marker has a line break on each side.
    let cuts = [
        (lines.len() / 10, lines.len() * 13 / 100),
        (lines.len() * 4 / 5, lines.len() * 831 / 1000),
    ];
    let markers: Vec<String> = (cuts.iter())
        .map(|(from, to)| {
            format!(
                "[{} lines, {} bytes of what it said are left out]",
                to - from,
                (to - from) * 10 + 1
            )
        })
        .collect();
    let (first, second) = (markers[0].as_str(), markers[1].as_str());
    let mut given = lines[..cuts[0].0].join("\n");
    let mut marks = Vec::new();
    for (at, marker) in markers.iter().enumerate() {
        let until = cuts.get(at + 1).map_or(lines.len(), |next| next.0);
        let from = given.len();
        given.push_str(&format!("\n{marker}\n"));
        marks.push((from, given.len()));
        given.push_str(&lines[cuts[at].1..until].join("\n"));
    }
    let key = (BlockId::from("request"), Seq(place));
    let given_as = BTreeMap::from([(key.clone(), given.clone())]);
    let added = BTreeMap::from([(key, marks)]);
    let changes = sim.changes(&round);
    let carried = context::Carried {
        project_notice: None,
        about: context::sim::FOR,
        main: None,
        compared: &sim.compared,
        changes: &changes,
        against: &BTreeMap::new(),
        given_as: &given_as,
        added: &added,
        named: &sim.named,
        results: &BTreeMap::new(),
    };
    let entered = context::enter(
        &sim.flow,
        &sim.words,
        &sim.work,
        round.run,
        round.number,
        &carried,
        false,
    )
    .expect("the round is entered");
    let (body, after) = under(&entered.text, &latest_heading("request", 1, &by_owner()));
    assert!(
        body.len() <= bound() && left_out(body) > 0,
        "the bound cuts it too: {body}"
    );
    assert!(
        body.contains(first) && !body.contains(second),
        "the first marker is kept and the second left out:\n{body}"
    );
    // What the fence holds of the records: all but the lines of the markers, each with the two line breaks around it.
    let markers: usize = (body.lines()).filter(|l| l.starts_with('[')).map(|l| l.len() + 2).sum();
    let (size, shown) = (stored.trim_end_matches('\n').len(), body.len() - markers);
    assert_eq!(size, full() * 25 - 1);
    assert_eq!(after, cut("request", 1, size - shown, size));
}

// A round is sent what stood as it began, however often it is entered: after its try, and after a datum it is given was
// written while it is under way, it is sent the same, in its session and in one that holds nothing. Fails where a round
// is entered on the records as they stand, not as they stood when it began.
#[test]
fn a_round_entered_again_after_its_try_and_a_write_is_sent_what_stood_as_it_began() {
    let mut sim = reviewed();
    carry(&mut sim, &[("plan", "Greet by name, and say why.", None)]);
    sim.writes("notes", "first");
    let changed = CODE.replace("print(what)", "print(what, \"!\")");
    carry(&mut sim, &[("code", &changed, None)]);
    let round = sim.round().expect("the review is entered again");
    let (held, anew) = (sim.enter(&round, false), sim.enter(&round, true));
    assert!(
        held.fills.contains(&whole("notes", sim.version("notes"))),
        "{}",
        test_support::short(&held.fills)
    );
    sim.tries(&round, 1, held.fills.clone());
    sim.writes("notes", "second");
    assert_eq!(sim.enter(&round, false), held, "entered again in its session");
    assert_eq!(sim.enter(&round, true), anew, "entered again anew");
}

// What a round is told it keeps is what the last return in its session handed in: a return that asked for a call handed
// in nothing, so the round after it keeps nothing; a round that failed returned nothing, so the hand-in before it is
// still the last. Fails where a return that handed in nothing is passed over, or a failed round is taken for a return.
#[test]
fn a_round_keeps_what_the_last_return_in_its_session_handed_in_and_a_failed_round_returned_nothing() {
    let handed = |entered: &Entered| (entered.situation.after_hand_in, entered.run.taken.clone());
    let plan = vec![(BlockId::from("plan"), 1)];
    // The build's first round asks for a call, after the plan's return in the same session handed the plan in.
    let mut sim = support::small();
    sim.writes("request", "Greet the user.");
    carry(&mut sim, &[("plan", "Greet by name.", None)]);
    let round = sim.round().expect("the build is entered");
    let entered = sim.enter(&round, false);
    assert_eq!(handed(&entered), (true, plan.clone()));
    sim.tries(&round, 1, entered.fills);
    let ask = Ask::Tool {
        name: "query".to_string(),
        input: "{}".to_string(),
    };
    sim.returns(&round, Came::asks(vec![ask]), 0);
    sim.done(sim.calls()[0], "1");
    let again = sim.round().expect("the build is entered for the result");
    let entered = sim.enter(&again, false);
    assert_eq!(handed(&entered), (false, Vec::new()));
    assert!(
        !entered.text.starts_with(kept_opening()),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
    // The build's first round fails after its program had its message: the plan's hand-in is still the last.
    let mut sim = support::small();
    sim.writes("request", "Greet the user.");
    carry(&mut sim, &[("plan", "Greet by name.", None)]);
    let round = sim.round().expect("the build is entered");
    let entered = sim.enter(&round, false);
    sim.tries(&round, 1, entered.fills);
    sim.fails_as(&round, decide::run::Failure::UsageLimit, true);
    let again = sim.round().expect("the build's round is tried again");
    assert!(!sim.begins(&again), "the round after it runs in the same session");
    let entered = sim.enter(&again, false);
    assert_eq!(handed(&entered), (true, plan));
    assert!(
        entered.text.starts_with(&kept(&[("plan", 1)])),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
}

// Why the earlier returns of a run were sent back is given again only to a session that lacks it: the round after a
// second send-back is given why that one was sent back, in the session that was given the first; and why each was, in a
// session that holds nothing. Fails where what the session holds is given again, or what it lacks is left out.
#[test]
fn why_the_earlier_returns_of_a_run_were_sent_back_is_given_again_only_to_a_session_that_lacks_it() {
    let given = |entered: &Entered| -> Vec<Fill> {
        (entered.fills.iter())
            .filter(|f| matches!(f, Fill::SentBack { .. }))
            .cloned()
            .collect()
    };
    // The review's return is sent back twice for the verdict it leaves out.
    let mut sim = support::small();
    sim.writes("request", "Greet the user.");
    carry(&mut sim, &[("plan", "Greet by name.", None)]);
    carry(&mut sim, &[("code", CODE, None)]);
    carry(&mut sim, &[("opinions", "Name the error.", None)]);
    carry(&mut sim, &[("opinions", "Name the error.", None)]);
    let round = sim.round().expect("the review's third round");
    assert_eq!(round.number, 3);
    assert_eq!(given(&sim.enter(&round, false)), [Fill::SentBack { round: 3 }]);
    assert_eq!(
        given(&sim.enter(&round, true)),
        [Fill::SentBack { round: 2 }, Fill::SentBack { round: 3 }]
    );
}

// How a session stands with a datum it holds an earlier version of and lacks the latest of, by each kind the cell gives
// it as: given as its last and latest, what changed is sent; given as its latest, the latest whole; given as all its
// versions, each it lacks. And a datum the session holds as the cell last worked from it, nothing new, is held. Fails
// where any of them is told as lacked or held otherwise.
#[test]
fn a_datum_the_session_holds_an_earlier_version_of_stands_held_last_by_each_kind_and_one_it_holds_as_worked_from_is_held()
 {
    let mut sim = support::small();
    sim.writes("request", "Greet the user.");
    carry(&mut sim, &[("plan", "Greet by name.", None)]);
    sim.writes("notes", "first");
    carry(&mut sim, &[("code", CODE, None)]);
    carry(
        &mut sim,
        &[("opinions", "Name the error.", None), ("verdict", "no", Some("no"))],
    );
    // The plan, run by the opinions, hands in its second version; the notes are written again.
    carry(&mut sim, &[("plan", "Greet by name, and say why.", None)]);
    sim.writes("notes", "second");
    let round = sim.round().expect("the build is entered again");
    let entered = sim.enter(&round, false);
    assert_eq!(entered.situation.data["request"], Stands::Holds, "{}", entered.text);
    let changed = CODE.replace("print(what)", "print(what, \"!\")");
    sim.tries(&round, 1, entered.fills);
    sim.hands_in(&round, &[("code", &changed, None)]);
    let round = sim.round().expect("the review is entered again");
    assert_eq!(round.cell.as_str(), "review");
    let entered = sim.enter(&round, false);
    let stands = |block: &str| entered.situation.data[block];
    assert_eq!(
        (stands("code"), stands("plan"), stands("notes")),
        (Stands::HoldsLast, Stands::HoldsLast, Stands::HoldsLast),
        "{}",
        entered.text
    );
    let notes = sim.versions("notes");
    let (code, plan) = (Seq(sim.version("code")), sim.version("plan"));
    let first = sim.versions("code")[0];
    assert_eq!(
        entered.fills,
        [
            whole("plan", plan),
            whole("notes", notes[1].0),
            Fill::Change {
                block: BlockId::from("code"),
                version: code,
                since: first,
            },
        ]
    );
}

/// Holds what the page shows for the round's situation, its places open, to what the round was sent: the same parts in
/// the same forms, each of the page's texts with its places filled by some text being the text sent.
fn shown_as_sent(sim: &Sim, round: &support::Given, entered: &Entered) {
    let cell = sim.cell(round);
    let open = context::message(
        &sim.flow,
        &sim.words,
        cell,
        &entered.situation,
        Values::Slots(&sim.named),
    );
    let shape = |sent: &[context::Sent]| -> Vec<(String, Option<String>, context::Form)> {
        sent.iter().map(|s| (s.part.clone(), s.block.clone(), s.form)).collect()
    };
    assert_eq!(
        shape(&open),
        shape(&entered.sent),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
    for (open, sent) in open.iter().zip(&entered.sent) {
        let text = as_written(&sent.pieces);
        assert!(
            support::fits(&open.pieces, &text),
            "{:?} does not fit {text:?}",
            open.pieces
        );
    }
}

// What the page shows for a situation is what the engine sends in it, its places open, for each kind of round, in its
// session and in one that holds nothing: a first round with the tree unread, a round in the session that handed in what
// it is given with main not merged, a round given the result of a call, a round of another line, a round after its
// return was sent back, and a round given what changed in the tree and in its data. Fails where the page shows a part
// the engine does not send, in another form, or in other words.
#[test]
fn what_the_page_shows_for_each_kind_of_round_is_what_the_engine_sends_in_it() {
    let check = |sim: &Sim| {
        let round = sim.round().expect("a round is under way");
        for anew in [false, true] {
            shown_as_sent(sim, &round, &sim.enter(&round, anew));
        }
    };
    let mut sim = support::small();
    sim.takes_main = true;
    sim.writes("tree", "c1 t1");
    sim.writes("request", "Greet the user.");
    check(&sim);
    carry(&mut sim, &[("plan", "Greet by name.", None)]);
    let round = sim.round().expect("the build is entered");
    assert!(
        matches!(sim.main(&round), Some(Main::Conflict { .. })),
        "{:?}",
        sim.main(&round)
    );
    check(&sim);
    let entered = sim.enter(&round, false);
    sim.tries(&round, 1, entered.fills);
    let ask = Ask::Tool {
        name: "query".to_string(),
        input: "{}".to_string(),
    };
    sim.returns(&round, Came::asks(vec![ask]), 0);
    sim.done(sim.calls()[0], "1");
    check(&sim);
    carry(&mut sim, &[("code", CODE, None)]);
    check(&sim);
    carry(&mut sim, &[("opinions", "Name the error.", None)]);
    check(&sim);
    sim.writes("tree", "c2 t2");
    carry(
        &mut sim,
        &[("opinions", "Name the error.", None), ("verdict", "no", Some("no"))],
    );
    let round = sim.round().expect("the plan is entered again");
    assert_eq!(round.cell.as_str(), "plan");
    check(&sim);
}

#[test]
fn a_place_fits_any_text_and_what_is_written_only_itself() {
    let text = |t: &str| context::Piece::Text { text: t.into() };
    let slot = context::Piece::Slot { name: "x".into() };
    assert!(support::fits(&[text("a "), slot.clone(), text(" b")], "a anything b"));
    assert!(support::fits(&[text("a "), slot.clone()], "a "));
    assert!(!support::fits(&[text("a "), slot.clone(), text(" b")], "a anything c"));
    assert!(!support::fits(&[text("a")], "ab"));
}
