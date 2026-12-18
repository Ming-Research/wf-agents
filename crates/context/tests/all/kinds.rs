//! The kinds that keep what a round of a work that never ends is given bounded (design document `data-and-context`,
//! 17): the latest so many entries of a record of entries; and a cell's questions that stand open or were answered
//! since the cell last worked from them. Each is filled into a session as `all` is, each version it gives that the
//! session lacks whole. The entries of such a record new to the cell, up to so many, are the module `queue`'s.

use crate::support;

use context::Entered;
use decide::{Outsider, Seq};
use engine::{Came, Event, Fill, Handed};
use support::{Sim, carry};
use work::{Question, Said, Way};

/// The small flow of these tests: `talk`, on the line `one`, is run by the owner's request, its own questions and its
/// line's owner messages, may ask the owner, and is given its questions as those open and newly answered; `look`, on
/// the line `two`, is run by the work `talk` hands in, and is given the notes from outside as their latest three
/// entries.
fn kinds() -> flow::Compiled {
    kinds_with("{ latest_entries = 3 }")
}

/// The small flow of these tests, `look` given the notes in this kind, as its file writes it.
fn kinds_with(look_notes: &str) -> flow::Compiled {
    let flow = "name = \"kinds\"\norder = [\"talk\", \"look\"]\n\n[limits]\nruns = 1000\nreturns = 1000\ncalls = 1000\nleaves = 1000\n";
    let mut files = test_support::texts(&[
        ("lines/one.toml", ""),
        ("lines/two.toml", ""),
        ("blocks/request.toml", "from = \"owner\"\n"),
        ("blocks/work.toml", ""),
        ("blocks/notes.toml", "from = \"notes\"\nrecords_entries = true\n"),
    ]);
    // The cell's questions and the line's owner messages, as the repository's files beside the flows define them, with
    // the words the engine writes their versions in.
    for datum in ["of_a_cell/questions", "of_a_line/owner_messages"] {
        let path = support::root().join(format!("data/{datum}.toml"));
        let text = std::fs::read_to_string(&path).expect("the file beside the flows is read");
        files.insert(format!("../data/{datum}.toml"), text);
    }
    let cell = |title: &str, line: &str, rest: &str| {
        format!(
            "title = \"{title}\"\nkind = \"agent\"\neffort = \"high\"\nline = \"{line}\"\ntask = \"{title}.\"\n{rest}"
        )
    };
    let talk = "watches = [\"request\", \"talk_questions\", \"one_owner_messages\"]\n\
                outputs = [\"work\", \"talk_questions\"]\n\n\
                [kinds]\nrequest = \"latest\"\ntalk_questions = \"open_and_newly_answered\"\n\
                one_owner_messages = { new_entries = 3 }\n";
    let look = format!(
        "watches = [\"work\"]\nreads = [\"notes\"]\noutputs = []\n\n\
         [kinds]\nwork = \"latest\"\nnotes = {look_notes}\n"
    );
    let source = flow::Source {
        flow: flow.to_string(),
        cells: [
            ("talk".to_string(), cell("Talk", "one", talk)),
            ("look".to_string(), cell("Look", "two", &look)),
        ]
        .into(),
        files,
    };
    let has = flow::Has {
        sources: ["answer", "conversation", "notes"].map(str::to_string).into(),
        ..flow::Has::default()
    };
    flow::compile(&source, &has).expect("the flow of the kinds compiles")
}

/// A work of the small flow of these tests.
fn work() -> Sim {
    work_on(kinds())
}

/// A work of this flow.
fn work_on(flow: flow::Compiled) -> Sim {
    support::sim_of(flow, support::words())
}

/// The round given, which is of this cell.
fn round_of(sim: &Sim, cell: &str) -> support::Given {
    let round = sim.round().expect("a round is given");
    assert_eq!(sim.cell(&round).id.as_str(), cell);
    round
}

/// The round of this cell is carried out in its session as it stands, and hands these blocks in.
fn next(sim: &mut Sim, cell: &str, blocks: &[(&str, &str)]) -> Entered {
    round_of(sim, cell);
    let blocks: Vec<(&str, &str, Option<&str>)> = blocks.iter().map(|(b, c)| (*b, *c, None)).collect();
    carry(sim, &blocks)
}

/// The versions of the datum the entry fills into the session whole, in order.
fn filled(entered: &Entered, datum: &str) -> Vec<Seq> {
    (entered.fills.iter())
        .filter_map(|fill| match fill {
            Fill::Whole { block, version } if block.as_str() == datum => Some(*version),
            _ => None,
        })
        .collect()
}

/// Two notes come from outside, and the owner asks for the work anew, which `talk` hands in, so that `look` is run by
/// the work: gives `look`'s round, not carried out.
fn exchange(sim: &mut Sim, first: &str, second: &str, work: &str) -> support::Given {
    for note in [first, second] {
        sim.wrote("notes", note, None, Outsider::Outside);
    }
    sim.writes("request", "Greet the user again.");
    next(sim, "talk", &[("work", work)]);
    round_of(sim, "look")
}

/// A work of the small flow whose `talk` handed in its first work, which `look` saw before any note came.
fn begun() -> Sim {
    begun_on(kinds())
}

/// A work of this flow, the small flow in another kind of `look`'s, whose `talk` handed in its first work, which `look`
/// saw before any note came.
fn begun_on(flow: flow::Compiled) -> Sim {
    let mut sim = work_on(flow);
    sim.writes("request", "Greet the user.");
    next(&mut sim, "talk", &[("work", "Hello.")]);
    next(&mut sim, "look", &[]);
    sim
}

/// A work to which four notes came, two at a time, each pair followed by work `talk` handed in: `look` saw the first
/// two and is run again by the work handed in after the second pair. Gives the work and that round of `look`.
fn two_exchanges() -> (Sim, support::Given) {
    two_exchanges_on(kinds())
}

