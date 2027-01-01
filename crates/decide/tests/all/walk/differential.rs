//! The walk against the independent reading of the records (crate `reading`, written from the design document
//! `data-and-context`, 5, 9, 10, 36 and 39 and decision `meaning-told-by-the-writer`, calling none of the walk), on
//! random histories. The walk finds what is new to a cell and the version the cell last worked from through lists kept
//! of the versions that can change a block's meaning and of each cell's own writes, so a wrong bound of such a list
//! shows only on a history that puts a write where the bound is wrong: a write over a version it did not see, an empty
//! text, a value that comes back, a point of a judge the owner ruled on before and after the cell's own answers. The
//! histories are made of every kind of write a block can have, and of questions asked, asked by the engine, asked anew,
//! withdrawn and answered, which hold a cell until something reaches it from before it or from outside the work, and of
//! calls a run asks for and their results, which a cell is owed whether a question holds it or not. After each step the
//! walk and the reading must agree on what is new to each cell, on what a run is started for, entering it as the
//! questions that hold it allow and giving it the results it is owed, and on whether anything runs.

use decide::{CellId, Outsider, Verdict};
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
        exchange: None,
        empty: true,
        at,
    });
}

const PROSE: [&str; 5] = ["request", "plan", "code", "opinions", "note"];

/// The cells of the flow that have a run, in its order.
fn cells_that_ran(w: &World) -> Vec<CellId> {
    (w.flow.cells().iter())
        .map(|c| c.id.clone())
        .filter(|id| w.records.started.iter().any(|s| &s.cell == id))
        .collect()
}

/// The name of a question of this cell, one of two, so that the cell asks the same question anew; the engine's
/// questions are of names of their own.
fn question_name(cell: &CellId, engine: bool, rng: &mut Rng) -> String {
    format!("{cell}-{}{}", if engine { "engine-" } else { "" }, rng.below(2))
}

/// The cell's latest run asks a question of the cell, which the cell waits for most of the time.
fn asks(w: &mut World, cell: &CellId, rng: &mut Rng) -> String {
    let name = question_name(cell, false, rng);
    let waits = rng.chance(80);
    w.questions(cell.as_str(), &name, waits);
    format!("{cell} asks {name}, waited for: {waits}")
}

/// A cell that ran, to ask as its latest run: more often one that something is new to, which a question it waits for
/// then holds, some of it written by cells after it alone.
fn asker(w: &World, rng: &mut Rng) -> Option<CellId> {
    let ran = cells_that_ran(w);
    if rng.chance(70) {
        let pending: Vec<CellId> = (ran.iter())
            .filter(|id| {
                decide::applies(&w.flow, &w.records, id) && !decide::new_to(&w.flow, &w.records, id).is_empty()
            })
            .cloned()
            .collect();
        if !pending.is_empty() {
            return pick_of(&pending, rng);
        }
    }
    pick_of(&ran, rng)
}

/// One of these, as the number gives it, where there are any.
fn pick_of<T: Clone>(from: &[T], rng: &mut Rng) -> Option<T> {
    (!from.is_empty()).then(|| from[rng.below(from.len())].clone())
}

/// The reasons the walk gives for running a cell, as the independent reading words them.
pub(super) fn as_reasons(because: &[Cause]) -> Vec<Reason> {
    (because.iter())
        .map(|cause| match cause {
            Cause::Changed { block, was, worked, .. } => Reason::Changed {
                block: block.clone(),
                was: *was,
                worked: *worked,
            },
            Cause::Results { halts } => Reason::Results { halts: halts.clone() },
            other => panic!("an unexpected cause {other:?}"),
        })
        .collect()
}

