//! The store, subject by subject: each test opens a store of its own and says what it holds, exactly. Works are made
//! by driving the engine's loop, so that what is saved is what the engine produces. The tests are kept in modules by
//! subject, so that a new test goes into the module of what it tests.

mod account_ceilings;
mod account_readings;
mod actors;
mod asked_at_finish;
mod cache_written;
mod changes;
mod checkpoints;
mod declarations;
mod diverged;
mod everything;
mod halted;
mod incremental;
mod items;
mod launches;
mod long_texts;
mod machines;
mod main_readings;
mod mains;
mod migrate;
mod migrated_constraints;
mod nightly;
mod nightly_lists;
mod nightly_starts;
mod observations;
mod only_added;
mod opening;
mod overseer_messages;
mod parts;
mod refusals;
mod remarks;
mod results_kept;
mod round_trip;
mod samples;
mod scopes;
mod talk_edges;
mod talks;
mod versions;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use decide::{
    Done, Finished, HaltId, Halted, Hurried, Outsider, Pauser, PutIn, Returned, Round, RunId, Seq, Started, Who, Write,
    Written,
};
use engine::{Ask, Came, Effect, Event, Given, Handed, Spent, Time, Took, Work, handle, pending};
use flow::{Compiled, Has, Source, compile};
use rusqlite::Connection;
use rusqlite::types::Value;
use store::{Dependents, Storage, Store, WorkNumber};
use tempfile::TempDir;
use work::{Fill, Filled, Moment};

/// A writer that reads a request, the outside's main and the opinions on what it wrote, and asks the owner in questions
/// of its own, beside its line's owner messages; a judge that reads what the writer wrote and the outside's checks, a
/// choice, and writes opinions for the writer and a verdict, a choice; and a merge, the engine's own cell, that waits for the
/// owner's word: a choice, `go`, that people write and a named test reads. Returns may be sent back twice, a run may
/// make three calls, and a cell may go round three times.
fn judged() -> Compiled {
    let flow = r#"
        name = "judged"
        order = ["write", "judge", "merge"]
        [limits]
        runs = 3
        returns = 2
        calls = 3
        leaves = 3
    "#;
    let parts = [
        ("lines/main.toml", ""),
        ("lines/other.toml", ""),
        (
            "tests/may_merge.toml",
            "says = \"The owner let the work merge\"\nkind = \"all\"\nreads = [\"go\"]\nis = \"yes\"\n",
        ),
        ("blocks/go.toml", "values = [\"yes\", \"no\"]\nfrom = \"owner\"\n"),
        ("blocks/request.toml", "from = \"owner\"\n"),
        ("blocks/main.toml", "from = \"main\"\n"),
        ("blocks/checks.toml", "values = [\"pass\", \"fail\"]\nfrom = \"main\"\n"),
        ("blocks/opinions.toml", "from = \"owner\"\n"),
        ("blocks/text.toml", ""),
        ("blocks/verdict.toml", "values = [\"yes\", \"no\"]\nfrom = \"owner\"\n"),
        ("blocks/merged.toml", "shown = true\n"),
        (
            "blocks/write_questions.toml",
            "from = \"answer\"\nrecords_entries = true\ninterrupts = true\n[writes]\n\
             text = \"{question}, {version}: {option}, {does}.\"\n\
             asked = \"{question}, {version}: {ask}{options}{recommends}{waits}\"\n\
             asked_anew = \"{question}, {version} for {was}: {ask}{options}{recommends}{waits}\"\n\
             option = \" [{option}. {does}]\"\nrecommends = \" Recommends {option}.\"\nwaits = \" Waits.\"\n\
             goes_on = \" Goes on.\"\ntree = \" Goes into the design tree.\"\n\
             withdrawn = \"{question}, {version}: {was} withdrawn.{reason}\"\nwhy = \" Why: {why}\"\n",
        ),
        (
            "../data/of_a_line/owner_messages.toml",
            "name = \"{line}_owner_messages\"\nfrom = \"conversation\"\nrecords_entries = true\ninterrupts = true\nput_in = true\n[writes]\n\
             text = \"{words}\"\nheader = \"From the owner.\"\npaused = \"Paused.\"\nreplied = \"Replied.\"\n",
        ),
    ];
    let write = r#"
        title = "Write"
        kind = "agent"
        line = "main"
        task = "Write the text the request asks for."
        watches = ["request", "opinions", "main", "write_questions", "main_owner_messages"]
        outputs = ["text", "write_questions"]

        [kinds]
        request = "last_and_latest"
        opinions = "last_and_latest"
        main = "last_and_latest"
        write_questions = "all"
        main_owner_messages = { new_entries = 3 }
    "#;
    let judge = r#"
        title = "Judge"
        kind = "agent"
        line = "other"
        task = "Judge the text, and give a verdict."
        watches = ["text", "checks"]
        outputs = ["opinions", "verdict"]

        [kinds]
        text = "last_and_latest"
        checks = "last_and_latest"
    "#;
    let merge = r#"
        title = "Merge"
        kind = "engine"
        act = "merge"
        requires = { test = "may_merge" }
        watches = ["text", "verdict"]
        outputs = ["merged"]
    "#;
    let source = Source {
        flow: flow.to_string(),
        cells: [("write", write), ("judge", judge), ("merge", merge)]
            .iter()
            .map(|(id, text)| (id.to_string(), text.to_string()))
            .collect(),
        files: test_support::texts(&parts),
    };
    let has = Has {
        sources: ["main", "answer", "conversation"].map(str::to_string).into(),
        acts: ["merge".to_string()].into(),
        cell_texts: BTreeMap::from([(
            flow::ANSWER.to_string(),
            (engine::asked::Entry::ALL.iter())
                .map(|entry| entry.key().to_string())
                .collect(),
        )]),
        ..Default::default()
    };
    compile(&source, &has).expect("the definition compiles")
}

