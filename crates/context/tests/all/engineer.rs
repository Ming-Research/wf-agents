//! What a cell of the repository's engineer flow is sent, its work taken through the engine's own loop: a cell's first
//! entry in the session of its line names each datum the session holds already, with its version; and the owner's
//! messages reach the cell the engine chooses, as a version of its line's owner messages, which the line replies to in
//! the item's conversation.

use crate::support;

use context::Stands;
use context::message::Span;
use decide::{BlockId, CellId, HaltId, Outsider, Pauser, Seq};
use engine::spoken::{self, NoOne, To};
use engine::{Came, Effect, Event, Fill, Handed};
use flow::Compiled;
use support::{Sim, engineer, root};
use work::{Question, Said, Way};

/// The entries of the design tree the reading of the tree hands in, as their names.
const ENTRIES: &str = "principle lean-agent-input";

#[test]
fn the_implementation_entered_first_after_the_plan_names_each_datum_its_session_holds_with_its_version() {
    let beside = support::words();
    let mut sim = support::sim_of(engineer(), beside);
    sim.wrote("dependencies", "", Some("ready"), Outsider::Outside);
    sim.writes("background", "Greet the user by name.");
    // The start, the reading, the plan with no deep research, the plan thought through again, both reviews of the plan
    // finding nothing to change, and none of its choices being the owner's, each as the engine hands it out, until the
    // implementation is entered.
    let round = loop {
        let round = sim.round().expect("a round is given");
        let id = sim.cell(&round).id.as_str().to_string();
        let blocks: &[(&str, &str, Option<&str>)] = match id.as_str() {
            "S1" => &[("place", "the branch and its worktree", None)],
            "R0" => &[("tree_entries", ENTRIES, None)],
            "R1" => &[
                ("deep_needed", "", Some("no")),
                ("plan_owner", "Greet by name.", None),
                ("plan_agent", "Add the name to the greeting.", None),
                ("acceptance", "The greeting names the user.", None),
            ],
            "R2" => &[],
            "P1" => &[("plan_ok", "", Some("yes"))],
            "P2" => &[("tree_ok", "", Some("yes"))],
            "Q1" => &[],
            "I1" => break round,
            other => panic!("{other} is entered before the implementation"),
        };
        if sim.cell(&round).line.is_some() {
            let entered = sim.enter(&round, sim.begins(&round));
            sim.tries(&round, 1, entered.fills);
        }
        sim.hands_in(&round, blocks);
    };
    let entered = sim.enter(&round, sim.begins(&round));
    // Each datum the implementation is given that has a version is named with that version, by its number among the
    // datum's versions: the session holds them from the cells of its line before it, which the implementation never
    // worked from.
    let cell = sim.cell(&round);
    for given in &cell.given {
        let block = given.block.as_str();
        if sim.versions(block).is_empty() {
            continue;
        }
        let named = format!("## `{block}`, version {}", sim.number(block));
        assert!(
            entered.text.contains(&named),
            "{named} is not in:\n{}",
            test_support::cut(&entered.text, 2_000)
        );
    }
    for block in ["background", "plan_owner", "plan_agent", "acceptance"] {
        assert_eq!(entered.situation.data[block], Stands::HoldsNew, "{block}");
    }
}

// The research is the cell that plans from what the work's item depends on, so its first message holds the block that
// lists each dependency with its title and how it stands, as the engine last wrote it.
#[test]
fn the_research_is_given_the_dependencies_block_with_each_dependency_and_how_it_stands() {
    let beside = support::words();
    let mut sim = support::sim_of(engineer(), beside);
    let listing = "Every item this one depends on has ended.\n#509 \"Fix the definitions\": merged\n\
                   #495 \"Rule on the evidence\": cancelled";
    sim.wrote("dependencies", listing, Some("ready"), Outsider::Outside);
    sim.writes("background", "Greet the user by name.");
    let round = loop {
        let round = sim.round().expect("a round is given");
        let id = sim.cell(&round).id.as_str().to_string();
        let blocks: &[(&str, &str, Option<&str>)] = match id.as_str() {
            "S1" => &[("place", "the branch and its worktree", None)],
            "R0" => &[("tree_entries", ENTRIES, None)],
            "R1" => break round,
            other => panic!("{other} is entered before the research"),
        };
        if sim.cell(&round).line.is_some() {
            let entered = sim.enter(&round, sim.begins(&round));
            sim.tries(&round, 1, entered.fills);
        }
        sim.hands_in(&round, blocks);
    };
    let entered = sim.enter(&round, sim.begins(&round));
    assert!(
        entered.text.contains("## `dependencies`, version 1") && entered.text.contains(listing),
        "the block is not in:\n{}",
        test_support::cut(&entered.text, 4_000)
    );
}

// The project's guide is in the system prompt of each session, and is no datum a cell is given (design document
// `data-and-context`, 24): the first message of the first agent's cell of a work names it nowhere, neither among what
// it is given nor among what ran it.
#[test]
fn the_first_message_of_an_agent_s_cell_names_no_guide() {
    let beside = support::words();
    let mut sim = support::sim_of(engineer(), beside);
    sim.wrote("dependencies", "", Some("ready"), Outsider::Outside);
    sim.writes("background", "Greet the user by name.");
    let start = sim.round().expect("the start is given");
    sim.hands_in(&start, &[("place", "the branch and its worktree", None)]);
    let round = sim.round().expect("the reading is given");
    assert_eq!(sim.cell(&round).id.as_str(), "R0");
    // As the session begins, and as one reopened, which holds nothing, is given everything from the top.
    for anew in [sim.begins(&round), true] {
        let entered = sim.enter(&round, anew);
        assert!(
            entered.text.contains("`background`"),
            "{}",
            test_support::cut(&entered.text, 2_000)
        );
        assert!(
            !entered.text.contains("guide"),
            "{}",
            test_support::cut(&entered.text, 2_000)
        );
        assert!(
            !entered.situation.data.contains_key("guide"),
            "{:?}",
            entered.situation.data
        );
    }
}

/// A work of the engineer's flow, carried out with the plan written by the research, nothing better found, the plan's
/// reviews content and nothing asked of the owner, until the round of this cell is given, which is not carried out:
/// gives the work and that round.
fn until(id: &str) -> (Sim, support::Given) {
    carried_until(id, false)
}

/// A work of the engineer's flow, carried out with the plan written by the deep research, nothing better found, the
/// plan's reviews content and nothing asked of the owner, until the round of this cell is given, which is not carried
/// out: gives the work and that round.
fn deeply_until(id: &str) -> (Sim, support::Given) {
    carried_until(id, true)
}

/// A work of the engineer's flow, carried out until the round of this cell is given, which is not carried out, the plan
/// written by the deep research where `deep` holds and by the research otherwise: gives the work and that round.
fn carried_until(id: &str, deep: bool) -> (Sim, support::Given) {
    carried_on(engineer(), id, deep, None)
}

/// A work of this flow, carried out until the round of this cell is given, which is not carried out, the plan written by
/// the deep research where `deep` holds and by the research otherwise, the design tree written at the start where a
/// version of it is given: gives the work and that round. The reading of the tree hands in the entries where its cell
/// must write them, and nothing where it need not, as on a flow before the entries were handed in.
fn carried_on(flow: Compiled, id: &str, deep: bool, tree: Option<&str>) -> (Sim, support::Given) {
    let beside = support::words();
    let must = |cell: &str| (flow.cells.iter()).any(|c| c.id.as_str() == cell && !c.must_write.is_empty());
    let reading = match must("R0") {
        true => vec![("tree_entries", ENTRIES, None)],
        false => vec![],
    };
    let mut sim = support::sim_of(flow, beside);
    sim.wrote("dependencies", "", Some("ready"), Outsider::Outside);
    // The engine writes `start` as the owner lets the work on, and the first cell runs for it: a work whose later cells
    // ran with that cell never run is none a flow can reach, and waits at that cell for the start.
    sim.wrote("start", "The owner started the work.", None, Outsider::Outside);
    if let Some(tree) = tree {
        sim.wrote("tree", tree, None, Outsider::Outside);
    }
    sim.writes("background", "Greet the user by name.");
    let plan = [
        ("plan_owner", "Greet by name.", None),
        ("plan_agent", "Add the name to the greeting.", None),
        ("acceptance", "The greeting names the user.", None),
    ];
    loop {
        let round = sim.round().expect("a round is given");
        let cell = sim.cell(&round).id.as_str().to_string();
        if cell == id {
            return (sim, round);
        }
        let blocks: Vec<(&str, &str, Option<&str>)> = match cell.as_str() {
            "S1" => vec![("place", "the branch and its worktree", None)],
            "R0" => reading.clone(),
            "R1" if deep => vec![
                ("deep_needed", "", Some("yes")),
                ("found", "Where the name comes from is open.", None),
            ],
            "R1" => [("deep_needed", "", Some("no"))].into_iter().chain(plan).collect(),
            "D1" => plan.to_vec(),
            "R2" | "D2" | "Q1" | "Q2" => vec![],
            "P1" => vec![("plan_ok", "", Some("yes"))],
            "P2" => vec![("tree_ok", "", Some("yes"))],
            "I1" => vec![
                ("code", "abc", None),
                ("title", "Add the name", None),
                ("evidence", "It shows.", None),
            ],
            // The look at whether the work merges finds nothing, and hands in nothing.
            "I2" => vec![],
            other => panic!("{other} is entered before {id}"),
        };
        tried(&mut sim, &round);
        sim.hands_in(&round, &blocks);
    }
}

/// A try of the round of an agent's cell fills what its message fills, as the carrier says it.
fn tried(sim: &mut Sim, round: &support::Given) {
    if sim.cell(round).line.is_some() {
        let entered = sim.enter(round, sim.begins(round));
        sim.tries(round, 1, entered.fills);
    }
}

/// Where the owner's words would go now.
fn receiver(sim: &Sim, to: To) -> Result<CellId, NoOne> {
    spoken::receiver(&sim.flow, &sim.work, &to)
}

/// Where another agent's message would go now.
fn agents_receiver(sim: &Sim, to: To) -> Result<CellId, NoOne> {
    spoken::receiver_of(&sim.flow, &sim.work, &to, false)
}

/// Each version of the block in the message, up to the next heading of the message, as the cell is given it.
fn record_given<'t>(text: &'t str, block: &str) -> Vec<&'t str> {
    let heading = format!("## `{block}`");
    let mut given = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find(&heading) {
        let from = &rest[at..];
        let end = from[1..].find("\n#").map_or(from.len(), |n| n + 1);
        given.push(&from[..end]);
        rest = &from[end..];
    }
    given
}

/// Whether the text names any cell of the flow by its id.
fn names_a_cell(flow: &Compiled, text: &str) -> bool {
    (flow.cells.iter()).any(|c| text.contains(c.id.as_str()))
}

// A line takes a message only once it has joined the work, and takes the owner's only where one of its cells may ask
// the owner (principle who-asks-can-be-spoken-to): the plan's reviewer, which has run, takes other agents' messages and
// none of the owner's, and the lines that review the code or test it take the owner's at no time. Fails where the owner
// can speak to a line that reviews or tests, or an agent cannot reach the plan's reviewer once it has run.
#[test]
fn a_line_can_receive_only_after_it_joins_the_work_and_the_owner_speaks_only_to_one_that_may_ask() {
    for sim in [support::sim_of(engineer(), support::words()), until("S1").0] {
        assert!(
            receiver(&sim, To::Line("engineer".into())).is_err(),
            "no engineer has begun, even if the item has been released"
        );
    }
    let (sim, _) = until("I1");
    assert_eq!(receiver(&sim, To::Line("engineer".into())), Ok("I1".into()));
    assert_eq!(agents_receiver(&sim, To::Line("engineer".into())), Ok("I1".into()));
    assert_eq!(agents_receiver(&sim, To::Line("plan_reviewer".into())), Ok("P2".into()));
    assert!(agents_receiver(&sim, To::Line("code_reviewer".into())).is_err());
    assert!(agents_receiver(&sim, To::Line("tester".into())).is_err());
    for line in ["plan_reviewer", "code_reviewer", "tester"] {
        assert_eq!(
            receiver(&sim, To::Line(line.into())),
            Err(NoOne::NoneOfTheLine(line.into())),
            "{line}"
        );
    }
}

#[test]
fn owner_words_to_another_line_do_not_enter_the_implementation_round() {
    let (mut sim, implement) = deeply_until("I1");
    tried(&mut sim, &implement);
    let words = "Which details justified the deeper research?";
    let effects = sim.take(Event::Said {
        to: To::Line("deep_researcher".into()),
        words: words.into(),
    });
    for told in tellings(&effects) {
        assert!(
            !told.entry.contains(words),
            "the hook disclosed another line's messages"
        );
        assert!(told.hurry, "the implementation was asked to answer");
    }
    let fresh = sim.enter(&implement, true);
    assert!(
        !fresh.text.contains(words),
        "another line's messages entered a fresh session"
    );
}

#[test]
fn an_unstarted_work_does_not_keep_messages_on_behalf_of_a_future_line() {
    let mut sim = support::sim_of(engineer(), support::words());
    for to in [
        To::Line("engineer".into()),
        To::Cell("R1".into()),
        To::Line("deep_researcher".into()),
    ] {
        let said = Event::Said {
            to,
            words: "Keep the greeting short.".into(),
        };
        let refused = engine::handle(&sim.flow, &mut sim.work, engine::Time(1_000).into(), said);
        assert!(matches!(refused, Err(engine::Refused::NoOneSpokenTo(_))), "{refused:?}");
    }
    assert!(sim.work.records.written.is_empty());
    assert!(sim.work.records.follows.is_empty());
}

