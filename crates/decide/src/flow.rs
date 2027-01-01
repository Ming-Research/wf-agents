//! The flow as the deciding code reads it: the cells in their order, the blocks that run each and those it writes, the
//! named tests their conditions and preconditions are, and which blocks are the owner turning to a cell.
//!
//! Only what decides the next step is here. What a cell is given, what it hands in and how it is run belong to the
//! parts of the engine that act.

use std::collections::BTreeMap;
use std::fmt;
use std::num::NonZeroU32;

use serde::{Deserialize, Serialize};

/// Makes the type of a name the flow or the records use: a string that cannot be taken for a name of another kind.
macro_rules! name {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        pub struct $name(pub String);

        impl $name {
            /// The name as text.
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl From<&str> for $name {
            fn from(s: &str) -> Self {
                Self(s.to_string())
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

name!(
    /// The name of a cell.
    CellId
);
name!(
    /// The name of a block of a work's state: what cells, people and the outside write, and cells read.
    BlockId
);
name!(
    /// The name of a named test: a test of the values of blocks of the work, for a cell's condition or precondition.
    TestName
);

/// The cells of a flow, in the order the walk takes them, the named tests they use, and who besides the cells writes
/// each block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Flow {
    cells: Vec<Cell>,
    tests: BTreeMap<TestName, Test>,
    /// Who besides the cells writes each block; a block not here is written by cells alone.
    outsiders: BTreeMap<BlockId, Outsiders>,
    /// The value each choice that has one counts as before anyone has written it, by block.
    defaults: BTreeMap<BlockId, String>,
    /// The cells a finished run of which ends the work ([`Cell::ends`]), in the order of the walk; none where no cell
    /// ends it, and the work then never ends by a run.
    ending: Vec<CellId>,
    /// The ending cells that record completion without a merge.
    completing: Vec<CellId>,
    /// Each line input has one set of receivers. Only the selected one takes a prefix.
    receivers: BTreeMap<BlockId, Vec<CellId>>,
    pub(crate) reach: Vec<CellId>,
    /// These cells can finish a delivery but never open a line for new sends.
    messages_only: Vec<CellId>,
    /// The line of each cell that is on one, by its name.
    lines: BTreeMap<CellId, String>,
}

/// Who writes a block without running a cell: the cells that write it are those with it among their outputs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Outsiders {
    /// People write it.
    pub people: bool,
    /// The source outside the work that writes it, where one does.
    pub outside: Option<String>,
    /// What that source writes of it changes only as the owner acts, as the standing of the questions changes only as the
    /// owner answers them: the owner, and not the source, makes a precondition that reads it hold.
    pub by_owner: bool,
    /// A new version of it is the owner turning to the cells it runs: the owner's words to a cell, or an answer that
    /// takes another option than the one the work goes by (design document `data-and-context`, 32, 35). It stops a
    /// round under way of a cell after the one it runs, and enters a cell that waits for the results of its calls or for
    /// the answer to its question. A paused work answers it only where it is the owner's words ([`Outsiders::words`]).
    pub interrupts: bool,
    /// A new version of it is put into a round under way of a cell it runs, where the round holds every version before
    /// it (design document `data-and-context`, 45).
    pub put_in: bool,
    /// It is the owner's words to a cell, which a work held back answers, while it holds an answer
    /// back until it runs again (decision a-held-back-work-holds-an-answer-and-answers-messages).
    pub words: bool,
    /// It is a dialogue its source adds to: a cell's words or its questions. A version of it, a cell's as much as its
    /// source's, is an entry added beside those before it, and replaces none.
    pub entries: bool,
    /// It is the content of the work's branch: a version of it a cell's run wrote is a change that run made there, and
    /// the cells' sends back of that cell are counted anew from it (decision every-way-round-has-a-limit).
    pub content: bool,
    /// A new version of it stops a round under way of an act of the engine's at a cell it is new to, or at a cell after
    /// one it is new to, and the act begins again on it: what the act was doing was for what the version before said,
    /// as a check and a merge are for the works the list of a lot names.
    pub stops_acts: bool,
    /// A new version of it stops a round under way of a lot's check that has no verdict yet ([`crate::checks_a_lot`]),
    /// at a cell after one it is new to, and no other act: the work then does not merge with that lot, as where a
    /// message to one of its lines is to be read first.
    pub stops_lot_check: bool,
    /// While its latest value is not the value it counts as before anyone writes it (its default), the work begins no
    /// round of an agent's cell, nor any round at all before it has begun one of a cell that takes a slot, but for the
    /// owner's words to a cell that has run: as the item's hold and the running scope hold
    /// a work back ([`Decision::Stopped`](crate::Decision::Stopped)).
    pub holds_rounds: bool,
}

/// A named test: a test of the blocks of the work itself, which the walk works out from the versions it reads. What
/// people and the outside do reaches it only as blocks they write, and the owner's answers as the records keep them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Test {
    /// How the blocks it reads make it hold.
    pub kind: TestKind,
    /// The blocks it reads: each a choice, or, of a test of content or of an answer, any block.
    pub reads: Vec<BlockId>,
    /// The value it tests for in each block it reads; none of a test of content or of an answer, which look for no
    /// value.
    pub is: Option<String>,
    /// Of a test of an answer ([`TestKind::Answered`]), the answer it looks for; none of every other kind.
    pub answer: Option<Answer>,
}

/// The answer a test of an answer looks for ([`TestKind::Answered`]): to which question, asked in which cell's
/// questions, taking which option.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    /// The question's name.
    pub question: String,
    /// The cell in whose questions it is asked: the engine asks it there, as a run that wrote a block the test reads
    /// finishes, and an answer that takes another option runs that cell.
    pub cell: CellId,
    /// The cell's own questions: the block the owner's answers to its questions are versions of.
    pub questions: BlockId,
    /// The option the answer takes, counted from one.
    pub option: u64,
}

