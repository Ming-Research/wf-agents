//! What the driver's tests share: small flows, a store that fails where a test says, and a harness that plays
//! everything outside the driver and checks, after every call, what must always hold.
//!
//! What the harness checks after every call that the driver took:
//! - a separate SQLite connection to the same file sees the same items and main dependencies as the driver. An item
//!   with dependents has one of them as its main. A cancelled dependent is chosen only where every dependent is
//!   cancelled. Only items with dependents have a main.
//! - for each new work or changed revision, the harness compares the driver's work with a copy loaded from SQLite
//!   after applying the driver's flow readings (principle `state-from-records`). It fills missing result text in
//!   the copy from memory only when the store policy allows that text to be omitted. Every result the store must
//!   keep has to be present in SQLite and match the driver's result.
//! - no call leaves a main dependency going round that did not before, by walking what each item depends on apart from
//!   the store's own working out;
//! - the store already holds the basis for what the driver gives to be done;
//! - a batch gives each call and round at most once; a later step can reissue a call whose result is still missing,
//!   and after a restart a recorded round can be given again once it has its results;
//! - outstanding dispatches match [`Driver::pending`] plus the calls the records show are needed before a round can
//!   begin; a call already dispatched can still await its result while the work is paused;
//! - no work has two rounds under way (property `one-round-of-a-work-at-a-time`);
//! - what each work does next agrees with what is to be done for it. After a call no run is left to abandon. A run
//!   can be left to start if a gate holds it. A work can be `Busy` while a recorded round is out, is being stopped or
//!   is waiting for results lost at restart. A paused work begins only rounds for what the owner said to its cell
//!   and gives none of those rounds again after they failed;
//! - the latest time the items of each project stopped depending on each item, as the driver keeps it, is what a pass
//!   over every change of every item gives;
//! - the dependencies block of every work that has not ended says whether the items its item depends on have all
//!   ended, and its text names those still waited for; the block of a work that has ended was not
//!   written after it ended; no work began a run while its block said it waited, where its flow holds it for them, nor
//!   merged while an item it depends on had not ended; and a work never let on has started no run;
//! - no call begins a round that takes a slot of a project and leaves more such rounds of the project's works under way
//!   than the project has slots, so more are under way only where its slots were made fewer under them; the driver
//!   says how many each project has and how many of each are taken; no work waits for a slot while one of its project
//!   is free; and the driver counts the works that stand paused in a batch, by who pressed it, as the store's records
//!   give them, which are the works' records the driver holds, found equal to the store's as above.
//!
//! When a test ends normally with checking on and the driver still running, the harness repeats the same
//! comparison for every work, including those at the same revision as their last check.
//!
//! When the driver says it stopped, the harness checks that what it says was kept is what the store holds.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use decide::{BlockId, Cause, Decision, End, HaltId, Holder, Maker, Outsider, Pauser, RunId, Seq, Waited};
use driver::{
    Asked, Check, Children, Crowded, DEPENDENCIES, Driver, Failed, Fault, FirstWrite, Found, MERGED, NewItem, READY,
    Todo, WAITING,
};
use engine::{Ask, Back, Came, Effect, Event, Given, Halt, Handed, Moment, Spent, Time, Took, Work};
use flow::{Compiled, Has, Kind, Source, compile};
use rusqlite::Connection;
use rusqlite::types::Value;
use store::{First, Item, ItemChange, ItemNumber, Storage, Store, WorkHead, WorkNumber};
use tempfile::TempDir;

/// The time of the first thing a test does.
pub const START: u64 = 1_800_000_000_000;

/// The title of a home added for an item a test adds with no place, and of a project's root.
const HOME_TITLE: &str = "home";

/// What the engine has: the driver's own sources outside a work, the owner's answers and the item's conversation; the
/// owner's words to a cell of its own, which the flows of works kept before a line took the owner's messages have, so
/// that a test can make such a work; and the act `merge`.
pub fn has() -> Has {
    Has {
        sources: [
            DEPENDENCIES.to_string(),
            driver::RUNNING.to_string(),
            driver::START.to_string(),
            "main".to_string(),
            flow::ANSWER.to_string(),
            flow::WORDS.to_string(),
            flow::CONVERSATION.to_string(),
        ]
        .into(),
        acts: ["merge".to_string(), "start".to_string()].into(),
        ..Default::default()
    }
}

/// The words the engine says to the owner, as the files beside the repository's flows have them: what a flow compiled
/// without them says in their places is nothing, as the engine refuses to start on. Beside them, the files of the acts
/// that end a work, which say so: a cell of the act `merge` ends its work, as the merge of the repository's flows does.
pub fn beside() -> BTreeMap<String, String> {
    [
        (
            flow::waits_file(),
            include_str!("../../../../../flow/agents/waits.toml").to_string(),
        ),
        (
            flow::act_file("merge"),
            include_str!("../../../../../flow/agents/acts/merge.toml").to_string(),
        ),
        (
            flow::act_file("deliver"),
            include_str!("../../../../../flow/agents/acts/deliver.toml").to_string(),
        ),
        (
            flow::act_file("conclude"),
            include_str!("../../../../../flow/agents/acts/conclude.toml").to_string(),
        ),
    ]
    .into()
}

/// The words beside the flows, with these files of a flow, each by its path.
pub fn beside_with(parts: &[(&str, &str)]) -> BTreeMap<String, String> {
    let mut files = beside();
    files.extend(test_support::texts(parts));
    files
}

/// A flow compiled from the text of its `flow.toml`, of its other files by their paths (its lines, blocks and tests)
/// and of its cells by their ids, beside it the words the engine says to the owner, as beside the repository's flows.
pub fn compiled(flow: &str, parts: &[(&str, &str)], cells: &[(&str, &str)]) -> Compiled {
    let source = Source {
        flow: flow.to_string(),
        cells: test_support::texts(cells),
        files: beside_with(parts),
    };
    compile(&source, &has()).expect("the definition compiles")
}

/// The owner's messages to each line, as the repository's file beside the flows defines them, which a cell that asks
/// the owner watches so that the owner can speak to it.
pub const OWNER_MESSAGES: (&str, &str) = (
    "../data/of_a_line/owner_messages.toml",
    include_str!("../../../../../flow/data/of_a_line/owner_messages.toml"),
);

/// The block the driver writes as the owner starts a work, which runs the first cell of each flow.
pub const START_BLOCK: (&str, &str) = (
    "blocks/start.toml",
    "from = \"start\"\nwrites = { text = \"The owner started the work.\" }\n",
);

/// The dependencies block, which the driver writes.
pub const DEPENDENCIES_BLOCK: (&str, &str) = (
    "blocks/deps.toml",
    "values = [\"waiting\", \"merged\"]\nfrom = \"dependencies\"\n\
     writes = { merged = \"Every item this one depends on has merged.\", \
     waiting = \"Waits for the items below that are open.\", none = \"It depends on no item.\", \
     item = '{item} \"{title}\": {state}', item_untitled = '{item}: {state}', state_merged = \"merged\", \
     state_completed = \"completed without changes\", state_cancelled = \"cancelled\", state_open = \"open\" }\n",
);

/// The block the driver writes as the item of a work comes to run or stops running, which holds back the work's rounds
/// while it says the item does not run.
pub const RUNNING_BLOCK: (&str, &str) = (
    "blocks/running.toml",
    "values = [\"running\", \"on_hold\", \"out\"]\ndefault = \"running\"\nfrom = \"running\"\nholds_rounds = true\n\
     writes = { running = \"The item runs.\", on_hold = \"On hold by the hold of {item}: {reason}\", \
     out = \"The item is outside the running scope.\" }\n",
);

/// The named test the first cell of a flow waits on: that every item the work's item depends on has ended.
pub const READY_TEST: (&str, &str) = (
    "tests/ready.toml",
    "says = \"Every item this one depends on has merged\"\nkind = \"all\"\nreads = [\"deps\"]\nis = \"merged\"\n",
);

/// A writer that waits for the items its item depends on to have merged, and reads a request and the opinions on what
/// it wrote; a judge that writes opinions for it and a verdict, a choice, yes until it is written; and the merge, the
/// engine's own cell, which waits while the verdict is no.
/// Returns may be sent back twice, a run may make three calls, and a cell may go round three times.
pub fn judged() -> Compiled {
    judged_as(["write", "judge", "merge"], "")
}

/// The flow [`judged`] with its cells under these ids, in the order of the flow's cells, and this table of earlier ids,
/// which is written beside them.
pub fn judged_as(ids: [&str; 3], earlier: &str) -> Compiled {
    let flow = format!(
        r#"
        name = "judged"
        order = ["{}", "{}", "{}"]
        {earlier}
        [limits]
        runs = 3
        returns = 2
        calls = 3
        leaves = 3
    "#,
        ids[0], ids[1], ids[2]
    );
    let parts = [
        ("lines/main.toml", ""),
        ("lines/other.toml", ""),
        ("blocks/request.toml", "from = \"owner\"\n"),
        ("blocks/opinions.toml", "from = \"owner\"\n"),
        ("blocks/text.toml", ""),
        (
            "blocks/verdict.toml",
            "values = [\"yes\", \"no\"]\ndefault = \"yes\"\nfrom = \"owner\"\n",
        ),
        ("blocks/merged.toml", "shown = true\n"),
        START_BLOCK,
        DEPENDENCIES_BLOCK,
        RUNNING_BLOCK,
        READY_TEST,
    ];
    let write = r#"
        title = "Write"
        kind = "agent"
        line = "main"
        task = "Write the text the request asks for."
        requires = { test = "ready" }
        watches = ["start", "request", "opinions"]
        outputs = ["text"]

        [kinds]
        start = "last_and_latest"
        request = "last_and_latest"
        opinions = "last_and_latest"
    "#;
    let judge = r#"
        title = "Judge"
        kind = "agent"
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
        requires = { verdict = "yes" }
        watches = ["text", "verdict"]
        outputs = ["merged"]
    "#;
    compiled(&flow, &parts, &[(ids[0], write), (ids[1], judge), (ids[2], merge)])
}

/// A draft that waits for the items its item depends on to have merged and is run by the owner's start and a request,
/// and the merge.
pub fn short() -> Compiled {
    short_as(["draft", "merge"], "")
}

/// The flow [`short`] with its cells under these ids and this table of earlier ids.
pub fn short_as(ids: [&str; 2], earlier: &str) -> Compiled {
    let flow = format!(
        r#"
        name = "short"
        order = ["{}", "{}"]
        {earlier}
        [limits]
        runs = 2
        returns = 2
        calls = 3
        leaves = 3
    "#,
        ids[0], ids[1]
    );
    let parts = [
        ("lines/main.toml", ""),
        ("blocks/request.toml", "from = \"owner\"\n"),
        ("blocks/plan.toml", ""),
        ("blocks/merged.toml", "shown = true\n"),
        START_BLOCK,
        DEPENDENCIES_BLOCK,
        RUNNING_BLOCK,
        READY_TEST,
    ];
    let draft = r#"
        title = "Draft"
        kind = "agent"
        line = "main"
        task = "Draft the plan from the request."
        requires = { test = "ready" }
        watches = ["start", "request"]
        outputs = ["plan"]

        [kinds]
        start = "last_and_latest"
        request = "last_and_latest"
    "#;
    let merge = r#"
        title = "Merge"
        kind = "engine"
        act = "merge"
        watches = ["plan"]
        outputs = ["merged"]
    "#;
    compiled(&flow, &parts, &[(ids[0], draft), (ids[1], merge)])
}

/// A writer, run by the owner's start and a request, and the merge, with no dependencies block: a work on it does not
/// wait for other items, and runs while its item is in the running scope and not on hold, as a work of every flow does.
pub fn plain() -> Compiled {
    plain_as(["write", "merge"], "")
}

