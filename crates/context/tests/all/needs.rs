//! What the carrier works out for a round before the round is entered (`context::needs`): of a block of test results
//! the cell is given, the versions the kind it is given in may give whole or compare from, and none other; of a round
//! given results, the calls whose results its run's rounds are given; and of each datum the carrier compares itself,
//! each version what changed may be told from. Each test holds that every entry of the round, in its session as it
//! stands and anew, reads nothing of these that the needs do not name.

use std::collections::BTreeSet;

use crate::support;

use context::{Entered, Needs};
use decide::{BlockId, Outsider, Seq};
use engine::{Ask, Came, Event, Fill};
use support::{Sim, carry};

/// The round entered in its session as it stands and anew, the sim working out what changed from the versions the
/// needs name alone ([`Sim::changes`]).
fn both_entries(sim: &Sim, round: &support::Given) -> [Entered; 2] {
    [sim.enter(round, false), sim.enter(round, true)]
}

/// Holds that what the entries fill names no version of a block of test results, no call's result and no change of a
/// compared datum that the needs leave out.
fn covered(needs: &Needs, entries: &[Entered], tests: &str) {
    for entered in entries {
        for fill in &entered.fills {
            match fill {
                Fill::Whole { block, version } if block.as_str() == tests => {
                    assert!(
                        needs.versions.contains(&(block.clone(), *version)),
                        "{fill:?} of {needs:?}"
                    );
                }
                Fill::Change { block, since, .. } if block.as_str() == tests => {
                    assert!(
                        needs.versions.contains(&(block.clone(), *since)),
                        "{fill:?} of {needs:?}"
                    );
                }
                Fill::Results(calls) => {
                    assert!(
                        calls.iter().all(|call| needs.calls.contains(call)),
                        "{fill:?} of {needs:?}"
                    );
                }
                _ => {}
            }
        }
    }
}

/// A flow of one cell, `look`, on the line `one`, run by `check`, which holds what the CI found of the tests, each
/// version an entry beside those before it, written from outside by `ci`, and given it in this kind, as its file writes
/// it.
fn checked(kind: &str) -> flow::Compiled {
    let flow = "name = \"checked\"\norder = [\"look\"]\n\n[limits]\nruns = 1000\nreturns = 1000\ncalls = 1000\nleaves = 1000\n";
    let files = test_support::texts(&[
        ("lines/one.toml", ""),
        (
            "blocks/check.toml",
            "from = \"ci\"\nholds_test_results = true\nrecords_entries = true\n",
        ),
    ]);
    let look = format!(
        "title = \"Look\"\nkind = \"agent\"\nline = \"one\"\ntask = \"Look.\"\n\
         watches = [\"check\"]\noutputs = []\n\n[kinds]\ncheck = {kind}\n"
    );
    let source = flow::Source {
        flow: flow.to_string(),
        cells: [("look".to_string(), look)].into(),
        files,
    };
    let has = flow::Has {
        sources: ["ci".to_string()].into(),
        ..flow::Has::default()
    };
    flow::compile(&source, &has).expect("the flow compiles")
}

/// A work of the flow with the check given in this kind, the CI having written the check three times, each read by a
/// round of `look` but the last, whose round is given and not carried out.
fn written_three_times(kind: &str) -> (Sim, support::Given) {
    let mut sim = support::sim_of(checked(kind), support::words());
    for n in 1..=3 {
        sim.take(Event::Wrote {
            block: BlockId::from("check"),
            by: Outsider::Outside,
            content: format!("The run {n} of the tests."),
            matters: true,
            value: None,
        });
        if n < 3 {
            carry(&mut sim, &[]);
        }
    }
    let round = sim.round().expect("the third round is given");
    (sim, round)
}

// The versions of a block of test results a round needs cut are those the kind it is given in may give: the latest
// alone; the latest and the one its cell last worked from; every one; the latest two; or those new to the cell. And
// each version either entry of the round fills is among them. Fails where a version no entry of the round can give is
// named, which the carrier would cut for nothing at every round, or where one an entry gives is left out, which the
// round would then be given uncut.
#[test]
fn the_versions_of_test_results_a_round_needs_are_those_its_kind_gives() {
    for (kind, expected) in [
        ("\"latest\"", [3].as_slice()),
        ("\"last_and_latest\"", &[2, 3]),
        ("\"all\"", &[1, 2, 3]),
        ("{ latest_entries = 2 }", &[2, 3]),
        ("{ new_entries = 2 }", &[3]),
    ] {
        let (sim, round) = written_three_times(kind);
        let all = decide::version_places(&sim.work.records, &BlockId::from("check"), None);
        assert_eq!(all.len(), 3, "the check was written three times");
        let needs = context::needs(&sim.flow, &sim.work, round.run, round.number, &sim.compared);
        let versions: Vec<Seq> = needs.versions.iter().map(|(_, at)| *at).collect();
        let expected: Vec<Seq> = expected.iter().map(|n| all[n - 1]).collect();
        assert_eq!(versions, expected, "the versions needed of a check given as {kind}");
        assert!(needs.calls.is_empty() && needs.since.is_empty(), "{needs:?}");
        covered(&needs, &both_entries(&sim, &round), "check");
    }
}

