//! The walk against the independent reading of the records (crate `reading`, written from the design document
//! `data-and-context`, 5, 9, 10, 36 and 39 and decision `meaning-told-by-the-writer`, calling none of the walk), on
//! random histories. The walk finds what is new to a cell and the version the cell last worked from through lists kept
//! of the versions that can change a block's meaning and of each cell's own writes, so a wrong bound of such a list
//! shows only on a history that puts a write where the bound is wrong: a write over a version it did not see, an empty
//! text, a value that comes back, a point of a judge the owner ruled on before and after the cell's own answers. The
//! histories are made of every kind of write a block can have, and after each step the walk and the reading must agree
//! on what is new to each cell, on what a run is started for and on whether anything runs.

use decide::{Outsider, Verdict};
use reading::{Reading, Reason, Rest};

use super::*;

/// A source of numbers that is the same on every run: the histories are tried again identically.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % n as u64).expect("a number below n")
    }

    fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }
}

/// A plan that the owner's words and a request run, a build that answers a review in a dialogue and may send back to the
/// plan, the review whose verdict rules its dialogue, and a report that reads what is built.
fn work(limit: u32) -> World {
    let mut review = cell("review", &["code", "opinions"], &["verdict", "opinions"]);
    review.verdicts = BTreeMap::from([(
        "verdict".into(),
        Verdict {
            fails: "no".to_string(),
            dialogue: "opinions".into(),
        },
    )]);
    let mut w = World::with_gate(vec![
        cell("plan", &["request", "words"], &["plan", "pick"]),
        with_limit(
            limit,
            cell("build", &["plan", "opinions", "pick"], &["code", "opinions", "request"]),
        ),
        review,
        cell("report", &["code", "pick"], &["note"]),
    ]);
    w.dialogue("words");
    w
}

/// A person writes nothing into the block.
fn person_writes_nothing(w: &mut World, block: &str) {
    let at = w.tick();
    w.records.push_written(Written {
        block: block.into(),
        by: Outsider::Person,
        matters: true,
        value: None,
        said_to: None,
        empty: true,
        at,
    });
}

const PROSE: [&str; 5] = ["request", "plan", "code", "opinions", "note"];

/// One step of a history: something is written from outside, or the cell the walk runs runs and finishes with some of
/// its outputs written, each as it may be written, having dealt with some of what ran it.
fn step(w: &mut World, rng: &mut Rng) -> String {
    let block = PROSE[rng.below(PROSE.len())];
    let value = ["a", "b"][rng.below(2)];
    match rng.below(16) {
        0 | 1 => {
            w.person_writes(block);
            format!("person writes {block}")
        }
        2 => {
            w.person_writes_not_mattering(block);
            format!("person writes {block} as not mattering")
        }
        3 => {
            w.outside_writes(block);
            format!("outside writes {block}")
        }
        4 => {
            w.outside_writes_not_mattering(block);
            format!("outside writes {block} as not mattering")
        }
        5 => {
            w.person_sets("pick", value);
            format!("person sets pick {value}")
        }
        6 => {
            w.person_confirms("pick", value);
            format!("person confirms pick {value}")
        }
        7 => {
            w.person_sets("verdict", ["yes", "no"][rng.below(2)]);
            "person sets the verdict".to_string()
        }
        8 => {
            person_writes_nothing(w, ["request", "words"][rng.below(2)]);
            "person writes nothing".to_string()
        }
        9 => {
            w.person_writes("words");
            "person writes words".to_string()
        }
        _ => {
            let Decision::Run { cell, .. } = w.decide() else {
                return "no run".to_string();
            };
            w.start(cell.as_str());
            let outputs: Vec<String> = (w.flow.cells().iter())
                .find(|c| c.id == cell)
                .map(|c| c.outputs.iter().map(|b| b.0.clone()).collect())
                .expect("the cell is in the flow");
            // What is written from outside while the round is under way is a version the round was not told of, which its
            // own write may then keep or change over.
            let mut meanwhile = Vec::new();
            for output in &outputs {
                if !rng.chance(35) {
                    continue;
                }
                match (output.as_str(), rng.below(4)) {
                    ("pick" | "verdict", _) => {
                        w.person_sets(output, if output == "pick" { "a" } else { "yes" });
                    }
                    (_, 0) => {
                        w.person_writes(output);
                    }
                    (_, 1) => {
                        w.person_writes_not_mattering(output);
                    }
                    (_, 2) => {
                        w.outside_writes_not_mattering(output);
                    }
                    _ => {
                        w.outside_writes(output);
                    }
                }
                meanwhile.push(output.clone());
            }
            let mut said = Vec::new();
            for output in &outputs {
                if rng.chance(30) {
                    continue;
                }
                let says = match (output.as_str(), rng.below(6)) {
                    ("pick" | "verdict", 0) => Matters,
                    ("pick", _) => Value(["a", "b"][rng.below(2)]),
                    ("verdict", _) => Value(["yes", "no"][rng.below(2)]),
                    (_, 0 | 1) => DoesNotMatter,
                    (_, 2) => Nothing,
                    _ => Matters,
                };
                said.push((output.clone(), says));
            }
            let ran = w.ran_by(cell.as_str());
            let dealt: Vec<&str> = (ran.iter()).filter(|_| rng.chance(85)).map(String::as_str).collect();
            let writes: Vec<(&str, support::Says)> = said.iter().map(|(b, s)| (b.as_str(), *s)).collect();
            w.finish_dealing(cell.as_str(), &dealt, &writes);
            let shown: Vec<String> = (said.iter())
                .map(|(block, says)| {
                    let how = match says {
                        Matters => "matters".to_string(),
                        DoesNotMatter => "does not matter".to_string(),
                        Nothing => "nothing".to_string(),
                        Value(v) => format!("value {v}"),
                    };
                    format!("{block} ({how})")
                })
                .collect();
            format!("{cell} runs, dealing with {dealt:?}, with {meanwhile:?} written meanwhile, writing {shown:?}")
        }
    }
}