/// The flow [`plain`] with its two cells under these ids, in the order of the flow's cells, and this table of earlier
/// ids, which is written beside them.
pub fn plain_as(ids: [&str; 2], earlier: &str) -> Compiled {
    let flow = format!(
        r#"
        name = "plain"
        order = ["{}", "{}"]
        {earlier}
        [limits]
        runs = 2
        returns = 2
        calls = 3
        leaves = 3
    "#,
        ids[0], ids[1]
    );
    let parts = [
        ("lines/main.toml", ""),
        ("blocks/request.toml", "from = \"owner\"\n"),
        ("blocks/text.toml", ""),
        ("blocks/merged.toml", "shown = true\n"),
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
    let merge = r#"
        title = "Merge"
        kind = "engine"
        act = "merge"
        watches = ["text"]
        outputs = ["merged"]
    "#;
    compiled(&flow, &parts, &[(ids[0], write), (ids[1], merge)])
}

/// A flow whose first cell is the engine's act that starts a work, which makes the work's branch, and then the merge:
/// the flow of a work whose item may continue a branch or a pull request. It is not among [`flows`], and a test that
/// needs it opens the driver on it.
pub fn placing() -> Compiled {
    let flow = r#"
        name = "placing"
        order = ["place", "merge"]
        [limits]
        runs = 2
        returns = 2
        calls = 3
        leaves = 3
    "#;
    let parts = [
        ("lines/main.toml", ""),
        ("blocks/place.toml", "shown = true\n"),
        ("blocks/merged.toml", "shown = true\n"),
        START_BLOCK,
        RUNNING_BLOCK,
    ];
    let place = r#"
        title = "Place"
        kind = "engine"
        act = "start"
        watches = ["start"]
        outputs = ["place"]
    "#;
    let merge = r#"
        title = "Merge"
        kind = "engine"
        act = "merge"
        watches = ["place"]
        outputs = ["merged"]
    "#;
    compiled(flow, &parts, &[("place", place), ("merge", merge)])
}

/// A flow whose block of the driver's source `start` is a choice, which no flow the engine runs has: what begins a work
/// is written with no value, so that every first letting on of a work of this flow is refused. It is compiled without
/// the checks the engine runs before it runs a flow ([`driver::faults`]), which refuse it.
pub fn choosing() -> Compiled {
    let flow = r#"
        name = "choosing"
        order = ["place", "merge"]
        [limits]
        runs = 2
        returns = 2
        calls = 3
        leaves = 3
    "#;
    let parts = [
        ("lines/main.toml", ""),
        ("blocks/place.toml", "shown = true\n"),
        ("blocks/merged.toml", "shown = true\n"),
        (
            "blocks/start.toml",
            "values = [\"go\", \"stay\"]\ndefault = \"go\"\nfrom = \"start\"\n\
             writes = { text = \"The owner started the work.\" }\n",
        ),
        RUNNING_BLOCK,
    ];
    let place = r#"
        title = "Place"
        kind = "engine"
        act = "start"
        watches = ["start"]
        outputs = ["place"]
    "#;
    let merge = r#"
        title = "Merge"
        kind = "engine"
        act = "merge"
        watches = ["place"]
        outputs = ["merged"]
    "#;
    compiled(flow, &parts, &[("place", place), ("merge", merge)])
}

/// Every flow the driver is given.
pub fn flows() -> Vec<Compiled> {
    vec![judged(), short(), plain()]
}

/// The flows of [`flows`] but the plain one, with their cells under ids a table of earlier ids may renumber, which the
/// history of `stops.rs` is played on until it moves its works.
pub fn numbered_flows() -> Vec<Compiled> {
    vec![judged_as(["W1", "J1", "M1"], ""), short_as(["D1", "M1"], "")]
}

/// The flows of [`numbered_flows`] as a later version of them: the judge and the draft each move to a stage of their
/// own and so are renumbered, and nothing else differs, so that a work runs on as it would have on the first version.
pub fn renumbered_flows() -> Vec<Compiled> {
    vec![
        judged_as(["W1", "R1", "M1"], r#"earlier_ids = [{ ids = { J1 = "R1" } }]"#),
        short_as(["S1", "M1"], r#"earlier_ids = [{ ids = { D1 = "S1" } }]"#),
    ]
}

/// The outside flow as the repository defines it, compiled against what the engine has for it: the driver's source of
/// the dependencies, the overseer's, and the act `complete`.
pub fn outside() -> Compiled {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow/outside");
    let source = flow::read(&dir).expect("the outside flow is read");
    let has = Has {
        sources: [
            DEPENDENCIES.to_string(),
            driver::RUNNING.to_string(),
            "overseer".to_string(),
        ]
        .into(),
        texts: driver::texts(),
        acts: ["complete".to_string()].into(),
        ..Default::default()
    };
    flow::compile(&source, &has).expect("the outside flow compiles")
}

/// The flow of a deliverable item and the name of the flow of the homes the items of a test stand under, as the
/// repository defines them, each compiled once for the process (crate `repo_flows`).
pub use repo_flows::{HOME, deliver};

/// These flows, with the flows of the homes and of deliverable items where they are not among them: every item a test
/// adds with no place stands under a home, and a test adds deliverable items as it does any other.
pub fn with_homes(mut flows: Vec<Compiled>) -> Vec<Compiled> {
    if !flows.iter().any(|flow| flow.name == "deliver") {
        flows.push(deliver());
    }
    if !flows.iter().any(|flow| flow.name == HOME) {
        flows.push(repo_flows::home());
    }
    flows
}

/// A database file in a directory of its own, which goes with it.
pub struct Db {
    _dir: TempDir,
    pub path: PathBuf,
    pub results_not_kept: BTreeSet<String>,
}

/// Where the system keeps files in memory, where it has such a place: a store there waits on no disk.
const IN_MEMORY: &str = "/dev/shm";

impl Db {
    /// A new file, in memory where the system keeps files there ([`IN_MEMORY`]): each history writes the store tens
    /// of thousands of times, each write waiting for the disk to hold it, and with the tests beside it doing the same
    /// a disk that gives no more stalls the writes of every test.
    pub fn new() -> Self {
        let in_memory = Path::new(IN_MEMORY);
        let dir = if in_memory.is_dir() {
            tempfile::tempdir_in(in_memory)
        } else {
            tempfile::tempdir()
        };
        let dir = dir.expect("a directory for the database");
        let path = dir.path().join("store.db");
        Self {
            _dir: dir,
            path,
            results_not_kept: BTreeSet::new(),
        }
    }

    /// A store on the file, opened anew.
    pub fn open(&self) -> Store {
        Store::open(&self.path)
            .expect("the store opens")
            .not_keeping_results_of(self.results_not_kept.clone())
    }
}

/// Every row of every table of the database, each table's rows in a fixed order: what the file holds.
pub fn dump(path: &Path) -> BTreeMap<String, Vec<Vec<String>>> {
    let db = Connection::open(path).expect("the database opens");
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

/// The rows that a dump of the tables holds more than an earlier dump of them, each table's: the tables only grow, so
/// every row of the earlier one stands in the later, as the test asserts. A table that did not grow is not among them.
pub fn appended(
    before: &BTreeMap<String, Vec<Vec<String>>>,
    after: &BTreeMap<String, Vec<Vec<String>>>,
) -> BTreeMap<String, Vec<Vec<String>>> {
    let mut more = BTreeMap::new();
    for (table, rows) in after {
        let mut rest = rows.clone();
        for row in before.get(table).map(Vec::as_slice).unwrap_or_default() {
            let at = rest
                .iter()
                .position(|kept| kept == row)
                .unwrap_or_else(|| panic!("a row of the table {table} was changed or removed: {row:?}"));
            rest.remove(at);
        }
        if !rest.is_empty() {
            more.insert(table.clone(), rest);
        }
    }
    more
}

/// A function of the store.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Add,
    Change,
    Items,
    Works,
    Load,
    Save,
    /// The turning off of the retired pause of everything.
    /// The keeping of a change of the running scope.
    Scope,
    /// The keeping of a batch of the tool `act` that closes pull requests.
    PullClosing,
    /// The keeping of a request a batch of the tool `act` makes of the overseer.
    OverseerRequest,
    /// The keeping of the overseer's words to a project's architect.
    OverseerWords,
}

/// Where the store of the tests fails.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plan {
    /// It does not.
    Never,
    /// The `n`th call of this function, or of any where none is named, counting from one, fails without doing
    /// anything; and so does every call after it when `on` is set.
    Fail { op: Option<Op>, n: usize, on: bool },
    /// The `n`th call of any function is done, and the process stops right after it: every later call fails.
    DieAfter { n: usize },
    /// The `n`th save of a work, counting from one, is refused as the store refuses a work that differs from the rows it
    /// keeps ([`divergence`]): nothing is saved and the store stays sound. Every other call is done.
    Diverge { n: usize },
    /// Every call is done, and the work of this number is read from the store without the times of what happened to it,
    /// as no store that checks what it keeps gives it: the engine cannot place its rounds.
    Untimed { work: WorkNumber },
    /// Every call is done but the keeping of the slots the driver opens with, which fails. It is not counted among the
    /// calls the other plans count.
    SlotsFail,
    /// Every call is done, but every change of observations asked together, which the store refuses each of as one of
    /// an observation it has none of, making none. It is not counted among the calls the other plans count.
    RefuseObservations,
}

/// What the store of the tests was asked, and what it is to do.
#[derive(Debug)]
pub struct Calls {
    pub plan: Plan,
    /// Each call since the plan was set, in order.
    pub ops: Vec<Op>,
    /// Whether a call failed as the plan said.
    pub failed: bool,
    /// Whether the process stopped, as the plan said.
    pub dead: bool,
    /// How many scopes were opened, and how many are open now.
    pub scopes: (usize, usize),
    /// How many works were loaded while a scope was open.
    pub loaded_in_scope: usize,
}

/// The fault the store of the tests gives when it fails.
pub fn failure() -> store::Fault {
    store::Fault::Database("the store of the tests fails here".to_string())
}

/// The fault the store gives for a work that differs from the rows it keeps: it saved nothing, and is sound.
pub fn divergence() -> store::Fault {
    store::Fault::Diverged {
        table: "moments",
        entry: store::Entry::At(decide::Seq(1)),
        how: store::Divergence::Changed,
    }
}

/// A real store on a file, which fails where its plan says.
pub struct Failing {
    store: Store,
    calls: Arc<Mutex<Calls>>,
}

impl Failing {
    pub fn new(store: Store) -> (Self, Arc<Mutex<Calls>>) {
        let calls = Arc::new(Mutex::new(Calls {
            plan: Plan::Never,
            ops: Vec::new(),
            failed: false,
            dead: false,
            scopes: (0, 0),
            loaded_in_scope: 0,
        }));
        let store = Self {
            store,
            calls: calls.clone(),
        };
        (store, calls)
    }

    /// Notes the call, and says whether it fails, or is done.
    fn call(&self, op: Op) -> Result<(), store::Fault> {
        let mut calls = self.calls.lock().expect("the calls are noted");
        if calls.dead {
            return Err(failure());
        }
        calls.ops.push(op);
        let nth = |c: &Calls, op: Option<Op>| c.ops.iter().filter(|o| op.is_none_or(|op| **o == op)).count();
        match calls.plan {
            Plan::Never => Ok(()),
            Plan::Fail { op: of, n, on } => {
                let fails = of.is_none_or(|of| of == op) && {
                    let count = nth(&calls, of);
                    count == n || (on && count > n)
                };
                if fails {
                    calls.failed = true;
                    Err(failure())
                } else {
                    Ok(())
                }
            }
            Plan::DieAfter { n } => {
                if nth(&calls, None) == n {
                    calls.dead = true;
                }
                Ok(())
            }
            Plan::Diverge { n } => {
                if op == Op::Save && nth(&calls, Some(Op::Save)) == n {
                    calls.failed = true;
                    return Err(divergence());
                }
                Ok(())
            }
            Plan::Untimed { .. } | Plan::SlotsFail | Plan::RefuseObservations => Ok(()),
        }
    }
}

impl Storage for Failing {
    fn add(
        &mut self,
        item: &First,
        flow: &str,
        at: Time,
        first: &Work,
        dependents: store::Dependents<'_>,
    ) -> Result<(ItemNumber, WorkNumber), store::Fault> {
        self.call(Op::Add)?;
        self.store.add(item, flow, at, first, dependents)
    }

    fn change(
        &mut self,
        at: Time,
        why: Option<&str>,
        changes: &[(ItemNumber, ItemChange)],
        works: &[(WorkNumber, &Work)],
        by: Option<&work::Actor>,
    ) -> Result<(), store::Fault> {
        self.call(Op::Change)?;
        self.store.change(at, why, changes, works, by)
    }

    fn items(&self) -> Result<Vec<Item>, store::Fault> {
        self.call(Op::Items)?;
        self.store.items()
    }

    fn mains(&self) -> Result<store::Mains, store::Fault> {
        self.store.mains()
    }

    fn works(&self) -> Result<Vec<WorkHead>, store::Fault> {
        self.call(Op::Works)?;
        self.store.works()
    }

    fn part(&self, work: WorkNumber, from: decide::Seq, to: decide::Seq) -> Result<Work, store::Fault> {
        self.store.part(work, from, to)
    }

    fn load(&self, work: WorkNumber) -> Result<Work, store::Fault> {
        self.call(Op::Load)?;
        {
            let mut calls = self.calls.lock().expect("the calls are noted");
            calls.loaded_in_scope += usize::from(calls.scopes.1 > 0);
        }
        let mut loaded = self.store.load(work)?;
        if self.calls.lock().expect("the calls are noted").plan == (Plan::Untimed { work }) {
            loaded.moments.clear();
        }
        Ok(loaded)
    }

    fn save(&mut self, work: WorkNumber, given: &Work) -> Result<(), store::Fault> {
        self.call(Op::Save)?;
        self.store.save(work, given)
    }

    fn results_not_kept(&self) -> &std::collections::BTreeSet<String> {
        self.store.results_not_kept()
    }

    fn open_scope(&mut self) -> Result<(), store::Fault> {
        self.store.open_scope()?;
        let mut calls = self.calls.lock().expect("the calls are noted");
        calls.scopes = (calls.scopes.0 + 1, calls.scopes.1 + 1);
        Ok(())
    }

    fn commit_scope(&mut self) -> Result<(), store::Fault> {
        self.store.commit_scope()?;
        self.calls.lock().expect("the calls are noted").scopes.1 -= 1;
        Ok(())
    }

    fn roll_back_scope(&mut self) -> Result<(), store::Fault> {
        self.store.roll_back_scope()?;
        self.calls.lock().expect("the calls are noted").scopes.1 -= 1;
        Ok(())
    }

    fn retired_pauses(&self) -> Result<Vec<store::RetiredPause>, store::Fault> {
        self.store.retired_pauses()
    }

    fn keeping_warm(&self) -> Result<bool, store::Fault> {
        self.store.keeping_warm()
    }

    fn keep_warm(&mut self, warm: bool, at: Time) -> Result<(), store::Fault> {
        self.store.keep_warm(warm, at)
    }

    fn moving_on(&self) -> Result<bool, store::Fault> {
        self.store.moving_on()
    }

    fn moving_on_changes(&self, limit: usize) -> Result<Vec<store::SwitchChange>, store::Fault> {
        self.store.moving_on_changes(limit)
    }

    fn set_moving_on(&mut self, moving: bool, at: Time) -> Result<(), store::Fault> {
        self.store.set_moving_on(moving, at)
    }

    fn architect_answers(&self) -> Result<bool, store::Fault> {
        self.store.architect_answers()
    }

    fn set_architect_answers(&mut self, answering: bool, at: Time) -> Result<(), store::Fault> {
        self.store.set_architect_answers(answering, at)
    }

    fn accounts(&self) -> Result<Vec<store::AccountRecord>, store::Fault> {
        self.store.accounts()
    }

    fn keep_account(&mut self, record: &store::AccountRecord) -> Result<(), store::Fault> {
        self.store.keep_account(record)
    }

    fn account_ceilings(&self) -> Result<Vec<(store::CeilingAccountId, store::AccountCeiling)>, store::Fault> {
        self.store.account_ceilings()
    }

    fn keep_account_ceiling(
        &mut self,
        ceiling: &store::AccountCeiling,
    ) -> Result<store::CeilingAccountId, store::Fault> {
        self.store.keep_account_ceiling(ceiling)
    }

    fn keep_ceiling_reading(
        &mut self,
        account: store::CeilingAccountId,
        window: &str,
        reading: &store::CeilingReading,
    ) -> Result<(), store::Fault> {
        self.store.keep_ceiling_reading(account, window, reading)
    }

    fn clear_account_ceiling(&mut self, account: &str, window: &str) -> Result<(), store::Fault> {
        self.store.clear_account_ceiling(account, window)
    }

    fn retained_provider_limits(&self) -> Result<Vec<store::RetainedProviderLimits>, store::Fault> {
        self.store.retained_provider_limits()
    }

    fn keep_retained_provider_limits(
        &mut self,
        account: store::CeilingAccountId,
        refusals: Option<&store::ProviderRefusals>,
    ) -> Result<(), store::Fault> {
        self.store.keep_retained_provider_limits(account, refusals)
    }

    fn keep_account_readings(&mut self, readings: &[store::AccountReading]) -> Result<(), store::Fault> {
        self.store.keep_account_readings(readings)
    }

    fn account_readings(&self, from: work::Time) -> Result<Vec<store::AccountReading>, store::Fault> {
        self.store.account_readings(from)
    }

    fn stops(&self) -> Result<Vec<store::StopRecord>, store::Fault> {
        self.store.stops()
    }

    fn keep_stop(&mut self, record: &store::StopRecord) -> Result<(), store::Fault> {
        self.store.keep_stop(record)
    }

    fn has_work_observation(&self, work: store::WorkNumber, text: &str) -> Result<bool, store::Fault> {
        self.store.has_work_observation(work, text)
    }

    fn add_observation(&mut self, new: &store::NewObservation, at: Time) -> Result<u64, store::Fault> {
        self.store.add_observation(new, at)
    }

    fn change_observations(
        &mut self,
        why: &str,
        changes: &[(u64, store::ObservationChange)],
        at: Time,
    ) -> Result<Result<Vec<bool>, Vec<store::NotMade>>, store::Fault> {
        if self.calls.lock().expect("the calls are noted").plan == Plan::RefuseObservations {
            let refused = (changes.iter().enumerate())
                .map(|(at, (observation, _))| store::NotMade {
                    at,
                    observation: *observation,
                    why: store::Refusal::NoSuchObservation,
                })
                .collect();
            return Ok(Err(refused));
        }
        self.store.change_observations(why, changes, at)
    }

    fn engine_observations(&self) -> Result<Vec<store::Observation>, store::Fault> {
        self.store.engine_observations()
    }

    fn observations_place(&self) -> Result<(u64, u64), store::Fault> {
        self.store.observations_place()
    }

    fn observations(&self, selection: &store::Selection) -> Result<store::Listing, store::Fault> {
        self.store.observations(selection)
    }

    fn talk_texts(&self, item: store::ItemNumber) -> Result<Vec<(u64, String)>, store::Fault> {
        self.store.talk_texts(item)
    }

    fn message_page(
        &self,
        project: &str,
        start: store::MessageCursor,
        filter: &store::MessageFilter,
    ) -> Result<store::MessagePage, store::Fault> {
        self.store.message_page(project, start, filter)
    }

    fn slots_set(&self) -> Result<Vec<store::SlotsRecord>, store::Fault> {
        self.store.slots_set()
    }

    fn keep_slots(&mut self, record: &store::SlotsRecord) -> Result<(), store::Fault> {
        {
            let mut calls = self.calls.lock().expect("the calls are noted");
            if calls.plan == Plan::SlotsFail {
                calls.failed = true;
                return Err(failure());
            }
        }
        self.store.keep_slots(record)
    }

    fn scope_since_cleared(&self) -> Result<Vec<store::ScopeRecord>, store::Fault> {
        self.store.scope_since_cleared()
    }

    fn keep_scope(&mut self, record: &store::ScopeRecord) -> Result<(), store::Fault> {
        self.call(Op::Scope)?;
        self.store.keep_scope(record)
    }

    fn keep_launch(&mut self, record: &store::LaunchRecord) -> Result<work::LaunchId, store::Fault> {
        self.store.keep_launch(record)
    }

    fn keep_settings_applied(&mut self, record: &store::AppliedRecord) -> Result<u64, store::Fault> {
        self.store.keep_settings_applied(record)
    }

    fn keep_launch_end(&mut self, end: &store::LaunchEnd) -> Result<(), store::Fault> {
        self.store.keep_launch_end(end)
    }

    fn keep_sample(&mut self, sample: &store::Sample) -> Result<(), store::Fault> {
        self.store.keep_sample(sample)
    }

    fn add_unfinished_update_observation(
        &mut self,
        new: &store::NewObservation,
        at: Time,
        update: &store::UnfinishedUpdate,
    ) -> Result<Option<u64>, store::Fault> {
        self.store.add_unfinished_update_observation(new, at, update)
    }

    fn add_behind_checkout_observation(
        &mut self,
        new: &store::NewObservation,
        at: Time,
        behind: &store::BehindCheckout,
    ) -> Result<Option<u64>, store::Fault> {
        self.store.add_behind_checkout_observation(new, at, behind)
    }

    fn add_slow_step_observation(
        &mut self,
        new: &store::NewObservation,
        at: Time,
        said: &store::SlowStep,
    ) -> Result<u64, store::Fault> {
        self.store.add_slow_step_observation(new, at, said)
    }

    fn add_loop_observation(
        &mut self,
        new: &store::NewObservation,
        at: work::Time,
        work: store::WorkNumber,
        line: &str,
        session: u32,
    ) -> Result<Option<u64>, store::Fault> {
        self.store.add_loop_observation(new, at, work, line, session)
    }

    fn add_load_observation(
        &mut self,
        new: &store::NewObservation,
        at: work::Time,
        machine: &str,
        kind: &str,
    ) -> Result<Option<u64>, store::Fault> {
        self.store.add_load_observation(new, at, machine, kind)
    }

    fn add_fast_request_observation(
        &mut self,
        new: &store::NewObservation,
        at: work::Time,
        key: &store::FastRequestKey,
        kept: &store::FastRequestKept,
    ) -> Result<u64, store::Fault> {
        self.store.add_fast_request_observation(new, at, key, kept)
    }

    fn fast_request_said(&self, key: &store::FastRequestKey) -> Result<Option<store::FastRequestSaid>, store::Fault> {
        self.store.fast_request_said(key)
    }

    fn add_machine_fault_observation(
        &mut self,
        new: &store::NewObservation,
        at: work::Time,
        key: &store::MachineFaultKey,
        failed_at: u64,
    ) -> Result<Option<u64>, store::Fault> {
        self.store.add_machine_fault_observation(new, at, key, failed_at)
    }

    fn add_unreadable_runners_observation(
        &mut self,
        new: &store::NewObservation,
        at: work::Time,
        machine: &str,
        layers: &[store::RunnerLayer],
    ) -> Result<Option<u64>, store::Fault> {
        self.store.add_unreadable_runners_observation(new, at, machine, layers)
    }

    fn unhandled_machine_faults(&self) -> Result<Vec<(store::MachineFaultKey, u64)>, store::Fault> {
        self.store.unhandled_machine_faults()
    }

    fn handled_machine_faults(&self) -> Result<Vec<(store::MachineFaultKey, u64)>, store::Fault> {
        self.store.handled_machine_faults()
    }

    fn machine_holds(&self) -> Result<Vec<store::MachineHold>, store::Fault> {
        self.store.machine_holds()
    }

    fn machine_holds_for(
        &self,
        work: store::WorkNumber,
        asking: &str,
    ) -> Result<Vec<store::MachineHold>, store::Fault> {
        self.store.machine_holds_for(work, asking)
    }

    fn keep_machine_hold(&mut self, hold: &store::MachineHold) -> Result<(), store::Fault> {
        self.store.keep_machine_hold(hold)
    }

    fn keep_turn_taken(&mut self, turn: &store::TurnTaken) -> Result<(), store::Fault> {
        self.store.keep_turn_taken(turn)
    }

    fn turns_without_end(&self, work: store::WorkNumber, asking: &str) -> Result<Vec<store::TurnTaken>, store::Fault> {
        self.store.turns_without_end(work, asking)
    }

    fn slow_steps_said(
        &self,
    ) -> Result<std::collections::BTreeMap<store::SlowStep, store::SlowStepSaid>, store::Fault> {
        self.store.slow_steps_said()
    }

    fn nightly_reads(&self) -> Result<Vec<store::NightlyRead>, store::Fault> {
        self.store.nightly_reads()
    }

    fn keep_declaration_reading(
        &mut self,
        read: &store::DeclarationReading,
        launch: work::LaunchId,
        at: work::Time,
        new: Option<&store::NewObservation>,
    ) -> Result<Option<u64>, store::Fault> {
        self.store.keep_declaration_reading(read, launch, at, new)
    }

    fn declaration_readings(&self, project: &str) -> Result<Vec<store::DeclarationRow>, store::Fault> {
        self.store.declaration_readings(project)
    }

    fn keep_nightly(&mut self, read: &store::NightlyRead) -> Result<(), store::Fault> {
        self.store.keep_nightly(read)
    }

    fn keep_main_readings(&mut self, run: &store::MainReadings) -> Result<Vec<work::timed::Reading>, store::Fault> {
        self.store.keep_main_readings(run)
    }

    fn main_readings(&self, commits: usize) -> Result<Vec<store::OfProject>, store::Fault> {
        self.store.main_readings(commits)
    }

    fn keep_nightly_list(&mut self, list: &store::NightlyList) -> Result<bool, store::Fault> {
        self.store.keep_nightly_list(list)
    }

    fn keep_flow(&mut self, kept: &store::KeptFlow) -> Result<(), store::Fault> {
        self.store.keep_flow(kept)
    }

    fn outlines(&self) -> Result<Vec<store::KeptOutline>, store::Fault> {
        self.store.outlines()
    }

    fn flow_file(&self, version: &str, path: &str) -> Result<Option<String>, store::Fault> {
        self.store.flow_file(version, path)
    }

    fn flow_block(&self, version: &str, block: &str) -> Result<Option<String>, store::Fault> {
        self.store.flow_block(version, block)
    }

    fn keep_pull_closing(&mut self, closing: &store::PullClosing) -> Result<(), store::Fault> {
        self.call(Op::PullClosing)?;
        self.store.keep_pull_closing(closing)
    }

    fn pull_closings(&self) -> Result<Vec<store::PullClosing>, store::Fault> {
        self.store.pull_closings()
    }

    fn keep_batch_outcome(
        &mut self,
        work: WorkNumber,
        call: decide::HaltId,
        outcome: &store::BatchOutcome,
    ) -> Result<(), store::Fault> {
        self.store.keep_batch_outcome(work, call, outcome)
    }

    fn batch_outcomes(
        &self,
        work: WorkNumber,
        calls: &[decide::HaltId],
    ) -> Result<std::collections::BTreeMap<decide::HaltId, store::BatchOutcome>, store::Fault> {
        self.store.batch_outcomes(work, calls)
    }

    fn project_notice(&self, project: &str) -> Result<Option<store::ProjectNotice>, store::Fault> {
        self.store.project_notice(project)
    }

    fn keep_project_notice(
        &mut self,
        by: &work::Actor,
        why: &str,
        at: work::Time,
        notice: &store::ProjectNotice,
    ) -> Result<(), store::Fault> {
        self.store.keep_project_notice(by, why, at, notice)
    }

    fn keep_overseer_request(&mut self, by: &work::Actor, words: &str, at: work::Time) -> Result<(), store::Fault> {
        self.call(Op::OverseerRequest)?;
        self.store.keep_overseer_request(by, words, at)
    }

    fn keep_overseer_words(
        &mut self,
        said: (&str, &work::Actor),
        after: u64,
        words: &str,
        at: work::Time,
    ) -> Result<Result<u64, store::PastLatest>, store::Fault> {
        self.call(Op::OverseerWords)?;
        self.store.keep_overseer_words(said, after, words, at)
    }
}

/// What opening the driver gives.
pub type Opened = Result<(Driver, Vec<Todo>), Fault>;

/// Opens a driver on the file, through the store of the tests, with every flow.
pub fn open_on(db: &Db, now: Time) -> (Opened, Arc<Mutex<Calls>>) {
    open_with_plan(db, Plan::Never, now)
}

/// Opens a driver on the file, through the store of the tests failing as the plan says from its first call.
pub fn open_with_plan(db: &Db, plan: Plan, now: Time) -> (Opened, Arc<Mutex<Calls>>) {
    open_on_flows(db, plan, flows(), now)
}

/// Opens a driver on the file with these flows, through the store of the tests failing as the plan says from its first
/// call, with as many slots of the tests' project as the tests that do not count them never fill ([`SLOTS`]).
pub fn open_on_flows(db: &Db, plan: Plan, flows: Vec<Compiled>, now: Time) -> (Opened, Arc<Mutex<Calls>>) {
    open_on_slots(db, plan, flows, slots_of(SLOTS), now)
}

/// Opens a driver on the file with these flows and the slots of each project, through the store of the tests failing as
/// the plan says from its first call.
pub fn open_on_slots(
    db: &Db,
    plan: Plan,
    flows: Vec<Compiled>,
    slots: BTreeMap<String, usize>,
    now: Time,
) -> (Opened, Arc<Mutex<Calls>>) {
    open_with_policy(db, plan, flows, slots, None, now)
}

/// Opens a driver as [`open_on_slots`] does, with this policy of the lines' sessions.
pub fn open_with_policy(
    db: &Db,
    plan: Plan,
    flows: Vec<Compiled>,
    slots: BTreeMap<String, usize>,
    policy: Option<driver::Policy>,
    now: Time,
) -> (Opened, Arc<Mutex<Calls>>) {
    if let Some(program) = policy.as_ref().and_then(|policy| policy.program.clone()) {
        take_an_account_of(&mut db.open(), &program);
    }
    let (store, calls) = Failing::new(db.open());
    calls.lock().expect("the calls are noted").plan = plan;
    // The flow of the homes the items of a store stand under, where the test brings none.
    let flows = with_homes(flows);
    (
        Driver::open(
            Box::new(store),
            flows,
            slots,
            policy,
            now,
            driver::Launch::new("test", &["claude", "codex"]),
        ),
        calls,
    )
}

/// What the driver is opened on where the rounds of an item pinned to none are to run with this program: the owner has
/// added an account for it and taken it, so that it is the account in use, the one source of the program of a round.
/// Nothing is kept where the store holds an account already.
pub fn take_an_account_of(store: &mut Store, program: &str) {
    if !store.accounts().expect("the accounts").is_empty() {
        return;
    }
    let record = |what, kind, program: Option<&str>| store::AccountRecord {
        name: IN_USE.to_string(),
        what,
        kind,
        program: program.map(str::to_string),
        at: Time(0),
        taker: store::AccountTaker::Owner,
        left_resets: None,
        left_ceiling: None,
    };
    for kept in [
        record(store::AccountAct::Added, Some(store::AccountKind::Token), Some(program)),
        record(store::AccountAct::Taken, None, None),
    ] {
        store.keep_account(&kept).expect("the account is kept");
    }
}

/// The name of the account [`take_an_account_of`] adds and takes.
pub const IN_USE: &str = "in-use";

/// The slots of the driver in the tests that do not count them: more than any of them has works.
pub const SLOTS: usize = 1000;

/// The slots of the tests' project, [`PROJECT`], this many, and of no other: the slots a test that names one number
/// gives the driver.
pub fn slots_of(slots: usize) -> BTreeMap<String, usize> {
    [(PROJECT.to_string(), slots)].into()
}

/// Everything the driver shows of itself, and everything the file holds: what a refusal must leave as it was.
#[derive(Debug, PartialEq)]
pub struct State {
    pub items: Vec<Item>,
    pub works: Vec<(WorkHead, Work)>,
    pub pending: Vec<Todo>,
    pub fault: Option<Fault>,
    pub file: BTreeMap<String, Vec<Vec<String>>>,
}

/// A key that orders what is to be done the same way however it came to be held.
pub fn key(todo: &Todo) -> String {
    format!("{todo:?}")
}

pub fn sorted(todos: &[Todo]) -> Vec<Todo> {
    let mut todos = todos.to_vec();
    todos.sort_by_key(key);
    todos
}

/// Checks that an invariant rejects a deliberately wrong input for the expected reason.
pub fn assert_check_fails(expected: &str, check: impl FnOnce()) {
    let panic =
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(check)).expect_err("the check accepted the input");
    let message = panic.downcast_ref::<String>().expect("the check gives a message");
    assert!(message.contains(expected), "unexpected check failure: {message}");
}

/// The project the tests' items belong to where a test names none.
pub const PROJECT: &str = "one";

/// An item to add with no first writes, of [`PROJECT`]: its work begins nothing until it is let on, its item opened in
/// the running scope ([`H::let_on`]).
pub fn new_item(title: &str, depends_on: &[ItemNumber], flow: &str) -> NewItem {
    NewItem {
        title: title.to_string(),
        level: Some("1".to_string()),
        default_level: "1".to_string(),
        project: PROJECT.to_string(),
        depends_on: depends_on.to_vec(),
        tags: Vec::new(),
        continues: None,
        flow: flow.to_string(),
        writes: Vec::new(),
        follow: false,
        under: Vec::new(),
        root: false,
    }
}

/// A first write by people.
/// What the engine refused, as a refusal of what happened to a work, which `failed` must be.
pub fn refusal(failed: Failed) -> engine::Refused {
    match failed {
        Failed::Refused { refused, .. } => refused,
        other => panic!("the driver did not refuse what happened to the work: {other:?}"),
    }
}

pub fn first_write(block: &str, value: Option<&str>) -> FirstWrite {
    FirstWrite {
        block: block.into(),
        content: format!("{block}, as first written"),
        value: value.map(str::to_string),
    }
}

/// The driver on a store of its own, and everything outside it: a clock, and what the driver gave to be done and was
/// not yet answered.
pub struct H {
    pub db: Db,
    /// None only while the process is stopped, between dropping the driver and opening it again.
    pub driver: Option<Driver>,
    /// What the store of the current driver was asked.
    pub calls: Arc<Mutex<Calls>>,
    /// A store opened on the same file, through which the tests read what is kept.
    pub reader: Store,
    /// The driver's clock.
    pub clock: u64,
    /// How many rounds have ended, so that what each took is told apart.
    pub ended: u64,
    /// What the driver gave to be done and was not yet answered.
    pub outstanding: Vec<Todo>,
    /// The outstanding reads whose reissue this process gave and whose saved basis was checked.
    reissued: BTreeSet<(WorkNumber, HaltId)>,
    /// The recorded rounds held back at opening until the reads they were given have results again.
    rounds_waiting_for_reads: BTreeMap<(WorkNumber, RunId), usize>,
    /// Every round and call the driver ever gave.
    pub ever: BTreeSet<String>,
    /// Every round and call answered.
    pub answered: BTreeSet<String>,
    /// Every stop of a round and withdrawal of a call the driver ever gave.
    pub undone: BTreeSet<String>,
    /// Whether every call is followed by the checks; a long run of histories checks only where it says.
    pub checking: bool,
    /// Whether the checks also hold what the driver keeps of every work at once, and the times it says that changed, to
    /// what reading every work whole gives: on in the tests that drive stops, outages and turns, where what holds every
    /// work changes, and off elsewhere, as reading every work whole at every call costs every test (CI runs 48013116918
    /// and 48013522457).
    pub checking_held: bool,
    /// The works a test made faulty behind the driver's back, whose decisions are not checked.
    pub faulty: BTreeSet<WorkNumber>,
    /// The items open as the driver was last opened again ([`H::reopen`]), which its opening closed.
    pub closed_at_start: BTreeSet<ItemNumber>,
    /// The flows the driver is opened with, each time.
    pub flows: Vec<Compiled>,
    /// The slots of each project the driver is opened with, each time, and was last given.
    pub slots: BTreeMap<String, usize>,
    /// The works that held a slot as the last check saw them, by the project of each: none where a call was made
    /// unchecked since, after which who came to hold a slot by the last call is not known.
    pub slot_holders: std::cell::RefCell<Option<BTreeMap<Option<String>, BTreeSet<WorkNumber>>>>,
    /// What makes the policy of the lines' sessions the driver is opened with, each time; none for no policy.
    pub policy: Option<fn() -> driver::Policy>,
    /// The main dependencies that go round, by the item depended on and its main dependent, as the last check found
    /// them: no call of the driver adds one ([`going_round`]).
    pub going_round: std::cell::RefCell<BTreeSet<(ItemNumber, ItemNumber)>>,
    /// What held every work at once as the last check found it, which what the driver says changed since is held to.
    pub held_before: std::cell::RefCell<Option<driver::HeldAll>>,
    /// Of each work, the driver's revision ([`Driver::revision`]) at which the check last found what the store holds of it
    /// equal to what the driver holds. A work whose revision is still that one is the same as it was then, and is not
    /// read from the store again; each call that changes a work gives it a revision never given before, and a driver
    /// opened anew gives every work one.
    pub verified: std::cell::RefCell<BTreeMap<WorkNumber, u64>>,
    /// The home of each item a test adds with no place, by the item ([`H::home_new`]): the root of its project for the
    /// first such item of a project, and a home of its own under that root for each later one, paused for good with a
    /// reason so that its work, which waits for the item, never ends. Its own, so that no item stands under a home that
    /// another item of the test reaches it through.
    pub homes: BTreeMap<ItemNumber, ItemNumber>,
    /// The works of those homes, which wait for the item each stands over like any work that waits for items.
    pub home_works: BTreeSet<WorkNumber>,
}

/// Each main dependency that goes round, by the item depended on and its main dependent: the main dependent is of the
/// project of the item and reaches the item through another dependent of it of that project, the way made of items not
/// in `cancelled`, and neither the main dependent nor the other is in it. Worked out here by walking what each item
/// depends on, apart from the store's own working out.
pub fn going_round(
    items: &[Item],
    cancelled: &BTreeSet<ItemNumber>,
    mains: &store::Mains,
) -> BTreeSet<(ItemNumber, ItemNumber)> {
    let project: BTreeMap<ItemNumber, Option<&str>> = items.iter().map(|i| (i.number, i.project.as_deref())).collect();
    let depends: BTreeMap<ItemNumber, &[ItemNumber]> =
        items.iter().map(|i| (i.number, i.depends_on.as_slice())).collect();
    let reaches = |from: ItemNumber, to: ItemNumber| {
        let mut seen = BTreeSet::new();
        let mut left = vec![from];
        while let Some(at) = left.pop() {
            for on in depends[&at] {
                if cancelled.contains(on) {
                    continue;
                }
                if *on == to {
                    return true;
                }
                if seen.insert(*on) {
                    left.push(*on);
                }
            }
        }
        false
    };
    (mains.iter())
        .filter(|(of, main)| {
            !cancelled.contains(*main)
                && project[*main] == project[*of]
                && items.iter().any(|other| {
                    other.number != **main
                        && !cancelled.contains(&other.number)
                        && other.depends_on.contains(of)
                        && project[&other.number] == project[*of]
                        && reaches(**main, other.number)
                })
        })
        .map(|(of, main)| (*of, *main))
        .collect()
}

/// What the driver answered to a call that the store of the tests may have stopped.
pub enum Outcome<T> {
    /// It did what it was asked.
    Done(T),
    /// It was stopped, keeping what it was asked or not.
    Stopped { kept: bool },
}

/// The work the driver lists, whole: a settled one is read by naming it.
pub fn read<'a>(d: &'a Driver, listed: &driver::Listed<'a>) -> driver::Kept<'a> {
    (listed.kept.or_else(|| d.work(listed.head.number))).expect("the records of a work of the driver are read")
}

/// Every work of the driver, whole.
pub fn every(d: &Driver) -> impl Iterator<Item = driver::Kept<'_>> {
    d.works().map(|listed| read(d, &listed))
}