/// How the blocks a named test reads make it hold, by which of them have the value it tests for now, or, of a test of
/// content, hold anything, or, of a test of an answer, whether the owner answered a question about them. A block never
/// written has no value, or its default where the flow gives it one, and holds nothing. A new kind is a new function of
/// the walk.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TestKind {
    /// The most recently written choice has the value. A later assembly supersedes earlier judgments.
    Latest,
    /// Every block read has the value.
    All,
    /// At least one block read has the value.
    Any,
    /// No block read has the value.
    None,
    /// No block read both stands and has the value. A block stands unless its current version was written by a run
    /// of a cell that is skipped now; what a person or the outside wrote always stands. So a judging cell's word holds
    /// while the cell is not skipped, and holds nothing once it is. The kind reads the current version alone, and so
    /// is defined for a block that one cell writes, people and the outside besides: of two cells writing it, a skipped
    /// one's write would hide the other's word. The compiler holds definitions to that.
    NoneStanding,
    /// At least one block read holds anything: its current version has a value, or what was written of it is neither
    /// empty nor only whitespace. It looks for no value.
    AnyContent,
    /// Every block read holds anything, as [`TestKind::AnyContent`] says. It looks for no value.
    AllContent,
    /// The owner answered the question the test names ([`Test::answer`]) with the option it names: the question's
    /// latest version stands, was asked in the questions of the cell the test names after the latest version of every
    /// block the test reads, and its last answer takes that option. So the owner took the option on what those blocks
    /// are now: a new version of one of them, or the question asked anew, keeps it from holding until the owner answers
    /// again. A block it reads never written keeps it from holding. It looks for no value.
    Answered,
}

/// Why cells do not make a flow.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FlowFault {
    /// A flow has at least one cell.
    Empty,
    /// Two cells have this name.
    Twice(CellId),
    /// The cell's condition reads a block the cell itself writes, and another writer writes it too. A cell that is the
    /// block's only writer may: the block says which of two cells is in charge, which the cell decides for its own
    /// next round (design document `data-and-context`, 27).
    ConditionOnOwnOutput(CellId),
    /// The last cell that ends the work has a condition: a work ends only as such a cell's run finishes, so the walk,
    /// coming to the end of the flow, must come to a cell that always runs. A cell that ends the work before it may have
    /// one, and is passed where it does not hold.
    EndHasCondition(CellId),
    /// The cell's limit is zero: it could never run again once a cell after it sent it back, nor be let go on.
    NoLimit(CellId),
    /// A key of the cell's condition or of its preconditions names a named test the flow does not have.
    NoSuchTest(CellId, TestName),
    /// A named test a cell uses reads a block that no cell, person or source outside the work writes: nobody could
    /// change whether it holds, and a wait on it would name nobody.
    Unwritten(TestName, BlockId),
}

