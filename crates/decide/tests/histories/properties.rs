//! What the engine must always keep, checked after every step of every history: each property states what a rule of
//! the design is there to protect, not the rule itself, and is judged by the histories' own reading of the records
//! (`reading`), never by the walk's. A property found broken is noted and the history goes on, so that one history
//! can show every property it breaks; the history fails at its end.
//!
//! The properties the histories of every crate name, each with what it says (design document `data-and-context`):
//!
//! - `a-run-is-one-mechanism`: a run writes no block before its return is taken, and its return is taken only when it
//!   meets what the flow requires of it; one that does not is sent back, as is one that would write over a version of a
//!   block it writes that its round was never told of: nothing is written over unseen.
//! - `consumed-only-by-what-a-return-dealt-with`: a datum becomes old to a cell only by a return of that cell that was
//!   taken and named it, up to the version its round was told of; a round that failed, a return sent back and a run
//!   stopped or abandoned consume nothing.
//! - `entered-only-for-what-is-new`: a cell is entered only when something new runs it, or the results of the calls it
//!   waits for are all in, or the owner turned to it; the cell entered is the first in the order that something new
//!   runs and that the flow lets run, whether a cell before it or after it wrote what is new; a version handed in as
//!   changing nothing in meaning, or a cell's own write, runs no cell.
//! - `one-round-of-a-work-at-a-time`: no work has two rounds under way at once, and a round under way is stopped only
//!   for the owner turning to a cell before it.
//! - `no-merge-on-what-is-not-settled`: no work merges while a precondition of the merge is not met, among them that
//!   every judging cell is content, nor while something is new to a cell before it: a merge cannot be taken back.
//! - `the-one-woken-owes-the-next-word`: a return of a maker woken by a point in its dialogue that names it as dealt with
//!   and answers it in nothing, nor by a change of what the other side watches, is sent back, and no other is for the
//!   word it owes; a judge's fail that brings no point is sent back, and no other is for its point; a judge's point the
//!   owner ruled on, writing the verdict in its place, runs no cell from then on (design document `data-and-context`,
//!   39, 41, 42).
//! - `a-question-holds-its-cell`: while a question its cell waits for stands with no answer to its latest version, the
//!   work stands at that cell, whether the cell applies now or not: no cell after it runs, goes on or is waited at, and
//!   the work does not merge.
//! - `a-work-comes-to-rest`: when people do nothing more and nothing outside the work changes, every work, after a
//!   number of rounds its limits bound, waits, saying for what and for whom, is stalled, saying what it waits for and
//!   why no cell that writes it runs, or has ended.
//! - `records-give-the-same-walk`: walking a work's records as they were at any moment, on the flow then installed and
//!   with the named tests as they then came out, gives the decision the engine took at that moment.
//! - `a-stop-changes-nothing`: for the same returns of the agents and the same acts of people, a history in which the
//!   engine was stopped at any step and started again ends with the same blocks and the same decisions, each effect
//!   made once, as the history without the stop.

use std::collections::BTreeMap;

use decide::run::{Step, Unmet};
use decide::{
    Abandoning, BlockId, Cause, Condition, Decision, End, Flow, Maker, Records, Room, RunId, Seq, Started, TestKind,
    Waited, Write, decide_in, view,
};

use crate::{ITEMS_MERGED, Rng, VERDICT};
use reading::{Reading, Reason, Rest, Writer};

pub const UNSEEN: &str = "nothing is written over unseen";
pub const CONSUMED: &str = "a datum is consumed only by a return that dealt with it";
pub const ENTERED: &str = "a cell is entered only for what is new to it";
pub const FIRST: &str = "the cell entered is the first that something new runs";
pub const STOPPED: &str =
    "an act of the engine's, or the last cell's round, is stopped only for the owner turning to a cell before it";
pub const HURRIED: &str = "a round of an agent that is not the last cell's is told to hand in what it has only for the owner turning to a cell before it, once for a version";
pub const SPOKE: &str = "who wrote what is new is counted right";
pub const PURE: &str = "the decision is a function of the records";
pub const REACHES: &str = "a person's write reaches the cells it runs";
pub const SETTLED: &str = "the merge rests on what is current and settled";
pub const REST: &str = "a run at rest goes on only while its cell applies";
pub const HELD: &str = "a work is held only by a precondition that does not hold";
pub const HOLDS_BACK: &str = "a precondition only the outside makes hold holds back the cell the walk comes to, once the work has passed its cell";
pub const MAKERS: &str = "a precondition's wait names only those who write a block keeping it from holding";
pub const REST_READ: &str = "the decision stands where the records read the work stands, stalled or waiting or moving";
pub const STALLED_RIGHT: &str = "a stalled work names what it waits for, who writes it and why none of them runs";
pub const QUESTION_HOLDS: &str =
    "a question that waits holds the work at its cell while the cell applies, until it is answered";
pub const QUESTION_FOLDED: &str = "a question of a skipped cell holds the work at no cell";
pub const OWED: &str = "a return is sent back for the word it owes exactly where it leaves it owed";
pub const NO_POINT: &str = "a judge's return is sent back for its points exactly where its fail brings none";
pub const RULED: &str = "a judge's point the owner ruled on runs no cell";

/// What the histories reached, each of which at least `FLOOR` histories must reach: a property about a situation that
/// few histories reach checks little.
pub const REACHED: &[&str] = &[
    PERSON_UNDER_WAY,
    PERSON_AT_REST,
    PERSON_AND_CELL,
    TWO_CELLS_LATER_UNREAD,
    WRITES_CHECKED,
    WRITTEN_OVER_SENT_BACK,
    CONSUMED_CHECKED,
    PARTLY_DEALT_WITH,
    NOTHING_CONSUMED,
    UNCHANGED_RUNS_NONE,
    CAUSES_CHECKED,
    WORKED_FROM_OWN,
    RESULTS_ENTERED,
    TURNED_TO_WHILE_WAITING,
    HURRIES,
    WAY_BACK_FIRST,
    LIMITS_CHECKED,
    CALL_LIMITS_CHECKED,
    WAYS_ROUND_BOUNDED,
    DECIDED_AGAIN,
    DECIDED_SHUFFLED,
    MOMENTS_REPLAYED,
    PERSON_VERSIONS_REACHED,
    MERGE_ROUNDS,
    GOING_ON,
    MAKERS_CHECKED,
    STANDING_NO_HOLDS,
    PERSON_NO_HOLDS,
    FAILED,
    FAILED_GOES_ON,
    FAILED_IN_PASSING,
    FAILED_UNPAUSED,
    UNPAUSED_GOES_ON,
    HELD_BY_A_QUESTION,
    FOLDED_WHILE_SKIPPED,
    OWED_SENT_BACK,
    NO_POINT_SENT_BACK,
    RULED_ON,
    STALLED,
    HELD_BACK,
    READ_BY_DEFAULT,
];

const READ_BY_DEFAULT: &str = "a key of a cell reads a block that was never written, which has a default";

