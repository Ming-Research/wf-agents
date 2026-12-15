//! The engine's loop, rule by rule: each test takes a small work through `handle` and says what the records hold and
//! what is to be done outside, as a whole. What each test expects is taken from the crate's documentation and the
//! design tree, never from its code. The tests are kept in modules by subject, so that a new test goes into
//! the module of what it tests.

mod abandoning;
mod architect;
mod bounded;
mod calls;
mod cancelling;
mod changing_nothing;
mod ending;
mod engine_asks;
mod events;
mod failing;
mod failing_kinds;
mod following;
mod gathering;
mod given;
mod held;
mod held_two;
mod limits;
mod made_again;
mod marking;
mod merge_landed;
mod merge_landed_orders;
mod merging_outside;
mod must_write;
mod named_tests;
mod new_requests;
mod paused_answers;
mod pausing;
mod pending;
mod questions;
mod rebuilt;
mod refused;
mod remarking;
mod room;
mod sessions;
mod stalling;
mod studying;
mod talking;
mod times;
mod words;

use std::collections::BTreeMap;

use decide::run::{Limit, Unmet};
use decide::{BlockId, Cause, HaltId, Outsider, Pauser, RunId, Seq, Who};
use engine::{
    Ask, Came, Effect, Event, Given, Halt, Handed, LaunchId, Refused, Spent, Taken, Time, Work, handle, pending,
};
use flow::{Compiled, Has, Source, compile};

/// A writer that reads a request, the outside's main and the opinions on what it wrote, which people write as a note
/// besides; a judge that writes opinions for it and a verdict, a choice; and a merge, the engine's own cell, that waits
/// for the owner's word: a choice, `go`, that people write and a named test reads. Returns may be sent back twice, a
/// run may make three calls, and a cell may go round three times.
fn judged() -> Compiled {
    compile(&judged_source(), &has(&["main"])).expect("the definition compiles")
}

/// The files of the judged flow.
fn judged_source() -> Source {
    let flow = r#"
        name = "judged"
        order = ["write", "judge", "merge"]
        [limits]
        runs = 3
        returns = 2
        calls = 3
        leaves = 3
    "#;
    let waits = flow::waits_file();
    let merge_act = flow::act_file("merge");
    let parts = [
        (merge_act.as_str(), "ends_work = true\n"),
        (waits.as_str(), include_str!("../../../../../flow/agents/waits.toml")),
        ("lines/main.toml", ""),
        ("lines/other.toml", ""),
        (
            "tests/may_merge.toml",
            "says = \"The owner let the work merge\"\nkind = \"all\"\nreads = [\"go\"]\nis = \"yes\"\n",
        ),
        ("blocks/request.toml", "from = \"owner\"\n"),
        ("blocks/main.toml", "from = \"main\"\n"),
        ("blocks/go.toml", "values = [\"yes\", \"no\"]\nfrom = \"owner\"\n"),
        ("blocks/opinions.toml", "from = \"owner\"\nnote = true\n"),
        ("blocks/text.toml", ""),
        ("blocks/verdict.toml", "values = [\"yes\", \"no\"]\nfrom = \"owner\"\n"),
        ("blocks/merged.toml", "shown = true\n"),
    ];
    let write = r#"
        title = "Write"
        kind = "agent"
        effort = "high"
        line = "main"
        task = "Write the text the request asks for."
        watches = ["request", "opinions", "main"]
        outputs = ["text"]

        [kinds]
        request = "last_and_latest"
        opinions = "last_and_latest"
        main = "last_and_latest"
    "#;
    let judge = r#"
        title = "Judge"
        kind = "agent"
        effort = "high"
        line = "other"
        task = "Judge the text, and give a verdict."
        watches = ["text"]
        outputs = ["opinions", "verdict"]

        [kinds]
        text = "last_and_latest"
    "#;
    let merge = r#"
        title = "Merge"
        kind = "engine"
        act = "merge"
        requires = { test = "may_merge" }
        watches = ["text", "verdict"]
        outputs = ["merged"]
    "#;
    // Beside it, the words the engine says to the owner, as beside the repository's flows.
    Source {
        flow: flow.to_string(),
        cells: [("write", write), ("judge", judge), ("merge", merge)]
            .iter()
            .map(|(id, text)| (id.to_string(), text.to_string()))
            .collect(),
        files: test_support::texts(&parts),
    }
}

/// What the engine has for the flows of these tests: these sources outside a work, and its act `merge`.
fn has(sources: &[&str]) -> Has {
    Has {
        sources: sources.iter().map(|s| s.to_string()).collect(),
        acts: ["merge".to_string()].into(),
        ..Default::default()
    }
}

/// A work on the judged flow.
struct W {
    flow: Compiled,
    work: Work,
    /// The driver's clock: the time the next event is taken at, a second after the last.
    clock: u64,
}

impl W {
    /// A new work, whose merge waits for the owner's word.
    fn new() -> Self {
        Self {
            flow: judged(),
            work: Work::default(),
            clock: START,
        }
    }

    /// Takes the event, which the loop must take, and gives what is to be done.
    fn on(&mut self, event: Event) -> Vec<Effect> {
        let now = self.tick();
        handle(&self.flow, &mut self.work, now.into(), event).expect("the event is taken")
    }

    /// The owner gives the word that lets the work merge.
    fn lets_merge(&mut self) -> Vec<Effect> {
        self.on(wrote("go", Outsider::Person, true, Some("yes")))
    }

    /// What the deciding code decides for the work as it is.
    fn decision(&self) -> decide::Decision {
        decide::decide(&self.flow.flow, &self.work.records)
    }