impl Flow {
    /// The flow of these cells, in this order, with these named tests and these writers of blocks besides the cells.
    pub fn new(
        cells: Vec<Cell>,
        tests: BTreeMap<TestName, Test>,
        outsiders: BTreeMap<BlockId, Outsiders>,
    ) -> Result<Self, FlowFault> {
        if cells.is_empty() {
            return Err(FlowFault::Empty);
        }
        if let Some(end) = cells.iter().rev().find(|c| c.ends).filter(|c| !c.applies.is_empty()) {
            return Err(FlowFault::EndHasCondition(end.id.clone()));
        }
        for (i, cell) in cells.iter().enumerate() {
            if cells[..i].iter().any(|c| c.id == cell.id) {
                return Err(FlowFault::Twice(cell.id.clone()));
            }
            if cell.limit == 0 {
                return Err(FlowFault::NoLimit(cell.id.clone()));
            }
            // A block the cell writes that another writer writes too.
            let shared = |block: &BlockId| {
                cell.outputs.contains(block)
                    && (cells.iter().any(|c| c.id != cell.id && c.outputs.contains(block))
                        || outsiders.get(block).is_some_and(|o| o.people || o.outside.is_some()))
            };
            if (cell.applies.iter()).any(|key| matches!(key, Condition::Is { block, .. } if shared(block))) {
                return Err(FlowFault::ConditionOnOwnOutput(cell.id.clone()));
            }
            if let Some(test) = cell.tests().find(|t| !tests.contains_key(t)) {
                return Err(FlowFault::NoSuchTest(cell.id.clone(), test.clone()));
            }
        }
        let ending = cells.iter().filter(|c| c.ends).map(|c| c.id.clone()).collect();
        let flow = Self {
            cells,
            tests,
            outsiders,
            defaults: BTreeMap::new(),
            receivers: BTreeMap::new(),
            reach: Vec::new(),
            messages_only: Vec::new(),
            lines: BTreeMap::new(),
            ending,
            completing: Vec::new(),
        };
        for cell in &flow.cells {
            for name in cell.tests() {
                if let Some(block) = flow.tests[name].reads.iter().find(|b| !flow.is_written(b)) {
                    return Err(FlowFault::Unwritten(name.clone(), block.clone()));
                }
            }
        }
        Ok(flow)
    }

    /// A queue whose consumers share a line, in flow order. The compiler verifies the
    /// line and the kind of each watch before declaring it here.
    pub fn with_line_inputs(mut self, inputs: impl IntoIterator<Item = BlockId>) -> Self {
        for block in inputs {
            let readers = self
                .cells
                .iter()
                .filter(|c| c.runs_on.contains(&block))
                .map(|c| c.id.clone())
                .collect();
            self.receivers.insert(block, readers);
        }
        self
    }

    pub fn with_messages_only(mut self, cells: impl IntoIterator<Item = CellId>) -> Self {
        self.messages_only.extend(cells);
        self
    }

    /// The lines the cells are on, as each cell's definition names its own.
    pub fn with_lines(mut self, lines: impl IntoIterator<Item = (CellId, String)>) -> Self {
        self.lines.extend(lines);
        self
    }

    /// Whether the two cells are on one line, and so are run in one session; false where either is on none.
    pub fn same_line(&self, a: &CellId, b: &CellId) -> bool {
        (self.lines.get(a)).is_some_and(|line| self.lines.get(b) == Some(line))
    }

    pub fn messages_only(&self, cell: &CellId) -> bool {
        self.messages_only.contains(cell)
    }

    pub fn receivers(&self, block: &BlockId) -> Option<&[CellId]> {
        self.receivers.get(block).map(Vec::as_slice)
    }

    /// The places of one check. Either deals with the head and declaration for both.
    pub fn with_reach(mut self, cells: impl Iterator<Item = CellId>) -> Self {
        self.reach.extend(cells);
        self
    }

    /// A line has separate queues for the owner's words and other agents' requests.
    pub fn line_input(&self, cell: &CellId, owner: bool) -> Option<&BlockId> {
        self.cells[self.place(cell)?]
            .runs_on
            .iter()
            .find(|b| self.receivers.contains_key(*b) && self.is_words(b) == owner)
    }