/// The time of the first thing a test does.
const START: u64 = 1_800_000_000_000;

/// A database file in a directory of its own, which goes with it.
struct Db {
    _dir: TempDir,
    path: PathBuf,
}

impl Db {
    /// A new file, in memory where the system keeps files there (`/dev/shm`), so that no write of a test waits for a
    /// disk.
    fn new() -> Self {
        let in_memory = Path::new("/dev/shm");
        let dir = if in_memory.is_dir() {
            tempfile::tempdir_in(in_memory)
        } else {
            tempfile::tempdir()
        };
        let dir = dir.expect("a directory for the database");
        let path = dir.path().join("store.db");
        Self { _dir: dir, path }
    }

    /// A store on the file, opened anew.
    fn open(&self) -> Store {
        Store::open(&self.path).expect("the store opens")
    }
}

/// The item and the work a store of the tests holds first, added at fixed times so that two stores can be compared.
fn first_work(store: &mut Store) -> WorkNumber {
    let (_, work) = store
        .add(
            &first("the item", "2", &[]),
            "judged",
            Time(START),
            &Work::default(),
            Dependents::default(),
        )
        .expect("the item is added");
    work
}

/// An item as it is added: this title, at this level, of the project `one`, depending on these items, and carrying no
/// tag.
fn first(title: &str, level: &str, depends_on: &[store::ItemNumber]) -> store::First {
    store::First {
        title: title.to_string(),
        level: Some(level.to_string()),
        project: Some("one".to_string()),
        depends_on: depends_on.to_vec(),
        tags: Vec::new(),
        continues: None,
    }
}

/// Every row of every table of the database, each table's rows in a fixed order: what the file holds, however the
/// rows came to be written.
fn dump(path: &Path) -> BTreeMap<String, Vec<Vec<String>>> {
    dump_of(&Connection::open(path).expect("the database opens"))
}

/// As [`dump`], of a database already open.
fn dump_of(db: &Connection) -> BTreeMap<String, Vec<Vec<String>>> {
    let mut tables = db
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table'")
        .expect("the tables are listed");
    let names: Vec<String> = (tables.query_map([], |row| row.get(0)).expect("the tables are listed"))
        .collect::<Result<_, _>>()
        .expect("the tables are listed");
    let mut out = BTreeMap::new();
    for name in names {
        let mut query = db.prepare(&format!("SELECT * FROM {name}")).expect("the table is read");
        let columns = query.column_count();
        let mut rows: Vec<Vec<String>> = (query.query_map([], |row| {
            (0..columns)
                .map(|i| row.get::<_, Value>(i).map(|v| format!("{v:?}")))
                .collect::<Result<Vec<_>, _>>()
        }))
        .expect("the table is read")
        .collect::<Result<_, _>>()
        .expect("the table is read");
        rows.sort();
        out.insert(name, rows);
    }
    out
}