/// Repeats [`H::holds_what_the_driver_does`] for every work when the test ends, including works at the same
/// revision as their last check.
impl Drop for H {
    fn drop(&mut self) {
        let Some(driver) = &self.driver else {
            return;
        };
        if std::thread::panicking() || !self.checking || self.dead() || driver.fault().is_some() {
            return;
        }
        let numbers: Vec<WorkNumber> = driver.works().map(|k| k.head.number).collect();
        for number in numbers {
            self.holds_what_the_driver_does(
                number,
                "the test ended with the store holding other than the driver of work",
            );
        }
    }
}

impl H {
    /// The driver opened on an empty store, with every flow: it has nothing to do.
    pub fn new() -> Self {
        Self::with(flows())
    }

    /// The driver opened on an empty store, with these flows: it has nothing to do.
    pub fn with(flows: Vec<Compiled>) -> Self {
        Self::with_slots(flows, SLOTS)
    }

    /// The driver opened on an empty store, with these flows and this many slots of the tests' project: it has nothing to
    /// do.
    pub fn with_slots(flows: Vec<Compiled>, slots: usize) -> Self {
        Self::with_policy(flows, slots, None)
    }

    /// The driver opened on an empty store, with these flows and the slots of each project: it has nothing to do.
    pub fn with_slots_of(flows: Vec<Compiled>, slots: BTreeMap<String, usize>) -> Self {
        Self::with_project_slots(flows, slots, None)
    }

    /// The driver opened on an empty store, with these flows, this many slots of the tests' project and the policy this
    /// makes, each time it is opened: it has nothing to do.
    pub fn with_policy(flows: Vec<Compiled>, slots: usize, policy: Option<fn() -> driver::Policy>) -> Self {
        Self::with_project_slots(flows, slots_of(slots), policy)
    }

    /// The driver opened on an empty store, with these flows, the slots of each project and the policy this makes, each
    /// time it is opened: it has nothing to do.
    pub fn with_project_slots(
        flows: Vec<Compiled>,
        slots: BTreeMap<String, usize>,
        policy: Option<fn() -> driver::Policy>,
    ) -> Self {
        Self::with_db(Db::new(), flows, slots, policy)
    }

    /// Opens the harness on the given empty database, with its settings for this and later openings.
    pub fn with_db(
        db: Db,
        flows: Vec<Compiled>,
        slots: BTreeMap<String, usize>,
        policy: Option<fn() -> driver::Policy>,
    ) -> Self {
        Self::with_db_and_policy(db, flows, slots, policy)
    }

    fn with_db_and_policy(
        db: Db,
        mut flows: Vec<Compiled>,
        slots: BTreeMap<String, usize>,
        policy: Option<fn() -> driver::Policy>,
    ) -> Self {
        // The flow of the item every other stands under, where a test brings none.
        flows = with_homes(flows);
        let made = policy.map(|make| make());
        let (opened, calls) = open_with_policy(&db, Plan::Never, flows.clone(), slots.clone(), made, Time(START));
        let (driver, todos) = opened.expect("the driver opens");
        assert_eq!(todos, vec![], "the driver has something to do on an empty store");
        let reader = db.open();
        Self {
            db,
            driver: Some(driver),
            calls,
            reader,
            clock: START,
            ended: 0,
            outstanding: Vec::new(),
            reissued: BTreeSet::new(),
            rounds_waiting_for_reads: BTreeMap::new(),
            ever: BTreeSet::new(),
            answered: BTreeSet::new(),
            undone: BTreeSet::new(),
            checking: true,
            checking_held: false,
            faulty: BTreeSet::new(),
            closed_at_start: BTreeSet::new(),
            flows,
            slots,
            slot_holders: std::cell::RefCell::new(Some(BTreeMap::new())),
            policy,
            going_round: std::cell::RefCell::new(BTreeSet::new()),
            held_before: std::cell::RefCell::new(None),
            verified: std::cell::RefCell::new(BTreeMap::new()),
            homes: BTreeMap::new(),
            home_works: BTreeSet::new(),
        }
    }

    pub fn d(&self) -> &Driver {
        self.driver.as_ref().expect("the driver is open")
    }

    /// The accounts the engine took at a usage limit, newest first, each with the account it left.
    pub fn engine_moves(&self) -> Vec<driver::Moved> {
        (self.d().moves_since(Time(0)))
            .filter(|moved| moved.by == store::AccountTaker::Engine)
            .collect()
    }

    /// The driver, to be changed. Where the harness checks what the driver does and its store does all it is asked, the
    /// records of every settled work are let go first, as they are in an engine that runs for long: what each call
    /// needs of them is read from the store again.
    pub fn dm(&mut self) -> &mut Driver {
        let lets_go = self.checking && self.plan() == Plan::Never;
        let driver = self.driver.as_mut().expect("the driver is open");
        if lets_go {
            driver.rest_with(0);
        }
        driver
    }

    /// The time of the next call; the clock moves a second on.
    pub fn now(&mut self) -> Time {
        self.clock += 1000;
        Time(self.clock)
    }

    /// From now on the store of the driver fails as the plan says, its calls counted from here.
    pub fn arm(&mut self, plan: Plan) {
        let mut calls = self.calls.lock().expect("the calls are noted");
        calls.plan = plan;
        calls.ops.clear();
    }

    /// How the store of the driver fails, as it was last armed.
    pub fn plan(&self) -> Plan {
        self.calls.lock().expect("the calls are noted").plan
    }

    /// The calls the store of the driver was asked since it was last armed.
    pub fn ops(&self) -> Vec<Op> {
        self.calls.lock().expect("the calls are noted").ops.clone()
    }

    /// Whether the process stopped, as the plan of its store said.
    pub fn dead(&self) -> bool {
        self.calls.lock().expect("the calls are noted").dead
    }

    /// Whether a call of the store failed, as its plan said.
    pub fn failed(&self) -> bool {
        self.calls.lock().expect("the calls are noted").failed
    }

    /// Adds an item with its work, which the driver must take, and checks what must hold.
    pub fn add(&mut self, new: NewItem) -> (ItemNumber, WorkNumber) {
        let now = self.now();
        match self.try_add(now, new) {
            Outcome::Done(numbers) => numbers,
            Outcome::Stopped { .. } => panic!("the driver stopped"),
        }
    }

    /// Adds an item, whose work begins nothing until its item is opened, and has the owner let its work on at once.
    pub fn add_let_on(&mut self, new: NewItem) -> (ItemNumber, WorkNumber) {
        let (item, work) = self.add(new);
        self.let_on(work);
        (item, work)
    }

    /// The root of a project, for the homes of the items of it that a test adds with no place to stand under: the one
    /// root of the project (decision `a-project-has-one-root`), which no test opens unless it lets the root's work on.
    pub fn root_new(project: &str) -> NewItem {
        NewItem {
            root: true,
            project: project.to_string(),
            ..new_item(HOME_TITLE, &[], HOME)
        }
    }