/// One step of a history: something is written from outside, or the cell the walk runs runs and finishes with some of
/// its outputs written, each as it may be written, having dealt with some of what ran it.
fn step(w: &mut World, rng: &mut Rng) -> String {
    let block = PROSE[rng.below(PROSE.len())];
    let value = ["a", "b"][rng.below(2)];
    match rng.below(24) {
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
        // A cell that ran asks a question after its run, or anew: its latest run's question.
        10 => match asker(w, rng) {
            Some(cell) => asks(w, &cell, rng),
            None => "no question".to_string(),
        },
        // The engine asks a question of a cell, which may be one no run of which has finished or begun, with the round
        // of a cell that ran.
        11 => {
            let Some(round_of) = pick_of(&cells_that_ran(w), rng) else {
                return "no question".to_string();
            };
            let of = w.flow.cells()[rng.below(w.flow.cells().len())].id.clone();
            let name = question_name(&of, true, rng);
            let waits = rng.chance(80);
            w.engine_asks(round_of.as_str(), of.as_str(), &name, waits);
            format!("the engine asks {name} of {of} in a round of {round_of}, waited for: {waits}")
        }
        // A cell that ran withdraws a question of its that stands.
        12 => {
            let ran = cells_that_ran(w);
            let standing: Vec<(String, CellId)> = (w.records.questions.iter())
                .filter(|q| !q.withdrawn && ran.contains(&q.cell))
                .map(|q| (q.name.clone(), q.cell.clone()))
                .collect();
            let Some((name, cell)) = pick_of(&standing, rng) else {
                return "no withdrawal".to_string();
            };
            w.withdraws(cell.as_str(), &name);
            format!("{cell} withdraws {name}")
        }
        // The owner answers a version of a question asked, which may not be its latest, nor any that stands.
        13 | 14 => {
            let answered = |name: &str, at| w.records.answers.iter().any(|a| a.question == name && a.version == at);
            let open: Vec<(String, decide::Seq)> = (w.records.questions.iter())
                .filter(|q| !q.withdrawn && !answered(&q.name, q.at))
                .map(|q| (q.name.clone(), q.at))
                .collect();
            let Some((name, at)) = pick_of(&open, rng) else {
                return "no answer".to_string();
            };
            w.answers(&name, at, 1);
            format!("the owner answers {name}, asked at {at:?}")
        }
        // The result of a call a run asked for comes in, whether or not a question holds the cell that is owed it.
        15 | 16 => {
            let owed: Vec<decide::HaltId> = (w.records.halted.iter())
                .map(|h| h.halt)
                .filter(|call| !w.records.done.iter().any(|d| d.halt == *call))
                .collect();
            let Some(call) = pick_of(&owed, rng) else {
                return "no result".to_string();
            };
            w.done(call);
            "the result of a call comes in".to_string()
        }
        _ => {
            let Decision::Run { cell, .. } = w.decide() else {
                return "no run".to_string();
            };
            w.start(cell.as_str());
            // The run asks for a call as it ends its round, and finishes having dealt with nothing: its cell is owed the
            // result.
            if rng.chance(25) {
                let on = rng.chance(50).then_some(Who::Owner);
                let call = w.asks(cell.as_str(), on.clone());
                let mut said = format!("{cell} asks for a call, for {on:?}");
                // In the same return it asks a question its cell waits for most of the time.
                if rng.chance(70) {
                    said += &format!(", {}", asks(w, &cell, rng));
                }
                // Something reaches the cell from outside the work after what the run was told, and the result comes in
                // under the question the cell is held by.
                let reads: Vec<String> = (w.flow.cells().iter())
                    .find(|c| c.id == cell)
                    .map(|c| c.runs_on.iter().map(|b| b.0.clone()).collect())
                    .unwrap_or_default();
                let reads: Vec<String> = (reads.into_iter())
                    .filter(|b| PROSE.contains(&b.as_str()) || b == "words")
                    .collect();
                if let Some(block) = pick_of(&reads, rng).filter(|_| rng.chance(60)) {
                    if rng.chance(50) {
                        w.person_writes(&block);
                    } else {
                        w.outside_writes(&block);
                    }
                    said += &format!(", {block} is written after");
                }
                if rng.chance(70) {
                    w.done(call);
                    said += ", its result comes in";
                }
                return said;
            }
            // The run asks a question as it ends its round.
            let asked = rng.chance(25).then(|| asks(w, &cell, rng));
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
            // Then a cell that ran, one that something is new to more often, asks of its latest run.
            let later = rng
                .chance(20)
                .then(|| asker(w, rng))
                .flatten()
                .map(|cell| asks(w, &cell, rng));
            format!(
                "{cell} runs, dealing with {dealt:?}, with {meanwhile:?} written meanwhile, writing {shown:?}, asking {asked:?} and then {later:?}"
            )
        }
    }
}