/// A work driven through the engine's loop.
struct Driver {
    flow: Compiled,
    work: Work,
    /// The driver's clock: a second for each thing it hands the engine.
    clock: u64,
    /// How many rounds have ended, so that what each took is told apart.
    ended: u64,
    /// Where the work is saved after each thing that happens, when it is.
    saving: Option<Saving>,
    /// The launch of the engine that takes what happens, none where no launch is kept.
    launch: Option<work::LaunchId>,
}

/// A work saved after each thing that happens to it, and loaded back each time from a store opened anew on the file.
struct Saving {
    db: Db,
    store: Store,
    work: WorkNumber,
}

impl Driver {
    /// A new work on the judged flow, kept in memory alone.
    fn new() -> Self {
        Self {
            flow: judged(),
            work: Work::default(),
            clock: START,
            ended: 0,
            saving: None,
            launch: None,
        }
    }

    /// A new work on the judged flow, saved after each thing that happens to it.
    fn saved() -> Self {
        let db = Db::new();
        let mut store = db.open();
        let work = first_work(&mut store);
        Self {
            saving: Some(Saving { db, store, work }),
            ..Self::new()
        }
    }

    /// Takes the event, which the loop must take, and gives what is to be done. Where the work is saved, it is saved
    /// and must load back as it is.
    fn on(&mut self, event: Event) -> Vec<Effect> {
        let effects = self.take(event);
        self.check_saved();
        effects
    }

    /// Gives the engine the event at the driver's next second, saving nothing.
    fn take(&mut self, event: Event) -> Vec<Effect> {
        self.clock += 1000;
        let now = work::Taken {
            at: Time(self.clock),
            launch: self.launch,
            applied: None,
            round: None,
        };
        handle(&self.flow, &mut self.work, now, event).expect("the event is taken")
    }

    /// Where the work is saved, saves it and checks that it loads back as it is.
    fn check_saved(&mut self) {
        if let Some(s) = &mut self.saving {
            s.store.save(s.work, &self.work).expect("the work is saved");
            let loaded = s.db.open().load(s.work).expect("the work loads");
            assert_eq!(
                loaded, self.work,
                "the work loaded from a store opened anew is not the work saved"
            );
        }
    }

    /// Whether the work waits at the cell for the owner past the cell's limit.
    fn waits_at_its_limit(&self, cell: &str) -> bool {
        match decide::decide(&self.flow.flow, &self.work.records) {
            decide::Decision::Wait { at, on } => {
                at.as_str() == cell
                    && (on.iter()).any(|w| matches!(w, decide::Waited::Limit { .. } | decide::Waited::Calls { .. }))
            }
            _ => false,
        }
    }

    /// The run whose round is under way, and its cell.
    fn under_way(&self) -> (RunId, String) {
        (pending(&self.flow, &self.work).into_iter())
            .find_map(|e| match e {
                Effect::Round { run, cell, .. } => Some((run, cell.0)),
                _ => None,
            })
            .expect("a round is under way")
    }

    /// The round under way ends with what came back.
    fn end(&mut self, came: Came) -> Vec<Effect> {
        let (run, _) = self.under_way();
        let spent = self.spent();
        self.on(Event::Returned { run, came, spent })
    }

    /// The round under way fails, for this reason: the engine pauses the work with it.
    fn fail(&mut self, why: &str) -> Vec<Effect> {
        let (run, _) = self.under_way();
        let spent = self.spent();
        let why = why.to_string();
        self.on(Event::Failed {
            run,
            why,
            failure: decide::run::Failure::Other,
            resets: None,
            hindrance: None,
            spent,
            stopped_after_ms: None,
        })
    }

    /// What the next round to end took, told apart from every other.
    fn spent(&mut self) -> Spent {
        self.ended += 1;
        let n = self.ended;
        Spent {
            took: Took {
                usd_micros: 7 * n,
                // Some rounds have calls whose cost is not known.
                unpriced: n.is_multiple_of(5),
                // As the tokens written to the cache below, kept by no file made before this version.
                uncounted: false,
                uncached_tokens: 11 * n,
                // Told by no round of a file made before this version: the work is read back from such files as written.
                cache_written_tokens: None,
                cache_written_long_tokens: None,
                cached_tokens: 13 * n,
                output_tokens: 17 * n,
            },
            // Some rounds tell the context they ended with and how often they were compacted, and some do not.
            context_tokens: n.is_multiple_of(2).then_some(19 * n),
            compactions: u32::try_from(n % 3).unwrap_or_default(),
        }
    }