    /// The event, which the loop must refuse, leaving the work exactly as it was; and why.
    fn refused(&mut self, event: Event) -> Refused {
        let before = self.work.clone();
        let now = self.tick();
        let why = handle(&self.flow, &mut self.work, now.into(), event).expect_err("the event is refused");
        assert_eq!(self.work, before, "a refused event changed the work");
        why
    }

    /// Takes the write, which the loop must take; the place of the entry names the version.
    fn on_and_place(&mut self, event: Event) -> (Vec<Effect>, Seq) {
        let effects = self.on(event);
        (effects, self.last_written())
    }

    /// A person writes the block; the place of the entry names the version.
    fn person_writes(&mut self, block: &str) -> (Vec<Effect>, Seq) {
        let effects = self.on(wrote(block, Outsider::Person, true, None));
        (effects, self.last_written())
    }

    /// The round of the run under way ends with what came back.
    fn returns(&mut self, run: RunId, came: Came) -> Vec<Effect> {
        self.returns_spending(run, came, spent(1))
    }

    /// The round of the run under way ends with what came back, having taken this.
    fn returns_spending(&mut self, run: RunId, came: Came, spent: Spent) -> Vec<Effect> {
        self.on(Event::Returned { run, came, spent })
    }

    /// The time the next event is taken at; the clock moves a second on.
    fn tick(&mut self) -> Time {
        let now = Time(self.clock);
        self.clock += 1000;
        now
    }

    /// The call has its result.
    fn done(&mut self, call: HaltId) -> Vec<Effect> {
        self.on(Event::Done {
            halt: call,
            result: format!("the result of {}", call.0),
        })
    }

    /// The place of the last write by a person or the outside.
    fn last_written(&self) -> Seq {
        self.work.records.written.last().expect("a write").at
    }

    /// The place of the last finish of a run.
    fn last_finished(&self) -> Seq {
        self.work.records.finished.last().expect("a finish").at
    }

    /// A work whose writer has a request and its first round under way: the run of that round.
    fn requested() -> (Self, RunId, Seq) {
        let mut w = Self::new();
        let (effects, request) = w.person_writes("request");
        let (run, ..) = round(&effects);
        (w, run, request)
    }
}

/// The time of the first event a work takes.
const START: u64 = 1_800_000_000_000;

/// What a round took, all of it told apart by this number.
fn spent(n: u64) -> Spent {
    Spent {
        took: work::Took {
            usd_micros: n,
            uncached_tokens: 10 * n,
            cached_tokens: 100 * n,
            output_tokens: 1000 * n,
            ..work::Took::NOTHING
        },
        ..Spent::NOTHING
    }
}

/// A write by a person or the outside, its content saying what was written.
fn wrote(block: &str, by: Outsider, matters: bool, value: Option<&str>) -> Event {
    Event::Wrote {
        block: block.into(),
        by,
        content: format!("{block}, as written by {by:?}"),
        matters,
        value: value.map(str::to_string),
    }
}

/// A block handed in, its content naming it.
fn handed(block: &str, value: Option<&str>) -> Handed {
    Handed {
        block: block.into(),
        content: format!("the {block}"),
        matters: true,
        value: value.map(str::to_string),
    }
}

/// What came back: these blocks handed in.
fn hands_in(blocks: &[(&str, Option<&str>)]) -> Came {
    Came::hands_in(blocks.iter().map(|(b, v)| handed(b, *v)).collect())
}

/// What the writer hands in that does not meet what the flow requires: the judge's verdict.
fn wanting() -> Came {
    hands_in(&[("verdict", Some("yes"))])
}

fn wanting_unmet() -> Vec<Unmet> {
    vec![Unmet::NotAnOutput {
        block: "verdict".into(),
    }]
}

fn tool(name: &str) -> Ask {
    Ask::Tool {
        name: name.to_string(),
        input: format!("what {name} is run on"),
    }
}

fn question(who: Who) -> Ask {
    Ask::Person {
        who,
        question: "which way?".to_string(),
    }
}

/// The one round the engine gives to be done: its run, cell, number and what it is given.
fn round(effects: &[Effect]) -> (RunId, String, usize, Given) {
    match effects {
        [
            Effect::Round {
                run,
                cell,
                number,
                given,
            },
        ] => (*run, cell.0.clone(), *number, given.clone()),
        other => panic!("not one round: {other:?}"),
    }
}

fn round_effect(run: RunId, cell: &str, number: usize, given: Given) -> Effect {
    Effect::Round {
        run,
        cell: cell.into(),
        number,
        given,
    }
}

/// Why a run started and the version of each block it started from, as its first round's task is read with them.
type Start = (Vec<Cause>, BTreeMap<BlockId, Option<Seq>>);

fn started_with(because: Vec<Cause>, basis: &[(&str, Option<Seq>)]) -> Start {
    let basis = basis.iter().map(|(b, v)| (BlockId::from(*b), *v)).collect();
    (because, basis)
}

/// Why the run started and what it started from, as its entry of the records says.
fn start_of(w: &W, run: RunId) -> Start {
    let started = (w.work.records.started.iter())
        .find(|s| s.run == run)
        .expect("the run started");
    (started.because.clone(), started.basis.clone())
}

fn changed(block: &str, was: Option<Seq>, behind: bool) -> Cause {
    Cause::Changed {
        block: block.into(),
        was,
        worked: was,
        behind,
    }
}

/// The calls given to be made, each with its run and what it is.
fn calls_of(effects: &[Effect]) -> Vec<(HaltId, RunId, Halt)> {
    (effects.iter())
        .map(|e| match e {
            Effect::Halt { halt: call, run, what } => (*call, *run, what.clone()),
            other => panic!("not a call: {other:?}"),
        })
        .collect()
}