    /// The flow with these defaults: the value each of these choices counts as before anyone has written it.
    pub fn with_defaults(mut self, defaults: BTreeMap<BlockId, String>) -> Self {
        self.defaults = defaults;
        self
    }

    /// The value the block counts as before anyone has written it; none where it has no default.
    pub fn default_of(&self, block: &BlockId) -> Option<&str> {
        self.defaults.get(block).map(String::as_str)
    }

    /// Whether a new version of the block is the owner turning to the cells it runs ([`Outsiders::interrupts`]).
    pub fn interrupts(&self, block: &BlockId) -> bool {
        self.outsiders.get(block).is_some_and(|o| o.interrupts)
    }

    /// Whether a new version of the block is put into a round under way of a cell it runs ([`Outsiders::put_in`]).
    pub fn puts_in(&self, block: &BlockId) -> bool {
        self.outsiders.get(block).is_some_and(|o| o.put_in)
    }

    /// Whether a new version of the block stops an act of the engine's under way ([`Outsiders::stops_acts`]).
    pub fn stops_acts(&self, block: &BlockId) -> bool {
        self.outsiders.get(block).is_some_and(|o| o.stops_acts)
    }

    /// Whether a new version of the block stops a lot's check that has no verdict yet ([`Outsiders::stops_lot_check`]).
    pub fn stops_lot_check(&self, block: &BlockId) -> bool {
        self.outsiders.get(block).is_some_and(|o| o.stops_lot_check)
    }

    /// The block whose latest value, where it is not its default, holds back the work's rounds
    /// ([`Outsiders::holds_rounds`]), with that default; none where the flow has no such block.
    pub fn holds_rounds(&self) -> Option<(&BlockId, Option<&str>)> {
        let (block, _) = (self.outsiders.iter()).find(|(_, o)| o.holds_rounds)?;
        Some((block, self.defaults.get(block).map(String::as_str)))
    }

    /// Whether the blocks this source outside the work writes stop the engine's acts ([`Outsiders::stops_acts`]): a wait
    /// for that source is a wait for what such a block says next.
    pub fn source_stops_acts(&self, source: &str) -> bool {
        (self.outsiders.values()).any(|o| o.stops_acts && o.outside.as_deref() == Some(source))
    }

    /// Whether a new version of the block is the owner's words to a cell, which a paused work answers
    /// ([`Outsiders::words`]).
    pub fn is_words(&self, block: &BlockId) -> bool {
        self.outsiders.get(block).is_some_and(|o| o.words)
    }

    /// Whether a version of the block is an entry added to a record, which replaces none before it
    /// ([`Outsiders::entries`]).
    pub fn adds_entries(&self, block: &BlockId) -> bool {
        self.outsiders.get(block).is_some_and(|o| o.entries)
    }

    /// The blocks that are the content of the work's branch ([`Outsiders::content`]).
    pub fn content(&self) -> impl Iterator<Item = &BlockId> {
        (self.outsiders.iter())
            .filter(|(_, o)| o.content)
            .map(|(block, _)| block)
    }

    /// Who besides the cells writes the block; none where only cells do.
    pub fn outsiders(&self, block: &BlockId) -> Option<&Outsiders> {
        self.outsiders.get(block)
    }

    /// The cells that have the block among their outputs, in the order of the walk.
    pub fn writers<'f>(&'f self, block: &'f BlockId) -> impl Iterator<Item = &'f Cell> {
        self.cells.iter().filter(move |c| c.outputs.contains(block))
    }

    /// Whether a cell, people or a source outside the work writes the block.
    fn is_written(&self, block: &BlockId) -> bool {
        self.outsiders(block).is_some_and(|o| o.people || o.outside.is_some()) || self.writers(block).next().is_some()
    }

    /// The cells, in the order the walk takes them.
    pub fn cells(&self) -> &[Cell] {
        &self.cells
    }

    /// The named tests, by name: each that a cell uses, and any other the flow was given.
    pub fn tests(&self) -> &BTreeMap<TestName, Test> {
        &self.tests
    }

    /// Where the cell of this name is in the order.
    pub fn place(&self, id: &CellId) -> Option<usize> {
        self.cells.iter().position(|c| &c.id == id)
    }