// What the owner says to a cell whose line takes owner messages is the owner's message to that line: R1, whose question
// waits, is entered for it, given it under its line's owner messages, replies to the owner with `conversation`, and
// hands in nothing else.
#[test]
fn an_owner_message_to_r1_while_its_question_waits_reaches_it_as_an_owner_message_to_its_line_which_it_replies_to() {
    let (mut sim, round) = until("R1");
    tried(&mut sim, &round);
    let asked = Question::Asked {
        name: "naming".to_string(),
        waits: true,
        recommends: Some(1),
        ask: "Which name does the greeting use?".to_string(),
        options: vec![
            Way {
                does: "The first name".to_string(),
                follows: "Shorter".to_string(),
            },
            Way {
                does: "The full name".to_string(),
                follows: "Longer".to_string(),
            },
        ],
        about: None,
        reasons: Default::default(),
    };
    let came = Came {
        said: Box::new(Said {
            questions: vec![asked],
            ..Said::default()
        }),
        ..Came::default()
    };
    sim.returns(&round, came, 0);
    assert_eq!(sim.round(), None, "the work waits for the answer at R1");
    // The question holds the work at its author. The other line has not run.
    assert_eq!(receiver(&sim, To::Cell("R1".into())), Ok(CellId::from("R1")));
    assert_eq!(receiver(&sim, To::Line("engineer".into())), Ok(CellId::from("R1")));
    let deep = To::Line("deep_researcher".into());
    assert!(receiver(&sim, deep).is_err());
    assert_eq!(
        receiver(&sim, To::Cell("none".into())),
        Err(NoOne::NoSuchCell("none".into()))
    );

    sim.take(Event::Said {
        to: To::Cell("R1".into()),
        words: "Why not the name the item gives?".to_string(),
    });
    let round = sim
        .round()
        .expect("R1 is entered for the owner's message while its question waits");
    assert_eq!(round.cell.as_str(), "R1");
    let entered = sim.enter(&round, sim.begins(&round));
    // The message is a version of the line's owner messages, and, as R1 is given it, names no cell.
    assert_eq!(sim.versions("engineer_owner_messages").len(), 1);
    let words = "Why not the name the item gives?";
    assert_eq!(sim.work.talked.last().map(|m| m.text.as_str()), Some(words));
    assert!(
        entered.text.contains("## `engineer_owner_messages`, version "),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
    assert!(
        entered.text.contains(words),
        "the owner's message is not in R1's message:\n{}",
        test_support::cut(&entered.text, 2_000)
    );
    let given = record_given(&entered.text, "engineer_owner_messages");
    assert!(
        !given.is_empty() && !given.iter().any(|g| names_a_cell(&sim.flow, g)),
        "{given:?}"
    );

    // R1 replies to the owner in the item's conversation, and its return names the message, held to nothing its cell
    // must write while its question waits.
    sim.tries(&round, 1, entered.fills);
    sim.replies(round.run, "The item gives none: the first name it is.");
    let came = Came {
        dealt_with: Some(vec![BlockId::from("engineer_owner_messages")]),
        ..Came::default()
    };
    sim.returns(&round, came, 0);
    let finished = (sim.work.records.finished.iter()).any(|f| f.run == round.run);
    assert!(finished, "the return that names the message is taken");
    let answer = sim.work.talked.last().expect("the reply is in the talk");
    assert_eq!(
        (&answer.who, &answer.to, answer.text.as_str()),
        (
            &work::talk::Who::Line("engineer".into()),
            &work::talk::Who::Owner,
            "The item gives none: the first name it is."
        )
    );
    assert_eq!(sim.round(), None, "the work waits for the answer at R1 again");
}

#[test]
fn an_owner_message_to_a_line_goes_to_its_cell_under_way_and_stays_new_to_it_until_its_round_was_told_it() {
    let (mut sim, round) = until("I1");
    tried(&mut sim, &round);
    assert_eq!(receiver(&sim, To::Line("engineer".into())), Ok(CellId::from("I1")));
    let effects = sim.take(Event::Said {
        to: To::Line("engineer".into()),
        words: "Keep the greeting short.".to_string(),
    });
    let told = (effects.iter()).find_map(|e| match e {
        Effect::Tell { run, telling } => Some((*run, telling.block.clone(), telling.entry.clone())),
        _ => None,
    });
    let (run, block, entry) = told.expect("the round under way is told");
    assert_eq!((run, block.as_str()), (round.run, "engineer_owner_messages"));
    assert_eq!(
        entry,
        "Message 1, from owner to engineer. Reply now with `conversation`. If it asks for work, do it, \
         then report the result.\n\nKeep the greeting short."
    );
    // The round ends without having been told them: its return deals with nothing of them, and I1 is entered again,
    // given them.
    sim.hands_in(
        &round,
        &[
            ("code", "abc", None),
            ("title", "Add the name", None),
            ("evidence", "It shows.", None),
        ],
    );
    let again = sim.round().expect("a round is given");
    assert_eq!(again.cell.as_str(), "I1");
    let entered = sim.enter(&again, sim.begins(&again));
    assert!(
        entered.text.contains("Keep the greeting short."),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
    assert!(
        entered.text.contains("- `engineer_owner_messages`"),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
}

#[test]
fn an_owner_message_a_round_under_way_was_told_is_consumed_by_its_return_after_its_reply() {
    let (mut sim, round) = until("I1");
    tried(&mut sim, &round);
    let effects = sim.take(Event::Said {
        to: To::Line("engineer".into()),
        words: "Keep the greeting short.".to_string(),
    });
    let versions = (effects.into_iter())
        .find_map(|e| match e {
            Effect::Tell { telling, .. } => Some(telling.versions),
            _ => None,
        })
        .expect("the round under way is told");
    sim.take(Event::SaidToRound {
        run: round.run,
        versions,
    });
    // It replies, and deals with everything that ran it, the message put into it among them.
    sim.replies(round.run, "Kept short.");
    let came = Came {
        writes: vec![
            Handed {
                block: BlockId::from("code"),
                content: "abc".to_string(),
                matters: true,
                value: None,
            },
            Handed {
                block: BlockId::from("title"),
                content: "Keep the greeting short".to_string(),
                matters: true,
                value: None,
            },
            Handed {
                block: BlockId::from("evidence"),
                content: "It shows.".to_string(),
                matters: true,
                value: None,
            },
        ],
        ..Came::default()
    };
    sim.returns(&round, came, 0);
    let next = sim.round().expect("a round is given");
    assert_ne!(
        next.cell.as_str(),
        "I1",
        "I1 is not entered again for the owner message it dealt with"
    );
}

// Plan, step 4: an owner's message that asks for work is replied to at once, and the work goes on. Put into the
// implementation's round under way, it is given with the header that asks for a reply now, the work and a report of its
// result; the round replies and asks for a call, which ends its run before the line has done what the message asks; the
// run the call's result begins is given the message as one the line replied to; it reports the result and names the
// message dealt with in a return the engine takes. The owner's conversation holds the reply, then the report. Fails where
// the header asks for no report, where the call's run is not given the message or is given it as one not replied to, or
// where the return that names it is sent back.
#[test]
fn an_owner_message_asking_for_work_is_replied_to_at_once_done_through_a_call_and_reported() {
    use work::talk::Who;
    let (mut sim, round) = until("I1");
    tried(&mut sim, &round);
    let asks = "Rename the greeting to Welcome.";
    let effects = sim.take(Event::Said {
        to: To::Line("engineer".into()),
        words: asks.to_string(),
    });
    let telling = (effects.into_iter())
        .find_map(|e| match e {
            Effect::Tell { telling, .. } => Some(telling),
            _ => None,
        })
        .expect("the round under way is told");
    assert_eq!(
        telling.entry,
        format!(
            "Message 1, from owner to engineer. Reply now with `conversation`. If it asks for work, do \
             it, then report the result.\n\n{asks}"
        )
    );
    sim.take(Event::SaidToRound {
        run: round.run,
        versions: telling.versions,
    });
    sim.replies(round.run, "I will rename it now.");
    let query = engine::Ask::Tool {
        name: "query".to_string(),
        input: "SELECT 1".to_string(),
    };
    sim.returns(&round, Came::asks(vec![query]), 0);
    let call = *sim.calls().last().expect("the call");
    sim.done(call, "1");
    let next = sim.round().expect("the call's result begins the next run");
    assert_eq!((next.cell.as_str(), next.run == round.run), ("I1", false));
    let text = sim.enter(&next, true).text;
    let replied = format!(
        "Message 1, from owner to engineer. You replied; now do what it asks, then report the \
         result.\n\n{asks}"
    );
    assert!(text.contains(&replied), "{}", test_support::cut(&text, 3_000));
    tried(&mut sim, &next);
    sim.replies(next.run, "Renamed: the greeting now says Welcome.");
    let done = vec![
        handed("code", "abc", None),
        handed("title", "Rename the greeting", None),
        handed("evidence", "It shows.", None),
    ];
    sim.returns(&next, Came::works(vec!["engineer_owner_messages".into()], done), 0);
    let after = sim.round().expect("a round is given");
    assert_ne!(
        (after.cell.as_str(), after.run),
        ("I1", next.run),
        "the return that names the message after its report is taken"
    );
    let to_owner: Vec<&str> = (sim.work.talked.iter())
        .filter(|m| m.who == Who::Line("engineer".into()) && m.to == Who::Owner)
        .map(|m| m.text.as_str())
        .collect();
    assert_eq!(
        to_owner,
        ["I will rename it now.", "Renamed: the greeting now says Welcome."]
    );
}

#[test]
fn an_owner_message_to_a_work_that_has_ended_is_refused_and_goes_to_no_cell() {
    let (mut sim, round) = until("I1");
    sim.take(Event::Cancelled { why: None });
    // The work has ended once the round it is being stopped of has come back.
    sim.returns(&round, Came::default(), 0);
    assert_eq!(receiver(&sim, To::Line("engineer".into())), Err(NoOne::Ended));
    let entries = sim.versions("engineer_owner_messages").len();
    let said = Event::Said {
        to: To::Line("engineer".into()),
        words: "Too late.".to_string(),
    };
    let refused = engine::handle(&sim.flow, &mut sim.work, engine::Time(1_000).into(), said);
    assert_eq!(refused, Err(engine::Refused::NoOneSpokenTo(NoOne::Ended)));
    assert_eq!(
        sim.versions("engineer_owner_messages").len(),
        entries,
        "nothing is written"
    );
}

// A compaction alone changes nothing the implementation is given when its tool answers. Compare the messages
// byte for byte, including fresh results, then check that a genuinely new session still gets the tree and plan.
#[test]
fn the_next_round_after_compaction_gets_the_same_input_as_an_ordinary_continuation() {
    let (mut sim, round) = until("I1");
    tried(&mut sim, &round);
    let continued = |mut sim: Sim, compactions| {
        let ask = engine::Ask::Tool {
            name: "query".to_string(),
            input: "SELECT 1".to_string(),
        };
        sim.returns(&round, Came::asks(vec![ask]), compactions);
        let call = *sim.calls().last().expect("the call");
        sim.done(call, "a fresh result");
        let next = sim.round().expect("a round is given");
        assert_eq!(next.cell.as_str(), "I1");
        let entered = sim.enter(&next, sim.begins(&next));
        assert!(entered.text.contains("a fresh result"));
        let anew = sim.enter(&next, true);
        for body in [
            ENTRIES,
            "Greet the user by name.",
            "Greet by name.",
            "Add the name to the greeting.",
            "The greeting names the user.",
        ] {
            assert!(!entered.text.contains(body), "repeated {body}");
            assert!(anew.text.contains(body), "fresh session missing {body}");
        }
        let readings = sim
            .work
            .records
            .started
            .iter()
            .filter(|s| s.cell.as_str() == "R0")
            .count();
        assert_eq!(readings, 1, "the reading of the tree ran again");
        entered.text
    };
    assert_eq!(continued(sim.clone(), 0), continued(sim, 2));
}

// A work that passed the reading of the tree on a flow before the reading handed in the entries, as one under way as
// this flow was installed, holds no version of them: each cell that reads the tree, entered in a session that holds
// nothing, is given the tree as read by none and no entries, and its task has it read the tree as the tree's rules say
// (design document `data-and-context`, 25). Runs in memory in milliseconds, four short works; what it catches is a
// change that leaves such a work without the tree, which no test of a work with entries sees.
#[test]
fn a_work_with_no_entries_has_each_cell_that_reads_the_tree_read_it_for_itself() {
    let mut before = engineer();
    for cell in before.cells.iter_mut().filter(|c| c.id.as_str() == "R0") {
        cell.must_write.clear();
    }
    for (id, deep) in [("R1", false), ("P2", false), ("I1", false), ("D1", true)] {
        let (sim, round) = carried_on(before.clone(), id, deep, Some("c1 t1"));
        let entered = sim.enter(&round, true);
        let text = entered.text.split_whitespace().collect::<Vec<_>>().join(" ");
        assert_eq!(entered.situation.data["tree_entries"], Stands::Unwritten, "{id}");
        assert!(
            !text.contains("## `tree_entries`"),
            "{id}: {}",
            test_support::cut(&text, 2_000)
        );
        assert_eq!(entered.situation.data["tree"], Stands::LacksCompared, "{id}");
        assert!(
            text.contains("this session has read none of it"),
            "{id}: {}",
            test_support::cut(&text, 2_000)
        );
        let reading = "Read the design tree as its rules say, beyond `tree_entries`";
        assert!(text.contains(reading), "{id}: {}", test_support::cut(&text, 2_000));
    }
}

#[test]
fn words_to_an_earlier_cell_tell_the_round_under_way_to_hand_in_what_it_has_without_reading_them() {
    let (mut sim, implement) = deeply_until("I1");
    tried(&mut sim, &implement);
    assert_eq!(agents_receiver(&sim, To::Line("plan_reviewer".into())), Ok("P2".into()));
    assert!(receiver(&sim, To::Line("plan_reviewer".into())).is_err());
    assert!(agents_receiver(&sim, To::Line("code_reviewer".into())).is_err());
    let effects = sim.take(Event::Said {
        to: To::Line("engineer".into()),
        words: "Look at the names too.".to_string(),
    });
    let own = tellings(&effects);
    assert_eq!(own.len(), 1, "the implementation under way is told: {effects:?}");
    assert!(!own[0].hurry, "an owner message to its own line is no hurry");
    // Words to the deep research's line, whose last cell to run asked of the plan's choices, before the implementation,
    // tell the implementation's round to hand in what it has: the round is not stopped.
    assert_eq!(
        receiver(&sim, To::Line("deep_researcher".into())),
        Ok(CellId::from("Q2"))
    );
    let effects = sim.take(Event::Said {
        to: To::Line("deep_researcher".into()),
        words: "Shorter, please.".to_string(),
    });
    assert!(!effects.iter().any(|e| matches!(e, Effect::Stop { .. })), "{effects:?}");
    let hurry = tellings(&effects);
    assert_eq!(hurry.len(), 1, "{effects:?}");
    assert!(hurry[0].hurry);
    assert_eq!(hurry[0].block.as_str(), "deep_researcher_owner_messages");
    assert!(hurry[0].entry.is_empty());
    // The hook acknowledged both the request to hurry and the actual message.
    for versions in [own[0].versions.clone(), hurry[0].versions.clone()] {
        sim.take(Event::SaidToRound {
            run: implement.run,
            versions,
        });
    }
    // It hands in what it has, dealing with none of what ran its round, as it was told to: the owner message to its own line,
    // which it does not answer, stays new to it, and nothing more is asked of it now. The cell of the deep research's
    // line is entered for that line's owner message next.
    let came = Came::works(vec![], vec![handed("code", "abc", None)]);
    sim.returns(&implement, came, 0);
    let finished = (sim.work.records.finished.iter()).any(|f| f.run == implement.run);
    assert!(finished, "the implementation's hand-in is taken, not sent back");
    let rethought = sim.round().expect("a round is given");
    assert_eq!(rethought.cell.as_str(), "Q2");
    // Each acknowledgment names the version that prompted it. Only the second line received the body.
    let put_in = (sim.work.records.put_in.iter())
        .filter(|p| p.run == implement.run)
        .map(|p| p.block.as_str())
        .collect::<Vec<_>>();
    assert!(
        put_in.contains(&"deep_researcher_owner_messages") && put_in.contains(&"engineer_owner_messages"),
        "{put_in:?}"
    );
    // Each line's owner messages hold what was said to it.
    let owner_messages = |line: &str| sim.versions(&format!("{line}_owner_messages")).len();
    assert_eq!((owner_messages("engineer"), owner_messages("deep_researcher")), (1, 1));
}

/// What the effects tell the rounds under way, each telling as the engine gives it.
fn tellings(effects: &[Effect]) -> Vec<&engine::spoken::Telling> {
    (effects.iter())
        .filter_map(|e| match e {
            Effect::Tell { telling, .. } => Some(&**telling),
            _ => None,
        })
        .collect()
}

// A cell is told how to write a block, in the words of the block's own file, after the list of what it returns, only
// where the block is among its outputs: the research, which may ask the owner, is told how to write its questions; the
// code review, which cannot ask a question, is not.
#[test]
fn a_cell_is_told_how_to_write_a_block_only_where_it_writes_it() {
    let (sim, research) = until("R1");
    let declared = &sim.flow.blocks[&BlockId::from("r1_questions")];
    let questions = declared.words.clone().expect("the block's file says how it is written");
    let entered = sim.enter(&research, sim.begins(&research));
    assert!(
        entered.text.contains(questions.trim()),
        "{questions} is not in:\n{}",
        test_support::cut(&entered.text, 2_000)
    );
    let (sim, review) = until("T1");
    let entered = sim.enter(&review, sim.begins(&review));
    assert!(
        !entered.text.contains(questions.trim()),
        "{questions} is in:\n{}",
        test_support::cut(&entered.text, 2_000)
    );
}

/// The question the research asks and waits for in these tests: which name the greeting uses, recommending the first.
fn naming() -> Question {
    Question::Asked {
        name: "naming".to_string(),
        waits: true,
        recommends: Some(1),
        ask: "Which name does the greeting use?".to_string(),
        options: vec![
            Way {
                does: "The first name".to_string(),
                follows: "Shorter".to_string(),
            },
            Way {
                does: "The full name".to_string(),
                follows: "Longer".to_string(),
            },
        ],
        about: None,
        reasons: Default::default(),
    }
}

// Each question a cell asks and each answer of the owner's is a version of the cell's own questions, which the engine
// writes; the question runs no cell, and the answer runs the cells that watch them; and every agent cell is given every
// cell's questions whole, so that it reads the work's questions and an answer comes with its question.
#[test]
fn each_question_and_each_answer_is_a_version_of_the_asking_cell_s_questions_given_whole_to_every_agent() {
    let (mut sim, round) = until("R1");
    tried(&mut sim, &round);
    let came = Came {
        said: Box::new(Said {
            questions: vec![naming()],
            ..Said::default()
        }),
        ..Came::default()
    };
    sim.returns(&round, came, 0);
    let entries = sim.versions("r1_questions");
    assert_eq!(entries.len(), 1, "the question is a version");
    let question = sim.content("r1_questions", entries[0]).to_string();
    // The first version of the cell's questions, told by its number among them, whatever the work recorded before it.
    let head = "`naming`, version 1, asked: Which name does the greeting use?";
    assert!(question.starts_with(head), "{question}");
    for part in [
        "option 1, The first name: Shorter",
        "option 2, The full name: Longer",
        "Recommended: option 1.",
        "The work waits for the answer.",
    ] {
        assert!(question.contains(part), "{part} is not in {question}");
    }
    assert_eq!(
        sim.round(),
        None,
        "the work waits for the answer at R1, the question running no cell"
    );

    sim.acting(work::Actor::Architect {
        project: "wf-agents".to_string(),
        work: 1,
        run: decide::RunId(1),
        call: HaltId(1),
    });
    sim.take(Event::Answer {
        question: "naming".to_string(),
        version: 1,
        option: 2,
        why: None,
    });
    let entries = sim.versions("r1_questions");
    assert_eq!(entries.len(), 2, "the answer is a version");
    let answer = sim.content("r1_questions", entries[1]).to_string();
    assert_eq!(
        answer,
        "`naming`, version 1, answered:\n- option 2, The full name: Longer"
    );
    // The answer is the one version of any cell's questions that changes their meaning, which runs the cell that asked.
    let answered: Vec<&str> = (sim.work.records.written.iter())
        .filter(|w| w.matters && w.block.as_str().ends_with("_questions"))
        .map(|w| w.block.as_str())
        .collect();
    assert_eq!(answered, ["r1_questions"]);
    let round = sim.round().expect("R1 is entered for the answer");
    assert_eq!(round.cell.as_str(), "R1");
    let given_with_its_question = |text: &str| {
        let (q, a) = (text.find(question.as_str()), text.find(answer.as_str()));
        q.is_some() && a.is_some() && q < a
    };
    let entered = sim.enter(&round, sim.begins(&round));
    assert!(
        given_with_its_question(&entered.text),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
    let architect = support::beside().given.by_architect.replace("{project}", "wf-agents");
    assert!(
        entered.text.contains(&architect),
        "the answer's heading names who answered: {}",
        test_support::cut(&entered.text, 2_000)
    );
    sim.tries(&round, 1, entered.fills);
    sim.hands_in(
        &round,
        &[
            ("deep_needed", "", Some("no")),
            ("plan_owner", "Greet by the full name.", None),
            ("plan_agent", "Add the full name to the greeting.", None),
            ("acceptance", "The greeting names the user in full.", None),
        ],
    );
    // The code review, of a line of its own, is given every cell's questions too: it reads the question, and the answer
    // with it.
    let round = loop {
        let round = sim.round().expect("a round is given");
        let blocks: &[(&str, &str, Option<&str>)] = match round.cell.as_str() {
            "T1" => break round,
            "R2" | "Q1" => &[],
            "P1" => &[("plan_ok", "", Some("yes"))],
            "P2" => &[("tree_ok", "", Some("yes"))],
            "I1" => &[
                ("code", "abc", None),
                ("title", "Add the name", None),
                ("evidence", "It shows.", None),
            ],
            "I2" => &[],
            other => panic!(
                "{other} comes between: only the plan's looks, its choices, the implementation and the look at whether the work merges do"
            ),
        };
        tried(&mut sim, &round);
        sim.hands_in(&round, blocks);
    };
    let entered = sim.enter(&round, sim.begins(&round));
    assert!(
        given_with_its_question(&entered.text),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
}

// An answer given with a reason carries it in the version, after the option, as why it was taken; a blank reason is
// none. Fails where the reason is left out, or where a blank one is carried.
#[test]
fn an_answer_carries_the_reason_of_whoever_answered() {
    for (why, added) in [
        (Some("It reads better."), "\nWhy: It reads better."),
        (Some("  "), ""),
        (None, ""),
    ] {
        let (mut sim, round) = until("R1");
        tried(&mut sim, &round);
        let came = Came {
            said: Box::new(Said {
                questions: vec![naming()],
                ..Said::default()
            }),
            ..Came::default()
        };
        sim.returns(&round, came, 0);
        sim.take(Event::Answer {
            question: "naming".to_string(),
            version: 1,
            option: 2,
            why: why.map(str::to_string),
        });
        let at = *sim.versions("r1_questions").last().expect("the answer is a version");
        let expected = format!("`naming`, version 1, answered:\n- option 2, The full name: Longer{added}");
        assert_eq!(&*sim.content("r1_questions", at), expected.as_str(), "{why:?}");
    }
}

/// Who may have written what a person does: each, with how a round is told the heading of a version it wrote, as the
/// repository's words say it; the last none, where the work kept no one.
fn writers() -> Vec<(Option<work::Actor>, String)> {
    let given = &support::beside().given;
    let architect = work::Actor::Architect {
        project: "wf-agents".to_string(),
        work: 1,
        run: decide::RunId(1),
        call: HaltId(1),
    };
    let session = |name: &str| work::Actor::Session(name.to_string());
    vec![
        (Some(work::Actor::Owner), given.by_owner.clone()),
        (Some(architect), given.by_architect.replace("{project}", "wf-agents")),
        (
            Some(session("architect")),
            given.by_session.replace("{name}", "architect"),
        ),
        (
            Some(session("assistant")),
            given.by_session.replace("{name}", "assistant"),
        ),
        (None, given.by_unknown.clone()),
    ]
}

/// The version of the block written at this place, as the tool `version` gives it.
fn version_given(sim: &Sim, block: &str, at: Seq) -> String {
    context::given_version(&sim.flow, &sim.words, &sim.work, &BlockId::from(block), at).expect("the version is given")
}

// A version of an answer is told as written by whom the work kept for the answer: the owner, the architect, a session
// by its name, or, where the work kept none, no one it knows. Fails where an answer is always told as the owner's, or
// a session named `architect` is told as the architect.
#[test]
fn an_answer_is_told_as_written_by_who_the_work_kept_for_it() {
    for (actor, by) in writers() {
        let (mut sim, round) = until("R1");
        tried(&mut sim, &round);
        let came = Came {
            said: Box::new(Said {
                questions: vec![naming()],
                ..Said::default()
            }),
            ..Came::default()
        };
        sim.returns(&round, came, 0);
        if let Some(actor) = &actor {
            sim.acting(actor.clone());
        }
        sim.take(Event::Answer {
            question: "naming".to_string(),
            version: 1,
            option: 2,
            why: None,
        });
        if actor.is_none() {
            sim.work.acted = Default::default();
        }
        let at = *sim.versions("r1_questions").last().expect("the answer is a version");
        let shown = version_given(&sim, "r1_questions", at);
        let heading = format!("## `r1_questions`, version 2{by}\n");
        assert!(shown.starts_with(&heading), "{actor:?}: {shown}");
    }
}

// A version of a line's owner messages names no writer in its heading, whoever the work kept as having said it: the
// message itself names its sender, as the item's conversation keeps it. Fails where the heading names the person the
// work kept, or the message loses its sender.
#[test]
fn an_owner_message_to_a_line_names_its_sender_in_the_message_and_no_writer_in_its_heading() {
    for (actor, _) in writers() {
        let (mut sim, round) = until("R1");
        tried(&mut sim, &round);
        let came = Came {
            said: Box::new(Said {
                questions: vec![naming()],
                ..Said::default()
            }),
            ..Came::default()
        };
        sim.returns(&round, came, 0);
        if let Some(actor) = &actor {
            sim.acting(actor.clone());
        }
        sim.take(Event::Said {
            to: To::Cell("R1".into()),
            words: "Why not the name the item gives?".to_string(),
        });
        if actor.is_none() {
            sim.work.acted = Default::default();
        }
        let block = "engineer_owner_messages";
        let at = *sim.versions(block).last().expect("the message is a version");
        let shown = version_given(&sim, block, at);
        let heading = format!("## `{block}`, version 1\n");
        assert!(shown.starts_with(&heading), "{actor:?}: {shown}");
        assert!(
            shown.contains("Message 1, from owner to engineer. Reply now"),
            "{actor:?}: {shown}"
        );
    }
}

// A reply to the owner is the line's message to the owner, which replaces none before it: a cell that replies while
// the owner speaks to a line after it has its return taken and not sent back.
#[test]
fn a_reply_sent_while_another_line_was_spoken_to_in_its_round_is_taken() {
    let (mut sim, implement) = deeply_until("I1");
    tried(&mut sim, &implement);
    // An owner message to the deep research's line tells the implementation to hand in what it has, and the line's last cell
    // to run, which asked of the plan's choices, is entered for it once it has.
    let effects = sim.take(Event::Said {
        to: To::Line("deep_researcher".into()),
        words: "Shorter, please.".to_string(),
    });
    let versions = tellings(&effects)
        .first()
        .map(|t| t.versions.clone())
        .expect("the round is told");
    sim.take(Event::SaidToRound {
        run: implement.run,
        versions,
    });
    sim.hands_in(
        &implement,
        &[
            ("code", "abc", None),
            ("title", "Add the name", None),
            ("evidence", "It shows.", None),
        ],
    );
    let rethought = sim.round().expect("a round is given");
    assert_eq!(rethought.cell.as_str(), "Q2");
    tried(&mut sim, &rethought);
    // While it runs, the owner speaks to the implementation, after it: no round of it is under way to be told.
    assert_eq!(receiver(&sim, To::Line("engineer".into())), Ok(CellId::from("I1")));
    let effects = sim.take(Event::Said {
        to: To::Line("engineer".into()),
        words: "And the names.".to_string(),
    });
    assert!(
        !effects
            .iter()
            .any(|e| matches!(e, Effect::Stop { run } if *run == rethought.run))
    );
    sim.replies(rethought.run, "Shorter it is.");
    let came = Came {
        dealt_with: Some(vec![BlockId::from("deep_researcher_owner_messages")]),
        ..Came::default()
    };
    sim.returns(&rethought, came, 0);
    let finished = (sim.work.records.finished.iter()).any(|f| f.run == rethought.run);
    assert!(finished, "the return is taken, not sent back");
    let answer = sim.work.talked.last().expect("the reply is in the talk");
    assert_eq!(
        (&answer.who, &answer.to, answer.text.as_str()),
        (
            &work::talk::Who::Line("deep_researcher".into()),
            &work::talk::Who::Owner,
            "Shorter it is."
        )
    );
}

// What the owner reads is written in the owner's language: a cell whose list of what it returns has a block the owner
// reads is told so once, with the list; a cell whose list has none, as the reading of the tree, whose entries the owner
// does not read, is not told it.
#[test]
fn a_cell_that_returns_what_the_owner_reads_is_told_its_language_once_with_the_list() {
    let (sim, reading) = until("R0");
    let told = sim.words.returns.outputs.owner_reads.trim().to_string();
    let entered = sim.enter(&reading, sim.begins(&reading));
    assert!(
        !entered.text.contains(&told),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
    let (sim, research) = until("R1");
    let entered = sim.enter(&research, sim.begins(&research));
    assert_eq!(entered.text.matches(&told).count(), 1, "{}", entered.text);
    let list = entered.text.find("## What this cell returns").expect("the list");
    assert!(
        entered.text[list..].contains(&told),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
}

// The engine's words stand around the option's own words and put no stop of its own after them: an option written in
// the owner's language, which ends in its own full stop, is not followed by a second.
#[test]
fn an_answer_to_an_option_written_with_a_full_stop_of_its_own_is_not_given_a_second() {
    let (mut sim, round) = until("R1");
    tried(&mut sim, &round);
    let way = |does: &str, follows: &str| Way {
        does: does.to_string(),
        follows: follows.to_string(),
    };
    let question = Question::Asked {
        name: "naming".to_string(),
        waits: true,
        recommends: Some(1),
        ask: "\u{7528}\u{54ea}\u{4e2a}\u{540d}\u{5b57}\u{ff1f}".to_string(),
        options: vec![
            way("\u{5b8c}\u{6574}\u{540d}\u{5b57}", "\u{66f4}\u{957f}\u{3002}"),
            way("\u{7b80}\u{79f0}", "\u{66f4}\u{77ed}\u{3002}"),
        ],
        about: None,
        reasons: Default::default(),
    };
    let came = Came {
        said: Box::new(Said {
            questions: vec![question],
            ..Said::default()
        }),
        ..Came::default()
    };
    sim.returns(&round, came, 0);
    sim.take(Event::Answer {
        question: "naming".to_string(),
        version: 1,
        option: 1,
        why: None,
    });
    let entries = sim.versions("r1_questions");
    let answer = sim.content("r1_questions", entries[1]).to_string();
    assert_eq!(
        answer,
        "`naming`, version 1, answered:\n- option 1, \u{5b8c}\u{6574}\u{540d}\u{5b57}: \u{66f4}\u{957f}\u{3002}"
    );
}

// What a block marked "hand it in every time" is is told in the rules of what the return holds, of a cell that has
// one, once, after the list of its blocks, which marks it; the cell that may ask is told with its blocks what that
// means for a return that asks a question it waits for; a cell with no such block is told none of it, nor is a cell
// that asks nothing told of questions. What a message alone excuses is told by the round a message alone runs, block
// by block, and by no cell's blocks.
#[test]
fn what_a_marked_block_is_is_told_only_to_a_cell_that_has_one_and_what_it_means_for_a_question_only_to_one_that_asks() {
    let every_time = |sim: &Sim| sim.words.returns.hands_in.every_time_after.trim().to_string();
    let mark = "hand it in every time";
    // The engineer's flow has no cell that asks and also has such a block; the study's research is one.
    let (sim, research) = carried_on(support::defined("study"), "R1", false, None);
    let entered = sim.enter(&research, sim.begins(&research));
    let said = every_time(&sim);
    assert_eq!(entered.text.matches(&said).count(), 1, "{}", entered.text);
    let at = |part: &str| {
        entered
            .text
            .find(part)
            .unwrap_or_else(|| panic!("{part} is not in {}", test_support::cut(&entered.text, 2_000)))
    };
    let (list, asks, rules, every) = (
        at("## What this cell returns"),
        at("`r1_questions`: what you ask"),
        at(HOLDS),
        at(&said),
    );
    assert!(
        list < asks && asks < rules && rules < every,
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
    let leave_out = "A return with a question you wait for may leave out the blocks marked";
    assert_eq!(
        entered.text.matches(leave_out).count(),
        1,
        "{leave_out}: {}",
        entered.text
    );
    let (sim, build) = until("I1");
    let entered = sim.enter(&build, sim.begins(&build));
    assert!(
        !entered.text.contains(mark),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
    assert!(
        !entered.text.contains(&every_time(&sim)),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
    assert!(
        entered.text.contains("`i1_questions`: what you ask"),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
    let (sim, review) = until("T1");
    let entered = sim.enter(&review, sim.begins(&review));
    assert_eq!(entered.text.matches(&every_time(&sim)).count(), 1, "{}", entered.text);
    assert!(
        !entered
            .text
            .contains("A return with a question you wait for may leave out the blocks marked"),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
}

/// The heading of the rules of what a return holds, as the files beside the flows write it.
const HOLDS: &str = "## What this return holds";

/// The rules of what its return holds that the round is told, each line as sent; none where it is told none.
fn holds(entered: &context::Entered) -> Option<Vec<String>> {
    let part = entered
        .sent
        .iter()
        .find(|s| s.part == flow::agents::Part::HandsIn.name())?;
    let text = context::text::as_written(&part.pieces);
    assert!(text.starts_with(HOLDS), "{}", test_support::cut(&text, 2_000));
    Some(
        text.lines()
            .filter(|l| l.starts_with("- "))
            .map(str::to_string)
            .collect(),
    )
}

/// R1's lines of what its return holds, in the words beside the flows.
const R1_HOLDS: [&str; 1] = [
    "- With `deep_needed` `yes`, the return holds nothing but `found`, `better_found`, `plan_review`, `tree_review`, `plan_doubts`.",
];

/// P1's lines of what its return holds, in the words beside the flows.
const P1_HOLDS: [&str; 2] = [
    "- `plan_ok` (hand it in every time): in this return, changed or not.",
    "- With `plan_ok` `no`, your points go in `plan_review`.",
];

// The rules of which blocks a return holds are told every round, though the session holds the cell's blocks and task
// already: R1, entered again for the design review's points in the session of its first round, is told what `yes` stands
// with, and no block it hands in every time, having none; the review, entered again for the research's answer, that it
// hands `plan_ok` in every time and where its points go when it fails, and nothing of a pass, which the check reads
// nothing of.
#[test]
fn a_cell_entered_again_in_a_session_that_holds_its_blocks_is_told_the_rules_of_its_return() {
    let (mut sim, review) = until("P1");
    tried(&mut sim, &review);
    sim.hands_in(
        &review,
        &[
            ("plan_ok", "", Some("no")),
            ("plan_review", "1. Say where the name comes from.", None),
        ],
    );
    let research = sim.round().expect("the research is entered for the points");
    assert_eq!(research.cell.as_str(), "R1");
    assert!(!sim.begins(&research), "the research's session goes on");
    let entered = sim.enter(&research, false);
    assert!(
        entered.situation.holds.iter().any(|h| h == "outputs"),
        "{}",
        test_support::short(&entered.situation)
    );
    assert_eq!(
        holds(&entered),
        Some(R1_HOLDS.map(String::from).to_vec()),
        "{}",
        entered.text
    );
    // The rules come before what ran the round.
    let rules = entered.text.find(HOLDS).expect("the rules are told");
    let why = entered.text.find("## Why you are run").expect("what ran it is told");
    assert!(rules < why, "{}", test_support::cut(&entered.text, 2_000));
    sim.tries(&research, 1, entered.fills);
    sim.hands_in(
        &research,
        &[
            ("deep_needed", "", Some("no")),
            ("plan_agent", "Add the name, from the item, to the greeting.", None),
            ("plan_review", "1. Changed: the name comes from the item.", None),
        ],
    );
    let again = loop {
        let round = sim.round().expect("a round is given");
        match round.cell.as_str() {
            "P1" => break round,
            "R2" | "D2" => {
                tried(&mut sim, &round);
                sim.hands_in(&round, &[]);
            }
            "P2" => {
                tried(&mut sim, &round);
                sim.hands_in(&round, &[("tree_ok", "", Some("yes"))]);
            }
            other => panic!("{other} is entered before the review again"),
        }
    };
    assert!(!sim.begins(&again), "the review's session goes on");
    let entered = sim.enter(&again, false);
    assert_eq!(
        holds(&entered),
        Some(P1_HOLDS.map(String::from).to_vec()),
        "{}",
        entered.text
    );
}

// A cell its returns are held to no rule of is told none (the implementation); nor is a round that completes a return
// sent back, which gives only what the reasons list: R1, which handed in nothing, is told that, and not the rules. A round told to give its return whole again, as it asked for calls, is told them.
#[test]
fn a_cell_held_to_no_rule_and_a_round_that_completes_a_return_sent_back_are_told_none() {
    let (sim, build) = until("I1");
    let entered = sim.enter(&build, sim.begins(&build));
    assert_eq!(holds(&entered), None, "{}", entered.text);
    assert!(
        !entered.text.contains(HOLDS),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );

    let (mut sim, research) = until("R1");
    tried(&mut sim, &research);
    sim.returns(&research, Came::hands_in(Vec::new()), 0);
    let again = sim.round().expect("the research is entered again");
    assert_eq!((again.cell.as_str(), again.run), ("R1", research.run));
    let entered = sim.enter(&again, sim.begins(&again));
    assert!(
        entered.situation.completes,
        "{}",
        test_support::short(&entered.situation)
    );
    assert!(
        entered.text.contains("none of these blocks holds anything yet:"),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
    assert_eq!(holds(&entered), None, "{}", entered.text);

    let (mut sim, research) = until("R1");
    tried(&mut sim, &research);
    let asks = engine::Ask::Tool {
        name: "query".to_string(),
        input: "{}".to_string(),
    };
    let mut came = Came::asks(vec![asks]);
    came.found = vec![decide::run::Unmet::NotATool {
        name: "query".to_string(),
    }];
    sim.returns(&research, came, 0);
    let again = sim.round().expect("the research is entered again");
    let entered = sim.enter(&again, sim.begins(&again));
    assert!(
        entered.situation.whole && !entered.situation.completes,
        "{}",
        test_support::short(&entered.situation)
    );
    assert_eq!(
        holds(&entered),
        Some(R1_HOLDS.map(String::from).to_vec()),
        "{}",
        entered.text
    );
}

// A round whose cell still waits, entered for the owner's words, is held to no block its cell hands in every time and
// to no verdict, and is told neither: the research, which asked for the tests and is spoken to before their results, or
// whose question waits, is still told what `yes` stands with, which the check holds every return to.
#[test]
fn a_round_whose_cell_waits_is_told_no_block_it_hands_in_every_time_and_no_verdict() {
    let (mut sim, research) = until("R1");
    tried(&mut sim, &research);
    let tests = engine::Ask::Tool {
        name: "run_tests".to_string(),
        input: "{}".to_string(),
    };
    sim.returns(&research, Came::asks(vec![tests]), 0);
    assert_eq!(sim.round(), None, "the research waits for its call");
    sim.take(Event::Said {
        to: To::Cell("R1".into()),
        words: "Is the greeting tested?".to_string(),
    });
    let round = sim
        .round()
        .expect("the research is entered for the owner's words while its call is made");
    assert_eq!(round.cell.as_str(), "R1");
    let entered = sim.enter(&round, sim.begins(&round));
    assert!(entered.situation.waits, "{}", test_support::short(&entered.situation));
    assert_eq!(
        holds(&entered),
        Some(R1_HOLDS.map(String::from).to_vec()),
        "{}",
        entered.text
    );

    let beside = support::words();
    let settings = flow::system::Settings::default();
    let review = (sim.flow.cells.iter())
        .find(|c| c.id.as_str() == "P1")
        .expect("the design review");
    let told = |waits: bool| {
        let situation = context::Situation {
            waits,
            ..context::Situation::default()
        };
        let sent = context::message(
            &sim.flow,
            &beside,
            review,
            &situation,
            context::Values::Slots(&settings),
        );
        let part = sent.iter().find(|s| s.part == flow::agents::Part::HandsIn.name());
        part.map(|p| context::text::as_written(&p.pieces))
    };
    assert_eq!(told(true), None);
    assert!(told(false).is_some_and(|text| text.contains(P1_HOLDS[1])));

    let (mut sim, research) = until("R1");
    tried(&mut sim, &research);
    let came = Came {
        said: Box::new(Said {
            questions: vec![naming()],
            ..Said::default()
        }),
        ..Came::default()
    };
    sim.returns(&research, came, 0);
    assert_eq!(sim.round(), None, "the work waits for the answer at R1");
    sim.take(Event::Said {
        to: To::Cell("R1".into()),
        words: "Why not the name the item gives?".to_string(),
    });
    let round = sim
        .round()
        .expect("R1 is entered for the owner's words while its question waits");
    let entered = sim.enter(&round, sim.begins(&round));
    assert!(entered.situation.waits, "{}", test_support::short(&entered.situation));
    assert_eq!(
        holds(&entered),
        Some(R1_HOLDS.map(String::from).to_vec()),
        "{}",
        entered.text
    );
}

// The page shows the rules of what a cell's return holds, every one, from `return.toml`, for a cell held to any, and no
// such part for a cell held to none.
#[test]
fn the_page_shows_the_rules_of_a_return_for_a_cell_held_to_any() {
    let beside = support::words();
    let flow = engineer();
    let of = |id: &str| {
        let cell = (flow.cells.iter()).find(|c| c.id.as_str() == id).expect("the cell");
        let defined = context::defined(&flow, &beside, cell);
        (defined.iter())
            .find(|d| d.part == flow::agents::Part::HandsIn)
            .map(|d| context::text::as_written(&d.pieces))
    };
    let lines =
        |text: String| -> Vec<String> { text.lines().filter(|l| l.starts_with("- ")).map(String::from).collect() };
    assert_eq!(of("R1").map(lines), Some(R1_HOLDS.map(String::from).to_vec()));
    assert_eq!(of("P1").map(lines), Some(P1_HOLDS.map(String::from).to_vec()));
    assert_eq!(of("I1"), None);
}

// A value of a choice that stands with nothing beside it (`with_nothing_but` naming no block) is told so, in the words
// of `alone`: no flow beside the engine's has one, so the engineer's flow is compiled with `deep_needed` at `yes`
// standing with nothing, and R1 is told that line in place of the list of allowed blocks.
#[test]
fn a_value_that_stands_with_nothing_beside_it_is_told_so() {
    let beside = support::words();
    let mut source = flow::read(&root().join("engineer")).expect("the engineer's flow is read");
    let file = (source.files.get_mut("blocks/plan/deep_needed.toml")).expect("the choice's own file");
    let declared = file
        .lines()
        .find(|line| line.starts_with("with_nothing_but = "))
        .expect("the choice declares what may be handed in beside it");
    *file = file.replace(declared, "with_nothing_but = { yes = [] }");
    let flow = support::compiled_as("engineer", &source);
    let (place, research) = (flow.cells.iter().enumerate())
        .find(|(_, c)| c.id.as_str() == "R1")
        .expect("the research");
    let rules = flow.return_rules(place);
    assert_eq!(
        rules.nothing_but[&BlockId::from("deep_needed")]["yes"],
        Vec::<BlockId>::new()
    );
    let settings = flow::system::Settings::default();
    let plain = context::Situation::default();
    let sent = context::message(&flow, &beside, research, &plain, context::Values::Slots(&settings));
    let part = (sent.iter().find(|s| s.part == flow::agents::Part::HandsIn.name())).expect("the rules are told");
    let text = context::text::as_written(&part.pieces);
    let lines: Vec<&str> = text.lines().filter(|l| l.starts_with("- ")).collect();
    assert_eq!(
        lines,
        ["- With `deep_needed` `yes`, the return holds nothing else."],
        "{}",
        text
    );
}

// What every round of every cell of every flow beside the engine's is told of what its return holds is the list the
// engine checks its return by, rule for rule ([`flow::Compiled::return_rules`]): a line for each block the cell must
// hand in every time, for each value of a choice that stands with nothing but some blocks, and for each verdict, and
// no other line.
#[test]
fn every_cell_of_every_flow_is_told_exactly_the_rules_its_return_is_checked_by() {
    let beside = support::words();
    let settings = flow::system::Settings::default();
    let flows = support::flows();
    assert!(
        flows.len() >= 3,
        "the flows: {:?}",
        flows.iter().map(|f| &f.name).collect::<Vec<_>>()
    );
    let mut told = 0;
    for flow in &flows {
        for (place, cell) in flow.cells.iter().enumerate() {
            if cell.kind != flow::Kind::Agent {
                continue;
            }
            let rules = flow.return_rules(place);
            let sent = context::message(
                flow,
                &beside,
                cell,
                &context::Situation::default(),
                context::Values::Slots(&settings),
            );
            let part = sent.iter().find(|s| s.part == flow::agents::Part::HandsIn.name());
            let text = part.map(|p| context::text::as_written(&p.pieces)).unwrap_or_default();
            let lines: Vec<&str> = text.lines().filter(|l| l.starts_with("- ")).collect();
            let at = format!("{} {}:\n{text}", flow.name, cell.id.as_str());
            let mut wanted = 0;
            for block in &rules.must_write {
                wanted += 1;
                let line = format!("`{block}` (hand it in every time)", block = block.as_str());
                assert_eq!(lines.iter().filter(|l| l.contains(&line)).count(), 1, "{line}, {at}");
            }
            for (block, values) in &rules.nothing_but {
                for (value, only) in values {
                    wanted += 1;
                    let line = format!("With `{}` `{value}`, the return holds nothing", block.as_str());
                    let named = |l: &&&str| only.iter().all(|o| l.contains(&format!("`{}`", o.as_str())));
                    let found = lines.iter().filter(|l| l.contains(&line)).filter(named).count();
                    assert_eq!(found, 1, "{line}, {at}");
                }
            }
            for (block, verdict) in &rules.verdicts {
                wanted += 1;
                let line = format!(
                    "With `{}` `{}`, your points go in `{}`.",
                    block.as_str(),
                    verdict.fails,
                    verdict.dialogue.as_str()
                );
                assert_eq!(
                    lines.iter().filter(|l| **l == format!("- {line}")).count(),
                    1,
                    "{line}, {at}"
                );
            }
            assert_eq!(lines.len(), wanted, "{at}");
            assert_eq!(part.is_some(), !rules.is_empty(), "{at}");
            told += usize::from(part.is_some());
        }
    }
    assert!(told > 0, "no cell is told any rule");
}

/// A block as a return hands it in, mattering, with its value where it is a choice.
fn handed(block: &str, content: &str, value: Option<&str>) -> Handed {
    Handed {
        block: BlockId::from(block),
        content: content.to_string(),
        matters: true,
        value: value.map(str::to_string),
    }
}

/// The round given next, of this cell, carried out: it fills what its message fills, and hands in these blocks.
fn next(sim: &mut Sim, cell: &str, blocks: &[(&str, &str, Option<&str>)]) {
    let round = sim.round().expect("a round is given");
    assert_eq!(
        round.cell.as_str(),
        cell,
        "the walk runs {} where {cell} was expected",
        round.cell
    );
    tried(sim, &round);
    sim.hands_in(&round, blocks);
}

/// The owner speaks to the research, which replies to the owner and changes the plan as the message asks. A round
/// under way of a cell after the research is told to hand in what it has, and hands in nothing, so that the research
/// runs.
fn the_plan_changed_by_the_owner_s_message(sim: &mut Sim, words: &str, plan: &str) {
    let effects = sim.take(Event::Said {
        to: To::Cell("R1".into()),
        words: words.to_string(),
    });
    if let Some(under_way) = sim.round()
        && under_way.cell.as_str() != "R1"
    {
        let told = tellings(&effects);
        let hurry = (told.iter().find(|t| t.hurry)).expect("the round under way is told to hand in what it has");
        tried(sim, &under_way);
        sim.take(Event::SaidToRound {
            run: under_way.run,
            versions: hurry.versions.clone(),
        });
        sim.hands_in(&under_way, &[]);
    }
    let round = sim.round().expect("a round is given");
    assert_eq!(round.cell.as_str(), "R1", "the owner's message runs the research");
    tried(sim, &round);
    sim.replies(round.run, "Changed as you say.");
    sim.hands_in(&round, &[("deep_needed", "", Some("no")), ("plan_agent", plan, None)]);
}

// The owner's ruling in the design review's place (design document `data-and-context`, 39). The review fails the plan
// with points A and B, and the owner writes its verdict at yes before the research has taken them; the plan changes
// since, by the owner's message to the research once the work goes on, and the review fails again with A' and C. The points the review
// wrote before the ruling are new to no cell from then on, in the walk, in the points a round is told and in what the
// context manager tells a round is new to it alike (5, 11): the research, which writes the plan and answers in the
// dialogue, owes a word for A' and C alone, and is told the dialogue is new to it since the points the owner ruled on,
// the version the cause recorded for the run names alike, and that the version holding A' and C is the one that
// changed the dialogue's meaning.
// The research answers, the review fails a third time with D, the owner rules again, and the review fails a fourth time
// with E on a plan changed since: the second ruling marks the points before it, D among them, and neither E nor the
// research's answer, and the research is told the dialogue is new since D and that E is the one version that changed
// its meaning.
//
// Every check is made, and each that fails is said, in one run. A round told the dialogue is new since the version its
// cell last consumed or wrote, none at first and its own answer later, would be told the points the owner ruled on, A
// and B and then D, as new to it, which 39 says they are to no cell, or would name the research's own answer as a
// version that changed the meaning.
#[test]
fn points_the_owner_ruled_on_are_new_to_no_cell_in_the_walk_in_the_points_told_and_in_the_context_alike() {
    let (mut sim, review) = until("P1");
    let dialogue = BlockId::from("plan_review");
    let mut failures: Vec<String> = Vec::new();
    // The engine pauses the work while the review judges, as after a fault, so that its points run nothing before the
    // owner rules.
    tried(&mut sim, &review);
    sim.take(Event::Paused {
        by: Pauser::Engine,
        why: None,
        waits_for: Vec::new(),
        batch: None,
    });
    let points = [
        ("plan_ok", "", Some("no")),
        ("plan_review", "A: the name. B: the hello.", None),
    ];
    sim.hands_in(&review, &points);
    let a_and_b = Seq(sim.version("plan_review"));
    sim.wrote("plan_ok", "", Some("yes"), Outsider::Person);
    let new_to = |sim: &Sim, cell: &str| decide::new_to(&sim.flow.flow, &sim.work.records, &CellId::from(cell));
    if !new_to(&sim, "R1").is_empty() {
        failures.push(format!(
            "the walk: points the owner ruled on run the research: {:?}",
            new_to(&sim, "R1")
        ));
    }
    sim.take(Event::Resumed);
    the_plan_changed_by_the_owner_s_message(&mut sim, "Greet by the first name.", "Add the first name.");
    next(
        &mut sim,
        "P1",
        &[
            ("plan_ok", "", Some("no")),
            ("plan_review", "A': the first name. C: warmly.", None),
        ],
    );
    let a_and_c = Seq(sim.version("plan_review"));
    // What the walk, the round and the context manager each take as new to the research, which runs next: `since` is the
    // version of the dialogue it last worked from, and `new` the one version of it that is new.
    let check = |sim: &Sim, failures: &mut Vec<String>, ruled: &[Seq], unruled: &[Seq], since: Seq, new: Seq| {
        let round = sim.round().expect("a round is given");
        assert_eq!(round.cell.as_str(), "R1", "the research takes the review's points");
        let versions = decide::ruled_versions(&sim.flow.flow, &sim.work.records);
        for v in &versions[&dialogue] {
            if ruled.contains(&v.at) != v.ruled && (ruled.contains(&v.at) || unruled.contains(&v.at)) {
                failures.push(format!("the ruling: version {} is marked ruled {}", v.at.0, v.ruled));
            }
        }
        if new_to(sim, "R1") != [dialogue.clone()] {
            failures.push(format!("the walk: new to the research: {:?}", new_to(sim, "R1")));
        }
        let told = decide::told(&sim.flow.flow, &sim.work.records, round.run).expect("the run started");
        if told.points != [dialogue.clone()] {
            failures.push(format!("the round: told points in {:?}", told.points));
        }
        // What the walk shows of the research's input: the one version that is new to it, and the one it last worked
        // from, which the cause recorded as the run began names alike, the ruled versions counting: a run begun when the
        // owner had ruled a version the cell had not consumed, which the page shows.
        let research = CellId::from("R1");
        let shown = decide::view(&sim.flow.flow, &sim.work.records);
        let input = (shown.cells.iter())
            .find(|c| c.cell == research)
            .and_then(|c| c.runs_on.iter().find(|i| i.block == dialogue))
            .expect("the dialogue runs the research");
        if input.new_versions != [new] {
            failures.push(format!(
                "the walk: the versions new to the research are {:?}, expected {new:?}",
                input.new_versions
            ));
        }
        if input.worked != Some(since) {
            failures.push(format!(
                "the walk: the research last worked from {:?}, expected {since:?}",
                input.worked
            ));
        }
        let recorded = (sim.work.records.started.iter())
            .find(|s| s.run == round.run)
            .and_then(|s| {
                s.because.iter().find_map(|c| match c {
                    decide::Cause::Changed { block, worked, .. } if *block == dialogue => Some(*worked),
                    _ => None,
                })
            });
        if recorded != Some(Some(since)) {
            failures.push(format!(
                "the cause: the run began with the dialogue worked from {recorded:?}, where the version the message names \
                 is {since:?}"
            ));
        }
        let entered = sim.enter(&round, sim.begins(&round));
        // Told by their numbers among the dialogue's versions: the version the research last worked from, and the one
        // point that changed the meaning, none of the points the owner ruled on, nor the research's own answer.
        let told_new = entered
            .run
            .new
            .get("plan_review")
            .map(|n| (n[0].1.last, n[0].1.changed));
        let point = sim.number_at("plan_review", new);
        let expected = (
            Some(sim.number_at("plan_review", since)),
            Some(Span {
                first: point,
                to: point,
                count: 1,
            }),
        );
        if told_new != Some(expected) {
            failures.push(format!(
                "the context: the research is told plan_review is new as {told_new:?} (last worked from, changed), \
                 where the points the owner ruled on are new to no cell: expected {expected:?}"
            ));
        }
        round
    };
    let round = check(&sim, &mut failures, &[a_and_b], &[a_and_c], a_and_b, a_and_c);
    // The research answers A' and C.
    let entered = sim.enter(&round, sim.begins(&round));
    sim.tries(&round, 1, entered.fills);
    sim.hands_in(
        &round,
        &[
            ("deep_needed", "", Some("no")),
            ("plan_review", "A': done. C: done.", None),
        ],
    );
    let answer = Seq(sim.version("plan_review"));
    // The review fails again with D, and the owner rules again before the research takes it.
    let review = sim.round().expect("a round is given");
    assert_eq!(review.cell.as_str(), "P1", "the review takes the answer");
    tried(&mut sim, &review);
    sim.take(Event::Paused {
        by: Pauser::Engine,
        why: None,
        waits_for: Vec::new(),
        batch: None,
    });
    sim.hands_in(
        &review,
        &[("plan_ok", "", Some("no")), ("plan_review", "D: the goodbye.", None)],
    );
    let d = Seq(sim.version("plan_review"));
    sim.wrote("plan_ok", "", Some("yes"), Outsider::Person);
    for cell in ["R1", "P1"] {
        if !new_to(&sim, cell).is_empty() {
            failures.push(format!(
                "the walk, after the second ruling: new to {cell}: {:?}",
                new_to(&sim, cell)
            ));
        }
    }
    sim.take(Event::Resumed);
    the_plan_changed_by_the_owner_s_message(&mut sim, "Say goodbye too.", "Add the first name and a goodbye.");
    next(
        &mut sim,
        "P1",
        &[
            ("plan_ok", "", Some("no")),
            ("plan_review", "E: the time of day.", None),
        ],
    );
    let e = Seq(sim.version("plan_review"));
    check(&sim, &mut failures, &[a_and_b, a_and_c, d], &[answer, e], d, e);
    assert!(
        failures.is_empty(),
        "{}",
        test_support::cut(&failures.join("\n"), 3_000)
    );
}

/// A question the work does not wait for, which recommends its first option.
fn recommended(name: &str) -> Question {
    Question::Asked {
        name: name.to_string(),
        waits: false,
        recommends: Some(1),
        ask: format!("Which {name}?"),
        options: vec![
            Way {
                does: "The first".to_string(),
                follows: "Shorter".to_string(),
            },
            Way {
                does: "The second".to_string(),
                follows: "Longer".to_string(),
            },
        ],
        about: None,
        reasons: Default::default(),
    }
}

/// The research asks three questions it does not wait for; the owner answers them, each by the option given, while the
/// search for a better way, which runs after the research, has its round; the research is entered for the answers once
/// that round is handed in: gives what it is sent. The questions are versions 1 to 3 of its questions and the answers
/// versions 4 to 6; an answer by option 1, which the question recommends, changes nothing in meaning.
fn entered_for_answers(options: [u64; 3]) -> context::Entered {
    let (mut sim, round) = until("R1");
    tried(&mut sim, &round);
    let mut came = Came::hands_in(vec![
        handed("deep_needed", "", Some("no")),
        handed("plan_owner", "Greet by name.", None),
        handed("plan_agent", "Add the name to the greeting.", None),
        handed("acceptance", "The greeting names the user.", None),
    ]);
    let names = ["naming", "ending", "tone"];
    came.said.questions = names.iter().map(|name| recommended(name)).collect();
    sim.returns(&round, came, 0);
    let better = sim.round().expect("the search for a better way is given a round");
    assert_eq!(better.cell.as_str(), "R2");
    tried(&mut sim, &better);
    // Each question is the next version of the research's questions, the first, second and third.
    for (i, (name, option)) in names.iter().zip(options).enumerate() {
        sim.take(Event::Answer {
            question: name.to_string(),
            version: i as u64 + 1,
            option,
            why: None,
        });
    }
    sim.hands_in(&better, &[]);
    let round = sim.round().expect("the research is entered for the answers");
    assert_eq!(round.cell.as_str(), "R1");
    let entered = sim.enter(&round, sim.begins(&round));
    assert_eq!(
        sim.number("r1_questions"),
        6,
        "the questions and the answers are versions"
    );
    entered
}

// Of several answers that come in at once, only the one by an option the question does not recommend changes the
// questions in meaning, and the line that says why the research is run names that one, not the latest, which confirms
// what was recommended.
#[test]
fn of_several_answers_in_at_once_the_line_names_the_one_that_changed_the_meaning_and_not_the_latest() {
    let entered = entered_for_answers([2, 1, 1]);
    let line = "\n- `r1_questions`, version 4 changed its meaning: ";
    assert!(
        entered.text.contains(line),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
    assert!(
        !entered.text.contains("version 6 changed"),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
    let one = Span {
        first: 4,
        to: 4,
        count: 1,
    };
    assert_eq!(entered.run.new["r1_questions"][0].1.changed, Some(one));
}

// The answers that changed the meaning are named by the first, the last and how many, the one between them that did
// not being left out of the count.
#[test]
fn the_answers_that_changed_the_meaning_are_named_by_the_first_the_last_and_how_many() {
    let entered = entered_for_answers([2, 1, 2]);
    let line = "\n- `r1_questions`, 2 versions changed their meaning, from version 4 to version 6: ";
    assert!(
        entered.text.contains(line),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
    let two = Span {
        first: 4,
        to: 6,
        count: 2,
    };
    assert_eq!(entered.run.new["r1_questions"][0].1.changed, Some(two));
}

// A group the cell watches is told by each of its blocks that ran the round, by the block's own numbers, the ones its
// headings give and the tool `version` takes (design document `data-and-context`, 11, 12): the review never consumed
// the plan, whose three blocks the research wrote in one return, and is told of each that version 1 changed its
// meaning; the review fails the plan, the research answers and changes the plan's `plan_agent` alone, and the review is
// told that `plan_agent` is new since version 1 and that its version 2 changed its meaning, `plan_owner` and
// `acceptance` not being named; the research then changes `acceptance` alone, and the review is told of it as
// new since its version 1, with its version 2 changed, where its number among the plan's three blocks' versions is 3.
#[test]
fn a_group_is_told_by_the_versions_of_each_block_that_ran_the_round_by_its_own_numbers() {
    let (mut sim, review) = until("P1");
    let entered = sim.enter(&review, sim.begins(&review));
    assert!(
        entered.text.contains(
            "\n- `plan` (plan_owner, version 1 changed its meaning; plan_agent, version 1 changed its meaning; \
             acceptance, version 1 changed its meaning): "
        ),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
    tried(&mut sim, &review);
    sim.hands_in(
        &review,
        &[("plan_ok", "", Some("no")), ("plan_review", "A: the name.", None)],
    );
    next(
        &mut sim,
        "R1",
        &[
            ("deep_needed", "", Some("no")),
            ("plan_review", "A: done.", None),
            ("plan_agent", "Add the first name to the greeting.", None),
        ],
    );
    let again = sim.round().expect("the review is entered again");
    assert_eq!(again.cell.as_str(), "P1");
    let entered = sim.enter(&again, sim.begins(&again));
    assert!(
        entered
            .text
            .contains("\n- `plan` (plan_agent, new since version 1, version 2 changed its meaning): "),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
    let new = &entered.run.new["plan"];
    let one = Span {
        first: 2,
        to: 2,
        count: 1,
    };
    let [(block, told)] = new.as_slice() else {
        panic!("one block of the plan is told: {new:?}");
    };
    assert_eq!(block.as_str(), "plan_agent");
    assert_eq!((told.last, told.changed), (Some(1), Some(one)));
    tried(&mut sim, &again);
    sim.hands_in(
        &again,
        &[("plan_ok", "", Some("no")), ("plan_review", "B: the count.", None)],
    );
    next(
        &mut sim,
        "R1",
        &[
            ("deep_needed", "", Some("no")),
            ("plan_review", "B: done.", None),
            ("acceptance", "1. The greeting has the first name.", None),
        ],
    );
    let third = sim.round().expect("the review is entered a third time");
    assert_eq!(third.cell.as_str(), "P1");
    let entered = sim.enter(&third, sim.begins(&third));
    // The plan's versions written so far: all three at one place, `plan_agent` alone, then `acceptance` alone, so that
    // the group's third version is `acceptance`'s second.
    assert!(
        entered
            .text
            .contains("\n- `plan` (acceptance, new since version 1, version 2 changed its meaning): "),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
    let new = &entered.run.new["plan"];
    let [(block, told)] = new.as_slice() else {
        panic!("one block of the plan is told: {new:?}");
    };
    assert_eq!(block.as_str(), "acceptance");
    assert_eq!((told.last, told.changed), (Some(1), Some(one)));
    let heading = format!("## `acceptance`, version {}", sim.number("acceptance"));
    assert!(
        entered.text.contains(&heading),
        "{heading}: {}",
        test_support::cut(&entered.text, 2_000)
    );
    assert_eq!(
        told.changed.map(|c| c.to),
        Some(sim.number("acceptance")),
        "the number its heading gives it"
    );
}

// A handover to deep research can carry replies. A handover with a plan and a question is sent back naming both.
// The next return, with the findings alone beside the choice, is taken and deep research runs.
#[test]
fn the_research_s_hand_over_holding_a_question_is_sent_back_saying_what_else_it_held() {
    let (mut sim, research) = until("R1");
    tried(&mut sim, &research);
    let hand_over = || {
        vec![
            handed("deep_needed", "", Some("yes")),
            handed("found", "Where the name comes from is open.", None),
        ]
    };
    let mut came = Came::hands_in(hand_over());
    came.writes
        .push(handed("plan_agent", "Use the name from the request.", None));
    came.said.questions = vec![naming()];
    sim.returns(&research, came, 0);
    let again = sim.round().expect("the research is entered again");
    assert_eq!((again.cell.as_str(), again.run, again.number), ("R1", research.run, 2));
    assert!(sim.versions("r1_questions").is_empty(), "the question was asked");
    let entered = sim.enter(&again, sim.begins(&again));
    let said = "- `deep_needed` is `yes`, and a return with that value must hold none of `plan_agent`, `r1_questions`.";
    assert!(
        entered.text.contains(said),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
    // The return did the cell's work, and the next completes it: what is listed alone is asked of it.
    assert!(
        entered.text.contains(ONLY_WHAT_IS_LISTED),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
    assert!(
        !entered.text.contains(WHOLE_AGAIN),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
    sim.tries(&again, 1, entered.fills);
    sim.returns(&again, Came::hands_in(hand_over()), 0);
    let deep = sim.round().expect("the deep research is given a round");
    assert_eq!(deep.cell.as_str(), "D1");
    assert!(sim.versions("plan_agent").is_empty(), "the handover wrote a plan");
    assert!(!decide::applies(&sim.flow.flow, &sim.work.records, &CellId::from("R1")));
}

// A return that meets everything else but would leave the work unable to go on is sent back, naming the blocks of its
// cell that would end it: the research that says no deeper look is needed and hands in no plan, which nothing would run
// the reviews of, so that what comes after them waits for them for good. Its next return completes what stood, giving
// the plan, and the work goes on to the reviews' predecessor.
#[test]
fn a_research_that_says_no_deeper_look_and_hands_in_no_plan_is_sent_back_naming_the_plan() {
    let (mut sim, research) = until("R1");
    tried(&mut sim, &research);
    sim.returns(
        &research,
        Came::hands_in(vec![handed("deep_needed", "", Some("no"))]),
        0,
    );
    let again = sim.round().unwrap_or_else(|| {
        panic!(
            "the research is entered again: {:?}",
            decide::decide(&sim.flow.flow, &sim.work.records)
        )
    });
    assert_eq!((again.cell.as_str(), again.run, again.number), ("R1", research.run, 2));
    assert!(
        sim.versions("deep_needed").is_empty(),
        "nothing of the sent-back return was taken"
    );
    let entered = sim.enter(&again, sim.begins(&again));
    let said = "none of these blocks holds anything yet: `plan_owner`, `plan_agent`, `acceptance`.";
    assert!(
        entered.text.contains(said),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
    assert!(
        entered.text.contains(ONLY_WHAT_IS_LISTED),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
    sim.tries(&again, 1, entered.fills);
    let plan = vec![
        handed("plan_owner", "Greet by name.", None),
        handed("plan_agent", "Add the name to the greeting.", None),
        handed("acceptance", "The greeting names the user.", None),
    ];
    sim.returns(&again, Came::hands_in(plan), 0);
    // What stood of the first return, the choice, is written with the plan, and the work goes on.
    assert_eq!(sim.versions("deep_needed").len(), 1);
    assert_eq!(sim.versions("plan_owner").len(), 1);
    let next = sim.round().expect("the work goes on");
    assert_ne!(next.cell.as_str(), "R1");
}

// The same for the deep research, whose return hands in no plan where none was written before.
#[test]
fn a_deep_research_that_hands_in_no_plan_is_sent_back_naming_the_plan() {
    let (mut sim, deep) = deeply_until("D1");
    tried(&mut sim, &deep);
    sim.returns(&deep, Came::hands_in(vec![]), 0);
    let again = sim.round().unwrap_or_else(|| {
        panic!(
            "the deep research is entered again: {:?}",
            decide::decide(&sim.flow.flow, &sim.work.records)
        )
    });
    assert_eq!((again.cell.as_str(), again.run, again.number), ("D1", deep.run, 2));
    let entered = sim.enter(&again, sim.begins(&again));
    let said = "`plan_owner`, `plan_agent`, `acceptance`";
    assert!(
        entered.text.contains(said),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
}

// Where the plan has a version, the research that answers a point of the plan's review without writing the plan again
// leaves the work able to go on, the review running again on the point's answer, so its return is taken.
#[test]
fn a_research_that_answers_a_point_without_writing_the_plan_it_wrote_before_is_taken() {
    let (mut sim, review) = until("P1");
    tried(&mut sim, &review);
    sim.hands_in(
        &review,
        &[("plan_ok", "", Some("no")), ("plan_review", "A: the name.", None)],
    );
    let research = sim.round().expect("the research is woken by the point");
    assert_eq!(research.cell.as_str(), "R1");
    tried(&mut sim, &research);
    sim.hands_in(
        &research,
        &[("deep_needed", "", Some("no")), ("plan_review", "A: done.", None)],
    );
    assert_eq!(sim.versions("plan_review").len(), 2, "the answer was taken");
    let next = sim.round().expect("the work goes on");
    assert_ne!(next.run, research.run, "the return was sent back");
}

// What a return sent back said stands where the next return asks for calls, which ends the run: the engine wrote it,
// the deep research did not hand it in again.
#[test]
fn what_a_sent_back_return_left_standing_is_written_when_the_next_return_asks_for_calls() {
    let (mut sim, deep) = deeply_until("D1");
    tried(&mut sim, &deep);
    let plan = vec![
        handed("plan_owner", "Greet by name.", None),
        handed("plan_agent", "Add the name to the greeting.", None),
        handed("acceptance", "The greeting names the user.", None),
    ];
    // Sent back for a block that is no output of the cell, and so not for the plan.
    let mut first = Came::hands_in(plan);
    first.found = vec![decide::run::Unmet::NotAnOutput {
        block: BlockId::from("place"),
    }];
    sim.returns(&deep, first, 0);
    let again = sim.round().expect("the deep research is entered again");
    assert_eq!((again.cell.as_str(), again.run, again.number), ("D1", deep.run, 2));
    assert!(sim.versions("plan_owner").is_empty());
    let entered = sim.enter(&again, sim.begins(&again));
    sim.tries(&again, 1, entered.fills);
    let asks = engine::Ask::Tool {
        name: "query".to_string(),
        input: "{}".to_string(),
    };
    sim.returns(&again, Came::asks(vec![asks]), 0);
    for block in ["plan_owner", "plan_agent", "acceptance"] {
        assert_eq!(sim.versions(block).len(), 1, "{block} was not written");
    }
}

// Reference: what a return sent back left standing is written where the next return asks for calls, which ends the run
// dealing with nothing; and the walk's rule that what a run did not deal with runs its cell again: the research sent
// back for leaving the work stuck, whose next return only asks for a call, leaves its choice written and the research
// to run again, so the work is not left without a plan.
#[test]
fn a_research_sent_back_for_stalling_whose_next_return_asks_for_calls_is_run_again_with_its_choice_written() {
    let (mut sim, research) = until("R1");
    tried(&mut sim, &research);
    sim.returns(
        &research,
        Came::hands_in(vec![handed("deep_needed", "", Some("no"))]),
        0,
    );
    let again = sim.round().expect("the research is entered again");
    assert_eq!((again.cell.as_str(), again.run), ("R1", research.run));
    let entered = sim.enter(&again, sim.begins(&again));
    sim.tries(&again, 1, entered.fills);
    let asks = engine::Ask::Tool {
        name: "query".to_string(),
        input: "{}".to_string(),
    };
    sim.returns(&again, Came::asks(vec![asks]), 0);
    assert_eq!(
        sim.versions("deep_needed").len(),
        1,
        "the choice that stood was written"
    );
    assert!(sim.versions("plan_owner").is_empty());
    let call = *sim.calls().last().expect("the call");
    sim.done(call, "1");
    let next = sim.round().expect("the work goes on");
    assert_eq!(next.cell.as_str(), "R1", "the research runs again for the plan");
    assert_ne!(next.run, research.run);
}

const ONLY_WHAT_IS_LISTED: &str =
    "Return again with only what is listed here. What you returned before and is not listed stands.";
const WHOLE_AGAIN: &str =
    "None of its tool requests ran. Return again, with everything this return should say in one return.";

// A return that asks for calls stands for nothing of what the one after it gives, so a return sent back that asked for
// a call, or that could not be read, is told to be given whole again, and one that did the cell's work to give only
// what is listed.
#[test]
fn a_return_that_asked_for_calls_or_could_not_be_read_is_told_to_be_given_whole_again() {
    let (mut sim, research) = until("R1");
    tried(&mut sim, &research);
    let asks = engine::Ask::Tool {
        name: "query".to_string(),
        input: "{}".to_string(),
    };
    let mut came = Came::asks(vec![asks]);
    came.found = vec![decide::run::Unmet::NotATool {
        name: "query".to_string(),
    }];
    sim.returns(&research, came, 0);
    let again = sim.round().expect("the research is entered again");
    assert_eq!((again.cell.as_str(), again.run, again.number), ("R1", research.run, 2));
    let entered = sim.enter(&again, sim.begins(&again));
    assert!(
        entered.text.contains(WHOLE_AGAIN),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
    assert!(
        !entered.text.contains(ONLY_WHAT_IS_LISTED),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
    assert!(
        entered.situation.whole,
        "the situation says it: {}",
        test_support::short(&entered.situation)
    );
    sim.tries(&again, 1, entered.fills);
    // What could not be read stands for nothing either, and a return that did the cell's work after it is told so
    // again only where it is sent back.
    sim.fails_as(&again, decide::run::Failure::Unreadable, true);
    let third = sim.round().expect("the research is entered for the third time");
    assert_eq!((third.cell.as_str(), third.number), ("R1", 3));
    let entered = sim.enter(&third, sim.begins(&third));
    assert!(
        entered.text.contains(WHOLE_AGAIN),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
    assert!(
        !entered.text.contains(ONLY_WHAT_IS_LISTED),
        "{}",
        test_support::cut(&entered.text, 2_000)
    );
    assert!(
        entered.situation.whole,
        "the situation says it: {}",
        test_support::short(&entered.situation)
    );
}

// The cell that takes charge from another watches that cell's questions (design document `data-and-context`, 28): the
// research asks a question the work does not wait for and hands in its plan by the option it recommends; the owner then
// rewrites the background, on which the research runs again and hands the work to the deep research, `deep_needed`
// yes, which skips the research from then on. The owner's words to the engineer's line, which stands at the research,
// are refused, saying it does not apply now, and go to no other cell (35). The owner's answer by another option than the
// one it recommends changes the research's questions in meaning (31): the deep research, which took charge from the
// research and watches its questions, is told that they ran it, and the research does not run. That a question the work
// waits for holds the work at its cell only while the cell applies (32) is the walk's
// (crates/decide/tests/all/walk/questions.rs): the question of a cell that is skipped holds nothing.
#[test]
fn an_answer_to_the_questions_of_a_cell_since_skipped_runs_the_cell_in_charge() {
    let (mut sim, research) = until("R1");
    tried(&mut sim, &research);
    let mut came = Came::hands_in(vec![
        handed("deep_needed", "", Some("no")),
        handed("plan_owner", "Greet by name.", None),
        handed("plan_agent", "Add the name to the greeting.", None),
        handed("acceptance", "The greeting names the user.", None),
    ]);
    let Question::Asked {
        name,
        recommends,
        ask,
        options,
        about,
        reasons,
        ..
    } = naming()
    else {
        unreachable!("the question is asked");
    };
    came.said.questions = vec![Question::Asked {
        name,
        waits: false,
        recommends,
        ask,
        options,
        about,
        reasons,
    }];
    sim.returns(&research, came, 0);

    // While the plan's second look runs, the owner rewrites the background, which runs the reading of the tree and the
    // research once that round has ended: the research hands the work to the deep research, which skips the research.
    let second = sim.round().expect("a round is given");
    assert_eq!(second.cell.as_str(), "R2");
    sim.writes("background", "Greet the user by name, warmly.");
    tried(&mut sim, &second);
    sim.hands_in(&second, &[]);
    next(&mut sim, "R0", &[("tree_entries", ENTRIES, None)]);
    next(
        &mut sim,
        "R1",
        &[
            ("deep_needed", "", Some("yes")),
            ("found", "Where the name comes from is open.", None),
        ],
    );
    assert!(!decide::applies(&sim.flow.flow, &sim.work.records, &CellId::from("R1")));
    let deep = sim.round().expect("the deep research runs");
    assert_eq!(deep.cell.as_str(), "D1");

    // The owner's words to the engineer's line, whose only cell that has run is the research, which does not apply now:
    // refused, saying the line cannot take them now, and written nowhere, neither in a block nor in the talk.
    let not_ready = Err(NoOne::NotReady("engineer".into()));
    assert_eq!(receiver(&sim, To::Line("engineer".into())), not_ready);
    let written = (sim.work.records.written.len(), sim.work.talked.len());
    let said = Event::Said {
        to: To::Line("engineer".into()),
        words: "Which name does the item give?".to_string(),
    };
    let refused = engine::handle(&sim.flow, &mut sim.work, engine::Time(1_000).into(), said);
    assert_eq!(
        refused,
        Err(engine::Refused::NoOneSpokenTo(NoOne::NotReady("engineer".into())))
    );
    let after = (sim.work.records.written.len(), sim.work.talked.len());
    assert_eq!(after, written, "the refused words are written nowhere");

    // While the deep research's round is under way, the owner answers the research's question by the option it does not
    // recommend, the latest version of R1's questions: the deep research writes the plan, and is entered again for the
    // answer, the research not running.
    let version = sim.versions("r1_questions").len() as u64;
    sim.take(Event::Answer {
        question: "naming".to_string(),
        version,
        option: 2,
        why: None,
    });
    let versions = decide::versions(&sim.work.records);
    let answer = versions[&BlockId::from("r1_questions")]
        .last()
        .expect("the answer is a version");
    assert_eq!(
        answer.meaning,
        Some(answer.at),
        "an answer by another option than the one recommended changes the questions"
    );
    tried(&mut sim, &deep);
    sim.hands_in(
        &deep,
        &[
            ("plan_owner", "Greet by the first name.", None),
            ("plan_agent", "Add the first name to the greeting.", None),
            ("acceptance", "The greeting names the user.", None),
        ],
    );
    let again = sim.round().expect("the answer runs a cell");
    assert_eq!(
        again.cell.as_str(),
        "D1",
        "the deep research, in charge, takes the answer"
    );
    let told = decide::told(&sim.flow.flow, &sim.work.records, again.run).expect("the run started");
    assert!(
        told.ran_by.contains(&BlockId::from("r1_questions")),
        "{:?}",
        told.ran_by
    );
    let entered = sim.enter(&again, sim.begins(&again));
    assert!(
        entered.situation.new.iter().any(|entry| entry == "r1_questions"),
        "{:?}",
        entered.situation.new
    );
}

// A cell is given a block it wrote only where its file reads it (design document `data-and-context`, 21), by the lists
// of what each judge is given: the test review keeps `needs_testing` once it said yes, so it reads it, and none of the
// judges is given the verdict it hands in at every round. Fails where a judge's list holds its verdict, or the test
// review's lacks `needs_testing`; the next test enters the round.
#[test]
fn the_test_review_is_given_its_needs_testing_and_no_judge_is_given_its_verdict() {
    let beside = support::words();
    let flow = engineer();
    let given = |id: &str| -> Vec<(String, flow::InputKind)> {
        let cell = (flow.cells.iter()).find(|c| c.id.as_str() == id).expect("the cell");
        (context::message::given(&beside, cell).into_iter())
            .map(|g| (g.block.to_string(), g.kind))
            .collect()
    };
    assert!(
        given("T2").contains(&("needs_testing".to_string(), flow::InputKind::Latest)),
        "{:?}",
        given("T2")
    );
    for (id, verdict) in [
        ("P1", "plan_ok"),
        ("P2", "tree_ok"),
        ("T1", "review_ok"),
        ("T2", "test_ok"),
        ("T3", "design_ok"),
        ("T4", "testing_ok"),
    ] {
        assert!(
            !given(id).iter().any(|(block, _)| block == verdict),
            "{id}: {:?}",
            given(id)
        );
    }
}

// The test review is entered again in a session that holds nothing, after it wrote `needs_testing` at yes and the
// implementation answered its points with a new change: it is given its last `needs_testing` whole, which its task has it
// keep, and none of the six verdicts, not its own `test_ok` which it handed in too (design document `data-and-context`,
// 21). Fails where its file does not read `needs_testing` (no fill holds it, and it would write yes over again as from
// nothing), and where a message gives a judge the latest of what it wrote.
#[test]
fn the_test_review_entered_in_a_session_that_holds_nothing_is_given_its_last_needs_testing_whole_and_no_verdict() {
    let (mut sim, _) = until("T1");
    let mut asked = false;
    let round = loop {
        let round = sim.round().expect("a round is given");
        let blocks: Vec<(&str, &str, Option<&str>)> = match round.cell.as_str() {
            "T1" => vec![("review_ok", "", Some("yes"))],
            "T2" if asked => break round,
            "T2" => {
                asked = true;
                vec![
                    ("test_ok", "", Some("no")),
                    ("test_review", "Show the name in the greeting by a test.", None),
                    ("needs_testing", "", Some("yes")),
                ]
            }
            "T3" => vec![("design_ok", "", Some("yes"))],
            "T4" => vec![("tests", "A test.", None), ("testing_ok", "", Some("yes"))],
            "I1" => vec![
                ("code", "abd", None),
                ("evidence", "It shows, and the test is added.", None),
            ],
            "I2" => vec![],
            other => panic!("{other} is entered before the test review is entered again"),
        };
        tried(&mut sim, &round);
        sim.hands_in(&round, &blocks);
    };
    let kept = *sim
        .versions("needs_testing")
        .last()
        .expect("the test review wrote needs_testing");
    let entered = sim.enter(&round, true);
    let whole = Fill::Whole {
        block: BlockId::from("needs_testing"),
        version: kept,
    };
    assert!(entered.fills.contains(&whole), "{:?}", entered.fills);
    let named = format!("## `needs_testing`, version {}", sim.number("needs_testing"));
    assert!(
        entered.text.contains(&named),
        "{named} is not in:\n{}",
        test_support::cut(&entered.text, 2_000)
    );
    for verdict in ["plan_ok", "tree_ok", "review_ok", "test_ok", "design_ok", "testing_ok"] {
        let given = |fill: &Fill| match fill {
            Fill::Whole { block, .. } | Fill::Change { block, .. } => block.as_str() == verdict,
            _ => false,
        };
        assert!(!entered.fills.iter().any(given), "{verdict}: {:?}", entered.fills);
        assert!(!entered.situation.data.contains_key(verdict), "{verdict}");
        assert!(record_given(&entered.text, verdict).is_empty(), "{verdict}");
    }
}

/// The same entry point as a talk in an architect's batch or an owner's item window.
fn item_message(who: work::talk::Who, line: &str, text: &str) -> Event {
    Event::Talked {
        who,
        to: work::talk::Who::Line(line.to_string()),
        after: 0,
        text: text.to_string(),
    }
}

/// A message of the architect's to a line that asks for nothing.
fn note(line: &str, text: &str) -> Event {
    Event::Fyi {
        who: work::talk::Who::Architect,
        to: work::talk::Who::Line(line.to_string()),
        after: 0,
        text: text.to_string(),
    }
}

// A message that asks for nothing starts no round. A round under way of its line has it put in, and the line's session
// is not given it again; a line with no round under way is given it, once, in the round something else starts, which
// need not name it. Fails where the message starts a round or is not given, is given twice to one session, or is left
// new to a cell for a run of its own.
#[test]
fn a_message_that_asks_for_nothing_is_given_once_to_its_line_in_a_round_under_way_or_the_next() {
    let (mut sim, review) = until("P1");
    tried(&mut sim, &review);
    let later = "The release moved to Friday.";
    let effects = sim.take(note("engineer", later));
    assert!(effects.is_empty(), "{effects:?}");
    let now = "The other branch merged.";
    let effects = sim.take(note("plan_reviewer", now));
    let told = tellings(&effects);
    assert_eq!(told.len(), 1, "{effects:?}");
    assert!(told[0].entry.contains(now), "{}", told[0].entry);
    assert!(told[0].entry.contains("it asks for nothing"), "{}", told[0].entry);
    sim.take(Event::SaidToRound {
        run: review.run,
        versions: told[0].versions.clone(),
    });
    sim.hands_in(&review, &[("plan_ok", "", Some("yes"))]);

    let next = sim.round().expect("the review continues");
    assert_eq!(next.cell.as_str(), "P2");
    let input = sim.enter(&next, sim.begins(&next));
    assert!(!input.text.contains(now), "given twice: {}", input.text);
    assert!(!input.text.contains(later), "{}", input.text);
    sim.tries(&next, 1, input.fills);
    sim.hands_in(&next, &[("tree_ok", "", Some("yes"))]);

    let choices = sim.round().expect("the owner choices follow");
    assert_eq!(sim.line(&choices), "engineer");
    let input = sim.enter(&choices, sim.begins(&choices));
    assert_eq!(input.text.matches(later).count(), 1, "{}", input.text);
    sim.tries(&choices, 1, input.fills);
    sim.hands_in(&choices, &[]);
    let implement = sim.round().expect("the implementation follows");
    assert_eq!(implement.cell.as_str(), "I1");
    let input = sim.enter(&implement, sim.begins(&implement));
    assert!(!input.text.contains(later), "given twice: {}", input.text);
}

// Only the latest three of the messages that ask for nothing are given, however many wait, and a message that asks for
// something behind them begins a run and is given by it. Fails where they stand in the queue the message waits in.
#[test]
fn a_message_behind_more_that_ask_for_nothing_than_a_round_takes_is_given_by_the_first_run_it_begins() {
    let (mut sim, review) = until("P1");
    tried(&mut sim, &review);
    let notes = ["Note A.", "Note B.", "Note C.", "Note D.", "Note E."];
    for text in notes {
        sim.take(note("engineer", text));
    }
    let request = "Verify the premises against O4773.";
    sim.take(item_message(work::talk::Who::Architect, "engineer", request));
    sim.hands_in(&review, &[("plan_ok", "", Some("yes"))]);
    let delivery = sim.round().expect("the engineer receives the request");
    assert_eq!(sim.line(&delivery), "engineer");
    let input = sim.enter(&delivery, true);
    assert_eq!(input.text.matches(request).count(), 1, "{}", input.text);
    let given: Vec<&str> = (notes.into_iter()).filter(|text| input.text.contains(text)).collect();
    assert_eq!(given, ["Note C.", "Note D.", "Note E."], "{}", input.text);
    sim.tries(&delivery, 1, input.fills);
    sim.hands_in(&delivery, &[]);
    let next = sim.round().expect("the review continues");
    assert_eq!(next.cell.as_str(), "P2", "no second run for the request");
}

/// What the research hands in where the work needs no deep research: that it needs none, and the plan.
const RESEARCHED: [(&str, &str, Option<&str>); 4] = [
    ("deep_needed", "", Some("no")),
    ("plan_owner", "Greet by name.", None),
    ("plan_agent", "Add the name to the greeting.", None),
    ("acceptance", "The greeting names the user.", None),
];

/// [`RESEARCHED`], as a return writes it.
fn researched() -> Vec<Handed> {
    RESEARCHED
        .iter()
        .map(|(block, content, value)| handed(block, content, *value))
        .collect()
}

// A request to the engineer while a reviewer is working must survive the review. It may be
// consumed silently. Neither the other reviewer nor the next cell of the engineer gets a copy.
#[test]
fn the_architects_check_reaches_only_the_engineer_and_can_be_consumed_silently() {
    use work::talk::Who;
    let (mut sim, review) = until("P1");
    tried(&mut sim, &review);
    let check = "Verify the premises against O4773.";
    let effects = sim.take(item_message(Who::Architect, "engineer", check));
    assert!(
        effects.is_empty(),
        "messages stopped or interrupted a review: {effects:?}"
    );
    assert_eq!(sim.work.talked.len(), 1);
    assert_eq!(sim.work.talked[0].text, check);
    assert!(
        !sim.work
            .contents
            .values()
            .any(|entry| entry.read().expect("the text is held").contains(check))
    );
    assert!(!sim.enter(&review, true).text.contains(check));
    sim.hands_in(&review, &[("plan_ok", "", Some("yes"))]);
    let delivery = sim.round().expect("the engineer receives the request");
    assert_eq!(sim.line(&delivery), "engineer");
    let input = sim.enter(&delivery, true);
    assert_eq!(input.text.matches(check).count(), 1, "{}", input.text);
    assert!(input.text.contains("architect"));
    sim.tries(&delivery, 1, input.fills);
    sim.hands_in(&delivery, &[]);
    assert_eq!(sim.work.talked.len(), 1, "a silent receipt sent a reply");
    let next = sim.round().expect("the review continues");
    assert_eq!(next.cell.as_str(), "P2");
    assert!(!sim.enter(&next, true).text.contains(check));
    tried(&mut sim, &next);
    sim.hands_in(&next, &[("tree_ok", "", Some("yes"))]);
    let choices = sim.round().expect("the owner choices follow");
    assert_eq!(choices.cell.as_str(), "Q1");
    assert!(!sim.enter(&choices, true).text.contains(check));
}

// An owner message arrives in a running research through the hook: the owner speaks to the engineer's line, whose
// research may ask the owner (principle who-asks-can-be-spoken-to). The reply goes in the same item conversation.
// Neither body is repeated in a watched block or in what the research hands in. The research was run by the
// background as well, which a return with the reply alone does not deal with, so the research is entered again for it.
#[test]
fn an_owner_message_and_its_answer_each_have_one_copy_in_the_items_talk() {
    use work::talk::Who;
    let (mut sim, review) = until("R1");
    tried(&mut sim, &review);
    let line = "engineer";
    let question = "Why are there two checks for the premises?";
    let answer = "The second rules out empty arguments.";
    let effects = sim.take(item_message(Who::Owner, line, question));
    let told = tellings(&effects);
    assert_eq!(told.len(), 1);
    assert!(!told[0].hurry);
    assert!(told[0].entry.contains(question));
    sim.take(Event::SaidToRound {
        run: review.run,
        versions: told[0].versions.clone(),
    });
    sim.replies(review.run, answer);
    sim.returns(&review, Came::works(vec![told[0].block.clone()], vec![]), 0);
    let messages = &sim.work.talked;
    assert_eq!(messages.len(), 2);
    let role = Who::Line(line.into());
    assert_eq!(
        (&messages[0].who, &messages[0].to, messages[0].text.as_str()),
        (&Who::Owner, &role, question)
    );
    assert_eq!(
        (&messages[1].who, &messages[1].to, messages[1].text.as_str()),
        (&role, &Who::Owner, answer)
    );
    assert_eq!((messages[0].n, messages[1].n, messages[1].after), (1, 2, 1));
    assert!(
        !sim.work
            .contents
            .values()
            .any(|entry| entry.read().expect("the text is held").contains(question)
                || entry.read().expect("the text is held").contains(answer))
    );
    assert!(sim.versions("plan_owner").is_empty());
    let next = sim.round().expect("the background is still new to the research");
    assert_eq!(
        next.cell.as_str(),
        "R1",
        "the research was not entered again for the background"
    );
    assert!(sim.enter(&next, true).text.contains("Greet the user by name."));
}

// After a hook is missed, neither a later hook nor the fact that a reply came later in
// the conversation may cover the gap.
#[test]
fn a_reply_covers_only_the_owner_messages_actually_given_before_a_gap() {
    use work::talk::Who;
    let (mut sim, review) = until("R1");
    tried(&mut sim, &review);
    let owner_message = |body| item_message(Who::Owner, "engineer", body);
    let first = sim.take(owner_message("First premise?"));
    let hook = tellings(&first)[0];
    sim.take(Event::SaidToRound {
        run: review.run,
        versions: hook.versions.clone(),
    });
    let second = sim.take(owner_message("Second premise?"));
    assert_eq!(tellings(&second).len(), 1);
    // There was no acknowledgement of the second hook.
    assert!(tellings(&sim.take(owner_message("Third premise?"))).is_empty());
    sim.replies(review.run, "First only.");
    // The research was run by the background as well, and hands in the plan with the message it dealt with.
    sim.returns(
        &review,
        Came::works(vec![hook.block.clone(), BlockId::from("background")], researched()),
        0,
    );
    assert_eq!(sim.work.talked[3].after, 1);
    // The line's messages reach the cell of it that ran last, the research, run by them alone.
    let next = sim.round().expect("the gap and its suffix stay pending");
    assert_eq!((next.cell.as_str(), next.run == review.run), ("R1", false));
    let input = sim.enter(&next, true);
    assert!(!input.text.contains("First premise?"));
    assert!(!input.text.contains("First only."));
    let second = input.text.find("Second premise?").expect("the missing owner message");
    let third = input.text.find("Third premise?").expect("the next owner message");
    assert!(second < third);
    sim.tries(&next, 1, input.fills);
    sim.replies(next.run, "Both hold.");
    sim.returns(&next, Came::works(vec![hook.block.clone()], vec![]), 0);
    assert_eq!(sim.work.talked[4].after, 3);
}

// A round told of an owner message by a hook it never acknowledged was not given the owner message. A reply it sends
// the owner is a message of the item's conversation like any other, and is kept; but it covers no message the run was
// not given, so the owner's message stays due, and the line's next round, of the cell of the line that ran last, is
// given it as one it has not replied to. Fails where the reply is refused, or covers the message: the next round told it
// was replied to, or not given it.
#[test]
fn a_reply_from_a_round_that_was_never_given_the_owner_message_is_kept_and_covers_nothing() {
    use work::talk::Who;
    let (mut sim, review) = until("R1");
    tried(&mut sim, &review);
    let effects = sim.take(item_message(Who::Owner, "engineer", "Why two checks?"));
    let told = tellings(&effects);
    assert_eq!(told.len(), 1, "the round is told of the owner message");
    let block = told[0].block.clone();
    // No `SaidToRound`: the hook never reached the round.
    sim.replies(review.run, "The second rules out empty arguments.");
    sim.hands_in(&review, &RESEARCHED);
    let messages = &sim.work.talked;
    assert_eq!(messages.len(), 2, "the reply was not kept: {messages:?}");
    assert_eq!(messages[1].after, 0, "the reply read a message it was not given");
    assert_eq!(spoken::replied_through(&sim.work, &block, "engineer"), None);
    let next = sim.round().expect("the line's next round is run");
    assert_eq!((next.cell.as_str(), next.run == review.run), ("R1", false));
    let text = sim.enter(&next, true).text;
    let message = "Message 1, from owner to engineer. Reply now with `conversation`. If it asks for work, do it, \
                   then report the result.\n\nWhy two checks?";
    assert!(text.contains(message), "{}", test_support::cut(&text, 3_000));
}

// An owner message and the research's own plan arrive in one round. Both are kept: the reply is the line's message to
// the owner, and the plan carries the work on past the research, as a return that replies to nothing would: a round
// run by a formal input as well keeps all its obligations. Fails where the reply stops the plan from counting, or the
// plan drops the reply.
#[test]
fn a_reply_and_the_plan_in_one_round_are_both_kept() {
    use work::talk::Who;
    let (mut sim, review) = until("R1");
    tried(&mut sim, &review);
    let effects = sim.take(item_message(Who::Owner, "engineer", "Why two checks?"));
    let told = tellings(&effects);
    assert_eq!(told.len(), 1);
    sim.take(Event::SaidToRound {
        run: review.run,
        versions: told[0].versions.clone(),
    });
    let owner_messages = told[0].block.clone();
    sim.replies(review.run, "The second rules out empty arguments.");
    sim.returns(
        &review,
        Came::works(vec![owner_messages, BlockId::from("background")], researched()),
        0,
    );
    let messages = &sim.work.talked;
    assert_eq!(messages.len(), 2, "{messages:?}");
    assert_eq!(
        (&messages[1].who, &messages[1].to, messages[1].after),
        (&Who::Line("engineer".into()), &Who::Owner, 1)
    );
    assert_eq!(sim.versions("plan_owner").len(), 1, "the plan was dropped");
    let next = sim.round().expect("the work goes on");
    assert_eq!(
        next.cell.as_str(),
        "R2",
        "the research ran again after it handed in the plan"
    );
}

// Agent messages must not borrow the owner's exception to the pause, even on the same line.
#[test]
fn only_the_owner_messages_are_delivered_while_the_line_is_paused() {
    use work::talk::Who;
    let (mut sim, review) = until("R1");
    tried(&mut sim, &review);
    sim.take(Event::Paused {
        by: decide::Pauser::Engine,
        why: None,
        waits_for: vec![],
        batch: None,
    });
    sim.hands_in(&review, &RESEARCHED);
    assert!(sim.round().is_none());
    let line = "engineer";
    sim.take(item_message(Who::Architect, line, "Check the next premise."));
    assert!(sim.round().is_none());
    sim.take(item_message(Who::Owner, line, "Why did this pass?"));
    let owner = sim.round().expect("the research was already running before the pause");
    let input = sim.enter(&owner, true);
    assert!(input.text.contains("Why did this pass?"));
    assert!(!input.text.contains("Check the next premise."));
    sim.tries(&owner, 1, input.fills);
    sim.replies(owner.run, "The first premise holds.");
    sim.hands_in(&owner, &[]);
    assert!(sim.round().is_none());
    sim.take(Event::Resumed);
    let pending = sim.round().expect("the architect's words were left pending");
    assert_eq!(pending.cell.as_str(), "R1");
    let text = sim.enter(&pending, true).text;
    assert!(text.contains("Check the next premise."));
    assert!(!text.contains("Why did this pass?"));
}

#[test]
fn a_reply_while_paused_leaves_the_notice_for_the_next_work_round() {
    use work::talk::Who;
    let notice = (1, "Batch CI requests.");
    let (mut sim, review) = until("R1");
    tried(&mut sim, &review);
    sim.take(Event::Paused {
        by: decide::Pauser::Engine,
        why: None,
        waits_for: vec![],
        batch: None,
    });
    sim.hands_in(&review, &RESEARCHED);
    sim.take(item_message(Who::Owner, "engineer", "Check the premises again."));
    let reply = sim.round().expect("a reply to the owner is due");
    let input = sim.enter_with_notice(&reply, false, Some(notice));
    assert!(!input.text.contains(notice.1));
    assert!(
        !input
            .fills
            .iter()
            .any(|fill| matches!(fill, Fill::Part { part, .. } if part == flow::PROJECT_NOTICE))
    );
    sim.tries(&reply, 1, input.fills);
    sim.replies(reply.run, "I will check them once the work goes on.");
    sim.returns(&reply, Came::works(vec![], vec![]), 0);
    sim.take(Event::Resumed);
    let work = sim.round().expect("the ordinary round is due");
    let input = sim.enter_with_notice(&work, false, Some(notice));
    assert!(input.text.contains(notice.1));
}

#[test]
fn a_project_notice_is_rendered_in_its_declared_context_position() {
    let (sim, round) = until("R1");
    let input = sim.enter_with_notice(&round, true, Some((1, "Batch CI requests.")));
    let first = input
        .sent
        .iter()
        .find(|part| part.part == "context")
        .expect("the round has context");
    assert_eq!(first.block.as_deref(), Some("project_notice"));
    assert!(context::text::as_written(&first.pieces).contains("Batch CI requests."));
}

#[test]
fn a_project_notice_cannot_open_a_fence_around_later_context() {
    let (sim, round) = until("R1");
    let body = "Here is the log.\n```text\nCI queue busy  \n";
    let input = sim.enter_with_notice(&round, true, Some((1, body)));
    let enclosed = format!("\n\n````\n{body}\n````\n\n## `tree_entries`");
    assert!(
        input.text.contains(&enclosed),
        "{}",
        test_support::cut(&input.text, 2_000)
    );
}

// The notice plan includes ordinary continuations after tool results.
#[test]
fn a_tool_continuation_receives_a_notice_published_during_the_previous_round() {
    let (mut sim, round) = until("R1");
    tried(&mut sim, &round);
    sim.returns(
        &round,
        Came::asks(vec![engine::Ask::Tool {
            name: "query".into(),
            input: "SELECT 1".into(),
        }]),
        0,
    );
    sim.done(*sim.calls().last().expect("the query"), "Query result: 1.");
    let continuation = sim.round().expect("the query's continuation");
    assert_eq!(continuation.cell, round.cell);
    assert!(!sim.begins(&continuation));
    let input = sim.enter_with_notice(&continuation, false, Some((1, "Batch CI requests.")));
    assert!(input.text.contains("Query result: 1."));
    assert!(input.text.contains("Batch CI requests."));
}

// The notice plan bases expiry on what reached the session. A try that stopped
// before receiving its input cannot make a later round report an expiry.
#[test]
fn a_notice_in_an_unreceived_try_does_not_leave_an_expiry_in_the_session() {
    let (mut sim, round) = until("R1");
    let notice = "Batch CI requests.";
    let first = sim.enter_with_notice(&round, sim.begins(&round), Some((1, notice)));
    assert!(first.text.contains(notice));
    sim.tries(&round, 1, first.fills);
    sim.take(Event::Measured {
        run: round.run,
        attempt: 1,
        measures: work::Measures {
            received: false,
            ..Default::default()
        },
    });

    // The notice is withdrawn before the same round is offered again.
    let retried = sim.enter_with_notice(&round, false, None);
    let expiry = "All earlier project notices have expired.";
    assert!(!retried.text.contains(notice));
    assert!(!retried.text.contains(expiry));
    sim.tries(&round, 2, retried.fills);
    sim.returns(
        &round,
        Came::asks(vec![engine::Ask::Tool {
            name: "query".into(),
            input: "SELECT 1".into(),
        }]),
        0,
    );
    sim.done(*sim.calls().last().expect("the query"), "Query result: 1.");
    let continuation = sim.round().expect("the query's continuation");
    assert_eq!(continuation.cell, round.cell);
    assert!(!sim.begins(&continuation));
    let input = sim.enter_with_notice(&continuation, false, None);
    assert!(input.text.contains("Query result: 1."));
    assert!(
        !input.text.contains(expiry),
        "the only try sent the notice never received it"
    );
}

// Decision a-held-back-work-holds-an-answer-and-answers-messages: an owner's message that asks for a change while the
// work is paused is given with the held back header, and its round replies and changes nothing: a return of it that
// writes is sent back, one that only replies and names nothing is taken. The message then runs no cell while the pause
// stands, and once the work is let on it runs the line's cell once, given as one the line replied to. Fails where the
// paused round's write is taken, where the message runs a cell again under the pause, or where it is not given again
// after.
#[test]
fn an_owner_message_asking_for_a_change_while_the_work_is_paused_is_replied_to_at_once_and_done_once_it_is_let_on() {
    use work::talk::Who;
    let (mut sim, review) = until("R1");
    tried(&mut sim, &review);
    sim.take(Event::Paused {
        by: decide::Pauser::Engine,
        why: None,
        waits_for: vec![],
        batch: None,
    });
    sim.hands_in(&review, &RESEARCHED);
    assert!(sim.round().is_none());
    let asks = "Check the premises again.";
    sim.take(item_message(Who::Owner, "engineer", asks));
    let paused = sim.round().expect("the research ran before the pause");
    let input = sim.enter(&paused, true);
    let message = format!(
        "Message 1, from owner to engineer. Reply now with `conversation`. The work is held back: \
         change nothing.\n\n{asks}"
    );
    assert!(
        input.text.contains(&message),
        "{}",
        test_support::cut(&input.text, 3_000)
    );
    sim.tries(&paused, 1, input.fills);
    sim.replies(paused.run, "I will check them once the work goes on.");
    let changed_plan = vec![handed("plan_owner", "Greet by first name.", None)];
    sim.returns(&paused, Came::works(vec![], changed_plan), 0);
    let again = sim.round().expect("the write is sent back");
    assert_eq!(again.run, paused.run);
    let given = sim.work.given.get(&(again.run, again.number));
    let changed = decide::run::Unmet::ChangedWhileHeldBack {
        blocks: vec!["plan_owner".into()],
    };
    assert!(
        matches!(given, Some(work::Given::SentBack(unmet)) if unmet.contains(&changed)),
        "{given:?}"
    );
    sim.returns(&again, Came::works(vec![], vec![]), 0);
    assert_eq!(sim.versions("plan_owner").len(), 1, "the paused round changed the plan");
    assert!(sim.round().is_none(), "the message ran a cell again under the pause");
    sim.take(Event::Resumed);
    let after = sim.round().expect("the message runs the line once the work is let on");
    assert_eq!((after.cell.as_str(), after.run == paused.run), ("R1", false));
    let text = sim.enter(&after, true).text;
    let message = format!(
        "Message 1, from owner to engineer. You replied; now do what it asks, then report the \
         result.\n\n{asks}"
    );
    assert!(text.contains(&message), "{}", test_support::cut(&text, 3_000));
    // A session that holds the message already is given its title alone, which says that the line replied.
    let held = sim.enter(&after, false).text;
    let title = (held.lines())
        .find(|line| line.starts_with("## `engineer_owner_messages`"))
        .unwrap_or_else(|| panic!("the message's title: {}", test_support::cut(&held, 3_000)));
    assert!(
        title.starts_with("## `engineer_owner_messages`, version 1 (you replied), earlier in this session"),
        "{title}"
    );
    assert!(!held.contains(asks), "{}", test_support::cut(&held, 3_000));
}

/// The engine pauses the work, as it does after a fault, with a reason or none.
fn pause(sim: &mut Sim, why: Option<&str>) {
    sim.take(Event::Paused {
        by: decide::Pauser::Engine,
        why: why.map(str::to_string),
        waits_for: vec![],
        batch: None,
    });
}

/// A paused work whose research, run during the pause by an owner message that asks for a change, then sees the pause
/// made again while its round is under way (the engine accepts a pause of a paused work, as one that updates its
/// reason): gives the work and that round, with the owner's asking message.
fn repaused_during_a_paused_round() -> (Sim, support::Given, &'static str) {
    use work::talk::Who;
    let (mut sim, review) = until("R1");
    tried(&mut sim, &review);
    pause(&mut sim, None);
    sim.hands_in(&review, &RESEARCHED);
    assert!(sim.round().is_none());
    let asks = "Check the premises again.";
    sim.take(item_message(Who::Owner, "engineer", asks));
    let paused = sim.round().expect("the research ran before the pause");
    let input = sim.enter(&paused, true);
    assert!(
        input.text.contains("The work is held back: change nothing."),
        "{}",
        test_support::cut(&input.text, 3_000)
    );
    sim.tries(&paused, 1, input.fills);
    // The work stays paused throughout: no letting on comes between the two pauses.
    pause(&mut sim, Some("Waiting for the owner's look at the premises."));
    assert!(decide::paused(&sim.work.records));
    (sim, paused, asks)
}

// Decision a-held-back-work-holds-an-answer-and-answers-messages and acceptance 11: a run begun during the pause
// replies and changes nothing, and a write of it is sent back. The run below began while the work was paused, and the
// work has stayed paused since; the engine only made the pause again (as an updated reason does). The run did not begin
// before the pause, so it still may change nothing, and its write is sent back for that, naming the block it wrote.
// Fails where the later pause makes the run count as begun before it: the return is then sent back for no change made
// while paused.
#[test]
fn a_run_begun_during_a_pause_changes_nothing_after_the_pause_is_made_again() {
    let (mut sim, paused, _) = repaused_during_a_paused_round();
    sim.replies(paused.run, "I will check them once the work goes on.");
    let changed_plan = vec![handed("plan_owner", "Greet by first name.", None)];
    sim.returns(&paused, Came::works(vec![], changed_plan), 0);
    assert_eq!(
        sim.versions("plan_owner").len(),
        1,
        "a run begun during the pause changed the plan because the pause was made again"
    );
    let again = sim.round().expect("the write is sent back");
    assert_eq!(again.run, paused.run);
    let given = sim.work.given.get(&(again.run, again.number));
    let changed = decide::run::Unmet::ChangedWhileHeldBack {
        blocks: vec!["plan_owner".into()],
    };
    assert!(
        matches!(given, Some(work::Given::SentBack(unmet)) if unmet.contains(&changed)),
        "{given:?}"
    );
}

// The same run is given a second owner message by a hook while the pause stands. The header follows when the run
// began (decision a-message-says-what-to-do-with-it): it began during the pause, so the message says the work is held
// back, not that the round should do the work it asks for. Fails where the later pause gives it the ordinary header.
#[test]
fn a_run_begun_during_a_pause_is_told_the_work_is_paused_after_the_pause_is_made_again() {
    use work::talk::Who;
    let (mut sim, _, _) = repaused_during_a_paused_round();
    let effects = sim.take(item_message(Who::Owner, "engineer", "Also look at the second premise."));
    let told = tellings(&effects);
    assert_eq!(told.len(), 1, "the round under way is told the second message");
    let message = "Message 2, from owner to engineer. Reply now with `conversation`. The work is \
                   held back: change nothing.\n\nAlso look at the second premise.";
    assert!(told[0].entry.contains(message), "{}", told[0].entry);
}

#[test]
fn a_line_takes_each_bounded_prefix_before_moving_on() {
    use work::talk::Who;
    let (mut sim, review) = until("P1");
    tried(&mut sim, &review);
    let requests = ["Alpha request", "Beta request", "Gamma request", "Delta request"];
    for request in requests {
        sim.take(item_message(Who::Architect, "engineer", request));
    }
    sim.hands_in(&review, &[("plan_ok", "", Some("yes"))]);
    for part in requests.chunks(3) {
        let round = sim.round().expect("the next prefix");
        let input = sim.enter(&round, true);
        for request in requests {
            assert_eq!(
                input.text.matches(request).count(),
                usize::from(part.contains(&request)),
                "{request}"
            );
        }
        sim.tries(&round, 1, input.fills);
        sim.hands_in(&round, &[]);
    }
    assert_eq!(sim.round().expect("review continues").cell.as_str(), "P2");
}

// T4 has run but a new review changes its condition while its line holds an agent's message. The message cannot start
// a different cell of that line for the first time during a pause: the tester's messages task, which watches the
// agents' messages alone, handles it once the work is let on. The owner speaks to no line that tests (principle
// who-asks-can-be-spoken-to), so the owner's message to it is refused. Fails where the owner can write to the tester,
// or where the tester's messages task runs under the pause or not at all.
#[test]
fn when_testing_stops_the_tester_handles_accepted_messages_only_after_release() {
    use work::talk::Who;
    // Let the original review pass so T4 actually runs. Its new tests then
    // change the input of the review and send the work through T2 again.
    let (mut sim, _) = until("T1");
    let mut tested = false;
    let review = loop {
        let round = sim.round().expect("review or testing");
        let outputs = match round.cell.as_str() {
            "T1" => vec![("review_ok", "", Some("yes"))],
            "T2" if tested => break round,
            "T2" => vec![("test_ok", "", Some("yes")), ("needs_testing", "", Some("yes"))],
            "T3" => vec![("design_ok", "", Some("yes"))],
            "T4" if !tested => {
                tested = true;
                vec![("tests", "Tested the greeting.", None), ("testing_ok", "", Some("yes"))]
            }
            other => panic!("unexpected {other} before renewed review"),
        };
        tried(&mut sim, &round);
        sim.hands_in(&round, &outputs);
    };
    assert_eq!(sim.versions("testing_ok").len(), 1);
    tried(&mut sim, &review);
    sim.take(item_message(Who::Architect, "tester", "Check the old report."));
    let refused = sim.try_take(item_message(Who::Owner, "tester", "What was tested?"));
    assert_eq!(
        refused.map(|_| ()),
        Err(engine::Refused::NoOneSpokenTo(NoOne::NoneOfTheLine("tester".into())))
    );
    assert_eq!(sim.work.talked.len(), 1, "the refused message was kept");
    sim.take(Event::Paused {
        by: decide::Pauser::Engine,
        why: None,
        waits_for: vec![],
        batch: None,
    });
    sim.hands_in(
        &review,
        &[("test_ok", "", Some("yes")), ("needs_testing", "", Some("no"))],
    );
    assert!(sim.round().is_none(), "the pause forbids a first round on the new task");
    let line = To::Line("tester".to_string());
    assert!(agents_receiver(&sim, line.clone()).is_err());
    let prior = sim.versions("testing_ok").len();
    sim.take(Event::Resumed);
    loop {
        let round = sim.round().expect("messages must be delivered before the work ends");
        match round.cell.as_str() {
            "T3" => {
                tried(&mut sim, &round);
                sim.hands_in(&round, &[("design_ok", "", Some("yes"))]);
            }
            "T5" => {
                assert_eq!(sim.line(&round), "tester");
                assert!(sim.cell(&round).reads_only && !sim.cell(&round).tests_only);
                assert!(
                    agents_receiver(&sim, line).is_err(),
                    "handling old messages must not open the line"
                );
                let input = sim.enter(&round, false);
                assert!(input.text.contains("Check the old report."), "{}", input.text);
                sim.tries(&round, 1, input.fills);
                sim.hands_in(&round, &[]);
                break;
            }
            other => panic!("{other} ran before the tester handled the accepted messages"),
        }
    }
    assert_eq!(sim.versions("testing_ok").len(), prior);
    assert!(
        sim.round()
            .is_none_or(|r| sim.cell(&r).line.as_deref() != Some("tester"))
    );
}

// The limit is a number of paid deliveries, independent of the number of entries in a delivery, each of messages written
// after the line was given the one before. At the limit the messages begin no run of their own: the other work goes on,
// and the next run the line has for something else is given them.
#[test]
fn fresh_messages_stop_beginning_runs_at_the_receiving_lines_limit_and_ride_on_the_next() {
    use work::talk::Who;
    let (mut sim, review) = until("P1");
    tried(&mut sim, &review);
    let say = |sim: &mut Sim, n: u32| {
        sim.take(item_message(Who::Architect, "engineer", &format!("Request {n}.")));
    };
    for n in 1..=3 {
        say(&mut sim, n);
    }
    sim.hands_in(&review, &[("plan_ok", "", Some("yes"))]);
    for n in [1, 4, 7] {
        let run = sim.round().expect("a paid delivery");
        let input = sim.enter(&run, true);
        assert!(input.text.contains(&format!("Request {n}.")));
        assert!(!input.text.contains(&format!("Request {}.", n + 3)));
        sim.tries(&run, 1, input.fills);
        for next in n + 3..=(n + 5).min(11) {
            say(&mut sim, next);
        }
        sim.hands_in(&run, &[]);
    }
    let other = sim.round().expect("the review of the plan against the tree goes on");
    assert_eq!(other.cell.as_str(), "P2");
    sim.take(item_message(Who::Owner, "engineer", "What is waiting?"));
    tried(&mut sim, &other);
    sim.hands_in(&other, &[("tree_ok", "", Some("yes"))]);
    let run = sim.round().expect("the owner's words run the line");
    assert_eq!(sim.line(&run), "engineer");
    let text = sim.enter(&run, true).text;
    assert!(text.contains("What is waiting?"), "{text}");
    assert!(text.contains("Request 10.") && text.contains("Request 11."), "{text}");
}

#[test]
fn a_second_senders_message_begins_a_run_that_is_given_the_first_senders_too() {
    use work::talk::Who;
    let (mut sim, review) = until("P1");
    tried(&mut sim, &review);
    let checks = |sim: &mut Sim| {
        for _ in 0..3 {
            sim.take(item_message(Who::Architect, "engineer", "One more check."));
        }
    };
    checks(&mut sim);
    sim.hands_in(&review, &[("plan_ok", "", Some("yes"))]);
    for delivery in 1..=3 {
        let run = sim.round().expect("an architect delivery");
        tried(&mut sim, &run);
        if delivery < 3 {
            checks(&mut sim);
        } else {
            sim.take(item_message(
                Who::Line("plan_reviewer".into()),
                "engineer",
                "A different check.",
            ));
            sim.take(item_message(Who::Architect, "engineer", "Beyond the allowance."));
        }
        sim.hands_in(&run, &[]);
    }
    let run = sim.round().expect("the reviewer still has its allowance");
    let input = sim.enter(&run, true);
    assert!(input.text.contains("A different check."));
    assert!(input.text.contains("Beyond the allowance."), "{}", input.text);
    sim.tries(&run, 1, input.fills);
    sim.hands_in(&run, &[]);
    let other = sim.round().expect("the review of the plan against the tree goes on");
    assert_eq!(other.cell.as_str(), "P2");
}

// Fails where the message an editor is filled with, after the check it was sent during has passed, leaves out that the
// check passed, that the request blocks the merge or that the change is to be checked again.
#[test]
fn an_editor_filled_after_a_pass_is_told_of_it_with_the_architects_request() {
    let (mut sim, mut round) = until("I1");
    sim.wrote(
        "lot",
        "Checked and merged together, in this order: W1.",
        None,
        Outsider::Outside,
    );
    loop {
        let blocks: &[(&str, &str, Option<&str>)] = match round.cell.as_str() {
            "I1" => &[
                ("code", "abc", None),
                ("title", "Add the name", None),
                ("evidence", "It shows.", None),
            ],
            "I2" => &[],
            "T1" => &[("review_ok", "", Some("yes"))],
            "T2" => &[("test_ok", "", Some("yes")), ("needs_testing", "", Some("no"))],
            "T3" => &[("design_ok", "", Some("yes"))],
            "M5" => break,
            other => panic!("{other} is entered before the check"),
        };
        tried(&mut sim, &round);
        sim.hands_in(&round, blocks);
        round = sim.round().expect("a round is given");
    }
    sim.take(Event::LotChecked {
        check: work::LotCheck {
            run: round.run,
            works: vec![1],
            commit: "c0ffee".to_string(),
            judged: "c0ffee".to_string(),
            outcome: work::LotOutcome::Passed,
            steps: 1,
        },
    });
    sim.take(Event::Talked {
        who: work::talk::Who::Architect,
        to: work::talk::Who::Line("engineer".into()),
        after: 0,
        text: "Keep the greeting short.".to_string(),
    });
    sim.hands_in(&round, &[("checked", "", Some("yes"))]);
    let editor = sim.round().expect("the editor is entered");
    assert_eq!(editor.cell.as_str(), "I1");
    let entered = sim.enter(&editor, sim.begins(&editor));
    assert!(
        entered
            .text
            .contains("Merge check passed. Request blocks merge. Edits need rechecking."),
        "{}",
        test_support::cut(&entered.text, 4_000)
    );
}

#[test]
fn a_running_engineer_line_receives_the_main_notice_at_implementation() {
    let (sim, round) = until("I1");
    assert!(!sim.begins(&round), "the engineer line has already run");
    let reminder = "Merge main only to resolve a conflict or use a needed change.";
    let entered = sim.enter_with_notice(&round, false, Some((1, reminder)));
    assert!(entered.text.contains(reminder));
}