/// [`two_exchanges`], of a work of this flow.
fn two_exchanges_on(flow: flow::Compiled) -> (Sim, support::Given) {
    let mut sim = begun_on(flow);
    exchange(&mut sim, "Cut it short.", "Cut.", "Hi.");
    next(&mut sim, "look", &[]);
    let round = exchange(&mut sim, "Be warmer.", "Warmed.", "Hi, friend.");
    assert_eq!(sim.versions("notes").len(), 4);
    (sim, round)
}

#[test]
fn a_datum_given_as_its_latest_entries_is_given_only_the_last_so_many() {
    let (sim, round) = two_exchanges();
    let notes = sim.versions("notes");
    // A session that holds nothing, as one begun anew, is given the latest three of the four, the first left out.
    let anew = sim.enter(&round, true);
    assert_eq!(filled(&anew, "notes"), notes[1..].to_vec(), "{}", anew.text);
    assert!(!anew.text.contains("Cut it short."), "{}", anew.text);
    assert!(anew.text.contains("Warmed."), "{}", anew.text);
}

#[test]
fn a_session_that_holds_some_of_the_latest_entries_is_sent_only_those_it_lacks() {
    let (sim, round) = two_exchanges();
    let notes = sim.versions("notes");
    // `look`'s session holds the first two entries, of which the second is among the latest three.
    let entered = sim.enter(&round, sim.begins(&round));
    assert_eq!(filled(&entered, "notes"), notes[2..].to_vec(), "{}", entered.text);
}

#[test]
fn a_datum_with_fewer_entries_than_the_count_is_given_every_one() {
    let mut sim = begun();
    let round = exchange(&mut sim, "Cut it short.", "Cut.", "Hi.");
    let notes = sim.versions("notes");
    assert_eq!(notes.len(), 2);
    let entered = sim.enter(&round, sim.begins(&round));
    assert_eq!(filled(&entered, "notes"), notes, "{}", entered.text);
}

/// A question `talk` asks the owner, which the work does not wait for, recommending the first of two options.
fn question(name: &str, ask: &str) -> Question {
    let way = |does: &str| Way {
        does: does.to_string(),
        follows: format!("The greeting is {does}."),
    };
    Question::Asked {
        name: name.to_string(),
        waits: false,
        recommends: Some(1),
        ask: ask.to_string(),
        options: vec![way("plain"), way("bold")],
        about: None,
        reasons: Default::default(),
    }
}

/// The round of `talk` is carried out, asking these questions and handing in the work anew; then `look`, run by the
/// work, is carried out.
fn asks(sim: &mut Sim, questions: Vec<Question>, work: &str) {
    let round = round_of(sim, "talk");
    let entered = sim.enter(&round, sim.begins(&round));
    sim.tries(&round, 1, entered.fills);
    let came = Came {
        writes: vec![Handed {
            block: "work".into(),
            content: work.to_string(),
            matters: true,
            value: None,
        }],
        said: Box::new(Said {
            questions,
            ..Said::default()
        }),
        ..Came::default()
    };
    sim.returns(&round, came, 0);
    next(sim, "look", &[]);
}

/// The owner answers the version of this number of the question with its second option, which the work did not go by.
fn answers(sim: &mut Sim, question: &str, version: u64) {
    sim.take(Event::Answer {
        question: question.to_string(),
        version,
        option: 2,
        why: None,
    });
}

/// A work whose `talk` asked `tone` and `name`; the owner answered `tone`, and `talk`, run by the answer, asked
/// `length`; then the owner answered `name`. Gives the versions of `talk`'s questions in order (`tone` asked, `name`
/// asked, `tone` answered, `length` asked, `name` answered), and what `talk`'s round run by the last answer is sent in
/// a session that holds nothing.
fn asked_and_answered() -> (Vec<Seq>, Entered) {
    let mut sim = work();
    sim.writes("request", "Greet the user.");
    let asked = vec![
        question("tone", "Which tone does the greeting take?"),
        question("name", "Which name does the greeting use?"),
    ];
    asks(&mut sim, asked, "Hello.");
    answers(&mut sim, "tone", 1);
    asks(&mut sim, vec![question("length", "How long is the greeting?")], "Hi.");
    answers(&mut sim, "name", 2);
    let versions = sim.versions("talk_questions");
    assert_eq!(versions.len(), 5);
    let round = round_of(&sim, "talk");
    (versions, sim.enter(&round, true))
}

#[test]
fn open_and_newly_answered_gives_a_question_that_stands_open() {
    let (versions, entered) = asked_and_answered();
    assert!(
        filled(&entered, "talk_questions").contains(&versions[3]),
        "{}",
        entered.text
    );
    assert!(entered.text.contains("How long is the greeting?"), "{}", entered.text);
}

#[test]
fn open_and_newly_answered_gives_a_question_answered_since_the_cell_last_worked_from_its_questions() {
    let (versions, entered) = asked_and_answered();
    let given = filled(&entered, "talk_questions");
    assert!(
        given.contains(&versions[1]) && given.contains(&versions[4]),
        "{}",
        entered.text
    );
    assert!(
        entered.text.contains("Which name does the greeting use?"),
        "{}",
        entered.text
    );
}

#[test]
fn open_and_newly_answered_does_not_give_a_question_answered_before_the_cell_last_worked_from_its_questions() {
    let (versions, entered) = asked_and_answered();
    assert_eq!(
        filled(&entered, "talk_questions"),
        [versions[1], versions[3], versions[4]],
        "{}",
        entered.text
    );
    assert!(
        !entered.text.contains("Which tone does the greeting take?"),
        "{}",
        entered.text
    );
}