/// What is new to each cell, why the cell the walk runs runs, and whether anything runs, as the walk and as the
/// independent reading give them.
fn agree(w: &mut World, trace: &[String]) {
    let place = w.tick();
    let reading = Reading::new(&w.flow, &w.records);
    let changed = |reasons: Vec<Reason>| -> Vec<Reason> {
        (reasons.into_iter())
            .filter(|r| matches!(r, Reason::Changed { .. }))
            .collect()
    };
    for c in w.flow.cells() {
        if !decide::applies(&w.flow, &w.records, &c.id) {
            continue;
        }
        let read: Vec<BlockId> = (changed(reading.reasons(c, place)).into_iter())
            .filter_map(|r| match r {
                Reason::Changed { block, .. } => Some(block),
                Reason::Results { .. } => None,
            })
            .collect();
        assert_eq!(
            decide::new_to(&w.flow, &w.records, &c.id),
            read,
            "what is new to {} after {trace:#?}",
            c.id
        );
    }
    let decision = w.decide();
    match &decision {
        Decision::Run { cell, because, .. } => {
            let c = (w.flow.cells().iter())
                .find(|c| &c.id == cell)
                .expect("a cell of the flow");
            let walked: Vec<Reason> = (because.iter())
                .map(|cause| match cause {
                    Cause::Changed { block, was, worked, .. } => Reason::Changed {
                        block: block.clone(),
                        was: *was,
                        worked: *worked,
                    },
                    other => panic!("an unexpected cause {other:?}"),
                })
                .collect();
            assert_eq!(
                walked,
                changed(reading.reasons(c, place)),
                "why {cell} runs after {trace:#?}"
            );
            assert_eq!(
                reading.rest(&w.flow),
                Rest::Moving { at: cell.clone() },
                "where the work stands after {trace:#?}"
            );
        }
        other => assert!(
            !matches!(reading.rest(&w.flow), Rest::Moving { .. }),
            "the walk decides {other:?}, the reading finds the work moving, after {trace:#?}"
        ),
    }
}

#[test]
fn what_is_new_to_each_cell_and_what_a_run_was_told_are_what_the_independent_reading_gives_on_random_histories() {
    for seed in 0..40 {
        let mut rng = Rng::new(seed);
        // Some histories have a cell that is sent back to its limit, whose way round is read from who wrote what is new.
        let mut w = work([2, 3, 5][rng.below(3)]);
        let mut trace = Vec::new();
        for _ in 0..12 {
            let done = step(&mut w, &mut rng);
            trace.push(done);
            agree(&mut w, &trace);
        }
    }
}

// Design document `data-and-context`, 10 and 39: what a cell last worked from is the latest of what it consumed, what it
// wrote and what the owner ruled on, so where the judge wrote two points before the owner ruled, and the cell, which did
// not run between, then has a version new to it, it worked from the later point. The implementation is skipped while the
// review writes its two points; the independent reading and the walk both name the second.
#[test]
fn a_cell_has_worked_from_the_latest_of_two_points_a_judge_wrote_before_the_owner_ruled_on_them() {
    let mut review = cell("review", &["code", "opinions"], &["verdict", "opinions"]);
    review.verdicts = BTreeMap::from([(
        "verdict".into(),
        Verdict {
            fails: "no".to_string(),
            dialogue: "opinions".into(),
        },
    )]);
    let implement = when(
        "mode",
        "on",
        cell("implement", &["plan", "opinions"], &["code", "opinions"]),
    );
    let mut w = World::with_gate(vec![implement, review]);
    w.person_sets("mode", "on");
    w.person_writes("plan");
    w.run("implement", &[("code", Matters)]);
    w.person_sets("mode", "off");
    let first = w.run("review", &[("verdict", Value("no")), ("opinions", Matters)]);
    w.person_writes("code");
    let second = w.run("review", &[("verdict", Value("no")), ("opinions", Matters)]);
    w.person_sets("verdict", "yes");
    w.person_sets("mode", "on");
    w.person_writes("opinions");
    assert!(second > first);
    let place = w.tick();
    let implement = (w.flow.cells().iter()).find(|c| c.id.as_str() == "implement").unwrap();
    let read = Reading::new(&w.flow, &w.records).reasons(implement, place);
    let Decision::Run { because, .. } = w.decide() else {
        panic!("the walk runs nothing: {:?}", w.decide())
    };
    assert_eq!(because, vec![changed_worked("opinions", None, Some(second), false)]);
    assert_eq!(
        read,
        vec![Reason::Changed {
            block: "opinions".into(),
            was: None,
            worked: Some(second)
        }]
    );
}