    /// The home of an item of this project that a test adds with no place to stand under: an item of its own under the
    /// root, on the deliver flow, outside the running scope unless the root is opened, so that its work, which waits
    /// for the item, never ends.
    /// No item stands under a home that another item of the test reaches it through, and no item stands directly under
    /// the root, which would then reach every item that depends on it through the homes of the others.
    pub fn home_new(project: &str, root: ItemNumber) -> NewItem {
        NewItem {
            under: vec![root],
            project: project.to_string(),
            ..new_item(HOME_TITLE, &[], "deliver")
        }
    }

    /// The last item added, with its work.
    pub fn latest(&self) -> (ItemNumber, WorkNumber) {
        (self.d().works())
            .map(|kept| (kept.head.item, kept.head.number))
            .max()
            .expect("an item was added")
    }

    /// Adds a home for an item that a test adds with no place to stand under, and the root of its project first where the
    /// project has none.
    fn home(&mut self, now: Time, project: &str) -> ItemNumber {
        let root = match self.d().root_of(project) {
            Some(root) => root,
            None => {
                let (root, work, todos, _) = self
                    .dm()
                    .add(now, Self::root_new(project), &work::Actor::Owner)
                    .expect("the root of the project is added");
                self.home_works.insert(work);
                self.given(&todos);
                root
            }
        };
        let (home, work, todos, _) = self
            .dm()
            .add(now, Self::home_new(project, root), &work::Actor::Owner)
            .expect("the home of the item is added");
        self.home_works.insert(work);
        self.given(&todos);
        home
    }

    /// The item as it is added, with the home it stands under where the test gives it no place, under an item or as a root.
    fn placed(&mut self, now: Time, new: NewItem) -> (NewItem, Option<ItemNumber>) {
        if new.root || !new.under.is_empty() {
            return (new, None);
        }
        let home = self.home(now, &new.project);
        (
            NewItem {
                under: vec![home],
                ..new
            },
            Some(home),
        )
    }

    /// The item as a test gives it to the driver itself, with the place [`H::add`] gives it where it has none.
    pub fn in_place(&mut self, new: NewItem) -> NewItem {
        let now = self.now();
        self.placed(now, new).0
    }

    /// Adds an item at this time, which the driver must take unless its store stops it.
    pub fn try_add(&mut self, now: Time, new: NewItem) -> Outcome<(ItemNumber, WorkNumber)> {
        let (new, home) = self.placed(now, new);
        let before = self.reader.items().expect("the items are read").len();
        // A home is added only to be stood under by the item added next, whose check holds the home to the same.
        let is_home = new.title == HOME_TITLE;
        match self.dm().add(now, new, &work::Actor::Owner) {
            Ok((item, work, todos, _)) => {
                if let Some(home) = home {
                    self.homes.insert(item, home);
                }
                self.given(&todos);
                if self.checking && !is_home {
                    self.check();
                }
                Outcome::Done((item, work))
            }
            Err(Failed::Stopped { fault, kept }) => {
                self.stopped(&fault);
                let after = self.reader.items().expect("the items are read").len();
                // An add is kept whole, after which the items it stands under are brought to say what they wait for, or
                // not at all.
                assert_eq!(
                    after,
                    before + usize::from(kept),
                    "an add that said it was {}kept, as it stopped, left {after} items where there were {before}",
                    if kept { "" } else { "not " }
                );
                Outcome::Stopped { kept }
            }
            Err(other) => panic!("the add was refused: {other:?}"),
        }
    }

    /// Tells the driver what happened, which it must take, and gives what is to be done.
    pub fn on(&mut self, work: WorkNumber, event: Event) -> Vec<Todo> {
        let now = self.now();
        match self.try_on(now, work, event) {
            Outcome::Done(todos) => todos,
            Outcome::Stopped { .. } => panic!("the driver stopped"),
        }
    }

    /// Tells the driver what happened at this time, which it must take unless its store stops it.
    pub fn try_on(&mut self, now: Time, work: WorkNumber, event: Event) -> Outcome<Vec<Todo>> {
        // What the store held of the work is read before the call only where the store may stop it, which is to be told
        // kept or not by what it holds after.
        let armed = self.plan() != Plan::Never;
        let before = if armed { self.reader.load(work).ok() } else { None };
        match self.dm().happened(now, work, event.clone()) {
            Ok(todos) => {
                self.answered(work, &event);
                self.given(&todos);
                if self.checking {
                    self.check();
                }
                Outcome::Done(todos)
            }
            Err(Failed::Stopped { fault, kept }) => {
                assert!(armed, "the driver was stopped by a store that no plan fails: {fault:?}");
                self.stopped(&fault);
                // What the driver says was kept is what the store holds: the work grew in the store exactly when
                // the thing that happened was kept.
                let after = self.reader.load(work).ok();
                assert_eq!(
                    kept,
                    after != before,
                    "the driver said kept: {kept} of {event:?}, and the store says otherwise"
                );
                if kept {
                    self.answered(work, &event);
                }
                Outcome::Stopped { kept }
            }
            Err(other) => panic!("what happened was refused: {other:?}"),
        }
    }

    /// The owner opens the item in the running scope, which the driver must take; and gives what is to be done.
    pub fn open(&mut self, item: ItemNumber) -> Vec<Todo> {
        let now = self.now();
        match self.try_scope(|driver| driver.open_item(now, item, &work::Actor::Owner)) {
            Outcome::Done(todos) => todos,
            Outcome::Stopped { .. } => panic!("the driver stopped"),
        }
    }

    /// The owner closes the item in the running scope, which the driver must take; and gives what is to be done.
    pub fn close(&mut self, item: ItemNumber) -> Vec<Todo> {
        let now = self.now();
        match self.try_scope(|driver| driver.close_item(now, item, &work::Actor::Owner)) {
            Outcome::Done(todos) => todos,
            Outcome::Stopped { .. } => panic!("the driver stopped"),
        }
    }

    /// The owner presses Start, which opens every project's root, which the driver must take; and gives what is to be
    /// done.
    pub fn open_all(&mut self) -> Vec<Todo> {
        let now = self.now();
        match self.try_open_all(now) {
            Outcome::Done(todos) => todos,
            Outcome::Stopped { .. } => panic!("the driver stopped"),
        }
    }

    /// The owner presses Stop, which closes every item, which the driver must take; and gives what is to be done.
    pub fn close_all(&mut self) -> Vec<Todo> {
        let now = self.now();
        match self.try_close_all(now) {
            Outcome::Done(todos) => todos,
            Outcome::Stopped { .. } => panic!("the driver stopped"),
        }
    }

    /// The owner presses Start, which opens every project's root, at this time, which the driver must take unless its
    /// store stops it.
    pub fn try_open_all(&mut self, now: Time) -> Outcome<Vec<Todo>> {
        self.try_scope(|driver| driver.open_all(now, &work::Actor::Owner))
    }

    /// The owner presses Stop, which closes every item, at this time, which the driver must take unless its store stops
    /// it.
    pub fn try_close_all(&mut self, now: Time) -> Outcome<Vec<Todo>> {
        self.try_scope(|driver| driver.close_all(now, &work::Actor::Owner))
    }

    /// A change of the running scope, which the driver must take unless its store stops it: what it says it kept is
    /// what the file holds.
    fn try_scope(&mut self, change: impl FnOnce(&mut Driver) -> Result<Vec<Todo>, Failed>) -> Outcome<Vec<Todo>> {
        let before = dump(&self.db.path);
        match change(self.dm()) {
            Ok(todos) => {
                self.given(&todos);
                if self.checking {
                    self.check();
                }
                Outcome::Done(todos)
            }
            Err(Failed::Stopped { fault, kept }) => {
                self.stopped(&fault);
                let after = dump(&self.db.path);
                assert_eq!(
                    kept,
                    after != before,
                    "the driver said kept: {kept} of a change of the running scope, and the store says otherwise"
                );
                Outcome::Stopped { kept }
            }
            Err(other) => panic!("the change of the running scope was refused: {other:?}"),
        }
    }

    /// Every work the store holds, with its head, in the order the store lists them, each loaded once.
    fn kept_works(&self) -> Vec<(WorkHead, Work)> {
        (self.reader.works().expect("the works are read").into_iter())
            .map(|head| {
                let work = self.reader.load(head.number).expect("the work loads");
                (head, work)
            })
            .collect()
    }

    /// Every work the store holds, by its number, each loaded once, each read through the moves the driver found it to
    /// have made, so that its cells are named as the flows installed name them (decision
    /// `a-move-is-read-through-the-renumberings`): the store keeps every name as it was recorded.
    fn kept_by_number(&self) -> BTreeMap<WorkNumber, (WorkHead, Work)> {
        (self.kept_works().into_iter())
            .map(|(head, mut work)| {
                if let Some(kept) = self.d().work(head.number) {
                    work.read_through(&kept.work.readings);
                }
                (head.number, (head, work))
            })
            .collect()
    }

    /// Writes, apart from the driver, the pause of everything that an installation older than the batches kept, set or
    /// lifted by this pauser at this time: the store keeps none anew.
    pub fn keep_retired_pause(&self, paused: bool, by: Pauser, at: u64) {
        let db = Connection::open(&self.db.path).expect("the database opens");
        db.execute(
            "INSERT INTO switches (switch, is_on, by, time) VALUES ('everything_paused', ?1, ?2, ?3)",
            // A switch row names a person as `Owner`: the table's own check allows nothing else.
            rusqlite::params![
                paused,
                match by {
                    Pauser::Person => "Owner",
                    Pauser::Engine => "Engine",
                },
                at
            ],
        )
        .expect("the retired pause is kept");
    }

    /// The owner sets the slots of the tests' project, which the driver must take; and gives what is to be done. The
    /// driver is opened with them from then on, as what the owner set them in keeps them.
    pub fn set_slots(&mut self, slots: usize) -> Vec<Todo> {
        self.set_slots_of(PROJECT, slots)
    }

    /// The owner sets the slots of this project, which the driver must take; and gives what is to be done. The driver is
    /// opened with them from then on, as what the owner set them in keeps them.
    pub fn set_slots_of(&mut self, project: &str, slots: usize) -> Vec<Todo> {
        let now = self.now();
        self.slots.insert(project.to_string(), slots);
        match self.dm().set_slots(now, project, slots) {
            Ok(todos) => {
                self.given(&todos);
                if self.checking {
                    self.check();
                }
                todos
            }
            Err(failed) => panic!("the slots were refused: {failed:?}"),
        }
    }

    /// The driver stopped with this fault: once stopped, it shows nothing and says why.
    fn stopped(&self, fault: &Fault) {
        let d = self.d();
        assert_eq!(d.fault(), Some(fault), "the driver does not say why it stopped");
        assert_eq!(d.pending(), vec![], "a stopped driver shows what is pending");
        assert_eq!(d.works().count(), 0, "a stopped driver shows works");
    }

    /// What the driver must refuse, which must leave the driver and the store exactly as they were; and why.
    pub fn refused(&mut self, act: impl FnOnce(&mut Driver, Time) -> Result<(), Failed>) -> Failed {
        let before = self.state();
        let now = self.now();
        let why = act(self.dm(), now).expect_err("the driver refuses");
        assert_eq!(self.state(), before, "a refusal changed the driver or the store");
        self.check();
        why
    }

    pub fn state(&self) -> State {
        let d = self.d();
        State {
            items: d.works().map(|k| k.item.clone()).collect(),
            works: every(d).map(|k| (k.head.clone(), k.work.clone())).collect(),
            pending: d.pending(),
            fault: d.fault().cloned(),
            file: dump(&self.db.path),
        }
    }

    /// The process stops and starts again, and the owner, having looked, opens again at once, at the time it opened,
    /// each item the driver closed as it opened ([`H::reopen`]): gives what opening gave, then what opening them gave.
    pub fn restart(&mut self) -> Vec<Todo> {
        let mut todos = self.reopen();
        todos.extend(self.open_what_the_start_closed());
        todos
    }

    /// The owner opens again, at the time the driver opened, each item that was open as it was last opened again and
    /// that it closed; gives what opening them gave.
    pub fn open_what_the_start_closed(&mut self) -> Vec<Todo> {
        let (closed, now) = (std::mem::take(&mut self.closed_at_start), Time(self.clock));
        let mut todos = Vec::new();
        for item in closed {
            match self.try_scope(|driver| driver.open_item(now, item, &work::Actor::Owner)) {
                Outcome::Done(more) => todos.extend(more),
                Outcome::Stopped { .. } => panic!("the driver stopped"),
            }
        }
        todos
    }

    /// The process stops and starts again with these flows installed: the driver is dropped and opened anew on the same
    /// file with them. What it gives as it opens is what is outstanding from then on: a round under way is given again
    /// as its work reads on the version it is on now (decision a-move-is-read-through-the-renumberings). It closes
    /// every item of the running scope as it opens, as [`H::reopen`] does, and the owner may open them again
    /// ([`H::open_what_the_start_closed`]). Gives what opening gave.
    pub fn install(&mut self, flows: Vec<Compiled>) -> Vec<Todo> {
        let flows = with_homes(flows);
        self.flows = flows;
        if let Some(driver) = &self.driver {
            self.closed_at_start = driver.scope().clone();
        }
        self.driver = None;
        let policy = self.policy.map(|make| make());
        let (opened, calls) = open_with_policy(
            &self.db,
            Plan::Never,
            self.flows.clone(),
            self.slots.clone(),
            policy,
            Time(self.clock),
        );
        let (driver, todos) = opened.expect("the driver opens on the flows installed");
        self.driver = Some(driver);
        self.calls = calls;
        self.given_at_opening(&todos);
        if self.checking {
            self.check();
        }
        todos
    }

    /// Opens the driver again on the store after a stop whose choice was that the works going on go on: the running
    /// scope is left as it stood, so what it gives is what its works go on with, and the checks of [`H::reopen`],
    /// which hold that the scope was closed, do not apply.
    pub fn reopen_with_the_works_going_on(&mut self) -> Vec<Todo> {
        self.driver = None;
        let policy = self.policy.map(|make| make());
        let (opened, calls) = open_with_policy(
            &self.db,
            Plan::Never,
            self.flows.clone(),
            self.slots.clone(),
            policy,
            Time(self.clock),
        );
        let (driver, todos) = opened.expect("the driver opens again");
        self.driver = Some(driver);
        self.calls = calls;
        self.given_at_opening(&todos);
        if self.checking {
            self.check();
        }
        todos
    }

    /// The process stops and starts again: the driver is dropped and opened anew on a new store on the same file. It
    /// gives what was pending, with reads for results lost at the stop in place of any round already under way that
    /// needs them. It closes every item of the running scope as it opens, and pauses no work. Where the installation
    /// kept a pause of everything that stands, the pause is turned off.
    pub fn reopen(&mut self) -> Vec<Todo> {
        let whole = self.d().fault().is_none() && !self.dead();
        let before = self.d().pending();
        self.closed_at_start = self.d().scope().clone();
        let kept = self.kept_by_number();
        let pauses: BTreeMap<WorkNumber, decide::List<decide::Pause>> = (kept.iter())
            .map(|(number, (_, work))| (*number, work.records.pauses.clone()))
            .collect();
        self.driver = None;
        let policy = self.policy.map(|make| make());
        let (opened, calls) = open_with_policy(
            &self.db,
            Plan::Never,
            self.flows.clone(),
            self.slots.clone(),
            policy,
            Time(self.clock),
        );
        let (driver, todos) = opened.expect("the driver opens again");
        self.driver = Some(driver);
        self.calls = calls;
        let opened = self.kept_by_number();
        let as_opened = |todo: &Todo, run: RunId| {
            let work = &opened[&todo.work].1;
            // A lot's check or merge can be stopped as the list is written again at opening.
            if work.records.run_abandoned(run) && !kept[&todo.work].1.records.run_abandoned(run) {
                return vec![Todo {
                    effect: Effect::Stop { run },
                    ..todo.clone()
                }];
            }
            let lost = work.lost(run);
            if lost.is_empty() {
                return vec![todo.clone()];
            }
            lost.into_iter()
                .map(|halt| Todo {
                    work: todo.work,
                    effect: self
                        .reissued_halt(work, halt)
                        .expect("the round lost a result of a recorded read"),
                })
                .collect()
        };
        if whole {
            let mut compared = BTreeSet::new();
            let pending: Vec<Todo> = before
                .iter()
                .flat_map(|todo| {
                    let run = match todo.effect {
                        Effect::Round { run, .. } => Some(run),
                        Effect::Halt { halt, .. } => {
                            let work = &kept[&todo.work].1;
                            // This halt may have stood in for an already recorded round before the stop.
                            work.records.done_at(halt).and_then(|_| {
                                work.records
                                    .unended_runs()
                                    .into_iter()
                                    .find(|run| work.records.run_open(*run) && work.given_results(*run).contains(&halt))
                            })
                        }
                        _ => None,
                    };
                    match run {
                        Some(run) if compared.insert((todo.work, run)) => as_opened(todo, run),
                        Some(_) => Vec::new(),
                        None => vec![todo.clone()],
                    }
                })
                .collect();
            // What was pending is given again first; besides it, the opening begins only what the running scope it
            // closed does not hold back: an act of the engine's of a work that has begun, as a check or a merge that a
            // stop held.
            let (again, begun) = todos.split_at(pending.len().min(todos.len()));
            assert_eq!(
                again,
                pending.as_slice(),
                "opened again, the driver gives other than what was pending"
            );
            for todo in begun {
                let Effect::Round { cell, .. } = &todo.effect else {
                    panic!("opened again, the driver gives {todo:?}, which was not pending");
                };
                let kept = self.d().work(todo.work).expect("the work is there");
                let act = (kept.flow.cells.iter()).any(|spec| spec.id == *cell && spec.kind == flow::Kind::Engine);
                assert!(
                    act && decide::begun(&kept.flow.flow, &opened[&todo.work].1.records),
                    "opened again, the driver begins {todo:?}, which the running scope it closed holds back"
                );
            }
        }
        // The driver closed the running scope as it opened, and paused or let on no work.
        assert!(self.d().scope().is_empty(), "opened again, the driver left items open");
        for (number, (_, work)) in &opened {
            assert_eq!(
                Some(&work.records.pauses),
                pauses.get(number),
                "opened again, the driver changed the pauses of work {}",
                number.0
            );
        }
        assert!(
            (self.reader.retired_pauses().expect("the retired pauses are read"))
                .last()
                .is_none_or(|pause| !pause.paused),
            "opened again, the driver left the retired pause of everything standing"
        );
        for todo in &self.outstanding {
            // The old process's pings and reissued reads end with it. The new process only reissues the reads it needs.
            if matches!(todo.effect, Effect::Ping { .. })
                || matches!(todo.effect, Effect::Halt { halt, .. } if self.reissued.contains(&(todo.work, halt)))
            {
                continue;
            }
            // A round or a call given before may be to be stopped or withdrawn now, by what was kept as it stopped.
            let undone = todos.iter().any(|t| {
                t.work == todo.work
                    && match (&todo.effect, &t.effect) {
                        (Effect::Round { run, .. }, Effect::Stop { run: r }) => r == run,
                        (Effect::Halt { halt: call, .. }, Effect::Withdraw { halt: c }) => c == call,
                        _ => false,
                    }
            });
            let given = match todo.effect {
                Effect::Round { run, .. } => as_opened(todo, run).iter().all(|expected| todos.contains(expected)),
                _ => todos.contains(todo),
            };
            assert!(undone || given, "opened again, the driver no longer gives {todo:?}");
        }
        self.given_at_opening(&todos);
        for todo in &todos {
            if matches!(todo.effect, Effect::Halt { halt, .. } if self.reissued.contains(&(todo.work, halt))) {
                continue;
            }
            assert!(
                !self.answered.contains(&self.once(todo)),
                "opened again, the driver gives what was answered: {todo:?}"
            );
            match todo.effect {
                Effect::Round { .. } | Effect::Halt { .. } | Effect::Release { .. } => {
                    self.ever.insert(self.once(todo))
                }
                Effect::Stop { .. } | Effect::Withdraw { .. } => self.undone.insert(key(todo)),
                Effect::Ping { .. } => panic!("opened again, the driver gives a ping, which only the time gives"),
                Effect::Tell { .. } => panic!("words told to a round are given again as the driver opens: {todo:?}"),
            };
            let (head, work) = &opened[&todo.work];
            let flow = (self.flows.iter())
                .find(|f| f.name == head.flow)
                .expect("the work's flow");
            let pending = engine::pending(flow, work);
            assert!(
                pending.contains(&todo.effect),
                "given as the driver opened before the store holds that it is to be done: {todo:?}; the store holds \
                 {pending:?}"
            );
        }
        if self.checking {
            self.check();
        }
        todos
    }

