//! What the engine reads of a work as it takes each kind of thing that happens to it: as many entries of a work with a
//! long history as of one with a short history that stands alike, so that a step of a work that never ends, as a
//! project's architect's, reads no more as its history grows (principle what-grows-is-read-in-bounded-parts). What is
//! counted is what the index kept of the records, and the lists and maps of the records and the work, count as read
//! ([`decide::entries_read`]): a reading of a whole list is counted, however it is written.

use decide::Obstacle;
use decide::run::Failure;
use engine::spoken::To;
use work::{Measures, Reading};

use super::questions::{ASKED, asked, asking_cell, own};
use super::*;

/// A flow that never ends, as a project's architect's: a writer that the owner's request runs, on the line `main`, with
/// questions and words of its own, and the block that says whether every question that stands has the owner's answer.
fn endless() -> Compiled {
    let flow = r#"
        name = "endless"
        order = ["write"]
        [limits]
        runs = 3
        returns = 2
        calls = 3
    "#;
    let waits = flow::waits_file();
    let mut files = test_support::texts(&[
        (waits.as_str(), include_str!("../../../../../flow/agents/waits.toml")),
        ("lines/main.toml", ""),
        ("blocks/request.toml", "from = \"owner\"\n"),
        ("blocks/text.toml", ""),
        ASKED,
    ]);
    files.extend(own("write"));
    let write = asking_cell(
        "Write",
        "Write the text the request asks for.",
        &["request"],
        &["text"],
        "write",
    );
    let source = Source {
        flow: flow.to_string(),
        cells: [("write".to_string(), write)].into(),
        files,
    };
    let endless = compile(&source, &has(&["answer", "asked", "words"]))
        .unwrap_or_else(|faults| panic!("the definition does not compile: {}", test_support::short(&faults)));
    assert!(endless.flow.never_ends(), "no cell of it ends a work");
    endless
}

