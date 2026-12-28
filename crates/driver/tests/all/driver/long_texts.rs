//! The long texts of works: the driver leaves them in the store and reads each when it is used (decision
//! `a-long-text-is-held-only-until-it-is-saved`).

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use decide::BlockId;
use driver::{Asked, NewItem, TextsLeft};
use engine::Ask;
use store::Storage;
use work::{TextKey, TextSource};

use super::happened::{before_messages, message_to_architect, start_with_messages, under};
use super::judged::policy;
use super::outside::watched;
use super::*;

/// The source of a store, with the reads it was asked for kept, and the versions of one block of one work lost once a
/// test says so.
struct Watched {
    inner: Arc<dyn TextSource>,
    watch: Arc<Watch>,
}

#[derive(Default)]
struct Watch {
    read: Mutex<Vec<TextKey>>,
    lost: Mutex<Option<(u64, &'static str)>>,
}

impl Watch {
    fn reads(&self) -> usize {
        self.read.lock().expect("the reads").len()
    }
}

impl TextSource for Watched {
    fn read(&self, key: &TextKey) -> Result<Arc<str>, String> {
        self.watch.read.lock().expect("the reads").push(key.clone());
        let lost = *self.watch.lost.lock().expect("what is lost");
        if let (Some((of, name)), TextKey::Version { work, block, .. }) = (lost, key)
            && *work == of
            && block.0 == name
        {
            return Err("the test lost it".to_string());
        }
        self.inner.read(key)
    }
}

/// A driver opened on the file, its store's texts read through a watched source.
fn open_watched(db: &Db, flows: &[flow::Compiled], clock: u64, policy: Option<driver::Policy>) -> (Driver, Arc<Watch>) {
    let watch = Arc::new(Watch::default());
    let kept = watch.clone();
    let mut store = db.open();
    store.read_texts_through(|inner| Arc::new(Watched { inner, watch: kept }));
    let (driver, _) = Driver::open(
        Box::new(store),
        with_homes(flows.to_vec()),
        slots_of(SLOTS),
        policy,
        Time(clock),
        driver::Launch::new("test", &["claude", "codex"]),
    )
    .expect("the driver opens");
    (driver, watch)
}

/// A flow of one writer, which the request runs as often as it is written, with no limit a history here reaches.
fn writing() -> flow::Compiled {
    let flow = r#"
        name = "writing"
        order = ["write"]
        [limits]
        runs = 100
        returns = 100
        calls = 100
        leaves = 3
    "#;
    let parts = [
        ("lines/main.toml", ""),
        ("blocks/request.toml", "from = \"owner\"\n"),
        ("blocks/text.toml", "shown = true\n"),
        START_BLOCK,
        RUNNING_BLOCK,
    ];
    let write = r#"
        title = "Write"
        kind = "agent"
        line = "main"
        task = "Write the text the request asks for."
        watches = ["start", "request"]
        outputs = ["text"]

        [kinds]
        start = "last_and_latest"
        request = "last_and_latest"
    "#;
    compiled(flow, &parts, &[("write", write)])
}

/// The owner's request of this number.
fn request(n: usize) -> Event {
    let mut said = wrote("request", Outsider::Person, None);
    if let Event::Wrote { content, .. } = &mut said {
        *content = format!("request {n}");
    }
    said
}

#[test]
fn a_missing_or_unreadable_insertion_target_refuses_each_batch_without_its_earlier_write() {
    use driver::batch::{BatchAct, BatchRefused, Named, OutOfReach, Refusal};

    let mut h = H::with(vec![super::acting::keeper(), writing()]);
    // This test checks the persisted versions itself after each refused batch.
    h.checking = false;
    let (root, architect) = super::acting::root(&mut h);
    let add = |h: &mut H, title, written| {
        h.add(NewItem {
            under: vec![root],
            writes: if written {
                vec![first_write("request", None)]
            } else {
                vec![]
            },
            ..new_item(title, &[], "writing")
        })
    };
    let (good, good_work) = add(&mut h, "Keep this text", true);
    let (missing, missing_work) = add(&mut h, "No version", false);
    let (lost, lost_work) = add(&mut h, "First version lost", true);
    let calls = super::acting::asks_many(&mut h, architect, 2);
    h.driver = None;
    let (mut driver, watch) = open_watched(&h.db, &h.flows, h.clock + 1000, Some(policy()));
    *watch.lost.lock().unwrap() = Some((lost_work.0, "request"));
    let block = BlockId::from("request");
    for (i, call) in calls.into_iter().enumerate() {
        let (item, reason) = if i == 0 {
            (missing, OutOfReach::InsertMissing(block.clone()))
        } else {
            (lost, OutOfReach::InsertUnreadable(block.clone()))
        };
        let contents = vec![
            BatchAct::Write {
                item: Named::Item(good),
                block: block.clone(),
                content: "Provisional text".into(),
            },
            BatchAct::Insert {
                item: Named::Item(item),
                block: block.clone(),
                version: 1,
                after_line: 1,
                text: "More.".into(),
            },
        ];
        let (batch, _) = driver
            .act_batch(
                Time(h.clock + 2000 + i as u64),
                (architect, call),
                "Add a detail.",
                contents,
                &Default::default(),
                |result| format!("{result:?}"),
            )
            .unwrap();
        assert_eq!(
            batch.refused,
            [Refusal {
                at: Some(1),
                why: BatchRefused::OutOfReach(reason)
            }]
        );
        let stored = h.reader.load(good_work).unwrap();
        assert_eq!(stored.records.next_number(&block), 2);
        let at = stored.records.place(&block, 1).unwrap();
        assert_eq!(
            &*stored.content(&block, at).unwrap().unwrap(),
            "request, as first written"
        );
    }
    assert_eq!(h.reader.load(missing_work).unwrap().records.next_number(&block), 1);
    let stored = h.reader.load(lost_work).unwrap();
    assert_eq!(stored.records.next_number(&block), 2);
    let at = stored.records.place(&block, 1).unwrap();
    assert_eq!(
        &*stored.content(&block, at).unwrap().unwrap(),
        "request, as first written"
    );
}

/// A result longer than the store holds, of the call of this number.
fn long(n: usize) -> String {
    format!("{n} {}", "x".repeat(work::HELD_RESULT_BYTES))
}

/// The call asked for among these.
fn asked(todos: &[Todo]) -> decide::HaltId {
    (todos.iter())
        .find_map(|todo| match todo.effect {
            Effect::Halt { halt, .. } => Some(halt),
            _ => None,
        })
        .expect("the call is asked for")
}

/// The keys read by opening the driver and judging the works, and then by one more run of the writer.
type Reads = (Vec<TextKey>, Vec<TextKey>);

/// The reads of one work whose history holds one run of its writer, then of it holding two, each run with a call
/// answered with a long result and a text handed in. The harness does not check the store against the driver after each
/// step here: only reads are counted, and the checks take most of the test's time.
fn reads_of_one_run_and_of_two() -> (Reads, Reads) {
    let mut h = H::with(vec![writing()]);
    h.checking = false;
    let (_, work) = h.add(new_item("the item", &[], "writing"));
    h.open_all();
    h.on(work, request(0));
    let call = asked(&h.returns(work, Came::asks(vec![tool("search")])));
    h.on(
        work,
        Event::Done {
            halt: call,
            result: long(0),
        },
    );
    let mut text = handed("text", None);
    text.content = "text 0".to_string();
    h.returns(work, Came::hands_in(vec![text]));
    h.driver = None;
    let short = opened_and_run(&h, work, 1, h.clock + 1000);
    let long = opened_and_run(&h, work, 2, h.clock + 10_000);
    (short, long)
}

/// Opens the driver on the store at `from`, judges the works, and runs the writer once more, as the run of this number.
fn opened_and_run(h: &H, work: WorkNumber, times: usize, from: u64) -> Reads {
    let (mut driver, watch) = open_watched(&h.db, &h.flows, from, Some(policy()));
    // Works out, of every work, what it adds to the judgments, with the size of each call's result.
    let _ = driver.judged(None, Time(from + 500));
    // The start closed every item, which the owner opens again.
    driver
        .open_all(Time(from + 600), &work::Actor::Owner)
        .expect("the items are opened");
    let opening = watch.read.lock().expect("the reads").clone();
    let mut clock = from + 1000;
    let mut happened = |driver: &mut Driver, event: Event| {
        clock += 100;
        driver.happened(Time(clock), work, event).expect("the step is taken")
    };
    let round = |driver: &Driver| {
        (driver.pending().into_iter())
            .find_map(|todo| match todo.effect {
                Effect::Round { run, .. } if todo.work == work => Some(run),
                _ => None,
            })
            .expect("a round is asked for")
    };
    happened(&mut driver, request(times));
    let run = round(&driver);
    let came = Came::asks(vec![tool("search")]);
    let spent_first = spent(1000);
    let todos = happened(
        &mut driver,
        Event::Returned {
            run,
            came,
            spent: spent_first,
        },
    );
    let call = asked(&todos);
    happened(
        &mut driver,
        Event::Done {
            halt: call,
            result: long(times),
        },
    );
    let came = hands_in(&[("text", None)]);
    let run = round(&driver);
    let spent = spent(1001);
    happened(&mut driver, Event::Returned { run, came, spent });
    let all = watch.read.lock().expect("the reads").clone();
    (opening.clone(), all[opening.len()..].to_vec())
}

// Opening the driver and judging the works, and a run of the writer after it, read no call's result and nothing an
// earlier round handed in, and as many texts of a work whose history holds two runs as of one that holds one.
// Fails where judging reads a result for its size, or either reads through the history.
#[test]
fn opening_and_a_step_read_no_more_as_the_history_grows() {
    let (short, long) = reads_of_one_run_and_of_two();
    for keys in [&long.0, &long.1] {
        assert!(
            !(keys.iter()).any(|key| matches!(key, TextKey::Result { .. } | TextKey::Handed { .. })),
            "{keys:?}"
        );
    }
    assert_eq!((short.0.len(), short.1.len()), (long.0.len(), long.1.len()), "{long:?}");
}

// A work cancelled, reopened and read again from the store holds every version and result it held, each read from its
// row as before, which with the records is all a round of it is made from. Fails where reopening or loading loses a text
// or gives another.
#[test]
fn a_reopened_work_reads_every_text_as_before_it_was_cancelled() {
    let mut h = H::with(vec![writing()]);
    let (item, work) = h.add(new_item("the item", &[], "writing"));
    // The item alone is let on: its home, opened, would merge once the item is cancelled, and it could not be reopened.
    h.let_on(work);
    h.on(work, request(0));
    let call = asked(&h.returns(work, Came::asks(vec![tool("search")])));
    h.on(
        work,
        Event::Done {
            halt: call,
            result: long(0),
        },
    );
    let texts = |h: &H| {
        let kept = h.d().work(work).expect("the work").work;
        let read = |text: &work::Text| text.read().expect("the text is read").to_string();
        let versions: BTreeMap<_, _> = (kept.contents.iter())
            .map(|(at, text)| (at.clone(), read(text)))
            .collect();
        let results: BTreeMap<_, _> = (kept.results.iter()).map(|(call, text)| (*call, read(text))).collect();
        (versions, results)
    };
    let (versions, results) = texts(&h);
    assert!(results.values().any(|result| *result == long(0)));
    let (run, ..) = h.round(work);
    h.changes(vec![(item, Asked::Cancel)]).expect("it is cancelled");
    let spent = h.spent();
    let came = Came::default();
    let todos = h.on(work, Event::Returned { run, came, spent });
    h.released(todos);
    let (_, todos) = h.changes(vec![(item, Asked::Reopen)]).expect("it is reopened");
    assert_eq!(rounds(&todos), [(work, "write".to_string(), 1)]);
    h.restart();
    let kept = h.d().work(work).expect("the work").work;
    assert!(kept.contents.values().all(work::Text::is_stored));
    let (after, results_after) = texts(&h);
    for (at, text) in &versions {
        assert_eq!(after.get(at), Some(text), "{at:?}");
    }
    assert_eq!(results_after, results);
}

// A step that needs a text that cannot be read is refused, which pauses that work, saying so, while another work goes on, and the driver
// opens again. Fails where the step takes the text for empty, or stops the driver.
#[test]
fn a_step_that_needs_a_text_that_cannot_be_read_pauses_that_work_alone() {
    let mut h = H::new();
    let (_, one) = h.add(new_item("the item", &[], "plain"));
    let (_, two) = h.add(new_item("another", &[], "plain"));
    h.open_all();
    let (run, ..) = h.round(one);
    h.on(one, wrote("request", Outsider::Person, None));
    h.driver = None;
    let start = h.reader.load(one).expect("the work loads");
    let started = (start.contents.iter())
        .filter(|((block, _), _)| block.0 == "start")
        .map(|(_, text)| text.len())
        .next_back()
        .expect("the owner's start is written");
    let (mut driver, watch) = open_watched(&h.db, &h.flows, h.clock + 1000, None);
    let lost = (one.0, "start");
    *watch.lost.lock().expect("what is lost") = Some(lost);
    // The return names what the branch holds of the block of the owner's start, which a source outside the work
    // writes: it is compared with what the block says, which is read for it where the two are of one length.
    let mut came = hands_in(&[("text", None)]);
    let mut read = handed("start", None);
    read.content = "x".repeat(started);
    came.read = vec![read];
    let spent = spent(1);
    let returned = driver.happened(Time(h.clock + 2000), one, Event::Returned { run, came, spent });
    let Err(Failed::Refused { refused, .. }) = returned else {
        panic!("the step is refused: {returned:?}")
    };
    assert!(matches!(refused, engine::Refused::Unreadable(_)), "{refused:?}");
    // The service pauses the work for it, as for any refused step, which reads no text.
    driver
        .pause_refused(Time(h.clock + 2500), one, &driver::Source::Slot, &refused, "test")
        .expect("the work is paused");
    let pauses = &driver.work(one).expect("the work").work.records.pauses;
    let why = pauses.iter().find_map(|pause| pause.why.clone());
    assert!(
        why.as_deref().is_some_and(|why| why.contains("cannot be read")),
        "{why:?}"
    );
    assert_eq!(driver.fault(), None);
    driver
        .happened(Time(h.clock + 3000), two, wrote("request", Outsider::Person, None))
        .expect("the other work goes on");
    drop(driver);
    let (driver, _) = open_watched(&h.db, &h.flows, h.clock + 4000, None);
    assert_eq!(driver.fault(), None);
}

// The driver says what it leaves in the store of its works' long texts and what it holds of the requests of calls:
// the bytes of every version, long result and handed text, and of every request. Fails where one is left uncounted.
#[test]
fn what_the_driver_leaves_in_the_store_is_counted_by_its_bytes() {
    let mut h = H::new();
    let (_, work) = h.add(new_item("the item", &[], "plain"));
    h.open_all();
    h.on(work, wrote("request", Outsider::Person, None));
    let todos = h.returns(work, Came::asks(vec![tool("search")]));
    let call = todos
        .iter()
        .find_map(|todo| match todo.effect {
            Effect::Halt { halt, .. } => Some(halt),
            _ => None,
        })
        .expect("the call is asked for");
    let result = "x".repeat(work::HELD_RESULT_BYTES + 1);
    let done = Event::Done {
        halt: call,
        result: result.clone(),
    };
    h.on(work, done);
    h.hands_in(work, &[("text", None)]);
    h.driver = None;
    let (driver, watch) = open_watched(&h.db, &h.flows, h.clock + 1000, None);
    // Read once the driver has opened, which may write versions of its own, of every work: the homes are works too.
    let works = h.reader.works().expect("the works are read");
    let kept: Vec<_> = (works.iter())
        .map(|head| h.reader.load(head.number).expect("the work loads"))
        .collect();
    let reads = watch.reads();
    let Ask::Tool { input, .. } = tool("search") else {
        unreachable!("a tool")
    };
    let left = driver.texts_left();
    assert_eq!(watch.reads(), reads, "counting reads no text");
    assert_eq!(
        left,
        TextsLeft {
            versions: (kept.iter())
                .flat_map(|work| work.contents.values())
                .map(work::Text::len)
                .sum(),
            results: result.len(),
            handed: (kept.iter())
                .flat_map(|work| work.back.values())
                .flat_map(|back| back.texts())
                .map(work::Text::len)
                .sum(),
            // The request is held in the call's halt and in what came back.
            requests: 2 * input.len(),
        }
    );
    assert!(left.versions > 0 && left.handed > 0, "{left}");
}

// A version the engine writes of what an earlier round handed in is left to the version's own row, not to the row of
// what came back, which was saved first: each save compares it, and each read of it gets it, from the row the version
// is kept in. Fails where the version and what was handed in share one text.
#[test]
fn a_version_written_of_what_an_earlier_round_handed_in_is_left_to_its_own_row() {
    let mut h = H::new();
    let (_, work) = h.add(new_item("the item", &[], "plain"));
    h.open_all();
    h.returns(work, writes_unasked("text"));
    h.returns(work, Came::works(vec![block("start")], Vec::new()));
    let held = h.d().work(work).expect("the work").work;
    let text = (held.contents.iter())
        .find(|((name, _), _)| name.0 == "text")
        .map(|(_, text)| format!("{text:?}"))
        .expect("the text is written");
    assert!(text.starts_with("Stored(the version of `text`"), "{text}");
}

// Where the words of main's head that a work was told cannot be read, the driver says that the head of the project
// cannot be read, so that main is not taken for green there. Fails where the words are taken for none.
#[test]
fn a_head_of_main_whose_words_cannot_be_read_is_said_to_be_unreadable() {
    let mut h = H::with(vec![watched()]);
    let (_, work) = h.add(new_item("the item", &[], "watched"));
    h.outside("main", "Main is at 1.");
    h.driver = None;
    let (driver, watch) = open_watched(&h.db, &h.flows, h.clock + 1000, None);
    assert_eq!(driver.unreadable_main(), vec![]);
    *watch.lost.lock().expect("what is lost") = Some((work.0, "main"));
    let lost = driver.unreadable_main();
    assert_eq!(lost.len(), 1, "{lost:?}");
    assert!(lost[0].why.contains("cannot be read"), "{lost:?}");
}

/// A flow of one writer whose line the owner can speak to.
fn spoken_to() -> flow::Compiled {
    let flow = r#"
        name = "spoken"
        order = ["write"]
        [limits]
        runs = 100
        returns = 100
        calls = 100
        leaves = 3
    "#;
    let parts = [
        ("lines/main.toml", ""),
        ("blocks/text.toml", "shown = true\n"),
        START_BLOCK,
        RUNNING_BLOCK,
        OWNER_MESSAGES,
    ];
    let write = r#"
        title = "Write"
        kind = "agent"
        line = "main"
        task = "Write the text."
        watches = ["start", "main_owner_messages"]
        outputs = ["text"]

        [kinds]
        start = "last_and_latest"
        main_owner_messages = { new_entries = 3 }
    "#;
    compiled(flow, &parts, &[("write", write)])
}

/// How many texts of the owner's messages to the line opening the driver reads, of a work told this many.
fn messages_read_at_opening(times: usize) -> usize {
    let mut h = H::with(vec![spoken_to()]);
    let (_, work) = h.add(new_item("the item", &[], "spoken"));
    // A line takes messages once it has started.
    h.open_all();
    for n in 0..times {
        h.on(
            work,
            Event::Talked {
                to: work::talk::Who::Line("main".into()),
                who: work::talk::Who::Owner,
                after: 0,
                text: format!("message {n}"),
            },
        );
    }
    let kept = h.d().work(work).expect("the work").work;
    let written = (kept.contents.keys())
        .filter(|(block, _)| block.0 == "main_owner_messages")
        .count();
    assert_eq!(written, times, "each message is a version of the line's messages");
    h.driver = None;
    let (_driver, watch) = open_watched(&h.db, &h.flows, h.clock + 1000, None);
    let read = watch.read.lock().expect("the reads");
    (read.iter())
        .filter(|key| matches!(key, TextKey::Version { block, .. } if block.0 == "main_owner_messages"))
        .count()
}

// Principle `what-grows-is-read-in-bounded-parts`: opening reads of the store the replies of words blocks and the latest
// versions the engine compares, and no more as the owner says more to a line: an owner's message is neither a reply nor
// compared. Fails where opening reads each message ever said.
#[test]
fn opening_reads_no_more_as_the_owner_says_more_to_a_line() {
    let (few, many) = (messages_read_at_opening(2), messages_read_at_opening(6));
    assert_eq!(few, many, "reads of the messages at opening, of 2 and of 6");
}

// An owner's message the architect was given that cannot be read as it returns is owed a reply still: the return, which
// names everything as dealt with, is not taken. Fails where the entry is left out of what is owed.
#[test]
fn a_return_over_a_message_that_cannot_be_read_is_not_taken() {
    let (mut h, top, ours) = before_messages();
    let (_, work) = h.add(under(top, "Check the premises", "plain"));
    message_to_architect(&mut h, work, "One");
    start_with_messages(&mut h, ours);
    h.driver = None;
    let (mut driver, watch) = open_watched(&h.db, &h.flows, h.clock + 1000, None);
    driver
        .open_all(Time(h.clock + 1500), &work::Actor::Owner)
        .expect("the items are opened");
    let run = (driver.pending().into_iter())
        .find_map(|todo| match todo.effect {
            Effect::Round { run, .. } if todo.work == ours => Some(run),
            _ => None,
        })
        .expect("the architect's round is under way");
    let kept = driver.work(ours).expect("the architect's work").work;
    let started = kept.records.started_of(run).expect("the run's start");
    let came = Came::works(started.basis.keys().cloned().collect(), Vec::new());
    *watch.lost.lock().expect("what is lost") = Some((ours.0, "talks"));
    let spent = spent(1);
    driver
        .happened(Time(h.clock + 2000), ours, Event::Returned { run, came, spent })
        .expect("the return is judged");
    let records = driver.work(ours).expect("the architect's work").work.records.clone();
    assert!(
        !records.finished.iter().any(|finished| finished.run == run),
        "the return is taken"
    );
}