    /// Replaces the old process's dispatches with the new process's actual dispatches. A read that already had an
    /// answer must be justified before it can count as outstanding, including when a later pause holds its round.
    pub fn given_at_opening(&mut self, todos: &[Todo]) {
        let mut reissued = BTreeSet::new();
        let mut waiting = BTreeMap::new();
        if !self.reader.results_not_kept().is_empty() {
            for todo in todos {
                let Effect::Halt { halt, .. } = todo.effect else {
                    continue;
                };
                let kept = self.saved_work(todo.work);
                if kept.records.done_at(halt).is_none() {
                    continue;
                }
                let pending = self.kept_pending(todo.work, &kept);
                assert!(
                    self.is_reissue(todo, &kept, &pending),
                    "opened again, the store does not justify reissuing {todo:?}"
                );
                assert!(reissued.insert((todo.work, halt)), "given twice in one batch: {todo:?}");
                for run in kept.records.unended_runs() {
                    if kept.records.run_open(run) && kept.lost(run).contains(&halt) {
                        waiting.insert((todo.work, run), kept.records.rounds_of(run).0);
                    }
                }
            }
        }
        self.reissued = reissued;
        self.rounds_waiting_for_reads = waiting;
        self.outstanding = todos
            .iter()
            .filter(|t| !matches!(t.effect, Effect::Tell { .. } | Effect::Ping { .. }))
            .cloned()
            .collect();
    }

    /// What the store holds, read through the driver's moves and with only the texts the store intentionally omits.
    fn saved_work(&self, work: WorkNumber) -> Work {
        let mut kept = self.reader.load(work).expect("the work loads");
        if let Some(held) = self.d().work(work) {
            kept.read_through(&held.work.readings);
            if !self.reader.results_not_kept().is_empty() || !held.work.brought.is_empty() {
                for (&halt, text) in &held.work.results {
                    if held.work.brought.contains_key(&halt) {
                        // The mark is live only. The text it required the store to keep must already match.
                        if kept.results.get(&halt) == Some(text) {
                            kept.brought.insert(halt, ());
                        }
                    } else if !kept.results.contains_key(&halt) && self.result_stays_in_memory(&kept, halt) {
                        kept.results.insert(halt, text.clone());
                    }
                }
            }
        }
        kept
    }

    fn result_stays_in_memory(&self, work: &Work, halt: HaltId) -> bool {
        work.records.done_at(halt).is_some()
            && !work.brought.contains_key(&halt)
            && matches!(work.halts.get(&halt), Some(Halt::Asked(Ask::Tool { name, .. }))
                if self.reader.results_not_kept().contains(name))
    }

    /// What is pending of the saved work with the results available to its rounds.
    fn kept_pending(&self, work: WorkNumber, kept: &Work) -> Vec<Effect> {
        let head = (self.reader.works().expect("the works are read").into_iter())
            .find(|head| head.number == work)
            .expect("the work is kept");
        let flow = (self.flows.iter())
            .find(|f| f.name == head.flow)
            .expect("the work's flow");
        engine::pending(flow, kept)
    }

    /// The original call as recorded, where its result was answered and the work now lacks its text.
    fn reissued_halt(&self, work: &Work, halt: HaltId) -> Option<Effect> {
        if work.results.contains_key(&halt) || !self.result_stays_in_memory(work, halt) {
            return None;
        }
        Some(Effect::Halt {
            halt,
            run: work.records.halted_of(halt)?.run,
            what: work.halts.get(&halt)?.clone(),
        })
    }

    /// A run at rest whose next round the driver would start if it had its results.
    fn ready_run(&self, number: WorkNumber, flow: &Compiled, shown: &Decision) -> Option<RunId> {
        let Decision::GoOn { cell, run } = shown else {
            return None;
        };
        let driver = self.d();
        (!driver.gate_of(number).holds(flow, cell) && driver.held(number).is_none()).then_some(*run)
    }

    fn is_reissue(&self, todo: &Todo, kept: &Work, pending: &[Effect]) -> bool {
        let Effect::Halt { halt, .. } = todo.effect else {
            return false;
        };
        if self.reissued_halt(kept, halt).as_ref() != Some(&todo.effect) || !kept.lacks(halt) {
            return false;
        }
        let driver = self.d();
        let live = driver.work(todo.work).expect("the driver shows the work");
        if live.work.results.contains_key(&halt) {
            return false;
        }
        if pending.contains(&todo.effect) {
            return true;
        }
        let shown = driver.view(todo.work).expect("the work is shown").decision;
        self.ready_run(todo.work, live.flow, &shown)
            .is_some_and(|run| kept.lost(run).contains(&halt))
    }

    /// Takes what a start gave to be done as `reopen` takes it: a round, a call or a letting go is among what was given,
    /// and a stop or a withdrawal among what was undone, each once however often it is given again, and under the name
    /// the flows installed give its cell. [`H::install`] gives what it gives to the test, which says it so.
    pub fn given_again(&mut self, todos: &[Todo]) {
        for todo in todos {
            match todo.effect {
                Effect::Round { .. } | Effect::Halt { .. } | Effect::Release { .. } => {
                    self.ever.insert(self.once(todo));
                }
                Effect::Stop { .. } | Effect::Withdraw { .. } => {
                    self.undone.insert(key(todo));
                }
                Effect::Ping { .. } | Effect::Tell { .. } => {}
            }
        }
    }

    /// What the event answers is answered: the round it ends, or the call it gives the result of. A call said to be
    /// held is taken back, not answered: it has no result, and is given again, as once, after the wait the engine made
    /// for it.
    fn answered(&mut self, work: WorkNumber, event: &Event) {
        if let Event::Held { halt: call, .. } = event {
            let at = (self.outstanding.iter())
                .position(|t| t.work == work && matches!(t.effect, Effect::Halt { halt: c, .. } if c == *call));
            let todo = self
                .outstanding
                .remove(at.expect("a call held was given and not yet answered"));
            let once = self.once(&todo);
            assert!(self.ever.remove(&once), "a call held was given: {todo:?}");
            return;
        }
        let answers = |todo: &Todo| {
            todo.work == work
                && match (event, &todo.effect) {
                    (
                        Event::Returned { run, .. } | Event::Failed { run, .. },
                        Effect::Round { run: r, .. } | Effect::Stop { run: r },
                    ) => r == run,
                    (
                        Event::Done { halt: call, .. }
                        | Event::Brought { halt: call, .. }
                        | Event::Verified { halt: call, .. },
                        Effect::Halt { halt: c, .. } | Effect::Withdraw { halt: c },
                    ) => c == call,
                    (Event::Released | Event::NotReleased { .. }, Effect::Release { .. }) => true,
                    (Event::Pinged { line, .. }, Effect::Ping { line: l, .. }) => l == line,
                    _ => false,
                }
        };
        let (done, left): (Vec<Todo>, Vec<Todo>) = self.outstanding.drain(..).partition(answers);
        self.outstanding = left;
        let done: Vec<String> = done.iter().map(|todo| self.once(todo)).collect();
        self.answered.extend(done);
    }

    /// What is given once, as it is kept among what was given and what was answered: a round and a call by what they
    /// are, and the letting go of what a work held by what it is and how often the work was reopened, since a work lets
    /// go once each time it ends.
    fn once(&self, todo: &Todo) -> String {
        match todo.effect {
            Effect::Release { .. } => {
                let reopens = (self.d().work(todo.work)).map_or(0, |kept| kept.work.records.reopens.len());
                format!("{} after {reopens} reopens", key(todo))
            }
            _ => key(todo),
        }
    }

    /// Abandoning the last run that needed a reissued result ends the harness's wait for it. The original call was
    /// already answered, so the driver has no new withdrawal to give for it.
    fn retire_reissues(&mut self) {
        if self.reissued.is_empty() {
            return;
        }
        let driver = self.driver.as_ref().expect("the driver is open");
        let mut retired = BTreeSet::new();
        self.reissued.retain(|&(number, halt)| {
            let unused = driver.work(number).is_some_and(|kept| !kept.work.lacks(halt));
            if unused {
                retired.insert((number, halt));
            }
            !unused
        });
        if !retired.is_empty() {
            self.outstanding.retain(
                |todo| !matches!(todo.effect, Effect::Halt { halt, .. } if retired.contains(&(todo.work, halt))),
            );
        }
    }

    /// Takes what the driver gave to be done. A call for a lost result can be given again between batches while the
    /// result is still needed. A stop replaces the round it stops, and a withdrawal the call it withdraws.
    pub fn given(&mut self, todos: &[Todo]) {
        // A call no check follows leaves who holds a slot unknown to the next check.
        if !self.checking {
            self.slot_holders.borrow_mut().take();
        }
        self.retire_reissues();
        let mut reissued = BTreeSet::new();
        for todo in todos {
            match &todo.effect {
                // Words told to a round are handed to it, and no one answers them: nothing is kept of them.
                Effect::Tell { .. } => continue,
                Effect::Round { .. } | Effect::Halt { .. } | Effect::Release { .. } => {}
                Effect::Stop { run } => {
                    self.undone.insert(key(todo));
                    let at = (self.outstanding.iter()).position(|t| {
                        t.work == todo.work && matches!(t.effect, Effect::Round { run: r, .. } if r == *run)
                    });
                    if let Some(at) = at {
                        self.outstanding.remove(at);
                    } else {
                        assert!(
                            self.rounds_waiting_for_reads.remove(&(todo.work, *run)).is_some(),
                            "a round stopped was outstanding or waiting for reads: {todo:?}"
                        );
                    }
                }
                Effect::Withdraw { halt: call } => {
                    self.undone.insert(key(todo));
                    let at = (self.outstanding.iter()).position(|t| {
                        t.work == todo.work && matches!(t.effect, Effect::Halt { halt: c, .. } if c == *call)
                    });
                    self.outstanding
                        .remove(at.expect("a call withdrawn was given and not yet answered"));
                }
                Effect::Ping { line, .. } => {
                    // A ping is of the time, kept nowhere as to be done: given once at a time, and never beside a
                    // round of its line.
                    let twice = (self.outstanding.iter())
                        .any(|t| t.work == todo.work && matches!(&t.effect, Effect::Ping { line: l, .. } if l == line));
                    assert!(!twice, "a ping given while one of its line is under way: {todo:?}");
                    let kept = self.d().work(todo.work).expect("the work");
                    let records = &kept.work.records;
                    let on_line = |run: RunId| {
                        let cell = (records.started.iter()).find(|s| s.run == run).map(|s| s.cell.clone());
                        let spec = cell.and_then(|cell| kept.flow.cells.iter().find(|c| c.id == cell));
                        spec.and_then(|spec| spec.line.as_deref()) == Some(line.as_str())
                    };
                    let busy = (records.started.iter()).filter(|s| on_line(s.run)).any(|s| {
                        let count = |runs: &mut dyn Iterator<Item = RunId>| runs.filter(|r| *r == s.run).count();
                        count(&mut records.rounds.iter().map(|r| r.run))
                            > count(&mut records.returned.iter().map(|r| r.run))
                    });
                    assert!(!busy, "a ping given beside a round of its line: {todo:?}");
                    self.outstanding.push(todo.clone());
                    continue;
                }
            }
            let kept = self.saved_work(todo.work);
            let pending = self.kept_pending(todo.work, &kept);
            let again = self.is_reissue(todo, &kept, &pending);
            if let Effect::Halt { halt, .. } = todo.effect
                && again
            {
                assert!(reissued.insert((todo.work, halt)), "given twice in one batch: {todo:?}");
                self.reissued.insert((todo.work, halt));
            }
            assert!(
                again
                    || pending.contains(&todo.effect)
                        && !matches!(todo.effect, Effect::Halt { halt, .. } if kept.records.done_at(halt).is_some()),
                "given before the store holds that it is to be done: {todo:?}; the store holds {pending:?}"
            );
            if matches!(
                todo.effect,
                Effect::Round { .. } | Effect::Halt { .. } | Effect::Release { .. }
            ) {
                let once = self.once(todo);
                let round_restored = if let Effect::Round { run, number, .. } = todo.effect
                    && self.rounds_waiting_for_reads.get(&(todo.work, run)) == Some(&number)
                {
                    self.rounds_waiting_for_reads.remove(&(todo.work, run));
                    true
                } else {
                    false
                };
                assert!(
                    self.ever.insert(once) || again || round_restored,
                    "given twice: {todo:?}"
                );
            }
            if again && self.outstanding.contains(todo) {
                continue;
            }
            self.outstanding.push(todo.clone());
        }
    }