    /// The cells a finished run of which ends the work, in the order of the walk ([`Cell::ends`]): none where no cell
    /// ends it.
    pub fn ending(&self) -> &[CellId] {
        &self.ending
    }

    pub fn with_completing(mut self, cells: impl IntoIterator<Item = CellId>) -> Self {
        self.completing = cells.into_iter().filter(|cell| self.ending.contains(cell)).collect();
        self
    }

    pub fn completing(&self) -> &[CellId] {
        &self.completing
    }

    /// Whether a work on the flow never ends by a run: no cell of it ends the work, as none of a project's architect's
    /// does. The one definition of a work that never ends, by which what it is held to and what the pages show of its
    /// time and spend are read.
    pub fn never_ends(&self) -> bool {
        self.ending.is_empty()
    }
}

/// A cell, as far as the walk reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cell {
    pub id: CellId,
    /// When the cell runs at all: every one of these keys holds; with none it always may. A cell whose condition is not
    /// met is skipped: what it wrote before still counts.
    pub applies: Vec<Condition>,
    /// The preconditions: while one of these keys does not hold, the work waits before this cell for whoever writes a
    /// block that keeps it from holding.
    pub requires: Vec<Condition>,
    /// The blocks whose new version runs the cell (design document `data-and-context`, 5 and 6): a block is new to the
    /// cell while it has a version, changing its meaning, later than the one the cell consumed, that the cell did not
    /// write itself. What the cell is given besides is no matter of the walk's, but how far a run is told of a block
    /// given as a queue ([`Cell::told_at_most`]).
    pub runs_on: Vec<BlockId>,
    /// Of each block that runs the cell and that its file gives as its new entries up to a bound (`new_entries`), the
    /// bound: a run is told of at most so many of the block's versions new to the cell, the earliest, and so consumes
    /// only those; the later ones stay new and run the cell again (design document `data-and-context`, 8). A block not
    /// here is told as its latest.
    pub told_at_most: BTreeMap<BlockId, NonZeroU32>,
    /// What the cell gathers before it runs, where its file says it gathers: while every block new to it is one of
    /// these, fewer versions are new than the count and the engine has not found the earliest waited long enough, the
    /// work waits at it ([`crate::Waited::Gathering`]). How long it waits is the engine's to read.
    pub gathers: Option<Gathers>,
    /// Of each group of blocks the cell watches, by the group's name, the group's blocks, each among those that run the
    /// cell. A return names such a group as dealt with by its name ([`stands_on`]).
    pub groups: BTreeMap<BlockId, Vec<BlockId>>,
    /// The blocks the cell may write.
    pub outputs: Vec<BlockId>,
    /// How many times in a row one cell may send this cell back, each of its runs in a row writing what runs this
    /// cell, before the work waits for the owner: the send that makes this many is the one it waits at. New content of the
    /// work's branch this cell hands in starts the count anew. At least one.
    pub limit: u32,
    /// How many of the cell's runs in a row may each ask for calls and deal with nothing, before the work waits for the
    /// owner instead of entering the cell again for their results, where the history gave the cell's latest round no
    /// line ([`crate::records::CallsLine`]); a line stops the cell past the runs it allows, not at them. A definition
    /// gives at least one.
    pub calls: u32,
    /// How many returns of the cell in a row, each asking for no call, may leave the same versions of the blocks that
    /// run it undealt with, nothing new coming to it, before the work waits for the owner instead of entering the cell
    /// again ([`crate::Waited::Left`]). A definition gives at least one.
    pub leaves: u32,
    /// Whether each round of the cell takes one of the slots of its work's project, which bound how many such rounds go
    /// on at once: an agent's rounds do unless its cell says they take none, and the engine's own acts do not.
    pub slot: bool,
    /// Whether an agent carries the cell out, whose round under way can be told to hand in what it has; else the
    /// engine's own act does, which has nothing to hand in.
    pub agent: bool,
    /// Whether a finished run of the cell ends the work: the engine's act that carries it out ends it, as the merge,
    /// the conclusion of a study and the delivery of an item do. A work none of whose cells ends it never ends by a
    /// run.
    pub ends: bool,
    /// Whether the cell takes the turn of its work's project: the works of a project take turns at the cells that do,
    /// a lot of them at a time, each from a round of such a cell while its walk stays at them or at an act of the
    /// engine's own ([`crate::room::keeps_turn`]).
    pub turn: bool,
    /// Of each dialogue the cell holds as the maker with a cell that judges or doubts what it makes (design document
    /// `data-and-context`, 36), by the dialogue's block, the blocks the other side watches that the cell writes: an
    /// answer to a point is a version of the dialogue, or a change of one of these (41).
    pub dialogues: BTreeMap<BlockId, Vec<BlockId>>,
    /// Of each verdict the cell hands in as a judge, by its block, the value that does not pass and the dialogue the
    /// cell writes its points in (design document `data-and-context`, 37, 41).
    pub verdicts: BTreeMap<BlockId, Verdict>,
    /// Of each dialogue the cell judges in, by the dialogue's block, what it judges: the blocks it watches by its own
    /// file besides the dialogue. An answer in the dialogue, or a change of one of these, wakes it to judge (design
    /// document `data-and-context`, 38, 41).
    pub judges: BTreeMap<BlockId, Vec<BlockId>>,
}