/// What is new to each cell, why the cell the walk runs is entered, as the questions that hold it allow, and whether
/// anything runs, as the walk and as the independent reading give them.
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
            assert_eq!(
                as_reasons(because),
                reading.entering(&w.flow, c, place),
                "why {cell} runs after {trace:#?}"
            );
            assert_eq!(
                reading.rest(&w.flow),
                Rest::Moving { at: cell.clone() },
                "where the work stands after {trace:#?}"
            );
        }
        // A wait only for calls the engine makes itself is no rest of the work: the engine gives their results, as the
        // reading says, and the work moves; any other wait is one for a person or a source outside the work.
        other => {
            let for_the_engine = matches!(other, Decision::Wait { on, .. }
                if !on.is_empty() && on.iter().all(|waited| matches!(waited, Waited::Halt { on: None, .. })));
            assert_eq!(
                matches!(reading.rest(&w.flow), Rest::Moving { .. }),
                for_the_engine,
                "the walk decides {other:?}, the reading says {:?}, after {trace:#?}",
                reading.rest(&w.flow)
            );
        }
    }
}

#[test]
fn what_is_new_to_each_cell_and_what_a_run_was_told_are_what_the_independent_reading_gives_on_random_histories() {
    for seed in 0..50 {
        let mut rng = Rng::new(seed);
        // Some histories have a cell that is sent back to its limit, whose way round is read from who wrote what is new.
        let mut w = work([2, 3, 5][rng.below(3)]);
        // In half of them what the build writes is the content of the work's branch, from which the count starts anew.
        if seed % 2 == 0 {
            w.branch_content("code");
        }
        let mut trace = Vec::new();
        for _ in 0..16 {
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

/// One step of a history of a cell that two blocks run, which a person writes and its returns often leave one of undealt
/// with, so that its row of returns toward the limit of leaves is long.
fn step_of_the_keeper(w: &mut World, rng: &mut Rng) -> String {
    match rng.below(12) {
        0 => {
            w.person_writes("happened");
            "person writes happened".to_string()
        }
        1 => {
            w.person_writes("waits");
            "person writes waits".to_string()
        }
        // The owner lets the cell go on where the work waits at it for the returns that left what ran it.
        2 => {
            let held = matches!(w.decide(), Decision::Wait { ref on, .. }
                if on.iter().any(|waited| matches!(waited, Waited::Left { .. })));
            if held {
                w.let_go("keep");
            }
            format!("the owner lets the cell go on, where it is held: {held}")
        }
        // The cell is entered and asks for a call, having dealt with nothing or with the happenings.
        3 | 4 => {
            let Decision::Run { .. } = w.decide() else {
                return "no run".to_string();
            };
            w.start("keep");
            let ran = w.ran_by("keep");
            let dealt: Vec<&str> = (ran.iter())
                .filter(|block| block.as_str() == "happened" && rng.chance(50))
                .map(String::as_str)
                .collect();
            w.asks_dealing("keep", &dealt, None);
            format!("keep asks for a call, dealing with {dealt:?}")
        }
        // The result of a call that is owed comes in.
        5 => {
            let owed: Vec<decide::HaltId> = (w.records.halted.iter())
                .map(|h| h.halt)
                .filter(|call| !w.records.done.iter().any(|d| d.halt == *call))
                .collect();
            match pick_of(&owed, rng) {
                Some(call) => {
                    w.done(call);
                    "the result of a call comes in".to_string()
                }
                None => "no result".to_string(),
            }
        }
        // The cell is entered and returns, dealing with all that ran it but the waits.
        _ => {
            let Decision::Run { .. } = w.decide() else {
                return "no run".to_string();
            };
            w.start("keep");
            let dealt: Vec<String> = w.ran_by("keep").into_iter().filter(|block| block != "waits").collect();
            let dealt: Vec<&str> = dealt.iter().map(String::as_str).collect();
            w.finish_dealing("keep", &dealt, &[]);
            format!("keep returns, dealing with {dealt:?}")
        }
    }
}

// Where a cell often leaves one of the blocks that run it, the walk and the independent reading agree after every step on
// whether anything runs, and on why, in histories that reach the work waiting at the cell for the returns that left what
// runs it (the limit of leaves). Fails where the two disagree on that wait, and where too few histories reach it, which
// leaves the agreement unproved.
#[test]
fn the_walk_and_the_independent_reading_agree_where_a_cell_leaves_what_runs_it_and_reach_the_limit_of_leaves() {
    let mut reaching = 0;
    for seed in 0..30 {
        let mut rng = Rng::new(seed);
        let mut w = World::unending(vec![cell("keep", &["happened", "waits"], &[])]);
        w.person_writes("waits");
        w.person_writes("happened");
        let mut trace = Vec::new();
        let mut reached = false;
        for _ in 0..16 {
            let done = step_of_the_keeper(&mut w, &mut rng);
            trace.push(done);
            agree(&mut w, &trace);
            reached |= matches!(w.decide(), Decision::Wait { ref on, .. }
                if on.iter().any(|waited| matches!(waited, Waited::Left { .. })));
        }
        reaching += usize::from(reached);
    }
    assert!(
        reaching >= 10,
        "only {reaching} of 30 histories reached the limit of leaves"
    );
}

// The same where the block the cell leaves is one it takes as a queue of one entry: a run is told of the earliest version
// new to the cell, not the latest, so a return that leaves it leaves that same earliest version while newer ones are
// written, and the cell is held after three such returns. Fails where the walk and the reading disagree on that wait,
// and where too few histories reach it with more versions of the queue new to the cell than its bound.
#[test]
fn the_walk_and_the_independent_reading_agree_where_a_cell_leaves_a_block_it_takes_as_a_queue_and_reach_the_limit_of_leaves()
 {
    let mut reaching = 0;
    for seed in 0..30 {
        let mut rng = Rng::new(seed);
        let mut keep = cell("keep", &["happened", "waits"], &[]);
        keep.told_at_most
            .insert("waits".into(), std::num::NonZeroU32::new(1).expect("one"));
        let mut w = World::unending(vec![keep]);
        for _ in 0..4 {
            w.person_writes("waits");
        }
        w.person_writes("happened");
        let mut trace = Vec::new();
        let mut reached = false;
        for _ in 0..16 {
            let done = step_of_the_keeper(&mut w, &mut rng);
            trace.push(done);
            agree(&mut w, &trace);
            let held = matches!(w.decide(), Decision::Wait { ref on, .. }
                if on.iter().any(|waited| matches!(waited, Waited::Left { .. })));
            let place = w.tick();
            let queued = Reading::new(&w.flow, &w.records)
                .new_to(&"keep".into(), &"waits".into(), place)
                .len();
            reached |= held && queued > 1;
        }
        reaching += usize::from(reached);
    }
    assert!(
        reaching >= 10,
        "only {reaching} of 30 histories reached the limit of leaves with more versions of the queue new than its bound"
    );
}