pub const HELD_BACK: &str = "a work that has run waits where it stands for what only the outside makes hold";
pub const PERSON_UNDER_WAY: &str = "a person writes while a round is under way";
pub const PERSON_AT_REST: &str = "a person writes while a run is at rest";
pub const PERSON_AND_CELL: &str = "a block both a person and a cell write";
pub const TWO_CELLS_LATER_UNREAD: &str = "a block two cells write, the later not run by it";
const WRITES_CHECKED: &str = "a run finishes writing a block";
pub const WRITTEN_OVER_SENT_BACK: &str = "a return that would write over what its round was not told of is sent back";
const CONSUMED_CHECKED: &str = "what a cell consumed of a block that runs it";
const PARTLY_DEALT_WITH: &str = "a return deals with part of what ran its round";
pub const NOTHING_CONSUMED: &str = "a run is stopped or abandoned and its cell consumed nothing by it";
const UNCHANGED_RUNS_NONE: &str = "a version handed in as changing nothing in meaning runs no cell";
const CAUSES_CHECKED: &str = "the reasons of a run as it starts";
const WORKED_FROM_OWN: &str = "a run starts for a block whose latest version its cell last worked from is its own";
const RESULTS_ENTERED: &str = "a cell is entered for the results of its calls";
const TURNED_TO_WHILE_WAITING: &str = "a cell waiting for the results of its calls is entered for the owner's words";
const HURRIES: &str = "a round under way is told to hand in what it has for the owner turning to a cell before it";
/// Not required: the histories' cells all take a slot, as an agent's do, so none is an act of the engine's.
const STOPS: &str = "an act under way is stopped for the owner turning to a cell before it";
const WAY_BACK_FIRST: &str = "a way back is entered while a cell after it has something of its own to run for";
const LIMITS_CHECKED: &str = "a work waits at a cell's limit of ways round";
const CALL_LIMITS_CHECKED: &str = "a work waits at a cell's limit of calls";
const WAYS_ROUND_BOUNDED: &str = "a way round starts";
const DECIDED_AGAIN: &str = "a decision taken again on the same records";
const DECIDED_SHUFFLED: &str = "a decision taken on the records in another order";
const MOMENTS_REPLAYED: &str = "a decision taken again on the records as they were";
const PERSON_VERSIONS_REACHED: &str = "a person's version of a block that runs a cell before where the work rests";
const MERGE_ROUNDS: &str = "a round of the merge begins";
const GOING_ON: &str = "a run at rest goes on";
const MAKERS_CHECKED: &str = "a work waits on a precondition";
const STANDING_NO_HOLDS: &str = "the merge waits on a judge's no while the judge is not skipped";
const PERSON_NO_HOLDS: &str = "the merge waits on a person's no";
pub const SKIPPED_NO_PASSES: &str = "a round of the merge begins over the no of a judge that is skipped";
const STALLED: &str = "a work is stalled";
pub const FAILED: &str = "a round fails and the engine pauses its work";
pub const FAILED_GOES_ON: &str = "a run whose round failed goes on once the work is let on";
pub const FAILED_IN_PASSING: &str = "a round fails in passing and its run waits for the engine";
pub const FAILED_UNPAUSED: &str = "a round fails for a cause that does not pause its work";
pub const UNPAUSED_GOES_ON: &str = "a run whose round failed without pausing its work goes on";
const HELD_BY_A_QUESTION: &str = "a question that waits holds the work at its cell";
const FOLDED_WHILE_SKIPPED: &str = "a question that waits stands unanswered while its cell is skipped";
const OWED_SENT_BACK: &str = "a maker's return that leaves the word owed is sent back";
const NO_POINT_SENT_BACK: &str = "a judge's fail that brings no point is sent back";
const RULED_ON: &str = "the owner rules on a judge's point a maker has not answered";

