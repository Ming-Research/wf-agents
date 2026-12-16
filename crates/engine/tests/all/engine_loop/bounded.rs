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
        leaves = 3
    "#;
    let waits = flow::waits_file();
    let mut files = test_support::texts(&[
        (waits.as_str(), include_str!("../../../../../flow/agents/waits.toml")),
        ("lines/main.toml", ""),
        ("blocks/request.toml", "from = \"owner\"\n"),
        ("blocks/text.toml", "shown = true\n"),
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
        run: None,
        picked: None,
    }
}

/// A try of a round, on the model the turns run on.
fn ran(run: RunId) -> Event {
    let on = engine::RanOn {
        program: "claude".to_string(),
        level: "1".to_string(),
        model: "opus".to_string(),
        effort: None,
        directory: None,
        account: None,
    };
    Event::Ran { run, attempt: 1, on }
}

/// A return of the writer that hands in its text.
fn writes(run: RunId) -> Event {
    Event::Returned {
        run,
        came: hands_in(&[("text", None)]),
        spent: spent(1),
    }
}

/// The owner's request, which begins a round of the writer: the run of that round.
fn requested(w: &mut W, r: &mut Reads) -> RunId {
    let request = wrote("request", Outsider::Person, true, None);
    round(&w.counted(r, "a request, which begins a round", request)).0
}

/// A turn of rounds: the owner's request, a try of its round and what the try's calls to the model came to, and the
/// round's return, which hands in the text.
fn rounds(w: &mut W) -> Reads {
    let mut reads = Reads::new();
    let r = &mut reads;
    let run = requested(w, r);
    w.counted(r, "a try of the round", ran(run));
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
    let mut came = hands_in(&[("text", None)]);
    came.said.observations = vec![format!("The report from run {}.", run.0).into()];
    w.counted(
        r,
        "a return that hands in with an observation",
        Event::Returned {
            run,
            came,
            spent: spent(1),
        },
    );
    reads
}

/// A turn of pauses: the owner's request, whose round fails, which pauses the work; the owner lets it on, and the round
/// tried again hands in; then the owner pauses the work and lets it on.
fn pauses(w: &mut W) -> Reads {
    let mut reads = Reads::new();
    let r = &mut reads;
    let run = requested(w, r);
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
    w.counted(r, "a return that hands in", writes(run));
    let paused = Event::Paused {
        by: Pauser::Person,
        why: None,
        waits_for: Vec::new(),
        batch: None,
        waits_on_owner: false,
    };
    w.counted(r, "the owner's pause", paused);
    w.counted(r, "the owner's letting on", Event::Resumed);
    reads
}

/// A turn of calls: the owner's request, whose round asks for a call of the tests, which the host holds; the wait it is
/// held until, the budget's cut of its tests, the run of CI it asked for, and its result, which runs the writer again to
/// hand in. With what the host's question whether the call waits for its answer reads.
fn calls(w: &mut W) -> Reads {
    let mut reads = Reads::new();
    let r = &mut reads;
    let run = requested(w, r);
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
    w.counted(r, "a return that hands in", writes(given));
    reads
}

/// A turn of questions: the owner's request, whose round hands in and asks two questions the writer does not wait for,
/// of two names no turn before asked; the owner's answers, the first taking the option it recommends, and the other the
/// other option, which runs the writer, which hands in again. The names are new in every turn, so that the questions
/// answered grow with the turns: what a run is told of them, and what its return is checked against, reads those not
/// answered and those it names alone.
fn questions(w: &mut W) -> Reads {
    let mut reads = Reads::new();
    let r = &mut reads;
    let run = requested(w, r);
    let (scope, own) = (format!("scope {}", w.clock), format!("aside {}", w.clock));
    let mut came = hands_in(&[("text", None)]);
    came.said.questions = vec![asked(&scope, false), asked(&own, false)];
    let asks = Event::Returned {
        run,
        came,
        spent: spent(1),
    };
    w.counted(r, "a return that asks two questions", asks);
    let version = w.version(&own);
    let answer = Event::Answer {
        question: own,
        version,
        option: 1,
        why: None,
    };
    w.counted(r, "the owner's answer as recommended", answer);
    let version = w.version(&scope);
    let answer = Event::Answer {
        question: scope,
        version,
        option: 2,
        why: None,
    };
    let (answered, ..) = round(&w.counted(r, "the owner's answer against the recommendation", answer));
    w.counted(r, "a return that hands in for the answer", writes(answered));
    reads
}

/// A turn of words: the owner's words to the writer, which run it, and its answer in them.
fn words(w: &mut W) -> Reads {
    let mut reads = Reads::new();
    let r = &mut reads;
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
    reads
}

