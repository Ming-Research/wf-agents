//! When a line of a work begins a new session: the driver records it with why, from the work's records and the
//! installation's policy, and the work goes on where it stood: a new session runs no cell, and the next round of the
//! line is filled in it with all its cell's data. A line that is not compacted begins one at the installation's number,
//! and where a cell of the line watches the datum `session`, the driver writes it with the new session, which runs
//! that cell first.

use std::sync::atomic::Ordering::SeqCst;
use std::sync::atomic::{AtomicBool, AtomicUsize};
use std::sync::{Arc, Mutex};

use driver::cache::{Cause, Miss};
use driver::{Budget, Policy};
use driver::{FirstWrite, Found, NewItem};
use engine::RanOn;
use engine::{Ask, Handed, Session, Why};
use flow::{Compiled, Has};
use work::Measures;
use work::sessions::of_round;

use super::*;

/// The flow: `load` begins the engineer's line, `build` goes on in its session unless a person stops it, and `review`
/// has a line of its own.
fn flow() -> Compiled {
    compiled_sessions(&flow_source())
}

/// The flow of [`flow`], whose merge ends no work: a flow that never ends, as a project's architect's.
fn endless() -> Compiled {
    let mut source = flow_source();
    let merge = flow::act_file("merge");
    let act = (source.files.get(&merge).expect("the merge act")).replacen("ends_work = true", "ends_work = false", 1);
    source.files.insert(merge, act);
    let endless = compiled_sessions(&source);
    assert!(endless.flow.ending().is_empty(), "no cell of it ends a work");
    endless
}