    /// Every call that is to be made has its result, and so those that are to be made after them, until none is.
    fn answer(&mut self) {
        for _ in 0..10 {
            let calls: Vec<HaltId> = (pending(&self.flow, &self.work).into_iter())
                .filter_map(|e| match e {
                    Effect::Halt { halt: call, .. } => Some(call),
                    _ => None,
                })
                .collect();
            if calls.is_empty() {
                return;
            }
            for call in calls {
                let result = format!("the result of {}", call.0);
                self.on(Event::Done { halt: call, result });
            }
        }
        panic!("calls are still to be made");
    }

    /// The round under way ends with a return that asks, and the last call it makes is recorded as a question for the
    /// owner, as it was recorded when a return could ask one, with the return that asked it. No return asks one now,
    /// and what was recorded of one is read as it was recorded.
    fn end_recording_a_question(&mut self, came: Came) {
        let (run, _) = self.under_way();
        let spent = self.spent();
        self.take(Event::Returned { run, came, spent });
        let question = Ask::Person {
            who: Who::Owner,
            question: "which way?".to_string(),
        };
        let (call, run) = self.work.records.change_in_place(|r| {
            let called = r.halted.last_mut().expect("a call");
            called.on = Some(Who::Owner);
            (called.halt, called.run)
        });
        // The call and what came back of the round, neither saved yet, are taken out and put in again as recorded: a key
        // is inserted once.
        self.work.halts.remove(&call);
        self.work.halts.insert(call, engine::Halt::Asked(question.clone()));
        // A question is no call of a tool, so nothing is judged of it.
        self.work.first_asked.remove(&call);
        let round = *(self.work.back.keys())
            .rfind(|(of, _)| *of == run)
            .expect("what came back of the round");
        let mut back = self.work.back.remove(&round).expect("what came back of the round");
        if let engine::Back::Returned { asks, .. } = std::sync::Arc::make_mut(&mut back)
            && let Some(last) = asks.last_mut()
        {
            *last = question.clone();
        }
        self.work.back.insert(round, back);
        self.check_saved();
    }

    /// Every call that is to be withdrawn is said to have its result: that it was withdrawn.
    fn withdraw(&mut self) {
        for e in pending(&self.flow, &self.work) {
            if let Effect::Withdraw { halt: call } = e {
                let result = "withdrawn".to_string();
                self.on(Event::Done { halt: call, result });
            }
        }
    }

    /// Every round that is to be stopped ends.
    fn stopped(&mut self) {
        for e in pending(&self.flow, &self.work) {
            if let Effect::Stop { run } = e {
                let spent = self.spent();
                let came = Came::asks(vec![]);
                self.on(Event::Returned { run, came, spent });
            }
        }
    }