/// A turn of the talk: the owner's message in the item's talk, which follows the item, and the architect's answer; the
/// owner's marks of the answer and of the writer's latest answer in its words, where it has one, each unread and then
/// read; and the owner's clear of what is new.
fn talk(w: &mut W) -> Reads {
    let mut reads = Reads::new();
    let r = &mut reads;
    let latest = work::talk::latest(&w.work);
    let said = Event::Talked {
        who: work::talk::Who::Owner,
        after: latest,
        text: "Is it written?".to_string(),
    };
    w.counted(r, "the owner's message in the talk", said);
    let answer = Event::Talked {
        who: work::talk::Who::Architect,
        after: latest + 1,
        text: "It is.".to_string(),
    };
    w.counted(r, "the architect's answer in the talk", answer);
    // The writer's latest answer in its words, where it answered: of a history that has had none, the talk alone.
    let reply = (w.work.records.finished.iter().rev())
        .find(|f| f.writes.iter().any(|w| w.block.as_str() == "write_words"))
        .map(|f| decide::Heard::Reply {
            block: "write_words".into(),
            at: f.at,
        });
    let messages = std::iter::once(decide::Heard::Talk { n: latest + 2 }).chain(reply);
    for of in messages {
        let unread = Event::Marked {
            of: of.clone(),
            read: false,
        };
        w.counted(r, "a message marked unread", unread);
        w.counted(r, "a message marked read", Event::Marked { of, read: true });
    }
    let cleared = Event::Cleared {
        upto: Seq(w.work.tick().0 - 1),
    };
    w.counted(r, "the owner's clear", cleared);
    reads
}

/// Each kind of turn, in the order a history of every kind takes them: the words last, so that each turn of the talk
/// that is measured marks an answer in the words that no turn marked before.
const KINDS: [fn(&mut W) -> Reads; 6] = [rounds, pauses, calls, questions, talk, words];

/// The entries read for each thing taken in two turns of the kind at this position of [`KINDS`]: one after a history of
/// one turn of every kind, and one after a turn of every other kind besides, so that every list of the records and of
/// the work grows between the two, whatever kind of turn adds to it. In the history each thing is done once before: the
/// first question is asked and the item is first followed, and each block has a version before those of the two turns.
fn alike(kind: usize) -> (Reads, Reads) {
    let mut w = W {
        flow: endless(),
        work: Work::default(),
        clock: START,
    };
    for turn in KINDS {
        turn(&mut w);
    }
    let before = KINDS[kind](&mut w);
    for (other, turn) in KINDS.iter().enumerate() {
        if other != kind {
            turn(&mut w);
        }
    }
    let after = KINDS[kind](&mut w);
    assert!(before.iter().any(|(_, read)| *read > 0), "the engine read nothing");
    (before, after)
}

// Each kind of thing the engine takes of a work that never ends, of those these tests take, reads as many entries after a
// turn of every kind as before it: every list of the work grows between them, so that a reading of a whole list reads
// more. Each test takes the things of one kind. Each fails where taking any of them reads a whole list of the records or
// of the work, or a part of one that grows with the work.

// The request that begins a round, a try and its measures, and a return that hands in. Fails where a run's start or its
// rounds are found by a scan of every start or every round.
#[test]
fn a_round_reads_as_many_entries_of_a_long_history_as_of_a_short_one() {
    let (before, after) = alike(0);
    assert_eq!(after, before, "entries read after a turn of every kind and before it");
}

// A failure and the pause it makes, a letting on, and the owner's pause. Fails where the run's log as its round failed is
// read of every run's returns and halts.
#[test]
fn a_failure_and_a_pause_read_as_many_entries_of_a_long_history_as_of_a_short_one() {
    let (before, after) = alike(1);
    assert_eq!(after, before, "entries read after a turn of every kind and before it");
}

// A return that asks for a call, the host's question whether it waits, the call held, its wait, its cut and its run of
// CI read, and its result. Fails where a call's entry, its holdings or the calls held until a wait are found by a scan
// of every halt or every holding, or a run of CI already kept by a scan of every one read.
#[test]
fn a_call_reads_as_many_entries_of_a_long_history_as_of_a_short_one() {
    let (before, after) = alike(2);
    assert_eq!(after, before, "entries read after a turn of every kind and before it");
}

// Two questions asked anew, of two names, and the owner's answers, one of which runs the writer. Fails where the
// questions that stand unanswered, or a question's latest version, are found by a scan of every version of every
// question. The last answer takes the option the question does not recommend, which changes the meaning of the writer's
// questions: were it the one recommended, the walk would read each version of them back to the first as it looks for
// the meaning they have, which is to be bounded on its own.
#[test]
fn a_question_reads_as_many_entries_of_a_long_history_as_of_a_short_one() {
    let (before, after) = alike(3);
    assert_eq!(after, before, "entries read after a turn of every kind and before it");
}

// The owner's words and the writer's answer in them. Fails where the run of the writer's round under way is found by a
// scan of every start.
#[test]
fn the_owners_words_read_as_many_entries_of_a_long_history_as_of_a_short_one() {
    let (before, after) = alike(5);
    assert_eq!(after, before, "entries read after a turn of every kind and before it");
}

// The owner's message in the talk and the architect's answer, the owner's marks of a message of the talk and of a reply
// in the writer's words, and the owner's clear. Fails where the message marked is looked for among every message of the
// talk or every finish, or whether it is read among every mark or clear, or a clear is held to every clear before it.
#[test]
fn the_talk_and_its_marks_read_as_many_entries_of_a_long_history_as_of_a_short_one() {
    let (before, after) = alike(4);
    assert_eq!(after, before, "entries read after a turn of every kind and before it");
}