/// The files of [`flow`].
fn flow_source() -> flow::Source {
    let flow = r#"
        name = "sessions"
        order = ["load", "build", "review", "merge"]
        [limits]
        runs = 3
        returns = 2
        calls = 3
        leaves = 3
    "#;
    let parts = [
        ("lines/engineer.toml", ""),
        ("lines/review.toml", ""),
        (
            "tests/going.toml",
            "says = \"Nobody stopped the build\"\nkind = \"none\"\nreads = [\"stop\"]\nis = \"yes\"\n",
        ),
        ("blocks/request.toml", "from = \"owner\"\n"),
        (
            "blocks/stop.toml",
            "values = [\"yes\", \"no\"]\nfrom = \"owner\"\nshown = true\n",
        ),
        ("blocks/tree.toml", "from = \"tree\"\nshown = true\n"),
        ("blocks/context.toml", ""),
        ("blocks/code.toml", ""),
        ("blocks/verdict.toml", ""),
        ("blocks/merged.toml", "shown = true\n"),
    ];
    let cell = |line: &str, watches: &str, outputs: &str| {
        // Each datum it watches given as it last worked from it and as it is now.
        let kinds: Vec<String> = (watches.split('"').skip(1).step_by(2))
            .map(|datum| format!("{datum} = \"last_and_latest\""))
            .collect();
        format!(
            "title = \"A cell\"\nkind = \"agent\"\nline = \"{line}\"\neffort = \"low\"\ntask = \"Do it.\"\nwatches = {watches}\noutputs = {outputs}\nkinds = {{ {} }}\n",
            kinds.join(", ")
        )
    };
    let load = cell("engineer", r#"["request"]"#, r#"["context"]"#);
    let build = cell("engineer", r#"["request", "context"]"#, r#"["code"]"#) + "when = { test = \"going\" }\n";
    let review = cell("review", r#"["code"]"#, r#"["verdict"]"#);
    let merge =
        "title = \"Merge\"\nkind = \"engine\"\nact = \"merge\"\nwatches = [\"verdict\"]\noutputs = [\"merged\"]\n";
    flow::Source {
        flow: flow.to_string(),
        cells: [
            ("load", load),
            ("build", build),
            ("review", review),
            ("merge", merge.to_string()),
        ]
        .into_iter()
        .map(|(id, text)| (id.to_string(), text))
        .collect(),
        files: beside_with(&parts),
    }
}

/// A flow of these files, compiled against the tree's source and the merge.
fn compiled_sessions(source: &flow::Source) -> Compiled {
    let has = Has {
        sources: ["tree".to_string()].into(),
        acts: ["merge".to_string()].into(),
        ..Default::default()
    };
    flow::compile(source, &has).expect("the flow compiles")
}

/// The account the owner took in a test of keeping sessions warm, which a session is kept warm only under.
const ACCOUNT: &str = "work";

/// The installation's number of every level in the tests' policy, in tokens: where the agents' program compacts a
/// line's session, and where a line that is not compacted begins a new one.
const COMPACT_AT: u64 = 500;

/// Two lines: the engineer's, which `load` begins and `build` goes on in, and the review's, which `look` begins and
/// `review` goes on in.
fn two_lines() -> Compiled {
    let flow = r#"
        name = "sessions"
        order = ["load", "build", "look", "review", "merge"]
        [limits]
        runs = 3
        returns = 2
        calls = 3
        leaves = 3
    "#
    .to_string();
    let parts = [
        ("lines/engineer.toml", ""),
        ("lines/review.toml", ""),
        ("blocks/request.toml", "from = \"owner\"\n"),
        ("blocks/context.toml", ""),
        ("blocks/code.toml", ""),
        ("blocks/notes.toml", ""),
        ("blocks/verdict.toml", ""),
        ("blocks/merged.toml", "shown = true\n"),
    ];
    let cell = |line: &str, watches: &str, outputs: &str| {
        // Each datum it watches given as it last worked from it and as it is now.
        let kinds: Vec<String> = (watches.split('"').skip(1).step_by(2))
            .map(|datum| format!("{datum} = \"last_and_latest\""))
            .collect();
        format!(
            "title = \"A cell\"\nkind = \"agent\"\nline = \"{line}\"\neffort = \"low\"\ntask = \"Do it.\"\nwatches = {watches}\noutputs = {outputs}\nkinds = {{ {} }}\n",
            kinds.join(", ")
        )
    };
    let merge =
        "title = \"Merge\"\nkind = \"engine\"\nact = \"merge\"\nwatches = [\"verdict\"]\noutputs = [\"merged\"]\n";
    let source = flow::Source {
        flow,
        cells: [
            ("load", cell("engineer", r#"["request"]"#, r#"["context"]"#)),
            ("build", cell("engineer", r#"["request", "context"]"#, r#"["code"]"#)),
            ("look", cell("review", r#"["code"]"#, r#"["notes"]"#)),
            ("review", cell("review", r#"["code", "notes"]"#, r#"["verdict"]"#)),
            ("merge", merge.to_string()),
        ]
        .into_iter()
        .map(|(id, text)| (id.to_string(), text))
        .collect(),
        files: beside_with(&parts),
    };
    let has = Has {
        acts: ["merge".to_string()].into(),
        ..Default::default()
    };
    flow::compile(&source, &has).expect("the flow compiles")
}

/// Two lines that both come back to cells of theirs while the work stands at the engineer's: `load` and `build` are the
/// engineer's, `look`, which comes before `build`, the review's, and runs on the owner's remarks, so that it runs while
/// the build waits on a tool's result; `review` is the review's after `build`.
fn remarks() -> Compiled {
    let flow = r#"
        name = "sessions"
        order = ["load", "look", "build", "review", "merge"]
        [limits]
        runs = 3
        returns = 2
        calls = 3
        leaves = 3
    "#
    .to_string();
    let parts = [
        ("lines/engineer.toml", ""),
        ("lines/review.toml", ""),
        ("blocks/request.toml", "from = \"owner\"\n"),
        ("blocks/remarks.toml", "from = \"owner\"\n"),
        ("blocks/context.toml", ""),
        ("blocks/notes.toml", ""),
        ("blocks/code.toml", ""),
        ("blocks/verdict.toml", ""),
        ("blocks/merged.toml", "shown = true\n"),
    ];
    let cell = |line: &str, watches: &str, outputs: &str| {
        // Each datum it watches given as it last worked from it and as it is now.
        let kinds: Vec<String> = (watches.split('"').skip(1).step_by(2))
            .map(|datum| format!("{datum} = \"last_and_latest\""))
            .collect();
        format!(
            "title = \"A cell\"\nkind = \"agent\"\nline = \"{line}\"\neffort = \"low\"\ntask = \"Do it.\"\nwatches = {watches}\noutputs = {outputs}\nkinds = {{ {} }}\n",
            kinds.join(", ")
        )
    };
    let merge =
        "title = \"Merge\"\nkind = \"engine\"\nact = \"merge\"\nwatches = [\"verdict\"]\noutputs = [\"merged\"]\n";
    let source = flow::Source {
        flow,
        cells: [
            ("load", cell("engineer", r#"["request"]"#, r#"["context"]"#)),
            ("look", cell("review", r#"["remarks"]"#, r#"["notes"]"#)),
            (
                "build",
                cell("engineer", r#"["request", "context", "notes"]"#, r#"["code"]"#),
            ),
            ("review", cell("review", r#"["code"]"#, r#"["verdict"]"#)),
            ("merge", merge.to_string()),
        ]
        .into_iter()
        .map(|(id, text)| (id.to_string(), text))
        .collect(),
        files: beside_with(&parts),
    };
    let has = Has {
        acts: ["merge".to_string()].into(),
        ..Default::default()
    };
    flow::compile(&source, &has).expect("the flow compiles")
}

/// What a round runs on where the installation's model is this one.
fn on(model: &str) -> RanOn {
    RanOn {
        program: "claude".to_string(),
        level: "1".to_string(),
        model: model.to_string(),
        effort: None,
        directory: None,
        account: None,
    }
}

/// Opens the driver again on the store with this policy, and the owner opens everything at once, at the time it opened,
/// as the driver closed the running scope as it opened: gives what both gave.
fn reopened(s: &mut S, policy: Policy) -> Vec<Todo> {
    let now = Time(s.clock);
    let (mut driver, mut todos) = Driver::open(
        Box::new(s.db.open()),
        support::with_homes(vec![s.flow.clone()]),
        slots_of(SLOTS),
        Some(policy),
        driver::ToolWords::default(),
        now,
        driver::Launch::new("test", &["claude", "codex"]),
    )
    .expect("the driver opens again");
    todos.extend(driver.open_all(now, &work::Actor::Owner).expect("everything is opened"));
    s.driver = driver;
    todos
}

/// The shape the service of the tests' program prices a model's tokens in: a write to the cache at twice a token sent
/// fresh, a token that comes back at five times, and a read at a tenth at the dearest.
const SHAPE: driver::prices::Shape = driver::prices::Shape {
    written: 2.0,
    output: Some(5.0),
    read_most: 0.1,
};

/// A model by the name a try recorded, as the tests' program names it.
fn as_recorded(_: &str, model: &str) -> String {
    model.to_string()
}

/// The policy where every round runs with the program `claude` on this model, the installation's number of every level
/// being [`COMPACT_AT`], a history of one value giving a line, and no session kept warm.
fn policy(model: &str) -> Policy {
    let model = model.to_string();
    Policy {
        samples: 1,
        program: Some("claude".to_string()),
        model_of: Box::new(|_, model| model.to_string()),
        new_session_at: Box::new(|_, _, _| Some(COMPACT_AT)),
        model: Box::new(move |_, _, _| Some(model.clone())),
        changed: None,
        warm: Default::default(),
    }
}

/// A driver on its own store, with the flow and the policy, and a work on the flow let on.
struct S {
    db: Db,
    flow: Compiled,
    driver: Driver,
    work: WorkNumber,
    clock: u64,
    /// The model the rounds run on.
    model: String,
    /// The account the rounds' tries begin under.
    account: Option<String>,
    /// What each round of the work that ends spends, in millionths of a dollar.
    usd: u64,
    /// How often the program compacted the session during each round of the work that ends.
    compactions: u32,
    /// The root of the tree the items of the tests stand under.
    home: ItemNumber,
}

impl S {
    fn new() -> S {
        S::with(policy("opus"), None)
    }

    /// A driver with the policy, whose rounds' tries begin under the account.
    fn with(policy: Policy, account: Option<&str>) -> S {
        S::on_flow(flow(), policy, account)
    }

    /// A driver with the policy whose owner took the account [`ACCOUNT`], under which its rounds' tries begin: a
    /// session is kept warm only under the account in use.
    fn warmed(policy: Policy) -> S {
        S::warmed_on(flow(), policy)
    }

    /// A driver on the flow with the policy whose owner took the account [`ACCOUNT`], under which its rounds' tries
    /// begin.
    fn warmed_on(flow: Compiled, policy: Policy) -> S {
        let mut s = S::on_flow(flow, policy, Some(ACCOUNT));
        let now = Time(s.clock);
        s.driver
            .add_account(now, ACCOUNT, "claude")
            .expect("the account is added");
        s.driver.take_account(now, ACCOUNT).expect("the account is taken");
        s
    }

    /// A driver on the flow with the policy, whose rounds' tries begin under the account.
    fn on_flow(flow: Compiled, policy: Policy, account: Option<&str>) -> S {
        S::opened(flow, policy, account, true)
    }

    /// A driver on the flow with the policy, whose rounds' tries begin under the account, the owner having taken an
    /// account of the policy's program first where `in_use` says so, as the program of every round comes from the
    /// account in use.
    fn opened(flow: Compiled, policy: Policy, account: Option<&str>, in_use: bool) -> S {
        let db = Db::new();
        if let Some(program) = policy.program.as_deref().filter(|_| in_use) {
            support::take_an_account_of(&mut db.open(), program);
        }
        let (mut driver, _) = Driver::open(
            Box::new(db.open()),
            support::with_homes(vec![flow.clone()]),
            slots_of(SLOTS),
            Some(policy),
            driver::ToolWords::default(),
            Time(START),
            driver::Launch::new("test", &["claude", "codex"]),
        )
        .unwrap();
        let home = NewItem {
            title: "Home".to_string(),
            level: Some("1".to_string()),
            default_level: "1".to_string(),
            project: PROJECT.to_string(),
            flow: support::HOME.to_string(),
            root: true,
            ..NewItem::default()
        };
        let (home, _, _, _) = driver.add(Time(START), home, &work::Actor::Owner).unwrap();
        // A work before, whose one round, of the line `engineer`, said what its calls came to and failed with a
        // context of 500 tokens, pausing it: the line's history, whose one value gives a line of 500 tokens. It
        // took no tokens, so that its session is not kept warm. The rounds of the work the tests run
        // say nothing of their calls, and so add nothing to it.
        let earlier = NewItem {
            title: "Before".to_string(),
            level: Some("1".to_string()),
            default_level: "1".to_string(),
            project: PROJECT.to_string(),
            tags: Vec::new(),
            continues: None,
            depends_on: Vec::new(),
            flow: "sessions".to_string(),
            writes: vec![FirstWrite {
                block: "request".into(),
                content: "Greet the user.".to_string(),
                value: None,
            }],
            follow: false,
            under: vec![home],
            root: false,
        };
        // The flow has no block of whether its works run: a work of it begins as it is added.
        let (_, before, todos, _) = driver.add(Time(START), earlier, &work::Actor::Owner).unwrap();
        let run = (todos.iter())
            .find_map(|t| match &t.effect {
                Effect::Round { run, .. } if t.work == before => Some(*run),
                _ => None,
            })
            .expect("the earlier work's first round");
        let measures = Measures {
            model_calls: 1,
            ..Measures::default()
        };
        let events = [
            Event::Ran {
                run,
                attempt: 1,
                on: on("opus"),
            },
            Event::Measured {
                run,
                attempt: 1,
                measures,
            },
            Event::Failed {
                run,
                why: "the agent could not go on".to_string(),
                failure: decide::run::Failure::Other,
                resets: None,
                hindrance: None,
                spent: Spent {
                    context_tokens: Some(500),
                    ..Spent::NOTHING
                },
            },
        ];
        for event in events {
            driver.happened(Time(START), before, event).unwrap();
        }
        let new = NewItem {
            title: "Greet".to_string(),
            level: Some("1".to_string()),
            default_level: "1".to_string(),
            project: PROJECT.to_string(),
            depends_on: Vec::new(),
            tags: Vec::new(),
            continues: None,
            flow: "sessions".to_string(),
            writes: vec![FirstWrite {
                block: "request".into(),
                content: "Greet the user.".to_string(),
                value: None,
            }],
            follow: false,
            under: vec![home],
            root: false,
        };
        let (_, work, _, _) = driver.add(Time(START), new, &work::Actor::Owner).unwrap();
        S {
            db,
            flow,
            driver,
            work,
            clock: START,
            model: "opus".to_string(),
            account: account.map(str::to_string),
            usd: 0,
            compactions: 0,
            home,
        }
    }

    fn kept(&self) -> &engine::Work {
        self.driver.work(self.work).expect("the work").work
    }

    /// Another work of the flow, with its first round under way as it is added: the work and that round's run.
    fn another(&mut self) -> (WorkNumber, RunId) {
        let new = NewItem {
            title: "Another".to_string(),
            level: Some("1".to_string()),
            default_level: "1".to_string(),
            project: PROJECT.to_string(),
            depends_on: Vec::new(),
            tags: Vec::new(),
            continues: None,
            flow: "sessions".to_string(),
            writes: vec![FirstWrite {
                block: "request".into(),
                content: "Greet the user.".to_string(),
                value: None,
            }],
            follow: false,
            under: vec![self.home],
            root: false,
        };
        self.clock += 1000;
        let (_, work, todos, _) = self
            .driver
            .add(Time(self.clock), new, &work::Actor::Owner)
            .expect("the work is added");
        let run = (todos.iter())
            .find_map(|todo| match &todo.effect {
                Effect::Round { run, .. } if todo.work == work => Some(*run),
                _ => None,
            })
            .expect("its first round");
        (work, run)
    }

    fn on(&mut self, event: Event) {
        self.clock += 1000;
        self.driver
            .happened(Time(self.clock), self.work, event)
            .expect("the driver takes it");
    }

    /// The round under way: its run and its cell.
    fn round(&self) -> (RunId, String) {
        (self.driver.pending().into_iter())
            .find_map(|todo| match todo.effect {
                Effect::Round { run, cell, .. } if todo.work == self.work => Some((run, cell.0)),
                _ => None,
            })
            .expect("a round is under way")
    }

    /// The round under way ends: it hands in what its cell writes, or asks for a tool where `asks`, having ended with
    /// this context.
    fn ends(&mut self, context: u64, came: Came) {
        let spent = Spent {
            took: Took {
                uncached_tokens: 10,
                usd_micros: self.usd,
                ..Took::NOTHING
            },
            context_tokens: Some(context),
            compactions: self.compactions,
        };
        self.ends_having(came, spent);
    }

    /// The round under way ends as `ends` says, having spent this.
    fn ends_having(&mut self, came: Came, spent: Spent) {
        let (run, _) = self.round();
        // The round's one try began on the model, under the account, as its carrier says.
        self.began();
        self.on(Event::Returned { run, came, spent });
    }

    /// The one try of the round under way begins on the model, under the account, as its carrier says.
    fn began(&mut self) {
        let (run, _) = self.round();
        let ran = RanOn {
            account: self.account.clone(),
            ..on(&self.model)
        };
        self.on(Event::Ran {
            run,
            attempt: 1,
            on: ran,
        });
    }

    fn hands_in(&mut self, context: u64, matters: bool) {
        let (_, cell) = self.round();
        let block = match cell.as_str() {
            "load" => "context",
            "build" => "code",
            "look" => "notes",
            _ => "verdict",
        };
        let handed = Handed {
            block: block.into(),
            content: format!("the {block}"),
            matters,
            value: None,
        };
        self.ends(context, Came::hands_in(vec![handed]));
    }

    fn asks(&mut self, context: u64) {
        let ask = Ask::Tool {
            name: "read".to_string(),
            input: "request".to_string(),
        };
        self.ends(context, Came::asks(vec![ask]));
    }

    /// The round under way fails of this kind, having ended with this context.
    fn fails(&mut self, failure: decide::run::Failure, context: u64) {
        let (run, _) = self.round();
        self.began();
        let spent = Spent {
            took: Took {
                uncached_tokens: 10,
                usd_micros: self.usd,
                ..Took::NOTHING
            },
            context_tokens: Some(context),
            compactions: self.compactions,
        };
        self.on(Event::Failed {
            run,
            why: "the round failed".to_string(),
            failure,
            resets: None,
            hindrance: None,
            spent,
        });
    }

    fn sessions(&self) -> Vec<(String, Why)> {
        (self.kept().sessions.iter())
            .map(|s: &Session| (s.line.clone(), s.why.clone()))
            .collect()
    }

    fn engineer(&self, run: RunId, number: usize) -> (u32, bool) {
        engineer_in(self.kept(), run, number)
    }
}

/// Which session of the engineer's line the round of this number of the run runs in, and whether it begins it, as the
/// work's records say.
fn engineer_in(work: &engine::Work, run: RunId, number: usize) -> (u32, bool) {
    let on_line = |r: RunId, _: usize| {
        let cell = work
            .records
            .started
            .iter()
            .find(|s| s.run == r)
            .map(|s| s.cell.as_str());
        matches!(cell, Some("load" | "build"))
    };
    of_round(work, "engineer", on_line, run, number)
}

#[test]
fn a_line_goes_on_in_its_first_session_while_nothing_ends_it() {
    let mut s = S::new();
    s.hands_in(100, true);
    assert!(s.sessions().is_empty(), "no new session");
    let (build, cell) = s.round();
    assert_eq!(cell, "build", "the line goes on");
    assert_eq!(s.engineer(build, 1), (0, false), "in the session the load began");
}

// However much context a round of a line whose file says nothing of it ends with, the line goes on in its session: the
// agents' program compacts it at the installation's number, which every round's command line gives it, and no size of
// a session has the engine begin a new one (decision `a-session-is-compacted-at-the-installations-number`).
#[test]
fn a_round_ending_with_more_context_than_the_installations_number_has_its_line_go_on_in_its_session() {
    let mut s = S::new();
    s.hands_in(100, true);
    let (build, _) = s.round();
    // The build's run ends with far more context than any number an installation sets.
    s.hands_in(10_000_000, true);
    assert!(s.sessions().is_empty(), "no new session for the context it ended with");
    // The line goes on in the session its load began, and the loading cell has run once.
    let (review, cell) = s.round();
    assert_eq!(cell, "review", "the engineer's line handed in; the review goes on");
    assert_ne!(review, build);
    assert_eq!(runs(&s, "load"), 1);
}

/// The flow [`flow`] whose engineer's line is not compacted but begins a new session at the installation's number
/// (`anew_at_limit`), and whose `load` watches the datum `session` as the repository's `flow/data/session.toml` defines
/// it, which the driver writes as it begins a new session of the line. Its build runs whatever the owner says.
fn at_limit() -> Compiled {
    at_limit_with(r#"["request", "context"]"#, &[])
}

/// The flow [`at_limit`] whose build watches these data, the files of the blocks beside the flow's own.
fn at_limit_with(build_watches: &str, blocks: &[(&str, &str)]) -> Compiled {
    let flow = r#"
        name = "sessions"
        order = ["load", "build", "review", "merge"]
        data = ["session"]
        [limits]
        runs = 3
        returns = 2
        calls = 3
        leaves = 3
    "#;
    let parts = [
        ("lines/engineer.toml", "anew_at_limit = true\n"),
        ("lines/review.toml", ""),
        (
            "../data/session.toml",
            include_str!("../../../../../flow/data/session.toml"),
        ),
        ("blocks/request.toml", "from = \"owner\"\n"),
        ("blocks/context.toml", ""),
        ("blocks/code.toml", ""),
        ("blocks/verdict.toml", ""),
        ("blocks/merged.toml", "shown = true\n"),
    ];
    let parts: Vec<(&str, &str)> = parts.into_iter().chain(blocks.iter().copied()).collect();
    let cell = |line: &str, watches: &str, outputs: &str| {
        // Each datum it watches given as it last worked from it and as it is now.
        let kinds: Vec<String> = (watches.split('"').skip(1).step_by(2))
            .map(|datum| format!("{datum} = \"last_and_latest\""))
            .collect();
        format!(
            "title = \"A cell\"\nkind = \"agent\"\nline = \"{line}\"\neffort = \"low\"\ntask = \"Do it.\"\nwatches = {watches}\noutputs = {outputs}\nkinds = {{ {} }}\n",
            kinds.join(", ")
        )
    };
    let merge =
        "title = \"Merge\"\nkind = \"engine\"\nact = \"merge\"\nwatches = [\"verdict\"]\noutputs = [\"merged\"]\n";
    let source = flow::Source {
        flow: flow.to_string(),
        cells: [
            ("load", cell("engineer", r#"["request", "session"]"#, r#"["context"]"#)),
            ("build", cell("engineer", build_watches, r#"["code"]"#)),
            ("review", cell("review", r#"["code"]"#, r#"["verdict"]"#)),
            ("merge", merge.to_string()),
        ]
        .into_iter()
        .map(|(id, text)| (id.to_string(), text))
        .collect(),
        files: beside_with(&parts),
    };
    // The engine's words of the datum, as every flow is compiled against them: the repository's file gives each.
    let has = Has {
        sources: [driver::SESSION.to_string()].into(),
        texts: driver::texts(),
        acts: ["merge".to_string()].into(),
        ..Default::default()
    };
    flow::compile(&source, &has).unwrap_or_else(|faults| panic!("the flow compiles: {}", test_support::short(&faults)))
}

/// What the work's datum `session` says, each version in the order written.
fn session_said(s: &S) -> Vec<String> {
    let work = s.kept();
    (work.records.written.iter())
        .filter(|written| written.block.0 == driver::SESSION)
        .map(|written| work.contents[&(written.block.clone(), written.at)].to_string())
        .collect()
}

/// What the datum `session` says of a new session begun for this reason, in the words of the repository's file.
fn new_session(why: &str) -> String {
    format!("This session is new, and holds nothing of what earlier sessions read: {why}.")
}

// A line whose file says `anew_at_limit` is not compacted: once the context its session last told reaches the
// installation's number, as its run ends, the line begins a new session, recorded with the context and the number, and
// the datum `session` is written in the same step with why; the load, which watches it, runs in the new session before
// the work goes on to the review, though the walk had the review next. The line's first session, which the request
// began, wrote no `session`. Runs in memory in milliseconds; fails where the size of a session begins none, where the
// datum is not written, or where the review runs first.
#[test]
fn a_line_that_is_not_compacted_begins_a_new_session_at_the_installations_number_and_its_loading_cell_runs_in_it_first()
{
    let mut s = S::on_flow(at_limit(), policy("opus"), None);
    s.hands_in(100, true);
    assert!(session_said(&s).is_empty(), "the first session writes none");
    let (build, cell) = s.round();
    assert_eq!(cell, "build");
    s.hands_in(COMPACT_AT, true);
    let limit = Why::Limit {
        context: COMPACT_AT,
        limit: COMPACT_AT,
    };
    assert_eq!(s.sessions(), [("engineer".to_string(), limit)]);
    let words = new_session("the session before it reached 500 tokens of context, the limit of 500");
    assert_eq!(session_said(&s), [words]);
    let (load, cell) = s.round();
    assert_eq!(cell, "load", "the load runs before the review");
    assert_ne!(load, build);
    assert_eq!(s.engineer(load, 1), (1, true), "the load begins the new session");
}

// A line whose file says `anew_at_limit` goes round where a session begun anew at the limit reaches the limit too after
// at most one turn of work after its load: that session is said in an observation of the engine's own project, with
// what it held once its load ended, the limit and the system prompt's size, once; the next looped session is not said
// while that one is not handled, and is said once it is. The line's first session, begun for no limit, is no loop.
// Fails where a line that goes round passes unseen, is said again and again, or is said while the last stands.
#[test]
fn a_line_whose_new_sessions_reach_its_limit_at_once_is_said_once_while_not_handled_and_again_once_handled() {
    let mut s = S::on_flow(at_limit(), policy("opus"), None);
    // One session: the load, whose first try's last call held 100 tokens, and the build at the limit.
    let session = |s: &mut S| {
        let (load, cell) = s.round();
        assert_eq!(cell, "load");
        let measures = Measures {
            model_calls: 2,
            first_context: Some(40),
            added: 60,
            ..Measures::default()
        };
        s.on(Event::Measured {
            run: load,
            attempt: 1,
            measures,
        });
        s.hands_in(100, true);
        s.hands_in(COMPACT_AT, true);
    };
    let note = |s: &mut S| -> usize {
        let looped = s.driver.looped(s.work);
        let mut said = 0;
        for looped in &looped {
            said += (s.driver)
                .note_looped(Time(s.clock), "wf-agents", s.work, looped, Some(12_345))
                .expect("the driver says it");
        }
        said
    };
    // The first session was begun for no limit: its end at the limit is no loop.
    session(&mut s);
    assert!(s.driver.looped(s.work).is_empty());
    // The second, begun at the limit, reaches it after the build alone: it is said, once.
    session(&mut s);
    let looped = s.driver.looped(s.work);
    assert_eq!(
        looped,
        [driver::sessions::Looped {
            line: "engineer".to_string(),
            session: 1,
            turns: 1,
            loaded: Some(100),
            limit: COMPACT_AT,
        }]
    );
    assert_eq!(note(&mut s), 1);
    assert_eq!(note(&mut s), 0, "said once");
    // The third goes round too, while the first said is not handled: nothing more is said.
    session(&mut s);
    assert_eq!(note(&mut s), 0);
    let db = rusqlite::Connection::open(&s.db.path).unwrap();
    let said = |db: &rusqlite::Connection| -> Vec<(u64, String)> {
        db.prepare("SELECT o.number, o.text FROM observations o JOIN reported_loops r ON r.observation = o.number")
            .unwrap()
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect()
    };
    let first = said(&db);
    assert_eq!(first.len(), 1, "{first:?}");
    assert!(
        first[0].1.contains("The session 1 of the line engineer")
            && first[0].1.contains("held 100 tokens once its load ended")
            && first[0].1.contains("here 12345 bytes"),
        "{}",
        first[0].1
    );
    // Handled, the next looped session is said.
    let observations = store::Observations::open(&s.db.path).expect("the observations open");
    let handled = [(first[0].0, store::ObservationChange::Deleted)];
    assert_eq!(
        observations.change("Handled.", &handled, Time(s.clock)),
        Ok(Ok(vec![true]))
    );
    session(&mut s);
    assert_eq!(note(&mut s), 1);
    assert_eq!(said(&db).len(), 2);
}

/// The line's first session, begun for no limit, ends at the limit after the load and the build: the session that
/// follows is begun at the limit, and its load is under way.
fn to_a_session_begun_at_the_limit(s: &mut S) {
    s.hands_in(100, true);
    s.hands_in(COMPACT_AT, true);
    assert_eq!(s.round().1, "load");
}

// A build that asks a call and is given its result does one turn of work, though its result runs it again: a session
// begun anew at the limit whose build does so and then reaches the limit is a loop. Fails where the run started for
// the call's result counts as a second turn, so that the usual loop of a line whose cell asks calls passes unseen.
#[test]
fn a_session_begun_at_the_limit_whose_build_asks_a_call_and_reaches_the_limit_is_a_loop() {
    let mut s = S::on_flow(at_limit(), policy("opus"), None);
    to_a_session_begun_at_the_limit(&mut s);
    s.hands_in(100, true);
    assert_eq!(s.round().1, "build");
    s.asks(200);
    let call = s.kept().records.halted.last().expect("the build's call").halt;
    s.on(Event::Done {
        halt: call,
        result: "the request".to_string(),
    });
    let (again, cell) = s.round();
    assert_eq!(cell, "build");
    assert_eq!(
        s.engineer(again, 1),
        (1, false),
        "the build goes on in the session that asked"
    );
    s.hands_in(COMPACT_AT, true);
    let looped = s.driver.looped(s.work);
    let found: Vec<(u32, usize)> = looped.iter().map(|l| (l.session, l.turns)).collect();
    assert_eq!(found, [(1, 1)]);
}

// A build given the results of its call together with a remark the owner wrote while it waited takes in new work: the
// run given the results begins a turn of its own, so a session begun anew at the limit whose build asks a call, is
// given its result with the remark and reaches the limit has done two turns and is no loop. Fails where every run
// given results goes on with the turn that asked, so that a line whose cell keeps asking calls, each run given results
// taking in what happened since, is said to go round after many turns of work.
#[test]
fn a_session_begun_at_the_limit_whose_build_is_given_its_call_results_with_a_new_remark_is_no_loop() {
    let flow = at_limit_with(
        r#"["request", "context", "remarks"]"#,
        &[("blocks/remarks.toml", "from = \"owner\"\n")],
    );
    let mut s = S::on_flow(flow, policy("opus"), None);
    to_a_session_begun_at_the_limit(&mut s);
    s.hands_in(100, true);
    assert_eq!(s.round().1, "build");
    s.asks(200);
    s.on(remark("Mind the edge."));
    let call = s.kept().records.halted.last().expect("the build's call").halt;
    s.on(Event::Done {
        halt: call,
        result: "the request".to_string(),
    });
    let (again, cell) = s.round();
    assert_eq!(cell, "build");
    assert_eq!(
        s.engineer(again, 1),
        (1, false),
        "the build goes on in the session that asked"
    );
    s.hands_in(COMPACT_AT, true);
    assert_eq!(
        s.sessions().len(),
        2,
        "the session reached the limit: {:?}",
        s.sessions()
    );
    let looped = s.driver.looped(s.work);
    assert!(looped.is_empty(), "{looped:?}");
}

// A session begun anew at the limit that does two turns of work after its load before it reaches the limit is no loop:
// the owner's new request runs the load and the build again in it. Fails where a session with room for more than one
// turn is said.
#[test]
fn a_session_begun_at_the_limit_with_two_turns_of_work_after_its_load_is_no_loop() {
    let mut s = S::on_flow(at_limit(), policy("opus"), None);
    to_a_session_begun_at_the_limit(&mut s);
    s.hands_in(100, true);
    assert_eq!(s.round().1, "build");
    s.on(Event::Wrote {
        block: "request".into(),
        by: Outsider::Person,
        content: "Greet the owner.".to_string(),
        matters: true,
        value: None,
    });
    s.hands_in(200, true);
    assert_eq!(s.round().1, "load", "the new request runs the load again");
    s.hands_in(100, true);
    assert_eq!(s.round().1, "build", "and the build");
    s.hands_in(COMPACT_AT, true);
    assert_eq!(
        s.sessions().len(),
        2,
        "the session reached the limit: {:?}",
        s.sessions()
    );
    let looped = s.driver.looped(s.work);
    assert!(looped.is_empty(), "{looped:?}");
}

// A session begun anew for another reason than the limit, here a round the run guard stopped, is no loop when it
// reaches the limit after one turn of work: only a line whose sessions begun at the limit reach it again goes round.
// Fails where a session begun for a guarded round is said.
#[test]
fn a_session_begun_for_a_guarded_round_that_reaches_the_limit_is_no_loop() {
    let mut s = S::on_flow(at_limit(), policy("opus"), None);
    to_a_session_begun_at_the_limit(&mut s);
    s.hands_in(100, true);
    assert_eq!(s.round().1, "build");
    s.fails(decide::run::Failure::Guarded, 200);
    assert_eq!(s.round().1, "load");
    s.hands_in(100, true);
    assert_eq!(s.round().1, "build", "the build's round is given again");
    s.hands_in(COMPACT_AT, true);
    let whys: Vec<Why> = s.sessions().into_iter().map(|(_, why)| why).collect();
    assert!(
        matches!(whys.as_slice(), [Why::Limit { .. }, Why::Guarded, Why::Limit { .. }]),
        "{whys:?}"
    );
    let looped = s.driver.looped(s.work);
    assert!(looped.is_empty(), "{looped:?}");
}

// The limit waits while a cell of the line is owed the results of the calls its run asked for: the cell, entered
// again for them, goes on in the session that holds what it asked, and the line begins a new session once that run has
// ended. Fails where the limit ends the session of a cell that waits on its calls.
#[test]
fn a_line_that_is_not_compacted_goes_on_in_its_session_while_a_cell_of_it_waits_for_its_calls() {
    let mut s = S::on_flow(at_limit(), policy("opus"), None);
    s.hands_in(100, true);
    s.asks(COMPACT_AT + 100);
    assert!(
        s.sessions().is_empty(),
        "the build waits on its call: {:?}",
        s.sessions()
    );
    let call = s.kept().records.halted.last().expect("the build's call").halt;
    s.on(Event::Done {
        halt: call,
        result: "the request".to_string(),
    });
    let (again, cell) = s.round();
    assert_eq!(cell, "build");
    assert_eq!(s.engineer(again, 1), (0, false), "it goes on in the session that asked");
    s.hands_in(COMPACT_AT + 200, true);
    let limit = Why::Limit {
        context: COMPACT_AT + 200,
        limit: COMPACT_AT,
    };
    assert_eq!(s.sessions(), [("engineer".to_string(), limit)]);
    assert_eq!(s.round().1, "load");
}

// A session its loading cell alone filled to the installation's number is gone on in: a new session for that size
// would run the load again, which would fill it again, without end. The next cell of the line goes on in it, and once
// that cell's run ends the line begins a new session. Fails where the load's own round ends its session.
#[test]
fn a_session_its_loading_cell_alone_filled_to_the_installations_number_is_gone_on_in() {
    let mut s = S::on_flow(at_limit(), policy("opus"), None);
    s.hands_in(COMPACT_AT + 100, true);
    assert!(s.sessions().is_empty(), "the load ended the line's last round");
    let (build, cell) = s.round();
    assert_eq!(cell, "build");
    assert_eq!(s.engineer(build, 1), (0, false));
    s.hands_in(COMPACT_AT + 150, true);
    assert_eq!(s.sessions().len(), 1);
    assert_eq!(s.round().1, "load");
    s.hands_in(COMPACT_AT + 100, true);
    assert_eq!(
        s.sessions().len(),
        1,
        "the load filled the new session alone: {:?}",
        s.sessions()
    );
    assert_eq!(runs(&s, "load"), 2);
}

// A new session for another reason is told as well: the engine opens with another model while the build waits on its
// call, the line begins a new session, and the datum says why, in the same step, so that the load runs in the new
// session before the build is given its call's result. Kept with the session, the datum is not written again as the
// engine opens once more (principle `effects-known-as-done`). Fails where only the limit writes the datum, or where an
// opening writes it twice.
#[test]
fn a_new_session_of_a_line_for_another_model_is_told_once_and_its_loading_cell_runs_in_it_first() {
    let mut s = S::on_flow(at_limit(), policy("opus"), None);
    s.hands_in(100, true);
    s.asks(100);
    reopened(&mut s, policy("sonnet"));
    s.model = "sonnet".to_string();
    let was = Why::Model {
        was: "opus".to_string(),
    };
    assert_eq!(s.sessions(), [("engineer".to_string(), was)]);
    let words = new_session("the rounds now run on another model than opus, which the session before it ran on");
    assert_eq!(session_said(&s), std::slice::from_ref(&words));
    let (load, cell) = s.round();
    assert_eq!(cell, "load");
    assert_eq!(s.engineer(load, 1), (1, true));
    reopened(&mut s, policy("sonnet"));
    assert_eq!(s.sessions().len(), 1);
    assert_eq!(session_said(&s), [words]);
}

/// What the settings put in force while the engine runs give the driver: the policy that runs every round on this model,
/// the slots of the tests' project, and the text.
fn applied(model: &str, text: &str) -> driver::Applied {
    driver::Applied {
        text: text.to_string(),
        policy: Some(policy(model)),
        slots: slots_of(SLOTS),
        children: None,
        root_level: None,
    }
}

// The settings are put in force while the engine runs, with another model: the line begins a new session as the engine
// opens with the policy does, and says why, in the same step, with no opening between. Fails where the policy is kept as
// the engine opened with it until it opens again, which keeps the session on the model that the settings no longer run.
#[test]
fn a_model_put_in_force_while_the_engine_runs_begins_a_new_session_as_one_given_as_it_opens_does() {
    let mut s = S::on_flow(at_limit(), policy("opus"), None);
    s.hands_in(100, true);
    s.asks(100);
    s.clock += 1000;
    (s.driver)
        .apply_settings(Time(s.clock), applied("sonnet", "second"))
        .expect("the settings are put in force");
    s.model = "sonnet".to_string();
    let was = Why::Model {
        was: "opus".to_string(),
    };
    assert_eq!(s.sessions(), [("engineer".to_string(), was)]);
    let words = new_session("the rounds now run on another model than opus, which the session before it ran on");
    assert_eq!(session_said(&s), [words]);
    let (load, cell) = s.round();
    assert_eq!(cell, "load");
    assert_eq!(s.engineer(load, 1), (1, true));
}

// The settings put in force are named on what the engine takes after: the moments of a work before name none, those
// after name the application, a second application the second. A moment is read by its place, never by its time, so a
// clock set back changes none. Fails where a moment names the settings the launch began with, or where the application is
// found by comparing times.
#[test]
fn what_the_engine_takes_after_settings_are_put_in_force_names_that_application() {
    let mut s = S::on_flow(at_limit(), policy("opus"), None);
    s.hands_in(100, true);
    let before = s.kept().moments.len();
    assert!(s.kept().moments.iter().all(|moment| moment.applied.is_none()));
    s.clock += 1000;
    let at = Time(s.clock);
    s.driver
        .apply_settings(at, applied("sonnet", "second"))
        .expect("the first application");
    s.hands_in(100, true);
    // The clock is set back: the next thing is taken at an earlier time than the application was kept at.
    s.clock -= 5000;
    s.driver
        .apply_settings(Time(s.clock), applied("sonnet", "third"))
        .expect("the second application");
    s.hands_in(100, true);
    let kept = s.kept();
    let applied: Vec<Option<u64>> = (kept.moments.iter()).map(|moment| moment.applied).collect();
    assert!(applied[..before].iter().all(Option::is_none), "{applied:?}");
    assert!(applied[before..].contains(&Some(1)), "{applied:?}");
    assert_eq!(applied.last(), Some(&Some(2)), "{applied:?}");
    let places: Vec<u64> = (kept.moments.iter()).map(|moment| moment.from.0).collect();
    let last = *places.last().expect("a moment");
    assert_eq!(kept.applied_of(decide::Seq(last)), Some(2));
    assert_eq!(kept.applied_of(decide::Seq(0)), None);
}

// A round the loop gave while one application of settings was in force, and that ends after another was put in force,
// reports under the application it was given under: its try and its end are read through their moments, by place, as
// the first application. What the walk adds in the step that ends it, and what is taken after, is read as the second.
// Fails where what a round's carrier reports is taken under the application in force as it is taken, which reads the
// round's try and its spend as settings it did not run under.
#[test]
fn a_round_given_before_settings_were_put_in_force_reports_after_them_under_the_application_it_was_given_under() {
    let mut s = S::on_flow(at_limit(), policy("opus"), None);
    s.clock += 1000;
    s.driver
        .apply_settings(Time(s.clock), applied("opus", "second"))
        .expect("the first application");
    let (run, _) = s.round();
    s.driver.round_given(s.work, run);
    s.clock += 1000;
    s.driver
        .apply_settings(Time(s.clock), applied("opus", "third"))
        .expect("the second application");
    s.hands_in(100, true);
    let kept = s.kept();
    let tried = kept.ran.back().find(|ran| ran.run == run).expect("the try");
    assert_eq!(
        kept.applied_of(tried.at),
        Some(1),
        "the try began under the first application"
    );
    let ended = kept
        .records
        .returned
        .back()
        .find(|r| r.run == run)
        .expect("the round's end");
    assert_eq!(kept.applied_of(ended.at), Some(1), "the end and what it spent");
    let next = kept.records.started.back().next().expect("the run the walk started");
    assert_ne!(next.run, run);
    assert_eq!(
        kept.applied_of(next.at),
        Some(2),
        "what the walk added after the round's end"
    );
    let steps: Vec<Option<u64>> = (kept.moments.iter())
        .filter(|moment| moment.from >= ended.at)
        .map(|moment| moment.applied)
        .collect();
    assert_eq!(
        steps,
        [Some(1), Some(2)],
        "the step that ends the round has a moment for each"
    );
    s.on(Event::Paused {
        by: Pauser::Person,
        why: None,
        waits_for: Vec::new(),
        batch: None,
    });
    let kept = s.kept();
    assert_eq!(
        kept.moments.last().and_then(|moment| moment.applied),
        Some(2),
        "a thing that is not a round's report is read as the application in force"
    );
}

// A round the loop gave again after the engine opened again is reported under the settings that launch read, and not
// under an application the launch before put in force: it lives no longer than its launch. Fails where the round's
// application is kept from one launch to the next, or where a round given with the launch's own settings is taken for one
// not given at all.
#[test]
fn a_round_given_again_by_a_new_launch_reports_under_that_launchs_own_settings() {
    let mut s = S::on_flow(at_limit(), policy("opus"), None);
    s.clock += 1000;
    s.driver
        .apply_settings(Time(s.clock), applied("opus", "second"))
        .expect("the application in the first launch");
    let (run, _) = s.round();
    s.driver.round_given(s.work, run);
    s.clock += 1000;
    reopened(&mut s, policy("opus"));
    let (again, _) = s.round();
    assert_eq!(again, run, "the round is given again");
    s.driver.round_given(s.work, again);
    s.clock += 1000;
    s.driver
        .apply_settings(Time(s.clock), applied("opus", "third"))
        .expect("the application in the second launch");
    s.hands_in(100, true);
    let kept = s.kept();
    let tried = kept.ran.back().find(|ran| ran.run == run).expect("the try");
    assert_eq!(kept.applied_of(tried.at), None, "the second launch's own settings");
    let next = kept.records.started.back().next().expect("the run the walk started");
    assert_eq!(
        kept.applied_of(next.at),
        Some(2),
        "what the walk added reads the application in force"
    );
}

// A driver opened again takes the settings it is given, as the engine's launch reads them, and not those an application
// kept while it ran: its slots are the ones given, what it takes after names no application, and what the earlier
// launch's applications named is still read from the moments that were kept. Fails where opening reads the applications
// kept, which would put in force settings the file no longer has.
#[test]
fn a_driver_opened_again_takes_the_settings_it_is_given_and_not_the_applications_kept() {
    let mut s = S::on_flow(at_limit(), policy("opus"), None);
    s.hands_in(100, true);
    let mut next = applied("opus", "second");
    next.slots = slots_of(5);
    s.clock += 1000;
    (s.driver)
        .apply_settings(Time(s.clock), next)
        .expect("the settings are put in force");
    assert_eq!(s.driver.slots().get(PROJECT).map(|slots| slots.slots), Some(5));
    s.hands_in(100, true);
    assert_eq!(s.kept().moments.last().and_then(|moment| moment.applied), Some(1));
    s.clock += 1000;
    reopened(&mut s, policy("opus"));
    assert_eq!(s.driver.slots().get(PROJECT).map(|slots| slots.slots), Some(SLOTS));
    s.hands_in(100, true);
    let kept = s.kept();
    assert_eq!(
        kept.moments.last().and_then(|moment| moment.applied),
        None,
        "the new launch names no application"
    );
    assert!(
        kept.moments.iter().any(|moment| moment.applied == Some(1)),
        "the application it kept is still read"
    );
}

// The works that have not ended are listed with the project, the level and the account they are pinned to, which is what
// a change of the settings is judged against; the slots of a project the settings no longer name are taken out and those
// of one that changed are set. Fails where an ended work is listed, or where a project taken out keeps its slots.
#[test]
fn the_unfinished_works_are_listed_and_a_project_the_settings_no_longer_name_loses_its_slots() {
    let mut s = S::on_flow(at_limit(), policy("opus"), None);
    let listed = s.driver.unfinished();
    let mine = listed
        .iter()
        .find(|used| used.work == s.work)
        .expect("the work is listed");
    assert_eq!(mine.project.as_deref(), Some(PROJECT));
    assert_eq!(mine.level.as_deref(), Some("1"));
    assert_eq!(mine.pin, None);
    assert_eq!(s.driver.slots().get(PROJECT).map(|slots| slots.slots), Some(SLOTS));
    s.clock += 1000;
    let mut next = applied("opus", "second");
    next.slots = slots_of(5);
    s.driver
        .apply_settings(Time(s.clock), next)
        .expect("the slots are changed");
    assert_eq!(s.driver.slots().get(PROJECT).map(|slots| slots.slots), Some(5));
    s.clock += 1000;
    let mut next = applied("opus", "third");
    next.slots = std::collections::BTreeMap::new();
    s.driver
        .apply_settings(Time(s.clock), next)
        .expect("the project is no longer named");
    assert!(
        s.driver.slots().is_empty(),
        "{:?}",
        s.driver.slots().keys().collect::<Vec<_>>()
    );
}

// A round the service's safety check flagged pauses the work, and its line begins a new session as the round is
// recorded, which the datum tells of: once the work is let on the load runs in it before the build's round is given
// again, and the session holding the message refused is not written to again. Fails where the refusal begins no
// session, where the datum says nothing of it, or where the work is let on only by cancelling it.
#[test]
fn a_new_session_of_a_line_after_a_flagged_round_is_told_and_the_let_on_work_runs_its_loading_cell_in_it_first() {
    let mut s = S::on_flow(at_limit(), policy("opus"), None);
    s.hands_in(100, true);
    let (build, _) = s.round();
    s.fails(decide::run::Failure::Flagged, 100);
    assert!(decide::paused(&s.kept().records), "the first refusal pauses the work");
    assert_eq!(s.sessions(), [("engineer".to_string(), Why::Flagged)]);
    let words = new_session("the model service did not complete the last round, and it is tried again in this session");
    assert_eq!(session_said(&s), [words]);
    let work = s.work;
    let is_round = |todo: &Todo| todo.work == work && matches!(todo.effect, Effect::Round { .. });
    assert!(
        !s.driver.pending().iter().any(is_round),
        "no round is given while the work is paused"
    );
    s.on(Event::Resumed);
    assert_eq!(
        s.round().1,
        "load",
        "let on, the line's loading cell runs in the new session first"
    );
    s.hands_in(100, true);
    assert_eq!(s.round().0, build, "the build's round is given again");
    assert_eq!(s.sessions().len(), 1, "no second session is begun for the same round");
}

// A work a safety refusal paused, whose owner then takes an account of the other program, begins no session beside the
// one its line began as the refusal was recorded: that session has no round, so it was begun on nothing, and a change of
// program asks for no other. Fails where a session for the other program follows the flagged round's, so that the one
// session is begun twice.
#[test]
fn a_flagged_round_whose_work_then_runs_with_the_other_program_has_the_one_session_its_refusal_began() {
    let mut s = S::on_flow(at_limit(), policy("opus"), None);
    s.hands_in(100, true);
    s.fails(decide::run::Failure::Flagged, 100);
    assert_eq!(s.sessions(), [("engineer".to_string(), Why::Flagged)]);
    let now = Time(s.clock);
    (s.driver.add_account(now, "other-key", "codex")).expect("the account is added");
    s.driver.take_account(now, "other-key").expect("the account is taken");
    reopened(&mut s, policy("opus"));
    s.on(Event::Resumed);
    assert_eq!(s.round().1, "load", "the new session's loading cell runs first");
    assert_eq!(s.sessions(), [("engineer".to_string(), Why::Flagged)]);
}

// A round the run guard stopped is tried again in a new session, which the datum tells of, so that the
// load runs in it before the build's round is given again. Fails where a failed round's new session writes nothing.
#[test]
fn a_new_session_of_a_line_after_a_guarded_round_is_told_and_its_loading_cell_runs_in_it_first() {
    let mut s = S::on_flow(at_limit(), policy("opus"), None);
    s.hands_in(100, true);
    let (build, _) = s.round();
    s.fails(decide::run::Failure::Guarded, 100);
    assert_eq!(s.sessions(), [("engineer".to_string(), Why::Guarded)]);
    let words = new_session(
        "the last round was stopped as its context grew past what earlier rounds explain, and is tried again in this session",
    );
    assert_eq!(session_said(&s), [words]);
    assert_eq!(s.round().1, "load");
    s.hands_in(100, true);
    assert_eq!(s.round().0, build, "the build's round is given again");
}

// A session the agents' program began again under its id, as it had lost it, and one it compacted, within a round,
// write no `session`: the round that found its session lost is given everything from the top, and a compacted session
// holds a summary of what it read. Fails where the program's own sessions write the datum.
#[test]
fn a_session_the_program_began_again_or_compacted_within_a_round_is_not_told() {
    let mut s = S::on_flow(at_limit(), policy("opus"), None);
    s.hands_in(100, true);
    s.began();
    for why in [Why::Lost, Why::Compacted] {
        s.on(Event::Anew {
            line: "engineer".to_string(),
            why,
        });
    }
    s.hands_in(100, true);
    assert_eq!(s.sessions().len(), 2);
    assert!(session_said(&s).is_empty(), "{:?}", session_said(&s));
    assert_eq!(s.round().1, "review");
}

// A new session of a line runs no cell: the work goes on at the cell whose turn it is, which begins the new session,
// and the line's earlier cells do not run again (design document `data-and-context`, 7, 25). Runs in memory in
// milliseconds; the one test that a new session asked of each line runs again none of its cells.
#[test]
fn a_new_session_of_a_line_runs_no_cell_and_the_work_goes_on_where_it_stood() {
    let mut s = S::on_flow(two_lines(), policy("opus"), None);
    let asked = |line: &str| Event::Anew {
        line: line.to_string(),
        why: Why::Owner,
    };
    s.hands_in(100, true);
    assert_eq!(s.round().1, "build");
    // The owner asks the engineer's line for a new session while the build's round is under way: the line begins one,
    // and the work goes on to the review's line.
    s.began();
    s.on(asked("engineer"));
    s.hands_in(100, true);
    assert!(matches!(s.sessions().last(), Some((line, Why::Owner)) if line == "engineer"));
    assert_eq!(s.round().1, "look");
    s.hands_in(100, true);
    assert_eq!(s.round().1, "review");
    // The owner asks the review's line while its round is under way: it begins one, and the round that follows goes on
    // to the merge.
    s.began();
    s.on(asked("review"));
    s.hands_in(100, true);
    assert!(matches!(s.sessions().last(), Some((line, Why::Owner)) if line == "review"));
    assert_eq!(s.round().1, "merge");
    assert_eq!((runs(&s, "load"), runs(&s, "look"), runs(&s, "build")), (1, 1, 1));
}

#[test]
fn a_run_waiting_on_a_tools_result_as_its_line_begins_a_new_session_begins_it_once_entered_again() {
    let mut s = S::new();
    s.hands_in(100, true);
    let (build, _) = s.round();
    s.asks(100);
    // The engine opens again with another model while the build waits on its tool's result.
    reopened(&mut s, policy("sonnet"));
    s.model = "sonnet".to_string();
    assert!(matches!(s.sessions().last(), Some((line, Why::Model { .. })) if line == "engineer"));
    let call = s.kept().records.halted.last().expect("the build's call").halt;
    s.on(Event::Done {
        halt: call,
        result: "the request".to_string(),
    });
    // Entered again for the result, the build begins the new session, which never saw the run that asked, and no
    // cell ran before it.
    let (again, cell) = s.round();
    assert_eq!(cell, "build");
    assert_ne!(again, build);
    assert_eq!(s.engineer(again, 1), (1, true));
    assert_eq!(runs(&s, "load"), 1);
}

// A run waiting on a tool's result as what a new session of its line would begin with comes to differ from what its
// session began with, as after a flow installed while it waits, does not hold the new session back: as for another
// model, the line begins it at once as the engine opens, and the run, entered again for the result, begins the new
// session. Runs in memory in milliseconds; the one test that this reason takes the timing of a change of model.
#[test]
fn a_run_waiting_on_a_tools_result_as_its_session_comes_to_differ_begins_the_new_session_once_entered_again() {
    let mut s = S::new();
    s.hands_in(100, true);
    let (build, _) = s.round();
    s.asks(250);
    reopened(&mut s, kept_against(|line, session| line == "engineer" && session == 0));
    let why = Why::Changed { context: Some(250) };
    assert_eq!(s.sessions().last(), Some(&("engineer".to_string(), why)));
    let call = s.kept().records.halted.last().expect("the build's call").halt;
    s.on(Event::Done {
        halt: call,
        result: "the request".to_string(),
    });
    let (again, cell) = s.round();
    assert_eq!(cell, "build");
    assert_ne!(again, build);
    assert_eq!(s.engineer(again, 1), (1, true));
    assert_eq!(s.sessions().len(), 1);
}

#[test]
fn a_guarded_round_of_a_store_kept_before_sessions_were_recorded_has_its_line_begin_a_new_session_as_it_opens() {
    let mut s = S::new();
    s.hands_in(100, true);
    s.hands_in(100, true);
    let (review, cell) = s.round();
    assert_eq!(cell, "review");
    s.began();
    let spent = Spent {
        took: Took {
            uncached_tokens: 10,
            ..Took::NOTHING
        },
        context_tokens: Some(100),
        ..Spent::NOTHING
    };
    s.on(Event::Failed {
        run: review,
        why: "the run guard stopped the round".to_string(),
        failure: decide::run::Failure::Guarded,
        resets: None,
        hindrance: None,
        spent,
    });
    assert_eq!(s.sessions(), [("review".to_string(), Why::Guarded)]);
    // The review is tried again in the new session, and waits there on a tool's result.
    assert_eq!(s.round().0, review);
    s.asks(100);
    let reopen = |s: &mut S| {
        reopened(s, policy("opus"));
    };
    reopen(&mut s);
    assert_eq!(
        s.sessions().len(),
        1,
        "a guarded round a recorded session follows begins no other"
    );
    // As a store kept before sessions were recorded holds it: the session the review went on in after its guarded
    // round was counted from the failures alone, and neither it nor what the rounds ran on is recorded.
    let db = rusqlite::Connection::open(&s.db.path).unwrap();
    db.execute_batch("DELETE FROM sessions; DELETE FROM ran;").unwrap();
    drop(db);
    reopen(&mut s);
    assert_eq!(s.sessions(), [("review".to_string(), Why::Guarded)]);
    let call = s.kept().records.halted.last().expect("the review's call").halt;
    s.on(Event::Done {
        halt: call,
        result: "the code".to_string(),
    });
    // The review, entered again for the result, does not go on in the session its round was guarded in: it begins
    // the new one.
    let again = s.round().0;
    assert_ne!(again, review);
    let line = |r: RunId, _: usize| r == review || r == again;
    assert_eq!(of_round(s.kept(), "review", line, again, 1), (1, true));
}

// A round the service's safety check flagged, in a store kept before the line's session for it was recorded, or one the
// engine held while a flagged round stopped the work for good, has its line begin a new session as the store opens, as
// a round the run guard stopped does: the flagged round is read from the failures alone. Fails where the flagged round
// begins no session as the store opens, so that the work let on runs in the session that held the refused message.
#[test]
fn a_flagged_round_of_a_store_kept_before_sessions_were_recorded_has_its_line_begin_a_new_session_as_it_opens() {
    let mut s = S::new();
    s.hands_in(100, true);
    s.hands_in(100, true);
    let (review, cell) = s.round();
    assert_eq!(cell, "review");
    s.began();
    let spent = Spent {
        took: Took {
            uncached_tokens: 10,
            ..Took::NOTHING
        },
        context_tokens: Some(100),
        ..Spent::NOTHING
    };
    s.on(Event::Failed {
        run: review,
        why: "the service's safety check flagged the round".to_string(),
        failure: decide::run::Failure::Flagged,
        resets: None,
        hindrance: None,
        spent,
    });
    assert_eq!(s.sessions(), [("review".to_string(), Why::Flagged)]);
    // The work is let on, the review is tried again in the new session, and waits there on a tool's result.
    s.on(Event::Resumed);
    assert_eq!(s.round().0, review);
    s.asks(100);
    let reopen = |s: &mut S| {
        reopened(s, policy("opus"));
    };
    reopen(&mut s);
    assert_eq!(
        s.sessions().len(),
        1,
        "a flagged round a recorded session follows begins no other"
    );
    // As a store kept before sessions were recorded holds it: the session the review went on in after its flagged
    // round was counted from the failures alone, and neither it nor what the rounds ran on is recorded.
    let db = rusqlite::Connection::open(&s.db.path).unwrap();
    db.execute_batch("DELETE FROM sessions; DELETE FROM ran;").unwrap();
    drop(db);
    reopen(&mut s);
    assert_eq!(s.sessions(), [("review".to_string(), Why::Flagged)]);
    let call = s.kept().records.halted.last().expect("the review's call").halt;
    s.on(Event::Done {
        halt: call,
        result: "the code".to_string(),
    });
    // The review, entered again for the result, does not go on in the session its round was flagged in: it begins
    // the new one.
    let again = s.round().0;
    assert_ne!(again, review);
    let line = |r: RunId, _: usize| r == review || r == again;
    assert_eq!(of_round(s.kept(), "review", line, again, 1), (1, true));
}

// A round the Codex program's safety check refused, which an earlier release kept as an unclassified error whose words
// carry the refusal, has its line begin a new session as a flagged round does, as it is recorded and as the store
// opens, so that the work let on does not send the refused message again in the session that holds it. Fails where
// the unclassified error begins no session.
#[test]
fn a_codex_refusal_an_earlier_release_kept_as_an_unclassified_error_has_its_line_begin_a_new_session() {
    let mut s = S::new();
    s.hands_in(100, true);
    s.hands_in(100, true);
    let (review, cell) = s.round();
    assert_eq!(cell, "review");
    s.began();
    let spent = Spent {
        took: Took {
            uncached_tokens: 10,
            ..Took::NOTHING
        },
        context_tokens: Some(100),
        ..Spent::NOTHING
    };
    s.on(Event::Failed {
        run: review,
        why: format!(
            "codex exited with code 1: The command line's result is an error: {}",
            decide::run::CODEX_SAFETY_REFUSAL
        ),
        failure: decide::run::Failure::Other,
        resets: None,
        hindrance: None,
        spent,
    });
    assert_eq!(s.sessions(), [("review".to_string(), Why::Flagged)]);
    let db = rusqlite::Connection::open(&s.db.path).unwrap();
    db.execute_batch("DELETE FROM sessions; DELETE FROM ran;").unwrap();
    drop(db);
    reopened(&mut s, policy("opus"));
    assert_eq!(s.sessions(), [("review".to_string(), Why::Flagged)]);
}

#[test]
fn a_round_under_way_as_a_store_kept_before_sessions_were_recorded_opens_goes_on_in_the_session_it_began_in() {
    let mut s = S::new();
    s.hands_in(100, true);
    s.hands_in(100, true);
    let (review, _) = s.round();
    s.began();
    let spent = Spent {
        took: Took {
            uncached_tokens: 10,
            ..Took::NOTHING
        },
        context_tokens: Some(100),
        ..Spent::NOTHING
    };
    s.on(Event::Failed {
        run: review,
        why: "the run guard stopped the round".to_string(),
        failure: decide::run::Failure::Guarded,
        resets: None,
        hindrance: None,
        spent,
    });
    // The review is tried again in the session that followed its guard stop, asks for a tool there, and its next round has
    // begun and not ended as the engine stops.
    s.asks(100);
    let call = s.kept().records.halted.last().expect("the review's call").halt;
    s.on(Event::Done {
        halt: call,
        result: "the code".to_string(),
    });
    let again = s.round().0;
    assert_ne!(again, review);
    // As a store kept before sessions were recorded holds it, and the engine opens on it. (Its round's try is not
    // recorded here: the record would be the work's last entry, and deleting it would give the opening's moment the
    // place of the moment that record was taken at, which no store holds.)
    let db = rusqlite::Connection::open(&s.db.path).unwrap();
    db.execute_batch("DELETE FROM sessions; DELETE FROM ran;").unwrap();
    drop(db);
    let todos = reopened(&mut s, policy("opus"));
    let given = todos
        .iter()
        .any(|todo| matches!(&todo.effect, Effect::Round { run, number: 1, .. } if *run == again));
    assert!(given, "the round under way is given again: {todos:?}");
    assert_eq!(s.sessions(), [("review".to_string(), Why::Guarded)]);
    // Given again, it goes on in the session it began in, as every round does: the session its line began as the engine
    // opened is the next round's.
    let line = |r: RunId, _: usize| r == review || r == again;
    assert_eq!(of_round(s.kept(), "review", line, again, 1), (0, false));
}

#[test]
fn a_line_whose_rounds_now_run_on_another_model_begins_a_new_session_as_the_engine_opens() {
    let mut s = S::new();
    s.hands_in(100, true);
    let (build, _) = s.round();
    s.asks(100);
    let todos = reopened(&mut s, policy("sonnet"));
    let was = Why::Model {
        was: "opus".to_string(),
    };
    assert_eq!(s.sessions().last(), Some(&("engineer".to_string(), was)));
    let rounds = todos.iter().any(|todo| matches!(&todo.effect, Effect::Round { .. }));
    assert!(!rounds, "a new session runs no cell while the build waits: {todos:?}");
    let call = s.kept().records.halted.last().expect("the build's call").halt;
    s.on(Event::Done {
        halt: call,
        result: "the request".to_string(),
    });
    // The build's round runs on the new model, and nothing more begins anew.
    let (again, cell) = s.round();
    assert_eq!(cell, "build");
    assert_ne!(again, build);
    s.model = "sonnet".to_string();
    s.hands_in(100, true);
    assert_eq!(s.sessions().len(), 1);
}

// A line whose session's rounds ran with another agents' program than the one the rounds run with now begins a new
// session for that reason as the engine opens, though its model is the same: no program goes on in a session another
// made. That session is kept warm by none, before the new one is recorded and after, so no ping of it is given. Fails
// where the program the session's tries recorded is not looked at, as the model alone is the same. Milliseconds, in
// memory.
#[test]
fn a_line_whose_session_another_program_made_begins_a_new_session_and_that_session_gets_no_ping() {
    let (mut s, at) = waiting(warm("opus"));
    assert_eq!(
        s.driver.wake().map(|wake| wake.at.0),
        Some(at),
        "kept warm by its own program"
    );
    let other = || Policy {
        program: Some("codex".to_string()),
        ..warm("opus")
    };
    assert!(kept_warm_on(&s, &other()).is_empty(), "kept warm by another program");
    // The owner takes an account added for the other program: the engine opens on it, and runs with that program.
    let now = Time(s.clock);
    (s.driver.add_account(now, "other-key", "codex")).expect("the account is added");
    s.driver.take_account(now, "other-key").expect("the account is taken");
    let todos = reopened(&mut s, warm("opus"));
    let was = Why::Program {
        was: "claude".to_string(),
    };
    assert_eq!(s.sessions(), [("engineer".to_string(), was)]);
    assert!(pings(&s, &todos).is_empty(), "{todos:?}");
    assert!(kept_warm_on(&s, &other()).is_empty());
    let todos = s.driver.tick(Time(at), None, None).unwrap();
    assert!(pings(&s, &todos).is_empty(), "{todos:?}");
}

// A session is kept warm as the program its item runs with says, the account an item is pinned to deciding it, and not
// as the program the installation names: where the item's program keeps a cache the session is kept warm though the
// program in use keeps none, and where it keeps none the session is not, though the program in use keeps one. Fails
// where the policy of keeping warm is the program in use's alone. Milliseconds, in memory.
#[test]
fn a_session_is_kept_warm_as_the_program_its_item_runs_with_says_and_not_the_one_in_use() {
    let (s, _) = waiting(warm("opus"));
    let held = s.driver.work(s.work).expect("the work");
    let pinned = |program: &str| {
        let mut item = held.item.clone();
        item.account = Some(store::Pin {
            account: "pinned".to_string(),
            program: program.to_string(),
        });
        item
    };
    // The work's rounds read whole, as whoever reads one work beside the driver reads them; no price is learned, and
    // the work has spent nothing that a budget would hold.
    let tally = driver::history::Tally::of_installed(held.flow, held.work);
    let learned = driver::prices::Learned::default();
    let kept = |policy: &Policy, item: &store::Item| {
        driver::warm::of_records(held.flow, s.work, (held.work, &tally, &learned), item, policy, 0.0).len()
    };
    let in_use_keeps_none = Policy {
        program: Some("other".to_string()),
        warm: [("claude".to_string(), hour())].into(),
        ..policy("opus")
    };
    assert_eq!(
        kept(&in_use_keeps_none, &pinned("claude")),
        1,
        "its item runs with the program that keeps a cache"
    );
    let in_use_keeps_one = Policy {
        program: Some("other".to_string()),
        warm: [("other".to_string(), hour())].into(),
        ..policy("opus")
    };
    assert_eq!(
        kept(&in_use_keeps_one, &pinned("claude")),
        0,
        "its item runs with a program that keeps none"
    );
}

/// The policy where every round runs on one model, whose carriers say, each time they are asked of a line and of the
/// session of it the line's next round runs in, what `changed` says: whether a new session of the line would begin with
/// another system prompt or form of return than that session began with.
fn kept_against(changed: impl Fn(&str, u32) -> bool + Send + 'static) -> Policy {
    Policy {
        changed: Some(Box::new(move |_, _, _, cell, session| {
            changed(cell.line.as_deref().unwrap_or_default(), session)
        })),
        ..policy("opus")
    }
}

// What a new session of the engineer's line would begin with comes to differ from what its session began with while a
// round of the line is under way, as a change of the project's files in the worktree makes it: the line begins a new
// session at once, recorded with the context of the session it leaves as its latest round that ended told it; the round
// under way goes on in the session it began in, no cell runs for the new session, and the new session, begun with what
// a new one begins with, begins no other. Runs in memory in milliseconds; the one test of the record of this reason.
#[test]
fn a_line_whose_session_began_otherwise_than_a_new_one_would_now_begins_one_recorded_with_the_context_it_left() {
    let changed = Arc::new(AtomicBool::new(false));
    let since = changed.clone();
    let policy = kept_against(move |line, session| line == "engineer" && session == 0 && since.load(SeqCst));
    let mut s = S::with(policy, None);
    s.hands_in(1234, true);
    let (build, cell) = s.round();
    assert_eq!(cell, "build");
    assert!(s.sessions().is_empty(), "nothing changed yet: {:?}", s.sessions());
    changed.store(true, SeqCst);
    s.began();
    let why = Why::Changed { context: Some(1234) };
    assert_eq!(s.sessions(), [("engineer".to_string(), why)]);
    assert_eq!(
        s.engineer(build, 1),
        (0, false),
        "the round under way goes on in its session"
    );
    s.hands_in(100, true);
    assert_eq!(s.round().1, "review", "no cell runs for the new session");
    assert_eq!(s.sessions().len(), 1, "the new session begins no other");
    assert_eq!((runs(&s, "load"), runs(&s, "build")), (1, 1));
}

// The carrier takes main in after the round has begun, which changes what a new session of the line would begin with, and
// the driver records the new session before the round's first try is recorded. The round goes on in the session it began
// in, as its carrier decided from the work as kept then, and the records say the same; the line's next round begins the
// new session. Runs in memory in milliseconds; the one test of a new session recorded between a round's beginning and its
// first try, which no other test records in that order.
#[test]
fn a_session_begun_while_a_round_takes_main_in_is_the_next_rounds() {
    let changed = Arc::new(AtomicBool::new(false));
    let since = changed.clone();
    let policy = kept_against(move |line, session| line == "engineer" && session == 0 && since.load(SeqCst));
    let mut s = S::with(policy, None);
    s.hands_in(1234, true);
    let (build, cell) = s.round();
    assert_eq!(cell, "build");
    // What the carrier is given as the round is handed out.
    let handed = s.kept().clone();
    changed.store(true, SeqCst);
    s.on(Event::WroteForRound {
        run: build,
        block: "tree".into(),
        content: "c1 t1".to_string(),
    });
    assert!(
        matches!(s.sessions().as_slice(), [(line, Why::Changed { .. })] if line == "engineer"),
        "{:?}",
        s.sessions()
    );
    // The round's first try is recorded after the new session, and the round asks for a tool.
    s.asks(100);
    assert_eq!(
        s.engineer(build, 1),
        (0, false),
        "the round went on in the session it began in"
    );
    assert_eq!(
        engineer_in(&handed, build, 1),
        s.engineer(build, 1),
        "the records say what the carrier decided as the round began"
    );
    // The build, entered again for the tool's result, begins the new session.
    let call = s.kept().records.halted.last().expect("the build's call").halt;
    s.on(Event::Done {
        halt: call,
        result: "the request".to_string(),
    });
    let (again, cell) = s.round();
    assert_eq!(cell, "build");
    assert_eq!(s.engineer(again, 1), (1, true));
    assert_eq!(s.sessions().len(), 1, "the new session begins no other");
}

#[test]
fn an_architects_session_request_takes_effect_after_the_round_under_way() {
    let policy = kept_against(|_, _| false);
    let mut s = S::with(policy, None);
    s.hands_in(1234, true);
    let (build, cell) = s.round();
    assert_eq!(cell, "build");
    s.on(Event::Anew {
        line: "engineer".into(),
        why: Why::Architect,
    });
    s.asks(100);
    assert_eq!(s.engineer(build, 1), (0, false));
    let call = s.kept().records.halted.last().expect("the build's call").halt;
    s.on(Event::Done {
        halt: call,
        result: "the request".into(),
    });
    let (again, cell) = s.round();
    assert_eq!(cell, "build");
    assert_eq!(s.engineer(again, 1), (1, true));
    assert_eq!(s.sessions(), [("engineer".into(), Why::Architect)]);
}

#[test]
fn an_interrupting_session_notice_is_written_once_after_the_current_round_returns() {
    let datum = format!(
        "interrupts = true\n{}",
        include_str!("../../../../../flow/data/session.toml")
    );
    let flow = at_limit_with(
        r#"["request", "context", "session"]"#,
        &[("../data/session.toml", &datum)],
    );
    let mut s = S::on_flow(flow, policy("opus"), None);
    s.hands_in(100, true);
    let (build, cell) = s.round();
    assert_eq!(cell, "build");
    s.on(Event::Anew {
        line: "engineer".into(),
        why: Why::Architect,
    });
    assert_eq!(s.sessions(), [("engineer".into(), Why::Architect)]);
    assert!(session_said(&s).is_empty());
    assert_eq!(s.round().0, build);
    assert_eq!(s.engineer(build, 1), (0, false));
    assert!(s.kept().records.hurried.is_empty());

    s.hands_in(125, true);
    let words = new_session("the project architect requested a new session");
    assert_eq!(session_said(&s).as_slice(), std::slice::from_ref(&words));
    let (load, cell) = s.round();
    assert_eq!(cell, "load");
    assert_eq!(s.engineer(load, 1), (1, true));
    s.hands_in(100, true);
    assert_eq!(session_said(&s), [words]);
}

// A round guarded after its line began a new session while the round took main in ran in the session it began in, which
// that new session ended already, so the guard stop begins no other: the round is tried again in the one session recorded, which
// holds nothing of it. Runs in memory in milliseconds; the one test of a round that fails after a session was recorded
// between its beginning and its first try, where the guard stop's session would otherwise be counted from the first try.
#[test]
fn a_guarded_round_whose_line_began_a_new_session_as_it_took_main_in_is_tried_again_in_that_session() {
    let changed = Arc::new(AtomicBool::new(false));
    let since = changed.clone();
    let policy = kept_against(move |line, session| line == "engineer" && session == 0 && since.load(SeqCst));
    let mut s = S::with(policy, None);
    s.hands_in(1234, true);
    let (build, cell) = s.round();
    assert_eq!(cell, "build");
    changed.store(true, SeqCst);
    s.on(Event::WroteForRound {
        run: build,
        block: "tree".into(),
        content: "c1 t1".to_string(),
    });
    s.began();
    let spent = Spent {
        took: Took {
            uncached_tokens: 10,
            ..Took::NOTHING
        },
        context_tokens: Some(100),
        ..Spent::NOTHING
    };
    s.on(Event::Failed {
        run: build,
        why: "the run guard stopped the round".to_string(),
        failure: decide::run::Failure::Guarded,
        resets: None,
        hindrance: None,
        spent,
    });
    assert!(
        matches!(s.sessions().as_slice(), [(line, Why::Changed { .. })] if line == "engineer"),
        "the guard stop begins no session beside the one recorded as main was taken in: {:?}",
        s.sessions()
    );
    // The round is given again, as its run's next, and begins that session.
    assert_eq!(s.round().0, build);
    let next = s.kept().records.rounds.iter().filter(|r| r.run == build).count();
    assert_eq!(next, 2);
    assert_eq!(s.engineer(build, 1), (0, false));
    assert_eq!(s.engineer(build, 2), (1, true));
}

// A line whose session began with what a new one would begin with now goes on in it: the carriers are asked of each
// line, of the session its next round runs in, and say no. Runs in memory in milliseconds; beside the test of a session
// that began otherwise, it shows that the new session comes from the carriers' answer, and not from their being asked.
#[test]
fn a_line_whose_session_began_with_what_a_new_one_would_begin_with_now_goes_on_in_it() {
    let asked: Arc<Mutex<Vec<(String, u32)>>> = Arc::default();
    let record = asked.clone();
    let policy = kept_against(move |line, session| {
        record.lock().expect("the asks").push((line.to_string(), session));
        false
    });
    let mut s = S::with(policy, None);
    // What the earlier work of the harness was asked is left out: only this work's rounds are looked at.
    asked.lock().expect("the asks").clear();
    s.hands_in(100, true);
    s.hands_in(100, true);
    assert_eq!(s.round().1, "review");
    assert!(s.sessions().is_empty(), "{:?}", s.sessions());
    let asked = asked.lock().expect("the asks");
    for line in ["engineer", "review"] {
        assert!(asked.contains(&(line.to_string(), 0)), "{line}: {asked:?}");
    }
}

// A line goes on in its session under another account: the session lives in the one directory of the agents' program,
// and the service takes a session made under another account. Taken while a round waits, as the engine opens, and once
// the line goes on, the account begins no session.
#[test]
fn a_line_goes_on_in_its_session_after_another_account_is_taken() {
    let mut s = S::new();
    s.hands_in(100, true);
    s.asks(100);
    // The session was begun under no account; the owner adds an account and takes it while the build waits on
    // its tool's result.
    let now = Time(s.clock);
    s.driver
        .add_account(now, "second", "claude")
        .expect("the account is added");
    s.driver.take_account(now, "second").expect("the account is taken");
    s.account = Some("second".to_string());
    assert!(s.sessions().is_empty(), "{:?}", s.sessions());
    // Opened again, the engine holds the account in use, and begins no session for it.
    reopened(&mut s, policy("opus"));
    assert_eq!(s.driver.accounts().in_use(), Some("second"));
    assert!(s.sessions().is_empty(), "{:?}", s.sessions());
    let call = s.kept().records.halted.last().expect("the build's call").halt;
    s.on(Event::Done {
        halt: call,
        result: "the request".to_string(),
    });
    let (again, cell) = s.round();
    assert_eq!(cell, "build", "the build goes on, not the load");
    s.began();
    assert!(s.sessions().is_empty(), "{:?}", s.sessions());
    assert_eq!(s.engineer(again, 1), (0, false), "in the session its load began");
    assert_eq!(runs(&s, "load"), 1);
}

// A session is pinged only where its last call ran under the account in use, a ping running under that account; one
// whose last call ran under another waits unpinged, and is pinged again once its account is taken back.
#[test]
fn a_session_is_kept_warm_only_while_its_last_call_ran_under_the_account_in_use() {
    let mut s = S::with(warm("opus"), Some("first"));
    let now = Time(s.clock);
    for name in ["first", "second"] {
        s.driver.add_account(now, name, "claude").expect("the account is added");
    }
    s.driver.take_account(now, "first").expect("taken");
    s.hands_in(100, true);
    s.asks(100);
    assert_eq!(kept_warm(&s).len(), 1, "its last call ran under the account in use");
    s.clock += 1000;
    s.driver.take_account(Time(s.clock), "second").expect("taken");
    assert!(kept_warm(&s).is_empty(), "its last call ran under another account");
    let todos = s
        .driver
        .tick(Time(s.clock + 3_300_000), None, None)
        .expect("the driver takes the time");
    assert!(pings(&s, &todos).is_empty(), "{todos:?}");
    s.clock += 1000;
    s.driver.take_account(Time(s.clock), "first").expect("taken back");
    assert_eq!(kept_warm(&s).len(), 1, "taken back, its session is kept warm again");
}

// With no account in use, no session is pinged, a ping having no account to run under, and no ping wakes the driver;
// a session whose last call ran under an account not in use is not pinged either, until the owner takes that account.
// Milliseconds, nothing run: the one test that a ping is never handed out to fail for want of an account.
#[test]
fn no_session_is_kept_warm_while_no_account_is_in_use() {
    let mut s = S::opened(flow(), warm("opus"), None, false);
    assert_eq!(s.driver.accounts().in_use(), None);
    s.hands_in(100, true);
    s.asks(100);
    assert!(
        kept_warm(&s).is_empty(),
        "its last call ran under no account, and none is in use"
    );
    let todos = s
        .driver
        .tick(Time(s.clock + 3_300_000), None, None)
        .expect("the driver takes the time");
    assert!(pings(&s, &todos).is_empty(), "{todos:?}");
    assert_eq!(s.driver.wake(), None, "no ping wakes the driver");
    let mut s = S::with(warm("opus"), Some(ACCOUNT));
    s.hands_in(100, true);
    s.asks(100);
    assert!(
        kept_warm(&s).is_empty(),
        "its last call ran under an account not in use"
    );
    let now = Time(s.clock);
    s.driver
        .add_account(now, ACCOUNT, "claude")
        .expect("the account is added");
    s.driver.take_account(now, ACCOUNT).expect("the account is taken");
    assert_eq!(kept_warm(&s).len(), 1, "taken, its session is kept warm");
}

/// The version of the tree a carrier says the work's branch has now.
fn tree_is(content: &str) -> Event {
    Event::Wrote {
        block: "tree".into(),
        by: Outsider::Outside,
        content: content.to_string(),
        matters: true,
        value: None,
    }
}

/// The agents' program compacted the line's session while a round of it was under way.
fn compacted() -> Event {
    Event::Anew {
        line: "engineer".to_string(),
        why: Why::Compacted,
    }
}

/// How many runs of the cell the work has started.
fn runs(s: &S, cell: &str) -> usize {
    (s.kept().records.started.iter())
        .filter(|started| started.cell.as_str() == cell)
        .count()
}

/// Ends each round of the work, but the merge's, as the agents do, each handing in what matters. Each event is taken
/// as the round of its number, counting from none, is under way.
fn through(s: &mut S, events: &[(usize, Event)]) {
    let mut round = 0;
    loop {
        let (_, cell) = s.round();
        if cell == "merge" {
            return;
        }
        for (at, event) in events {
            if *at == round {
                s.on(event.clone());
            }
        }
        s.hands_in(100, true);
        round += 1;
        assert!(round < 20, "the work does not come to its merge");
    }
}

#[test]
fn a_compaction_within_a_round_is_recorded_and_the_session_goes_on_under_its_id() {
    let mut s = S::new();
    s.hands_in(100, true);
    let (build, cell) = s.round();
    assert_eq!(cell, "build");
    s.on(compacted());
    assert_eq!(s.sessions(), [("engineer".to_string(), Why::Compacted)]);
    assert_eq!(
        s.engineer(build, 1),
        (0, false),
        "the round goes on in the session it began in, under its id"
    );
    // When the round ends, the work goes on: the compaction runs no cell.
    s.hands_in(100, true);
    let (_, cell) = s.round();
    assert_eq!(cell, "review");
    assert_eq!((runs(&s, "load"), runs(&s, "build")), (1, 1));
}

#[test]
fn a_compaction_at_any_step_runs_no_cell() {
    for round in 0..4 {
        let mut s = S::new();
        through(&mut s, &[(round, compacted())]);
        let at = format!("a compaction as round {round} was under way");
        assert_eq!(runs(&s, "load"), 1, "{at}");
        assert_eq!(runs(&s, "build"), 1, "{at}");
        assert_eq!(runs(&s, "review"), 1, "{at}");
    }
}

#[test]
fn a_new_version_of_the_tree_at_any_step_runs_no_cell() {
    for round in 0..3 {
        let mut s = S::new();
        through(&mut s, &[(round, tree_is("c1 t1"))]);
        let at = format!("a new tree as round {round} was under way");
        assert_eq!(runs(&s, "load"), 1, "{at}");
        assert_eq!(runs(&s, "build"), 1, "{at}");
        assert_eq!(runs(&s, "review"), 1, "{at}");
        assert_eq!(
            s.kept()
                .records
                .written
                .iter()
                .filter(|w| w.block.as_str() == "tree")
                .count(),
            1
        );
    }
}

#[test]
fn a_session_compacted_and_a_tree_changed_at_two_steps_run_no_cell() {
    for first in 0..4 {
        for second in 0..4 {
            let mut s = S::new();
            let events = [(first, compacted()), (second, tree_is("c1 t1"))];
            through(&mut s, &events);
            let at = format!("a compaction as round {first}, a new tree as round {second}");
            assert_eq!(runs(&s, "load"), 1, "{at}");
            assert_eq!(runs(&s, "build"), 1, "{at}");
            assert_eq!(runs(&s, "review"), 1, "{at}");
        }
    }
}

#[test]
fn a_version_written_for_the_round_is_put_into_it_and_runs_no_cell() {
    let mut s = S::new();
    s.hands_in(100, true);
    let (build, cell) = s.round();
    assert_eq!(cell, "build");
    // The branch took main in as the run started: the tree is the merge's, and the round is told of it.
    s.on(Event::WroteForRound {
        run: build,
        block: "tree".into(),
        content: "c1 t1".to_string(),
    });
    let kept = s.kept();
    let version = (kept.records.written.iter().rev())
        .find(|w| w.block.as_str() == "tree")
        .expect("the version is written")
        .at;
    let put = (kept.records.put_in.iter()).filter(|p| p.run == build);
    assert_eq!(
        put.map(|p| (p.block.as_str(), p.version)).collect::<Vec<_>>(),
        [("tree", version)]
    );
    s.hands_in(100, true);
    let (_, cell) = s.round();
    assert_eq!(cell, "review", "nothing runs again for it");
    assert_eq!((runs(&s, "load"), runs(&s, "build")), (1, 1));
}

// A round that fails for a model the service does not have pauses its own work, and every other work that runs a
// round on that model, saying why; a work whose rounds run on another model goes on.
#[test]
fn a_model_the_service_does_not_have_pauses_every_work_whose_rounds_run_on_it() {
    // Level 1 runs on opus, which the service does not have; level 2 on sonnet.
    let by_level = Policy {
        samples: 1,
        program: Some("claude".to_string()),
        model_of: Box::new(|_, model| model.to_string()),
        new_session_at: Box::new(|_, _, _| None),
        changed: None,
        warm: Default::default(),
        model: Box::new(|_, item, _| {
            let model = if item.level.as_deref() == Some("2") {
                "sonnet"
            } else {
                "opus"
            };
            Some(model.to_string())
        }),
    };
    let mut s = S::with(by_level, None);
    // The work's first round tries on opus, before the others are added.
    s.began();
    let (run, _) = s.round();
    let mut add = |level: &str| {
        let new = NewItem {
            title: format!("Greet at {level}"),
            level: Some(level.to_string()),
            default_level: level.to_string(),
            project: PROJECT.to_string(),
            depends_on: Vec::new(),
            tags: Vec::new(),
            continues: None,
            flow: "sessions".to_string(),
            writes: vec![FirstWrite {
                block: "request".into(),
                content: "Greet the user.".to_string(),
                value: None,
            }],
            follow: false,
            under: vec![s.home],
            root: false,
        };
        let (_, work, _, _) = s.driver.add(Time(s.clock), new, &work::Actor::Owner).expect("added");
        work
    };
    let (same, other) = (add("1"), add("2"));
    s.on(Event::Failed {
        run,
        why: "There's an issue with the selected model".to_string(),
        failure: decide::run::Failure::NoModel,
        resets: None,
        hindrance: None,
        spent: Spent::NOTHING,
    });
    let paused = |work: WorkNumber| decide::paused(&s.driver.work(work).expect("the work").work.records);
    assert!(paused(s.work), "the round's own work is paused");
    assert!(paused(same), "a work whose rounds run on the model is paused");
    assert!(!paused(other), "a work whose rounds run on another model goes on");
    let records = &s.driver.work(same).expect("the work").work.records;
    let why = records.pauses.last().and_then(|p| p.why.clone()).unwrap_or_default();
    assert!(
        why.contains("opus") && why.contains(&format!("work {}", s.work)),
        "{why}"
    );
    // A whole sentence from the files, with the service's own words after a colon, and the work's number written as
    // the engine writes one.
    assert!(why.starts_with("The service has no model "), "{why}");
    assert!(why.ends_with(": There's an issue with the selected model."), "{why}");
}

#[test]
fn a_round_the_run_guard_stopped_is_tried_again_in_a_new_session_and_a_second_pauses_the_work() {
    let mut s = S::new();
    s.hands_in(100, true);
    let (build, cell) = s.round();
    assert_eq!(cell, "build");
    let guarded = |s: &mut S, run| {
        s.began();
        s.on(Event::Failed {
            run,
            why: "the run guard stopped the round".to_string(),
            failure: decide::run::Failure::Guarded,
            resets: None,
            hindrance: None,
            spent: Spent::NOTHING,
        });
    };
    guarded(&mut s, build);
    assert_eq!(s.sessions(), [("engineer".to_string(), Why::Guarded)]);
    // The build is tried again, and begins the new session.
    let (again, _) = s.round();
    assert_eq!(again, build);
    assert_eq!(s.engineer(again, 2), (1, true));
    assert!(!decide::paused(&s.kept().records));
    guarded(&mut s, build);
    assert!(
        decide::paused(&s.kept().records),
        "stopped again, the work waits for the owner"
    );
}

// Of a work whose flow never ends, a run whose round the run guard stopped twice pauses nothing: the run is abandoned,
// and its cell runs again from what it was given, the new run's first round beginning a session of its own; so twice.
// The third run of the cell in a row stopped twice pauses the work with the run kept, and once the owner lets it on,
// its next round is that run's. Fails where such a run pauses the work or is kept, or where the third goes round again.
#[test]
fn a_never_ending_works_run_the_guard_stops_twice_is_abandoned_and_the_third_in_a_row_pauses_the_work() {
    let mut s = S::on_flow(endless(), policy("opus"), None);
    s.hands_in(100, true);
    // The round under way, of the build, is stopped by the run guard: its run.
    let guarded = |s: &mut S| {
        let (run, cell) = s.round();
        assert_eq!(cell, "build");
        s.began();
        s.on(Event::Failed {
            run,
            why: "the run guard stopped the round".to_string(),
            failure: decide::run::Failure::Guarded,
            resets: None,
            hindrance: None,
            spent: Spent::NOTHING,
        });
        run
    };
    let paused = |s: &S| decide::paused(&s.kept().records);
    let abandoned = |s: &S, run: RunId| (s.kept().records.abandoned.iter()).any(|a| a.run == run);
    for time in 1..=2 {
        let run = guarded(&mut s);
        assert_eq!(guarded(&mut s), run, "the round is tried again in the same run");
        assert!(!paused(&s), "stopped twice, the work goes on");
        assert!(abandoned(&s, run), "the run is abandoned");
        let (next, _) = s.round();
        assert_ne!(next, run, "the cell runs again");
        assert_eq!(
            s.engineer(next, 1),
            (2 * time, true),
            "the new run's first round begins a session of its own"
        );
    }
    let guarded_sessions = (s.sessions().iter()).filter(|(_, why)| *why == Why::Guarded).count();
    assert_eq!(guarded_sessions, 4, "a new session after each stop");
    let third = guarded(&mut s);
    assert_eq!(guarded(&mut s), third);
    assert!(paused(&s), "the third run in a row stopped twice waits for the owner");
    assert!(!abandoned(&s, third), "the run is kept");
    s.on(Event::Resumed);
    assert_eq!(s.round().0, third, "let on, the work goes on with the run kept");
    // Its next round runs past the guard: carry lets the round of a run run past what stopped the round before it where
    // that round, the run's second, was stopped by the guard and the work was let on since it ended, which is what the
    // records hold.
    let kept = s.kept();
    assert_eq!(
        kept.records.rounds_of(third),
        (3, 2),
        "the run's third round is under way"
    );
    assert!(
        matches!(
            kept.back.get(&(third, 2)).map(|back| &**back),
            Some(work::Back::Failed {
                failure: decide::run::Failure::Guarded,
                ..
            })
        ),
        "the round before it was stopped by the guard"
    );
    let ended = (kept.records.returned.iter())
        .filter(|r| r.run == third)
        .nth(1)
        .expect("its second round ended");
    assert!(
        decide::latest_letting_on(&kept.records).is_some_and(|p| p.at > ended.at),
        "the work was let on since that round ended"
    );
}

/// How a program that keeps a session an hour in its cache has it pinged: 55 minutes after its last call, at most twice
/// in a wait, and a work may spend what it likes.
fn hour() -> driver::Warm {
    driver::Warm {
        life_ms: 3_600_000,
        after_ms: 3_300_000,
        unmeasured_pings: 2,
        shape: SHAPE,
        budget: None,
    }
}

/// The policy where every round runs on this model, and a line that waits has its session pinged 55 minutes after its
/// last call, of an hour the cache keeps it, at most twice in a wait; sessions are kept warm, and a work may spend what
/// it likes.
fn warm(model: &str) -> Policy {
    Policy {
        warm: [("claude".to_string(), hour())].into(),
        ..policy(model)
    }
}

/// The policy of [`warm`] with this much of what a work may spend.
fn warm_within(model: &str, budget: Option<Budget>) -> Policy {
    let mut policy = warm(model);
    (policy.warm.get_mut("claude").expect("the sessions are kept warm")).budget = budget;
    policy
}

/// The pings of the work the driver gives in these todos.
fn pings(s: &S, todos: &[Todo]) -> Vec<(String, u32)> {
    (todos.iter())
        .filter(|t| t.work == s.work)
        .filter_map(|t| match &t.effect {
            Effect::Ping { line, session } => Some((line.clone(), *session)),
            _ => None,
        })
        .collect()
}

/// When the work's next ping is due, which is when the driver is to be told the time next.
fn woken(s: &S) -> u64 {
    let at = kept_warm(s).first().expect("a session kept warm").at.0;
    let wake = s.driver.wake().expect("the driver waits for a time").at.0;
    assert_eq!(wake, at, "the driver wakes as the work's next ping is due");
    at
}

/// A ping of the session of the line `engineer` ended, having taken this, or failed.
fn pinged(spent: Spent, failed: Option<&str>) -> Event {
    Event::Pinged {
        line: "engineer".to_string(),
        session: 0,
        spent,
        failed: failed.map(str::to_string),
    }
}

/// The sessions of the work's lines that are kept warm, as the policy and the driver's own state keep them.
fn kept_warm(s: &S) -> Vec<driver::warm::Kept> {
    kept_warm_on(s, &warm("opus"))
}

/// The sessions of the work's lines that are kept warm, as this policy and the driver's own state keep them.
fn kept_warm_on(s: &S, policy: &Policy) -> Vec<driver::warm::Kept> {
    let held = s.driver.work(s.work).expect("the work");
    let warm = s.driver.keeping_warm();
    driver::warm::kept(
        held.flow,
        s.work,
        held.work,
        held.item,
        policy,
        warm,
        s.driver.accounts(),
        Time(s.clock),
    )
}

/// A work with this policy whose engineer's session waits for a tool's result, and when its next ping is due, as a
/// policy that keeps sessions warm says: a work that is not kept warm waits all the same, and a test asks whether it
/// is pinged at that time.
fn waiting(policy: Policy) -> (S, u64) {
    let mut s = S::warmed(policy);
    s.hands_in(100, true);
    s.asks(100);
    let at = kept_warm(&s).first().expect("a session kept warm").at.0;
    (s, at)
}

/// The driver is opened again on the store, with this policy, while the work goes on: it closes the running scope, until
/// the owner has seen how things stand.
fn opened_again(s: &mut S, policy: Policy) {
    let (driver, _) = Driver::open(
        Box::new(s.db.open()),
        support::with_homes(vec![s.flow.clone()]),
        slots_of(SLOTS),
        Some(policy),
        driver::ToolWords::default(),
        Time(s.clock),
        driver::Launch::new("test", &["claude", "codex"]),
    )
    .expect("the driver opens again");
    s.driver = driver;
    assert!(
        s.driver.scope().is_empty(),
        "the engine closed the running scope as it opened"
    );
}

#[test]
fn a_line_that_waits_has_its_session_pinged_before_the_cache_lets_it_go_as_often_as_a_wait_is_worth() {
    let mut s = S::warmed(warm("opus"));
    s.hands_in(100, true);
    // The build waits on a tool's result: its line's session waits, called last as the build's round ended.
    s.asks(100);
    let last = s.clock;
    let at = woken(&s);
    assert_eq!(at, last + 3_300_000, "55 minutes after the session's last call");
    assert!(
        pings(&s, &s.driver.pending()).is_empty(),
        "a ping is none of the work's pending acts"
    );
    let todos = s.driver.tick(Time(at), None, None).expect("the driver takes the time");
    assert_eq!(
        pings(&s, &todos),
        [("engineer".to_string(), 0)],
        "the line's session alone, not the review's"
    );
    // Under way, it is not given again.
    let again = s.driver.tick(Time(at + 1), None, None).unwrap();
    assert!(pings(&s, &again).is_empty(), "given twice");
    // Ended, it is the session's last call: the next is due 55 minutes after it.
    s.clock = at + 5_000;
    let read = Spent {
        took: Took {
            cached_tokens: 100,
            ..Took::NOTHING
        },
        context_tokens: Some(120),
        ..Spent::NOTHING
    };
    s.driver.happened(Time(s.clock), s.work, pinged(read, None)).unwrap();
    assert_eq!(s.kept().pinged.len(), 1);
    let next = woken(&s);
    assert_eq!(next, s.clock + 3_300_000);
    let todos = s.driver.tick(Time(next), None, None).unwrap();
    assert_eq!(pings(&s, &todos).len(), 1);
    s.clock = next + 2_000;
    s.driver.happened(Time(s.clock), s.work, pinged(read, None)).unwrap();
    // Two pings were sent in the wait, as many as it is worth: the line's session is pinged no more.
    assert!(kept_warm(&s).is_empty(), "no more pings in this wait");
}

// A round whose program left no readable report of what it took may have called the model, so its session is kept warm
// as one that called it; read as a round that never called the model, the session would lose its cache unpinged with
// nobody told. Fails where a cost that is not known counts as no call.
#[test]
fn a_session_whose_last_round_has_a_cost_not_known_is_kept_warm_as_one_that_called_the_model() {
    let mut s = S::warmed(warm("opus"));
    s.hands_in(100, true);
    let ask = Ask::Tool {
        name: "read".to_string(),
        input: "request".to_string(),
    };
    s.ends_having(Came::asks(vec![ask]), Spent::not_known());
    let last = s.clock;
    assert_eq!(woken(&s), last + 3_300_000, "55 minutes after the session's last call");
}

// How many pings a wait is worth is worked out from what the work's own calls on the session's model cost, as the
// program reported it, and from no name of a model: where the build's round and the first ping report a token read
// at a fortieth of an hour's write, the session is pinged past the two pings a wait is worth where nothing reports a
// cost. Fails where the worth comes from a table of models by their names, or where nothing reported counts as none.
#[test]
fn a_session_is_pinged_as_often_as_the_works_own_reports_of_its_model_make_worth() {
    let mut s = S::warmed(warm("opus"));
    // What a call cost, as the program reports it, on a model whose token sent fresh costs four millionths of a dollar
    // and whose read from the cache a fifth of one: a write kept an hour costs eight, forty reads.
    let reported = |fresh: u64, written: u64, read: u64, output: u64| Spent {
        took: Took {
            usd_micros: 4 * (fresh + 2 * written + 5 * output) + read / 5,
            uncached_tokens: fresh + written,
            cache_written_tokens: Some(written),
            cached_tokens: read,
            output_tokens: output,
            ..Took::NOTHING
        },
        context_tokens: Some(1_000),
        ..Spent::NOTHING
    };
    s.hands_in(100, true);
    // The build's round reports what it cost, and waits on a tool's result.
    let (run, _) = s.round();
    let measures = Measures {
        model_calls: 3,
        ..Measures::default()
    };
    s.on(Event::Measured {
        run,
        attempt: 1,
        measures,
    });
    s.began();
    let ask = Ask::Tool {
        name: "read".to_string(),
        input: "request".to_string(),
    };
    let spent = reported(5_000, 50_000, 3_000_000, 20_000);
    s.on(Event::Returned {
        run,
        came: Came::asks(vec![ask]),
        spent,
    });
    let held = s.driver.work(s.work).expect("the work");
    assert_eq!(
        driver::prices::learned(held.flow, held.work, "claude", "opus", &as_recorded, &SHAPE),
        None,
        "a round alone does not tell two prices"
    );
    for ping in 1..=3 {
        let at = woken(&s);
        let todos = s.driver.tick(Time(at), None, None).unwrap();
        assert_eq!(pings(&s, &todos), [("engineer".to_string(), 0)], "ping {ping}");
        s.clock = at + 5_000;
        let read = reported(3, 60, 400_000, 25);
        s.driver.happened(Time(s.clock), s.work, pinged(read, None)).unwrap();
    }
    let held = s.driver.work(s.work).expect("the work");
    let prices = driver::prices::learned(held.flow, held.work, "claude", "opus", &as_recorded, &SHAPE)
        .expect("a ping and a round tell the prices");
    assert!((prices.input - 4.0).abs() < 1e-6, "{prices:?}");
    assert!((prices.read - 0.2).abs() < 1e-6, "{prices:?}");
    // Another program that names a model alike is priced from its own reports, which are none here.
    assert_eq!(
        driver::prices::learned(held.flow, held.work, "other", "opus", &as_recorded, &SHAPE),
        None,
        "the reports of one program do not price another's model of the same name"
    );
    assert_eq!(prices.pings_worth(&SHAPE), 39);
    assert!(
        !kept_warm(&s).is_empty(),
        "three pings of the 39 the wait is worth were sent"
    );
    // A work is read by the version of its flow it is on whichever is installed: by the outline of that version, which
    // places each run's cell in its line, the prices are those the compiled flow gives; by one that places the cell
    // nowhere the pings are of no line the rounds ran on, and the round alone tells no two prices. Fails where the
    // prices are read by the compiled flow of today whatever the outline says.
    let outline = flow::Outline::of(held.flow);
    let by_outline = |cell: &decide::CellId| outline.cell(cell).and_then(|c| c.line.clone());
    assert_eq!(
        driver::prices::learned_by(&by_outline, held.work, "claude", "opus", &as_recorded, &SHAPE),
        Some(prices)
    );
    let nowhere = |_: &decide::CellId| None;
    assert_eq!(
        driver::prices::learned_by(&nowhere, held.work, "claude", "opus", &as_recorded, &SHAPE),
        None
    );
    // The flow of today may lack the cells a work that ended on an earlier version ran: read by it the pings are of no
    // line the rounds ran on and tell no price, while the outline of the version the work is on tells them as before.
    let mut today = held.flow.clone();
    today.cells.clear();
    assert_eq!(
        driver::prices::learned(&today, held.work, "claude", "opus", &as_recorded, &SHAPE),
        None,
        "the flow of today does not place the work's cells"
    );
    assert_eq!(
        driver::prices::learned_by(&by_outline, held.work, "claude", "opus", &as_recorded, &SHAPE),
        Some(prices),
        "the outline of the version the work is on does"
    );
}

#[test]
fn a_ping_that_failed_is_tried_again_a_minute_after_and_none_past_the_caches_life() {
    let mut s = S::warmed(warm("opus"));
    s.hands_in(100, true);
    s.asks(100);
    let at = woken(&s);
    s.driver.tick(Time(at), None, None).unwrap();
    s.clock = at + 1_000;
    let failed = pinged(Spent::NOTHING, Some("no network"));
    s.driver.happened(Time(s.clock), s.work, failed).unwrap();
    let kept = kept_warm(&s);
    assert_eq!(kept.len(), 1);
    assert_eq!(
        kept[0].at.0,
        s.clock + driver::warm::RETRY_MS,
        "a minute after the failure"
    );
    // Past the cache's life no ping is due: it would write the session whole again, for nothing.
    let held = s.driver.work(s.work).unwrap();
    let accounts = s.driver.accounts();
    let late = driver::warm::due(
        held.flow,
        s.work,
        held.work,
        held.item,
        &warm("opus"),
        true,
        accounts,
        kept[0].life,
    );
    assert!(late.is_empty());
}

#[test]
fn a_compaction_during_a_ping_is_recorded() {
    let mut s = S::warmed(warm("opus"));
    s.hands_in(100, true);
    s.asks(100);
    let at = woken(&s);
    s.driver.tick(Time(at), None, None).unwrap();
    s.clock = at + 1_000;
    let compacted = Spent {
        compactions: 1,
        ..Spent::NOTHING
    };
    s.driver
        .happened(Time(s.clock), s.work, pinged(compacted, None))
        .unwrap();
    assert_eq!(s.sessions(), [("engineer".to_string(), Why::Compacted)]);
}

// A line whose session began otherwise than a new one would begin now is not kept warm: its next round begins a new
// session, which holds nothing of this one. Runs in memory in milliseconds; the one test that keeping a session warm
// asks what it began with, as it asks what model it ran on.
#[test]
fn a_line_whose_session_began_otherwise_than_a_new_one_would_now_is_not_kept_warm() {
    let (s, _) = waiting(warm("opus"));
    assert_eq!(
        kept_warm(&s).len(),
        1,
        "its session is kept warm while it began with what a new one would"
    );
    let changed = Policy {
        changed: Some(Box::new(|_, _, _, _, _| true)),
        ..warm("opus")
    };
    assert!(kept_warm_on(&s, &changed).is_empty());
}

/// The policy of [`warm`] whose carriers' check of what a new session would begin with ([`Policy::changed`]) counts
/// each time it is asked, and answers as `changed` says.
fn counting(asked: &Arc<AtomicUsize>, changed: &Arc<AtomicBool>) -> Policy {
    let (asked, changed) = (asked.clone(), changed.clone());
    Policy {
        changed: Some(Box::new(move |_, _, _, _, _| {
            asked.fetch_add(1, SeqCst);
            changed.load(SeqCst)
        })),
        ..warm("opus")
    }
}

// A wake takes the next ping from the sessions each work keeps warm, worked out again only as the work grows: asked
// again while nothing changed, it goes through no work's sessions, and asks the carriers nothing, whose check reads the
// work's worktree. A ping that ends is the session's last call, and the wake moves to the next ping. Fails where a wake
// works the pings out of every work's sessions again, as it did with every work's sessions on each wake of the loop.
// Milliseconds.
#[test]
fn a_wake_goes_through_no_works_sessions_again_while_nothing_changed() {
    let asked = Arc::new(AtomicUsize::new(0));
    let (mut s, at) = waiting(counting(&asked, &Arc::new(AtomicBool::new(false))));
    let before = asked.load(SeqCst);
    for _ in 0..3 {
        assert_eq!(s.driver.wake().map(|wake| wake.at.0), Some(at));
    }
    assert_eq!(asked.load(SeqCst), before, "a wake asked the carriers again");
    let todos = s.driver.tick(Time(at), None, None).unwrap();
    assert_eq!(pings(&s, &todos), [("engineer".to_string(), 0)]);
    s.clock = at + 1_000;
    let read = Spent {
        took: Took {
            cached_tokens: 100,
            ..Took::NOTHING
        },
        ..Spent::NOTHING
    };
    s.driver.happened(Time(s.clock), s.work, pinged(read, None)).unwrap();
    let asked_then = asked.load(SeqCst);
    assert_eq!(
        woken(&s),
        s.clock + 3_300_000,
        "the next ping, after the one that ended"
    );
    assert_eq!(s.driver.wake().map(|wake| wake.at.0), Some(s.clock + 3_300_000));
    assert_eq!(asked.load(SeqCst), asked_then, "a wake asked the carriers again");
}

// An item put at a level whose model is not the one its line's session ran on writes nothing to the work, and its line
// is to begin a new session: the work keeps that session warm no more, as worked out afresh, and no ping wakes the
// driver or is given. Fails where what the work keeps is worked out again only as the work grows. Milliseconds.
#[test]
fn a_line_whose_item_was_put_at_another_model_is_kept_warm_no_more() {
    let by_level = || Policy {
        model: Box::new(|_: &str, item: &store::Item, _: &flow::CellSpec| {
            Some(
                if item.level.as_deref() == Some("2") {
                    "sonnet"
                } else {
                    "opus"
                }
                .to_string(),
            )
        }),
        ..warm("opus")
    };
    let (mut s, at) = waiting(by_level());
    assert_eq!(s.driver.wake().map(|wake| wake.at.0), Some(at));
    let item = s.driver.work(s.work).expect("the work").item.number;
    let level = driver::Asked::Item(store::ItemChange::Level("2".into()));
    s.driver
        .change(Time(s.clock), None, &work::Actor::Owner, vec![(item, level)])
        .expect("the level is changed");
    assert!(kept_warm_on(&s, &by_level()).is_empty(), "its session is to be left");
    assert_eq!(s.driver.wake(), None, "woken for a ping it will not give");
    let todos = s.driver.tick(Time(at), None, None).unwrap();
    assert!(pings(&s, &todos).is_empty(), "{todos:?}");
}

// The carriers read from the work's worktree whether a line begins a new session, which a round of another line can
// change before any record of the work does. A ping due by what the work kept is given only as the work stands when it
// is due: with the line to begin a new session, none is given, and the driver waits for it no more. Fails where a ping
// is given from what the work kept before the look at the time. Milliseconds.
#[test]
fn a_ping_is_given_as_the_line_stands_when_it_is_due() {
    let (asked, changed) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicBool::new(false)));
    let (mut s, at) = waiting(counting(&asked, &changed));
    changed.store(true, SeqCst);
    let todos = s.driver.tick(Time(at), None, None).unwrap();
    assert!(pings(&s, &todos).is_empty(), "{todos:?}");
    assert_eq!(s.driver.wake(), None, "woken for a ping it will not give");
}

/// What the program's own report of what it gave the model holds in the rounds of these tests unless a test changes it:
/// the digests of its tools and of its agents.
const REPORT: [(&str, &str); 2] = [("program_tools", "t1"), ("program_agents", "a1")];

/// The round under way says what its calls came to: its first call read this from the cache of a first prompt of this
/// many tokens, with these parts before the session's messages.
fn measured_as(s: &mut S, read: u64, context: u64, before: &[(&str, &str)]) {
    measured_with(s, read, context, before, false);
}

/// The same, as the stream of the try said, or not, that its program compacted the session before its first call.
fn measured_with(s: &mut S, read: u64, context: u64, before: &[(&str, &str)], compacted_first: bool) {
    let (run, _) = s.round();
    let measures = Measures {
        model_calls: 1,
        first_read: Some(read),
        first_context: Some(context),
        compacted_first,
        before: (before.iter())
            .map(|(part, value)| (part.to_string(), value.to_string()))
            .collect(),
        ..Measures::default()
    };
    s.on(Event::Measured {
        run,
        attempt: 1,
        measures,
    });
}

/// The round under way says what its calls came to: its first call read this from the cache, on this model, the
/// program's report as in every round, and a first prompt of 2,000 tokens, which is more than the 1,000 the sessions of
/// these tests hold: a session gone on in is never shorter.
fn measured(s: &mut S, read: u64, model: &str) {
    measured_as(s, read, 2_000, &[("model", model), REPORT[0], REPORT[1]]);
}

#[test]
fn a_round_that_went_on_in_its_session_within_the_caches_life_and_read_less_than_half_of_it_missed_the_cache() {
    let mut s = S::with(warm("opus"), None);
    measured(&mut s, 0, "a");
    s.hands_in(1_000, true);
    // The build goes on in the session the load began, at once, and reads a tenth of it: a miss nothing explains.
    let (build, _) = s.round();
    measured(&mut s, 100, "a");
    s.asks(1_000);
    let misses = s.driver.misses(s.work);
    assert_eq!(misses.len(), 1, "{misses:?}");
    let miss = &misses[0];
    assert_eq!((miss.run, miss.round, miss.read, miss.held), (build, 1, 100, 1_000));
    assert_eq!(miss.written(), 900);
    assert!(!miss.expected(), "nothing before the messages differed");
    assert!(miss.fault(), "both rounds hold the program's report: a fault");
    // After the cache's life, its next round writes the session again by design: no miss. The miss paused the work, which
    // the owner lets on.
    s.on(Event::Resumed);
    s.clock += 2 * 3_600_000;
    let call = s.kept().records.halted.last().expect("the build's call").halt;
    s.on(Event::Done {
        halt: call,
        result: "the request".to_string(),
    });
    measured(&mut s, 0, "a");
    s.hands_in(1_000, true);
    assert_eq!(
        s.driver.misses(s.work).len(),
        1,
        "a round after the cache's life is no miss"
    );
}

// The cache is asked about when the round's first call was made, and not about when the round began, which is where its
// session is decided: a round that began within the cache's life and whose first try came after it, as when the carrier
// took main in for long before the program ran, wrote the session again by design. Runs in memory in milliseconds; the
// one test that sets the two times apart, which every other test of a miss leaves a second apart.
#[test]
fn a_round_whose_first_try_came_after_the_caches_life_is_no_miss_though_it_began_within_it() {
    let mut s = S::with(warm("opus"), None);
    measured(&mut s, 0, "a");
    s.hands_in(1_000, true);
    // The build begins as the load ends, in the session the load began, and reads a tenth of it.
    measured(&mut s, 100, "a");
    s.clock += 2 * 3_600_000;
    s.asks(1_000);
    let misses = s.driver.misses(s.work);
    assert!(misses.is_empty(), "{misses:?}");
}

#[test]
fn a_miss_after_what_comes_before_the_messages_changed_is_expected_and_a_hit_is_no_miss() {
    let mut s = S::with(warm("opus"), None);
    measured(&mut s, 0, "a");
    s.hands_in(1_000, true);
    // Read whole from the cache: no miss.
    measured(&mut s, 990, "a");
    s.asks(1_000);
    assert!(s.driver.misses(s.work).is_empty());
    let call = s.kept().records.halted.last().expect("the build's call").halt;
    s.on(Event::Done {
        halt: call,
        result: "the request".to_string(),
    });
    // On another model, the session is written again by design.
    measured(&mut s, 0, "b");
    s.hands_in(1_000, true);
    let misses = s.driver.misses(s.work);
    assert_eq!(misses.len(), 1);
    assert_eq!(misses[0].cause, Cause::Differs(vec!["model".to_string()]));
    assert!(misses[0].expected());
}

// A line goes on in its session under another account, whose cache holds nothing of it: the next round's miss is
// expected, the account being what comes before the session's messages and differs from the call before.
#[test]
fn a_miss_after_another_account_was_taken_names_the_account_as_what_differs() {
    let mut s = S::with(warm("opus"), None);
    measured_under(&mut s, 0, None);
    s.hands_in(1_000, true);
    let now = Time(s.clock);
    s.driver
        .add_account(now, "work", "claude")
        .expect("the account is added");
    s.driver.take_account(now, "work").expect("the account is taken");
    s.account = Some("work".to_string());
    measured_under(&mut s, 0, Some("work"));
    s.asks(1_000);
    let misses = s.driver.misses(s.work);
    assert_eq!(misses.len(), 1, "{misses:?}");
    assert_eq!(misses[0].cause, Cause::Differs(vec!["account".to_string()]));
    assert!(misses[0].expected());
    assert!(s.sessions().is_empty(), "no session begins anew for it");
}

/// The round under way said what its first call read from the cache, on the model `a`, under the account where one was
/// in use, which is left out where none was.
fn measured_under(s: &mut S, read: u64, account: Option<&str>) {
    let mut before = vec![("model", "a"), REPORT[0], REPORT[1]];
    if let Some(account) = account {
        before.push(("account", account));
    }
    measured_as(s, read, 2_000, &before);
}

/// The session's first round hands in with 1,000 tokens in its context and its second goes on in it at once, saying
/// this of its first call and this of what the round spent, so that what the second round's miss is told by is the
/// first call's alone.
fn goes_on(first: &[(&str, &str)], then: &[(&str, &str)], read: u64, context: u64, compactions: u32) -> Vec<Miss> {
    let s = goes_on_in(first, then, read, context, compactions);
    s.driver.misses(s.work)
}

/// The driver as the second round has ended, as [`goes_on`] has it.
fn goes_on_in(first: &[(&str, &str)], then: &[(&str, &str)], read: u64, context: u64, compactions: u32) -> S {
    let mut s = S::with(warm("opus"), None);
    measured_as(&mut s, 0, 2_000, first);
    s.hands_in(1_000, true);
    measured_as(&mut s, read, context, then);
    s.compactions = compactions;
    s.asks(1_000);
    s
}

// The shape of work 35 run 36: the program compacted the session before the round's first call, which went on in the
// summary, with a first prompt far under what the session held, and read what no compaction changes. No miss, and no
// fault of wf-agents. Red before the change: the round was listed with nothing differing, a fault.
#[test]
fn a_round_that_compacted_the_session_before_its_first_call_is_no_miss() {
    let model = [("model", "a"), REPORT[0], REPORT[1]];
    assert!(goes_on(&model, &model, 100, 500, 1).is_empty());
}

// The same round with no compaction recorded is a miss whose cause the records do not say, not a fault of wf-agents and
// not left out.
#[test]
fn a_round_whose_first_prompt_is_shorter_than_what_was_held_with_no_compaction_recorded_is_a_miss_of_unknown_cause() {
    let model = [("model", "a"), REPORT[0], REPORT[1]];
    let misses = goes_on(&model, &model, 100, 500, 0);
    assert_eq!(misses.len(), 1, "{misses:?}");
    assert_eq!(misses[0].cause, Cause::Unknown);
    assert!(!misses[0].expected() && !misses[0].fault());
}

// A compaction later in the round leaves the first prompt as long as what was held, and the first call missed all the
// same: a miss, judged as before.
#[test]
fn a_round_that_compacted_but_whose_first_prompt_was_not_shorter_is_still_a_miss() {
    let model = [("model", "a"), REPORT[0], REPORT[1]];
    let misses = goes_on(&model, &model, 100, 1_000, 1);
    assert_eq!(misses.len(), 1, "{misses:?}");
    assert_eq!(misses[0].cause, Cause::Fault);
    assert_eq!(goes_on(&model, &model, 100, 2_000, 1).len(), 1);
}

/// The driver as the round that compacted the session before its first call, as its stream said, has ended: its first
/// call read `read` tokens of a prompt of `context`, in a session that held 1,000 and the round that began it.
fn compacted_first_in(read: u64, context: u64) -> S {
    let model = [("model", "a"), REPORT[0], REPORT[1]];
    let mut s = S::with(warm("opus"), None);
    measured_as(&mut s, 0, 2_000, &model);
    s.hands_in(1_000, true);
    measured_with(&mut s, read, context, &model, true);
    s.compactions = 1;
    s.asks(1_000);
    s
}

// The shape of work 672 run 430, which the engine paused the work for, saying wf-agents lost the session's cache: the
// session held 260783 tokens, the first call read the 21059 of the system prompt and the tools of a prompt of 346747,
// longer than the session, for the program gave the session the round's message of 690,000 characters again after
// the compaction its stream said came before the first call. Scaled to the session of these tests (1,000 tokens): no
// miss, and nothing paused. Red before the change: a miss of cause fault, and the work paused.
#[test]
fn a_round_whose_stream_says_the_session_was_compacted_before_its_first_call_with_a_longer_first_prompt_is_no_miss() {
    let s = compacted_first_in(80, 1_330);
    let misses = s.driver.misses(s.work);
    assert!(misses.is_empty(), "{misses:?}");
    assert!(!decide::paused(&s.kept().records), "paused: {:?}", engine_pause(&s));
}

// The shape of work 672 run 522: a session of 296330 tokens, 21059 read of a prompt of 437574, the message of 870,000
// characters given again. A prompt one and a half times the session, scaled. No miss, nothing paused.
#[test]
fn a_round_whose_stream_says_the_session_was_compacted_before_its_first_call_with_a_much_longer_first_prompt_is_no_miss()
 {
    let s = compacted_first_in(70, 1_480);
    let misses = s.driver.misses(s.work);
    assert!(misses.is_empty(), "{misses:?}");
    assert!(!decide::paused(&s.kept().records), "paused: {:?}", engine_pause(&s));
}

// The same two rounds where the stream did not say the compaction came before the first call, as a compaction later in
// the round, are a miss of cause fault and pause the work: the fault is still found.
#[test]
fn the_same_round_without_a_compaction_before_its_first_call_is_still_a_miss_and_pauses_its_work() {
    let model = [("model", "a"), REPORT[0], REPORT[1]];
    for context in [1_330, 1_480] {
        let s = goes_on_in(&model, &model, 80, context, 1);
        let misses = s.driver.misses(s.work);
        assert_eq!(misses.len(), 1, "{misses:?}");
        assert_eq!(misses[0].cause, Cause::Fault);
        assert!(engine_pause(&s).is_some(), "the miss pauses the work");
    }
}

// The shape of work 23 run 15: the engine's arguments the same, the effort changed, and the program's list of tools
// shorter by one tool. The cause is the tools, which the program said; not the effort.
#[test]
fn a_miss_after_the_programs_tool_list_changed_names_the_list_and_not_the_effort() {
    let first = [("model", "a"), ("effort", "high"), REPORT[0], REPORT[1]];
    let then = [("model", "a"), ("effort", "xhigh"), ("program_tools", "t2"), REPORT[1]];
    let misses = goes_on(&first, &then, 0, 2_000, 0);
    assert_eq!(misses.len(), 1, "{misses:?}");
    assert_eq!(misses[0].cause, Cause::Differs(vec!["program_tools".to_string()]));
}

// A change of effort alone, with both rounds holding the program's report, caused no miss in the records, and names
// none: where the cache did not read the session all the same, nothing before the messages differed.
#[test]
fn a_miss_after_a_change_of_effort_alone_names_no_effort() {
    let first = [("model", "a"), ("effort", "high"), REPORT[0], REPORT[1]];
    let then = [("model", "a"), ("effort", "xhigh"), REPORT[0], REPORT[1]];
    let misses = goes_on(&first, &then, 0, 2_000, 0);
    assert_eq!(misses.len(), 1, "{misses:?}");
    assert_eq!(misses[0].cause, Cause::Fault);
}

// A round kept before the program's report was kept says nothing of what the program gave the model, and a round with
// no measures at all says nothing of what came before its messages: a miss after either is of unknown cause, and the
// report is not named as what differs.
#[test]
fn a_miss_where_the_call_before_holds_no_report_of_the_program_is_of_unknown_cause() {
    let model = [("model", "a"), REPORT[0], REPORT[1]];
    let kept_earlier = [("model", "a"), ("effort", "high"), ("tools", "x")];
    let misses = goes_on(&kept_earlier, &model, 0, 2_000, 0);
    assert_eq!(misses.len(), 1, "{misses:?}");
    assert_eq!(misses[0].cause, Cause::Unknown);
    // No measures for the call before.
    let mut s = S::with(warm("opus"), None);
    s.hands_in(1_000, true);
    measured_as(&mut s, 0, 2_000, &model);
    s.asks(1_000);
    let misses = s.driver.misses(s.work);
    assert_eq!(misses.len(), 1, "{misses:?}");
    assert_eq!(misses[0].cause, Cause::Unknown);
}

/// Why the engine paused the work, where it did, as the work's records keep it.
fn engine_pause(s: &S) -> Option<String> {
    decide::pause(&s.kept().records)
        .filter(|pause| pause.by == Pauser::Engine)
        .and_then(|pause| pause.why.clone())
}

/// Why the engine paused the work each time it did for a reason of its own, in order: not the pause it writes in a batch
/// as it opens on works going on.
fn engine_pauses(s: &S) -> Vec<String> {
    (s.kept().records.pauses.iter())
        .filter(|pause| pause.paused && pause.by == Pauser::Engine && pause.batch.is_none())
        .filter_map(|pause| pause.why.clone())
        .collect()
}

/// Whether a round of the work is under way or to begin.
fn a_round_is_pending(s: &S) -> bool {
    (s.driver.pending().iter()).any(|todo| todo.work == s.work && matches!(todo.effect, Effect::Round { .. }))
}

/// The words the engine pauses a work with for a miss of the cache that read this of the tokens the session held: a
/// fault of wf-agents, or of a cause the records do not say.
fn miss_said(s: &S, fault: bool, read: u64, held: u64) -> String {
    let words = &s.flow.waits.paused;
    let text = if fault {
        &words.cache_miss_fault
    } else {
        &words.cache_miss_unknown
    };
    let said = flow::agents::fill(text, &[("read", &read.to_string()), ("held", &held.to_string())]);
    assert!(!said.contains('{'), "a place of the words was left unfilled: {said}");
    said
}

// A round whose first call read under half of what its session held, within the cache's life, with nothing that comes
// before the session's messages changed and both calls holding the program's report, is a fault of wf-agents: it wrote
// the whole session into the cache again, and the work does not go on before the owner has seen it. The round's return
// is taken as from any round, and the owner lets the work on as from any pause. Red before the change: nothing paused
// the work, and the review's round began.
#[test]
fn a_round_that_missed_the_cache_for_a_fault_of_wf_agents_pauses_its_work_as_it_ends() {
    let mut s = S::with(warm("opus"), None);
    measured(&mut s, 0, "a");
    s.hands_in(1_000, true);
    assert_eq!(engine_pause(&s), None, "the load missed nothing: it began its session");
    let (build, _) = s.round();
    measured(&mut s, 100, "a");
    s.hands_in(1_000, true);
    let said = miss_said(&s, true, 100, 1_000);
    assert!(said.contains("100 tokens") && said.contains("1000 tokens"), "{said}");
    assert_eq!(engine_pause(&s), Some(said));
    let kept = s.kept();
    assert!(
        kept.records.finished.iter().any(|f| f.run == build),
        "its return was taken"
    );
    assert!(kept.back.contains_key(&(build, 1)));
    assert!(!a_round_is_pending(&s), "a round begins after the miss");
    s.on(Event::Resumed);
    assert_eq!(s.round().1, "review", "the work goes on once the owner lets it on");
}

// The same where the records do not say why the cache was missed: the call before holds none of the program's report.
#[test]
fn a_round_that_missed_the_cache_for_a_cause_the_records_do_not_say_pauses_its_work_as_it_ends() {
    let model = [("model", "a"), REPORT[0], REPORT[1]];
    let kept_earlier = [("model", "a"), ("effort", "high"), ("tools", "x")];
    let mut s = S::with(warm("opus"), None);
    measured_as(&mut s, 0, 2_000, &kept_earlier);
    s.hands_in(1_000, true);
    measured_as(&mut s, 400, 2_000, &model);
    s.hands_in(1_000, true);
    assert_eq!(engine_pause(&s), Some(miss_said(&s, false, 400, 1_000)));
    assert!(!a_round_is_pending(&s));
}

// Each of these is no miss or one the program makes by design, and pauses nothing: what comes before the session's
// messages changed (the model), a first call that read the session whole, a session the program compacted before the
// first call. The control, which is a fault, pauses, so that no case passes for being unobserved.
#[test]
fn a_round_that_hit_the_cache_or_missed_it_by_the_programs_design_pauses_nothing() {
    let a = [("model", "a"), REPORT[0], REPORT[1]];
    let b = [("model", "b"), REPORT[0], REPORT[1]];
    let control = goes_on_in(&a, &a, 100, 2_000, 0);
    assert!(engine_pause(&control).is_some(), "the control, a fault, pauses");
    let cases = [
        ("the model changed", goes_on_in(&a, &b, 0, 2_000, 0)),
        ("a hit", goes_on_in(&a, &a, 990, 2_000, 0)),
        ("compacted before the first call", goes_on_in(&a, &a, 100, 500, 1)),
    ];
    for (name, s) in cases {
        assert!(
            !decide::paused(&s.kept().records),
            "{name}: paused: {:?}",
            engine_pause(&s)
        );
    }
}

// A round whose first call came after the cache's life wrote the session again by design, though the round began within
// it, and a driver whose program keeps no cache has no miss: neither pauses its work.
#[test]
fn a_round_after_the_caches_life_and_a_program_that_keeps_no_cache_pause_nothing() {
    let mut s = S::with(warm("opus"), None);
    measured(&mut s, 0, "a");
    s.hands_in(1_000, true);
    measured(&mut s, 100, "a");
    s.clock += 2 * 3_600_000;
    s.asks(1_000);
    assert!(!decide::paused(&s.kept().records), "a round after the cache's life");
    let mut s = S::with(policy("opus"), None);
    measured(&mut s, 0, "a");
    s.hands_in(1_000, true);
    measured(&mut s, 100, "a");
    s.hands_in(1_000, true);
    assert!(!decide::paused(&s.kept().records), "a program that keeps no cache");
    assert_eq!(s.round().1, "review");
}

// A miss in the work's records pauses it only as its round ends: the owner let the work on, and neither the events that
// follow, nor the call's result, nor the engine's opening again, pause it for what was already seen.
#[test]
fn a_miss_in_the_records_pauses_the_work_as_its_round_ends_and_never_again() {
    let a = [("model", "a"), REPORT[0], REPORT[1]];
    let mut s = goes_on_in(&a, &a, 100, 2_000, 0);
    assert!(decide::paused(&s.kept().records), "the miss paused the work");
    s.on(Event::Resumed);
    let call = s.kept().records.halted.last().expect("the build's call").halt;
    s.on(Event::Look);
    s.on(pinged(Spent::NOTHING, None));
    s.on(Event::Done {
        halt: call,
        result: "the request".to_string(),
    });
    s.on(Event::Look);
    s.on(pinged(Spent::NOTHING, None));
    assert!(
        !decide::paused(&s.kept().records),
        "an event that is no round's end paused the work"
    );
    assert_eq!(engine_pauses(&s).len(), 1);
    reopened(&mut s, warm("opus"));
    assert!(!decide::paused(&s.kept().records), "opening again paused the work");
    assert_eq!(engine_pauses(&s).len(), 1);
}

// A round that failed is judged as one that came back: what it missed it paid for. One that failed in passing, which no
// failure pauses the work for, is paused for the miss alone, and one that did not miss is not paused.
#[test]
fn a_round_that_failed_in_passing_after_a_miss_pauses_its_work_for_the_miss() {
    let mut s = S::with(warm("opus"), None);
    measured(&mut s, 0, "a");
    s.hands_in(1_000, true);
    measured(&mut s, 100, "a");
    s.fails(decide::run::Failure::Passing, 1_000);
    assert_eq!(engine_pause(&s), Some(miss_said(&s, true, 100, 1_000)));
    let mut s = S::with(warm("opus"), None);
    measured(&mut s, 0, "a");
    s.hands_in(1_000, true);
    measured(&mut s, 990, "a");
    s.fails(decide::run::Failure::Passing, 1_000);
    assert!(
        !decide::paused(&s.kept().records),
        "a failure in passing that missed nothing"
    );
}

// A round that failed for a cause the engine pauses the work for, and missed the cache, has one latest pause that says
// both, the failure's sentence first and the miss's after it, joined by the words beside the flows.
#[test]
fn a_round_that_failed_for_a_pausing_cause_and_missed_the_cache_has_one_pause_that_says_both() {
    let mut s = S::with(warm("opus"), None);
    measured(&mut s, 0, "a");
    s.hands_in(1_000, true);
    measured(&mut s, 100, "a");
    s.fails(decide::run::Failure::PromptTooLong, 1_000);
    let pauses = engine_pauses(&s);
    assert_eq!(pauses.len(), 2, "{pauses:?}");
    assert!(
        pauses[0].starts_with("Running the round again cannot help."),
        "{pauses:?}"
    );
    let between = &s.flow.waits.paused.between;
    assert_eq!(
        pauses[1],
        format!("{}{between}{}", pauses[0], miss_said(&s, true, 100, 1_000))
    );
    assert_eq!(engine_pause(&s), Some(pauses[1].clone()), "the latest pause says both");
}

// A round that took its work over its budget, which its carrier says before the round's end, and missed the cache has
// one latest pause that says both, in the same words.
#[test]
fn a_round_that_took_its_work_over_budget_and_missed_the_cache_has_one_pause_that_says_both() {
    let mut s = S::with(warm("opus"), None);
    measured(&mut s, 0, "a");
    s.hands_in(1_000, true);
    measured(&mut s, 100, "a");
    let spending = "It has spent $1.20, over its budget of $1.00.";
    s.on(Event::Paused {
        by: Pauser::Engine,
        why: Some(spending.to_string()),
        waits_for: Vec::new(),
        batch: None,
    });
    s.hands_in(1_000, true);
    let between = &s.flow.waits.paused.between;
    let both = format!("{spending}{between}{}", miss_said(&s, true, 100, 1_000));
    assert_eq!(engine_pause(&s), Some(both));
}

// The engine's pause of the works going on as it started, laid over a round under way, is no reason of that round's: the
// miss's sentence stands alone. Fails where a pause in a batch is joined to it.
#[test]
fn the_engines_pause_in_a_batch_is_not_joined_to_the_miss_of_a_round_that_ended_under_it() {
    let mut s = S::with(warm("opus"), None);
    measured(&mut s, 0, "a");
    s.hands_in(1_000, true);
    measured(&mut s, 100, "a");
    // A pause in a batch, as the engine kept one as it started before the running scope took its place: the batch is
    // kept as the store of that engine kept it, which no engine keeps now.
    let db = rusqlite::Connection::open(&s.db.path).unwrap();
    db.execute("INSERT INTO pause_batches (time) VALUES (?1)", [s.clock])
        .unwrap();
    let batch = u64::try_from(db.last_insert_rowid()).unwrap();
    s.on(Event::Paused {
        by: Pauser::Engine,
        why: Some("The engine paused every work.".to_string()),
        waits_for: Vec::new(),
        batch: Some(batch),
    });
    s.hands_in(1_000, true);
    assert_eq!(engine_pause(&s), Some(miss_said(&s, true, 100, 1_000)));
}

// A pause of the engine that the owner has lifted is no reason of this round's: the miss's sentence stands alone.
#[test]
fn a_pause_of_the_engine_the_owner_lifted_is_not_joined_to_the_miss_of_a_later_round() {
    let mut s = S::with(warm("opus"), None);
    measured(&mut s, 0, "a");
    s.hands_in(1_000, true);
    s.on(Event::Paused {
        by: Pauser::Engine,
        why: Some("An earlier reason.".to_string()),
        waits_for: Vec::new(),
        batch: None,
    });
    s.on(Event::Resumed);
    measured(&mut s, 100, "a");
    s.hands_in(1_000, true);
    assert_eq!(engine_pause(&s), Some(miss_said(&s, true, 100, 1_000)));
}

// The round of a work cancelled while it ran, whose run was abandoned, has come back after the work ended: a work that
// ended takes no pause of the engine, and the round's end is taken all the same.
#[test]
fn a_miss_of_a_round_whose_work_was_cancelled_pauses_nothing() {
    let mut s = S::with(warm("opus"), None);
    measured(&mut s, 0, "a");
    s.hands_in(1_000, true);
    let (run, _) = s.round();
    measured(&mut s, 100, "a");
    s.began();
    s.on(Event::Cancelled { why: None });
    let spent = Spent {
        context_tokens: Some(1_000),
        ..Spent::NOTHING
    };
    s.on(Event::Returned {
        run,
        came: Came::hands_in(Vec::new()),
        spent,
    });
    // The round did miss, for a cause that pauses a work that has not ended: only that the work ended keeps the pause.
    let misses = s.driver.misses(s.work);
    assert!(
        matches!(misses.as_slice(), [miss] if miss.run == run && miss.fault()),
        "{misses:?}"
    );
    assert!(engine_pauses(&s).is_empty(), "{:?}", engine_pauses(&s));
    assert!(
        s.kept().records.returned.iter().any(|r| r.run == run),
        "the round's end was taken"
    );
}

#[test]
fn a_session_is_pinged_while_the_running_scope_the_engine_closed_as_it_opened_holds_the_work() {
    let (mut s, at) = waiting(warm("opus"));
    // The engine opens again on the work going on and closes the running scope until the owner has seen how things
    // stand: the work is held back while its item is outside the scope, and the session's cache is what the work has
    // already paid for.
    opened_again(&mut s, warm("opus"));
    assert_eq!(
        s.driver.wake().map(|wake| wake.at.0),
        Some(at),
        "the driver waits for the ping's time"
    );
    let todos = s.driver.tick(Time(at), None, None).unwrap();
    assert_eq!(pings(&s, &todos), [("engineer".to_string(), 0)]);
}

// The program of the rounds of an item pinned to none is the program of the account in use, whatever program the policy
// the engine opens with names: the accounts are the one source of it. Fails where the program the policy names is the
// one the engine goes on with, as the session of the engine's own program is then not kept warm and nothing wakes the
// driver for its ping. Milliseconds, in memory.
#[test]
fn the_program_a_policy_names_at_the_opening_does_not_decide_the_program_of_the_rounds_the_account_in_use_does() {
    let (mut s, at) = waiting(warm("opus"));
    assert_eq!(s.driver.accounts().in_use_program(), Some("claude"));
    opened_again(
        &mut s,
        Policy {
            program: Some("codex".to_string()),
            ..warm("opus")
        },
    );
    assert_eq!(
        s.driver.wake().map(|wake| wake.at.0),
        Some(at),
        "the session of the account in use's program is still kept warm"
    );
}

#[test]
fn a_session_whose_cache_let_it_go_unpinged_wakes_the_driver_no_more() {
    let mut s = S::warmed(warm("opus"));
    s.hands_in(100, true);
    s.asks(100);
    let life = kept_warm(&s)[0].life.0;
    // The engine was told no time while the cache kept the session: past its life, no ping is due, and the driver is
    // woken for none, however often it is told the time.
    for now in [life, life + 1, life + 2] {
        let todos = s.driver.tick(Time(now), None, None).unwrap();
        assert!(pings(&s, &todos).is_empty(), "a ping past the cache's life");
        assert_eq!(s.driver.wake(), None, "woken at {now} for a ping it will not give");
    }
}

#[test]
fn only_the_lines_the_work_can_come_back_to_and_none_while_a_round_of_its_own_line_is_under_way_are_kept_warm() {
    let mut s = S::warmed(warm("opus"));
    s.hands_in(100, true);
    s.hands_in(100, true);
    // The review's round is under way: its own line is not pinged, and the engineer's, which nothing the review writes
    // runs, is not a line the work can come back to.
    let (_, cell) = s.round();
    assert_eq!(cell, "review");
    s.began();
    assert!(kept_warm(&s).is_empty(), "a ping beside a round of its line");
    // The review waits on a tool's result: its line comes back, and the engineer's, which nothing the review writes
    // runs, does not.
    let ask = Ask::Tool {
        name: "read".to_string(),
        input: "code".to_string(),
    };
    s.ends(100, Came::asks(vec![ask]));
    let lines: Vec<String> = kept_warm(&s).into_iter().map(|k| k.due.line).collect();
    assert_eq!(lines, ["review"]);
}

/// The owner's remarks, which run the review's `look` cell of [`remarks`].
fn remark(text: &str) -> Event {
    Event::Wrote {
        block: "remarks".into(),
        by: Outsider::Person,
        content: text.to_string(),
        matters: true,
        value: None,
    }
}

/// The lines of the sessions kept warm, in the order of the walk.
fn lines_kept(s: &S) -> Vec<String> {
    kept_warm(s).into_iter().map(|k| k.due.line).collect()
}

/// A work of [`remarks`] whose engineer's build waits on a tool's result, with when that round ended.
fn awaiting_a_tool() -> (S, u64) {
    let mut s = S::warmed_on(remarks(), warm("opus"));
    s.hands_in(100, true);
    assert_eq!(s.round().1, "build");
    s.asks(100);
    let ended = s.clock;
    (s, ended)
}

#[test]
fn a_session_is_kept_warm_by_its_own_last_call_while_a_round_of_another_line_is_under_way() {
    let (mut s, build_ended) = awaiting_a_tool();
    // The owner's remarks run the review's look while the build waits on its tool, and it ends: the review's session,
    // called last as the round ended, is kept warm from that call, beside the engineer's, kept from its own.
    s.on(remark("one"));
    assert_eq!(s.round().1, "look");
    s.hands_in(100, true);
    let look_ended = s.clock;
    let kept = kept_warm(&s);
    assert_eq!(lines_kept(&s), ["engineer", "review"]);
    assert_eq!(
        kept[0].at.0,
        build_ended + 3_300_000,
        "55 minutes after the engineer's own last call"
    );
    assert_eq!(
        kept[1].at.0,
        look_ended + 3_300_000,
        "55 minutes after the review's own last call"
    );
    // A second remark runs the look again: a round of the review's line is under way, which has a last call of its
    // own. Its session is not pinged while its program runs, and the engineer's is kept warm by its own last call all
    // the same, as if the round were none.
    s.on(remark("two"));
    assert_eq!(s.round().1, "look");
    s.began();
    let kept = kept_warm(&s);
    assert_eq!(
        lines_kept(&s),
        ["engineer"],
        "the review's own line has its round under way"
    );
    assert_eq!(kept[0].at.0, build_ended + 3_300_000);
}

#[test]
fn a_ping_is_given_while_a_round_of_another_line_is_under_way() {
    let (mut s, build_ended) = awaiting_a_tool();
    s.on(remark("a remark"));
    s.began();
    // The engineer's ping falls due while the review's look is under way: it is given, and the review's own line,
    // whose round is under way, is not.
    let at = build_ended + 3_300_000;
    let todos = s.driver.tick(Time(at), None, None).unwrap();
    assert_eq!(pings(&s, &todos), [("engineer".to_string(), 0)]);
}

#[test]
fn a_round_of_another_line_begins_while_a_session_is_pinged() {
    let (mut s, build_ended) = awaiting_a_tool();
    let at = build_ended + 3_300_000;
    let todos = s.driver.tick(Time(at), None, None).unwrap();
    assert_eq!(pings(&s, &todos), [("engineer".to_string(), 0)]);
    s.clock = at;
    // The owner's remarks run the review's look while the engineer's session is pinged: its round begins at once, on
    // a line whose session the ping is not in.
    let rounds = s.kept().records.rounds.len();
    s.on(remark("a remark"));
    assert_eq!(
        s.kept().records.rounds.len(),
        rounds + 1,
        "the review's round was held by the ping"
    );
    assert_eq!(s.round().1, "look");
    // The ping ends beside it, and the review's round goes on.
    s.clock += 1_000;
    let read = Spent {
        took: Took {
            cached_tokens: 100,
            ..Took::NOTHING
        },
        context_tokens: Some(120),
        ..Spent::NOTHING
    };
    s.driver.happened(Time(s.clock), s.work, pinged(read, None)).unwrap();
    assert_eq!(s.round().1, "look");
}

/// A budget of a dollar for a work, where each letting-on of one the engine paused for it allows fifty cents more.
const BUDGET: Budget = Budget {
    work: 1_000_000,
    let_on: 500_000,
};

#[test]
fn no_session_of_a_work_the_engine_paused_for_spending_more_than_it_may_is_pinged() {
    let budget = Some(BUDGET);
    let mut s = S::warmed(warm_within("opus", budget));
    s.usd = 600_000;
    s.hands_in(100, true);
    s.asks(100);
    let at = kept_warm_on(&s, &warm_within("opus", budget))
        .first()
        .expect("a session kept warm")
        .at
        .0;
    // Its two rounds spent $1.20 of the $1.00 a work may spend, and the engine paused it for that: a ping counts in
    // the work's spend, and the budget is the refusal to let the work spend more.
    s.on(Event::Paused {
        by: Pauser::Engine,
        why: Some("it spent $1.20 of the $1.00 a work may spend".to_string()),
        waits_for: Vec::new(),
        batch: None,
    });
    let todos = s.driver.tick(Time(at), None, None).unwrap();
    assert!(pings(&s, &todos).is_empty(), "a ping of a work past its budget");
    assert!(s.driver.wake().is_none(), "nothing to wake for while it stands so");
    // Let on by the owner, who alone lets a work on, it is kept warm as any other.
    s.on(Event::Resumed);
    let todos = s.driver.tick(Time(at), None, None).unwrap();
    assert_eq!(pings(&s, &todos), [("engineer".to_string(), 0)]);
}

// A work whose flow never ends is held to no budget: paused by the engine for another reason while it has spent past
// what a work may, its sessions are pinged all the same, where a work of a flow that ends is not. Fails where the
// budget holds such a work. Microseconds.
#[test]
fn a_session_of_a_work_whose_flow_never_ends_is_pinged_whatever_it_spent() {
    let budget = Some(BUDGET);
    let pinged_after_a_pause = |flow: Compiled| {
        let mut s = S::warmed_on(flow, warm_within("opus", budget));
        s.usd = 600_000;
        s.hands_in(100, true);
        s.asks(100);
        let at = kept_warm_on(&s, &warm_within("opus", budget))
            .first()
            .expect("a session kept warm")
            .at
            .0;
        // Its two rounds spent $1.20 of the $1.00 a work may spend, and the engine paused it, for the host not answering.
        s.on(Event::Paused {
            by: Pauser::Engine,
            why: Some("the host did not answer".to_string()),
            waits_for: Vec::new(),
            batch: None,
        });
        let todos = s.driver.tick(Time(at), None, None).unwrap();
        pings(&s, &todos)
    };
    assert!(
        pinged_after_a_pause(flow()).is_empty(),
        "a work of a flow that ends is held to its budget"
    );
    assert_eq!(pinged_after_a_pause(endless()), [("engineer".to_string(), 0)]);
}

// What a work spent over the last 24 hours is given of a work whose flow never ends and of no other, judged by its own
// past days since it was added: nine whole days after ten, the four weeks after forty. Fails where a work of a flow that
// ends is given it, or the days are counted from another time than the work's adding. Microseconds.
#[test]
fn the_spend_of_the_last_24_hours_is_given_of_a_work_whose_flow_never_ends_from_the_days_since_it_was_added() {
    let day = 24 * 60 * 60 * 1000;
    let mut ends = S::warmed(warm("opus"));
    ends.usd = 600_000;
    ends.hands_in(100, true);
    assert_eq!(ends.driver.spent_lately(ends.work, Time(ends.clock)), None);
    let mut never = S::warmed_on(endless(), warm("opus"));
    never.usd = 600_000;
    never.hands_in(100, true);
    let lately = (never.driver.spent_lately(never.work, Time(never.clock))).expect("a work that never ends");
    assert_eq!((lately.usd_micros, lately.days), (600_000, 0));
    let added = never.driver.work(never.work).expect("the work").head.added.0;
    let after = |days: u64| (never.driver.spent_lately(never.work, Time(added + days * day))).expect("the work");
    assert_eq!(after(10).days, 9, "whole days since it was added");
    assert_eq!((after(40).days, after(40).usd_micros), (28, 0));
}

// A cost that is not known keeps no session from being pinged: the engine's pause of a work for a round whose cost is
// not known is the owner's to let on, and the cache a session holds is paid for whatever a round cost. Fails where a
// cost that is not known counts as being past the budget.
#[test]
fn a_session_of_a_work_the_engine_paused_is_pinged_where_a_round_of_it_has_a_cost_not_known() {
    let budget = Some(BUDGET);
    let mut s = S::warmed(warm_within("opus", budget));
    s.usd = 300_000;
    s.hands_in(100, true);
    let ask = Ask::Tool {
        name: "read".to_string(),
        input: "request".to_string(),
    };
    s.ends_having(Came::asks(vec![ask]), Spent::not_known());
    let at = kept_warm_on(&s, &warm_within("opus", budget))
        .first()
        .expect("a session kept warm")
        .at
        .0;
    s.on(Event::Paused {
        by: Pauser::Engine,
        why: Some("a round of it failed".to_string()),
        waits_for: Vec::new(),
        batch: None,
    });
    let todos = s.driver.tick(Time(at), None, None).unwrap();
    assert_eq!(
        pings(&s, &todos),
        [("engineer".to_string(), 0)],
        "a work whose cost is not all known is kept warm as one whose cost is"
    );
}

// A cost that is not known does not hide a total that is known to be past the bar: the work spent $1.20 of the $1.00 it
// may, in rounds whose cost is read, and one more round of it has a cost that is not known; the engine's pause for the
// budget still stops the pings. Fails where a cost not known makes the known total not count.
#[test]
fn no_session_of_a_work_past_its_budget_is_pinged_for_one_of_its_rounds_having_a_cost_not_known() {
    let budget = Some(BUDGET);
    let mut s = S::warmed(warm_within("opus", budget));
    s.usd = 1_200_000;
    s.hands_in(100, true);
    let ask = Ask::Tool {
        name: "read".to_string(),
        input: "request".to_string(),
    };
    s.ends_having(Came::asks(vec![ask]), Spent::not_known());
    let at = kept_warm_on(&s, &warm_within("opus", budget))
        .first()
        .expect("a session kept warm")
        .at
        .0;
    s.on(Event::Paused {
        by: Pauser::Engine,
        why: Some("it spent $1.20 of the $1.00 a work may spend".to_string()),
        waits_for: Vec::new(),
        batch: None,
    });
    let todos = s.driver.tick(Time(at), None, None).unwrap();
    assert!(
        pings(&s, &todos).is_empty(),
        "a ping of a work known to be past its budget"
    );
}

// The engine's pause of the works going on as it started is no refusal to let the work spend more, though the work has
// spent more than its budget while it went on: its session is kept warm. Fails where a pause in a batch is read as the
// pause for the budget.
#[test]
fn a_session_of_a_work_the_engine_paused_in_a_batch_as_it_started_is_pinged_though_it_spent_past_its_budget() {
    let budget = Some(BUDGET);
    let mut s = S::warmed(warm_within("opus", budget));
    s.usd = 600_000;
    s.hands_in(100, true);
    s.asks(100);
    let at = kept_warm_on(&s, &warm_within("opus", budget))
        .first()
        .expect("a session kept warm")
        .at
        .0;
    // The engine opens again on the work going on and pauses it in a batch, as it does at each start.
    opened_again(&mut s, warm_within("opus", budget));
    let todos = s.driver.tick(Time(at), None, None).unwrap();
    assert_eq!(pings(&s, &todos), [("engineer".to_string(), 0)]);
}

#[test]
fn a_session_of_a_work_the_engine_paused_within_what_a_letting_on_allowed_is_pinged() {
    let budget = Some(BUDGET);
    let mut s = S::warmed(warm_within("opus", budget));
    s.usd = 600_000;
    s.hands_in(100, true);
    s.asks(100);
    let at = kept_warm_on(&s, &warm_within("opus", budget))
        .first()
        .expect("a session kept warm")
        .at
        .0;
    // Its two rounds spent $1.20, past the dollar of its budget: the engine paused it for that, and the owner let it
    // on, which allows it fifty cents more.
    s.on(Event::Paused {
        by: Pauser::Engine,
        why: Some("it spent $1.20 of the $1.00 a work may spend".to_string()),
        waits_for: Vec::new(),
        batch: None,
    });
    s.on(Event::Resumed);
    // Paused by the engine again, for a round of it that failed, it is under the $1.50 it may now spend: its session
    // is kept warm, the pause being no refusal to let it spend more.
    s.on(Event::Paused {
        by: Pauser::Engine,
        why: Some("a round of it failed".to_string()),
        waits_for: Vec::new(),
        batch: None,
    });
    let todos = s.driver.tick(Time(at), None, None).unwrap();
    assert_eq!(pings(&s, &todos), [("engineer".to_string(), 0)]);
}

#[test]
fn no_session_is_pinged_at_all_where_the_owner_switched_keeping_them_warm_off() {
    // Under each hold a waiting session is otherwise pinged under: none, and the engine's opening again.
    for hold in ["none", "the engine's as it opened"] {
        let (mut s, at) = waiting(warm("opus"));
        s.driver
            .keep_warm(Time(s.clock), false)
            .expect("the owner switches it off");
        if hold == "the engine's as it opened" {
            opened_again(&mut s, warm("opus"));
        }
        assert!(!s.driver.keeping_warm(), "{hold}: the switch holds");
        let todos = s.driver.tick(Time(at), None, None).unwrap();
        assert!(pings(&s, &todos).is_empty(), "pinged while {hold} holds it");
        assert_eq!(
            s.driver.wake(),
            None,
            "woken for a ping it will not give while {hold} holds it"
        );
    }
}

#[test]
fn the_switch_of_keeping_sessions_warm_is_kept_and_a_ping_comes_once_it_is_switched_on_again() {
    let (mut s, at) = waiting(warm("opus"));
    assert!(s.driver.keeping_warm(), "kept warm until the owner switches it off");
    s.driver
        .keep_warm(Time(s.clock), false)
        .expect("the owner switches it off");
    // Opened again on the store, the engine keeps none warm: the switch is its own state, not a setting.
    opened_again(&mut s, warm("opus"));
    assert!(!s.driver.keeping_warm());
    assert!(s.driver.wake().is_none(), "nothing to wake for");
    let todos = s.driver.tick(Time(at), None, None).unwrap();
    assert!(pings(&s, &todos).is_empty());
    // Switched on again, the driver asks for the ping that is due and gives it at that time.
    s.driver
        .keep_warm(Time(s.clock), true)
        .expect("the owner switches it on");
    assert!(s.driver.keeping_warm());
    let wake = s.driver.wake().expect("the driver waits for a time");
    let todos = s.driver.tick(wake.at, None, None).unwrap();
    assert_eq!(pings(&s, &todos), [("engineer".to_string(), 0)]);
}

#[test]
fn the_wait_every_work_shares_stops_every_ping_until_a_check_finds_the_outside_well() {
    let (mut s, at) = waiting(warm("opus"));
    // Another work's round fails for a cause outside every work: no agent's round of any work begins until a check
    // finds the outside well, and a ping, which runs with the command line a round runs with, would fail as they do.
    let (other, run) = s.another();
    let failed = Event::Failed {
        run,
        why: "the network cannot be reached".to_string(),
        failure: decide::run::Failure::Offline,
        resets: None,
        hindrance: None,
        spent: Spent::NOTHING,
    };
    s.driver
        .happened(Time(s.clock), other, failed)
        .expect("the driver takes it");
    assert!(s.driver.outage().is_some_and(|outage| outage.holds()));
    assert!(!kept_warm(&s).is_empty(), "the session is kept warm all the same");
    let todos = s.driver.tick(Time(at), None, None).unwrap();
    assert!(pings(&s, &todos).is_empty(), "a ping while the agents' rounds wait");
    // A check finds the outside well: the round that met the wait goes first, in the slot its work kept, and the ping
    // waits for it as every other round does.
    let todos = (s.driver)
        .tick(
            Time(at + 1),
            Some(driver::Check {
                under: Some(ACCOUNT.to_string()),
                began: Time(at + 1),
                found: Found::Well,
            }),
            None,
        )
        .unwrap();
    assert!(
        pings(&s, &todos).is_empty(),
        "a ping before the round that goes first: {todos:?}"
    );
    assert!(
        (todos.iter()).any(|todo| todo.work == other && matches!(todo.effect, Effect::Round { .. })),
        "the round that met the wait goes first: {todos:?}"
    );
    // The round comes back: the wait is over, and the ping is given.
    let returned = Event::Returned {
        run,
        came: Came::hands_in(Vec::new()),
        spent: Spent::NOTHING,
    };
    (s.driver.happened(Time(at + 2), other, returned)).expect("the round comes back");
    let todos = s.driver.tick(Time(at + 3), None, None).unwrap();
    assert_eq!(pings(&s, &todos), [("engineer".to_string(), 0)]);
}

#[test]
fn no_ping_of_a_line_the_work_passed_for_good_while_its_pause_holds_it_at_another_lines_cell() {
    let mut s = S::warmed_on(two_lines(), warm("opus"));
    s.hands_in(100, true);
    // The engine pauses the work while the build's round is under way: having handed in, the work stands paused at the
    // look, a cell of the review's line, and nothing the review's cells write runs a cell of the engineer's.
    s.on(support::engine_pause("A round of another work failed."));
    s.hands_in(100, true);
    let shown = s.driver.view(s.work).expect("the work is shown").decision;
    assert!(
        matches!(&shown, Decision::Paused { cell } if cell.as_str() == "look"),
        "{shown:?}"
    );
    assert!(
        kept_warm(&s).is_empty(),
        "the engineer's line, which the work has passed for good, is pinged"
    );
}

#[test]
fn a_ping_that_compacted_the_session_while_the_work_rests_runs_no_cell() {
    let mut s = S::warmed(warm("opus"));
    // A person stops the build while the load runs: once the load has handed in, the work rests, its last round the
    // load's.
    s.on(Event::Wrote {
        block: "stop".into(),
        by: Outsider::Person,
        content: "Stop.".to_string(),
        matters: true,
        value: Some("yes".to_string()),
    });
    s.hands_in(100, true);
    let at = woken(&s);
    s.driver.tick(Time(at), None, None).unwrap();
    s.clock = at + 1_000;
    let compacted = Spent {
        compactions: 1,
        ..Spent::NOTHING
    };
    s.driver
        .happened(Time(s.clock), s.work, pinged(compacted, None))
        .unwrap();
    // Recording the compaction runs no cell. The work rests as it did.
    assert_eq!(s.sessions(), [("engineer".to_string(), Why::Compacted)]);
    let round = (s.driver.pending().iter()).any(|t| matches!(t.effect, Effect::Round { .. }) && t.work == s.work);
    assert!(!round, "a round is to be done for the compaction");
    assert_eq!(runs(&s, "load"), 1);
}

// A round that would begin while a ping of its line is under way begins once the ping has ended, after what the ping
// did to its session, so that it is filled as the session then stands: a compaction the ping made comes before it.
#[test]
fn a_round_due_while_its_lines_ping_is_under_way_begins_after_the_ping_and_what_it_did() {
    let mut s = S::warmed(warm("opus"));
    s.hands_in(100, true);
    s.asks(100);
    let at = woken(&s);
    s.driver.tick(Time(at), None, None).unwrap();
    s.clock = at;
    // The tool's result comes while the ping is under way: no round begins beside it.
    let rounds = s.kept().records.rounds.len();
    let call = s.kept().records.halted.last().expect("the build's call").halt;
    s.on(Event::Done {
        halt: call,
        result: "the request".to_string(),
    });
    assert_eq!(s.kept().records.rounds.len(), rounds, "a round began beside the ping");
    assert!(
        !(s.driver.pending().iter()).any(|t| matches!(t.effect, Effect::Round { .. })),
        "a round is to be done beside the ping"
    );
    // The ping ends, having compacted the session: the compaction is recorded, and the round begins after it.
    s.clock += 1_000;
    let compacted = Spent {
        compactions: 1,
        ..Spent::NOTHING
    };
    s.driver
        .happened(Time(s.clock), s.work, pinged(compacted, None))
        .unwrap();
    let kept = s.kept();
    let compaction = (kept.sessions.iter())
        .find(|session| session.why == Why::Compacted)
        .expect("the ping's compaction")
        .at;
    assert_eq!(
        kept.records.rounds.len(),
        rounds + 1,
        "the round begins once the ping has ended"
    );
    let round = kept.records.rounds.last().expect("the round");
    assert!(
        round.at > compaction,
        "the round began before the compaction it is filled after"
    );
}

// A round that goes on in its session is given beside its message the return before it, which the session has held
// only since; a round that begins its session holds none.
#[test]
fn a_round_that_goes_on_in_its_session_has_the_return_before_it_and_one_that_begins_it_none() {
    let mut s = S::new();
    let (load, _) = s.round();
    s.hands_in(100, true);
    let (build, cell) = s.round();
    assert_eq!(cell, "build");
    let held = s.driver.work(s.work).expect("the work");
    let back = driver::history::last_return(held.flow, held.work, "engineer", build, 1);
    let handed = match back {
        Some(work::Back::Returned { handed, .. }) => handed.iter().map(|h| h.content.as_str()).collect::<Vec<_>>(),
        other => panic!("the load's return: {other:?}"),
    };
    assert_eq!(handed, ["the context"]);
    let first = driver::history::last_return(held.flow, held.work, "engineer", load, 1);
    assert_eq!(first, None, "the load began the session");
}

/// What a ping that read the engineer's session from the cache took.
fn read_the_session() -> Spent {
    Spent {
        took: Took {
            cached_tokens: 100,
            ..Took::NOTHING
        },
        context_tokens: Some(120),
        ..Spent::NOTHING
    }
}

// A session is pinged by its own last call as often as a wait is worth (`Warm::unmeasured_pings`, nothing in these
// works reporting what its calls cost), whatever the work's other lines run. The engineer's session waits on a tool's
// call while the review's round stays under way through every ping: each ping is due 55 minutes after the session's
// own last call, which the ping before it is, and a third is not given; the same pings as
// `a_line_that_waits_has_its_session_pinged_before_the_cache_lets_it_go_as_often_as_a_wait_is_worth` gives with no
// round beside them.
#[test]
fn a_session_beside_a_round_of_another_line_is_pinged_as_often_as_a_wait_is_worth_and_no_oftener() {
    let (mut s, build_ended) = awaiting_a_tool();
    s.on(remark("a remark"));
    assert_eq!(s.round().1, "look");
    s.began();
    let mut at = build_ended + 3_300_000;
    for ping in 1..=2 {
        assert_eq!(lines_kept(&s), ["engineer"], "before ping {ping}");
        assert_eq!(
            woken(&s),
            at,
            "ping {ping} is due 55 minutes after the session's own last call"
        );
        let todos = s.driver.tick(Time(at), None, None).unwrap();
        assert_eq!(
            pings(&s, &todos),
            [("engineer".to_string(), 0)],
            "ping {ping}, and none of the review's line, whose round is under way"
        );
        assert_eq!(
            s.round().1,
            "look",
            "the review's round is under way through ping {ping}"
        );
        s.clock = at + 5_000;
        let ended = pinged(read_the_session(), None);
        s.driver.happened(Time(s.clock), s.work, ended).unwrap();
        at = s.clock + 3_300_000;
    }
    assert_eq!(s.kept().pinged.len(), 2);
    assert!(
        lines_kept(&s).is_empty(),
        "as many pings as the wait is worth were sent"
    );
    let todos = s.driver.tick(Time(at), None, None).unwrap();
    assert!(pings(&s, &todos).is_empty(), "a third ping");
    assert_eq!(s.round().1, "look", "the review's round is still under way");
}

// A compaction by a ping is taken as it is without a round of another line (`a_ping_that_compacted_the_session_while_
// the_work_rests_runs_no_cell`): the session is recorded as reopened, and runs no cell. Beside a round of another line
// the ping changes nothing of that round: no round of the work begins beside it, and once it has ended the work goes
// on where it stood.
#[test]
fn a_ping_that_compacted_its_session_beside_a_round_of_another_line_leaves_that_round_alone() {
    let (mut s, build_ended) = awaiting_a_tool();
    s.on(remark("a remark"));
    s.began();
    let at = build_ended + 3_300_000;
    let todos = s.driver.tick(Time(at), None, None).unwrap();
    assert_eq!(pings(&s, &todos).len(), 1);
    s.clock = at + 1_000;
    let rounds = s.kept().records.rounds.len();
    let compacted = Spent {
        compactions: 1,
        ..Spent::NOTHING
    };
    let todos = s
        .driver
        .happened(Time(s.clock), s.work, pinged(compacted, None))
        .unwrap();
    assert!(
        s.sessions().contains(&("engineer".to_string(), Why::Compacted)),
        "the compaction is recorded: {:?}",
        s.sessions()
    );
    assert_eq!(
        s.kept().records.rounds.len(),
        rounds,
        "a round began beside the review's"
    );
    assert!(
        !todos
            .iter()
            .any(|t| matches!(t.effect, Effect::Round { .. } | Effect::Stop { .. })),
        "the ping's end did something to the round beside it: {todos:?}"
    );
    assert_eq!(s.round().1, "look");
    assert_eq!(runs(&s, "load"), 1, "the compaction ran no cell");
}

// A cancelled work has all its runs abandoned and has not ended while the round of another line that was under way when
// it was cancelled has not yet returned: with no ping held back by a round of the work under way, that the work was
// stopped is what keeps its sessions from being pinged. The cancel comes while the review's round is under way and the
// engineer's session is due: no ping is given as the round is stopped, nor after.
#[test]
fn no_session_of_a_cancelled_work_is_pinged_though_another_lines_round_was_under_way() {
    let (mut s, build_ended) = awaiting_a_tool();
    s.on(remark("a remark"));
    s.began();
    s.on(Event::Cancelled { why: None });
    let at = build_ended + 3_300_000;
    assert!(lines_kept(&s).is_empty(), "a session of a cancelled work is kept warm");
    let todos = s.driver.tick(Time(at), None, None).unwrap();
    assert!(pings(&s, &todos).is_empty(), "a ping of a cancelled work");
}

// A stop of the engine holds no call and no keep-warm ping: the round under way as the stop is asked for, which asks
// for a tool, has its call given, and the session that waits for its result is pinged when its ping is due, as with no
// stop, so that the cache the engine's next start goes on from is kept; the engine may not end while the ping is under
// way. Fails where a stop holds either, or lets the engine end with a ping under way. Milliseconds; no other test gives
// a call or a ping under a stop.
#[test]
fn a_stop_holds_neither_a_call_nor_a_ping() {
    let mut s = S::warmed(warm("opus"));
    s.hands_in(100, true);
    s.driver
        .ask_to_stop(Time(s.clock), false, store::OnRestart::Held)
        .expect("the stop is kept");
    s.asks(100);
    let calls = (s.driver.pending().iter())
        .filter(|t| t.work == s.work && matches!(t.effect, Effect::Halt { .. }))
        .count();
    assert_eq!(calls, 1, "the round's call is given under the stop");
    let at = woken(&s);
    let todos = s.driver.tick(Time(at), None, None).expect("the driver takes the time");
    assert_eq!(
        pings(&s, &todos),
        [("engineer".to_string(), 0)],
        "the waiting session is pinged under the stop"
    );
    assert!(!s.driver.may_end(), "a ping is under way");
    assert_eq!(
        s.driver.items_in_flight(),
        1,
        "the ping and tool belong to the same item"
    );
    let call = s.kept().records.halted.last().expect("the build's call").halt;
    s.clock = at;
    s.on(Event::Done {
        halt: call,
        result: "the request".to_string(),
    });
    assert_eq!(s.driver.items_in_flight(), 1, "the ping alone is still running");
    s.clock = at + 5_000;
    s.driver
        .happened(Time(s.clock), s.work, pinged(Spent::NOTHING, None))
        .unwrap();
    assert!(s.driver.may_end(), "nothing is under way once the ping has ended");
    assert_eq!(s.driver.items_in_flight(), 0);
}

// Settings put in force that give the model the line's session already runs on leave the session: no new session is
// begun and none is told of, so that a save of the settings that changes nothing a round runs on costs no cache of a
// session (principle `keep-what-was-paid-for`). Fails where every application begins a new session for every line.
#[test]
fn settings_put_in_force_that_keep_the_model_begin_no_new_session() {
    let mut s = S::on_flow(at_limit(), policy("opus"), None);
    s.hands_in(100, true);
    s.asks(100);
    s.clock += 1000;
    (s.driver)
        .apply_settings(Time(s.clock), applied("opus", "second"))
        .expect("the settings are put in force");
    assert!(s.sessions().is_empty(), "no new session: {:?}", s.sessions());
    assert!(session_said(&s).is_empty(), "no datum of one: {:?}", session_said(&s));
}