/// The blocks a cell gathers new versions of before it runs, and how many new versions of them, all together, run it at
/// once. Each is a block that runs the cell, and none is one the owner turns to a cell by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gathers {
    pub blocks: Vec<BlockId>,
    pub versions: NonZeroU32,
}

/// A judge's verdict: the value of it that does not pass, and the dialogue the judge writes its points in, which the
/// flow pairs with it by the cell that writes both.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Verdict {
    pub fails: String,
    pub dialogue: BlockId,
}

impl Cell {
    /// The named tests its condition and its preconditions name, in that order.
    pub fn tests(&self) -> impl Iterator<Item = &TestName> {
        (self.applies.iter().chain(&self.requires)).filter_map(|key| match key {
            Condition::Test(test) => Some(test),
            Condition::Is { .. } => None,
        })
    }

    /// A cell of this name that always applies, that nothing runs, that writes nothing, has a limit of three runs and
    /// of three calls, that an agent carries out, taking a slot for each of its rounds, that takes no turn and does not
    /// end the work: what a definition starts from.
    pub fn new(id: &str) -> Self {
        Self {
            id: id.into(),
            applies: Vec::new(),
            requires: Vec::new(),
            runs_on: Vec::new(),
            told_at_most: BTreeMap::new(),
            gathers: None,
            groups: BTreeMap::new(),
            outputs: Vec::new(),
            limit: 3,
            calls: 3,
            leaves: 3,
            slot: true,
            agent: true,
            ends: false,
            turn: false,
            dialogues: BTreeMap::new(),
            verdicts: BTreeMap::new(),
            judges: BTreeMap::new(),
        }
    }
}

/// The blocks a datum or group a cell watches stands for, by the name a return deals with it by: of a group, by the
/// group's name, the group's blocks, as the cell's groups ([`Cell::groups`]) hold them; of a datum, the block of that
/// name.
pub fn stands_on<'a>(groups: &'a BTreeMap<BlockId, Vec<BlockId>>, named: &'a BlockId) -> &'a [BlockId] {
    // default: a name that is no group is the datum of that name, as the doc says.
    groups.get(named).map_or(std::slice::from_ref(named), Vec::as_slice)
}

/// Of the blocks a datum or group watched stands for, those among the blocks that ran a round: it ran the round where
/// any of them did, and a return that names it as dealt with deals with each of them, as one (design document
/// `data-and-context`, 12). A group runs its cell once for a new version of any of its blocks, and is dealt with once
/// for all of them.
pub fn ran<'a>(stands_on: &'a [BlockId], ran_by: &'a [BlockId]) -> impl Iterator<Item = &'a BlockId> + 'a {
    stands_on.iter().filter(|b| ran_by.contains(b))
}

/// One key of a cell's condition or of its preconditions, every one of which holds where the cell runs, or goes on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Condition {
    /// The block's current value is this one.
    Is { block: BlockId, value: String },
    /// The named test of the flow holds.
    Test(TestName),
}

/// The named test of this name, as a key.
impl From<&str> for Condition {
    fn from(test: &str) -> Self {
        Condition::Test(test.into())
    }
}
