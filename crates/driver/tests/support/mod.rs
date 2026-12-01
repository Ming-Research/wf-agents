//! What the driver's tests share: small flows, a store that fails where a test says, and a harness that plays
//! everything outside the driver and checks, after every call, what must always hold.
//!
//! What the harness checks after every call that the driver took:
//! - a store opened on the same file, apart from the driver's, holds every item and every work the driver shows,
//!   exactly (principle `state-from-records`), and the main dependencies the driver shows: one of each item some item
//!   depends on, of an item that depends on it, and of a cancelled one only where every item that depends on it is
//!   cancelled, and none of any other item;
//! - no call leaves a main dependency going round that did not before, by walking what each item depends on apart from
//!   the store's own working out; and a change refused for one names only main dependencies that the change would have
//!   left going round, by the same walk; a change refused for asking for a main dependency it does not leave names only
//!   those whose item the change leaves cancelled beside another that is not, or no longer depending on the item;
//! - what the driver gives to be done, that store already says is to be done;
//! - no round and no call is given twice, and nothing answered is given again;
//! - what was given and not yet answered is exactly what the driver says is pending;
//! - no work has two rounds under way (property `one-round-of-a-work-at-a-time`);
//! - what each work does next, as the driver shows it, agrees with what is to be done for it: after a call no run is
//!   left to start or to abandon, a run goes on with its round held only while the work is paused, a work is busy
//!   with a run exactly when a round of that run is given to be done, and a work paused began no round after the
//!   pause but of a run for a note a person wrote, and none given again after it failed;
//! - the dependencies block of every work that has not ended says whether the items its item depends on have all
//!   merged or were cancelled, and its text names those still waited for; the block of a work that has ended was not
//!   written after it ended; no work began a run while its block said it waited, where its flow holds it for them, nor
//!   merged while an item it depends on had not ended; and a work never let on has started no run;
//! - no call begins a round that takes a slot and leaves more such rounds under way than the driver has slots, so more
//!   are under way only where the slots were made fewer under them; the driver says how many it has and how many are
//!   taken; no work waits for a slot while one is free; and the driver counts the works that stand paused in a batch,
//!   by who pressed it, as the store's records give them.
//!
//! When the driver says it stopped, the harness checks that what it says was kept is what the store holds.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use decide::{BlockId, CallId, Cause, Decision, End, Holder, Maker, Outsider, Pauser, RunId, Seq, Waited};
use driver::{
    Asked, Check, Children, Crowded, DEPENDENCIES, Driver, Failed, Fault, FirstWrite, Found, MERGED, NewItem, Todo,
    WAITING,
};
use engine::{Ask, Back, Came, Effect, Event, Given, Handed, Moment, Spent, Time, Work};
use flow::{Compiled, Has, Kind, Source, compile};
use rusqlite::Connection;
use rusqlite::types::Value;
use store::{First, Item, ItemChange, ItemNumber, Storage, Store, WorkHead, WorkNumber};
use tempfile::TempDir;

/// The time of the first thing a test does.
pub const START: u64 = 1_800_000_000_000;

/// What a home added for an item a test adds with no place says of itself.
const HOME_WHY: &str = "the home of an item a test adds with no place";

/// What the engine has: the driver's own sources outside a work, and the act `merge`.
pub fn has() -> Has {
    Has {
        sources: [DEPENDENCIES.to_string(), driver::START.to_string(), "main".to_string()].into(),
        acts: ["merge".to_string(), "start".to_string()].into(),
        ..Default::default()
    }
}

/// The words the engine says to the owner, as the files beside the repository's flows have them: what a flow compiled
/// without them says in their places is nothing, as the engine refuses to start on.
pub fn beside() -> BTreeMap<String, String> {
    [(
        flow::waits_file(),
        include_str!("../../../../flow/agents/waits.toml").to_string(),
    )]
    .into()
}

/// A flow compiled from the text of its files, beside it the words the engine says to the owner, as beside the
/// repository's flows.
pub fn compiled(flow: &str, cells: &[(&str, &str)]) -> Compiled {
    let source = Source {
        flow: flow.to_string(),
        cells: (cells.iter())
            .map(|(id, text)| (id.to_string(), text.to_string()))
            .collect(),
        files: beside(),
        ..Default::default()
    };
    compile(&source, &has()).expect("the definition compiles")
}

/// The block the driver writes as the owner starts a work, which runs the first cell of each flow.
const START_BLOCK: &str = r#"
        [blocks.start]
        outside = "start"
        writes = { text = "The owner started the work." }
"#;

/// The dependencies block, which the driver writes, and the named test the first cell of a flow waits on: that every
/// item the work's item depends on has merged or was cancelled.
const DEPENDENCIES_BLOCK: &str = r#"
        [blocks.deps]
        values = ["waiting", "merged"]
        outside = "dependencies"
        writes = { merged = "Every item this one depends on has merged.", waiting = "Waits for the items {items} to merge.", between = ", " }
        [tests.ready]
        says = "Every item this one depends on has merged"
        kind = "all"
        reads = ["deps"]
        is = "merged"
"#;

/// A writer that waits for the items its item depends on to have merged, and reads a request and the opinions on what
/// it wrote; a judge that writes opinions for it and a verdict, a choice, yes until it is written; and the merge, the
/// engine's own cell, which waits while the verdict is no.
/// Returns may be sent back twice, a run may make three calls, and a cell may go round three times.
pub fn judged() -> Compiled {
    let flow = format!(
        r#"
        name = "judged"
        order = ["write", "judge", "merge"]
        [limits]
        runs = 3
        returns = 2
        calls = 3
        [lines.main]
        [lines.other]
        [blocks.request]
        people = true
        [blocks.opinions]
        people = true
        [blocks.text]
        [blocks.verdict]
        values = ["yes", "no"]
        default = "yes"
        people = true
        [blocks.merged]
        shown = true
        {START_BLOCK}
        {DEPENDENCIES_BLOCK}"#
    );
    let write = r#"
        title = "Write"
        kind = "agent"
        effort = "high"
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
        requires = { verdict = "yes" }
        watches = ["text", "verdict"]
        outputs = ["merged"]
    "#;
    compiled(&flow, &[("write", write), ("judge", judge), ("merge", merge)])
}

/// A draft that waits for the items its item depends on to have merged and is run by the owner's start and a request,
/// and the merge.
pub fn short() -> Compiled {
    let flow = format!(
        r#"
        name = "short"
        order = ["draft", "merge"]
        [limits]
        runs = 2
        returns = 2
        calls = 3
        [lines.main]
        [blocks.request]
        people = true
        [blocks.plan]
        [blocks.merged]
        shown = true
        {START_BLOCK}
        {DEPENDENCIES_BLOCK}"#
    );
    let draft = r#"
        title = "Draft"
        kind = "agent"
        effort = "high"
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
    compiled(&flow, &[("draft", draft), ("merge", merge)])
}

/// A writer, run by the owner's start and a request, and the merge, with no dependencies block: a work on it does not
/// wait for other items.
pub fn plain() -> Compiled {
    let flow = format!(
        r#"
        name = "plain"
        order = ["write", "merge"]
        [limits]
        runs = 2
        returns = 2
        calls = 3
        [lines.main]
        [blocks.request]
        people = true
        [blocks.text]
        [blocks.merged]
        shown = true
        {START_BLOCK}"#
    );
    let write = r#"
        title = "Write"
        kind = "agent"
        effort = "high"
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
    compiled(&flow, &[("write", write), ("merge", merge)])
}

/// A writer, run by the owner's start and a request; a check of the text, which alone writes whether it passed, a choice
/// that no block of its own would let the work go on beyond; and the merge, which waits for the check's yes. A work on
/// it whose check hands in nothing is stalled at the merge, and the check's return is taken. It is not among
/// [`flows`], and a test that needs it opens the driver on it.
pub fn checked() -> Compiled {
    let flow = format!(
        r#"
        name = "checked"
        order = ["write", "check", "merge"]
        [limits]
        runs = 2
        returns = 2
        calls = 3
        [lines.main]
        [blocks.request]
        people = true
        [blocks.text]
        [blocks.checked]
        values = ["yes", "no"]
        [blocks.merged]
        shown = true
        {START_BLOCK}"#
    );
    let write = r#"
        title = "Write"
        kind = "agent"
        effort = "high"
        line = "main"
        task = "Write the text the request asks for."
        watches = ["start", "request"]
        outputs = ["text"]

        [kinds]
        start = "last_and_latest"
        request = "last_and_latest"
    "#;
    let check = r#"
        title = "Check"
        kind = "agent"
        effort = "high"
        line = "main"
        task = "Check the text."
        watches = ["text"]
        outputs = ["checked"]

        [kinds]
        text = "last_and_latest"
    "#;
    let merge = r#"
        title = "Merge"
        kind = "engine"
        act = "merge"
        requires = { checked = "yes" }
        watches = ["checked"]
        outputs = ["merged"]
    "#;
    compiled(&flow, &[("write", write), ("check", check), ("merge", merge)])
}

