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

// A search that looks for each cell's first entry ends as soon as every agent's cell was entered for the first time, with
// a witness of each such entry, which the first situation of a cell is, and not at the bounds of the search of every
// line; one bounded too tightly to enter a cell has no first situation of it, which is said, not made up. Fails where it
// runs on to the bounds, finds a cell's first entry as another entry, or gives a situation for a cell it did not
// enter. The small flow: a few dozen rounds.
#[test]
fn a_search_for_first_entries_ends_once_each_cell_was_entered_and_gives_a_situation_only_for_a_cell_it_entered() {
    let sim = support::small();
    let found = witness::search_firsts(&sim.flow, &sim.words, &sim.compared, None, &witness::BOUNDS);
    assert_eq!(found.ended, "each cell was entered for the first time");
    let agents: Vec<_> = sim.flow.cells.iter().filter(|c| c.kind == flow::Kind::Agent).collect();
    assert!(!agents.is_empty());
    for cell in &agents {
        let named = context::situations::first(&found, cell).expect("the cell's first entry was found");
        assert_eq!(named.entry, Entry::First, "{}", cell.id);
        assert_eq!(found.witnesses[named.witness].cell, cell.id);
    }
    let tight = witness::Bounds {
        rounds: 2,
        plateau: 2,
        archive: 10,
        draws: 1,
    };
    let short = witness::search_firsts(&sim.flow, &sim.words, &sim.compared, None, &tight);
    let missing: Vec<_> = (agents.iter())
        .filter(|cell| context::situations::first(&short, cell).is_none())
        .collect();
    assert!(!missing.is_empty(), "two rounds do not enter every cell");
}