    /// What must hold after every call the driver took.
    pub fn check(&self) {
        let d = self.d();
        // What the driver keeps a change at a time is what every work and item gives read afresh.
        assert!(
            d.item_index_is_afresh(),
            "the index of the items differs from one built afresh"
        );
        assert!(
            d.outages_are_afresh(),
            "a shared wait differs from the one every work's rounds give"
        );
        let heads: Vec<WorkHead> = d.works().map(|k| k.head.clone()).collect();
        assert_eq!(
            self.reader.works().expect("the works are read"),
            heads,
            "the store holds other works"
        );
        let items: Vec<Item> = d.works().map(|k| k.item.clone()).collect();
        assert_eq!(
            self.reader.items().expect("the items are read"),
            items,
            "the store holds other items"
        );
        // What the driver keeps of when the items of each project last stopped depending on each item is what a pass
        // over every change of every item gives.
        let mut released: BTreeMap<(ItemNumber, Option<String>), Time> = BTreeMap::new();
        for item in &items {
            for change in item.changes() {
                if let ItemChange::NoLongerDependsOn(on) = &change.what {
                    let latest = released.entry((*on, item.project.clone())).or_insert(change.at);
                    *latest = (*latest).max(change.at);
                }
            }
        }
        let projects: BTreeSet<Option<&str>> = items.iter().map(|item| item.project.as_deref()).collect();
        for item in &items {
            for &project in &projects {
                assert_eq!(
                    d.released_since(item.number, project),
                    released.get(&(item.number, project.map(str::to_string))).copied(),
                    "when the items of {project:?} last stopped depending on {}",
                    item.number
                );
            }
        }
        if self.checking_held {
            // What the driver keeps of every work at once as the works change is what reading every work whole
            // gives: the stretches a cause every work shares held a service's rounds, as every work's rounds read
            // whole give them; and the works of each project whose stretches of the turn reach a time, as a pass over
            // every work's stretches finds them, at the start of all and at each start and end of a stretch.
            let rounds: Vec<driver::outage::Rounds> = every(d)
                .map(|k| {
                    // default: a work whose rounds cannot be read is held with none, as the driver holds a work at fault.
                    driver::outage::Rounds::of(k.head.number, k.on.outline(), k.work, Some(k.item)).unwrap_or_default()
                })
                .collect();
            assert_eq!(
                *d.outside_spans(),
                *driver::outage::outside_spans(rounds.iter()),
                "the driver keeps other stretches of a cause every work shares than its works' rounds give"
            );
            let turns = d.turn_spans();
            let times: BTreeSet<Time> = (turns.iter())
                .flat_map(|(_, _, spans)| spans.iter().flat_map(|span| [Some(span.from), span.until]))
                .flatten()
                .chain([Time(0)])
                .collect();
            let of_turns: BTreeSet<Option<&str>> = turns.iter().map(|(project, _, _)| project.as_deref()).collect();
            for project in of_turns {
                for &since in &times {
                    let reaching: Vec<WorkNumber> = (d.turns_reaching(project, since).into_iter())
                        .map(|(work, _, _)| work)
                        .collect();
                    let scanned: Vec<WorkNumber> = (turns.iter())
                        .filter(|(of, _, spans)| {
                            of.as_deref() == project
                                && spans.iter().any(|span| span.until.is_none_or(|until| until >= since))
                        })
                        .map(|(_, work, _)| *work)
                        .collect();
                    assert_eq!(
                        reaching, scanned,
                        "the works of {project:?} whose turns reach {since:?}"
                    );
                }
            }
            // What the driver says changed of what holds every work since it was last asked reaches every change a copy
            // of it before and after shows: a reading of a work's waits again from the times it says misses nothing.
            let held = driver::HeldAll::of(d);
            let taken = d.take_held_changed();
            if let Some(before) = self.held_before.replace(Some(held.clone())) {
                let whole = held.changed_from(&before);
                assert!(
                    taken.reaches(&whole),
                    "the driver says what holds every work changed {taken:?}, later than {whole:?}"
                );
            }
        }
        // What is pending, and what holds every work at once, as the driver says them, and what each work does next
        // in that room: each worked out once for the check, which changes nothing of the driver, and read for each work.
        let mut pending = d.pending();
        let at_once = d.at_once();
        let mut decisions: BTreeMap<WorkNumber, Decision> = (d.works())
            .map(|k| {
                let number = k.head.number;
                (number, d.view_at(number, &at_once).expect("the work is shown").decision)
            })
            .collect();
        // How the work of each item ended, if it has.
        let ends: BTreeMap<ItemNumber, Option<End>> = (d.works())
            .map(|k| {
                let end = match &decisions[&k.head.number] {
                    Decision::Ended(end) => Some(*end),
                    _ => None,
                };
                (k.head.item, end)
            })
            .collect();
        let mains = self.reader.mains().expect("the main dependencies are read");
        assert_eq!(
            &mains,
            d.mains(),
            "the store holds other main dependencies than the driver"
        );
        // A call of the driver leaves no main dependency going round that did not before, whichever way it was
        // chosen or made, by walking what each item depends on.
        // An item is cancelled, for its main dependency, where a cancel of its work stands, as its records say.
        let cancels: BTreeSet<ItemNumber> = every(d)
            .filter(|k| k.work.records.cancelled().is_some())
            .map(|k| k.head.item)
            .collect();
        let round = going_round(&items, &cancels, &mains);
        let mut known = self.going_round.borrow_mut();
        assert!(
            round.is_subset(&known),
            "a main dependency came to go round: {:?} of {:?}",
            round.difference(&known).collect::<Vec<_>>(),
            mains
        );
        *known = round;
        drop(known);
        let mut dependents: BTreeMap<ItemNumber, Vec<ItemNumber>> = BTreeMap::new();
        for item in &items {
            for on in &item.depends_on {
                dependents.entry(*on).or_default().push(item.number);
            }
        }
        assert_eq!(
            mains.keys().collect::<Vec<_>>(),
            dependents.keys().collect::<Vec<_>>(),
            "the items with a main dependency are not those some item depends on"
        );
        let cancelled = |item: &ItemNumber| cancels.contains(item);
        for (of, by) in &dependents {
            let main = &mains[of];
            assert!(
                by.contains(main),
                "the main dependency of {of} is of {main}, which does not depend on it"
            );
            // The main dependency is of the item's own project wherever a dependent is, and a cancelled one stays only
            // where every other dependent of its project is cancelled or would go round, whether the item is cancelled
            // or not.
            let goes_round = |dependent: &ItemNumber| {
                !store::detours(&items, &cancels, &store::Mains::from([(*of, *dependent)])).is_empty()
            };
            let project = |item: &ItemNumber| (items.iter().find(|i| i.number == *item)).map(|i| &i.project);
            let own = |item: &ItemNumber| project(item) == project(of);
            assert!(
                own(main) || !by.iter().any(own),
                "the main dependency of {of} is of {main}, of another project, while an item of its own depends on it"
            );
            assert!(
                !cancelled(main)
                    || by
                        .iter()
                        .all(|dependent| own(dependent) != own(main) || cancelled(dependent) || goes_round(dependent)),
                "the main dependency of {of} is of {main}, which is cancelled, while another of the same project that \
                 depends on it is not"
            );
        }
        for kept in every(d) {
            let number = kept.head.number;
            let shown = decisions.remove(&number).expect("the work is shown");
            // Compare with the saved work when this revision has yet to be checked.
            let revision = d.revision(number).expect("the driver shows the work");
            if self.verified.borrow().get(&number) != Some(&revision) {
                self.holds_what_the_driver_does(number, "the store holds otherwise than the driver of work");
                self.verified.borrow_mut().insert(number, revision);
            }
            assert!(under_way(kept.work) <= 1, "work {} has two rounds under way", number.0);
            // A work on a version not installed, or on none kept, has ended there and is decided by no flow installed:
            // it stands ended, and nothing of it is to be done (decision a-work-that-ended-stays-on-its-version).
            if !kept.on.installed() {
                assert!(
                    matches!(shown, Decision::Ended(_)),
                    "work {} is on no version installed: {shown:?}",
                    number.0
                );
                assert!(
                    !pending
                        .iter()
                        .any(|t| t.work == number && !matches!(t.effect, Effect::Release { .. })),
                    "work {} is on no version installed and has something to do",
                    number.0
                );
                continue;
            }
            if !self.faulty.contains(&number) {
                self.agrees_with_what_is_pending(&mut pending, number, (kept.flow, kept.work), &shown);
            }
            // A work begins its first run only while its item runs, in the running scope and not on hold, or as it
            // finishes in its project's queue to check and merge, where it stood as its item stopped running.
            if let Some(first) = kept.work.records.started.first() {
                assert!(
                    ran_from_its_start(kept.flow, kept.work, first.at),
                    "work {} began though its item did not run",
                    number.0
                );
            }
            if let Some(value) = dependencies_value(kept.flow, kept.work) {
                // Any recorded end releases the dependency.
                let waited: BTreeSet<String> = (kept.item.depends_on.iter())
                    .filter_map(|on| match ends.get(on) {
                        Some(Some(_)) => None,
                        _ => Some(on.0.to_string()),
                    })
                    .collect();
                // The driver writes no block of a work that has ended: what it says is what it said then.
                if !matches!(shown, Decision::Ended(_)) && !self.faulty.contains(&number) {
                    let block = dependencies_block(kept.flow).expect("the flow has the block");
                    let declares_ready = kept.flow.blocks[block]
                        .values
                        .as_ref()
                        .is_some_and(|v| v.iter().any(|v| v == READY));
                    let says = match (waited.is_empty(), declares_ready) {
                        (false, _) => WAITING,
                        (true, true) => READY,
                        (true, false) => MERGED,
                    };
                    assert_eq!(
                        value, says,
                        "the dependencies block of work {} does not agree",
                        number.0
                    );
                    let text = dependencies_text(kept.flow, kept.work).unwrap_or_default();
                    assert_eq!(
                        named(&text),
                        waited,
                        "the dependencies block of work {} does not say which items it waits for: {text}",
                        number.0
                    );
                }
                if let Some(end) = end_at(kept.flow, kept.work) {
                    let ours = dependencies_block(kept.flow);
                    let late = (kept.work.records.written.iter())
                        .any(|w| w.by == Outsider::Outside && Some(&w.block) == ours && w.at > end);
                    assert!(
                        !late,
                        "the dependencies block of work {} was written after it ended",
                        number.0
                    );
                }
                // Every run began while the block said nothing was waited for. A run that began so stays begun when
                // an item it depends on is reopened, and the block comes to wait for it again.
                let block = dependencies_block(kept.flow).expect("the flow has the block");
                let versions = decide::versions(&kept.work.records);
                for started in &kept.work.records.started {
                    let said = (versions.get(block).into_iter().flatten())
                        .rfind(|v| v.at < started.at)
                        .and_then(|v| v.value.as_deref());
                    assert!(
                        matches!(said, Some(MERGED | READY)),
                        "work {} began run {} before its dependencies ended",
                        number.0,
                        started.run.0
                    );
                }
                // Nor does one merge while an item it depends on has not ended: no reopen comes under it once it has
                // begun.
                if matches!(shown, Decision::Ended(End::Merged | End::Completed)) {
                    assert!(
                        waited.is_empty(),
                        "work {} finished while it depends on {waited:?}, which have not ended",
                        number.0
                    );
                }
            }
        }
        self.attention_is_as_afresh();
        // A ping is of the time and is kept as nothing to be done: what is pending is the rest.
        let outstanding: Vec<Todo> = (self.outstanding.iter())
            .filter(|t| !matches!(t.effect, Effect::Ping { .. }))
            .cloned()
            .collect();
        assert_eq!(
            sorted(&pending),
            sorted(&outstanding),
            "what is pending is not what was given and not yet answered"
        );
        // A work holds a slot from the give its records keep until the take that gives it back, while it has not
        // ended; and a round given that takes a slot holds one, including one stopped or waiting to recover reads
        // after opening. A work at fault holds none, as nothing more is decided of it.
        let mut holding: BTreeMap<Option<String>, BTreeSet<WorkNumber>> = BTreeMap::new();
        let rounds = self.outstanding.iter().filter_map(|todo| match todo.effect {
            Effect::Round { run, .. } | Effect::Stop { run } => Some((todo.work, run)),
            _ => None,
        });
        for (number, run) in rounds.chain(self.rounds_waiting_for_reads.keys().copied()) {
            let Some(kept) = d.work(number) else {
                continue;
            };
            let started = kept.work.records.started_of(run).expect("the round's run was recorded");
            let at_fault = matches!(decide::decide(&kept.flow.flow, &kept.work.records), Decision::Fault(_));
            if takes_slot(kept.flow, started.cell.as_str()) && !at_fault {
                holding.entry(kept.item.project.clone()).or_default().insert(number);
            }
        }
        for kept in every(d).filter(|kept| kept.on.installed()) {
            let given = kept.work.records.slot_holds.last().is_some_and(|hold| hold.holds);
            let shown = decide::decide(&kept.flow.flow, &kept.work.records);
            if given && !matches!(shown, Decision::Ended(_) | Decision::Fault(_)) {
                holding
                    .entry(kept.item.project.clone())
                    .or_default()
                    .insert(kept.head.number);
            }
        }
        let slots = d.slots();
        let given: BTreeMap<String, usize> = (slots.iter())
            .map(|(project, slots)| (project.clone(), slots.slots))
            .collect();
        assert_eq!(given, self.slots, "the driver has other slots than it was last given");
        for (project, &number) in &self.slots {
            let of = Some(project.clone());
            let holders = holding.get(&of).cloned().unwrap_or_default();
            let taken = holders.len();
            let said = slots[project].taken;
            assert_eq!(said, taken, "the driver says {said} slots of {project} are taken");
            // More hold a slot than the project has only where its slots were made fewer under them, who keep theirs,
            // and then no other work comes to hold one until fewer hold one.
            // default: a project none of whose works held a slot at the last check had none holding one.
            let before =
                (self.slot_holders.borrow().as_ref()).map(|before| before.get(&of).cloned().unwrap_or_default());
            assert!(
                taken <= number || before.as_ref().is_none_or(|before| holders.is_subset(before)),
                "{taken} works hold a slot of {project}, of {number} slots, some of whom came to hold one by the last \
                 call: {holders:?} where {before:?} held one"
            );
            if taken < number {
                for kept in d.works().filter(|kept| kept.item.project == of) {
                    assert_ne!(
                        d.held(kept.head.number),
                        Some(Holder::Slot),
                        "work {} waits for a slot while {taken} of {number} of {project} are taken",
                        kept.head.number.0,
                    );
                }
            }
        }
        *self.slot_holders.borrow_mut() = Some(holding);
    }

    /// What needs the planner, read from what the reads before kept of each work, is what working it out afresh gives.
    pub fn attention_is_as_afresh(&self) {
        let d = self.d();
        assert_eq!(
            d.attention(),
            d.attention_afresh(),
            "what needs the planner, as it was kept, is not what the works' records give"
        );
    }

    /// Compares the driver's work with the copy from [`Self::saved_work`], which applies the driver's flow readings
    /// and supplies only missing result texts that the store can omit. Required result text must come from SQLite
    /// and match the driver's text. The assertion labels a difference with `otherwise` and the work number.
    fn holds_what_the_driver_does(&self, number: WorkNumber, otherwise: &str) {
        let kept = self.d().work(number).expect("the driver shows the work");
        let stored = self.saved_work(number);
        assert_eq!(&stored, kept.work, "{otherwise} {}", number.0);
    }

    /// Checks that the work's decision agrees with its pending dispatches. `pending` starts with [`Driver::pending`].
    /// This check adds the reissued calls a run needs before its next round can begin and accounts for reissued calls
    /// still awaiting results while a pause or gate holds the round.
    ///
    /// A `Busy` run has a recorded round that was dispatched, is being stopped or needs results lost at restart.
    /// The driver gives a round held for those results again once it has them. A paused work begins rounds only for
    /// what the owner said to its cell ([`for_the_owner_s_word`]) and gives none of those rounds again after they fail.
    fn agrees_with_what_is_pending(
        &self,
        pending: &mut Vec<Todo>,
        number: WorkNumber,
        (flow, work): (&Compiled, &Work),
        shown: &Decision,
    ) {
        let paused = decide::paused(&work.records);
        let rounds: Vec<RunId> = (pending.iter())
            .filter(|t| t.work == number)
            .filter_map(|t| match t.effect {
                Effect::Round { run, .. } => Some(run),
                _ => None,
            })
            .collect();
        // The runs whose round is being stopped: the work of a cancelled work is not done while one is.
        let stopping: Vec<RunId> = (pending.iter())
            .filter(|t| t.work == number)
            .filter_map(|t| match t.effect {
                Effect::Stop { run } => Some(run),
                _ => None,
            })
            .collect();
        // A wait every work shares, where it holds rounds now, leaves the run of a cell whose rounds it holds to start
        // or go on: the agents' wait an agent's, and the acts' wait an act's; and a keep-warm ping of a line of the
        // work under way the rounds of the line's cells.
        let hold = self.d().gate_of(number);
        let agents = |cell: &decide::CellId| hold.holds(flow, cell);
        let driver_pending = pending.len();
        let reissues = if let Some(run) = self.ready_run(number, flow, shown) {
            let reissues = work.lost(run);
            assert!(
                !reissues.is_empty(),
                "work {} goes on with no round given and nothing holding it: {shown:?}",
                number.0
            );
            reissues
        } else {
            // A pause or gate holds the round, but a verified dispatch still awaits its answer if the run needs it.
            self.reissued
                .range((number, HaltId(0))..=(number, HaltId(u64::MAX)))
                .map(|&(_, halt)| halt)
                .filter(|&halt| work.lacks(halt))
                .collect()
        };
        for halt in reissues {
            let effect = self
                .reissued_halt(work, halt)
                .expect("the missing result is of a recorded read");
            let todo = Todo { work: number, effect };
            if !pending.contains(&todo) {
                pending.push(todo);
            }
        }
        match shown {
            Decision::Run { cell, .. } | Decision::GoOn { cell, .. } if agents(cell) => {}
            Decision::Run { .. } | Decision::Hurry { .. } | Decision::Abandon { .. } | Decision::Fault(_) => {
                panic!("after a call work {} is left deciding {shown:?}", number.0)
            }
            Decision::GoOn { .. } => {}
            Decision::Paused { .. } => assert!(paused, "work {} shows paused and is not", number.0),
            Decision::Busy { run, .. } => {
                // A run abandoned is busy while its round is being stopped, which no round given says.
                let stopped = rounds.is_empty() && stopping.contains(run);
                // On opening, a round already recorded waits for missing results before it is dispatched again.
                let restoring = rounds.is_empty() && self.rounds_waiting_for_reads.contains_key(&(number, *run)) && {
                    let lost = work.lost(*run);
                    !lost.is_empty()
                        && lost.into_iter().all(|halt| {
                            self.reissued_halt(work, halt).is_some_and(|effect| {
                                pending[..driver_pending].contains(&Todo { work: number, effect })
                            })
                        })
                };
                assert!(
                    stopped || restoring || rounds == [*run],
                    "work {} is busy with no round of its run given or being stopped: {rounds:?}",
                    number.0
                );
            }
            // A work its item's hold or the running scope stops begins no round, and is left so.
            Decision::Wait { .. } | Decision::Ended(_) | Decision::Stalled { .. } | Decision::Stopped { .. } => {}
        }
        if !matches!(shown, Decision::Busy { .. }) {
            assert_eq!(
                rounds,
                [],
                "work {} has a round given and is not busy: {shown:?}",
                number.0
            );
        }
        if paused {
            let since = (work.records.pauses.iter()).filter(|p| p.paused).map(|p| p.at).max();
            let resumed = (work.records.pauses.iter()).filter(|p| !p.paused).map(|p| p.at).max();
            if let Some(since) = since
                && resumed.is_none_or(|r| r < since)
            {
                for (i, round) in work.records.rounds.iter().enumerate() {
                    if round.at < since {
                        continue;
                    }
                    let run = round.run;
                    let nth = work.records.rounds[..=i].iter().filter(|r| r.run == run).count();
                    let again = failure_paused(work, run, nth - 1);
                    assert!(
                        for_the_owner_s_word(flow, work, run) && !again,
                        "work {} began round {nth} of {run:?} after it was paused",
                        number.0
                    );
                }
            }
        }
    }

    /// The round of the work that is under way: its run, cell, number and what it was given.
    pub fn round(&self, work: WorkNumber) -> (RunId, String, usize, Given) {
        (self.d().pending().into_iter())
            .find_map(|todo| match todo.effect {
                Effect::Round {
                    run,
                    cell,
                    number,
                    given,
                } if todo.work == work => Some((run, cell.0, number, given)),
                _ => None,
            })
            .unwrap_or_else(|| {
                // What the walk decides of the work, which says why no round is under way, and the runs that decision
                // is made from: each start with its cell and causes, and how each run ended where it did.
                let kept = self.d().work(work);
                let decision = kept.map(|kept| decide::decide(&kept.flow.flow, &kept.work.records));
                let runs = kept.map(|kept| {
                    let r = &kept.work.records;
                    let started: Vec<_> = (r.started.iter()).map(|s| (s.run, s.at, &s.cell, &s.because)).collect();
                    let finished: Vec<_> = (r.finished.iter()).map(|f| (f.run, f.at, &f.dealt_with)).collect();
                    let abandoned: Vec<_> = (r.abandoned.iter()).map(|a| (a.run, a.at)).collect();
                    let pauses: Vec<_> = (r.pauses.iter()).map(|p| (p.paused, p.at, p.by)).collect();
                    let rounds: Vec<_> = (r.rounds.iter()).map(|round| (round.run, round.at)).collect();
                    let returned: Vec<_> = (r.returned.iter()).map(|e| (e.run, e.at, e.ended)).collect();
                    format!(
                        "started {started:?}; rounds {rounds:?}; returned {returned:?}; finished {finished:?}; \
                         abandoned {abandoned:?}; pauses {pauses:?}"
                    )
                });
                panic!(
                    "a round of the work is under way: {decision:?}, held by {:?}; {runs:?}",
                    self.d().held(work)
                )
            })
    }

    /// The round of the work under way ends with what came back.
    pub fn returns(&mut self, work: WorkNumber, came: Came) -> Vec<Todo> {
        let (run, ..) = self.round(work);
        let spent = self.spent();
        self.on(work, Event::Returned { run, came, spent })
    }

    /// The round of the work that is being stopped, its work cancelled or merged outside the engine, ends as it was
    /// stopped: nothing it returned is taken, and the work has ended.
    pub fn stops(&mut self, work: WorkNumber) -> Vec<Todo> {
        let run = (self.d().pending().into_iter())
            .find_map(|todo| match todo.effect {
                Effect::Stop { run } if todo.work == work => Some(run),
                _ => None,
            })
            .unwrap_or_else(|| {
                panic!(
                    "a round of the work is being stopped: it decides {:?}, and {:?} is pending",
                    self.decision(work),
                    self.d().pending()
                )
            });
        let spent = self.spent();
        self.on(
            work,
            Event::Returned {
                run,
                came: Came::asks(vec![]),
                spent,
            },
        )
    }

    /// The round of the work under way hands in these blocks.
    pub fn hands_in(&mut self, work: WorkNumber, blocks: &[(&str, Option<&str>)]) -> Vec<Todo> {
        self.returns(work, hands_in(blocks))
    }

    /// What the next round to end took, told apart from every other.
    pub fn spent(&mut self) -> Spent {
        self.ended += 1;
        spent(self.ended)
    }

    /// The round of the work under way, and the two after it, deal with nothing and ask for nothing but write the block
    /// `text` anew, so that each is sent back until the run reaches its limit of returns: the owner's call, which the
    /// third return makes.
    pub fn at_limit(&mut self, work: WorkNumber) -> HaltId {
        self.at_limit_writing(work, "text")
    }

    /// The same, where the cell writes this block.
    pub fn at_limit_writing(&mut self, work: WorkNumber, block: &str) -> HaltId {
        for _ in 0..2 {
            self.returns(work, writes_unasked(block));
        }
        let todos = self.returns(work, writes_unasked(block));
        let calls: Vec<HaltId> = (todos.iter())
            .filter_map(|todo| match &todo.effect {
                Effect::Halt { halt: call, .. } => Some(*call),
                _ => None,
            })
            .collect();
        assert_eq!(calls.len(), 1, "the limit of returns was not reached: {todos:?}");
        calls[0]
    }

    /// The call has its result.
    pub fn answer(&mut self, work: WorkNumber, call: HaltId) -> Vec<Todo> {
        let result = format!("the result of {}", call.0);
        self.on(work, Event::Done { halt: call, result })
    }

    /// The outside source says this of [`PROJECT`], which the driver must take, and gives what is to be done.
    pub fn outside(&mut self, source: &str, content: &str) -> Vec<Todo> {
        self.outside_of(PROJECT, source, content)
    }

    /// The outside source says this of the project of this name, which the driver must take, and gives what is to be
    /// done.
    pub fn outside_of(&mut self, project: &str, source: &str, content: &str) -> Vec<Todo> {
        let now = self.now();
        let todos = (self.dm().outside(now, project, source, content)).expect("the driver takes what the outside says");
        self.given(&todos);
        if self.checking {
            self.check();
        }
        todos
    }