    /// A person or the outside writes the block.
    fn wrote(&mut self, block: &str, by: Outsider, value: Option<&str>) -> Vec<Effect> {
        self.on(Event::Wrote {
            block: block.into(),
            by,
            content: format!("{block}, as written by {by:?} at {}", self.clock),
            matters: true,
            value: value.map(str::to_string),
        })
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

fn tool(name: &str) -> Ask {
    Ask::Tool {
        name: name.to_string(),
        input: format!("what {name} is run on"),
    }
}

/// A history that leaves an entry of every kind: writes by a person and the outside with values and without, runs
/// finished, sent back and abandoned, calls for a tool and recorded as for a person, done and withdrawn, a question asked and the
/// owner's answer to it, a run's limit of returns let go by the owner, the engine's pause with a person's over it and
/// the letting on, a round that failed and the engine's pause for it, a cell let go at its limit of runs that only ask,
/// and a cancel with a run at rest at the owner's call.
fn history(d: &mut Driver) {
    d.wrote("request", Outsider::Person, None);
    // The outside writes while the writer's first round is under way: its return deals with the request it was told
    // of, and the writer runs again for what the outside wrote. The return asks the owner a question beside, which the
    // owner answers.
    d.wrote("main", Outsider::Outside, None);
    let mut came = hands_in(&[("text", None)]);
    came.said.questions = vec![engine::Question::Asked {
        name: "which".to_string(),
        waits: false,
        recommends: Some(1),
        ask: "Which way?".to_string(),
        options: vec![
            engine::Way {
                does: "the short way".to_string(),
                follows: "less to read".to_string(),
            },
            engine::Way {
                does: "the long way".to_string(),
                follows: "more to read".to_string(),
            },
        ],
        about: None,
        reasons: BTreeMap::new(),
    }];
    d.end(came);
    // The question is the first version of the writer's questions, which the owner answers it by.
    d.on(Event::Answer {
        question: "which".to_string(),
        version: 1,
        option: 2,
        why: None,
    });
    // Sent back twice, then the owner is called at the limit of returns and lets the run go on.
    for _ in 0..3 {
        d.end(wanting());
    }
    d.answer();
    // A return that asks ends the run; the writer is entered again once both calls have their results. The second call
    // is recorded as a question for the owner.
    d.end_recording_a_question(Came::asks(vec![tool("a"), tool("e")]));
    // Two lines begin a new session.
    d.on(Event::Anew {
        line: "main".to_string(),
        why: engine::Why::Limit { context: 9, limit: 5 },
    });
    d.on(Event::Anew {
        line: "other".to_string(),
        why: engine::Why::Owner,
    });
    d.answer();
    // The round of the run given the results is tried twice, once at each effort, the second time in a directory and
    // under an account of its own.
    let (run, _) = d.under_way();
    for (effort, directory, account) in [
        (None, None, None),
        (Some("high"), Some("/a/directory"), Some("an account")),
    ] {
        let on = engine::RanOn {
            program: "claude".to_string(),
            level: "2".to_string(),
            model: "a model".to_string(),
            effort: effort.map(str::to_string),
            directory: directory.map(str::to_string),
            account: account.map(str::to_string),
        };
        d.on(Event::Ran { run, attempt: 1, on });
    }
    // It asks again, and is entered again for those results, run after run, until it has asked and dealt with nothing
    // in as many runs in a row as its limit allows: the work then waits at it until the owner lets it go on.
    d.end(Came::asks(vec![tool("b"), tool("c")]));
    d.answer();
    for name in ["h", "i", "j"] {
        if d.waits_at_its_limit("write") {
            break;
        }
        d.end(Came::asks(vec![tool(name)]));
        d.answer();
    }
    assert!(
        d.waits_at_its_limit("write"),
        "the writer never reached its limit of calls"
    );
    d.on(Event::LetGo { cell: "write".into() });
    d.end(hands_in(&[("text", None)]));
    // The owner follows the item, and clears what is new in it.
    d.on(Event::Followed {
        added: false,
        why: None,
    });
    let text = d.work.records.finished.last().expect("the text was handed in").at;
    d.on(Event::Cleared { upto: text });
    // The judge asks for a tool during the engine's pause: the call is made, and entering it again waits for the
    // letting on. A person's pause over it, as records kept before the item's hold hold one, says why and the items it
    // waits for, and holds nothing more.
    d.on(Event::Paused {
        by: Pauser::Engine,
        why: Some("The account is at its limit.".to_string()),
        waits_for: Vec::new(),
        batch: None,
    });
    d.on(Event::Paused {
        by: Pauser::Person,
        why: Some("After the base.".to_string()),
        waits_for: vec![12, 14],
        batch: None,
    });
    d.end(Came::asks(vec![tool("f")]));
    // The host could not carry the call out for now: it is held until a wait of the engine's, and asked for again.
    let call = (pending(&d.flow, &d.work).into_iter())
        .find_map(|e| match e {
            Effect::Halt {
                halt: call,
                what: engine::Halt::Asked(_),
                ..
            } => Some(call),
            _ => None,
        })
        .expect("the tool is to be called");
    d.on(Event::Held {
        halt: call,
        obstacle: decide::Obstacle::Limit,
        retry: Some(decide::Retry::In(60)),
    });
    d.answer();
    d.on(Event::Resumed);
    // The judge's round given the tool's result fails, and the engine pauses the work; let on, the round is given
    // again.
    d.fail("The agent's program could not start.");
    d.on(Event::Resumed);
    // The judge asks for a call recorded as a question for the owner, and the writer runs again for a new request while
    // the judge waits for the answer.
    d.end_recording_a_question(Came::asks(vec![tool("g")]));
    d.wrote("request", Outsider::Person, None);
    d.end(hands_in(&[("text", None)]));
    d.wrote("checks", Outsider::Outside, Some("pass"));
    // The host found the work's pull request as its checks ran.
    d.on(Event::Pulled {
        number: 41,
        url: "https://github.com/o/r/pull/41".to_string(),
    });
    // It read the run of the project's CI that checked it, which told how long its tests and jobs took, and read it again:
    // the same run is kept once, its tests named once for every work that reports them.
    let reading = work::Reading {
        asking: "run/1/round/1".to_string(),
        source: work::Source::Full,
        commit: "0123abc".to_string(),
        workflow: "ci.yml".to_string(),
        again: 0,
        slice: 0,
        measure: String::new(),
        base: None,
        steps: Vec::new(),
        run: None,
        picked: None,
        jobs: vec![
            work::timed::Job {
                name: "test 1 of 3".to_string(),
                millis: Some(61_000),
                queued_millis: Some(4_000),
                passed: None,
                named_check: false,
                machine: None,
                runner: None,
                created_at: None,
                failed_step: None,
                cut_off: false,
                stopped_step: None,
            },
            work::timed::Job {
                name: "lint".to_string(),
                millis: Some(7_000),
                queued_millis: None,
                passed: None,
                named_check: false,
                machine: None,
                runner: None,
                created_at: None,
                failed_step: None,
                cut_off: false,
                stopped_step: None,
            },
        ],
        tests: vec![
            work::timed::Test {
                test: work::timed::NamedTest::of("carry", "tools::tests::b"),
                passed: false,
                millis: Some(2_500),
                over_line: false,
                machine: None,
            },
            work::timed::Test {
                test: work::timed::NamedTest::of("carry", "tools::tests::a"),
                passed: true,
                millis: Some(120),
                over_line: false,
                machine: None,
            },
        ],
        measured_slice: None,
    };
    // The check before the merge asked for another full workflow under the same asking: its run is another reading,
    // kept beside the first.
    let other = work::Reading {
        workflow: "slow.yml".to_string(),
        jobs: vec![work::timed::Job {
            name: "slow".to_string(),
            millis: Some(90_000),
            queued_millis: None,
            passed: None,
            named_check: false,
            machine: None,
            runner: None,
            created_at: None,
            failed_step: None,
            cut_off: false,
            stopped_step: None,
        }],
        tests: Vec::new(),
        ..reading.clone()
    };
    d.on(Event::Timed {
        reading: reading.clone(),
    });
    d.on(Event::Timed { reading });
    d.on(Event::Timed { reading: other });
    d.wrote("verdict", Outsider::Person, Some("no"));
    // Answered, the judge is entered again, and hands in until a run of it finishes, writing a choice; the writer then
    // runs for its opinions.
    d.answer();
    for _ in 0..5 {
        if d.under_way().1 != "judge" {
            break;
        }
        d.end(hands_in(&[("opinions", None), ("verdict", Some("yes"))]));
    }
    assert_eq!(d.under_way().1, "write", "the judge never finished");
    // The writer is sent back to its limit of returns, and the work is cancelled while its run rests at the owner's
    // call: the run is abandoned and the call withdrawn.
    for _ in 0..3 {
        d.end(wanting());
    }
    let effects = d.on(Event::Cancelled { why: None });
    assert!(
        effects.iter().any(|e| matches!(e, Effect::Withdraw { .. })),
        "no call was withdrawn at the cancel: {effects:?}"
    );
    d.stopped();
    d.withdraw();
    // Nothing of it is under way then: what it held is let go.
    d.on(Event::Released);
    assert!(d.work.records.released().is_some(), "what the work held was not let go");
}

/// The [`history`] as a file made before a clear had a reach holds it: each clear reaches everything, as the file reads
/// it once it is migrated. For the tests that make a file before that and read it back.
fn history_before_reaches(d: &mut Driver) {
    history(d);
    d.work.records.change_in_place(|r| {
        for clear in r.clears.iter_mut() {
            clear.reach = decide::Reach::Everything;
        }
    });
}

/// The [`history`], and then the work reopened, which runs again as nothing holds it, cancelled again with what it
/// began stopped, and letting go again: what no store before items were reopened could hold.
fn reopened_after(d: &mut Driver) {
    history(d);
    d.on(Event::Reopened {
        why: "the item it was joined into was too big".into(),
    });
    assert!(
        d.work.records.released().is_none(),
        "a work reopened holds its place again"
    );
    // A round of it is under way.
    d.under_way();
    d.on(Event::Cancelled {
        why: Some("joined after all".into()),
    });
    d.stopped();
    d.withdraw();
    d.on(Event::Released);
    assert!(
        d.work.records.released().is_some(),
        "what the work held was not let go again"
    );
}

/// A work on the judged flow whose returns are of the form every cell's return takes (design document
/// `data-and-context`), which the engine does not make yet, built entry by entry as such a work can go:
///
/// - The owner writes the request, and the writer is entered: its first try begins, and its session is filled with
///   which work and item it is for, the task, and the request whole. While its round is under way the owner writes the
///   request again, and the round is told to hand in what it has and given that version. Its return deals with the
///   request and hands in the text.
/// - The judge is entered for the text, filled likewise. Its return asks for a tool and deals with nothing: the call is
///   made as the return is taken, which ends the run, and the cell waits until the call has its result.
/// - The judge is entered again, as a new run, for the result: its session, which holds the rest, is filled with the
///   result alone. That try finds the session lost, and the next, in a new one, is filled from the top. Its return
///   deals with nothing that ran it and hands in its opinions and a verdict.
/// - The owner writes the request a third time, and the writer is entered for that and the opinions: its session holds
///   the request it was told of last, so the request is filled as what changed since, and the opinions whole. Its
///   return deals with both and hands its text in as changing nothing in meaning.
fn of_the_new_form() -> Work {
    let mut b = Building::default();
    let first = b.person_writes("request");
    let writer = b.enters(
        "write",
        &[
            ("request", Some(first)),
            ("opinions", None),
            ("main", None),
            ("text", None),
        ],
    );
    b.filled(
        writer,
        1,
        vec![b.for_work(), Fill::part("task", WRITE), whole("request", first)],
    );
    let second = b.person_writes("request");
    b.hurries(writer, "request", second);
    b.put_in(writer, "request", second);
    b.returns_with_line(writer, 7, 31, true);
    let text = b.finishes(writer, &[("text", false, None)], &["request"]);

    let judge = b.enters(
        "judge",
        &[
            ("text", Some(text)),
            ("checks", None),
            ("opinions", None),
            ("verdict", None),
        ],
    );
    b.filled(
        judge,
        1,
        vec![b.for_work(), Fill::part("task", JUDGE), whole("text", text)],
    );
    b.returns(judge);
    let call = b.asks(judge, "check");
    b.finishes(judge, &[], &[]);
    b.answered(call, "check");

    let judge = b.enters(
        "judge",
        &[
            ("text", Some(text)),
            ("checks", None),
            ("opinions", None),
            ("verdict", None),
        ],
    );
    // The round entered is given the result, in place of the task it was given as it was entered.
    b.w.given.remove(&(judge, 1));
    b.w.given.insert((judge, 1), Given::Results(vec![call]));
    b.filled(judge, 1, vec![Fill::Results(vec![call])]);
    b.anew("other");
    let refill = vec![
        b.for_work(),
        Fill::part("task", JUDGE),
        whole("text", text),
        Fill::Results(vec![call]),
    ];
    b.filled_at(judge, 1, 2, refill);
    b.returns(judge);
    let opinions = b.finishes(
        judge,
        &[("opinions", false, None), ("verdict", false, Some("yes"))],
        &[],
    );

    let third = b.person_writes("request");
    let basis = [
        ("request", Some(third)),
        ("opinions", Some(opinions)),
        ("main", None),
        ("text", Some(text)),
    ];
    let writer = b.enters("write", &basis);
    let fills = vec![
        Fill::Change {
            block: "request".into(),
            version: third,
            since: second,
        },
        whole("opinions", opinions),
    ];
    b.filled(writer, 1, fills);
    b.returns(writer);
    b.finishes(writer, &[("text", true, None)], &["request", "opinions"]);
    // Every entry has the time of the thing that happened it, as the engine keeps them.
    b.w.moments.push(Moment {
        from: Seq(1),
        at: Time(START),
        launch: None,
        applied: None,
    });
    b.w
}

/// The tasks of the judged flow's two agents.
const WRITE: &str = "Write the text the request asks for.";
const JUDGE: &str = "Judge the text, and give a verdict.";

/// A version of a block filled whole.
fn whole(block: &str, version: Seq) -> Fill {
    Fill::Whole {
        block: block.into(),
        version,
    }
}

/// A work built entry by entry, each at the next place.
#[derive(Default)]
struct Building {
    w: Work,
}

impl Building {
    fn person_writes(&mut self, block: &str) -> Seq {
        let at = self.w.tick();
        (self.w.contents).insert(
            (block.into(), at),
            format!("the {block}, as the owner wrote it at {}", at.0).into(),
        );
        self.w.records.push_written(Written {
            block: block.into(),
            by: Outsider::Person,
            matters: true,
            value: None,
            said_to: None,
            exchange: None,
            empty: false,
            at,
        });
        at
    }

    /// The cell is entered: a run starts from these versions and its first round begins, given its task.
    fn enters(&mut self, cell: &str, basis: &[(&str, Option<Seq>)]) -> RunId {
        let run = RunId(self.w.name());
        let at = self.w.tick();
        self.w.records.push_started(Started {
            run,
            cell: cell.into(),
            at,
            because: vec![],
            basis: basis.iter().map(|(b, v)| ((*b).into(), *v)).collect(),
        });
        let at = self.w.tick();
        self.w.records.push_rounds(Round { run, at });
        self.w.given.insert((run, 1), Given::Task);
        run
    }

    fn for_work(&self) -> Fill {
        Fill::part("work", "Work W1, on the item #1.")
    }

    /// The first try of the round is filled with these.
    fn filled(&mut self, run: RunId, round: usize, fills: Vec<Fill>) {
        self.filled_at(run, round, 1, fills);
    }

    /// The try of the round begins, on a level and model, and its session is filled with these.
    fn filled_at(&mut self, run: RunId, round: usize, attempt: usize, fills: Vec<Fill>) {
        let at = self.w.tick();
        self.w.ran.push(engine::Ran {
            at,
            run,
            round,
            attempt,
            on: engine::RanOn {
                program: "claude".to_string(),
                level: "2".to_string(),
                model: "a model".to_string(),
                effort: None,
                directory: None,
                account: None,
            },
        });
        let at = self.w.tick();
        self.w.filled.push(Filled {
            at,
            run,
            round,
            attempt,
            fills,
        });
    }

    /// The line begins a new session: the program no longer had the one it was in.
    fn anew(&mut self, line: &str) {
        let at = self.w.tick();
        self.w.sessions.push(engine::Session {
            at,
            line: line.to_string(),
            why: engine::Why::Lost,
        });
    }

    /// The round of the run is told to hand in what it has, for this version of the block.
    fn hurries(&mut self, run: RunId, block: &str, version: Seq) {
        let at = self.w.tick();
        self.w.records.push_hurried(Hurried {
            run,
            block: block.into(),
            version,
            at,
        });
    }

    fn put_in(&mut self, run: RunId, block: &str, version: Seq) {
        let at = self.w.tick();
        self.w.records.push_put_in(PutIn {
            adopted_main: false,
            run,
            block: block.into(),
            version,
            at,
        });
    }

    fn returns(&mut self, run: RunId) {
        let at = self.w.tick();
        self.w.records.push_returned(Returned {
            run,
            at,
            ended: decide::Ending::CameBack,
            calls_line: None,
            failed: None,
        });
    }

    /// The round of the run ends, the history having given the line of calls of its cell.
    fn returns_with_line(&mut self, run: RunId, allowed: u32, samples: u32, whole_flow: bool) {
        self.returns(run);
        self.w.records.change_in_place(|r| {
            let latest = r.returned.last_mut().expect("a round ended");
            latest.calls_line = Some(decide::CallsLine {
                allowed,
                samples,
                whole_flow,
            });
        });
    }

    /// The run finishes, its return accepted: these blocks handed in, each with whether its meaning is unchanged and
    /// its value, and these dealt with. Gives the place that names the versions it wrote.
    fn finishes(&mut self, run: RunId, writes: &[(&str, bool, Option<&str>)], dealt_with: &[&str]) -> Seq {
        let at = self.w.tick();
        for (block, _, _) in writes {
            (self.w.contents).insert(((*block).into(), at), format!("the {block}, of run {}", run.0).into());
        }
        self.w.records.push_finished(Finished {
            run,
            at,
            writes: (writes.iter())
                .map(|(block, meaning_unchanged, value)| Write {
                    block: (*block).into(),
                    meaning_unchanged: *meaning_unchanged,
                    empty: false,
                    value: value.map(str::to_string),
                })
                .collect(),
            dealt_with: Some(dealt_with.iter().map(|b| (*b).into()).collect()),
            waits_for: None,
            waits_for_questions: None,
        });
        at
    }

    /// The tool the run's return asks for is called, as the return is taken.
    fn asks(&mut self, run: RunId, tool: &str) -> HaltId {
        let call = HaltId(self.w.name());
        let at = self.w.tick();
        self.w.records.push_halted(Halted {
            halt: call,
            run,
            on: None,
            at,
        });
        self.w.halts.insert(
            call,
            engine::Halt::Asked(Ask::Tool {
                name: tool.to_string(),
                input: format!("what {tool} is run on"),
            }),
        );
        call
    }

    /// The call has its result, whole.
    fn answered(&mut self, call: HaltId, tool: &str) {
        let at = self.w.tick();
        self.w.records.push_done(Done { halt: call, at });
        self.w
            .results
            .insert(call, format!("the whole result of {tool}").into());
    }
}
