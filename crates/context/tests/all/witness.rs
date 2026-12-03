//! A script of the search of situations (`context::witness`), run again on a fresh work of the small flow: how each round
//! it carries out enters its cell's session, which names the situations the tool writes, and that a script run again
//! carries out the same rounds in the same situations.

use crate::support;

use context::witness::{self, Action, Carry, Entry, Fate, Hand};

/// A return that hands in every block its cell may write.
const ALL: Carry = Carry {
    hand: Hand::All,
    ..Carry::PLAIN
};

fn write(block: &str) -> Action {
    Action::Write {
        block: block.to_string(),
        value: None,
    }
}

/// The plan, the build and the review each entered first; the engineer's line begun anew while the review runs; the
/// build entered first in the new session, then the plan after it, whose round compacts the session; then the build
/// again.
fn script() -> Vec<Action> {
    vec![
        write("request"),
        Action::Carry(ALL),
        Action::Carry(ALL),
        Action::Reopen {
            line: "engineer".to_string(),
        },
        Action::Carry(Carry::PLAIN),
        write("plan"),
        Action::Carry(ALL),
        Action::Carry(Carry::PLAIN),
        write("request"),
        Action::Carry(Carry {
            fate: Fate::Compacts,
            ..ALL
        }),
        Action::Carry(ALL),
    ]
}

// A round enters its cell's session first, later in the session it was entered in before, as the first of a session
// begun anew since, after another cell of its line was entered in such a session, or after the session was compacted:
// the situations the tool writes are named by it. Fails where one of them is told as another.
#[test]
fn a_script_run_again_enters_each_round_as_its_cells_earlier_rounds_and_its_lines_sessions_say() {
    let sim = support::small();
    let sights = witness::replay(&sim.flow, &sim.words, &sim.compared, &script()).expect("the script runs");
    let entries: Vec<(&str, Entry)> = sights.iter().map(|s| (s.cell.as_str(), s.entry)).collect();
    assert_eq!(
        entries,
        [
            ("plan", Entry::First),
            ("build", Entry::First),
            ("review", Entry::First),
            ("build", Entry::Reopened),
            ("review", Entry::Later),
            ("plan", Entry::ReopenedAfterRead),
            ("build", Entry::Compacted),
        ]
    );
}

// Scripts run together, those that begin alike sharing the work they begin with, carry out the rounds each carries out
// alone, in the same situations: a situation written is the round its script carries out. Fails where a script run
// beside another that begins alike is carried on from a work the other changed.
#[test]
fn scripts_run_together_carry_out_the_rounds_each_carries_out_alone() {
    let sim = support::small();
    let whole = script();
    let scripts: Vec<&[Action]> = vec![&whole, &whole[..4], &whole[..9]];
    let together = witness::replay_all(&sim.flow, &sim.words, &sim.compared, &scripts);
    for (script, ran) in scripts.iter().zip(together) {
        let alone = witness::replay(&sim.flow, &sim.words, &sim.compared, script).expect("the script runs");
        let ran = ran.expect("the script runs beside the others");
        let seen = |sights: &[witness::Sight]| -> Vec<(String, Entry, context::Situation)> {
            (sights.iter())
                .map(|s| (s.cell.to_string(), s.entry, s.situation.clone()))
                .collect()
        };
        assert_eq!(seen(&ran), seen(&alone), "{} actions", script.len());
    }
}

#[test]
fn scratch_search_time() {
    let flow = support::engineer();
    let words = flow::agents::read(&support::root()).expect("the words are read");
    let bounds = witness::Bounds {
        rounds: 3000,
        plateau: 750,
        archive: 1000,
        draws: 8,
    };
    let began = std::time::Instant::now();
    let found = witness::search(&flow, &words, &support::compared(), None, &bounds);
    let total = began.elapsed().as_secs_f64();
    let spent: Vec<String> = witness::spent()
        .iter()
        .map(|(what, took)| format!("{what} {:.3}", took.as_secs_f64()))
        .collect();
    panic!("SCRATCH search: {} rounds, {} kept, total {total:.3} s; spent: {}", found.rounds, found.kept, spent.join(", "));
}