/// How often each situation was reached.
#[derive(Default)]
pub struct Seen(pub BTreeMap<&'static str, u64>);

impl Seen {
    pub fn count(&mut self, what: &'static str) {
        *self.0.entry(what).or_default() += 1;
    }

    pub fn add(&mut self, other: &Seen) {
        for (what, n) in &other.0 {
            *self.0.entry(what).or_default() += n;
        }
    }

    pub fn get(&self, what: &str) -> u64 {
        self.0.get(what).copied().unwrap_or(0)
    }
}

/// What the properties found in one history: the first breach of each, and what was reached.
#[derive(Default)]
pub struct Verdict {
    pub broken: Vec<(&'static str, String)>,
    pub seen: Seen,
}

impl Verdict {
    pub fn fail(&mut self, property: &'static str, what: String) {
        if !self.broken.iter().any(|(p, _)| *p == property) {
            self.broken.push((property, what));
        }
    }

    pub fn count(&mut self, what: &'static str) {
        self.seen.count(what);
    }
}

/// A decision the driver took, with what it was taken on: the records up to this place, in the room the engine left
/// the work then.
pub struct Moment {
    pub upto: Seq,
    pub room: Room,
    pub decision: Decision,
}

/// The place of the latest entry of the records.
pub fn last_place(r: &Records) -> Seq {
    (r.started.iter().map(|e| e.at))
        .chain(r.rounds.iter().map(|e| e.at))
        .chain(r.returned.iter().map(|e| e.at))
        .chain(r.called.iter().map(|e| e.at))
        .chain(r.done.iter().map(|e| e.at))
        .chain(r.held.iter().map(|e| e.at))
        .chain(r.finished.iter().map(|e| e.at))
        .chain(r.abandoned.iter().map(|e| e.at))
        .chain(r.put_in.iter().map(|e| e.at))
        .chain(r.hurried.iter().map(|e| e.at))
        .chain(r.written.iter().map(|e| e.at))
        .chain(r.questions.iter().map(|e| e.at))
        .chain(r.answers.iter().map(|e| e.at))
        .chain(r.let_go.iter().map(|e| e.at))
        .chain(r.pauses.iter().map(|e| e.at))
        .chain(r.cancels.iter().copied())
        .chain(r.outside_merges.iter().map(|e| e.at))
        .chain(r.releases.iter().copied())
        .chain(r.follows.iter().map(|e| e.at))
        .chain(r.clears.iter().map(|e| e.at))
        .max()
        .unwrap_or_default()
}

/// The records as they were when the entry at this place was the latest.
pub fn as_of(r: &Records, upto: Seq) -> Records {
    fn kept<T: Clone>(list: &[T], at: impl Fn(&T) -> Seq, upto: Seq) -> Vec<T> {
        list.iter().filter(|e| at(e) <= upto).cloned().collect()
    }
    Records {
        started: kept(&r.started, |e| e.at, upto),
        rounds: kept(&r.rounds, |e| e.at, upto),
        returned: kept(&r.returned, |e| e.at, upto),
        called: kept(&r.called, |e| e.at, upto),
        done: kept(&r.done, |e| e.at, upto),
        held: kept(&r.held, |e| e.at, upto),
        finished: kept(&r.finished, |e| e.at, upto),
        abandoned: kept(&r.abandoned, |e| e.at, upto),
        put_in: kept(&r.put_in, |e| e.at, upto),
        hurried: kept(&r.hurried, |e| e.at, upto),
        written: kept(&r.written, |e| e.at, upto),
        questions: kept(&r.questions, |e| e.at, upto),
        answers: kept(&r.answers, |e| e.at, upto),
        let_go: kept(&r.let_go, |e| e.at, upto),
        pauses: kept(&r.pauses, |e| e.at, upto),
        cancels: kept(&r.cancels, |at| *at, upto),
        reopens: kept(&r.reopens, |at| *at, upto),
        outside_merges: kept(&r.outside_merges, |e| e.at, upto),
        releases: kept(&r.releases, |at| *at, upto),
        follows: kept(&r.follows, |e| e.at, upto),
        clears: kept(&r.clears, |e| e.at, upto),
    }
}

/// A copy of the records with every list, and the writes of every finished run, in another order: the same entries
/// at the same places.
fn shuffled(r: &Records, seed: u64) -> Records {
    fn shuffle<T>(list: &mut [T], rng: &mut Rng) {
        for i in (1..list.len()).rev() {
            list.swap(i, rng.below(i + 1));
        }
    }
    let mut rng = Rng::new(seed);
    let mut r = r.clone();
    shuffle(&mut r.started, &mut rng);
    shuffle(&mut r.rounds, &mut rng);
    shuffle(&mut r.returned, &mut rng);
    shuffle(&mut r.called, &mut rng);
    shuffle(&mut r.done, &mut rng);
    shuffle(&mut r.held, &mut rng);
    shuffle(&mut r.finished, &mut rng);
    for f in &mut r.finished {
        shuffle(&mut f.writes, &mut rng);
    }
    shuffle(&mut r.abandoned, &mut rng);
    shuffle(&mut r.put_in, &mut rng);
    shuffle(&mut r.hurried, &mut rng);
    shuffle(&mut r.written, &mut rng);
    shuffle(&mut r.questions, &mut rng);
    shuffle(&mut r.answers, &mut rng);
    shuffle(&mut r.let_go, &mut rng);
    shuffle(&mut r.pauses, &mut rng);
    r
}

/// A run that has just started (properties entered-only-for-what-is-new and who wrote what is new).
///
/// The run starts from the latest version of each block that runs its cell or that it may write, and of nothing else.
/// Its reasons are exactly what the records give: each block that runs the cell with a version new to it, `was` being
/// the version the cell consumed, then the results it is owed where all are in; or, while one has no result, only the
/// owner turning to it. For each `Changed { block, behind }`, `behind` is true exactly when every new version was
/// written by a cell after this one (decision every-way-round-has-a-limit), and no cell starts a way round once its
/// last finished runs since the owner last let it go on, as many in a row as its limit, were each one by this reading.
/// What a round returned that did the cell's work or asked for calls, as the histories' agent drew it.
pub struct Came<'a> {
    pub dealt_with: &'a [BlockId],
    pub writes: &'a [Write],
    pub calls: bool,
}

/// The next word, judged by the reading of the records as the run started and of the flow (design document
/// `data-and-context`, 41, 42), for a return the engine took or sent back. The word is owed where the cell holds a
/// dialogue as the maker, a point of the other side in which was new to it as its run started while the dialogue was
/// open, and the return names the dialogue as dealt with and writes no version of it and none of what the other side
/// watches; a judge's point is owed where it writes its verdict with the value that does not pass and no version of its
/// dialogue. A return that asks for calls, or of a cell that waits for the results of calls or for the answer to a
/// question of its as its run starts, entered then only for the owner turning to it, is held to neither.
pub fn next_word(v: &mut Verdict, flow: &Flow, reading: &Reading, s: &Started, came: Came, step: &Step) {
    let sent: &[Unmet] = match step {
        Step::SendBack { unmet } => unmet,
        Step::Finish { .. } => &[],
        _ => return,
    };
    let waits = !reading.owed(&s.cell, s.at).is_empty() || reading.held(&s.cell, s.at);
    let Some(i) = flow.place(&s.cell).filter(|_| !came.calls && !waits) else {
        return;
    };
    let cell = &flow.cells()[i];
    // A block the return writes so that what it says changes, by the reading's own rule: one handed in as changing
    // nothing is new to no cell, and answers nothing, changes nothing the other side watches and brings no point (9).
    // Where such a mark is not allowed, on a dialogue the cell writes or on a block with no version before, the return
    // is sent back for the mark, and the write is read as one that matters.
    let refused = |w: &Write| {
        w.meaning_unchanged
            && (cell.dialogues.contains_key(&w.block)
                || cell.judges.contains_key(&w.block)
                || reading.current(&w.block).is_none())
    };
    let wrote =
        |b: &BlockId| (came.writes.iter()).any(|w| &w.block == b && (refused(w) || reading.would_change(s.run, w)));
    for (dialogue, watched) in &cell.dialogues {
        let woken = reading.point(flow, &s.cell, dialogue, s.at) && came.dealt_with.contains(dialogue);
        let owed = woken && !wrote(dialogue) && !watched.iter().any(&wrote);
        let said = sent
            .iter()
            .any(|u| matches!(u, Unmet::WordOwed { name, .. } if name == dialogue));
        if owed != said {
            v.fail(
                OWED,
                format!(
                    "run {:?} of {} owes the next word in {dialogue}: {owed}, and is sent back for it: {said}",
                    s.run, s.cell
                ),
            );
        } else if owed {
            v.count(OWED_SENT_BACK);
        }
    }
    // A judge owes its points where it was woken to judge as its run began, by a version of its dialogue new to it or by
    // a change of what it judges, by the reading's own reckoning of what was new, or where its fail is new (41, 42).
    let reasons = reading.reasons(cell, s.at);
    for (verdict, of) in &cell.verdicts {
        let judged = cell.judges.get(&of.dialogue);
        let woken = (reasons.iter()).any(|r| {
            matches!(r, Reason::Changed { block, .. }
                if *block == of.dialogue || judged.is_some_and(|j| j.contains(block)))
        });
        let failed =
            (came.writes.iter()).find(|w| &w.block == verdict && w.value.as_deref() == Some(of.fails.as_str()));
        // A fail that is new brings its points whatever woke the judge; one handed in as it stands changes nothing.
        let owed = failed.is_some_and(|w| woken || reading.would_change(s.run, w)) && !wrote(&of.dialogue);
        let said = sent
            .iter()
            .any(|u| matches!(u, Unmet::NoPoint { block, .. } if block == verdict));
        if owed != said {
            v.fail(
                NO_POINT,
                format!(
                    "run {:?} of {} fails {verdict} with no point in {}: {owed}, and is sent back for it: {said}",
                    s.run, s.cell, of.dialogue
                ),
            );
        } else if owed {
            v.count(NO_POINT_SENT_BACK);
        }
    }
}

/// The owner's ruling, judged at every step by the reading (design document `data-and-context`, 39): where a maker has
/// not consumed a point of its judge's that the owner ruled on, the history reached a ruling that holds.
pub fn rulings(v: &mut Verdict, flow: &Flow, reading: &Reading, place: Seq) {
    for maker in flow.cells() {
        for dialogue in maker.dialogues.keys() {
            let was = reading.consumed(&maker.id, dialogue, place);
            let ruled = (reading.of(dialogue).iter())
                .any(|x| x.at < place && Some(x.at) > was && x.changed_meaning() && reading.ruled(dialogue, x, place));
            if ruled {
                v.count(RULED_ON);
            }
        }
    }
}

pub fn started(v: &mut Verdict, flow: &Flow, reading: &Reading, s: &Started) {
    let i = flow.place(&s.cell).expect("the histories do not change the flow");
    let cell = &flow.cells()[i];
    let mut blocks: Vec<&BlockId> = cell.runs_on.iter().chain(&cell.outputs).collect();
    blocks.sort();
    blocks.dedup();
    let basis_blocks: Vec<&BlockId> = s.basis.keys().collect();
    if blocks != basis_blocks {
        v.fail(
            UNSEEN,
            format!(
                "run {:?} of {} starts from {basis_blocks:?}, not from what runs it or it may write",
                s.run, s.cell
            ),
        );
    }
    for b in blocks {
        let current = reading.current_before(b, s.at).map(|x| x.at);
        if s.basis.get(b).copied().flatten() != current {
            v.fail(
                UNSEEN,
                format!(
                    "run {:?} of {} starts from {b} at {:?}, not its latest version {current:?}",
                    s.run,
                    s.cell,
                    s.basis.get(b)
                ),
            );
        }
    }

    let reasons = reading.entering(flow, cell, s.at);
    let given: Vec<Reason> = (s.because.iter())
        .filter_map(|c| match c {
            Cause::NoRecord => None,
            Cause::Changed { block, was, worked, .. } => Some(Reason::Changed {
                block: block.clone(),
                was: *was,
                worked: *worked,
            }),
            Cause::Results { calls } => Some(Reason::Results { calls: calls.clone() }),
        })
        .collect();
    v.count(CAUSES_CHECKED);
    if given.is_empty() || given != reasons {
        v.fail(
            ENTERED,
            format!(
                "run {:?} of {} starts because of {given:?}; the records give {reasons:?}",
                s.run, s.cell
            ),
        );
    }
    if given.iter().any(|r| matches!(r, Reason::Results { .. })) {
        v.count(RESULTS_ENTERED);
    }
    // The version the cell last worked from is later than the one it consumed where the cell wrote one itself since: that
    // must be reached, or the agreement of the walk's number with the reading's checks nothing there. No history reaches
    // one the owner ruled on, which the walk's test of a cause and the context manager's test of the owner's ruling
    // judge instead.
    for r in &given {
        let Reason::Changed { block, was, worked } = r else {
            continue;
        };
        if worked > was
            && (reading.of(block).iter())
                .find(|x| Some(x.at) == *worked)
                .is_some_and(|x| matches!(&x.by, Writer::Cell(c, _) if *c == s.cell))
        {
            v.count(WORKED_FROM_OWN);
        }
    }
    let owed = reading.owed(&s.cell, s.at);
    if owed.iter().any(|c| !reading.done(*c, s.at)) {
        v.count(TURNED_TO_WHILE_WAITING);
    }

    for c in &s.because {
        let Cause::Changed { block, .. } = c else {
            continue;
        };
        let was = reading.consumed(&s.cell, block, s.at);
        let theirs: Vec<_> = (reading.of(block).iter())
            .filter(|x| x.at < s.at && Some(x.at) > was && x.changed_meaning())
            .filter(|x| !matches!(&x.by, Writer::Cell(c, _) if *c == s.cell))
            .collect();
        let only_ruled = !theirs.is_empty() && theirs.iter().all(|x| reading.ruled(block, x, s.at));
        if only_ruled {
            v.fail(
                RULED,
                format!(
                    "run {:?} of {} starts for {block}, whose new versions the owner ruled on",
                    s.run, s.cell
                ),
            );
        }
    }
    for c in &s.because {
        let Cause::Changed { block, behind, .. } = c else {
            continue;
        };
        let expected = reading.behind(flow, i, block, s.at);
        if *behind != expected {
            let who: Vec<_> = (reading.new_to(&s.cell, block, s.at).iter())
                .map(|x| (x.at, x.by.clone()))
                .collect();
            v.fail(
                SPOKE,
                format!(
                    "run {:?} of {} starts for {block} with behind {behind}, but its new versions were written by \
                     {who:?}",
                    s.run, s.cell
                ),
            );
        }
    }

    if reading.way_round(flow, i, &reasons, s.at) {
        v.count(WAYS_ROUND_BOUNDED);
        let in_a_row = reading.ways_round_in_a_row(flow, i, s.at);
        if in_a_row >= cell.limit as usize {
            v.fail(
                SPOKE,
                format!(
                    "run {:?} of {} is a way round after {in_a_row} in a row, and its limit is {}",
                    s.run, s.cell, cell.limit
                ),
            );
        }
    }
    if reasons.iter().any(|r| matches!(r, Reason::Results { .. })) {
        let in_a_row = reading.asked_in_a_row(&s.cell, s.at);
        if in_a_row >= cell.calls as usize {
            v.fail(
                SPOKE,
                format!(
                    "run {:?} of {} is entered for results after {in_a_row} runs in a row that only asked, and its \
                     limit of calls is {}",
                    s.run, s.cell, cell.calls
                ),
            );
        }
    }
}

/// A run that has just finished (property a-run-is-one-mechanism, nothing written over unseen): of each block it
/// writes, the version latest just before its finish is the latest its round was told of. A run that dealt with part
/// of what ran it is counted.
pub fn finished(v: &mut Verdict, reading: &Reading, run: RunId) {
    let s = reading.started[&run];
    let f = reading.finished[&run];
    for w in &f.writes {
        v.count(WRITES_CHECKED);
        let before = reading.current_before(&w.block, f.at).map(|x| x.at);
        let told = reading.told(run, &w.block);
        if before != told {
            v.fail(
                UNSEEN,
                format!(
                    "run {run:?} of {} wrote {} over the version at {before:?}, and its round was told of {told:?}",
                    s.cell, w.block
                ),
            );
        }
    }
    let ran: Vec<&BlockId> = (s.because.iter())
        .filter_map(|c| match c {
            Cause::Changed { block, .. } => Some(block),
            _ => None,
        })
        .collect();
    if let Some(dealt) = &f.dealt_with
        && !dealt.is_empty()
        && ran.iter().any(|b| !dealt.contains(b))
    {
        v.count(PARTLY_DEALT_WITH);
    }
    if f.writes.iter().any(|w| w.meaning_unchanged) {
        v.count(UNCHANGED_RUNS_NONE);
    }
}

/// After every step (property consumed-only-by-what-a-return-dealt-with, and entered-only-for-what-is-new): of every
/// cell and every block that runs it, what the walk shows the cell consumed and which versions of the block are new to
/// it are what the histories' own reading gives, from the returns that were taken alone.
pub fn consumption(v: &mut Verdict, flow: &Flow, reading: &Reading) {
    let now = Seq(u64::MAX);
    let shown = view(flow, reading.records);
    for (cell, seen) in flow.cells().iter().zip(&shown.cells) {
        for input in &seen.runs_on {
            v.count(CONSUMED_CHECKED);
            let consumed = reading.consumed(&cell.id, &input.block, now);
            let new: Vec<Seq> = (reading.new_to(&cell.id, &input.block, now).iter())
                .map(|x| x.at)
                .collect();
            if input.consumed != consumed || input.new_versions != new {
                v.fail(
                    CONSUMED,
                    format!(
                        "{} shows {} consumed at {:?} and new at {:?}; the returns taken give {consumed:?} and {new:?}",
                        cell.id, input.block, input.consumed, input.new_versions
                    ),
                );
            }
        }
    }
}

/// What must hold of each decision as it is taken in the room the engine left the work. `paused` says whether the
/// records have the work paused.
pub fn decision(v: &mut Verdict, flow: &Flow, reading: &Reading, d: &Decision, room: Room, paused: bool, seed: u64) {
    let records = reading.records;
    // Property 3, the decision is a function of the records (property records-give-the-same-walk; principle
    // decide-purely): the same records walked again in the same room give the same decision, and so do the same
    // entries at the same places listed in another order, as a store may give them back.
    v.count(DECIDED_AGAIN);
    if decide_in(flow, records, room) != *d {
        v.fail(PURE, "walking the same records again gives another decision".into());
    }
    v.count(DECIDED_SHUFFLED);
    let other = decide_in(flow, &shuffled(records, seed), room);
    if other != *d {
        v.fail(PURE, format!("the same records in another order give {other:?}"));
    }

    question_holds(v, flow, reading, d);
    rest_read(v, flow, reading, d);
    read_by_default(v, flow, reading);
    let merge = flow.cells().len() - 1;
    match d {
        Decision::Wait { at, on } => {
            let i = flow.place(at).expect("the work waits at a cell of the flow");
            for o in on {
                match o {
                    Waited::Limit { runs } => limit(v, flow, reading, at, *runs),
                    Waited::Calls { runs } => calls_limit(v, flow, reading, at, *runs),
                    Waited::Precondition {
                        on: Condition::Test(test),
                        by,
                    } => {
                        held(v, flow, reading, i, test);
                        made_by(v, flow, reading, at, test, by);
                        holds_back(v, flow, reading, i, test);
                    }
                    Waited::Precondition { on, .. } => {
                        if reading.key_holds(flow, on, i) {
                            v.fail(HELD, format!("the work waits at {at} on {on:?}, which holds"));
                        }
                    }
                    Waited::New { block, by } => {
                        v.count(MAKERS_CHECKED);
                        let outsiders = flow.outsiders(block);
                        let writes = |m: &Maker| match m {
                            Maker::Owner => outsiders.is_some_and(|o| o.people || o.by_owner),
                            Maker::Outside { source } => outsiders.is_some_and(|o| o.outside.as_ref() == Some(source)),
                            Maker::Cell { cell } => flow.writers(block).any(|c| &c.id == cell),
                        };
                        let once = by.windows(2).all(|w| w[0] < w[1]);
                        let last = i + 1 == flow.cells().len() && flow.cells()[i].runs_on.contains(block);
                        if !last || by.is_empty() || !once || !by.iter().all(writes) {
                            v.fail(
                                MAKERS,
                                format!("the work waits at {at} for a new version of {block} from {by:?}, which does not hold"),
                            );
                        }
                    }
                    Waited::Call { .. }
                    | Waited::Slot
                    | Waited::Turn(_)
                    | Waited::Answer { .. }
                    | Waited::Outside { .. } => {}
                }
            }
            first_entered(v, flow, reading, i);
        }
        Decision::Run { cell, .. } => {
            let i = flow.place(cell).expect("a cell of the flow");
            first_entered(v, flow, reading, i);
            way_back_first(v, flow, reading, i);
            begins_held(v, flow, reading, i);
        }
        Decision::GoOn { run, .. } => {
            v.count(GOING_ON);
            let s = reading.started[run];
            let i = flow.place(&s.cell);
            if !i.is_some_and(|i| reading.applies(flow, i)) {
                v.fail(
                    REST,
                    format!("run {run:?} of {} goes on, though its cell is skipped", s.cell),
                );
            }
            if let Some(i) = i {
                first_entered(v, flow, reading, i);
                begins_held(v, flow, reading, i);
            }
        }
        Decision::Abandon { run, because, .. } => abandoned(v, flow, reading, *run, because),
        Decision::Hurry {
            run,
            turned_to,
            block,
            version,
            ..
        } => hurried(v, flow, reading, *run, turned_to, block, *version),
        Decision::Stalled { at, on, by } => stalled(v, flow, reading, at, on, by),
        _ => {}
    }
    let merge_begins = match d {
        Decision::Run { cell, .. } => flow.place(cell) == Some(merge),
        Decision::GoOn { cell, .. } => {
            !paused
                && room.slot
                && (room.turn.is_none() || !flow.cells()[merge].turn)
                && flow.place(cell) == Some(merge)
        }
        _ => false,
    };
    if merge_begins {
        settled(v, flow, reading);
    }
}

/// Counts the keys of the cells that read a block never written which has a default, so that the histories prove they
/// reach the case in which a key holds or fails by a default (decision conditions-and-preconditions; the reading and the
/// walk both read a block never written as its default).
fn read_by_default(v: &mut Verdict, flow: &Flow, reading: &Reading) {
    for cell in flow.cells() {
        for key in cell.applies.iter().chain(&cell.requires) {
            let blocks: Vec<&BlockId> = match key {
                Condition::Is { block, .. } => vec![block],
                Condition::Test(test) => flow.tests()[test].reads.iter().collect(),
            };
            if blocks
                .iter()
                .any(|b| reading.current(b).is_none() && flow.default_of(b).is_some())
            {
                v.count(READ_BY_DEFAULT);
            }
        }
    }
}

/// Property a-work-comes-to-rest, and no work stalls but where nothing can move it: where the work stands is read from
/// the records alone ([`Reading::rest`]), and the decision must stand there, whatever kind it says: ended; stalled,
/// with the keys that do not hold; waiting at the same cell; or moving at the same cell, which the pause, a slot or the
/// work's turn may hold back. A stall the decision calls a wait, or a wait it calls
/// a stall, is found here, and no kind is taken from the decision.
fn rest_read(v: &mut Verdict, flow: &Flow, reading: &Reading, d: &Decision) {
    let rest = reading.rest(flow);
    let same = match (&rest, d) {
        (Rest::Ended, Decision::Ended(_)) => true,
        (Rest::Stalled { at, on }, Decision::Stalled { at: a, on: o, .. }) => {
            at == a && on.len() == o.len() && on.iter().all(|k| o.contains(k))
        }
        (Rest::Waiting { at }, Decision::Wait { at: a, on }) => {
            at == a && !on.iter().all(|w| matches!(w, Waited::Slot | Waited::Turn(_)))
        }
        (Rest::Moving { at }, Decision::Wait { at: a, on }) => {
            at == a
                && on
                    .iter()
                    .all(|w| matches!(w, Waited::Slot | Waited::Turn(_) | Waited::Call { on: None, .. }))
        }
        (
            Rest::Moving { at },
            Decision::Run { cell, .. }
            | Decision::GoOn { cell, .. }
            | Decision::Busy { cell, .. }
            | Decision::Paused { cell }
            | Decision::Hurry { cell, .. }
            | Decision::Abandon { cell, .. },
        ) => at == cell,
        _ => false,
    };
    if !same {
        v.fail(
            REST_READ,
            format!("the records read {rest:?}, and the decision is {d:?}"),
        );
    }
}

/// Property a-question-holds-its-cell (design document `data-and-context`, 32): while a question that waits holds the
/// work, by the histories' own reading of the questions and the answers, the decision stands at its cell or before it,
/// the first such cell in the order whose condition is met now: nothing after it runs, goes on, has a round under way
/// or is waited or stalled at, and the work does not merge. A question of a cell that is skipped holds the work at no
/// cell: the work is never waited for its answer.
pub fn question_holds(v: &mut Verdict, flow: &Flow, reading: &Reading, d: &Decision) {
    let now = Seq(u64::MAX);
    let standing = reading.holding(now);
    let applies = |cell: &decide::CellId| flow.place(cell).is_some_and(|i| reading.applies(flow, i));
    for (name, cell) in standing.iter().filter(|(_, cell)| !applies(cell)) {
        v.count(FOLDED_WHILE_SKIPPED);
        if let Decision::Wait { on, .. } = d
            && on
                .iter()
                .any(|w| matches!(w, Waited::Answer { question } if question == name))
        {
            v.fail(
                QUESTION_FOLDED,
                format!("the question {name} of {cell}, which is skipped, is waited for, in {d:?}"),
            );
        }
    }
    let held = (standing.iter())
        .filter(|(_, cell)| applies(cell))
        .filter_map(|(_, cell)| flow.place(cell))
        .min();
    let Some(q) = held else {
        return;
    };
    v.count(HELD_BY_A_QUESTION);
    let at = match d {
        Decision::Run { cell, .. } | Decision::GoOn { cell, .. } | Decision::Busy { cell, .. } => flow.place(cell),
        Decision::Wait { at, .. } | Decision::Stalled { at, .. } => flow.place(at),
        Decision::Ended(End::Merged) => Some(flow.cells().len()),
        _ => None,
    };
    // A run under way, its sent-back rounds included, ends before anything else begins, and the last cell's run ends the
    // work: one that began while no question held the work before its cell is no breach, though one holds it now.
    let ending = match d {
        Decision::Busy { run, .. } => Some(*run),
        Decision::Ended(End::Merged) => {
            let last = &flow.cells()[flow.cells().len() - 1].id;
            reading
                .records
                .started
                .iter()
                .rev()
                .find(|x| x.cell == *last)
                .map(|x| x.run)
        }
        _ => None,
    };
    let began_clear = ending.is_some_and(|run| {
        let r = reading.records;
        let began = r.started.iter().find(|x| x.run == run).map(|x| x.at);
        began.is_some_and(|began| {
            let then = r.before(began);
            let before = Reading::new(flow, &then);
            let held_then = (before.holding(now).iter())
                .filter(|(_, cell)| flow.place(cell).is_some_and(|j| before.applies(flow, j)))
                .filter_map(|(_, cell)| flow.place(cell))
                .min();
            at.is_some_and(|j| held_then.is_none_or(|h| h >= j))
        })
    });
    if let Some(j) = at
        && j > q
        && !began_clear
    {
        v.fail(
            QUESTION_HOLDS,
            format!(
                "a question of {} holds the work there, and the walk decides {d:?}",
                flow.cells()[q].id
            ),
        );
    }
}

/// Property entered-only-for-what-is-new, the order: where the walk enters a cell, goes on with its run or waits at it,
/// no cell before it that applies has a run of its own at rest, anything to be entered for, calls it waits for, or a
/// precondition that does not hold, by the histories' own reading, whoever wrote what is new to it. A precondition only
/// the outside makes hold, of a cell that has finished a run, holds back the cell the walk comes to and not the cells it
/// passes.
fn first_entered(v: &mut Verdict, flow: &Flow, reading: &Reading, i: usize) {
    let now = Seq(u64::MAX);
    let cells = flow.cells();
    for (j, cell) in cells[..i].iter().enumerate() {
        if !reading.applies(flow, j) {
            continue;
        }
        let at_rest = at_rest(reading, &cell.id);
        let entering = reading.entering(flow, cell, now);
        let owed_open = reading.owed(&cell.id, now).iter().any(|c| !reading.done(*c, now));
        let unmet =
            (cell.requires.iter()).any(|key| !reading.key_holds(flow, key, j) && !held_back(reading, &cell.id, key));
        if at_rest || !entering.is_empty() || owed_open || unmet {
            v.fail(
                FIRST,
                format!(
                    "the walk passes {} to {}, though it is at rest {at_rest}, has {entering:?} to be entered for, \
                     waits for calls {owed_open} or for a precondition {unmet}",
                    cell.id, cells[i].id
                ),
            );
        }
    }
}

/// Counts where the walk enters the cell at place `i` only for what cells after it wrote, a way back, while a cell after
/// it that applies has something of its own to be entered for, by the histories' own reading: the case in which the
/// walk could take the later cell first, which [`first_entered`] holds it not to.
fn way_back_first(v: &mut Verdict, flow: &Flow, reading: &Reading, i: usize) {
    let now = Seq(u64::MAX);
    let cells = flow.cells();
    let reasons = reading.entering(flow, &cells[i], now);
    let results = reasons.iter().any(|r| matches!(r, Reason::Results { .. }));
    if results || !reading.way_round(flow, i, &reasons, now) {
        return;
    }
    let own = |k: usize| {
        let entering = reading.entering(flow, &cells[k], now);
        !entering.is_empty() && !reading.way_round(flow, k, &entering, now)
    };
    if ((i + 1)..cells.len()).any(|k| reading.applies(flow, k) && own(k)) {
        v.count(WAY_BACK_FIRST);
    }
}

/// Whether the key is a precondition that only the outside makes hold, of a cell that has finished a run, by the
/// histories' own reading: the histories' one such precondition is [`ITEMS_MERGED`], on a block only the outside writes.
fn held_back(reading: &Reading, cell: &decide::CellId, key: &Condition) -> bool {
    matches!(key, Condition::Test(test) if test.as_str() == ITEMS_MERGED)
        && (reading.records.started.iter()).any(|s| &s.cell == cell && reading.finished.contains_key(&s.run))
}

/// A further property, of the work held back for what only the outside makes hold: where the work waits at a cell on
/// [`ITEMS_MERGED`], the precondition is of that cell or of a cell before it that applies and has finished a run, never
/// of a cell after it.
fn holds_back(v: &mut Verdict, flow: &Flow, reading: &Reading, i: usize, test: &decide::TestName) {
    if test.as_str() != ITEMS_MERGED {
        return;
    }
    let key = Condition::Test(test.clone());
    let Some(owner) = flow.cells().iter().position(|c| c.requires.contains(&key)) else {
        v.fail(HOLDS_BACK, format!("the work waits on {test}, which no cell requires"));
        return;
    };
    let holds = owner < i && reading.applies(flow, owner) && held_back(reading, &flow.cells()[owner].id, &key);
    if owner > i || (owner < i && !holds) {
        v.fail(
            HOLDS_BACK,
            format!(
                "the work waits at {} on {test}, which {} requires, a cell that is skipped, has no finished run or is after it",
                flow.cells()[i].id,
                flow.cells()[owner].id
            ),
        );
    } else if owner < i {
        v.count(HELD_BACK);
    }
}

/// A round begins at the cell at place `i`, whether as a run or as a run going on, while no precondition that only the
/// outside makes hold, of that cell or of a cell before it that applies and has finished a run, does not hold, by the
/// histories' own reading: the work is held back there and begins nothing. A cell that is skipped holds nothing.
fn begins_held(v: &mut Verdict, flow: &Flow, reading: &Reading, i: usize) {
    for (j, cell) in flow.cells()[..=i].iter().enumerate() {
        if !reading.applies(flow, j) {
            continue;
        }
        if let Some(key) =
            (cell.requires.iter()).find(|key| held_back(reading, &cell.id, key) && !reading.key_holds(flow, key, j))
        {
            v.fail(
                HOLDS_BACK,
                format!(
                    "a round begins at {}, though {key:?}, which only the outside makes hold, does not hold for {}",
                    flow.cells()[i].id,
                    cell.id
                ),
            );
        }
    }
}

/// Whether a run of the cell has started and neither finished nor been abandoned, by the histories' own reading.
fn at_rest(reading: &Reading, cell: &decide::CellId) -> bool {
    let records = reading.records;
    (records.started.iter()).any(|s| {
        &s.cell == cell && !reading.finished.contains_key(&s.run) && !records.abandoned.iter().any(|a| a.run == s.run)
    })
}

/// A further property, of a stalled work (principles decide-purely and no-unseen-spending-loop: a work that cannot go
/// on by itself says why): nothing the flow lets run before where it stands can run, nor anything after its last cell
/// where it stands there; what it waits for there does not hold, and no person or source outside the work could make
/// it hold by writing a block it reads that keeps it from holding; no call waits there; and each cell it names writes a
/// block it waits for, once, in the order of the walk, with the reason the histories' reading gives: held at or after
/// where the work stands, skipped where its condition does not hold, and else with nothing new.
fn stalled(
    v: &mut Verdict,
    flow: &Flow,
    reading: &Reading,
    at: &decide::CellId,
    on: &[Condition],
    by: &[decide::Stalling],
) {
    v.count(STALLED);
    let now = Seq(u64::MAX);
    let cells = flow.cells();
    let i = flow.place(at).expect("the work is stalled at a cell of the flow");
    let cell = &cells[i];
    let unmet: Vec<&Condition> = (cell.requires.iter())
        .filter(|key| !reading.key_holds(flow, key, i))
        .collect();
    if on.iter().any(|key| reading.key_holds(flow, key, i)) || unmet.iter().any(|key| !on.contains(key)) {
        v.fail(
            STALLED_RIGHT,
            format!("the work is stalled at {at} on {on:?}, while the keys that do not hold there are {unmet:?}"),
        );
    }
    let records = reading.records;
    let open_call = (records.called.iter()).any(|c| {
        reading.started[&c.run].cell == *at
            && !reading.done(c.call, now)
            && !records.abandoned.iter().any(|a| a.run == c.run)
    });
    if open_call {
        v.fail(
            STALLED_RIGHT,
            format!("the work is stalled at {at}, where a call waits"),
        );
    }
    // What it waits for: the blocks the keys read, or, where it waits on none, those that run its last cell.
    let read: Vec<BlockId> = if on.is_empty() {
        if i != cells.len() - 1 {
            v.fail(
                STALLED_RIGHT,
                format!("the work is stalled at {at} on nothing, which is not its last cell"),
            );
        }
        for (j, other) in cells.iter().enumerate() {
            if reading.applies(flow, j) && !reading.entering(flow, other, now).is_empty() {
                v.fail(
                    FIRST,
                    format!(
                        "the work is stalled at its last cell, and {} has something new",
                        other.id
                    ),
                );
            }
        }
        cell.runs_on.clone()
    } else {
        first_entered(v, flow, reading, i);
        (on.iter())
            .flat_map(|key| match key {
                Condition::Test(test) => flow.tests()[test].reads.clone(),
                Condition::Is { block, .. } => vec![block.clone()],
            })
            .collect()
    };
    // No person or source outside the work writes a block that keeps a key from holding, as the reading sees it.
    for key in on {
        let keeping: Vec<BlockId> = match key {
            Condition::Is { block, .. } => vec![block.clone()],
            Condition::Test(test) => {
                let named = &flow.tests()[test];
                let has = |b: &BlockId| {
                    reading
                        .value_now(flow, b)
                        .is_some_and(|x| Some(x) == named.is.as_deref())
                };
                let by_outsider = |b: &BlockId| {
                    reading
                        .current(b)
                        .is_some_and(|x| matches!(x.by, Writer::Person | Writer::Outside) && has(b))
                };
                (named.reads.iter())
                    .filter(|b| match named.kind {
                        TestKind::All => !has(b),
                        TestKind::AllContent => reading.current(b).is_none_or(|x| x.empty),
                        TestKind::Any | TestKind::AnyContent => true,
                        TestKind::None => has(b),
                        TestKind::NoneStanding => by_outsider(b),
                    })
                    .cloned()
                    .collect()
            }
        };
        if let Some(b) = keeping
            .iter()
            .find(|b| flow.outsiders(b).is_some_and(|o| o.people || o.outside.is_some()))
        {
            v.fail(
                STALLED_RIGHT,
                format!("the work is stalled at {at} on {key:?}, which {b}, written from outside the cells, keeps"),
            );
        }
    }
    // At its last cell it waits, not stalls, where a person or a source outside the work writes a block that runs it.
    if on.is_empty()
        && let Some(b) = (cell.runs_on.iter()).find(|b| {
            flow.outsiders(b)
                .is_some_and(|o| o.people || o.by_owner || o.outside.is_some())
        })
    {
        v.fail(
            STALLED_RIGHT,
            format!("the work is stalled at its last cell {at}, though {b}, which runs it, is written from outside the cells"),
        );
    }
    let places: Vec<usize> = (by.iter())
        .map(|s| flow.place(&s.cell).expect("a cell of the flow"))
        .collect();
    if !places.windows(2).all(|w| w[0] < w[1]) {
        v.fail(
            STALLED_RIGHT,
            format!("the work is stalled at {at}, naming {by:?} out of order or twice"),
        );
    }
    for (s, &j) in by.iter().zip(&places) {
        let writes = (cells[j].outputs.iter()).any(|b| read.contains(b));
        let why = if j >= i {
            decide::Unrun::Held
        } else if !reading.applies(flow, j) {
            let on = (cells[j].applies.iter())
                .filter(|key| !reading.key_holds(flow, key, j))
                .cloned()
                .collect();
            decide::Unrun::Skipped { on }
        } else {
            decide::Unrun::NothingNew
        };
        if !writes || s.why != why {
            v.fail(
                STALLED_RIGHT,
                format!(
                    "the work is stalled at {at}, naming {} as {:?}, which writes what it waits for {writes} and does \
                     not run as {why:?}",
                    s.cell, s.why
                ),
            );
        }
        if why == decide::Unrun::NothingNew && !reading.entering(flow, &cells[j], now).is_empty() {
            v.fail(
                FIRST,
                format!("the work is stalled at {at}, and {} has something new", s.cell),
            );
        }
    }
}

/// Property a-round-is-hurried-only-for-the-owner-turning (design document `data-and-context`, 35): a round of an
/// agent that is not the last cell's, whose finish ends the work, is told to hand in what it has only while it is under way, for a cell before its own that applies and to
/// which something that interrupts is new, by the latest version of it that the cell did not write itself, and once for
/// a version.
fn hurried(
    v: &mut Verdict,
    flow: &Flow,
    reading: &Reading,
    run: RunId,
    turned_to: &decide::CellId,
    block: &BlockId,
    version: Seq,
) {
    v.count(HURRIES);
    let s = reading.started[&run];
    let now = Seq(u64::MAX);
    let place = |c: &decide::CellId| flow.place(c);
    let before = place(turned_to).zip(place(&s.cell)).is_some_and(|(j, i)| j < i);
    let new = !reading.new_to(turned_to, block, now).is_empty();
    let applies = place(turned_to).is_some_and(|j| reading.applies(flow, j));
    let agent = place(&s.cell).is_some_and(|i| i + 1 < flow.cells().len() && flow.cells()[i].slot);
    let r = reading.records;
    let under_way = r.rounds.iter().filter(|x| x.run == run).count()
        > r.returned.iter().filter(|x| x.run == run).count()
        && !r.finished.iter().any(|f| f.run == run)
        && !r.abandoned.iter().any(|a| a.run == run);
    let theirs = (reading.of(block).iter().rev())
        .find(|w| !matches!(&w.by, Writer::Cell(c, _) if c == turned_to))
        .map(|w| w.at);
    let once = !r
        .hurried
        .iter()
        .any(|h| h.run == run && &h.block == block && h.version == version);
    if !(before && new && applies && agent && under_way && flow.interrupts(block) && theirs == Some(version) && once) {
        v.fail(
            HURRIED,
            format!(
                "the round of run {run:?} of {} is told to hand in what it has, for {block} at {version:?} turned to {turned_to}, which the records do not bear out",
                s.cell
            ),
        );
    }
}

/// Why a run was abandoned (properties one-round-of-a-work-at-a-time and consumed-only-by-what-a-return-dealt-with): as
/// cancelled only in a cancelled work; as no longer applying only when its cell is skipped; as stopped only while a
/// round of it, an act of the engine's or the last cell's, is under way, for a cell before it that applies, to which something that
/// interrupts is new.
pub fn abandoned(v: &mut Verdict, flow: &Flow, reading: &Reading, run: RunId, because: &Abandoning) {
    let s = reading.started[&run];
    let now = Seq(u64::MAX);
    let ok = match because {
        Abandoning::Cancelled => reading.records.cancelled().is_some(),
        Abandoning::MergedOutside => reading.records.merged_outside().is_some(),
        Abandoning::NoLongerApplies => !(flow.place(&s.cell)).is_some_and(|i| reading.applies(flow, i)),
        Abandoning::Stopped { cell, block } => {
            v.count(STOPS);
            let place = |c: &decide::CellId| flow.place(c);
            let before = place(cell).zip(place(&s.cell)).is_some_and(|(j, i)| j < i);
            let new = !reading.new_to(cell, block, now).is_empty();
            let applies = place(cell).is_some_and(|j| reading.applies(flow, j));
            let untold = place(&s.cell).is_some_and(|i| i + 1 == flow.cells().len() || !flow.cells()[i].slot);
            before && new && applies && untold && flow.interrupts(block)
        }
    };
    if !ok {
        let property = match because {
            Abandoning::Stopped { .. } => STOPPED,
            _ => REST,
        };
        v.fail(
            property,
            format!(
                "run {run:?} of {} is abandoned as {because:?}, which the records do not bear out",
                s.cell
            ),
        );
    }
}

/// A further property, of the preconditions (decision conditions-and-preconditions: what a work waits for is the
/// precondition not met): a work waits on a precondition only while, by the histories' own reading, it does not hold.
/// So the merge waits on the judge's verdict only while it stands at no: never for the no of a judge that is skipped.
fn held(v: &mut Verdict, flow: &Flow, reading: &Reading, i: usize, test: &decide::TestName) {
    if reading.holds(flow, test, i) {
        v.fail(
            HELD,
            format!("the work waits at {} on {test}, which holds", flow.cells()[i].id),
        );
    } else if flow.tests()[test].kind == TestKind::NoneStanding {
        let latest = reading.current(&VERDICT.into());
        if latest.is_some_and(|x| x.by == Writer::Person) {
            v.count(PERSON_NO_HOLDS);
        } else {
            v.count(STANDING_NO_HOLDS);
        }
    }
}

/// A further property, of who a precondition waits for (principle decide-purely: a wait says who can give it; decision
/// conditions-and-preconditions): a work waits on a precondition for someone, each named once, and each it names
/// writes, by the flow, a block the test reads that keeps it from holding by the histories' own reading: one without
/// the value for a test that every block has it, any for a test that one has it, and one with the value for the others.
fn made_by(
    v: &mut Verdict,
    flow: &Flow,
    reading: &Reading,
    at: &decide::CellId,
    test: &decide::TestName,
    by: &[Maker],
) {
    v.count(MAKERS_CHECKED);
    let named = &flow.tests()[test];
    let has = |b: &BlockId| {
        reading
            .value_now(flow, b)
            .is_some_and(|x| Some(x) == named.is.as_deref())
    };
    let holding: Vec<&BlockId> = (named.reads.iter())
        .filter(|b| match named.kind {
            TestKind::All => !has(b),
            TestKind::AllContent => reading.current(b).is_none_or(|x| x.empty),
            TestKind::Any | TestKind::AnyContent => true,
            TestKind::None | TestKind::NoneStanding => has(b),
        })
        .collect();
    let writes = |m: &Maker, b: &BlockId| {
        let outsiders = flow.outsiders(b);
        match m {
            Maker::Owner => outsiders.is_some_and(|o| o.people),
            Maker::Outside { source } => outsiders.is_some_and(|o| o.outside.as_ref() == Some(source)),
            Maker::Cell { cell } => flow.writers(b).any(|c| &c.id == cell),
        }
    };
    let once = by.windows(2).all(|w| w[0] < w[1]);
    if by.is_empty() || !once || !by.iter().all(|m| holding.iter().any(|b| writes(m, b))) {
        v.fail(
            MAKERS,
            format!(
                "the work waits at {at} on {test} for {by:?}, though the blocks keeping it from holding are {holding:?}"
            ),
        );
    }
}

/// Property no-merge-on-what-is-not-settled, which is there because a merge cannot be taken back: as a round of the
/// merge begins, any of which may be its last, every precondition of the merge holds by the histories' own reading. For
/// the judges' verdicts that is said from the records ([`Reading::refused`]): no round of the merge begins while some
/// judge that applies now has, as its own last write of its verdict, no, with no person's write of the verdict since,
/// nor while a person's no is the latest write. And nothing is new to a cell before the merge that is not skipped.
fn settled(v: &mut Verdict, flow: &Flow, reading: &Reading) {
    v.count(MERGE_ROUNDS);
    let cells = flow.cells();
    let m = cells.len() - 1;
    let merge = &cells[m];
    for key in &merge.requires {
        if !reading.key_holds(flow, key, m) {
            v.fail(SETTLED, format!("the merge begins a round while {key:?} does not hold"));
        }
    }
    // The merge begins over a no that a judge wrote last and that holds nothing, the judge being skipped.
    let verdict = reading.current(&VERDICT.into());
    let skipped_no = verdict.is_some_and(|x| match &x.by {
        Writer::Cell(judge, _) => {
            x.value.as_deref() == Some("no") && flow.place(judge).is_some_and(|j| !reading.applies(flow, j))
        }
        Writer::Person | Writer::Outside => false,
    });
    if skipped_no {
        v.count(SKIPPED_NO_PASSES);
    }
    let now = Seq(u64::MAX);
    for (i, cell) in cells[..m].iter().enumerate() {
        if !reading.applies(flow, i) {
            continue;
        }
        let reasons = reading.entering(flow, cell, now);
        if !reasons.is_empty() {
            v.fail(
                SETTLED,
                format!(
                    "the merge begins a round while {} has something new: {reasons:?}",
                    cell.id
                ),
            );
        }
    }
}

/// Who wrote what is new, the count: a work waits at a cell's limit of ways round only when the cell's last finished
/// runs since the owner last let it go on, as many in a row as the wait says and at least its limit, were each a way
/// round that dealt with something, and the run it would start is one too (plan, D2).
fn limit(v: &mut Verdict, flow: &Flow, reading: &Reading, at: &decide::CellId, runs: u32) {
    v.count(LIMITS_CHECKED);
    let i = flow.place(at).expect("the work waits at a cell of the flow");
    let cell = &flow.cells()[i];
    let now = Seq(u64::MAX);
    let in_a_row = reading.ways_round_in_a_row(flow, i, now);
    if runs < cell.limit || (runs as usize) != in_a_row {
        v.fail(
            SPOKE,
            format!(
                "the work waits at {at}'s limit of {} after {runs} ways round, and the records give {in_a_row} in a \
                 row",
                cell.limit
            ),
        );
    }
    let next = reading.entering(flow, cell, now);
    if !reading.way_round(flow, i, &next, now) {
        v.fail(
            SPOKE,
            format!("the work waits at {at}'s limit, and its next run would be no way round: {next:?}"),
        );
    }
}

/// The count of calls: a work waits at a cell's limit of calls only when its last finished runs since the owner last
/// let it go on, as many in a row as the wait says and at least its limit, each asked for calls and dealt with
/// nothing, and the cell would be entered for their results (plan, D1).
fn calls_limit(v: &mut Verdict, flow: &Flow, reading: &Reading, at: &decide::CellId, runs: u32) {
    v.count(CALL_LIMITS_CHECKED);
    let i = flow.place(at).expect("the work waits at a cell of the flow");
    let cell = &flow.cells()[i];
    let now = Seq(u64::MAX);
    let in_a_row = reading.asked_in_a_row(at, now);
    let results = (reading.entering(flow, cell, now).iter()).any(|r| matches!(r, Reason::Results { .. }));
    if runs < cell.calls || (runs as usize) != in_a_row || !results {
        v.fail(
            SPOKE,
            format!(
                "the work waits at {at}'s limit of {} calls after {runs} runs that asked; the records give {in_a_row} \
                 in a row, and it would be entered for results: {results}",
                cell.calls
            ),
        );
    }
}

/// A person's write reaches the cells it runs (the design of data and context: whoever wrote a version, the cells it
/// runs are entered for it until a return of each deals with it). Once the history has come to rest, no version a
/// person wrote of a block is new to a cell it runs that is not skipped. Exempt are, where the work waits at a cell,
/// that cell and every cell after it; where the work is paused, the cell it would go on with or run once let on and
/// every cell after it; a cancelled work, all of whose cells are, since it stops wherever it is; and in a merged work,
/// the versions written after the merge's last round began, the cells being taken as they were then.
pub fn reaches(v: &mut Verdict, flow: &Flow, records: &Records, moments: &[Moment]) {
    let cells = flow.cells();
    let merge = cells.len() - 1;
    let place = |cell: &decide::CellId| flow.place(cell).expect("a cell of the flow");
    let (then, exempt_from) = match Reading::new(flow, records).rest(flow) {
        Rest::Ended if records.stopped().is_some() => return,
        Rest::Ended => {
            let began = moments.iter().rev().find(|m| match &m.decision {
                Decision::Run { cell, .. } | Decision::GoOn { cell, .. } => place(cell) == merge,
                _ => false,
            });
            let Some(m) = began else {
                v.fail(REACHES, "the work merged and no round of the merge began".into());
                return;
            };
            (as_of(records, m.upto), merge)
        }
        Rest::Waiting { at } => (records.clone(), place(&at)),
        Rest::Stalled { at, on } if !on.is_empty() => (records.clone(), place(&at)),
        Rest::Stalled { .. } => (records.clone(), cells.len()),
        // A work let on goes on at this cell: the pause, which holds the cell back, is lifted.
        Rest::Moving { at } if decide::paused(records) => (records.clone(), place(&at)),
        Rest::Moving { at } => {
            v.fail(
                REACHES,
                format!("the history ended without coming to rest: it moves at {at}"),
            );
            return;
        }
    };
    let reading = Reading::new(flow, &then);
    let now = Seq(u64::MAX);
    for (i, cell) in cells[..exempt_from].iter().enumerate() {
        if !reading.applies(flow, i) {
            continue;
        }
        for block in &cell.runs_on {
            let new = reading.new_to(&cell.id, block, now);
            for pv in reading.of(block).iter().filter(|x| x.by == Writer::Person) {
                v.count(PERSON_VERSIONS_REACHED);
                if new.iter().any(|n| n.at == pv.at) {
                    v.fail(
                        REACHES,
                        format!(
                            "the version of {block} a person wrote at {:?} is still new to {} at rest",
                            pv.at, cell.id
                        ),
                    );
                }
            }
        }
    }
}

/// Property 3 on the whole history: walking the records as they were at each moment the driver took a decision gives
/// the decision it took (property records-give-the-same-walk).
pub fn replay(v: &mut Verdict, flow: &Flow, records: &Records, moments: &[Moment]) {
    for m in moments {
        v.count(MOMENTS_REPLAYED);
        let then = decide_in(flow, &as_of(records, m.upto), m.room);
        if then != m.decision {
            v.fail(
                PURE,
                format!(
                    "the records as they were at {:?} give {then:?}, and the decision then was {:?}",
                    m.upto, m.decision
                ),
            );
        }
    }
}