/// A flow whose first cell is the engine's act that starts a work, which makes the work's branch, and then the merge:
/// the flow of a work whose item may continue a branch or a pull request. It is not among [`flows`], and a test that
/// needs it opens the driver on it.
pub fn placing() -> Compiled {
    let flow = format!(
        r#"
        name = "placing"
        order = ["place", "merge"]
        [limits]
        runs = 2
        returns = 2
        calls = 3
        [lines.main]
        [blocks.place]
        shown = true
        [blocks.merged]
        shown = true
        {START_BLOCK}"#
    );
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
    compiled(&flow, &[("place", place), ("merge", merge)])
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
        [lines.main]
        [blocks.place]
        shown = true
        [blocks.merged]
        shown = true
        [blocks.start]
        values = ["go", "stay"]
        default = "go"
        outside = "start"
        writes = { text = "The owner started the work." }
    "#;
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
    compiled(flow, &[("place", place), ("merge", merge)])
}

/// Every flow the driver is given.
pub fn flows() -> Vec<Compiled> {
    vec![judged(), short(), plain()]
}

/// The flow of a deliverable item as the repository defines it (`flow/deliver`), compiled against what the engine has
/// for it: the driver's source and the act `deliver`.
pub fn deliver() -> Compiled {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow/deliver");
    let source = flow::read(&dir).expect("the deliver flow is read");
    let has = Has {
        sources: [DEPENDENCIES.to_string()].into(),
        texts: driver::texts(),
        acts: ["deliver".to_string()].into(),
        ..Default::default()
    };
    compile(&source, &has).expect("the deliver flow compiles")
}

