//! The observations a run keeps, and the text of each as what came back of its round holds it.

use std::collections::BTreeMap;

use decide::RunId;
use work::observations::{kept, text};
use work::{Back, Observed, Said, Work};

/// What a return that said these observations came back as.
fn returned(observations: &[&str]) -> Back {
    Back::Returned {
        dealt_with: Vec::new(),
        handed: Vec::new(),
        asks: Vec::new(),
        found: Vec::new(),
        said: Box::new(Said {
            observations: observations.iter().map(|o| o.to_string()).collect(),
            ..Said::default()
        }),
        engine: Vec::new(),
        waits_for: None,
        read: Vec::new(),
        seen: Vec::new(),
        protected: BTreeMap::new(),
        expected: BTreeMap::new(),
    }
}

// The text of an observation is the one its return holds at its place, counting from one, and none for a place the
// return lacks, for a round the work holds no return of, or for a round that came back with no return. The oracle is
// the list the run keeps, which names each observation by that place. Fails where a text is taken from another place,
// where a place past the end gives a text, or where a round that is no return gives one.
#[test]
fn the_text_of_an_observation_is_the_one_its_return_holds_at_its_place() {
    let run = RunId(3);
    let mut work = Work::default();
    work.back.insert((run, 1), returned(&["First.", "Second."]).into());
    work.back.insert((run, 2), Back::Asked(Vec::new()).into());
    work.back.insert((run, 3), returned(&["Third."]).into());
    let found: Vec<(usize, usize, Option<&str>)> = (kept(&work, run).iter())
        .map(|o| (o.round, o.n, text(&work, o)))
        .collect();
    assert_eq!(
        found,
        [(1, 1, Some("First.")), (1, 2, Some("Second.")), (3, 1, Some("Third."))]
    );
    for (round, n) in [(1, 0), (1, 3), (2, 1), (4, 1)] {
        let lacking = Observed { run, round, n };
        assert_eq!(text(&work, &lacking), None, "round {round}, place {n}");
    }
}