/// How many entries the engine read for each thing it took, by what it took, in the order it took them.
type Reads = Vec<(&'static str, u64)>;

impl W {
    /// Takes the event, which the loop must take, keeping under this name how many entries the engine read to take it.
    fn counted(&mut self, reads: &mut Reads, name: &'static str, event: Event) -> Vec<Effect> {
        let before = decide::entries_read();
        let effects = self.on(event);
        reads.push((name, decide::entries_read() - before));
        effects
    }
}

/// A run of the project's CI that the call asked for, as the host read it.
fn reading(call: HaltId) -> Reading {
    Reading {
        asking: format!("call/{}", call.0),
        source: work::Source::Fast,
        commit: "c0ffee".to_string(),
        workflow: "fast.yml".to_string(),
        again: 0,
        measure: String::new(),
        slice: 0,
        jobs: Vec::new(),
        tests: Vec::new(),
        base: None,
        steps: Vec::new(),
        picked: None,
    }
}

/// One turn of the work, from rest back to rest, which takes every kind of thing the engine takes of a work that never
/// ends: the owner's request, which begins a round; a try of it and what its calls to the model came to; the round
/// failing, which pauses the work, and the owner letting it on; a return that asks for a call of the tests, which the
/// host holds, the wait it is held until, the budget's cut of its tests, the run of CI it asked for, and its result,
/// which runs the writer again; a return that asks the owner a question, and the owner's answer; the owner's words to
/// the writer and its answer in them; and the owner's pause and letting on. How many entries the engine read for each,
/// and for a read of the host's that asks whether the call waits for its answer.
fn turn(w: &mut W) -> Reads {
    let mut reads = Reads::new();
    let r = &mut reads;
    let request = wrote("request", Outsider::Person, true, None);
    let (run, ..) = round(&w.counted(r, "a request, which begins a round", request));
    let on = engine::RanOn {
        program: "claude".to_string(),
        level: "1".to_string(),
        model: "opus".to_string(),
        effort: None,
        directory: None,
        account: None,
    };
    w.counted(r, "a try of the round", Event::Ran { run, attempt: 1, on });
    let measures = Measures {
        model_calls: 1,
        ..Measures::default()
    };
    let measured = Event::Measured {
        run,
        attempt: 1,
        measures,
    };
    w.counted(r, "what the try's calls came to", measured);
    let failed = Event::Failed {
        run,
        why: "The service refused the request.".to_string(),
        failure: Failure::Other,
        resets: None,
        hindrance: None,
        spent: spent(1),
    };
    w.counted(r, "a round that failed", failed);
    assert!(decide::paused(&w.work.records), "the failure paused the work");
    let (again, ..) = round(&w.counted(r, "the work let on after the failure", Event::Resumed));
    assert_eq!(again, run, "the round is tried again");
    let asks = Event::Returned {
        run,
        came: Came::asks(vec![tool("run_tests")]),
        spent: spent(1),
    };
    let call = calls_of(&w.counted(r, "a return that asks for a call", asks))[0].0;
    let before = decide::entries_read();
    assert!(w.work.waits_for_answer(call), "the call has no result yet");
    r.push((
        "the host's question whether the call waits",
        decide::entries_read() - before,
    ));
    let held = Event::Held {
        halt: call,
        obstacle: Obstacle::Limit,
        retry: None,
    };
    let wait = calls_of(&w.counted(r, "the call held", held))[0].0;
    let waited = Event::Done {
        halt: wait,
        result: "waited".to_string(),
    };
    let again = calls_of(&w.counted(r, "the result of the wait", waited));
    assert_eq!(again[0].0, call, "the call is asked for again");
    let short = Event::ShortOfTime {
        call,
        budget: 60_000,
        tests: Vec::new(),
    };
    w.counted(r, "the call short of time", short);
    let timed = Event::Timed { reading: reading(call) };
    w.counted(r, "the run of CI the call asked for", timed);
    let result = Event::Done {
        halt: call,
        result: "passed".to_string(),
    };
    let (given, ..) = round(&w.counted(r, "the result of the call", result));
    let mut came = hands_in(&[("text", None)]);
    came.said.questions = vec![asked("scope", false)];
    let asks = Event::Returned {
        run: given,
        came,
        spent: spent(1),
    };
    w.counted(r, "a return that asks a question", asks);
    let version = w.version("scope");
    let answer = Event::Answer {
        question: "scope".to_string(),
        version,
        option: 1,
    };
    w.counted(r, "the owner's answer", answer);
    let said = Event::Said {
        to: To::Cell("write".into()),
        words: "Keep it short.".to_string(),
    };
    let (spoken, ..) = round(&w.counted(r, "the owner's words", said));
    let words = Handed {
        block: "write_words".into(),
        content: "Kept short.".to_string(),
        matters: true,
        value: None,
    };
    let answers = Event::Returned {
        run: spoken,
        came: Came::works(vec!["write_words".into()], vec![words]),
        spent: spent(1),
    };
    w.counted(r, "a return that answers the owner's words", answers);
    let paused = Event::Paused {
        by: Pauser::Person,
        why: None,
        waits_for: Vec::new(),
        batch: None,
    };
    w.counted(r, "the owner's pause", paused);
    w.counted(r, "the owner's letting on", Event::Resumed);
    reads
}

/// How many turns the long history goes through before the turn that is counted, against one for the short. Every
/// list of the work that a turn adds to holds as many more entries again for each turn, so a read of a whole list reads
/// more after two turns than after one; more turns would add only time.
const TURNS: usize = 2;

// Each kind of thing the engine takes of a work that never ends reads as many entries after two turns of its history as
// after one: the request that begins a round, a try and its measures, a failure and the pause it makes, a letting on, a
// return that asks for a call, the call held, its wait, its cut and its run of CI read, its result, a question and its
// answer, the owner's words and the answer in them, and a pause. Fails where taking any of them reads a whole list of
// the records or of the work, or a part of one that grows with the work: a scan of every start for a run's cell, of
// every holding for a wait, of every question for the ones unanswered, of every run of CI read for one already kept.
#[test]
fn each_thing_the_engine_takes_reads_as_many_entries_of_a_long_history_as_of_a_short_one() {
    let flow = endless();
    let new = || W {
        flow: flow.clone(),
        work: Work::default(),
        clock: START,
    };
    let (mut short, mut long) = (new(), new());
    turn(&mut short);
    for _ in 0..TURNS {
        turn(&mut long);
    }
    let (short, long) = (turn(&mut short), turn(&mut long));
    assert!(short.iter().any(|(_, read)| *read > 0), "the engine read nothing");
    assert_eq!(
        long, short,
        "entries read for each thing taken after {TURNS} turns and after one"
    );
}