// A round entered again for the results of the calls its run asked for needs those calls' results, and either entry
// of it fills no other. Fails where the carrier is not told to work out a result the round is given, which the round
// would then be given as the work holds it, not as the tool's file says a message gives it.
#[test]
fn a_round_given_results_needs_the_calls_its_run_asked_for() {
    let mut sim = support::small();
    sim.writes("request", "Greet the user.");
    carry(&mut sim, &[("plan", "Greet by name.", None)]);
    carry(&mut sim, &[("code", "fn greet() {}\n", None)]);
    let round = sim.round().expect("the review is entered");
    let entered = sim.enter(&round, false);
    sim.tries(&round, 1, entered.fills);
    let ask = Ask::Tool {
        name: support::TOOL.to_string(),
        input: "{\"sql\": \"select 1\"}".to_string(),
    };
    sim.returns(&round, Came::asks(vec![ask]), 0);
    let call = sim.calls()[0];
    sim.done(call, "1");
    let round = sim.round().expect("the review is entered for the result");
    let needs = context::needs(&sim.flow, &sim.work, round.run, round.number, &sim.compared);
    assert_eq!(needs.calls, [call]);
    let entries = both_entries(&sim, &round);
    assert!(
        entries[1].fills.contains(&Fill::Results(vec![call])),
        "the round anew is given the result"
    );
    covered(&needs, &entries, "check");
}

// Of a cell given two data the carrier compares itself, the round needs what changed in each from the version its
// session holds, and is told both. Fails where one of the two is left out of the needs, which the round would then be
// given whole in place of what changed.
#[test]
fn a_round_given_two_compared_data_needs_what_changed_in_each() {
    let mut sim = support::small();
    sim.compared = BTreeSet::from([BlockId::from("tree"), BlockId::from("opinions")]);
    sim.writes("tree", "c1 t1");
    sim.writes("request", "Greet the user.");
    carry(&mut sim, &[("plan", "Greet by name.", None)]);
    carry(&mut sim, &[("code", "fn greet() {}\n", None)]);
    carry(
        &mut sim,
        &[("opinions", "Name the error.", None), ("verdict", "no", Some("no"))],
    );
    carry(&mut sim, &[("plan", "Greet by name, and say why.", None)]);
    carry(&mut sim, &[("code", "fn greet() { why(); }\n", None)]);
    sim.writes("tree", "c2 t2");
    carry(
        &mut sim,
        &[("opinions", "Say why first.", None), ("verdict", "no", Some("no"))],
    );
    let round = sim.round().expect("the plan is entered a third time");
    assert_eq!(sim.cell(&round).id.as_str(), "plan");
    let needs = context::needs(&sim.flow, &sim.work, round.run, round.number, &sim.compared);
    let compared: BTreeSet<&str> = needs.since.iter().map(|(block, _)| block.as_str()).collect();
    assert_eq!(compared, BTreeSet::from(["opinions", "tree"]), "{needs:?}");
    let entered = sim.enter(&round, false);
    let changed: BTreeSet<&str> = (entered.fills.iter())
        .filter_map(|fill| match fill {
            Fill::Change { block, since, .. } => {
                assert!(needs.since.contains(&(block.clone(), *since)), "{fill:?} of {needs:?}");
                Some(block.as_str())
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        changed,
        BTreeSet::from(["opinions", "tree"]),
        "what changed is told of both"
    );
}

// A block whose file says the most bytes of a version a message gives (`given_bytes`) is given each version longer than
// that as its beginning and its end, within those bytes and the words around them, with how many bytes are left out; a
// shorter one is given whole. Fails where the end of a long version is not given, where the message holds more of it
// than the block's file allows, or where nothing says that some is left out.
#[test]
fn a_version_longer_than_its_block_allows_is_given_as_its_beginning_and_its_end() {
    let files = test_support::texts(&[
        ("lines/one.toml", ""),
        (
            "blocks/check.toml",
            "from = \"ci\"\nrecords_entries = true\ngiven_bytes = 2000\n",
        ),
    ]);
    let look = "title = \"Look\"\nkind = \"agent\"\nline = \"one\"\ntask = \"Look.\"\n\
                watches = [\"check\"]\noutputs = []\n\n[kinds]\ncheck = { latest_entries = 2 }\n";
    let source = flow::Source {
        flow: "name = \"bounded\"\norder = [\"look\"]\n\n[limits]\nruns = 9\nreturns = 9\ncalls = 9\nleaves = 9\n"
            .to_string(),
        cells: [("look".to_string(), look.to_string())].into(),
        files,
    };
    let has = flow::Has {
        sources: ["ci".to_string()].into(),
        ..flow::Has::default()
    };
    let flow = flow::compile(&source, &has).expect("the flow compiles");
    let mut sim = support::sim_of(flow, support::words());
    let content = format!("the first line\n{}the last line", "a line between them\n".repeat(500));
    sim.take(Event::Wrote {
        block: BlockId::from("check"),
        by: Outsider::Outside,
        content: content.clone(),
        matters: true,
        value: None,
    });
    let round = sim.round().expect("the round is given");
    let text = sim.enter(&round, false).text;
    assert!(
        text.contains("the first line") && text.contains("the last line"),
        "{text}"
    );
    assert!(
        text.contains(&format!("of the {} bytes of `check`", content.len())),
        "{text}"
    );
    assert!(text.len() < 2000 + 1500, "{} bytes", text.len());
    // The block's bound is on what a round is given alone: the tool `version` gives the version whole.
    let at = (sim.work.records.written.iter())
        .find(|written| written.block == BlockId::from("check"))
        .expect("the version")
        .at;
    let asked = context::given_version(&sim.flow, &sim.words, &sim.work, &BlockId::from("check"), at)
        .expect("the version is given");
    assert!(asked.contains(&content), "{} bytes", asked.len());
}