    /// The outside source tells the project of this name one entry of its record, which the driver must take, and gives
    /// what is to be done.
    pub fn append(&mut self, project: &str, source: &str, content: &str) -> Vec<Todo> {
        let now = self.now();
        let todos = (self.dm().append(now, project, source, content)).expect("the driver takes the entry");
        self.given(&todos);
        if self.checking {
            self.check();
        }
        todos
    }

    /// The architect of the project `from` says these words to the architect of the project of this name, which the
    /// driver must take, and gives what is to be done.
    pub fn tell(&mut self, project: &str, from: &str, words: &str) -> Vec<Todo> {
        self.told(project, driver::entries::Sayer::Architect(from), words)
            .expect("the driver takes what is said")
            .todos
    }

    /// The sayer says these words to the architect of the project of this name: what came of it, what is to be done
    /// given and checked where the driver took them.
    pub fn told(
        &mut self,
        project: &str,
        sayer: driver::entries::Sayer<'_>,
        words: &str,
    ) -> Result<driver::entries::Told, Failed> {
        let now = self.now();
        let told = self.dm().tell(now, project, sayer, words)?;
        self.given(&told.todos);
        if self.checking {
            self.check();
        }
        Ok(told)
    }

    /// The driver is told the time, which the harness's clock takes on to, and what a check of the outside of the
    /// agents' rounds found, where one was taken under the account in use; gives what is to be done.
    pub fn tick(&mut self, at: Time, found: Option<Found>) -> Vec<Todo> {
        let under = self.d().accounts().in_use().map(str::to_string);
        self.ticked(
            at,
            found.map(|found| Check {
                under,
                began: at,
                found,
            }),
            None,
        )
    }

    /// The driver is told the time, which the harness's clock takes on to, and what a check of the outside of the
    /// agents' rounds, begun at `began`, found under the account in use; gives what is to be done.
    pub fn tick_begun(&mut self, at: Time, began: Time, found: Found) -> Vec<Todo> {
        let under = self.d().accounts().in_use().map(str::to_string);
        self.ticked(at, Some(Check { under, began, found }), None)
    }

    /// The driver is told the time, which the harness's clock takes on to, and what a check of the outside of the
    /// agents' rounds taken under this account found; gives what is to be done.
    pub fn tick_under(&mut self, at: Time, under: Option<&str>, found: Found) -> Vec<Todo> {
        let under = under.map(str::to_string);
        self.ticked(
            at,
            Some(Check {
                under,
                began: at,
                found,
            }),
            None,
        )
    }

    /// The driver is told what a check under this account, asked for to move to it, found, at this time, which the
    /// harness's clock takes on to; gives what is to be done.
    pub fn tick_candidate(&mut self, at: Time, account: &str, found: Found) -> Vec<Todo> {
        self.tick_candidate_begun(at, at, account, found)
    }

    /// The driver is told what a check under this account, asked for to move to it and begun at `began`, found, at this
    /// time, which the harness's clock takes on to; gives what is to be done.
    pub fn tick_candidate_begun(&mut self, at: Time, began: Time, account: &str, found: Found) -> Vec<Todo> {
        let mut check = (self.d().wake().and_then(|wake| wake.candidate)).expect("a check to move is asked for");
        check.account = account.to_string();
        self.finish_candidate(at, began, &check, found)
    }

    pub fn finish_candidate(
        &mut self,
        at: Time,
        began: Time,
        check: &driver::CandidateCheck,
        found: Found,
    ) -> Vec<Todo> {
        self.clock = self.clock.max(at.0);
        let todos = (self.dm().tick_candidate(at, began, check, found)).expect("the driver takes the check");
        self.given(&todos);
        if self.checking {
            self.check();
        }
        todos
    }

    /// The driver is told what a look under this account, begun at `began` as the owner opened the accounts, found, at
    /// this time, which the harness's clock takes on to; gives what is to be done.
    pub fn look_found(&mut self, at: Time, began: Time, account: &str, found: Found) -> Vec<Todo> {
        self.clock = self.clock.max(at.0);
        let (_, todos) = (self.dm().look_found(at, began, account, &found, None)).expect("the driver takes the look");
        self.given(&todos);
        if self.checking {
            self.check();
        }
        todos
    }

    /// The owner lets the engine move to another account at a usage limit, or does not, which the driver must take;
    /// gives what is to be done.
    pub fn set_moving_on(&mut self, moving: bool) -> Vec<Todo> {
        let now = self.now();
        let todos = (self.dm().set_moving_on(now, moving)).expect("the switch is set");
        self.given(&todos);
        if self.checking {
            self.check();
        }
        todos
    }

    /// The owner lets the architects answer the questions put to the owner, or does not, which the driver must take;
    /// gives what is to be done.
    pub fn set_architect_answers(&mut self, answering: bool) -> Vec<Todo> {
        let now = self.now();
        let todos = (self.dm().set_architect_answers(now, answering)).expect("the switch is set");
        self.given(&todos);
        if self.checking {
            self.check();
        }
        todos
    }

    /// The driver is told the time it asked for, a look at the acts' host having found it reached or not.
    pub fn tick_host(&mut self, at: Time, reached: bool) -> Vec<Todo> {
        self.ticked(at, None, Some(reached))
    }

    /// The driver is told the time, with what each check, under its account, and each look found.
    fn ticked(&mut self, at: Time, check: Option<Check>, host_reached: Option<bool>) -> Vec<Todo> {
        self.clock = self.clock.max(at.0);
        let todos = (self.dm().tick(at, check, host_reached)).expect("the driver takes the time");
        self.given(&todos);
        if self.checking {
            self.check();
        }
        todos
    }

    /// The agents' service answers the round under way of the work, which the driver must take.
    pub fn service_answers(&mut self, work: WorkNumber) -> Vec<Todo> {
        let (run, ..) = self.round(work);
        let now = self.now();
        let todos = (self.dm().answered(now, work, run)).expect("the driver takes the answer");
        self.given(&todos);
        if self.checking {
            self.check();
        }
        todos
    }

    /// The work is let on: its item is opened in the running scope where it stands outside it and its flow's block of
    /// whether it runs holds it back for that, as the owner starts a work; and the engine's pause of it is lifted where
    /// one holds it. A work neither holds back goes on as it was, and nothing is given.
    pub fn let_on(&mut self, work: WorkNumber) -> Vec<Todo> {
        let kept = self.d().work(work).expect("the work");
        let item = kept.head.item;
        let scoped = (kept.flow.blocks.values()).any(|block| block.writers.outside.as_deref() == Some(driver::RUNNING));
        let paused = decide::paused(&kept.work.records);
        let out = self.d().standing_of(item) == Some(store::standing::ItemStanding::Out);
        let mut todos = Vec::new();
        if scoped && out {
            todos.extend(self.open(item));
        }
        if paused {
            todos.extend(self.on(work, Event::Resumed));
        }
        todos
    }

    /// The work's call of the tool `act` has the driver make this batch, for this reason, which the driver must take,
    /// the call's result being what came of the batch as `{:?}` writes it; gives what came of it, and checks what must
    /// hold. Each work the batch let on is let on for the checks. A batch that closes pull requests leaves its call
    /// unanswered, as it waits for the host.
    pub fn act_batch(
        &mut self,
        work: WorkNumber,
        call: HaltId,
        why: &str,
        acts: Vec<driver::batch::BatchAct>,
    ) -> driver::batch::Batched {
        self.act_batch_told(work, call, why, acts, &Default::default())
    }

    /// [`Harness::act_batch`], with what the project's host said of the pull requests the batch ends items by.
    pub fn act_batch_told(
        &mut self,
        work: WorkNumber,
        call: HaltId,
        why: &str,
        acts: Vec<driver::batch::BatchAct>,
        merged: &driver::batch::MergedSaid,
    ) -> driver::batch::Batched {
        let now = self.now();
        let result = |batched: &driver::batch::Batched| format!("{batched:?}");
        match self.dm().act_batch(now, (work, call), why, acts, merged, result) {
            Ok((batched, todos)) => {
                if !batched.closing {
                    let done = Event::Done {
                        halt: call,
                        result: format!("{batched:?}"),
                    };
                    self.answered(work, &done);
                }
                // A call the batch gave its result, such as a run's call at its limit, is answered for the checks.
                // A reissued read already had a done record. It waits until it gets a reply or no run needs its result.
                let finished: Vec<(WorkNumber, HaltId)> = (self.outstanding.iter())
                    .filter_map(|todo| match &todo.effect {
                        Effect::Halt { halt, .. }
                            if !self.reissued.contains(&(todo.work, *halt))
                                && self
                                    .d()
                                    .work(todo.work)
                                    .is_some_and(|kept| kept.work.records.done_at(*halt).is_some()) =>
                        {
                            Some((todo.work, *halt))
                        }
                        _ => None,
                    })
                    .collect();
                for (work, halt) in finished {
                    let done = Event::Done {
                        halt,
                        result: String::new(),
                    };
                    self.answered(work, &done);
                }
                self.given(&todos);
                if self.checking {
                    self.check();
                }
                batched
            }
            Err(other) => panic!("the call of the batch was refused: {other:?}"),
        }
    }

    /// The loop refuses the work's call of the tool `act` before reading a batch of it, answering it with `result`, which
    /// the driver must take.
    pub fn refuse_batch_call(&mut self, work: WorkNumber, call: HaltId, result: &str) {
        let now = self.now();
        match self.dm().refuse_batch_call(now, (work, call), result.to_string()) {
            Ok(todos) => {
                let done = Event::Done {
                    halt: call,
                    result: result.to_string(),
                };
                self.answered(work, &done);
                self.given(&todos);
                if self.checking {
                    self.check();
                }
            }
            Err(other) => panic!("the refusal of the call was refused: {other:?}"),
        }
    }

    /// The owner adds an account of this name for the program the harness runs, which the driver must take.
    pub fn add_account(&mut self, name: &str) {
        self.add_account_for(name, "claude");
    }

    /// The owner adds an account of this name for this program, which the driver must take.
    pub fn add_account_for(&mut self, name: &str, program: &str) {
        let now = self.now();
        let todos = (self.dm().add_account(now, name, program)).expect("the account is added");
        self.given(&todos);
        if self.checking {
            self.check();
        }
    }

    /// The owner removes the account of this name, which the driver must take.
    pub fn remove_account(&mut self, name: &str) {
        let now = self.now();
        (self.dm().remove_account(now, name)).expect("the account is removed");
        if self.checking {
            self.check();
        }
    }

    /// The owner marks the account of this name open to moves, or closed to them, which the driver must take; gives what
    /// is to be done.
    pub fn set_open_to_moves(&mut self, name: &str, open: bool) -> Vec<Todo> {
        let now = self.now();
        let todos = (self.dm().set_open_to_moves(now, name, open)).expect("the account is marked");
        self.given(&todos);
        if self.checking {
            self.check();
        }
        todos
    }

    /// The owner takes the account of this name as the one the agents run under, which the driver must take; gives
    /// what is to be done.
    pub fn take_account(&mut self, name: &str) -> Vec<Todo> {
        let now = self.now();
        let todos = (self.dm().take_account(now, name)).expect("the account is taken");
        self.given(&todos);
        if self.checking {
            self.check();
        }
        todos
    }

    /// The try of the work's round under way begins under the account of this name, as its carrier says it of a round
    /// handed out with that account.
    pub fn ran_under(&mut self, work: WorkNumber, account: &str) -> Vec<Todo> {
        let (run, ..) = self.round(work);
        let on = engine::RanOn {
            program: "claude".to_string(),
            level: "1".to_string(),
            model: "the model".to_string(),
            effort: None,
            directory: None,
            account: Some(account.to_string()),
        };
        self.on(work, Event::Ran { run, attempt: 1, on })
    }

    /// Whoever plans the work changes an item, which the driver must take; gives whether that changed it, and what is
    /// to be done.
    pub fn change(&mut self, item: ItemNumber, change: ItemChange) -> (bool, Vec<Todo>) {
        let (changed, todos) = self
            .changes(vec![(item, Asked::Item(change))])
            .expect("the change is taken");
        (changed[0], todos)
    }

    /// Whoever plans the work puts the layer of an item in this order, for one reason; gives whether each move that
    /// makes it changed its item, and what is to be done, or why the order was refused.
    pub fn order_layer(&mut self, parent: ItemNumber, wanted: &[ItemNumber]) -> Result<(Vec<bool>, Vec<Todo>), Failed> {
        let now = self.now();
        let (changed, todos, _) =
            self.dm()
                .order_layer(now, Some("the planner says why"), &work::Actor::Owner, parent, wanted)?;
        self.given(&todos);
        if self.checking {
            self.check();
        }
        Ok((changed, todos))
    }

    /// Whoever plans the work makes changes together, for one reason; gives whether each changed its item, and what is
    /// to be done, or why they were refused.
    pub fn changes(&mut self, asked: Vec<(ItemNumber, Asked)>) -> Result<(Vec<bool>, Vec<Todo>), Failed> {
        self.changes_crowding(asked).map(|(changed, todos, _)| (changed, todos))
    }

    /// Whoever plans the work makes changes together, for one reason; gives whether each changed its item, what is to
    /// be done and each item they left past the warning of open children, or why they were refused.
    #[allow(clippy::type_complexity)]
    pub fn changes_crowding(
        &mut self,
        asked: Vec<(ItemNumber, Asked)>,
    ) -> Result<(Vec<bool>, Vec<Todo>, Vec<Crowded>), Failed> {
        let now = self.now();
        let (changed, todos, crowded) =
            self.dm()
                .change(now, Some("the planner says why"), &work::Actor::Owner, asked)?;
        self.given(&todos);
        if self.checking {
            self.check();
        }
        Ok((changed, todos, crowded))
    }

    /// This actor adds an item with its work, standing where the item says, which the driver must take; gives their
    /// numbers.
    pub fn add_by(&mut self, new: NewItem, by: &work::Actor) -> (ItemNumber, WorkNumber) {
        let now = self.now();
        let (item, work, todos, _) = self.dm().add(now, new, by).expect("the item is added");
        self.given(&todos);
        if self.checking {
            self.check();
        }
        (item, work)
    }

    /// This actor makes changes together, for this reason, which the driver must take; gives what is to be done.
    pub fn changes_by(&mut self, asked: Vec<(ItemNumber, Asked)>, why: &str, by: &work::Actor) -> Vec<Todo> {
        let now = self.now();
        let (_, todos, _) = (self.dm().change(now, Some(why), by, asked)).expect("the changes are made");
        self.given(&todos);
        if self.checking {
            self.check();
        }
        todos
    }

    /// This actor does what happened to the work, which the driver must take; gives what is to be done.
    pub fn on_by(&mut self, work: WorkNumber, event: Event, by: &work::Actor) -> Vec<Todo> {
        let now = self.now();
        let acted = work::Acted::by(by.clone());
        let todos = (self.dm().happened_by(now, work, Some(&acted), event.clone())).expect("what happened is taken");
        self.answered(work, &event);
        self.given(&todos);
        if self.checking {
            self.check();
        }
        todos
    }

    /// Adds an item with its work, which the driver must take, and gives its numbers with each item it left past the
    /// warning of open children.
    pub fn add_crowding(&mut self, new: NewItem) -> (ItemNumber, WorkNumber, Vec<Crowded>) {
        let now = self.now();
        let (new, home) = self.placed(now, new);
        let (item, work, todos, crowded) = self.dm().add(now, new, &work::Actor::Owner).expect("the item is added");
        if let Some(home) = home {
            self.homes.insert(item, home);
        }
        self.given(&todos);
        if self.checking {
            self.check();
        }
        (item, work, crowded)
    }

    /// Holds every act from now on to how many open children it may leave an item with.
    pub fn hold_children(&mut self, children: Children) {
        self.dm().hold_children(children);
    }

    /// Holds every item on a flow whose items stand at a root to this level from now on.
    pub fn hold_root_level(&mut self, level: &str) {
        self.dm().hold_root_level(level.to_string());
    }

    /// What the work does next, as its view says.
    pub fn decision(&self, work: WorkNumber) -> Decision {
        self.d().view(work).expect("the work is there").decision
    }

    /// The value of the work's dependencies block.
    pub fn dependencies(&self, work: WorkNumber) -> Option<String> {
        let kept = self.d().work(work).expect("the work is there");
        dependencies_value(kept.flow, kept.work)
    }

    /// Takes the work through to its merge, each round handing in what the flow asks; gives what the call in which
    /// the merge finished gave.
    pub fn through(&mut self, work: WorkNumber) -> Vec<Todo> {
        // The work lets go of what it held as it merges, which is answered here: it says nothing of the merge.
        for _ in 0..20 {
            let (_, cell, ..) = self.round(work);
            let kept = self.d().work(work).expect("the work is there");
            let came = proper(kept.flow, &cell);
            let todos = self.returns(work, came);
            if self.decision(work) == Decision::Ended(End::Merged) {
                return self.released(todos);
            }
        }
        panic!("the work did not merge");
    }
}

impl H {
    /// The todos, each release among them answered: the work let go of what it held. Gives the rest, with what the
    /// answers gave.
    pub fn released(&mut self, todos: Vec<Todo>) -> Vec<Todo> {
        let (releases, mut rest): (Vec<Todo>, Vec<Todo>) =
            (todos.into_iter()).partition(|t| matches!(t.effect, Effect::Release { .. }));
        for release in releases {
            rest.extend(self.on(release.work, Event::Released));
        }
        rest
    }
}

/// Something done to the driver at a step of a history.
#[derive(Clone, Debug)]
pub enum Act {
    Add(NewItem),
    On(WorkNumber, Event),
    /// The owner opens the item in the running scope.
    Open(ItemNumber),
}

/// How a history cuts the store short, at a call of a step.
#[derive(Clone, Copy, Debug)]
pub enum Cut {
    /// The call fails, and the driver stops.
    Fails,
    /// The call is done, and the process stops right after it.
    Dies,
}

impl Cut {
    /// The plan of the store that cuts it so at its `n`th call.
    pub fn at(self, n: usize) -> Plan {
        match self {
            Cut::Fails => Plan::Fail { op: None, n, on: false },
            Cut::Dies => Plan::DieAfter { n },
        }
    }
}

/// What the stops of a history came to.
#[derive(Default, Debug)]
pub struct Stops {
    /// Calls the driver said were kept as it stopped.
    pub kept: usize,
    /// Calls the driver said were not kept as it stopped.
    pub not_kept: usize,
    /// Stops of the process right after a call of the store.
    pub deaths: usize,
}

