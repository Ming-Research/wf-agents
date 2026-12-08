//! What the carrier works out for a round before the round is entered (`context::needs`): of a block of test results
//! the cell is given, the versions the kind it is given in may give whole or compare from, and none other; and of a
//! round given results, the calls whose results its run's rounds are given.

use crate::support;

use decide::{BlockId, Outsider, Seq};
use engine::Event;
use support::{Sim, carry};

/// A flow of one cell, `look`, on the line `one`, run by `check`, which holds what the CI found of the tests and is
/// written by the owner, and given it in this kind, as its file writes it.
fn checked(kind: &str) -> flow::Compiled {
    let flow = "name = \"checked\"\norder = [\"look\"]\n\n[limits]\nruns = 1000\nreturns = 1000\ncalls = 1000\n";
    let files = test_support::texts(&[
        ("lines/one.toml", ""),
        ("blocks/check.toml", "from = \"owner\"\nholds_test_results = true\n"),
    ]);
    let look = format!(
        "title = \"Look\"\nkind = \"agent\"\neffort = \"high\"\nline = \"one\"\ntask = \"Look.\"\n\
         watches = [\"check\"]\noutputs = []\n\n[kinds]\ncheck = {kind}\n"
    );
    let source = flow::Source {
        flow: flow.to_string(),
        cells: [("look".to_string(), look)].into(),
        files,
    };
    flow::compile(&source, &flow::Has::default()).expect("the flow compiles")
}

/// A work of the flow with the check given in this kind, the owner having written the check three times, each read by
/// a round of `look` but the last, whose round is given and not carried out.
fn written_three_times(kind: &str) -> (Sim, support::Given) {
    let mut sim = support::sim_of(checked(kind), support::words());
    for n in 1..=3 {
        sim.take(Event::Wrote {
            block: BlockId::from("check"),
            by: Outsider::Person,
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
// alone; the latest and the one its cell last worked from; or every one. Fails where a version no entry of the round
// can give is named, which the carrier would cut for nothing at every round, or where one an entry gives is left out,
// which the round would then be given whole.
#[test]
fn the_versions_of_test_results_a_round_needs_are_those_its_kind_gives() {
    for (kind, expected) in [
        ("\"latest\"", [3].as_slice()),
        ("\"last_and_latest\"", &[2, 3]),
        ("\"all\"", &[1, 2, 3]),
    ] {
        let (sim, round) = written_three_times(kind);
        let all = decide::version_places(&sim.work.records, &BlockId::from("check"), None);
        assert_eq!(all.len(), 3, "the check was written three times");
        let needs = context::needs(&sim.flow, &sim.work, round.run, round.number, &sim.compared);
        let versions: Vec<Seq> = needs.versions.iter().map(|(_, at)| *at).collect();
        let expected: Vec<Seq> = expected.iter().map(|n| all[n - 1]).collect();
        assert_eq!(versions, expected, "the versions needed of a check given as {kind}");
        assert!(needs.calls.is_empty() && needs.since.is_empty(), "{needs:?}");
    }
}