/// A database file in a directory of its own, which goes with it.
pub struct Db {
    _dir: TempDir,
    pub path: PathBuf,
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
        Self { _dir: dir, path }
    }

    /// A store on the file, opened anew.
    pub fn open(&self) -> Store {
        Store::open(&self.path).expect("the store opens")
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
    /// The keeping of a batch of pauses.
    PauseBatch,
    /// The turning off of the retired pause of everything.
    EndRetiredPause,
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
            Plan::Untimed { .. } => Ok(()),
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
        under: &[ItemNumber],
        why: Option<&str>,
    ) -> Result<(ItemNumber, WorkNumber), store::Fault> {
        self.call(Op::Add)?;
        self.store.add(item, flow, at, first, under, why)
    }

    fn change(
        &mut self,
        at: Time,
        why: Option<&str>,
        changes: &[(ItemNumber, ItemChange)],
        works: &[(WorkNumber, &Work)],
    ) -> Result<(), store::Fault> {
        self.call(Op::Change)?;
        self.store.change(at, why, changes, works)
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

    fn load(&self, work: WorkNumber) -> Result<Work, store::Fault> {
        self.call(Op::Load)?;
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

    fn keep_pause_batch(&mut self, at: Time) -> Result<u64, store::Fault> {
        self.call(Op::PauseBatch)?;
        self.store.keep_pause_batch(at)
    }

    fn pause_batches(&self) -> Result<Vec<store::PauseBatch>, store::Fault> {
        self.store.pause_batches()
    }

    fn retired_pauses(&self) -> Result<Vec<store::RetiredPause>, store::Fault> {
        self.store.retired_pauses()
    }

    fn end_retired_pause(&mut self, at: Time) -> Result<(), store::Fault> {
        self.call(Op::EndRetiredPause)?;
        self.store.end_retired_pause(at)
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

    fn set_moving_on(&mut self, moving: bool, at: Time) -> Result<(), store::Fault> {
        self.store.set_moving_on(moving, at)
    }

    fn accounts(&self) -> Result<Vec<store::AccountRecord>, store::Fault> {
        self.store.accounts()
    }

    fn keep_account(&mut self, record: &store::AccountRecord) -> Result<(), store::Fault> {
        self.store.keep_account(record)
    }

    fn stops(&self) -> Result<Vec<store::StopRecord>, store::Fault> {
        self.store.stops()
    }

    fn keep_stop(&mut self, record: &store::StopRecord) -> Result<(), store::Fault> {
        self.store.keep_stop(record)
    }

    fn add_observation(&mut self, new: &store::NewObservation, at: Time) -> Result<u64, store::Fault> {
        self.store.add_observation(new, at)
    }

    fn engine_observations(&self) -> Result<Vec<store::Observation>, store::Fault> {
        self.store.engine_observations()
    }

    fn slots_set(&self) -> Result<Vec<store::SlotsRecord>, store::Fault> {
        self.store.slots_set()
    }

    fn keep_slots(&mut self, record: &store::SlotsRecord) -> Result<(), store::Fault> {
        self.store.keep_slots(record)
    }

    fn nightly_reads(&self) -> Result<Vec<store::NightlyRead>, store::Fault> {
        self.store.nightly_reads()
    }

    fn keep_nightly(&mut self, read: &store::NightlyRead) -> Result<(), store::Fault> {
        self.store.keep_nightly(read)
    }

    fn keep_flow(&mut self, kept: &store::KeptFlow) -> Result<(), store::Fault> {
        self.store.keep_flow(kept)
    }

    fn outlines(&self) -> Result<Vec<store::KeptOutline>, store::Fault> {
        self.store.outlines()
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
/// call, with as many slots as the tests that do not count them never fill ([`SLOTS`]).
pub fn open_on_flows(db: &Db, plan: Plan, flows: Vec<Compiled>, now: Time) -> (Opened, Arc<Mutex<Calls>>) {
    open_on_slots(db, plan, flows, SLOTS, now)
}

/// Opens a driver on the file with these flows and this many slots, through the store of the tests failing as the plan
/// says from its first call.
pub fn open_on_slots(
    db: &Db,
    plan: Plan,
    flows: Vec<Compiled>,
    slots: usize,
    now: Time,
) -> (Opened, Arc<Mutex<Calls>>) {
    open_with_policy(db, plan, flows, slots, None, None, now)
}

/// Opens a driver as [`open_on_slots`] does, with this policy of the lines' sessions and the tool `run_tests`, by which a
/// result of it is given.
pub fn open_with_policy(
    db: &Db,
    plan: Plan,
    flows: Vec<Compiled>,
    slots: usize,
    policy: Option<driver::Policy>,
    tests_tool: Option<flow::agents::Tool>,
    now: Time,
) -> (Opened, Arc<Mutex<Calls>>) {
    let (store, calls) = Failing::new(db.open());
    calls.lock().expect("the calls are noted").plan = plan;
    // The flow of the homes the items of a store stand under, where the test brings none.
    let mut flows = flows;
    if !flows.iter().any(|flow| flow.name == "deliver") {
        flows.push(deliver());
    }
    (
        Driver::open(Box::new(store), flows, slots, policy, tests_tool, now),
        calls,
    )
}

/// The slots of the driver in the tests that do not count them: more than any of them has works.
pub const SLOTS: usize = 1000;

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

/// The project the tests' items belong to where a test names none.
pub const PROJECT: &str = "one";

/// An item to add with no first writes, of [`PROJECT`], paused: its work begins nothing until it is let on.
pub fn new_item(title: &str, depends_on: &[ItemNumber], flow: &str) -> NewItem {
    NewItem {
        title: title.to_string(),
        level: "1".to_string(),
        project: PROJECT.to_string(),
        depends_on: depends_on.to_vec(),
        tags: Vec::new(),
        continues: None,
        flow: flow.to_string(),
        writes: Vec::new(),
        why: None,
        waits_for: Vec::new(),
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
    /// Every round and call the driver ever gave.
    pub ever: BTreeSet<String>,
    /// Every round and call answered.
    pub answered: BTreeSet<String>,
    /// Every stop of a round and withdrawal of a call the driver ever gave.
    pub undone: BTreeSet<String>,
    /// The works that were ever let on.
    pub let_on: BTreeSet<WorkNumber>,
    /// Whether every call is followed by the checks; a long run of histories checks only where it says.
    pub checking: bool,
    /// Whether the checks read what needs the planner, so that one thing happens between two reads of it; a test that
    /// has several happen between them reads it itself ([`H::attention_is_as_afresh`]).
    pub reads_attention: bool,
    /// The works a test made faulty behind the driver's back, whose decisions are not checked.
    pub faulty: BTreeSet<WorkNumber>,
    /// The flows the driver is opened with, each time.
    pub flows: Vec<Compiled>,
    /// The slots the driver is opened with, each time, and was last given.
    pub slots: usize,
    /// How many rounds that take a slot the driver's last call began.
    pub begun: usize,
    /// What makes the policy of the lines' sessions the driver is opened with, each time; none for no policy.
    pub policy: Option<fn() -> driver::Policy>,
    /// The tool `run_tests` the driver is opened with, by which a result of it is given, each time; none for a result
    /// whole.
    pub tests_tool: Option<flow::agents::Tool>,
    /// The main dependencies that go round, by the item depended on and its main dependent, as the last check found
    /// them: no call of the driver adds one ([`going_round`]).
    pub going_round: std::cell::RefCell<BTreeSet<(ItemNumber, ItemNumber)>>,
    /// How many changes the driver refused for a main dependency that would go round, each checked by
    /// [`H::held_to_a_refusal_for_detours`].
    pub detours_refused: usize,
    /// How many changes the driver refused for asking for a main dependency it does not leave, each checked by
    /// [`H::held_to_a_refusal_for_a_main_not_left`].
    pub not_main_refused: usize,
    /// How many changes the driver refused for leaving an item with no parent, each checked by
    /// [`H::held_to_a_refusal_for_orphans`].
    pub orphaned_refused: usize,
    /// The home of each item a test adds with no place, by the item: a root of its own that only it stands under, paused
    /// for good with a reason so that its work, which waits for the item, never ends. Its own, so that no item stands
    /// under a home that another item of the test reaches it through, and no home is given more children than the
    /// driver allows.
    pub homes: BTreeMap<ItemNumber, ItemNumber>,
    /// The works of those homes, which wait for the item each stands over like any work that waits for items.
    pub home_works: BTreeSet<WorkNumber>,
    /// Whether an item that [`perform`] adds with no place stands under a home that another item stands under, where no
    /// item it depends on, directly or through others, does, rather than under a home of its own: a history of many
    /// steps keeps fewer works.
    pub share_homes: bool,
}

/// Each main dependency that goes round, by the item depended on and its main dependent: the main dependent is of the
/// project of the item and reaches the item through another dependent of it of that project. Worked out here by
/// walking what each item depends on, apart from the store's own working out.
pub fn going_round(items: &[Item], mains: &store::Mains) -> BTreeSet<(ItemNumber, ItemNumber)> {
    let project: BTreeMap<ItemNumber, Option<&str>> = items.iter().map(|i| (i.number, i.project.as_deref())).collect();
    let depends: BTreeMap<ItemNumber, &[ItemNumber]> =
        items.iter().map(|i| (i.number, i.depends_on.as_slice())).collect();
    let reaches = |from: ItemNumber, to: ItemNumber| {
        let mut seen = BTreeSet::new();
        let mut left = vec![from];
        while let Some(at) = left.pop() {
            for on in depends[&at] {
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
            project[*main] == project[*of]
                && items.iter().any(|other| {
                    other.number != **main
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

impl H {
    /// The driver opened on an empty store, with every flow: it has nothing to do.
    pub fn new() -> Self {
        Self::with(flows())
    }

    /// The driver opened on an empty store, with these flows: it has nothing to do.
    pub fn with(flows: Vec<Compiled>) -> Self {
        Self::with_slots(flows, SLOTS)
    }

    /// The driver opened on an empty store, with these flows and this many slots: it has nothing to do.
    pub fn with_slots(flows: Vec<Compiled>, slots: usize) -> Self {
        Self::with_policy(flows, slots, None)
    }

    /// The driver opened on an empty store, with these flows, this many slots and the policy this makes, each time it
    /// is opened: it has nothing to do.
    pub fn with_policy(mut flows: Vec<Compiled>, slots: usize, policy: Option<fn() -> driver::Policy>) -> Self {
        // The flow of the item every other stands under, where a test brings none.
        if !flows.iter().any(|flow| flow.name == "deliver") {
            flows.push(deliver());
        }
        let db = Db::new();
        let made = policy.map(|make| make());
        let (opened, calls) = open_with_policy(&db, Plan::Never, flows.clone(), slots, made, None, Time(START));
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
            ever: BTreeSet::new(),
            answered: BTreeSet::new(),
            undone: BTreeSet::new(),
            let_on: BTreeSet::new(),
            checking: true,
            reads_attention: true,
            faulty: BTreeSet::new(),
            flows,
            slots,
            begun: 0,
            policy,
            tests_tool: None,
            going_round: std::cell::RefCell::new(BTreeSet::new()),
            detours_refused: 0,
            not_main_refused: 0,
            orphaned_refused: 0,
            homes: BTreeMap::new(),
            home_works: BTreeSet::new(),
            share_homes: false,
        }
    }

    pub fn d(&self) -> &Driver {
        self.driver.as_ref().expect("the driver is open")
    }

    pub fn dm(&mut self) -> &mut Driver {
        self.driver.as_mut().expect("the driver is open")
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

    /// Adds an item, whose work is added paused, and has the owner let its work on at once.
    pub fn add_let_on(&mut self, new: NewItem) -> (ItemNumber, WorkNumber) {
        let (item, work) = self.add(new);
        self.let_on(work);
        (item, work)
    }

    /// A root of its own for an item that a test adds with no place to stand under: a root of the tree, paused for good
    /// with a reason.
    pub fn home_new() -> NewItem {
        NewItem {
            root: true,
            why: Some(HOME_WHY.to_string()),
            ..new_item("home", &[], "deliver")
        }
    }

    /// The last item added, with its work.
    pub fn latest(&self) -> (ItemNumber, WorkNumber) {
        (self.d().works())
            .map(|kept| (kept.head.item, kept.head.number))
            .max()
            .expect("an item was added")
    }

    /// The works of the items the tests added, the homes they stand under left out.
    pub fn tested(&self) -> impl Iterator<Item = driver::Kept<'_>> {
        (self.d().works()).filter(|kept| !self.home_works.contains(&kept.head.number))
    }

    /// The home an item that depends on these stands under where homes are shared ([`H::share_homes`]): the lowest-numbered
    /// of the homes that stand over none of the items it depends on, directly or through others, none where there is
    /// none: a home that stood over one of them would reach it through the new item as well, which a main dependency
    /// may not.
    pub fn shared_home(&self, depends_on: &[ItemNumber]) -> Option<ItemNumber> {
        let mut avoid = BTreeSet::new();
        let mut seen = BTreeSet::new();
        let mut stack = depends_on.to_vec();
        while let Some(item) = stack.pop() {
            if !seen.insert(item) {
                continue;
            }
            avoid.extend(self.homes.get(&item).copied());
            if let Some(kept) = self.d().works().find(|kept| kept.head.item == item) {
                stack.extend(kept.item.depends_on.iter().copied());
            }
        }
        (self.homes.values().copied())
            .filter(|home| !avoid.contains(home))
            .min()
    }

    /// Adds a home for an item that a test adds with no place to stand under.
    fn home(&mut self, now: Time) -> ItemNumber {
        let new = Self::home_new();
        let (home, work, todos, _) = self.dm().add(now, new).expect("the home of the item is added");
        self.home_works.insert(work);
        self.given(&todos);
        home
    }

    /// The item as it is added, with the home it stands under where the test gives it no place, under an item or as a root.
    fn placed(&mut self, now: Time, new: NewItem) -> (NewItem, Option<ItemNumber>) {
        if new.root || !new.under.is_empty() {
            return (new, None);
        }
        let home = self.home(now);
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
        // The driver holds what the store does, which every act is checked to leave so.
        let before = self.d().works().count();
        // A home is added only to be stood under by the item added next, whose check holds the home to the same.
        let is_home = new.root && new.why.as_deref() == Some(HOME_WHY);
        match self.dm().add(now, new) {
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
        let before = self.reader.load(work).ok();
        match self.dm().happened(now, work, event.clone()) {
            Ok(todos) => {
                if matches!(event, Event::Resumed) {
                    self.let_on.insert(work);
                }
                self.answered(work, &event);
                self.given(&todos);
                if self.checking {
                    self.check();
                }
                Outcome::Done(todos)
            }
            Err(Failed::Stopped { fault, kept }) => {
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
                    if matches!(event, Event::Resumed) {
                        self.let_on.insert(work);
                    }
                    self.answered(work, &event);
                }
                Outcome::Stopped { kept }
            }
            Err(other) => panic!("what happened was refused: {other:?}"),
        }
    }

    /// Whoever plans the work changes an item at this time, which the driver takes, or refuses leaving everything as it
    /// was, unless its store stops it; a refusal gives nothing to be done.
    pub fn try_change(&mut self, now: Time, asked: Vec<(ItemNumber, Asked)>) -> Outcome<Vec<Todo>> {
        let before = self.state();
        let items = self.reader.items().expect("the items are read");
        let works: Vec<Work> = self
            .reader
            .works()
            .expect("the works are read")
            .iter()
            .map(|head| self.reader.load(head.number).expect("the work loads"))
            .collect();
        let wanted = asked.clone();
        match self.dm().change(now, Some("the planner says why"), asked) {
            Ok((changed, todos, _)) => {
                self.held_to_the_main_dependencies_asked(&wanted, &changed);
                self.given(&todos);
                if self.checking {
                    self.check();
                }
                Outcome::Done(todos)
            }
            Err(Failed::Stopped { fault, kept }) => {
                self.stopped(&fault);
                // What is kept of changes asked together is their items' records and their works' cancels and reopens,
                // all at once: kept means either is, and not kept that neither is.
                let after = self.reader.items().expect("the items are read");
                let works_after: Vec<Work> = (self.reader.works().expect("the works are read").iter())
                    .map(|head| self.reader.load(head.number).expect("the work loads"))
                    .collect();
                let ends = |works: &[Work]| -> Vec<(usize, usize, usize)> {
                    works
                        .iter()
                        .map(|w| {
                            (
                                w.records.cancels.len(),
                                w.records.reopens.len(),
                                w.records.outside_merges.len(),
                            )
                        })
                        .collect()
                };
                let changed = after != items || ends(&works_after) != ends(&works);
                assert_eq!(
                    kept, changed,
                    "the driver said kept: {kept} of a change, and the store says otherwise"
                );
                Outcome::Stopped { kept }
            }
            Err(Failed::Detour(found)) => {
                assert_eq!(self.state(), before, "a refused change changed the driver or the store");
                self.held_to_a_refusal_for_detours(&items, &wanted, &found);
                self.detours_refused += 1;
                Outcome::Done(Vec::new())
            }
            Err(Failed::NotMain(found)) => {
                assert_eq!(self.state(), before, "a refused change changed the driver or the store");
                self.held_to_a_refusal_for_a_main_not_left(&items, &wanted, &found);
                self.not_main_refused += 1;
                Outcome::Done(Vec::new())
            }
            Err(Failed::Orphaned(found)) => {
                assert_eq!(self.state(), before, "a refused change changed the driver or the store");
                self.held_to_a_refusal_for_orphans(&items, &wanted, &found);
                self.orphaned_refused += 1;
                Outcome::Done(Vec::new())
            }
            Err(Failed::Several(failed)) => {
                assert_eq!(self.state(), before, "a refused change changed the driver or the store");
                assert!(failed.len() > 1, "a refusal for several causes names {}", failed.len());
                for cause in &failed {
                    match cause {
                        Failed::Detour(found) => {
                            self.held_to_a_refusal_for_detours(&items, &wanted, found);
                            self.detours_refused += 1;
                        }
                        Failed::NotMain(found) => {
                            self.held_to_a_refusal_for_a_main_not_left(&items, &wanted, found);
                            self.not_main_refused += 1;
                        }
                        Failed::Orphaned(found) => {
                            self.held_to_a_refusal_for_orphans(&items, &wanted, found);
                            self.orphaned_refused += 1;
                        }
                        Failed::Crowded(_) => {}
                        other => panic!("a change was refused for several causes, one of them {other:?}"),
                    }
                }
                Outcome::Done(Vec::new())
            }
            Err(Failed::NotChanged { .. } | Failed::NoSuchItem(_)) => {
                assert_eq!(self.state(), before, "a refused change changed the driver or the store");
                Outcome::Done(Vec::new())
            }
            Err(other) => panic!("the change was refused for no reason a change has: {other:?}"),
        }
    }

    /// Holds a refusal for items that would stand with no parent to what the act would have left, worked out here from
    /// the items and how each work stood and what was asked, apart from the driver's own working out: each item it
    /// names had a parent before, and has none in what the act leaves, where an item that has not ended needs a parent
    /// that has not ended, and one that has ended any parent.
    fn held_to_a_refusal_for_orphans(&self, items: &[Item], asked: &[(ItemNumber, Asked)], found: &[driver::Orphan]) {
        assert!(!found.is_empty(), "a refusal for items with no parent names none");
        let mut ended: BTreeMap<ItemNumber, bool> = (self.d().works())
            .map(|kept| {
                (
                    kept.head.item,
                    matches!(self.decision(kept.head.number), Decision::Ended(_)),
                )
            })
            .collect();
        let before = ended.clone();
        let mut after = items.to_vec();
        for (number, change) in asked {
            match change {
                Asked::Item(ItemChange::DependsOn(on)) => {
                    let item = after
                        .iter_mut()
                        .find(|item| item.number == *number)
                        .expect("the item is there");
                    item.depends_on.push(*on);
                }
                Asked::Item(ItemChange::NoLongerDependsOn(on)) => {
                    let item = after
                        .iter_mut()
                        .find(|item| item.number == *number)
                        .expect("the item is there");
                    item.depends_on.retain(|has| has != on);
                }
                Asked::Cancel | Asked::MergedOutside(_) => {
                    ended.insert(*number, true);
                }
                Asked::Reopen => {
                    ended.insert(*number, false);
                }
                _ => {}
            }
        }
        let parented = |items: &[Item], ended: &BTreeMap<ItemNumber, bool>, number: ItemNumber| {
            items.iter().any(|other| {
                other.depends_on.contains(&number)
                    && (ended[&number] || !ended.get(&other.number).copied().unwrap_or(false))
            })
        };
        for orphan in found {
            let number = orphan.item.expect("a change leaves no item that is not there");
            assert_eq!(
                orphan.unfinished, !ended[&number],
                "the refusal says wrongly whether {number} has ended"
            );
            assert!(
                !parented(&after, &ended, number),
                "the act was refused for {number} left with no parent, and it has one: {asked:?}"
            );
            assert!(
                parented(items, &before, number),
                "the act was refused for {number} left with no parent, and it had none before: {asked:?}"
            );
        }
    }

    /// Holds a refusal for main dependencies that would go round to what the act would have left, worked out here from
    /// the items as they stood and what was asked, by walking what each item depends on, apart from the driver's own
    /// working out: each one it names is the main dependency of its item as it stood or as the act sets it, goes round
    /// by that walk, did not go round before, and goes round through an item that depends on the item too.
    fn held_to_a_refusal_for_detours(&self, items: &[Item], asked: &[(ItemNumber, Asked)], found: &[driver::Detour]) {
        assert!(
            !found.is_empty(),
            "a refusal for main dependencies going round names none"
        );
        let mut after = items.to_vec();
        let mut mains = self.d().mains().clone();
        for (number, change) in asked {
            let item = after
                .iter_mut()
                .find(|item| item.number == *number)
                .expect("the item is there");
            match change {
                Asked::Item(ItemChange::DependsOn(on)) => item.depends_on.push(*on),
                Asked::Item(ItemChange::NoLongerDependsOn(on)) => item.depends_on.retain(|has| has != on),
                Asked::Item(ItemChange::Main(on)) => {
                    mains.insert(*on, *number);
                }
                _ => {}
            }
        }
        let round = going_round(&after, &mains);
        let known = self.going_round.borrow();
        for detour in found {
            let at = (detour.of, detour.main);
            assert!(
                round.contains(&at),
                "the act was refused for a main dependency that would not go round: {detour:?} of {asked:?}"
            );
            assert!(
                !known.contains(&at),
                "the act was refused for a main dependency that went round before it: {detour:?} of {asked:?}"
            );
            assert!(
                after
                    .iter()
                    .any(|item| item.number == detour.through && item.depends_on.contains(&detour.of)),
                "the act was refused naming an item that does not depend on the item: {detour:?} of {asked:?}"
            );
        }
    }

    /// Holds that each main dependency a change that was made asked for, the last asked of an item, is the one the
    /// driver shows once the changes were made: a change reported as made is one the driver then shows.
    fn held_to_the_main_dependencies_asked(&self, asked: &[(ItemNumber, Asked)], changed: &[bool]) {
        let mut last: BTreeMap<ItemNumber, ItemNumber> = BTreeMap::new();
        for ((item, change), made) in asked.iter().zip(changed) {
            if let (Asked::Item(ItemChange::Main(of)), true) = (change, made) {
                last.insert(*of, *item);
            }
        }
        for (of, by) in last {
            assert_eq!(
                self.d().main_dependent(of),
                Some(by),
                "a main dependency asked for and reported as made is not the one the driver shows: {asked:?}"
            );
        }
    }

    /// Holds a refusal for main dependencies asked for and not left to what the act would have left, worked out here
    /// from the items as they stood and what was asked: each one it names was asked for by a change of the act, and, as
    /// the act leaves the items, its item no longer depends on the item it was to be the main dependency of, or is
    /// cancelled beside another that depends on that item and is not; and the one it says stands instead depends on it.
    fn held_to_a_refusal_for_a_main_not_left(
        &self,
        items: &[Item],
        asked: &[(ItemNumber, Asked)],
        found: &[driver::NotMain],
    ) {
        assert!(!found.is_empty(), "a refusal for a main dependency not left names none");
        let mut after = items.to_vec();
        let mut cancelled: BTreeSet<ItemNumber> = (self.d().works())
            .filter(|kept| self.decision(kept.head.number) == Decision::Ended(End::Cancelled))
            .map(|kept| kept.head.item)
            .collect();
        for (number, change) in asked {
            let item = after
                .iter_mut()
                .find(|item| item.number == *number)
                .expect("the item is there");
            match change {
                Asked::Item(ItemChange::DependsOn(on)) => item.depends_on.push(*on),
                Asked::Item(ItemChange::NoLongerDependsOn(on)) => item.depends_on.retain(|has| has != on),
                Asked::Cancel => {
                    cancelled.insert(*number);
                }
                Asked::Reopen => {
                    cancelled.remove(number);
                }
                _ => {}
            }
        }
        for not in found {
            assert!(
                asked
                    .iter()
                    .any(|(number, change)| *number == not.asked && *change == Asked::Item(ItemChange::Main(not.of))),
                "the act was refused for a main dependency it did not ask for: {not:?} of {asked:?}"
            );
            let depend_on = |of: ItemNumber| -> Vec<ItemNumber> {
                (after.iter())
                    .filter(|item| item.depends_on.contains(&of))
                    .map(|item| item.number)
                    .collect()
            };
            let beside: Vec<ItemNumber> = depend_on(not.of)
                .into_iter()
                .filter(|item| *item != not.asked)
                .collect();
            let depends = depend_on(not.of).contains(&not.asked);
            assert!(
                !depends || (cancelled.contains(&not.asked) && beside.iter().any(|item| !cancelled.contains(item))),
                "the act was refused for a main dependency that it would leave: {not:?} of {asked:?}"
            );
            assert!(
                not.instead.is_some() == !beside.is_empty()
                    && not.instead.is_none_or(|instead| beside.contains(&instead)),
                "the act was refused naming another main dependent than one that depends on the item: {not:?} of {asked:?}"
            );
        }
    }

    /// The owner presses Pause all, which the driver must take; and gives what is to be done.
    pub fn pause_all(&mut self) -> Vec<Todo> {
        let now = self.now();
        match self.try_pause_all(now) {
            Outcome::Done(todos) => todos,
            Outcome::Stopped { .. } => panic!("the driver stopped"),
        }
    }

    /// The owner presses Pause all at this time, which the driver must take unless its store stops it.
    pub fn try_pause_all(&mut self, now: Time) -> Outcome<Vec<Todo>> {
        self.try_all(|driver| driver.pause_all(now))
    }

    /// The owner presses Start all, which the driver must take; and gives what is to be done.
    pub fn start_all(&mut self) -> Vec<Todo> {
        let now = self.now();
        match self.try_start_all(now) {
            Outcome::Done(todos) => todos,
            Outcome::Stopped { .. } => panic!("the driver stopped"),
        }
    }

    /// The owner presses Start all at this time, which the driver must take unless its store stops it.
    pub fn try_start_all(&mut self, now: Time) -> Outcome<Vec<Todo>> {
        self.try_all(|driver| driver.start_all(now))
    }

    /// A press of Pause all or of Start all, which the driver must take unless its store stops it: what it says it kept
    /// is what the file holds, and each work it let on is let on for the checks.
    fn try_all(&mut self, press: impl FnOnce(&mut Driver) -> Result<Vec<Todo>, Failed>) -> Outcome<Vec<Todo>> {
        let before = dump(&self.db.path);
        let paused_before = self.works_paused();
        match press(self.dm()) {
            Ok(todos) => {
                let paused_after = self.works_paused();
                self.let_on.extend(paused_before.difference(&paused_after).copied());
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
                    "the driver said kept: {kept} of a press of Pause all or Start all, and the store says otherwise"
                );
                Outcome::Stopped { kept }
            }
            Err(other) => panic!("the press was refused: {other:?}"),
        }
    }

    /// Every pause and letting on the store holds of each work, in the order they were kept.
    fn pauses_of_the_works(&self) -> BTreeMap<WorkNumber, Vec<decide::Pause>> {
        (self.reader.works().expect("the works are read").into_iter())
            .map(|head| {
                let work = self.reader.load(head.number).expect("the work loads");
                (head.number, work.records.pauses)
            })
            .collect()
    }

    /// The works the store holds paused, by whoever.
    fn works_paused(&self) -> BTreeSet<WorkNumber> {
        (self.reader.works().expect("the works are read").into_iter())
            .filter(|head| decide::paused(&self.reader.load(head.number).expect("the work loads").records))
            .map(|head| head.number)
            .collect()
    }

    /// Writes, apart from the driver, the pause of everything that an installation older than the batches kept, set or
    /// lifted by this pauser at this time: the store keeps none anew.
    pub fn keep_retired_pause(&self, paused: bool, by: Pauser, at: u64) {
        let db = Connection::open(&self.db.path).expect("the database opens");
        db.execute(
            "INSERT INTO switches (switch, is_on, by, time) VALUES ('everything_paused', ?1, ?2, ?3)",
            rusqlite::params![paused, format!("{by:?}"), at],
        )
        .expect("the retired pause is kept");
    }

    /// The owner sets the slots, which the driver must take; and gives what is to be done. The driver is opened with
    /// them from then on, as what the owner set them in keeps them.
    pub fn set_slots(&mut self, slots: usize) -> Vec<Todo> {
        let now = self.now();
        self.slots = slots;
        match self.dm().set_slots(now, slots) {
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
            works: d.works().map(|k| (k.head.clone(), k.work.clone())).collect(),
            pending: d.pending(),
            fault: d.fault().cloned(),
            file: dump(&self.db.path),
        }
    }

    /// The process stops and starts again, and the owner, having looked, lets on at once, at the time it opened, each
    /// work the driver paused as it opened ([`H::reopen`]): gives what opening gave, then what letting them on gave.
    pub fn restart(&mut self) -> Vec<Todo> {
        let mut todos = self.reopen();
        todos.extend(self.lift_the_starts_pause());
        todos
    }

    /// The owner lets on, at the time the driver opened, each work whose pause is the engine's, written in a batch as it
    /// opened and standing now; gives what letting them on gave. Works another batch holds, or paused by hand or for
    /// another cause, stay paused.
    pub fn lift_the_starts_pause(&mut self) -> Vec<Todo> {
        let held: Vec<WorkNumber> = (self.d().works())
            .filter(|kept| {
                decide::pause(&kept.work.records).is_some_and(|p| p.by == Pauser::Engine && p.batch.is_some())
            })
            .map(|kept| kept.head.number)
            .collect();
        let mut todos = Vec::new();
        for work in held {
            match self.try_on(Time(self.clock), work, Event::Resumed) {
                Outcome::Done(more) => todos.extend(more),
                Outcome::Stopped { .. } => panic!("the driver stopped"),
            }
        }
        todos
    }

    /// The process stops and starts again with these flows installed: the driver is dropped and opened anew on the same
    /// file with them. What it gives as it opens is what is outstanding from then on: a round under way is given again
    /// as its work reads on the version it is on now (decision a-move-is-read-through-the-renumberings). Gives what
    /// opening gave.
    pub fn install(&mut self, mut flows: Vec<Compiled>) -> Vec<Todo> {
        if !flows.iter().any(|flow| flow.name == "deliver") {
            flows.push(deliver());
        }
        self.flows = flows;
        self.driver = None;
        let policy = self.policy.map(|make| make());
        let (opened, calls) = open_with_policy(
            &self.db,
            Plan::Never,
            self.flows.clone(),
            self.slots,
            policy,
            self.tests_tool.clone(),
            Time(self.clock),
        );
        let (driver, todos) = opened.expect("the driver opens on the flows installed");
        self.driver = Some(driver);
        self.calls = calls;
        self.begun = self.beginning(&todos);
        self.outstanding = (todos.iter())
            .filter(|t| !matches!(t.effect, Effect::Tell { .. } | Effect::Ping { .. }))
            .cloned()
            .collect();
        if self.checking {
            self.check();
        }
        todos
    }

    /// The process stops and starts again: the driver is dropped and opened anew on a new store on the same file. It
    /// gives what was given and not yet answered, and nothing answered; opened after a stop at which nothing was
    /// left half done, it gives exactly what it said was pending. Opened while a work is going on, it pauses each such
    /// work itself, as it opens, all in one batch, and gives nothing more than what was pending: no work began a round
    /// after it was paused, which the checks hold. Where the installation kept a pause of everything that stands, the
    /// batch is that pause, by whoever set it and at the time it was set, and the pause is turned off.
    pub fn reopen(&mut self) -> Vec<Todo> {
        let whole = self.d().fault().is_none() && !self.dead();
        let before = self.d().pending();
        let standing = (self.reader.retired_pauses().expect("the retired pauses are read"))
            .last()
            .copied()
            .filter(|pause| pause.paused);
        let batches = self.reader.pause_batches().expect("the batches are read").len();
        let pauses = self.pauses_of_the_works();
        let going_on: Vec<WorkNumber> = (self.reader.works().expect("the works are read").into_iter())
            .filter(|head| {
                let work = self.reader.load(head.number).expect("the work loads");
                let flow = (self.flows.iter())
                    .find(|f| f.name == head.flow)
                    .expect("the work's flow");
                let decision = decide::decide(&flow.flow, &work.records);
                !matches!(decision, Decision::Ended(_) | Decision::Fault(_)) && !decide::paused(&work.records)
            })
            .map(|head| head.number)
            .collect();
        self.driver = None;
        let policy = self.policy.map(|make| make());
        let (opened, calls) = open_with_policy(
            &self.db,
            Plan::Never,
            self.flows.clone(),
            self.slots,
            policy,
            self.tests_tool.clone(),
            Time(self.clock),
        );
        let (driver, todos) = opened.expect("the driver opens again");
        self.driver = Some(driver);
        self.calls = calls;
        self.begun = self.beginning(&todos);
        if whole {
            assert_eq!(
                todos, before,
                "opened again, the driver gives other than what was pending"
            );
        }
        // Where works were going on, the driver paused each as it opened, in one batch, and nothing else: no other work
        // was paused or let on, and where none was going on no batch was written. A pause of everything that stood is
        // that batch's, by whoever set it and when, and is off now.
        let after = self.reader.pause_batches().expect("the batches are read");
        assert_eq!(
            after.len(),
            batches + usize::from(!going_on.is_empty()),
            "opened again, the driver wrote another number of batches than it is to"
        );
        let (by, at) = standing.map_or((Pauser::Engine, Time(self.clock)), |pause| (pause.by, pause.at));
        let now = self.pauses_of_the_works();
        for (number, kept) in &now {
            if !going_on.contains(number) {
                assert_eq!(
                    Some(kept),
                    pauses.get(number),
                    "opened again, the driver changed the pauses of work {}",
                    number.0
                );
                continue;
            }
            let work = self.reader.load(*number).expect("the work loads");
            let pause = decide::pause(&work.records).expect("a work that was going on is paused as the driver opens");
            assert_eq!(
                pause.by, by,
                "work {} was paused as the driver opened by another",
                number.0
            );
            assert_eq!(
                pause.batch,
                after.last().map(|batch| batch.n),
                "work {} was paused as the driver opened in another batch than the one it wrote",
                number.0
            );
            assert_eq!(
                kept.len(),
                pauses[number].len() + 1,
                "work {} was paused twice",
                number.0
            );
        }
        if let (Some(batch), false) = (after.last(), going_on.is_empty()) {
            assert_eq!(
                batch.time, at,
                "the batch the driver wrote as it opened is of another time"
            );
        }
        assert!(
            (self.reader.retired_pauses().expect("the retired pauses are read"))
                .last()
                .is_none_or(|pause| !pause.paused),
            "opened again, the driver left the retired pause of everything standing"
        );
        // A ping under way is lost in a stop: the time gives it again where it is still due.
        self.outstanding.retain(|t| !matches!(t.effect, Effect::Ping { .. }));
        for todo in &self.outstanding {
            // A round or a call given before may be to be stopped or withdrawn now, by what was kept as it stopped.
            let undone = todos.iter().any(|t| {
                t.work == todo.work
                    && match (&todo.effect, &t.effect) {
                        (Effect::Round { run, .. }, Effect::Stop { run: r }) => r == run,
                        (Effect::Call { call, .. }, Effect::Withdraw { call: c }) => c == call,
                        _ => false,
                    }
            });
            assert!(
                todos.contains(todo) || undone,
                "opened again, the driver no longer gives {todo:?}"
            );
        }
        for todo in &todos {
            assert!(
                !self.answered.contains(&self.once(todo)),
                "opened again, the driver gives what was answered: {todo:?}"
            );
            match todo.effect {
                Effect::Round { .. } | Effect::Call { .. } | Effect::Release { .. } => {
                    self.ever.insert(self.once(todo))
                }
                Effect::Stop { .. } | Effect::Withdraw { .. } => self.undone.insert(key(todo)),
                Effect::Ping { .. } => panic!("opened again, the driver gives a ping, which only the time gives"),
                Effect::Tell { .. } => panic!("words told to a round are given again as the driver opens: {todo:?}"),
            };
            assert!(
                self.kept_as_pending(todo),
                "given as the driver opened before the store holds that it is to be done: {todo:?}; the store holds {:?}",
                self.kept_pending(todo.work)
            );
        }
        self.outstanding = todos.clone();
        if self.checking {
            self.check();
        }
        todos
    }

    /// What the store holds as to be done for the work: what is pending of the work as the store keeps it.
    fn kept_pending(&self, work: WorkNumber) -> Vec<Effect> {
        let kept = self.reader.load(work).expect("the work loads");
        let head = (self.reader.works().expect("the works are read").into_iter())
            .find(|head| head.number == work)
            .expect("the work is kept");
        let flow = (self.flows.iter())
            .find(|f| f.name == head.flow)
            .expect("the work's flow");
        engine::pending(flow, &kept)
    }

    /// Whether the store holds that the todo is to be done.
    fn kept_as_pending(&self, todo: &Todo) -> bool {
        self.kept_pending(todo.work).contains(&todo.effect)
    }

    /// What the event answers is answered: the round it ends, or the call it gives the result of. A call said to be
    /// held is taken back, not answered: it has no result, and is given again, as once, after the wait the engine made
    /// for it.
    fn answered(&mut self, work: WorkNumber, event: &Event) {
        if let Event::Held { call, .. } = event {
            let at = (self.outstanding.iter())
                .position(|t| t.work == work && matches!(t.effect, Effect::Call { call: c, .. } if c == *call));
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
                    (Event::Done { call, .. }, Effect::Call { call: c, .. } | Effect::Withdraw { call: c }) => {
                        c == call
                    }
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

    /// How many of these todos begin a round of an agent's cell, which takes a slot: one never given before.
    fn beginning(&self, todos: &[Todo]) -> usize {
        (todos.iter())
            .filter(|todo| match &todo.effect {
                Effect::Round { cell, .. } => {
                    !self.ever.contains(&self.once(todo))
                        && (self.d().work(todo.work)).is_some_and(|kept| !engine_cell(kept.flow, cell.as_str()))
                }
                _ => false,
            })
            .count()
    }

    /// Takes what the driver gave to be done. A round or a call is given once; a stop replaces the round it stops, and
    /// a withdrawal the call it withdraws. Each is kept before it is given.
    fn given(&mut self, todos: &[Todo]) {
        self.begun = self.beginning(todos);
        for todo in todos {
            match &todo.effect {
                // Words told to a round are handed to it, and no one answers them: nothing is kept of them.
                Effect::Tell { .. } => continue,
                Effect::Round { .. } | Effect::Call { .. } | Effect::Release { .. } => {
                    let once = self.once(todo);
                    assert!(self.ever.insert(once), "given twice: {todo:?}");
                }
                Effect::Stop { run } => {
                    self.undone.insert(key(todo));
                    let at = (self.outstanding.iter()).position(|t| {
                        t.work == todo.work && matches!(t.effect, Effect::Round { run: r, .. } if r == *run)
                    });
                    self.outstanding
                        .remove(at.expect("a round stopped was given and not yet answered"));
                }
                Effect::Withdraw { call } => {
                    self.undone.insert(key(todo));
                    let at = (self.outstanding.iter()).position(|t| {
                        t.work == todo.work && matches!(t.effect, Effect::Call { call: c, .. } if c == *call)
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
            assert!(
                self.kept_as_pending(todo),
                "given before the store holds that it is to be done: {todo:?}; the store holds {:?}",
                self.kept_pending(todo.work)
            );
            self.outstanding.push(todo.clone());
        }
    }

    /// What must hold after every call the driver took.
    pub fn check(&self) {
        let d = self.d();
        // The works that stand paused in a batch, by who pressed it, are counted from what the store holds.
        let batches: BTreeMap<u64, Time> = (self.reader.pause_batches().expect("the batches are read").into_iter())
            .map(|batch| (batch.n, batch.time))
            .collect();
        let mut together = driver::PausedTogether::default();
        for head in self.reader.works().expect("the works are read") {
            let work = self.reader.load(head.number).expect("the work loads");
            let flow = (self.flows.iter())
                .find(|f| f.name == head.flow)
                .expect("the work's flow");
            if matches!(
                decide::decide(&flow.flow, &work.records),
                Decision::Ended(_) | Decision::Fault(_)
            ) {
                continue;
            }
            let Some(pause) = decide::pause(&work.records) else {
                continue;
            };
            let Some(batch) = pause.batch else {
                continue;
            };
            let at = *batches
                .get(&batch)
                .expect("a pause of a batch is of a batch the store holds");
            let (count, since) = match pause.by {
                Pauser::Owner => (&mut together.by_owner, &mut together.owner_since),
                Pauser::Engine => (&mut together.by_engine, &mut together.engine_since),
            };
            *count += 1;
            *since = Some((*since).map_or(at, |earlier: Time| earlier.min(at)));
        }
        assert_eq!(
            together,
            d.paused_together(),
            "the store holds other works paused together than the driver"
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
        // How the work of each item ended, if it has.
        let ends: BTreeMap<ItemNumber, Option<End>> = (d.works())
            .map(|k| {
                let end = match self.decision(k.head.number) {
                    Decision::Ended(end) => Some(end),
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
        let round = going_round(&items, &mains);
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
        // An item is cancelled, for its main dependency, where a cancel of its work stands, as its records say.
        let cancels: BTreeSet<ItemNumber> = (d.works())
            .filter(|k| k.work.records.cancelled().is_some())
            .map(|k| k.head.item)
            .collect();
        let cancelled = |item: &ItemNumber| cancels.contains(item);
        for (of, by) in &dependents {
            let main = &mains[of];
            assert!(
                by.contains(main),
                "the main dependency of {of} is of {main}, which does not depend on it"
            );
            // A cancelled main dependency stays only where every other dependent is cancelled or would go round.
            let goes_round =
                |dependent: &ItemNumber| !store::detours(&items, &store::Mains::from([(*of, *dependent)])).is_empty();
            assert!(
                !cancelled(main) || by.iter().all(|dependent| cancelled(dependent) || goes_round(dependent)),
                "the main dependency of {of} is of {main}, which is cancelled, while another that depends on it is not"
            );
        }
        for kept in d.works() {
            let number = kept.head.number;
            // What the store holds, read through the moves as the driver read the work.
            let mut stored = self.reader.load(number).expect("the work loads");
            stored.read_through(&kept.work.readings);
            assert_eq!(
                &stored, kept.work,
                "the store holds otherwise than the driver of work {}",
                number.0
            );
            assert!(under_way(kept.work) <= 1, "work {} has two rounds under way", number.0);
            // A work on a version not installed, or on none kept, has ended there and is decided by no flow installed:
            // it stands ended, and nothing of it is to be done (decision a-work-that-ended-stays-on-its-version).
            if !kept.on.installed() {
                let shown = d.view(number).expect("the work is shown").decision;
                assert!(
                    matches!(shown, Decision::Ended(_)),
                    "work {} is on no version installed: {shown:?}",
                    number.0
                );
                assert!(
                    !d.pending()
                        .iter()
                        .any(|t| t.work == number && !matches!(t.effect, Effect::Release { .. })),
                    "work {} is on no version installed and has something to do",
                    number.0
                );
                continue;
            }
            let shown = d.view(number).expect("the work is shown").decision;
            if !self.faulty.contains(&number) {
                self.agrees_with_what_is_pending(number, kept.flow, kept.work, &shown);
            }
            if !kept.work.records.started.is_empty() {
                assert!(
                    self.let_on.contains(&number),
                    "work {} ran though it was never let on",
                    number.0
                );
            }
            if let Some(value) = dependencies_value(kept.flow, kept.work) {
                // A cancelled item is waited for no more than a merged one.
                let waited: BTreeSet<String> = (kept.item.depends_on.iter())
                    .filter_map(|on| match ends.get(on) {
                        Some(Some(_)) => None,
                        _ => Some(on.0.to_string()),
                    })
                    .collect();
                // The driver writes no block of a work that has ended: what it says is what it said then.
                if !matches!(shown, Decision::Ended(_)) && !self.faulty.contains(&number) {
                    let says = if waited.is_empty() { MERGED } else { WAITING };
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
                    assert_eq!(
                        said,
                        Some(MERGED),
                        "work {} began run {} before its dependencies merged or were cancelled",
                        number.0,
                        started.run.0
                    );
                }
                // Nor does one merge while an item it depends on has not ended: no reopen comes under it once it has
                // begun.
                if shown == Decision::Ended(End::Merged) {
                    assert!(
                        waited.is_empty(),
                        "work {} merged while it depends on {waited:?}, which have not ended",
                        number.0
                    );
                }
            }
        }
        if self.reads_attention {
            self.attention_is_as_afresh();
        }
        // A ping is of the time and is kept as nothing to be done: what is pending is the rest.
        let outstanding: Vec<Todo> = (self.outstanding.iter())
            .filter(|t| !matches!(t.effect, Effect::Ping { .. }))
            .cloned()
            .collect();
        assert_eq!(
            sorted(&d.pending()),
            sorted(&outstanding),
            "what is pending is not what was given and not yet answered"
        );
        // The rounds of agents given out and not yet answered, a round to be stopped among them until it has ended,
        // counted from what was given and not by the driver's own count; a work at fault takes none, as nothing more is
        // decided of it.
        let taking = (self.outstanding.iter())
            .filter(|todo| {
                let Some(kept) = d.work(todo.work) else {
                    return false;
                };
                let cell = match &todo.effect {
                    Effect::Round { cell, .. } => Some(cell.clone()),
                    Effect::Stop { run } => (kept.work.records.started.iter())
                        .find(|s| s.run == *run)
                        .map(|s| s.cell.clone()),
                    _ => None,
                };
                let at_fault = matches!(decide::decide(&kept.flow.flow, &kept.work.records), Decision::Fault(_));
                cell.is_some_and(|cell| !engine_cell(kept.flow, cell.as_str())) && !at_fault
            })
            .count();
        let slots = d.slots();
        assert_eq!(slots.taken, taking, "the driver says {} slots are taken", slots.taken);
        assert_eq!(
            slots.slots, self.slots,
            "the driver has other slots than it was last given"
        );
        // More are under way than there are slots only where the slots were made fewer under them, and then no round
        // that takes one begins until fewer are under way.
        assert!(
            taking <= self.slots || self.begun == 0,
            "{taking} rounds take a slot, of {} slots, {} of them begun by the last call",
            self.slots,
            self.begun
        );
        if taking < self.slots {
            for kept in d.works() {
                assert_ne!(
                    d.held(kept.head.number),
                    Some(Holder::Slot),
                    "work {} waits for a slot while {} of {} are taken",
                    kept.head.number.0,
                    taking,
                    self.slots
                );
            }
        }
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

    /// What the work does next agrees with what is to be done for it: after a call, no run is left to start and none
    /// left to be abandoned, and a run goes on with its round held only while the work is paused, unless a wait every
    /// work shares holds the rounds of the cell's agent, or a keep-warm ping of a line of the work every round of the line's cells; a work is
    /// busy with a run exactly when a round of that run is given to be done; and a work paused began no round after the
    /// pause but of a run for a note a person wrote ([`for_a_note`]), and none given again after it failed.
    fn agrees_with_what_is_pending(&self, number: WorkNumber, flow: &Compiled, work: &Work, shown: &Decision) {
        let paused = decide::paused(&work.records);
        let rounds: Vec<RunId> = (self.d().pending().into_iter())
            .filter(|t| t.work == number)
            .filter_map(|t| match t.effect {
                Effect::Round { run, .. } => Some(run),
                _ => None,
            })
            .collect();
        // A wait every work shares, where it holds rounds now, leaves the run of a cell whose rounds it holds to start
        // or go on: the agents' wait an agent's, and the acts' wait an act's; and a keep-warm ping of a line of the
        // work under way the rounds of the line's cells.
        let hold = self.d().gate_of(number);
        let agents = |cell: &decide::CellId| hold.holds(flow, cell);
        match shown {
            Decision::Run { cell, .. } | Decision::GoOn { cell, .. } if agents(cell) => {}
            Decision::Run { .. } | Decision::Hurry { .. } | Decision::Abandon { .. } | Decision::Fault(_) => {
                panic!("after a call work {} is left deciding {shown:?}", number.0)
            }
            Decision::GoOn { .. } => assert!(
                self.d().held(number).is_some(),
                "work {} goes on with no round given and nothing holding it: {shown:?}",
                number.0
            ),
            Decision::Paused { .. } => assert!(paused, "work {} shows paused and is not", number.0),
            Decision::Busy { run, .. } => {
                assert_eq!(
                    rounds,
                    [*run],
                    "work {} is busy with no round of its run given",
                    number.0
                );
            }
            Decision::Wait { .. } | Decision::Ended(_) | Decision::Stalled { .. } => {}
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
                        for_a_note(flow, work, run) && !again,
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
            .expect("a round of the work is under way")
    }

    /// The round of the work under way ends with what came back.
    pub fn returns(&mut self, work: WorkNumber, came: Came) -> Vec<Todo> {
        let (run, ..) = self.round(work);
        let spent = self.spent();
        self.on(work, Event::Returned { run, came, spent })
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

    /// The round of the work under way, and the two after it, return nothing and ask for nothing, so that each is sent
    /// back until the run reaches its limit of returns: the owner's call, which the third return makes.
    pub fn at_limit(&mut self, work: WorkNumber) -> CallId {
        for _ in 0..2 {
            self.returns(work, Came::asks(vec![]));
        }
        let todos = self.returns(work, Came::asks(vec![]));
        let calls: Vec<CallId> = (todos.iter())
            .filter_map(|todo| match &todo.effect {
                Effect::Call { call, .. } => Some(*call),
                _ => None,
            })
            .collect();
        assert_eq!(calls.len(), 1, "the limit of returns was not reached: {todos:?}");
        calls[0]
    }

    /// The call has its result.
    pub fn answer(&mut self, work: WorkNumber, call: CallId) -> Vec<Todo> {
        let result = format!("the result of {}", call.0);
        self.on(work, Event::Done { call, result })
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

    /// The driver is told the time it asks to be told next, where it asks for one, each check it asks for finding the
    /// outside well and each look reaching what it looks at; gives what is to be done.
    pub fn wake_up(&mut self) -> Option<Vec<Todo>> {
        let wake = self.d().wake()?;
        if let Some(account) = &wake.candidate {
            return Some(self.tick_candidate(wake.at, account, Found::Well));
        }
        let under = self.d().accounts().in_use().map(str::to_string);
        Some(self.ticked(
            wake.at,
            wake.check.then_some(Check {
                under,
                began: wake.at,
                found: Found::Well,
            }),
            wake.look_at_host.then_some(true),
        ))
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
        self.clock = self.clock.max(at.0);
        let todos = (self.dm().tick_candidate(at, account, found)).expect("the driver takes the check");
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

    /// The work is let on.
    pub fn let_on(&mut self, work: WorkNumber) -> Vec<Todo> {
        self.on(work, Event::Resumed)
    }

    /// The owner adds an account of this name, which the driver must take.
    pub fn add_account(&mut self, name: &str) {
        let now = self.now();
        (self.dm().add_account(now, name)).expect("the account is added");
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
        let (changed, todos, crowded) = self.dm().change(now, Some("the planner says why"), asked)?;
        self.given(&todos);
        if self.checking {
            self.check();
        }
        Ok((changed, todos, crowded))
    }

    /// Adds an item with its work, which the driver must take, and gives its numbers with each item it left past the
    /// warning of open children.
    pub fn add_crowding(&mut self, new: NewItem) -> (ItemNumber, WorkNumber, Vec<Crowded>) {
        let now = self.now();
        let (new, home) = self.placed(now, new);
        let (item, work, todos, crowded) = self.dm().add(now, new).expect("the item is added");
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
    /// Whoever plans the work changes items together, which the driver may refuse.
    Change(Vec<(ItemNumber, Asked)>),
    /// The owner presses Pause all (`true`) or Start all (`false`).
    All(bool),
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
/// process stops, it is opened anew, the owner letting on at once the works it paused as it opened
/// ([`H::restart`]), and what it said was not kept is told again; gives what the driver gave where it did what it was
/// asked and the process went on. Opened anew, the driver's store fails no more: an act it does not keep a second time
/// fails the test, with the act, the time, the plan the store failed by and why each stop was, rather than being told
/// again without end.
pub fn perform(h: &mut H, now: Time, act: &Act, stops: &mut Stops) -> Option<Vec<Todo>> {
    // An item added with no place stands under a home of its own, added first as an act of its own: a stop of the store
    // may come in either of them.
    if let Act::Add(new) = act
        && !new.root
        && new.under.is_empty()
    {
        let home = match h.share_homes.then(|| h.shared_home(&new.depends_on)).flatten() {
            Some(home) => home,
            None => {
                perform(h, now, &Act::Add(H::home_new()), stops);
                let (home, home_work) = h.latest();
                h.home_works.insert(home_work);
                home
            }
        };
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
            Act::Change(asked) => match h.try_change(now, asked.clone()) {
                Outcome::Done(todos) => (None, Some(todos)),
                Outcome::Stopped { kept } => (Some(kept), None),
            },
            Act::All(paused) => match if *paused {
                h.try_pause_all(now)
            } else {
                h.try_start_all(now)
            } {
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
                // A press of Pause all or Start all that was kept in part is pressed again, as the owner does on seeing
                // some works go on that they paused: the driver paused the rest as it opened and the owner let them on.
                if kept && !matches!(act, Act::All(_)) {
                    return None;
                }
            }
        }
    }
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
    work.contents.get(&(block.clone(), at)).cloned()
}

/// The items a dependencies block's text names, by their numbers.
pub fn named(text: &str) -> BTreeSet<String> {
    (text.split(|c: char| !c.is_ascii_alphanumeric()))
        .filter(|word| word.starts_with(|c: char| c.is_ascii_digit()))
        .map(str::to_string)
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
        usd_micros: 7 * n,
        uncached_tokens: 11 * n,
        cached_tokens: 13 * n,
        output_tokens: 17 * n,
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

/// Whether the run started for a note a person wrote: one of its reasons is a note that a person wrote since its cell
/// last ran (since the start of the run of its record, or with no record of its first run), after the version its
/// cell's record knew, and before the run started; for a cell with no record, a note the run started from. A cell no
/// run of which started before has not run. Read from the records and the flow's notes; it does not ask whether the
/// write changed the note's meaning, nor, with no record, whether the cell reads it, so it is a little wider than the
/// rule.
pub fn for_a_note(flow: &Compiled, work: &Work, run: RunId) -> bool {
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
        flow.flow.is_note(block)
            && (r.written.iter()).any(|w| {
                w.by == Outsider::Person && w.block == *block && w.at > since && Some(w.at) > was && w.at < started.at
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

/// A block handed in, its content naming it.
pub fn handed(block: &str, value: Option<&str>) -> Handed {
    Handed {
        block: block.into(),
        content: format!("the {block}"),
        matters: true,
        value: value.map(str::to_string),
    }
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

/// Whether the run's round of this number failed and the engine paused the work for it, which was not let on since:
/// the engine paused it after the round began, as for its failure or its going over the budget, and no letting on came
/// after the round's beginning.
pub fn failure_paused(work: &Work, run: RunId, number: usize) -> bool {
    if number == 0 || !matches!(work.back.get(&(run, number)), Some(Back::Failed { .. })) {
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
            moments.push(moment.clone());
        }
    }
    Work {
        moments,
        ..work.clone()
    }
}

/// Everything kept of the work, told as a text that says the same whether or not the driver was opened again on the work
/// going on and the owner let it on at once: the pause the driver wrote as it opened, in a batch, and the letting on
/// after it, are left out, and so are the numbers of the batches, which the pauses of such openings count among those
/// of the owner. Each place in the records is told by its rank among the places the text names and by the time of the
/// thing it belongs to, so that what the left-out pauses took of the places changes nothing.
pub fn as_kept_by_time(work: &Work) -> String {
    let mut kept = work.clone();
    let mut letting_on_follows = false;
    kept.records.pauses = (work.records.pauses.iter())
        .filter(|pause| {
            if pause.paused && pause.by == Pauser::Engine && pause.batch.is_some() {
                letting_on_follows = true;
                false
            } else if !pause.paused && letting_on_follows {
                letting_on_follows = false;
                false
            } else {
                true
            }
        })
        .cloned()
        .collect();
    // What time each place belongs to is read from the moments of the work as it was kept; they are left out of the text.
    kept.moments = Vec::new();
    test_support::by_rank(&format!("{kept:?}"), |place| format!("{:?}", work.time_of(Seq(place))))
}

/// Who paused the work and in which batch, as the driver holds it now; none where it is not paused.
pub fn pause_of(h: &H, work: WorkNumber) -> Option<(Pauser, Option<u64>)> {
    let kept = h.d().work(work).expect("the work");
    decide::pause(&kept.work.records).map(|pause| (pause.by, pause.batch))
}