/// Does the act at this time, which the driver must take unless its store stops it. Where the driver stops, or the
/// process stops, it is opened anew, the owner opening again at once what it closed of the running scope as it opened
/// ([`H::restart`]), and what it said was not kept is told again; gives what the driver gave where it did what it was
/// asked and the process went on. Opened anew, the driver's store fails no more: an act it does not keep a second time
/// fails the test, with the act, the time, the plan the store failed by and why each stop was, rather than being told
/// again without end.
pub fn perform(h: &mut H, now: Time, act: &Act, stops: &mut Stops) -> Option<Vec<Todo>> {
    // An item added with no place stands under a home, added first as an act of its own, after the root of its project
    // where it has none: a stop of the store may come in any of them.
    if let Act::Add(new) = act
        && !new.root
        && new.under.is_empty()
    {
        if h.d().root_of(&new.project).is_none() {
            perform(h, now, &Act::Add(H::root_new(&new.project)), stops);
            let (_, root_work) = h.latest();
            h.home_works.insert(root_work);
        }
        let root = h.d().root_of(&new.project).expect("the project has its root");
        perform(h, now, &Act::Add(H::home_new(&new.project, root)), stops);
        let (home, home_work) = h.latest();
        h.home_works.insert(home_work);
        let todos = perform(
            h,
            now,
            &Act::Add(NewItem {
                under: vec![home],
                ..new.clone()
            }),
            stops,
        );
        let (item, _) = h.latest();
        h.homes.insert(item, home);
        return todos;
    }
    h.clock = now.0;
    let plan = h.plan();
    // Why the driver stopped, each time it did not keep the act.
    let mut not_kept: Vec<Option<Fault>> = Vec::new();
    loop {
        let (stopped, todos) = match act {
            Act::Add(new) => match h.try_add(now, new.clone()) {
                Outcome::Done(_) => (None, Some(Vec::new())),
                Outcome::Stopped { kept } => (Some(kept), None),
            },
            Act::On(work, event) => match h.try_on(now, *work, event.clone()) {
                Outcome::Done(todos) => (None, Some(todos)),
                Outcome::Stopped { kept } => (Some(kept), None),
            },
            Act::Open(item) => match h.try_scope(|driver| driver.open_item(now, *item, &work::Actor::Owner)) {
                Outcome::Done(todos) => (None, Some(todos)),
                Outcome::Stopped { kept } => (Some(kept), None),
            },
        };
        let dead = h.dead();
        if dead {
            stops.deaths += 1;
        }
        match stopped {
            None => {
                if dead {
                    h.restart();
                    h.check();
                    return None;
                }
                return todos;
            }
            Some(kept) => {
                if kept {
                    stops.kept += 1;
                } else {
                    stops.not_kept += 1;
                    not_kept.push(h.d().fault().cloned());
                    assert!(
                        not_kept.len() < 2,
                        "{act:?} at {now:?} was not kept again by the driver opened anew, its store having failed as \
                         {plan:?} says: {not_kept:?}"
                    );
                }
                h.restart();
                h.check();
                if kept {
                    return None;
                }
            }
        }
    }
}

/// Does the act as [`perform`] does, the store armed to be cut short as `cut` says at its `n`th call counted from the
/// act's first, and never where `cut` is none. Gives none where the store was cut, and otherwise how many calls of the
/// store the act made, but for the works read again: a harness that checks lets go of the records of the settled works
/// before each act ([`H::dm`]), which are then read as the act needs them, and one that is cut holds them.
pub fn perform_cut(h: &mut H, now: Time, act: &Act, stops: &mut Stops, cut: Option<(Cut, usize)>) -> Option<usize> {
    h.arm(cut.map_or(Plan::Never, |(cut, n)| cut.at(n)));
    let before = stops.kept + stops.not_kept + stops.deaths;
    perform(h, now, act, stops);
    (stops.kept + stops.not_kept + stops.deaths == before).then(|| h.ops().iter().filter(|op| **op != Op::Load).count())
}

/// The flow's dependencies block, which the driver writes, where it has one.
pub fn dependencies_block(flow: &Compiled) -> Option<&BlockId> {
    let (block, _) = (flow.blocks.iter()).find(|(_, b)| b.writers.outside.as_deref() == Some(DEPENDENCIES))?;
    Some(block)
}

/// The value the flow's dependencies block has now in the work, where the flow has one.
pub fn dependencies_value(flow: &Compiled, work: &Work) -> Option<String> {
    let block = dependencies_block(flow)?;
    let versions = decide::versions(&work.records);
    let value = versions.get(block).and_then(|v| v.last()).and_then(|v| v.value.clone());
    Some(value.unwrap_or_default())
}

/// The text of the flow's dependencies block now in the work, where it has one.
pub fn dependencies_text(flow: &Compiled, work: &Work) -> Option<String> {
    let block = dependencies_block(flow)?;
    let versions = decide::versions(&work.records);
    let at = versions.get(block)?.last()?.at;
    work.contents
        .get(&(block.clone(), at))
        .map(|c| c.read().expect("the text is held").to_string())
}

/// The items a dependencies block's text says are open, by their numbers: those of its lines after the first that end
/// with the word `open`.
pub fn named(text: &str) -> BTreeSet<String> {
    (text.lines().skip(1))
        .filter(|line| line.ends_with(": open"))
        .filter_map(|line| line.strip_prefix('#'))
        .map(|rest| rest.chars().take_while(char::is_ascii_digit).collect())
        .collect()
}

/// Where the work ended in the order of its records: as it was cancelled or merged outside the engine, or as its last
/// cell finished.
pub fn end_at(flow: &Compiled, work: &Work) -> Option<Seq> {
    let r = &work.records;
    let last = flow.flow.cells().last().map(|c| c.id.clone());
    let merged = (r.finished.iter())
        .filter(|f| {
            r.started
                .iter()
                .any(|s| s.run == f.run && Some(&s.cell) == last.as_ref())
        })
        .map(|f| f.at)
        .min();
    [merged, r.cancelled(), r.merged_outside().map(|merge| merge.at)]
        .into_iter()
        .flatten()
        .min()
}

/// Whether the cell is the engine's own.
pub fn engine_cell(flow: &Compiled, cell: &str) -> bool {
    (flow.cells.iter()).any(|spec| spec.id.as_str() == cell && spec.kind == Kind::Engine)
}

/// Whether a round of the cell takes a slot of its work's project, by the rule the driver counts slots by
/// (`decide::taking_slot`): an agent's cell that does not say `takes_slot = false`; a cell the flow no longer has takes
/// one, for nothing says that it does not.
pub fn takes_slot(flow: &Compiled, cell: &str) -> bool {
    (flow.flow.place(&cell.into())).is_none_or(|i| flow.flow.cells()[i].slot)
}

/// What a round of this cell hands in when it does what the flow asks: each of the cell's outputs but the opinions,
/// a choice with its first value.
pub fn proper(flow: &Compiled, cell: &str) -> Came {
    let place = flow.flow.place(&cell.into()).expect("the cell is in the flow");
    let handed = (flow.flow.cells()[place].outputs.iter())
        .filter(|block| block.as_str() != "opinions")
        .map(|block| {
            let value = (flow.blocks.get(block))
                .and_then(|b| b.values.as_ref())
                .map(|values| values[0].clone());
            Handed {
                block: block.clone(),
                content: format!("the {block} by {cell}"),
                matters: true,
                value,
            }
        })
        .collect();
    Came::hands_in(handed)
}

/// What a round took, told apart by this number.
pub fn spent(n: u64) -> Spent {
    Spent {
        took: Took {
            usd_micros: 7 * n,
            uncached_tokens: 11 * n,
            cached_tokens: 13 * n,
            output_tokens: 17 * n,
            ..Took::NOTHING
        },
        ..Spent::NOTHING
    }
}

/// How many rounds of the work are under way.
pub fn under_way(work: &Work) -> usize {
    let r = &work.records;
    (r.started.iter())
        .filter(|s| {
            let began = r.rounds.iter().filter(|x| x.run == s.run).count();
            let ended = r.returned.iter().filter(|x| x.run == s.run).count();
            began > ended
        })
        .count()
}

/// Whether the run started for what the owner said to its cell: one of its reasons is a note that a person wrote, or a
/// block of the owner's words to the cells that read it (not an answer, which a paused work holds) that the engine wrote
/// as the owner spoke, since its cell last ran (since the start of the run of its record, or with no record of its
/// first run), after the version its cell's record knew, and before the run started; for a cell with no record, one the
/// run started from. A cell no run of which started before has not run. Read from the records and the flow's blocks; it does not ask
/// whether the write changed the block's meaning, nor, with no record, whether the cell reads it, so it is a little
/// wider than the rule.
pub fn for_the_owner_s_word(flow: &Compiled, work: &Work, run: RunId) -> bool {
    let r = &work.records;
    let Some(started) = r.started.iter().find(|s| s.run == run) else {
        return false;
    };
    // Since the cell last ran: since the start of its latest run that finished dealing with something, or with none of
    // its first run. A run that only asked for calls dealt with nothing.
    let of_cell = || (r.started.iter()).filter(|s| s.cell == started.cell && s.at < started.at);
    let record = (r.finished.iter())
        .filter(|f| f.at < started.at && f.dealt_with.as_ref().is_none_or(|d| !d.is_empty()))
        .filter_map(|f| of_cell().find(|s| s.run == f.run).map(|s| (f.at, s.at)))
        .max();
    let Some(since) = record.map(|(_, at)| at).or_else(|| of_cell().map(|s| s.at).min()) else {
        return false;
    };
    let by_person = |block: &decide::BlockId, was: Option<decide::Seq>| {
        (r.written.iter()).any(|w| {
            let theirs = flow.flow.is_words(block) && w.by == Outsider::Outside;
            theirs && w.block == *block && w.at > since && Some(w.at) > was && w.at < started.at
        })
    };
    started.because.iter().any(|c| match c {
        Cause::NoRecord => started.basis.keys().any(|block| by_person(block, None)),
        Cause::Changed { block, was, .. } => by_person(block, *was),
        Cause::Results { .. } => false,
    })
}

/// A write by a person or the outside, its content saying what was written.
pub fn wrote(block: &str, by: Outsider, value: Option<&str>) -> Event {
    Event::Wrote {
        block: block.into(),
        by,
        content: format!("{block}, as written by {by:?}"),
        matters: true,
        value: value.map(str::to_string),
    }
}

/// The engine's pause of a work for this reason, as after a round of it failed: what holds a work that would run until
/// a person lets it on, whatever its item's standing.
pub fn engine_pause(why: &str) -> Event {
    Event::Paused {
        by: Pauser::Engine,
        why: Some(why.to_string()),
        waits_for: Vec::new(),
        batch: None,
    }
}

/// A block handed in, its content naming it.
pub fn handed(block: &str, value: Option<&str>) -> Handed {
    Handed {
        block: block.into(),
        content: format!("the {block}"),
        matters: true,
        value: value.map(str::to_string),
    }
}

/// What came back that deals with nothing, asks for nothing and writes a new version of this block: it is sent back.
pub fn writes_unasked(block: &str) -> Came {
    Came::works(Vec::new(), vec![handed(block, None)])
}

/// What came back: these blocks handed in.
pub fn hands_in(blocks: &[(&str, Option<&str>)]) -> Came {
    Came::hands_in(blocks.iter().map(|(b, v)| handed(b, *v)).collect())
}

pub fn tool(name: &str) -> Ask {
    Ask::Tool {
        name: name.to_string(),
        input: format!("what {name} is run on"),
    }
}

/// What was given, each a round: its work, cell and number. Anything else given fails the test.
pub fn rounds(todos: &[Todo]) -> Vec<(WorkNumber, String, usize)> {
    (todos.iter())
        .map(|todo| match &todo.effect {
            Effect::Round { cell, number, .. } => (todo.work, cell.0.clone(), *number),
            other => panic!("not a round: {other:?}"),
        })
        .collect()
}

/// The work waits before this cell for the items its item depends on to have merged.
pub fn waits_for_dependencies(cell: &str) -> Decision {
    Decision::Wait {
        at: cell.into(),
        on: vec![Waited::Precondition {
            on: "ready".into(),
            by: vec![dependencies()],
        }],
    }
}

/// The work stands at the merge of the `judged` flow with nothing new to run it, and waits for a new version of what
/// runs it: the text, which only the writer writes, and the verdict, which the owner or the judge writes.
pub fn waits_for_what_runs_the_merge() -> Decision {
    Decision::Wait {
        at: "merge".into(),
        on: vec![
            Waited::New {
                block: "text".into(),
                by: vec![Maker::Cell { cell: "write".into() }],
            },
            Waited::New {
                block: "verdict".into(),
                by: vec![Maker::Owner, Maker::Cell { cell: "judge".into() }],
            },
        ],
    }
}

/// The source outside the work that writes whether the items a work depends on merged: the only one that can make a
/// test of them hold.
pub fn dependencies() -> Maker {
    Maker::Outside {
        source: DEPENDENCIES.to_string(),
    }
}

/// The place of the last write by a person or the outside.
pub fn last_written(h: &H, work: WorkNumber) -> Seq {
    let kept = h.d().work(work).expect("the work is there");
    kept.work.records.written.last().expect("a write").at
}

/// The block's id.
pub fn block(name: &str) -> BlockId {
    BlockId::from(name)
}

/// Whether the work's item ran at this place, where its first run began: its block of the engine's running datum, where
/// its flow has one, said so then; or the work stood in its project's queue to check and merge as the block came to
/// hold it back, which it finishes in ([`decide::queued_as_stopped`]), on the records before the place.
fn ran_from_its_start(flow: &Compiled, work: &Work, at: Seq) -> bool {
    let Some((block, _)) = (flow.blocks.iter()).find(|(_, b)| b.writers.outside.as_deref() == Some(driver::RUNNING))
    else {
        return true;
    };
    let Some(version) = decide::latest_version(&work.records, block, Some(at)) else {
        return false;
    };
    let view = decide::version_view(&work.records, block, version);
    view.and_then(|view| view.value).as_deref() == Some(driver::RUNNING_NOW)
        || decide::queued_as_stopped(&flow.flow, &work.records.before(at))
}

/// Whether the run's round of this number failed and the engine paused the work for it, which was not let on since:
/// the engine paused it after the round began, as for its failure or its going over the budget, and no letting on came
/// after the round's beginning.
pub fn failure_paused(work: &Work, run: RunId, number: usize) -> bool {
    if number == 0 || !matches!(work.back.get(&(run, number)).map(|b| &**b), Some(Back::Failed { .. })) {
        return false;
    }
    let r = &work.records;
    let Some(began) = r.rounds.iter().filter(|e| e.run == run).map(|e| e.at).nth(number - 1) else {
        return false;
    };
    // The engine's pause of the works going on as it started is no pause for a failure.
    let paused =
        (r.pauses.iter()).any(|p| p.paused && p.by == decide::Pauser::Engine && p.batch.is_none() && p.at > began);
    let let_on = (r.pauses.iter()).any(|p| !p.paused && p.at > began);
    paused && !let_on
}

/// The work with its moments joined where one follows another at the same time: what was added to it, and when each
/// entry was added, however the calls that added them were cut. A stop puts the engine's pauses of the works between
/// two things a call would have added at once, and letting them on adds the second at the same time, as a moment of its
/// own.
pub fn by_time(work: &Work) -> Work {
    let mut moments: Vec<Moment> = Vec::new();
    for moment in &work.moments {
        if moments.last().is_none_or(|last| last.at != moment.at) {
            // Which launch took a thing is what an opening again changes, and no part of what was added and when.
            moments.push(Moment {
                launch: None,
                ..moment.clone()
            });
        }
    }
    Work {
        moments: moments.into(),
        ..work.clone()
    }
}

/// Everything kept of the work, told as a text that says the same whether or not the driver was opened again on the work
/// going on and the owner opened at once what it closed: what the opening and the owner's opening at that same time
/// wrote is left out, the version of the work's block of whether it runs that says it is outside the running scope
/// with the version after it that says it runs, and the slot taken back with the slot given again. Each place in the
/// records is told by its rank among the places the text names and by the time of the thing it belongs to, so that
/// what the left-out entries took of the places changes nothing.
pub fn as_kept_by_time(work: &Work) -> String {
    let mut kept = work.clone();
    let at_once = |a: Seq, b: Seq| work.time_of(a).is_some() && work.time_of(a) == work.time_of(b);
    // The versions of the block of whether the work runs that a closing and an opening at one time wrote, and that
    // time.
    let running = BlockId::from(driver::RUNNING);
    let versions: Vec<&decide::Written> = (work.records.written.iter()).filter(|w| w.block == running).collect();
    let mut reopened: BTreeSet<Seq> = BTreeSet::new();
    for pair in versions.windows(2) {
        let (out, back) = (pair[0], pair[1]);
        if out.value.as_deref() == Some(driver::OUT)
            && back.value.as_deref() == Some(driver::RUNNING_NOW)
            && at_once(out.at, back.at)
        {
            reopened.extend([out.at, back.at]);
        }
    }
    let times: BTreeSet<Option<Time>> = reopened.iter().map(|at| work.time_of(*at)).collect();
    let holds: Vec<&decide::SlotHold> = work.records.slot_holds.iter().collect();
    let mut regiven: BTreeSet<Seq> = BTreeSet::new();
    for pair in holds.windows(2) {
        let (back, given) = (pair[0], pair[1]);
        if !back.holds && given.holds && at_once(back.at, given.at) && times.contains(&work.time_of(back.at)) {
            regiven.extend([back.at, given.at]);
        }
    }
    kept.contents
        .retain(|(block, at), _| !(*block == running && reopened.contains(at)));
    kept.records.change_in_place(|r| {
        r.written = (work.records.written.iter())
            .filter(|w| !(w.block == running && reopened.contains(&w.at)))
            .cloned()
            .collect();
        r.slot_holds = (work.records.slot_holds.iter())
            .filter(|hold| !regiven.contains(&hold.at))
            .cloned()
            .collect();
    });
    // What time each place belongs to is read from the moments of the work as it was kept; they are left out of the text.
    kept.moments = Vec::new().into();
    hold_texts(&mut kept);
    test_support::by_rank(&format!("{kept:?}"), |place| format!("{:?}", work.time_of(Seq(place))))
}

/// Holds every long text of the work as read, so that the work printed gives the text and not where the store keeps it:
/// the place in a key is not renumbered as the places of the entries are.
fn hold_texts(work: &mut Work) {
    let held = |text: &work::Text| work::Text::from(text.read().expect("the text is read"));
    work.contents = (work.contents.iter())
        .map(|(at, text)| (at.clone(), held(text)))
        .collect();
    work.results = (work.results.iter()).map(|(call, text)| (*call, held(text))).collect();
    work.back = (work.back.iter())
        .map(|(round, back)| {
            let mut back = work::Back::clone(back);
            match &mut back {
                work::Back::HandedIn(handed) => handed.iter_mut().for_each(|h| h.content = held(&h.content)),
                work::Back::Returned { handed, read, seen, .. } => {
                    (handed.iter_mut().chain(read).chain(seen)).for_each(|h| h.content = held(&h.content))
                }
                work::Back::Asked(_) | work::Back::Failed { .. } => {}
            }
            (*round, std::sync::Arc::new(back))
        })
        .collect();
}

/// Who paused the work and in which batch, as the driver holds it now; none where it is not paused.
pub fn pause_of(h: &H, work: WorkNumber) -> Option<(Pauser, Option<u64>)> {
    let kept = h.d().work(work).expect("the work");
    decide::pause(&kept.work.records).map(|pause| (pause.by, pause.batch))
}

impl H {
    /// Complete a messages tool call in the same transaction as its message.
    pub fn send_to_architect(&mut self, work: WorkNumber, call: HaltId, text: String) {
        self.send_to(work, call, work::talk::Who::Architect, text);
    }

    /// Complete the call of the tool `conversation` with the line's message to `to`, in the same transaction.
    pub fn send_to(&mut self, work: WorkNumber, call: HaltId, to: work::talk::Who, text: String) {
        let now = self.now();
        let result = "Sent.".to_string();
        let message = driver::entries::Outgoing { to, text, fyi: false };
        let todos = (self.dm().send_message(now, work, call, message, result.clone())).expect("the line sends");
        self.answered(work, &Event::Brought { halt: call, result });
        self.given(&todos);
        self.check();
    }

    /// The work's round asks for the tool `conversation`, and its line sends this message to `to` through it, as a line
    /// replies to the owner.
    pub fn sends(&mut self, work: WorkNumber, to: work::talk::Who, text: &str) {
        self.returns(work, Came::asks(vec![tool(driver::entries::CONVERSATION)]));
        let kept = self.d().work(work).expect("the work");
        let call = kept.work.records.halted.last().expect("a conversation call").halt;
        self.send_to(work, call, to, text.to_string());
    }
}
