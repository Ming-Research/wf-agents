//! The definition checked and compiled: the flow the deciding code walks, and what the rest of the engine needs to
//! know of each cell and each block.
//!
//! Every fault a definition has is found at once and given as data, with the file and the field it is in, so that the
//! one who wrote the definition can mend all of them before compiling again.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::num::{NonZeroU32, NonZeroUsize};

use decide::run::ReturnRules;
use decide::{
    Answer, BlockId, Cell, CellId, Condition, End, Flow, FlowFault, Gathers, Outsiders, Test, TestKind, TestName,
    Verdict,
};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::agents::{AskCompletionHold, AskOption, Asks, RuleSetFile, Tree, Waits};
use crate::outline::Renumbering;
use crate::source::{
    BLOCKS_DIR, BlockDef, BlockFile, BlockPage, CELLS_DIR, CardFileEntry, CardPart, CellFile, ChangedBy, DATA_DIR,
    EveryAgentFile, FLOW_FILE, FlowDef, FlowFile, InputKind, Keys, Kind, LINES_DIR, LineFile, Listed, OF_A_CELL,
    QuestionFile, RenumberingFile, Source, StopsActs, TESTS_DIR, Task, TestFile, Texts, WHEN_TEST, act_file, asks_file,
    rules_file, tree_file, waits_file,
};

/// A flow's definition compiled.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Compiled {
    /// The flow's name.
    pub name: String,
    /// The cells as the deciding code walks them, with the named tests: what each tests.
    pub flow: Flow,
    /// What the engine needs to know of each cell beyond what the walk reads, in the order of the walk.
    pub cells: Vec<CellSpec>,
    /// Every block of a work's state, with who writes and who reads it.
    pub blocks: BTreeMap<BlockId, Block>,
    /// The words shown for each named test the cells use, by name; what each tests is in `flow`.
    pub tests: BTreeMap<TestName, String>,
    /// The file each named test is written in, from the flow's directory, by name.
    pub test_files: BTreeMap<TestName, String>,
    /// The lines, by name, as their files write them.
    pub lines: BTreeMap<String, Line>,
    /// The engine's tools every agent cell of the flow may ask for, in the order `flow.toml` names them; none where it
    /// names none, and each agent cell names its own.
    pub tools: Vec<String>,
    /// The tools of the engine whose request new to its cell's row of calls is progress toward the limit of calls: what
    /// the engine that compiled the flow had of them ([`Has::progress_tools`]), the flow's own files beside which the
    /// tools' files are read saying so.
    pub progress_tools: BTreeSet<String>,
    /// The groups of the flow's blocks, by name, each with its blocks as `flow.toml` names them.
    pub groups: BTreeMap<String, Vec<String>>,
    /// The limits of the flow as a whole.
    pub limits: Limits,
    /// When a work of the flow leads the merge queue; none where none does.
    pub merge_first: Option<MergeFirst>,
    /// What the engine says to the owner of why a work waits on them and why it paused a work, as the file beside the
    /// flows says it ([`crate::agents::WAITS_FILE`]); every text empty where there is no such file, a flow the engine
    /// refuses to run (crate `driver`, `faults`).
    pub waits: Waits,
    /// What the item's card shows the owner of the work, in the order the flow names them; none where it names none.
    pub card: Vec<CardEntry>,
    /// The role of its item in its project, which has at most one of each. The architect's is the root of the tree. The
    /// batch's stands under it as any item.
    pub root: Option<crate::Root>,
    pub batch: Option<crate::source::BatchRoles>,
    /// A return of the flow may name questions its cell waits for, as `flow.toml` says (`named_waits = true`).
    pub named_waits: bool,
    /// How many hours apart the engine tells a work of the flow that keeps what happened in its project which items of
    /// the project are on hold, counted from the latest policy the work adopted, as `flow.toml` says
    /// (`holds_review_hours`); none where it says none, and no such entry is written.
    pub holds_review_hours: Option<u32>,
    /// The cell in whose questions the engine asks what it asks of a work (design document `data-and-context`, 34);
    /// none where the flow names none.
    pub engine_asks_in: Option<CellId>,
    /// The names of the questions the engine asks that the owner alone answers, and a project's architect does not
    /// (`owner_only` in `agents/asks.toml`).
    pub owner_only_questions: Vec<String>,
    /// The shared question that authorizes no-change completion under a merge hold and gives its withdrawal words.
    pub completion_hold_question: Option<AskCompletionHold>,
    /// The words of the question each test of an answer names, by the test's name, as its file gives them: the engine
    /// asks it in them, in the questions of the cell the test names, as a run finishes having written a block the test
    /// reads (design document `data-and-context`, 34). Every test of an answer has its words.
    pub question_words: BTreeMap<TestName, QuestionWords>,
    /// What every agent cell of the flow reads beside what its own file names, as `flow.toml` writes it
    /// (`[every_agent]`), for the page to show as written.
    pub every_agent: EveryAgent,
    /// The table of earlier ids, oldest first, as `flow.toml` writes it; none where it writes none.
    pub earlier_ids: Vec<Renumbering>,
    /// The name each file of `../data/of_a_cell/` writes, `{cell}` in it, in the order of the names.
    pub own: Vec<String>,
    /// The files it was compiled from, each by its path from the flow's directory with its text ([`Source::files`]):
    /// what the version the engine starts with is kept as (decision `a-version-is-kept-as-its-files-and-its-outline`).
    pub files: Vec<(String, String)>,
    /// What the flow's writer may want to change, and that does not stop the definition compiling, in the order of the
    /// cells.
    pub reminders: Vec<Reminder>,
}

/// The words of a question the engine asks for a test of an answer, as the test's file gives them: what it asks, and
/// its options in their order, counted from one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuestionWords {
    pub ask: String,
    pub options: Vec<AskOption>,
}

/// A block an agent cell writes and is not given: it neither reads nor watches it, and it is no verdict the cell hands
/// in. The cell is not given what it wrote before, and so cannot bring it up to date from it. The flow's writer says
/// whether it needs that, by reading the block (decision `a-flow-compile-reminds-of-a-block-written-and-not-read`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reminder {
    /// The file of the cell.
    pub file: String,
    /// The place in the file: the block's entry in `outputs`.
    pub field: String,
    /// The cell that writes it.
    pub cell: CellId,
    /// The block.
    pub block: BlockId,
}

impl Compiled {
    /// The rules of which blocks a return of the cell at this place of the walk holds: the blocks it must hand in every
    /// time, the values of the choices it may write that stand with nothing but some blocks, and its verdicts. Both the
    /// check of a return and the message of each round read them from here; none for a place the walk has not.
    pub fn return_rules(&self, place: usize) -> ReturnRules {
        let (Some(spec), Some(cell)) = (self.cells.get(place), self.flow.cells().get(place)) else {
            return ReturnRules::default();
        };
        let nothing_but = (cell.outputs.iter())
            .filter_map(|block| {
                let only = &self.blocks.get(block)?.with_nothing_but;
                (!only.is_empty()).then(|| (block.clone(), only.clone()))
            })
            .collect();
        ReturnRules {
            must_write: spec.must_write.clone(),
            nothing_but,
            verdicts: cell.verdicts.clone(),
        }
    }
}

/// An entry of the item's card, compiled: a datum of the flow, a part the page shows of every work, or a section. A
/// datum and a part are kept, as an outline keeps the card, as the name the flow writes, so that an outline kept before
/// a card could name a part reads each of its names as a datum; a section is kept as its table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CardEntry {
    /// A datum of the flow.
    Datum(BlockId),
    /// A part the page shows of every work.
    Part(CardPart),
    /// A section, which draws several data under one title.
    Section(CardSection),
}

/// A section of the item's card: the title the page shows over it, as the flow writes it; the data drawn in it, in
/// order, the first the one it shows and each later one drawn inside it; and whether it is drawn folded at first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardSection {
    pub title: String,
    pub data: Vec<BlockId>,
    #[serde(default)]
    pub folded: bool,
}

impl CardEntry {
    /// What this name on the card stands for: a part, where it begins with [`CardPart::MARK`], and a datum otherwise.
    /// None where it begins with the mark and is none of [`CardPart`].
    pub fn named(name: &str) -> Option<CardEntry> {
        match name.starts_with(CardPart::MARK) {
            true => CardPart::named(name).map(CardEntry::Part),
            false => Some(CardEntry::Datum(BlockId(name.to_string()))),
        }
    }

    /// The data it draws, in the order the card names them: a datum itself, each datum of a section, and of a part none.
    pub fn data(&self) -> impl Iterator<Item = &BlockId> {
        let (one, section) = match self {
            CardEntry::Datum(block) => (Some(block), None),
            CardEntry::Part(_) => (None, None),
            CardEntry::Section(section) => (None, Some(section.data.iter())),
        };
        one.into_iter().chain(section.into_iter().flatten())
    }
}

/// An entry of the card as an outline keeps it: a name, or a section's table.
#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum KeptEntry {
    Name(String),
    Section(CardSection),
}

impl Serialize for CardEntry {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            CardEntry::Datum(block) => serializer.serialize_str(block.as_str()),
            CardEntry::Part(part) => serializer.serialize_str(part.name()),
            CardEntry::Section(section) => section.serialize(serializer),
        }
    }
}

/// A card as an outline keeps it, each name of a part the page shows no more ([`CardPart::RETIRED`]) left out.
pub(crate) fn kept_card<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Vec<CardEntry>, D::Error> {
    let kept = Vec::<KeptEntry>::deserialize(deserializer)?;
    let shown = kept.into_iter().filter(|entry| match entry {
        KeptEntry::Name(name) => !CardPart::RETIRED.contains(&name.as_str()),
        KeptEntry::Section(_) => true,
    });
    shown
        .map(CardEntry::kept)
        .collect::<Result<_, String>>()
        .map_err(serde::de::Error::custom)
}

impl CardEntry {
    /// The entry an outline kept, a name marked as a part that is none of [`CardPart`] refused, not read as a datum: it
    /// was kept as a part.
    fn kept(entry: KeptEntry) -> Result<CardEntry, String> {
        match entry {
            KeptEntry::Name(name) => CardEntry::named(&name)
                .ok_or_else(|| format!("`{name}` on the card is marked as a part, and names no part")),
            KeptEntry::Section(section) => Ok(CardEntry::Section(section)),
        }
    }
}

impl<'de> Deserialize<'de> for CardEntry {
    /// A name marked as a part that is none of [`CardPart`] is refused, not read as a datum: it was kept as a part.
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        CardEntry::kept(KeptEntry::deserialize(deserializer)?).map_err(serde::de::Error::custom)
    }
}

/// What every agent cell of a flow reads, as its `flow.toml` writes it (`[every_agent]`): each name as written, with
/// the data it stands for (of a name holding `{each}`, the datum of each cell that has its own of it, in the order of
/// the walk), and the kind each is given in, by the name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EveryAgent {
    pub reads: Vec<Taken>,
    pub kinds: BTreeMap<String, InputKind>,
}

/// A name a definition writes among what a cell watches or reads, with the blocks it stands for: of a group, the
/// group's; of a name of `[every_agent]` holding `{each}`, the datum of each cell that has its own; else the datum alone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Taken {
    pub name: String,
    pub blocks: Vec<BlockId>,
}

/// A line: the cells of a work that share one session, as its file writes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    /// The file it is written in, from the flow's directory: `lines/<name>.toml`.
    pub file: String,
    /// Its agents only read.
    pub reads_only: bool,
    /// Its agents change only the project's tests.
    pub tests_only: bool,
    /// Its work follows main's head and has no branch of its own.
    pub follows_main: bool,
    /// Its session is not compacted: the engine begins a new one once its context reaches the installation's number.
    pub anew_at_limit: bool,
    /// How many levels above its item's level the line's file writes, as written. It is not the level a round really
    /// runs at: the work's `cell_level` and `raise` say that.
    pub levels_above: u32,
    /// Its `rules`, as written.
    pub rules: Vec<String>,
    /// Its `entry_kinds`, as written: the kinds of the design tree's entries whose files its system prompt holds
    /// whole.
    pub entry_kinds: Vec<String>,
}

/// The source of the block the engine writes of whether a work leads the merge queue.
pub const MERGE_FIRST: &str = "merge_first";

pub const PROJECT_NOTICE: &str = "project_notice";

/// When a work that main keeps sending back leads the merge queue of its project.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MergeFirst {
    /// How many times main must fail to merge into its branch, after the verdict, before it leads.
    pub conflicts: u32,
    /// The verdict that says its content is done: this block, saying `value`.
    pub done: BlockId,
    pub value: String,
}

/// The limits of everything that repeats, for a cell that sets none of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// How many times in a row one cell may send a cell back, as a way round, before the work waits for the owner: the
    /// sender's row that reaches it stops the work. New content of the work's branch the cell hands in starts it anew.
    pub runs: u32,
    /// How often a return may be sent back within one run.
    pub returns: u32,
    /// How many runs of a cell in a row may each ask for calls and deal with nothing, before the work waits for the
    /// owner instead of entering the cell again for their results.
    pub calls: u32,
    /// How many returns of a cell in a row, each asking for no call, may leave the same versions of what runs it
    /// undealt with while nothing new comes to it, before the work waits for the owner instead of entering the cell
    /// again.
    pub leaves: u32,
}

/// The source of a cell's words, the dialogue the owner spoke with a cell in before the owner spoke to its line: no
/// block of a flow compiled now has it, and it stays so that what the work's records hold of it is read as it was.
pub const WORDS: &str = "words";
/// An entry of the item conversation for a single work line.
pub const CONVERSATION: &str = "conversation";
/// The work's head, the content of its branch.
pub const HEAD: &str = "head";
/// What is said to the architect in a project's items, each entry pointing to a message or a choice of the owner's.
pub const TALKS: &str = "talks";
const LINE: &str = "{line}";

/// The source of a cell's questions: the engine writes a version of them for each question the cell asks, asks anew or
/// withdraws, which changes nothing, and for each answer of the owner's, which changes their meaning where it takes
/// another option than the one the work goes by, or answers one the cell waits for (design document `data-and-context`,
/// 30, 31). A block of this source a cell writes holds the questions it asks, and the cells that write one are those
/// that may ask.
pub const ANSWER: &str = "answer";
/// The source that records changes to an item's merge hold for no-change completion.
pub const COMPLETION_HOLD: &str = "completion_hold";

/// The source of a cell's own word that it has handed its work in: the engine writes yes into it as the first run of
/// the cell that dealt with something finishes, and never writes it again (design document `data-and-context`, 2).
pub const HANDED_IN: &str = "handed_in";

/// The source of the design tree on the work's branch: the engine writes a version of it where the tree differs from
/// the last version, and a cell is given what changed in it as the files that changed (design document
/// `data-and-context`, 23). A block whose lines name entries of the tree (`names_tree_entries`) is given by its latest
/// version, so a flow that has one has this datum.
pub const TREE: &str = "tree";

/// The place, in a text a source outside the work writes a block's versions in, that holds the item a version names
/// (`names_item`), as an item's number is written in words (`#721`).
pub const ITEM_PLACE: &str = "item";

/// What the engine that runs a flow has, by name. A definition that names another source, act or tool is refused.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Has {
    /// The sources outside a work that write blocks.
    pub sources: BTreeSet<String>,
    /// The texts the engine fills for the blocks of a source outside a work, by the source: a block of that source
    /// gives each in its `writes`, or the definition is refused, so that no text is written empty
    /// ([`FaultKind::MissingText`]).
    pub texts: BTreeMap<String, Vec<String>>,
    /// The values the engine writes into a block of a source outside a work, by the source: a block of that source is
    /// a choice that offers each, or the definition is refused ([`FaultKind::MissingValue`]).
    pub values: BTreeMap<String, Vec<String>>,
    /// The texts the engine fills only for the blocks of a source that a cell writes, by the source: a cell's own
    /// words and its questions have a version for each kind of entry the engine writes beside the cell's, and none is
    /// written where no cell writes the block.
    pub cell_texts: BTreeMap<String, Vec<String>>,
    /// The texts the engine fills only for the blocks of a source that turn to the cells they run (`interrupts`), by
    /// the source: the owner's messages to a line are headed otherwise while the work is paused, and once the line
    /// replied to them.
    pub turning_texts: BTreeMap<String, Vec<String>>,
    /// The acts of the engine's own that carry out an engine cell.
    pub acts: BTreeSet<String>,
    /// The tools an agent may ask the engine for in its return.
    pub tools: BTreeSet<String>,
    /// Of those, the tools whose request that its cell had not asked since the cell last handed something in is
    /// progress toward the limit of calls (`new_request_is_progress` of the tool's file).
    pub progress_tools: BTreeSet<String>,
    /// The parts that the engine places in the system prompt of every line's session itself. A line names none of
    /// them, and no set of the flow's rules has the name of one.
    pub system: BTreeSet<String>,
}

/// What the engine needs to know of a cell beyond what the walk reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CellSpec {
    pub id: CellId,
    /// What the cell is called on the chart.
    pub title: String,
    /// Who carries the cell out.
    pub kind: Kind,
    /// The line whose session an agent cell runs in; an engine cell has none.
    pub line: Option<String>,
    /// The agents of the cell's line only read, as the line says; an engine cell's do not.
    pub reads_only: bool,
    /// The agents of the cell's line change only the project's tests, as the line says; an engine cell's do not.
    pub tests_only: bool,
    /// The work of the cell's line follows main's head and has no branch of its own, as the line says; an engine cell
    /// is on no line, and does not.
    pub follows_main: bool,
    /// What an agent cell's agent is told to do; an engine cell has none.
    pub task: Option<String>,
    /// The file the task is written in, from the flow's directory, where it is not written in place.
    pub task_file: Option<String>,
    /// The act of the engine's own that carries out an engine cell; an agent cell has none.
    pub act: Option<String>,
    /// The blocks among its outputs that every hand-in of the cell includes, in the order written: a hand-in that lacks
    /// one is sent back.
    pub must_write: Vec<BlockId>,
    /// The blocks that say what the work is where the host shows it, in the order written: blocks of the flow with
    /// content, whether or not they run the cell.
    pub describes: Vec<BlockId>,
    /// The block whose first line names the work's merge where the host shows it; none where the cell names none.
    pub named_by: Option<BlockId>,
    /// What the cell's own file names in `reads`, each a datum or a group with its blocks, in the order named; what
    /// every agent cell reads is the flow's ([`Compiled::every_agent`]), which [`CellSpec::given`] gives it by.
    pub reads: Vec<Taken>,
    /// The blocks the cell is given, its session kept supplied with their content, in the order it names them; none
    /// for an engine cell, which has no session.
    pub given: Vec<Given>,
    /// The tools of the engine's that the cell's agent may ask for in its return, in the order written: those its
    /// flow names for every agent cell, where it names any, else the cell's own; none for an engine cell.
    pub tools: Vec<String>,
    /// The flow's sets of rules for the agents that the system prompt of the session of the cell's line holds, by
    /// name, in the order its line names them, between the engine's parts; none for an engine cell.
    pub system: Vec<String>,
    /// How often a return of the cell may be sent back within one run.
    pub returns: u32,
    /// How many of the cell's runs in a row may each ask for calls and deal with nothing, before the work waits for the
    /// owner instead of entering it again for their results.
    pub calls: u32,
    /// How many of the cell's returns in a row may each ask for no call and leave the same versions of what runs it
    /// undealt with, nothing new coming, before the work waits for the owner instead of entering it again.
    pub leaves: u32,
    /// How many levels above its item's level its line's file writes, as written; none for an engine cell. It is not
    /// the level the cell's rounds really run at: the work's `cell_level` and `raise` say that.
    pub levels_above: u32,
    /// The work's branch takes the latest main in as each run of the cell starts, but a run entered for the results of
    /// calls, as an agent cell that changes the code says; an engine cell's never does.
    pub takes_main: bool,
    /// The cell takes the turn of its work's project, as its file says ([`decide::Cell::turn`]).
    pub takes_turn: bool,
    /// The name of the question in which the agent cell asks how its work is to be split, one of the questions of its
    /// own, as its file says; none where it says none.
    pub split_question: Option<String>,
    /// What runs the cell, by its data: what it watches, each in the order named.
    pub watches: Vec<Watched>,
    /// How long the earliest new version of what the cell gathers waits at most before the cell runs, where it gathers
    /// ([`decide::Cell::gathers`]): the engine records the gathering long enough once that time has passed.
    pub gathers_for: Option<GatherWait>,
}

/// How long a cell gathers at most: as its file writes it, and in milliseconds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GatherWait {
    pub written: String,
    pub ms: u64,
}

/// The time a cell's file says it gathers for, in milliseconds: a time as [`crate::agents::span`] reads it, of a
/// millisecond or more; none where it is no such time.
fn gather_wait(text: &str) -> Option<u64> {
    // default: a text that is no span, or a span too long to count in milliseconds, is no time to wait: the cell's
    // check refuses it as `NoTime` at `gathers.wait`, so none stands only in a cell that does not compile.
    let ms = u64::try_from(crate::agents::span(text).ok()?.as_millis()).ok()?;
    (ms > 0).then_some(ms)
}

/// A datum or a group a cell watches: a version of it new to the cell runs the cell (design document
/// `data-and-context`, 5, 12).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Watched {
    /// Its name, as the cell names it: a datum's, or a group's.
    pub name: String,
    /// The blocks it stands for, a new version of any of which runs the cell: of a group, the group's, in the order
    /// the flow names them; of a datum, the datum alone.
    pub blocks: Vec<BlockId>,
    /// What the cell does when it is new, as its definition says; none where it says nothing.
    pub does: Option<String>,
    /// Where the definition names it: the cell's own `watches`.
    pub list: Listed,
}

impl Watched {
    /// Whether it is a group of blocks, which a round deals with as one, by its name.
    pub fn is_group(&self) -> bool {
        self.blocks.as_slice() != [BlockId(self.name.clone())]
    }

    /// Whether it ran a round these blocks ran: any block it stands for did (`decide::flow::ran`).
    pub fn ran(&self, ran_by: &[BlockId]) -> bool {
        decide::flow::ran(&self.blocks, ran_by).next().is_some()
    }

    /// The block it stands for that this source outside the work writes, where one is, such as a cell's questions
    /// ([`ANSWER`]).
    pub fn of_source<'f>(&'f self, flow: &Compiled, source: &str) -> Option<&'f BlockId> {
        let writes = |b: &&BlockId| flow.blocks.get(*b).and_then(|d| d.writers.outside.as_deref()) == Some(source);
        self.blocks.iter().find(writes)
    }
}

impl CellSpec {
    /// The project notice a normal agent round reads at dispatch, where the flow declares it.
    pub fn project_notice<'a>(&'a self, flow: &'a Compiled) -> Option<(&'a BlockId, &'a Block)> {
        self.given.iter().find_map(|given| {
            flow.blocks
                .get(&given.block)
                .filter(|block| block.writers.outside.as_deref() == Some(PROJECT_NOTICE))
                .map(|block| (&given.block, block))
        })
    }

    /// What the cell watches that ran a round these blocks ran, in the order it is watched: what its agent is told is
    /// new to it, and may name as dealt with.
    pub fn ran<'a>(&'a self, ran_by: &'a [BlockId]) -> impl Iterator<Item = &'a Watched> + 'a {
        self.watches.iter().filter(move |w| w.ran(ran_by))
    }

    /// Whether the cell is given the datum or group of this name: it watches it, reads it, or it is a block among what
    /// the cell is given, as every agent cell is given the flow's own.
    pub fn is_given(&self, name: &str) -> bool {
        self.watches.iter().any(|w| w.name == name)
            || self.reads.iter().any(|t| t.name == name)
            || self.given.iter().any(|g| g.block.0 == name)
    }

    /// What a return that names these as dealt with named, in the records' terms, in the order it names them: each a
    /// datum or group the cell is given ([`CellSpec::is_given`]), a group by the group's name. The run's check keeps of
    /// them those that ran the round, each once (`decide::run`), so that a name the cell was given and that did not run
    /// the round, or is written twice, changes nothing. Beside them, each name that is none of what the cell is given,
    /// in the order written.
    pub fn dealt_with(&self, names: &[String]) -> (Vec<BlockId>, Vec<String>) {
        let mut blocks: Vec<BlockId> = Vec::new();
        let mut none = Vec::new();
        for name in names {
            match self.is_given(name) {
                true => blocks.push(BlockId(name.clone())),
                false => none.push(name.clone()),
            }
        }
        (blocks, none)
    }
}

/// A block a cell is given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Given {
    pub block: BlockId,
    /// What the context of the cell's session must hold of the block when the cell runs.
    pub kind: InputKind,
    /// Where the definition gives it.
    pub list: Listed,
}

/// A block of a work's state, as the engine needs to know it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    /// The entries of this block are waits whose disposition the engine verifies: a verified disposition of one ends
    /// a streak of calls, and a return of the cell that names the block as dealt with while an entry the run was given
    /// still stands with no disposition is sent back, where the architects answer.
    pub verifies_dispositions: bool,
    /// The file it is declared in, from the flow's directory: its own in `blocks/` or `../data/`.
    pub file: String,
    /// The values of a block that is a choice; a block with none is not one.
    pub values: Option<Vec<String>>,
    /// Of a choice, the value it counts as before anyone has written it; none where it has none.
    pub default: Option<String>,
    /// What the block is, in a sentence, where the definition says it.
    pub what: Option<String>,
    /// What a cell that writes the block is told of writing it, after the list of what it returns; none where its
    /// file says nothing.
    pub words: Option<String>,
    /// What a cell that writes the block is told after `words`, where it also has a block it must hand in every
    /// time; none where its file says nothing.
    pub words_if_marked: Option<String>,
    /// The shape a return holds the block to, where its file gives one: neither a text nor a choice.
    pub shape: Option<Shape>,
    /// Of a block a source of the engine's writes, what it writes: each text by its name, in the order written, as the
    /// block's file says; none where it says nothing.
    pub writes: Texts,
    /// Of a choice, by a value of it, the other blocks a return that writes it with that value may hold, and no more of
    /// what its cell may write, as its file says (`with_nothing_but`); none where it says none.
    pub with_nothing_but: BTreeMap<String, Vec<BlockId>>,
    /// Its lines name entries of the project's design tree, one to a line, as its file says (`names_tree_entries`): a
    /// return that writes it is held to lines that each name an entry the tree on the work's branch holds, and a round
    /// that lacks its latest version is given each entry named whole in its place, as the tree's latest version has
    /// it. A cell takes it only as its latest.
    pub names_tree_entries: bool,
    /// Its text is what the project's CI found of the tests, as the words of the tool `run_tests` write a result, as its
    /// file says (`holds_test_results`): a round is given each test's output in it cut as those words say, the records
    /// keeping it whole.
    pub holds_test_results: bool,
    /// Each version of it names an item, in the place [`ITEM_PLACE`] of a text of its `writes`, as its file says
    /// (`names_item`): a round given a version new to its cell is given after it the item whole, as the item stands
    /// when the round is handed out ([`Block::item_named`]).
    pub names_item: bool,
    /// The most bytes of one version of it a message gives, as its file says (`given_bytes`): none where it says
    /// nothing, and the bound of every block holds.
    pub given_bytes: Option<NonZeroUsize>,
    /// The most lines a version of it holds, as its file says (`most_lines`): a return that writes it in more is sent
    /// back. None where its file says nothing; only a text has one.
    pub most_lines: Option<NonZeroUsize>,
    /// What the owner's page says of it in place of the words it says of every block, as its file says (`[page]`).
    pub page: BlockPage,
    /// Who writes it.
    pub writers: Writers,
    /// Who reads it.
    pub readers: Readers,
    /// Of a datum each cell has its own of (`../data/of_a_cell/`), the cell whose own it is; none of any other.
    pub of_cell: Option<CellId>,
}

impl Block {
    /// Whether the project's architect may write the block by its act `write`: people write it, and it is no choice. The
    /// act has no value to give, and a block with values takes no write without one, so a choice (a verdict, a
    /// confirmation that a step is done) is the owner's alone to write.
    pub fn architect_writes(&self) -> bool {
        self.writers.people && self.values.is_none()
    }

    /// The item a version of the block names, as the version writes it (`#721`), where each version names one
    /// (`names_item`): what fills the place [`ITEM_PLACE`] of the first text of its `writes` that holds the place and
    /// that the version's content is made of. None of a block whose versions name no item, and of a version no such
    /// text makes, as one written in words its file no longer has.
    pub fn item_named<'c>(&self, content: &'c str) -> Option<&'c str> {
        if !self.names_item {
            return None;
        }
        let content = content.trim_end_matches('\n');
        (self.writes.0.iter()).find_map(|(_, text)| crate::agents::filled_place(text, content, ITEM_PLACE))
    }
}

/// The shape a return holds a block to, as its file gives it. Two are the same where they are written the same.
#[derive(Clone, Debug)]
pub struct Shape(pub toml::Value);

impl PartialEq for Shape {
    fn eq(&self, other: &Self) -> bool {
        self.0.to_string() == other.0.to_string()
    }
}

impl Eq for Shape {}

/// Who writes a block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Writers {
    /// The cells that have it among their outputs, in the order of the walk.
    pub cells: Vec<CellId>,
    /// People write it.
    pub people: bool,
    /// The source outside the work that writes it, where one does.
    pub outside: Option<String>,
    /// Who changes what that source writes of it by their acts, where only one does.
    pub changed_by: Option<ChangedBy>,
}

/// Who reads a block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Readers {
    /// The cells that name it, that it runs or that are given it, in the order of the walk.
    pub cells: Vec<CellId>,
    /// The cells whose `when` or `requires` reads its value, in the order of the walk.
    pub conditions: Vec<CellId>,
    /// The named tests that read its value and that a cell uses, by name.
    pub tests: Vec<TestName>,
    /// The owner's page reads it.
    pub shown: bool,
}

/// Something wrong with a definition, and where.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fault {
    /// The file it is in, by its path from the flow's directory: `flow.toml`, a cell's (`cells/<cell id>.toml`), or the
    /// file of another thing it is laid out in.
    pub file: String,
    /// The path of the field at fault within the file, such as `inputs[2]` or `blocks.plan.values`; empty when the
    /// whole file is.
    pub field: String,
    /// What is wrong there.
    pub what: FaultKind,
}

/// What can be wrong with a definition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FaultKind {
    /// The file is not TOML, or does not have the shape its kind of file must have; the parser's words say how.
    Unreadable { message: String },
    /// The order names no cell.
    OrderEmpty,
    /// The order names a cell that has no file.
    NoCellFile { cell: String },
    /// A cell's file is not named in the order.
    NotInOrder { cell: String },
    /// The name is given a second time in the same list; or, named `tools`, an agent cell names tools of its own in a
    /// flow whose `flow.toml` names the tools of every agent cell of it.
    Twice { name: String },
    /// The cell takes the block by two names among what it watches and reads, `first` and then `also`: by itself and
    /// through a group, or through two groups.
    TakenTwice { block: String, first: String, also: String },
    /// A limit is not a whole number from one to the largest count the engine keeps.
    LimitOutOfRange { value: i64 },
    /// The cell names no line, and needs one: an agent cell runs in its line's session.
    NoLine,
    /// An engine cell names a line: it runs in no session.
    EngineHasLine { line: String },
    /// The flow has no file `lines/<line>.toml`.
    NoSuchLine { line: String },
    /// An agent cell has no task, or one of no words: its agent would be told nothing to do.
    NoTask,
    /// The file a cell's task is written in is not among the flow's files.
    NoTaskFile { file: String },
    /// The file a cell's task is written in holds no words.
    TaskFileEmpty { file: String },
    /// The file a cell's task is written in is named by a path that leaves the flow's directory.
    TaskFileOutside { file: String },
    /// An engine cell has a task: no agent reads it.
    EngineHasTask,
    /// An engine cell names no act to carry it out.
    NoAct,
    /// An agent cell names an act: an agent carries the cell out.
    AgentHasAct { act: String },
    /// An engine cell names tools: no agent asks for them.
    EngineHasTools,
    /// The cell names an act the engine does not have.
    UnknownAct { act: String },
    /// The cell names a tool the engine does not have.
    UnknownTool { tool: String },
    /// A line names a set of rules for its agents that there is none of: `rules.toml` beside the flows has no such set.
    NoSuchRules { name: String },
    /// A line names among its sets of rules a part that the engine places in every system prompt itself.
    EnginePart { name: String },
    /// A line names among the kinds of the design tree's entries its system prompt holds whole one that `tree.toml`
    /// beside the flows does not have.
    NoSuchEntryKind { name: String },
    /// A line says its agents change only the project's tests, and that they only read: one that only reads changes
    /// no file, tests or other.
    ReadsOnlyAndTestsOnly,
    /// A messages task handles each of its line's queues and nothing else: other agents' messages, and the owner's
    /// where the line takes them. It writes no block: it answers by `conversation` (decision
    /// a-line-that-stops-applying-handles-its-messages-read-only).
    InvalidMessagesTask,
    /// A choice has no values to choose from.
    ValuesEmpty,
    /// The block says who changes what a source outside the work writes of it, and no such source writes it.
    ChangedByWithoutSource { block: String },
    /// The block says by this key how what a source outside the work writes of it is read, as a record of entries
    /// (`records_entries`), as the owner turning to the cells it runs (`interrupts`), as naming an item in each
    /// version (`names_item`), as stopping the engine's acts (`stops_acts`) or as holding back the work's rounds
    /// (`holds_rounds`), and no such source writes it.
    KeyWithoutSource { block: String, key: String },
    /// The block holds back the work's rounds while its value is not its default (`holds_rounds`), and has no default:
    /// no value would say that the work runs.
    HoldsRoundsWithoutDefault { block: String },
    /// The flow has no file for the block: none in `blocks/`, and none beside the flows that the flow names.
    NoSuchBlock { block: String },
    /// The cell must write the block each time, and it is not among its outputs.
    NotAnOutput { block: String },
    /// The flow names among the engine's own data one that no file of `../data/` defines.
    NoSuchData { name: String },
    /// The thing is defined in this file and in another, `also`: two files of one name, or a datum the flow names that
    /// it defines as well.
    DefinedTwice { name: String, also: String },
    /// A text does not hold a place it must hold: the name of a file beside the flows of a datum each cell has its own
    /// of, what stands for whose own it is, `{cell}`; or the texts of the `writes` of a block whose versions each name
    /// an item (`names_item`), the place that holds the item, `{item}`.
    MissingPlaceholder { placeholder: String },
    /// The cell writes the block, its questions to the owner (one the source [`ANSWER`] writes), and no cell of its
    /// line watches it, itself or another: the owner's answer to a question it asks would run no cell.
    AsksWithNoAnswer { block: String },
    /// The cell writes the block, its questions to the owner (one the source [`ANSWER`] writes), and no cell of its
    /// line that watches it can be spoken to, watching its line's owner messages or what is said to the architect: the
    /// owner's words about a question it asks would reach no cell.
    AsksAndCannotBeSpokenTo { block: String },
    /// The cell, which names what it watches, writes a block of the source [`ANSWER`] that is not its own, another
    /// cell's or one another cell writes too: a cell asks in its own questions, which no other cell writes (design
    /// document `data-and-context`, 30).
    NotItsOwn { block: String },
    /// The cell hands in the verdict, which pairs with the one dialogue its judge holds with the maker, and holds more
    /// than one as the judge, these: which of them its points go in cannot be told (design document
    /// `data-and-context`, 36, 37; principle one-dialogue-for-each-party).
    VerdictOfDialogues { verdict: String, dialogues: Vec<String> },
    /// The agent's cell hands in the verdict and holds no dialogue as the judge that its points could go in: each that
    /// judges has a dialogue with the maker (design document `data-and-context`, 36).
    VerdictWithoutDialogue { verdict: String },
    /// The block's lines name entries of the design tree (`names_tree_entries`), and no datum of the flow is the design
    /// tree ([`TREE`]), whose latest version the entries are given as.
    EntriesWithoutTree { block: String },
    /// The cell is given the block, whose lines name entries of the design tree (`names_tree_entries`), in another
    /// kind than its latest: what changed in its names is not what changed in the entries' text.
    EntriesNotLatest { block: String },
    /// A project notice must be read as its latest state.
    NoticeNotLatest { block: String },
    /// A cell, or every agent cell, is given the block as its latest entries (`latest_entries`) or as the entries new
    /// to the cell (`new_entries`), and the block is no record of entries, each version an entry beside those before
    /// it, as a cell's questions and a line's messages are: its versions are no entries.
    NotARecord { block: String },
    /// A cell is given the block as the entries new to it (`new_entries`), of which a run is told of the earliest so
    /// many and consumes only those, and the cell does not watch it, writes it, or the block reaches a round under way
    /// (`interrupts`): a datum only read is given from the latest at each run, a cell's own entries move the version it
    /// last worked from past the one its run was told of, and a version put into a round under way is told past those
    /// given, each skipping entries never given. Every agent cell reads, and does not watch, what it is given alike.
    CannotQueue { block: String },
    /// The block's file says the most lines a version of it holds (`most_lines`), and no return is held to it: the
    /// block is a choice or has a shape of its own, and only a text is counted in lines; or no agent's cell writes it,
    /// and only an agent's return is read for it.
    LinesNotChecked { block: String },
    /// The block's file gives words the owner's page says of it in place of the words it says of every block
    /// (`[page]`), and they are empty: the page would say nothing there.
    PageWordsEmpty { block: String },
    /// The block's file gives words for the owner's page to show of a run's write of it (`[page.written]`), but no cell
    /// writes it, so no run's write would ever show them.
    WrittenByNoCell { block: String },
    /// The block's file gives words the owner's page says of it (`[page]`) that hold a place their key does not fill:
    /// the page would show the place as written.
    PageWordsPlace { block: String, place: String },
    /// The block's file gives words for a section of the item's card (`[page]`: `version` or `earlier`), and no section
    /// of the card draws it: the page would show them nowhere.
    PageWordsUnshown { block: String },
    /// A cell, or every agent cell, is given the block as its open questions and those answered
    /// (`open_and_answered`), or answered since it last worked from them (`open_and_newly_answered`), and the block is
    /// no cell's questions (of the source [`ANSWER`]).
    NotQuestions { block: String },
    /// The flow names this cell for the engine to ask in, and it cannot change the work as the answer asks, being of an
    /// engine or of a line that only reads, or writes no questions of its own to ask in, or cannot be spoken to, watching
    /// no owner messages of its line (design document `data-and-context`, 34).
    CannotBeAskedIn { cell: String },
    /// The cell names the question in which it asks how its work is to be split (`split_question`), and cannot ask
    /// it: it is an engine's cell, or writes no questions of its own.
    CannotAskHowToSplit { question: String },
    /// The item's card names, by [`CardPart::MARK`] and a word, a part of every work that is none of [`CardPart`].
    NoSuchCardPart { name: String },
    /// A section of the item's card has no title: the page would draw its data under nothing.
    SectionUntitled,
    /// A section of the item's card, of this title, names no datum: the page would draw nothing under its title.
    EmptySection { title: String },
    /// A section of the item's card names a part the page shows of every work: a section draws data, each inside the
    /// first, and a part is no datum.
    PartInSection { name: String },
    /// The item's card names a block the engine writes from the item's conversation, a line's owner messages or its
    /// agent messages: the page draws those as messages of the conversation, and draws no such block on the card.
    ConversationOnCard { block: String },
    /// The cell watches a datum or a group, `watched`, each block of which, `block` the first, each of its writers,
    /// cells only (no person or outside writes it), writes only where a block has a value that the cell's own condition
    /// rules out, and that block no cell can change from the writer's value to the cell's: it could never be new to the
    /// cell where the cell runs. `needs` is the cell's own `when` and `requires`, and each writer is a cell with its
    /// own, as written.
    NeverNew {
        watched: String,
        block: String,
        needs: String,
        writers: Vec<(String, String)>,
    },
    /// An engine cell says how it is given the block: it has no session to keep supplied with it.
    EngineIsGiven { block: String },
    /// A cell watches a project notice, which is only read when a round is offered.
    WatchesProjectNotice,
    /// An agent cell that watches nothing: it would never be entered.
    RunByNothing,
    /// The cell does not say of a block it is given what its session must hold of it.
    NoKind { block: String },
    /// A `do` is said for the block, and the cell does not watch it.
    NotWatched { block: String },
    /// The cell gathers the block (`gathers.data`), and does not watch it: only what runs a cell can wait to run it.
    GatheredNotWatched { block: String },
    /// The cell gathers the block, by which the owner turns to the cell: a block people write, the owner's words or a
    /// block that interrupts, which runs the cell at once.
    GatheredFromTheOwner { block: String },
    /// The cell's `gathers` names no datum: it would gather nothing and wait for nothing.
    NothingGathered,
    /// The cell takes the turn of its project and gathers: a work holding the turn lets it go while its walk waits to
    /// gather, and does not take it back.
    GatheringTakesTheTurn,
    /// The time is no time such as `10m`, or is none at all.
    NoTime { text: String },
    /// The cell says how it is given the block, and it is not given the block.
    NotGiven { block: String },
    /// The block has no writer: no cell of the order, no person and nothing outside writes it.
    NoWriter { block: String },
    /// The block has no reader: no cell of the order reads it, no condition and no named test reads its value, and
    /// the owner's page does not show it.
    NoReader { block: String },
    /// The block names a source outside the work that the engine does not have.
    UnknownSource { block: String, source: String },
    /// The block's source is one whose texts the engine fills (`Has::texts`), and the block's `writes` do not give
    /// these: each would be written empty.
    MissingText {
        block: String,
        source: String,
        keys: Vec<String>,
    },
    /// The block's source is one whose values the engine writes (`Has::values`), and the block is no choice, or its
    /// values lack these: the engine would write a value the block does not offer.
    MissingValue {
        block: String,
        source: String,
        values: Vec<String>,
    },
    /// A condition or a named test reads a block that is not a choice.
    NotAChoice { block: String },
    /// A condition or a named test waits for a value the choice does not offer.
    NotAValue { block: String, is: String },
    /// The block says what it counts as before it is written, and it is not a choice.
    DefaultNotAChoice { block: String },
    /// The choice says what it counts as before it is written, and that is not one of its values.
    DefaultNotAValue { block: String, default: String },
    /// The block says what a return that writes it with this value holds nothing else but (`with_nothing_but`), and
    /// the value is not one of its values, or it is no choice.
    NothingButNotAValue { block: String, value: String },
    /// The block says that a return that writes it with this value may hold this other block beside it
    /// (`with_nothing_but`), and no cell that writes the block may write that one.
    NothingButNotAnOutput {
        block: String,
        value: String,
        output: String,
    },
    /// A block is named `test`, which a cell's `when` and `requires` take for a named test.
    BlockNamedTest,
    /// A cell's `when` or `requires` is a table of no keys: it says nothing that must hold.
    EmptyCondition,
    /// A group of blocks has the name of a block or a datum of the flow.
    GroupNameTaken { group: String },
    /// A group of blocks names no block.
    GroupEmpty { group: String },
    /// A condition reads a block its own cell writes, and another writes it too: the cell would decide by what it
    /// writes itself, beside another, whether it runs. Where the cell is the block's only writer, the block says which
    /// of two cells is in charge, and is the cell's own to decide.
    ConditionOnOwnOutput { block: String },
    /// A condition reads a block that neither a cell before it, people nor the outside write, so that it is decided
    /// by nothing that comes before the cell.
    ConditionNotWrittenBefore { block: String },
    /// The last cell whose act ends the work has a condition: a work ends only as such a cell's run finishes, so the
    /// walk, coming to the end of the flow, must come to a cell that always runs. A cell that ends the work before it
    /// may have one.
    EndHasCondition,
    /// A cell uses a test the flow has no file `tests/<test>.toml` for.
    UndeclaredTest { test: String },
    /// A declared test reads no block.
    ReadsEmpty { test: String },
    /// A declared test of a value names none to look for: it has no `is`.
    TestNamesNoValue { test: String },
    /// A declared test of content names a value to look for, which it does not read.
    ContentTestNamesValue { test: String },
    /// A declared test of an answer names a value to look for in what it reads: what it looks for is the option of its
    /// question.
    AnswerNamesValue { test: String },
    /// A declared test of an answer names no question, or a question with no name.
    AnswerNamesNoQuestion { test: String },
    /// A declared test that is not of an answer names a question, which only a test of an answer reads.
    QuestionOfAnotherKind { test: String },
    /// A declared test of an answer has its question asked in this cell, which is no cell of the order with questions
    /// of its own: it has no file, or no block of the source of answers among its outputs.
    NoCellToAskIn { test: String, cell: String },
    /// A declared test of an answer looks for this option, which is none of its question's: options are counted from
    /// one, up to as many as the question gives.
    NoSuchOption { test: String, option: i64 },
    /// A declared test of an answer gives no words, or empty words, where its question needs them: no `ask` or an
    /// empty one, no `options`, or an option whose `does` or `follows` is empty. The engine asks the question in those
    /// words, and could not ask it without them.
    QuestionUnworded { test: String },
    /// A declared test of an answer gives its question this many options, fewer than two: a question is a choice.
    TooFewOptions { test: String, options: usize },
    /// A declared test of an answer reads this block, which the cell its question is asked in does not write: an
    /// answer that asks for a change runs that cell, which could not make it.
    NotWrittenByCellAskedIn { test: String, block: String, cell: String },
    /// A declared test of an answer reads this block, which a person or a source outside the work writes: no run
    /// finishes having written such a version, so its question would not be asked of it, and the test would not hold.
    AnswerReadsOutside { test: String, block: String },
    /// A declared test of an answer names this question, which the declared test `also` names as well: a question has
    /// one name in a work, whatever cell it is asked in, and is asked in the words of one test.
    QuestionNamedTwice {
        test: String,
        question: String,
        also: String,
    },
    /// A declared test of an answer names this question, which is the name of the question the engine asks of a change
    /// to the paths a project protects (`protected.name` of `agents/asks.toml`): a question has one name in a work.
    ProtectedQuestion { test: String, question: String },
    /// A cell's precondition is a test of an answer: its question does not wait for the answer, so a precondition on
    /// it would hold the work while the question says the work goes on.
    AnswerRequired { test: String },
    /// A declared test is used by no cell.
    UnusedTest { test: String },
    /// A cell's precondition is a test that reads a block the cell itself writes, or its condition one that reads a
    /// block it writes beside another writer: the cell would decide by what it writes itself whether the work waits
    /// before it, or, beside another, whether it runs.
    TestOnOwnOutput { test: String, block: String },
    /// A cell's condition or precondition is a test that reads a block that neither a cell before it, people nor the
    /// outside write, so that it is decided by nothing that comes before the cell.
    TestNotWrittenBefore { test: String, block: String },
    /// A cell's condition or precondition is a test of what stands that reads a block this cell, after it in the
    /// order, writes. Whether a version stands is whether its writer is skipped, which the walk decides from the place
    /// of the cell asking: the versions such a test reads are to be written before that cell.
    TestWrittenAfter { test: String, block: String, cell: String },
    /// A test of what stands reads a block that this cell writes as well as another before it. Such a test reads the
    /// current version alone, and a skipped cell's write would hide the other's word.
    StandingWrittenByTwo { test: String, block: String, cell: String },
    /// A renumbering of the table of earlier ids names what is no cell's id: its stage's initials and a number.
    NotACellId { id: String },
    /// A renumbering gives this id to two cells.
    IdGivenTwice { id: String },
    /// A renumbering gives a cell the id it had.
    IdToItself { id: String },
    /// A renumbering both gives the cell of this id another and takes it out.
    MovedAndTakenOut { id: String },
    /// A renumbering gives this id, which a cell still had: its stage numbers its cells with no gap, and the
    /// renumbering moves or takes out a cell of the stage numbered as high or higher, without moving or taking out the
    /// cell that had the id, which would then read as the one given it.
    IdStillHeld { id: String },
    /// The deciding code refuses the cells as a flow.
    Flow(FlowFault),
}

/// Checks a flow's definition against what the engine has, by name, and compiles it; or gives every fault it has, in
/// the order of the files (`flow.toml`, then the cells in the order of the walk, then any other) and, within a file, in
/// the order they were found. When a file cannot be read, only the files that cannot be read are reported.
pub fn compile(source: &Source, has: &Has) -> Result<Compiled, Vec<Fault>> {
    let parsed = parse(source)?;
    let flow_file = &parsed.flow;
    let def = Definition::new(&parsed);
    let mut faults = Vec::new();

    def.check_order(&mut faults);
    let mut limit = |field: &str, value: i64| {
        // default: an out-of-range limit is read as 0 only after its fault is pushed, and a flow with a fault compiles
        // to no flow.
        count(value).unwrap_or_else(|what| {
            faults.push(fault(FLOW_FILE, field, what));
            0
        })
    };
    let limits = Limits {
        runs: limit("limits.runs", flow_file.limits.runs),
        returns: limit("limits.returns", flow_file.limits.returns),
        calls: limit("limits.calls", flow_file.limits.calls),
        leaves: limit("limits.leaves", flow_file.limits.leaves),
    };
    let holds_review_hours = (parsed.holds_review_hours).map(|hours| limit("holds_review_hours", hours));
    faults.extend(parsed.faults.iter().cloned());
    for (field, what) in check_list(&parsed.tools, "tools", |tool| {
        let what = FaultKind::UnknownTool { tool: tool.to_string() };
        (!has.tools.contains(tool)).then_some(what)
    }) {
        faults.push(fault(FLOW_FILE, field, what));
    }
    def.check_lines(&has.system, &mut faults);
    def.check_blocks(has, &mut faults);
    def.check_groups(&mut faults);
    def.check_tests(&mut faults);
    def.check_every_agent(&mut faults);
    let card = def.compiled_card(&mut faults);
    def.check_engine_asks_in(&mut faults);
    check_earlier_ids(&parsed.earlier_ids, &mut faults);
    let merge_first = def.merge_first(&mut faults);

    let mut cells = Vec::new();
    let mut specs = Vec::new();
    let mut message_tasks = BTreeMap::new();
    let watched = |block: &str| {
        def.ordered()
            .any(|(_, _, file)| file.watches.iter().any(|w| w == block))
    };
    for (place, id, file) in def.ordered() {
        let (cell, spec) = def.cell(place, id, file, &limits, has, &mut faults);
        for given in &spec.given {
            let block = given.block.as_str();
            let Some(declared) = flow_file.blocks.get(block) else {
                continue;
            };
            if declared.outside.as_deref() != Some(CONVERSATION) {
                continue;
            }
            // A queue the cell takes as new entries, or messages that ask for nothing, which no cell watches and which
            // a cell is given as their latest.
            let queue = cell.told_at_most.contains_key(&given.block);
            let fyi = matches!(given.kind, InputKind::LatestEntries(_)) && !declared.interrupts && !watched(block);
            if spec.line.is_none() || spec.line.as_ref() != parsed.own.lines.get(block) || !(queue || fyi) {
                faults.push(fault(
                    &parsed.places.cell(id),
                    "watches",
                    FaultKind::Unreadable {
                        message: format!(
                            "take `{block}` on its own line only, as new entries where a cell watches it, else as \
                             latest entries"
                        ),
                    },
                ));
            }
        }
        if file.messages_only {
            // The line's queues: other agents' messages, and the owner's where a cell of the line takes them, as on a
            // line whose cells may ask the owner (principle who-asks-can-be-spoken-to).
            let queues: Vec<&String> = (parsed.own.lines.iter())
                .filter(|(block, line)| spec.line.as_ref() == Some(*line) && watched(block))
                .map(|(block, _)| block)
                .collect();
            let each_queue = !cell.runs_on.is_empty()
                && cell.runs_on.len() == queues.len()
                && cell.runs_on.iter().all(|b| queues.contains(&&b.0));
            let agents = cell.runs_on.iter().any(|b| {
                (flow_file.blocks.get(b.as_str()))
                    .is_some_and(|def| def.outside.as_deref() == Some(CONVERSATION) && !def.interrupts)
            });
            let before_end = !cells.iter().any(|other: &Cell| other.ends);
            let one = spec
                .line
                .as_ref()
                .is_some_and(|line| message_tasks.insert(line.clone(), cell.id.clone()).is_none());
            if !one
                || !before_end
                || spec.kind != Kind::Agent
                || spec.takes_main
                || spec.follows_main
                || spec.takes_turn
                || file.when.is_some()
                || file.requires.is_some()
                || file.gathers.is_some()
                || !file.reads.is_empty()
                || !file.must_write.is_empty()
                || !each_queue
                || !agents
                || !cell.outputs.is_empty()
            {
                faults.push(fault(
                    &parsed.places.cell(id),
                    "messages_only",
                    FaultKind::InvalidMessagesTask,
                ));
            }
        }
        cells.push(cell);
        specs.push(spec);
    }

    let completing: Vec<_> = specs
        .iter()
        .filter(|spec| {
            spec.kind == Kind::Engine && spec.act.as_ref().and_then(|act| def.ending.get(act)) == Some(&End::Completed)
        })
        .map(|spec| spec.id.clone())
        .collect();
    if !completing.is_empty() {
        let file = waits_file();
        let words = &parsed.waits.abandoned;
        for (field, text) in [
            ("abandoned.completion_input_changed", &words.completion_input_changed),
            (
                "abandoned.completion_conditions_changed",
                &words.completion_conditions_changed,
            ),
            ("abandoned.completion_merge_pending", &words.completion_merge_pending),
        ] {
            if text.trim().is_empty() {
                faults.push(fault(
                    &file,
                    field,
                    FaultKind::Unreadable {
                        message: "a flow that completes without changes needs an explanation here".to_string(),
                    },
                ));
            }
        }
    }
    if !faults.is_empty() {
        sort(&mut faults, Some(&def.place), &parsed.places);
        return Err(faults);
    }
    let tests = (flow_file.tests.iter())
        .map(|(name, test)| {
            let test = Test {
                kind: test.kind,
                reads: test.reads.iter().map(|b| BlockId(b.clone())).collect(),
                is: test.is.clone(),
                answer: test.question.as_ref().and_then(|question| def.answer(question)),
            };
            (TestName(name.clone()), test)
        })
        .collect();
    let outsiders = (flow_file.blocks.iter())
        .filter(|(_, b)| b.people || b.outside.is_some())
        .map(|(name, b)| {
            let outsiders = Outsiders {
                people: b.people,
                outside: b.outside.clone(),
                by_owner: b.changed_by == Some(ChangedBy::Owner),
                // How what a source writes of the block is read is said by the block's file, and by no list of sources
                // here (principle engine-knows-no-cell): a cell's questions and a line's messages each say both (design
                // document `data-and-context`, 30, 35). The owner's messages to a line are the one source a paused work
                // answers.
                interrupts: b.interrupts,
                put_in: b.put_in,
                words: b.outside.as_deref() == Some(CONVERSATION) && b.interrupts,
                content: b.outside.as_deref() == Some(HEAD),
                stops_acts: b.stops_acts == StopsActs::Every && b.outside.is_some(),
                stops_lot_check: b.stops_acts == StopsActs::LotCheck && b.outside.is_some(),
                holds_rounds: b.holds_rounds && b.outside.is_some(),
                entries: b.records_entries,
            };
            (BlockId(name.clone()), outsiders)
        })
        .collect();
    let defaults = (flow_file.blocks.iter())
        .filter_map(|(name, b)| Some((BlockId(name.clone()), b.default.clone()?)))
        .collect();
    let flow = Flow::new(cells, tests, outsiders)
        .map_err(|f| vec![fault(FLOW_FILE, "order", FaultKind::Flow(f))])?
        .with_defaults(defaults)
        .with_reach(
            specs
                .iter()
                .filter(|s| s.act.as_deref() == Some("reach"))
                .map(|s| s.id.clone()),
        )
        .with_line_inputs(parsed.own.lines.keys().map(|name| BlockId(name.clone())))
        .with_messages_only(message_tasks.into_values())
        .with_lines((specs.iter()).filter_map(|spec| Some((spec.id.clone(), spec.line.clone()?))))
        .with_completing(completing);
    if parsed.batch.is_some()
        || specs
            .iter()
            .any(|s| matches!(s.act.as_deref(), Some("gather" | "land")))
    {
        check_batch(parsed.root, parsed.batch.as_ref(), &flow, &specs)
            .map_err(|why| vec![fault(FLOW_FILE, "batch", FaultKind::Unreadable { message: why.into() })])?;
    }
    let reminders = def.reminders(&specs);
    Ok(Compiled {
        name: flow_file.name.clone(),
        flow,
        cells: specs,
        blocks: def.blocks(),
        tests: (flow_file.tests.iter())
            .map(|(name, test)| (TestName(name.clone()), test.says.clone()))
            .collect(),
        test_files: (flow_file.tests.keys())
            .map(|name| (TestName(name.clone()), parsed.places.file("tests", name)))
            .collect(),
        lines: (flow_file.lines.iter())
            .map(|(name, line)| {
                let line = Line {
                    file: parsed.places.file("lines", name),
                    reads_only: line.reads_only,
                    tests_only: line.tests_only,
                    follows_main: line.follows_main,
                    anew_at_limit: line.anew_at_limit,
                    levels_above: line.levels_above,
                    rules: line.rules.clone(),
                    entry_kinds: line.entry_kinds.clone(),
                };
                (name.clone(), line)
            })
            .collect(),
        tools: parsed.tools.clone(),
        progress_tools: has.progress_tools.clone(),
        groups: flow_file.groups.clone(),
        limits,
        waits: parsed.waits.clone(),
        card,
        root: parsed.root,
        batch: parsed.batch.clone(),
        named_waits: parsed.named_waits,
        holds_review_hours,
        merge_first,
        engine_asks_in: parsed.engine_asks_in.as_ref().map(|c| CellId(c.clone())),
        owner_only_questions: parsed.owner_only_questions.clone(),
        completion_hold_question: parsed.completion_hold_question.clone(),
        question_words: (flow_file.tests.iter())
            .filter(|(_, test)| test.kind == TestKind::Answered)
            .filter_map(|(name, test)| {
                let question = test.question.as_ref()?;
                let words = QuestionWords {
                    ask: question.ask.clone()?,
                    options: question.options.clone()?,
                };
                Some((TestName(name.clone()), words))
            })
            .collect(),
        every_agent: def.every_agent(),
        earlier_ids: (parsed.earlier_ids.iter())
            .map(|r| Renumbering {
                ids: (r.ids.iter())
                    .map(|(was, now)| (CellId(was.clone()), CellId(now.clone())))
                    .collect(),
                taken_out: r.taken_out.iter().map(|id| CellId(id.clone())).collect(),
            })
            .collect(),
        own: parsed.own.made.keys().cloned().collect(),
        files: source.files(),
        reminders,
    })
}

/// A cell's id read as its stage's initials and its number; none where it is not written so.
fn stage_and_number(id: &str) -> Option<(&str, u64)> {
    let digits = id.find(|c: char| c.is_ascii_digit())?;
    let (stage, number) = id.split_at(digits);
    if stage.is_empty() || !stage.chars().all(|c| c.is_ascii_uppercase()) {
        return None;
    }
    if !number.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    // default: `parse().ok()` gives none for a number too large for u64, and the callers then fault the id as no cell
    // id.
    number.parse().ok().map(|n| (stage, n))
}

/// The faults of the table of earlier ids, each within one renumbering: what is no cell's id, an id given twice, a
/// cell given its own id, one both moved and taken out, a cell taken out twice, and an id given that a cell of its
/// stage still had (decision `the-table-of-earlier-ids-is-a-list-of-renumberings`).
fn check_earlier_ids(table: &[RenumberingFile], faults: &mut Vec<Fault>) {
    for (i, r) in table.iter().enumerate() {
        let mut at =
            |field: String, what: FaultKind| faults.push(fault(FLOW_FILE, format!("earlier_ids[{i}].{field}"), what));
        let not_an_id = |id: &str| FaultKind::NotACellId { id: id.to_string() };
        // The highest number the renumbering moves or takes out in each stage.
        let mut highest: BTreeMap<&str, u64> = BTreeMap::new();
        for id in r.ids.keys().chain(&r.taken_out) {
            if let Some((stage, n)) = stage_and_number(id) {
                let high = highest.entry(stage).or_insert(n);
                *high = (*high).max(n);
            }
        }
        let leaves = |id: &str| r.ids.contains_key(id) || r.taken_out.iter().any(|t| t == id);
        let mut given: BTreeSet<&str> = BTreeSet::new();
        for (was, now) in &r.ids {
            let field = format!("ids.{was}");
            let what = if stage_and_number(was).is_none() {
                Some(not_an_id(was))
            } else if stage_and_number(now).is_none() {
                Some(not_an_id(now))
            } else if was == now {
                Some(FaultKind::IdToItself { id: was.clone() })
            } else if r.taken_out.contains(was) {
                Some(FaultKind::MovedAndTakenOut { id: was.clone() })
            } else if !given.insert(now) {
                Some(FaultKind::IdGivenTwice { id: now.clone() })
            } else {
                let held =
                    stage_and_number(now).is_some_and(|(stage, n)| highest.get(stage).is_some_and(|high| n <= *high));
                (held && !leaves(now)).then(|| FaultKind::IdStillHeld { id: now.clone() })
            };
            if let Some(what) = what {
                at(field, what);
            }
        }
        for (j, id) in r.taken_out.iter().enumerate() {
            let field = format!("taken_out[{j}]");
            if stage_and_number(id).is_none() {
                at(field, not_an_id(id));
            } else if r.taken_out[..j].contains(id) {
                at(field, FaultKind::Twice { name: id.clone() });
            }
        }
    }
}

/// The files read into their shapes, the lines, blocks and named tests gathered into the flow, with where each thing is
/// written.
struct Parsed {
    flow: FlowDef,
    /// The text of each cell's task written in a file of its own, by the cell's id.
    tasks: BTreeMap<String, String>,
    /// The tools its `flow.toml` names for every agent cell of it.
    tools: Vec<String>,
    cells: BTreeMap<String, CellFile>,
    places: Places,
    /// The names of the sets of rules a line may take, as [`crate::agents::RULES_FILE`] names them.
    rule_sets: BTreeSet<String>,
    /// The kinds of the design tree's entries a line may take whole, as [`crate::agents::TREE_FILE`] names them.
    known_kinds: BTreeSet<String>,
    /// What the engine says to the owner of why a work waits on them, as the file beside the flows says it; every
    /// text empty where there is none.
    waits: Waits,
    /// What is wrong with how the files make one definition, found as they are gathered: a thing defined twice, a
    /// datum of the engine's the flow names that is not there, and a file beside the flows that lacks the name that
    /// stands for each cell.
    faults: Vec<Fault>,
    /// What the item's card shows, as `flow.toml` names it.
    card: Vec<CardFileEntry>,
    /// The cell the engine asks in, as `flow.toml` names it.
    engine_asks_in: Option<String>,
    /// What every agent cell reads, as `flow.toml` names it.
    every_agent: EveryAgentFile,
    /// The data each cell has its own of that the flow's cells name.
    own: Own,
    /// The table of earlier ids, as `flow.toml` writes it.
    earlier_ids: Vec<RenumberingFile>,
    /// Whether an item of the flow stands at a root, as `flow.toml` says.
    root: Option<crate::Root>,
    batch: Option<crate::source::BatchRoles>,
    /// Whether a return of the flow may name questions its cell waits for, as `flow.toml` says.
    named_waits: bool,
    /// How many hours apart the items on hold are told, as `flow.toml` says.
    holds_review_hours: Option<i64>,
    /// The acts whose files beside the flows declare an ending, with the kind of ending each records.
    ending: BTreeMap<String, End>,
    /// The name of the question the engine asks of a change to the paths a project protects, as the file beside the
    /// flows writes it; none where the flow's files hold no such file.
    protected_question: Option<String>,
    /// The names of the questions the engine asks that the owner alone answers, as the file beside the flows says
    /// (`owner_only`); none where the flow's files hold no such file.
    owner_only_questions: Vec<String>,
    completion_hold_question: Option<AskCompletionHold>,
}

/// What `flow.toml` says of the flow as a whole beside its order, limits and groups: the engine's data it uses, the
/// tools of every agent cell, what the item's card shows, what every agent cell reads, the cell the engine asks in, the
/// table of earlier ids and whether its items stand at a root.
struct Whole {
    data: Vec<String>,
    tools: Vec<String>,
    card: Vec<CardFileEntry>,
    engine_asks_in: Option<String>,
    every_agent: EveryAgentFile,
    earlier_ids: Vec<RenumberingFile>,
    root: Option<crate::Root>,
    batch: Option<crate::source::BatchRoles>,
    named_waits: bool,
    holds_review_hours: Option<i64>,
}

/// The data each cell has its own of that the flow's cells name, each made from its file beside the flows
/// where a cell names it: by its name, whose own it is.
#[derive(Default)]
struct Own {
    /// Of each datum a cell has its own of, the cell's id.
    cells: BTreeMap<String, String>,
    lines: BTreeMap<String, String>,
    /// The data each file of `../data/of_a_cell/` made, by the name it writes, `{cell}` in it, each list in the order of
    /// the cells whose own they are.
    made: BTreeMap<String, Vec<String>>,
}

/// Where the things of a definition are written.
#[derive(Default)]
struct Places {
    /// The file of each line, block and named test, by the kind of thing it is (`lines`, `blocks`, `tests`) and the
    /// thing's name.
    files: BTreeMap<(&'static str, String), String>,
    /// The place in `data` of each datum of the engine's that the flow names.
    data: BTreeMap<String, usize>,
}

impl Places {
    /// The file a line, block or named test of this name is written in, by the kind of thing it is: its own, or
    /// `flow.toml` where it has none recorded.
    fn file(&self, table: &'static str, name: &str) -> String {
        // default: a name with no recorded file is placed in `flow.toml`, which only says where a fault is shown.
        (self.files.get(&(table, name.to_string()))).map_or_else(|| FLOW_FILE.to_string(), String::clone)
    }

    /// The file of the cell of this id.
    fn cell(&self, id: &str) -> String {
        format!("{CELLS_DIR}/{id}.toml")
    }

    /// The id of the cell whose file this is, where it may be a cell's.
    fn id<'f>(&self, file: &'f str) -> Option<&'f str> {
        file.strip_prefix(CELLS_DIR)?.strip_prefix('/')?.strip_suffix(".toml")
    }

    /// A fault at this field of the thing of this kind and name, the field empty where the whole thing is at fault:
    /// in the file of its own where it has one, else in `flow.toml`, under the kind's table.
    fn fault(&self, table: &'static str, name: &str, field: &str, what: FaultKind) -> Fault {
        match self.files.get(&(table, name.to_string())) {
            Some(file) => fault(file, field, what),
            None if field.is_empty() => fault(FLOW_FILE, format!("{table}.{name}"), what),
            None => fault(FLOW_FILE, format!("{table}.{name}.{field}"), what),
        }
    }

    /// A fault of who writes or reads the block of this name. Of a datum of the engine's that the flow names, it is
    /// where the flow names it: the datum is every flow's, and how it is used is this flow's. Of another, it is on the
    /// block.
    fn use_fault(&self, name: &str, what: FaultKind) -> Fault {
        match self.data.get(name) {
            Some(i) => fault(FLOW_FILE, format!("data[{i}]"), what),
            None => self.fault("blocks", name, "", what),
        }
    }
}

/// Reads each file into its shape, or gives the faults of every file that does not fit.
fn parse(source: &Source) -> Result<Parsed, Vec<Fault>> {
    let mut faults = Vec::new();
    let mut places = Places::default();
    let mut cells = BTreeMap::new();
    for (id, text) in &source.cells {
        if let Some(cell) = shape::<CellFile>(&places.cell(id), text, &mut faults) {
            cells.insert(id.clone(), cell);
        }
    }
    let tasks = task_files(source, &cells, &places, &mut faults);
    let flow = shape::<FlowFile>(FLOW_FILE, &source.flow, &mut faults);
    let files = Files::parse(&source.files, &mut faults);
    let parsed = flow.map(|flow| {
        let whole = Whole {
            data: flow.data.clone(),
            tools: flow.tools.clone(),
            card: flow.card.clone(),
            engine_asks_in: flow.engine_asks_in.clone(),
            every_agent: flow.every_agent.clone(),
            earlier_ids: flow.earlier_ids.clone(),
            root: flow.root,
            batch: flow.batch.clone(),
            named_waits: flow.named_waits,
            holds_review_hours: flow.holds_review_hours,
        };
        (whole, FlowDef::from(flow), files)
    });
    match parsed {
        Some((whole, mut flow, files)) if faults.is_empty() => {
            let rule_sets = files.gather(&mut flow, &whole.data, &mut places, &mut faults);
            let own = files.own(&cells, &mut flow, &mut places);
            let known_kinds = (files.tree.iter())
                .flat_map(|tree| tree.format.kinds.iter().map(|kind| kind.kind.clone()))
                .collect();
            Ok(Parsed {
                flow,
                tools: whole.tools,
                cells,
                tasks,
                places,
                rule_sets,
                known_kinds,
                // default: a flow with no waits file has no waits, and an absent optional file is a legal empty value.
                waits: files.waits.unwrap_or_default(),
                faults,
                card: whole.card,
                engine_asks_in: whole.engine_asks_in,
                every_agent: whole.every_agent,
                own,
                earlier_ids: whole.earlier_ids,
                root: whole.root,
                batch: whole.batch,
                named_waits: whole.named_waits,
                holds_review_hours: whole.holds_review_hours,
                ending: files.ending,
                protected_question: files.asks.as_ref().map(|asks| asks.protected.name.clone()),
                completion_hold_question: files.asks.as_ref().and_then(|asks| asks.completion_hold.clone()),
                owner_only_questions: (files.asks.iter())
                    .flat_map(|asks| {
                        std::iter::once((&asks.hold.name, asks.hold.owner_only))
                            .chain(asks.completion_hold.iter().map(|ask| (&ask.name, ask.owner_only)))
                            .chain(asks.texts.iter().map(|ask| (&ask.name, ask.owner_only)))
                    })
                    .filter(|(_, owner_only)| *owner_only)
                    .map(|(name, _)| name.clone())
                    .collect(),
            })
        }
        parsed => {
            let place = (parsed.as_ref()).map(|(_, flow, _)| first_places(&flow.order, &source.cells));
            sort(&mut faults, place.as_ref(), &places);
            Err(faults)
        }
    }
}

/// The text of each cell's task that is written in a file of its own, by the cell's id, read from the flow's files. A
/// fault is a path that leaves the flow's directory, a file the flow does not have, and one that holds no words, each on
/// the cell's `task.file`.
fn task_files(
    source: &Source,
    cells: &BTreeMap<String, CellFile>,
    places: &Places,
    faults: &mut Vec<Fault>,
) -> BTreeMap<String, String> {
    use std::path::{Component, Path};
    let mut tasks = BTreeMap::new();
    for (id, cell) in cells {
        let Some(file) = cell.task.as_ref().and_then(Task::file) else {
            continue;
        };
        let inside = Path::new(file)
            .components()
            .all(|c| matches!(c, Component::Normal(_) | Component::CurDir));
        let path: Vec<&str> = file.split('/').filter(|p| !p.is_empty() && *p != ".").collect();
        let named = file.to_string();
        let what = match source.files.get(&path.join("/")) {
            _ if !inside => FaultKind::TaskFileOutside { file: named },
            None => FaultKind::NoTaskFile { file: named },
            Some(text) if text.trim().is_empty() => FaultKind::TaskFileEmpty { file: named },
            Some(text) => {
                tasks.insert(id.clone(), text.clone());
                continue;
            }
        };
        faults.push(fault(&places.cell(id), "task.file", what));
    }
    tasks
}

/// What stands for the id of a cell, in small letters, in the name of a datum each cell has its own of.
const CELL: &str = "{cell}";

/// The text of a file read into its shape, or none, with the fault that it cannot be read.
fn shape<T: DeserializeOwned>(file: &str, text: &str, faults: &mut Vec<Fault>) -> Option<T> {
    strict_shape(file, crate::strict::text(text), faults)
}

/// What the one reader gave of a file, as faults of that file: a fault for each unknown key, on the key's path, and one
/// for why it does not fit its shape; the value where it fits, whatever unknown keys it has.
fn strict_shape<T>(file: &str, read: crate::strict::Strict<T>, faults: &mut Vec<Fault>) -> Option<T> {
    for unknown in &read.unknown {
        faults.push(Fault {
            file: file.to_string(),
            field: unknown.path.clone(),
            what: FaultKind::Unreadable {
                message: unknown.said(),
            },
        });
    }
    if let Some(error) = read.error {
        faults.push(unreadable(file.to_string(), error));
    }
    read.value
}

/// The file of a datum each cell has its own of, read into its shape: the name it writes, which a fault
/// says is missing where it is, holding `placeholder`, beside what any datum's file writes.
fn own_datum(
    path: &str,
    text: &str,
    placeholder: &str,
    faults: &mut Vec<Fault>,
) -> Option<(String, String, BlockFile)> {
    let mut table: toml::Table = shape(path, text, faults)?;
    let Some(toml::Value::String(name)) = table.remove("name") else {
        let what = FaultKind::MissingPlaceholder {
            placeholder: placeholder.to_string(),
        };
        faults.push(fault(path, "name", what));
        return None;
    };
    strict_shape(path, crate::strict::table::<BlockFile>(table), faults).map(|file| (path.to_string(), name, file))
}

/// What stands for whose own a datum is in its name, `placeholder`, as this name of the datum fills it: what lies
/// between the name's text before and after the placeholder; none where the name is not made so.
fn whose<'n>(written: &str, placeholder: &str, name: &'n str) -> Option<&'n str> {
    let (before, after) = written.split_once(placeholder)?;
    let middle = name.strip_prefix(before)?.strip_suffix(after)?;
    (!middle.is_empty()).then_some(middle)
}

/// The file of a datum each cell has its own of, as a datum's, what stands for whose own it is filled in
/// its words.
fn own_block(file: &BlockFile, placeholder: &str, small: &str) -> BlockDef {
    let fill = |text: &String| text.replace(placeholder, small);
    let mut block = file.clone();
    block.what = block.what.as_ref().map(fill);
    block.words = block.words.as_ref().map(fill);
    block.words_if_marked = block.words_if_marked.as_ref().map(fill);
    block.writes = Texts(
        (block.writes.0.iter())
            .map(|(name, text)| (name.clone(), fill(text)))
            .collect(),
    );
    BlockDef::from(block)
}

impl From<FlowFile> for FlowDef {
    fn from(flow: FlowFile) -> Self {
        FlowDef {
            name: flow.name,
            order: flow.order,
            limits: flow.limits,
            lines: BTreeMap::new(),
            blocks: BTreeMap::new(),
            tests: BTreeMap::new(),
            groups: flow.groups,
            engine_asks_in: flow.engine_asks_in,
            earlier_ids: flow.earlier_ids,
            merge_first: flow.merge_first,
        }
    }
}

/// The act whose file beside the flows this is ([`act_file`]); none where it is no act's file.
fn acted_by(path: &str) -> Option<&str> {
    let dir = format!("../{}/{}/", crate::agents::AGENTS_DIR, crate::agents::ACTS_DIR);
    let act = path.strip_prefix(dir.as_str())?.strip_suffix(".toml")?;
    (act_file(act) == path).then_some(act)
}

/// The act's `ends_work` declares the usual ending with `true` or completion without changes with `"completed"`.
/// `false` or an absent key declares no ending. Any other value is a fault.
fn ends_work(path: &str, text: &str, faults: &mut Vec<Fault>) -> Option<End> {
    let table = shape::<toml::Table>(path, text, faults)?;
    match table.get(ENDS_WORK) {
        None | Some(toml::Value::Boolean(false)) => None,
        Some(toml::Value::Boolean(true)) => Some(End::Merged),
        Some(toml::Value::String(kind)) if kind == "completed" => Some(End::Completed),
        Some(other) => {
            let message = format!("`{ENDS_WORK}` takes true, false, or \"completed\", and is {other}");
            faults.push(fault(path, ENDS_WORK, FaultKind::Unreadable { message }));
            None
        }
    }
}

/// The key of an act's file that says whether a cell the act carries out ends its work.
const ENDS_WORK: &str = "ends_work";

/// The name of the thing a file defines: its file's name without `.toml`.
fn stem(path: &str) -> &str {
    // default: a path with no slash is its own file name.
    let name = path.rsplit_once('/').map_or(path, |(_, name)| name);
    // default: a name with no `.toml` suffix is its own stem.
    name.strip_suffix(".toml").unwrap_or(name)
}

/// Faults of the shared waits file, checked even when the files needed for the system prompt cannot be read.
pub fn waits_faults(source: &Source) -> Vec<Fault> {
    let mut faults = Vec::new();
    let _words = read_waits(&source.files, &mut faults);
    faults
}

/// Reads the shared waits file into its shape, where the source holds it. The driver refuses to run a flow whose
/// entire waits file is absent.
fn read_waits(files: &BTreeMap<String, String>, faults: &mut Vec<Fault>) -> Option<Waits> {
    let file = waits_file();
    shape(&file, files.get(&file)?, faults)
}

/// The files of a flow but `flow.toml` and its cells', and those beside the flows it may use, each read into its
/// shape, with its path, in the order of the paths.
#[derive(Default)]
struct Files {
    lines: Vec<(String, LineFile)>,
    blocks: Vec<(String, BlockFile)>,
    tests: Vec<(String, TestFile)>,
    data: Vec<(String, BlockFile)>,
    /// The data each cell has its own of, by their files, each with the name it writes, which holds `{cell}`.
    cell_data: Vec<(String, String, BlockFile)>,
    line_data: Vec<(String, String, BlockFile)>,
    rule_sets: Option<BTreeMap<String, RuleSetFile>>,
    /// The design tree's rules as the engine carries them, which name the kinds of the tree's entries.
    tree: Option<Tree>,
    waits: Option<Waits>,
    /// What the engine itself asks the owner, whose question of a protected change has a name of its own.
    asks: Option<Asks>,
    /// The acts whose files say that a cell they carry out ends its work, each by its name.
    ending: BTreeMap<String, End>,
}

impl Files {
    /// Reads each file into its shape, by where it is; a file in no place a flow is made of is left out.
    fn parse(files: &BTreeMap<String, String>, faults: &mut Vec<Fault>) -> Self {
        let mut read = Files::default();
        let under = |path: &str, dir: &str| path.strip_prefix(dir).is_some_and(|rest| rest.starts_with('/'));
        let rules = rules_file();
        for (path, text) in files {
            let path = path.clone();
            if under(&path, LINES_DIR) {
                read.lines.extend(shape(&path, text, faults).map(|f| (path, f)));
            } else if under(&path, BLOCKS_DIR) {
                read.blocks.extend(shape(&path, text, faults).map(|f| (path, f)));
            } else if under(&path, TESTS_DIR) {
                read.tests.extend(shape(&path, text, faults).map(|f| (path, f)));
            } else if under(&path, &format!("{DATA_DIR}/{OF_A_CELL}")) {
                read.cell_data.extend(own_datum(&path, text, CELL, faults));
            } else if under(&path, &format!("{DATA_DIR}/of_a_line")) {
                read.line_data.extend(own_datum(&path, text, LINE, faults));
            } else if under(&path, DATA_DIR) {
                read.data.extend(shape(&path, text, faults).map(|f| (path, f)));
            } else if path == rules {
                read.rule_sets = shape(&path, text, faults);
            } else if path == tree_file() {
                read.tree = shape(&path, text, faults);
            } else if path == asks_file() {
                read.asks = shape(&path, text, faults);
            } else if let Some(act) = acted_by(&path)
                && let Some(kind) = ends_work(&path, text, faults)
            {
                read.ending.insert(act.to_string(), kind);
            }
        }
        read.waits = read_waits(files, faults);
        read
    }

    /// Gathers the lines, blocks and named tests into the flow, each by the name of its file, with the data of the
    /// engine's the flow names among `data`; and gives the names of the sets of rules a line may take. A fault is each
    /// second file of one name, on it, naming the first; a datum the flow names that `../data/` does not define, or
    /// that the flow defines as well; and a datum each cell has its own of whose name does not hold `{cell}`, or is
    /// the name of another.
    fn gather(
        &self,
        flow: &mut FlowDef,
        data: &[String],
        places: &mut Places,
        faults: &mut Vec<Fault>,
    ) -> BTreeSet<String> {
        fn put<T: Clone>(
            things: &mut BTreeMap<String, T>,
            table: &'static str,
            files: &[(String, T)],
            places: &mut Places,
            faults: &mut Vec<Fault>,
        ) {
            for (path, file) in files {
                let name = stem(path).to_string();
                match places.files.get(&(table, name.clone())) {
                    Some(first) => {
                        let also = first.clone();
                        faults.push(fault(path, "", FaultKind::DefinedTwice { name, also }));
                    }
                    None => {
                        things.insert(name.clone(), file.clone());
                        places.files.insert((table, name), path.clone());
                    }
                }
            }
        }
        put(&mut flow.lines, "lines", &self.lines, places, faults);
        let blocks: Vec<(String, BlockDef)> = (self.blocks.iter())
            .map(|(path, block)| (path.clone(), BlockDef::from(block.clone())))
            .collect();
        put(&mut flow.blocks, "blocks", &blocks, places, faults);
        put(&mut flow.tests, "tests", &self.tests, places, faults);

        // What is beside the flows is defined once for every flow: a second file of one name is a fault of each flow.
        let twice = |name: &str, path: &str, first: &str| {
            let what = FaultKind::DefinedTwice {
                name: name.to_string(),
                also: first.to_string(),
            };
            fault(path, "", what)
        };
        let mut defined: BTreeMap<&str, &(String, BlockFile)> = BTreeMap::new();
        for file @ (path, _) in &self.data {
            match defined.entry(stem(path)) {
                Entry::Occupied(first) => faults.push(twice(stem(path), path, &first.get().0)),
                Entry::Vacant(entry) => {
                    entry.insert(file);
                }
            }
        }
        // A datum each cell has its own of is named by the name its file writes, which holds what stands
        // for whose own it is.
        let mut own: BTreeMap<&str, &str> = BTreeMap::new();
        for (path, name, placeholder) in self
            .cell_data
            .iter()
            .map(|(p, n, _)| (p, n, CELL))
            .chain(self.line_data.iter().map(|(p, n, _)| (p, n, LINE)))
        {
            if !name.contains(placeholder) {
                let what = FaultKind::MissingPlaceholder {
                    placeholder: placeholder.to_string(),
                };
                faults.push(fault(path, "name", what));
            } else if let Some(first) = own.get(name.as_str()) {
                let mut refused = twice(name, path, first);
                refused.field = "name".to_string();
                faults.push(refused);
            } else {
                own.insert(name, path);
            }
        }
        for (i, name) in data.iter().enumerate() {
            let what = if data[..i].contains(name) {
                FaultKind::Twice { name: name.clone() }
            } else if let Some(own) = places.files.get(&("blocks", name.clone())) {
                FaultKind::DefinedTwice {
                    name: name.clone(),
                    also: own.clone(),
                }
            } else if let Some((path, block)) = defined.get(name.as_str()) {
                flow.blocks.insert(name.clone(), BlockDef::from(block.clone()));
                places.files.insert(("blocks", name.clone()), path.clone());
                places.data.insert(name.clone(), i);
                continue;
            } else {
                FaultKind::NoSuchData { name: name.clone() }
            };
            faults.push(fault(FLOW_FILE, format!("data[{i}]"), what));
        }
        (self.rule_sets.iter()).flat_map(|sets| sets.keys().cloned()).collect()
    }

    /// Makes each datum each cell has its own of that a cell of the order names among what it watches, reads or writes,
    /// or as a key of its condition or its preconditions, and that the flow does not define otherwise: a name a file of
    /// `../data/of_a_cell/` makes of the id of a cell of the order, in small letters.
    /// Each is declared in the file that makes it.
    fn own(&self, cells: &BTreeMap<String, CellFile>, flow: &mut FlowDef, places: &mut Places) -> Own {
        let mut own = Own::default();
        let order = flow.order.clone();
        let named = (order.iter().filter_map(|id| cells.get(id))).flat_map(|file| {
            let keys = keys_of(file).map(|(key, _)| key).filter(|key| *key != WHEN_TEST);
            let listed = file.watches.iter().chain(&file.reads).chain(&file.outputs);
            listed.map(String::as_str).chain(keys)
        });
        for name in named {
            let name = &name.to_string();
            if flow.blocks.contains_key(name) {
                continue;
            }
            if let Some((path, block, line)) = self.line_data.iter().find_map(|(path, written, file)| {
                let line = whose(written, LINE, name)?;
                flow.lines
                    .contains_key(line)
                    .then(|| (path, own_block(file, LINE, line), line.to_string()))
            }) {
                flow.blocks.insert(name.clone(), block);
                places.files.insert(("blocks", name.clone()), path.clone());
                own.lines.insert(name.clone(), line);
                continue;
            }
            let of_a_cell = (self.cell_data.iter()).find_map(|(path, written, file)| {
                let small = whose(written, CELL, name)?;
                let id = order.iter().find(|id| id.to_lowercase() == small)?;
                Some((path, written, own_block(file, CELL, small), id))
            });
            if let Some((path, written, block, id)) = of_a_cell {
                flow.blocks.insert(name.clone(), block);
                places.files.insert(("blocks", name.clone()), path.clone());
                own.cells.insert(name.clone(), id.clone());
                own.made.entry(written.clone()).or_default().push(name.clone());
                continue;
            }
        }
        // Each in the order of the cells whose own it is.
        for made in own.made.values_mut() {
            made.sort_by_key(|name| order.iter().position(|id| own.cells.get(name) == Some(id)));
        }
        // The names of the files of data each cell has its own of, which `{each}_` stands for in what every agent cell
        // takes, though no cell names a datum of one.
        for (_, written, _) in &self.cell_data {
            own.made.entry(written.clone()).or_default();
        }
        own
    }
}

fn unreadable(file: String, error: String) -> Fault {
    Fault {
        file,
        field: String::new(),
        what: FaultKind::Unreadable { message: error },
    }
}

fn fault(file: &str, field: impl Into<String>, what: FaultKind) -> Fault {
    Fault {
        file: file.to_string(),
        field: field.into(),
        what,
    }
}

/// The keys of a cell's `when` and `requires`, in that order, each with its value.
fn keys_of(file: &CellFile) -> impl Iterator<Item = (&str, &str)> {
    (file.when.iter().chain(&file.requires)).flat_map(|keys| keys.0.iter().map(|(k, v)| (k.as_str(), v.as_str())))
}

/// A cell's `when` and `requires` as the file writes them, `key = "value"`, joined by commas; none where it has none.
fn written(file: &CellFile) -> String {
    let keys: Vec<String> = keys_of(file).map(|(k, v)| format!("{k} = \"{v}\"")).collect();
    if keys.is_empty() {
        "no condition".to_string()
    } else {
        keys.join(", ")
    }
}

/// The limit as a count, or why it is none.
fn count(value: i64) -> Result<u32, FaultKind> {
    match u32::try_from(value) {
        Ok(count) if count > 0 => Ok(count),
        _ => Err(FaultKind::LimitOutOfRange { value }),
    }
}

/// Where each cell first stands in the order, for the cells that have a file.
fn first_places<'a, T>(order: &'a [String], cells: &BTreeMap<String, T>) -> BTreeMap<&'a str, usize> {
    let mut place = BTreeMap::new();
    for (i, id) in order.iter().enumerate() {
        if cells.contains_key(id) {
            place.entry(id.as_str()).or_insert(i);
        }
    }
    place
}

/// Puts the faults in the order of their files, keeping the order they were found in within a file: `flow.toml`, then
/// the cells in the order of the walk, then any other by its path.
fn sort(faults: &mut [Fault], place: Option<&BTreeMap<&str, usize>>, places: &Places) {
    faults.sort_by_cached_key(|f| {
        if f.file == FLOW_FILE {
            return (0, 0, String::new());
        }
        let id = places.id(&f.file);
        match place.zip(id).and_then(|(p, id)| p.get(id)) {
            Some(&i) => (1, i, String::new()),
            None => (2, 0, f.file.clone()),
        }
    });
}

/// The faults of a list of names: each name given twice is one, and each other name that `check` refuses.
fn check_list(
    names: &[String],
    list: &str,
    mut check: impl FnMut(&str) -> Option<FaultKind>,
) -> Vec<(String, FaultKind)> {
    let mut faults = Vec::new();
    for (i, name) in names.iter().enumerate() {
        let what = if names[..i].contains(name) {
            Some(FaultKind::Twice { name: name.clone() })
        } else {
            check(name)
        };
        faults.extend(what.map(|what| (format!("{list}[{i}]"), what)));
    }
    faults
}

/// The cells of the order that write and read one block, each list in the order of the walk, and the tests that read
/// it and that a cell of the order uses, by name.
#[derive(Default)]
struct Uses<'a> {
    writers: Vec<(usize, &'a str)>,
    readers: Vec<&'a str>,
    conditions: Vec<&'a str>,
    tests: Vec<&'a str>,
}

/// Why a block a cell's condition or precondition reads is not decided before the cell.
enum NotBefore<'a> {
    /// The cell itself writes it.
    OwnOutput,
    /// This cell, after the cell in the order, writes it.
    After(&'a str),
    /// Nothing before the cell writes it: only cells after it do.
    Later,
}

/// The parsed files, with what the checks look up in them.
struct Definition<'a> {
    flow: &'a FlowDef,
    /// The text of each cell's task written in a file of its own, by the cell's id.
    tasks: &'a BTreeMap<String, String>,
    /// The tools the flow names for every agent cell of it.
    tools: &'a [String],
    cells: &'a BTreeMap<String, CellFile>,
    places: &'a Places,
    rule_sets: &'a BTreeSet<String>,
    known_kinds: &'a BTreeSet<String>,
    /// Where each cell of the order that has a file first stands.
    place: BTreeMap<&'a str, usize>,
    /// Who of the order writes and reads each block that is declared.
    uses: BTreeMap<&'a str, Uses<'a>>,
    /// The tests a cell of the order uses, as its condition or a precondition.
    used: BTreeSet<&'a str>,
    /// What every agent cell reads, as `flow.toml` writes it.
    every: &'a EveryAgentFile,
    /// What every agent cell reads, each name with the data it stands for, in the order written.
    every_reads: Vec<Named>,
    /// The data each cell has its own of that the flow's cells name.
    own: &'a Own,
    /// What the item's card shows, as `flow.toml` names it.
    card: &'a [CardFileEntry],
    /// The cell the engine asks in, as `flow.toml` names it.
    engine_asks_in: Option<&'a str>,
    /// The acts whose files say that a cell they carry out ends its work.
    ending: &'a BTreeMap<String, End>,
    /// The name of the question the engine asks of a change to the paths a project protects, where the flow's files
    /// say it.
    protected_question: Option<&'a str>,
}

/// What stands in the name every agent cell reads for each cell that has its own of a datum, the rest of the
/// name being that datum's file's name with `{cell}` in its place.
const EACH: &str = "{each}";

/// A name of what every agent cell reads, as written, with the data it stands for: the datum it names, or of
/// a name holding `{each}`, the datum of each cell that has its own of it, in the order of the walk.
struct Named {
    written: String,
    blocks: Vec<String>,
}

impl<'a> Definition<'a> {
    fn new(parsed: &'a Parsed) -> Self {
        let (flow, cells) = (&parsed.flow, &parsed.cells);
        let named = |names: &[String]| -> Vec<Named> {
            (names.iter())
                .map(|written| {
                    let blocks = match written.contains(EACH) {
                        // default: an `{each}` name that no data file makes has no blocks, and `check_every_agent`
                        // faults it as `NoSuchData`.
                        true => (parsed.own.made.get(&written.replace(EACH, CELL)).cloned()).unwrap_or_default(),
                        false => vec![written.clone()],
                    };
                    Named {
                        written: written.clone(),
                        blocks,
                    }
                })
                .collect()
        };
        let mut def = Self {
            flow,
            tasks: &parsed.tasks,
            tools: &parsed.tools,
            cells,
            places: &parsed.places,
            rule_sets: &parsed.rule_sets,
            known_kinds: &parsed.known_kinds,
            place: first_places(&flow.order, cells),
            uses: BTreeMap::new(),
            used: BTreeSet::new(),
            every: &parsed.every_agent,
            every_reads: named(&parsed.every_agent.reads),
            own: &parsed.own,
            card: &parsed.card,
            engine_asks_in: parsed.engine_asks_in.as_deref(),
            ending: &parsed.ending,
            protected_question: parsed.protected_question.as_deref(),
        };
        let mut uses: BTreeMap<&'a str, Uses<'a>> = flow.blocks.keys().map(|b| (b.as_str(), Uses::default())).collect();
        for (place, id, file) in def.ordered() {
            for block in &file.outputs {
                if let Some(u) = uses.get_mut(block.as_str())
                    && !u.writers.contains(&(place, id))
                {
                    u.writers.push((place, id));
                }
            }
            let takes = def.watching(file);
            let named = (takes.runs_on.iter().map(BlockId::as_str)).chain(takes.given.iter().map(|g| g.block.as_str()));
            // The act of a cell reads the block the cell names the work's merge by.
            for block in named.chain(file.named_by.as_deref()) {
                if let Some(u) = uses.get_mut(block)
                    && !u.readers.contains(&id)
                {
                    u.readers.push(id);
                }
            }
            for (block, _) in keys_of(file).filter(|(k, _)| *k != WHEN_TEST) {
                if let Some(u) = uses.get_mut(block)
                    && !u.conditions.contains(&id)
                {
                    u.conditions.push(id);
                }
            }
        }
        let used: BTreeSet<&'a str> = (def.ordered())
            .flat_map(|(_, _, file)| keys_of(file).filter(|(k, _)| *k == WHEN_TEST).map(|(_, test)| test))
            .collect();
        for (test, declared) in flow.tests.iter().filter(|(t, _)| used.contains(t.as_str())) {
            for block in &declared.reads {
                if let Some(u) = uses.get_mut(block.as_str())
                    && !u.tests.contains(&test.as_str())
                {
                    u.tests.push(test);
                }
            }
        }
        def.uses = uses;
        def.used = used;
        def
    }

    /// The cells of the order that have a file, each once, at its first place.
    fn ordered(&self) -> impl Iterator<Item = (usize, &'a str, &'a CellFile)> {
        self.flow.order.iter().enumerate().filter_map(|(i, id)| {
            let file = self.cells.get(id)?;
            (self.place.get(id.as_str()) == Some(&i)).then_some((i, id.as_str(), file))
        })
    }

    /// The blocks each agent cell writes that it is not given, as it neither reads nor watches them (nor is given them
    /// by what every agent cell reads), but the verdicts it hands in: a verdict is judged anew each round, and has
    /// nothing in it to bring up to date (design document `data-and-context`, 37). `specs` are the cells' specs in the
    /// order of [`Definition::ordered`].
    fn reminders(&self, specs: &[CellSpec]) -> Vec<Reminder> {
        let mut reminders = Vec::new();
        for ((_, id, file), spec) in self.ordered().zip(specs) {
            if file.kind != Kind::Agent {
                continue;
            }
            let verdicts = self.verdicts_handed_in(file);
            for (i, block) in file.outputs.iter().enumerate() {
                let verdict = verdicts.iter().any(|(at, ..)| *at == i);
                if verdict || spec.given.iter().any(|g| g.block.as_str() == block) {
                    continue;
                }
                reminders.push(Reminder {
                    file: self.places.cell(id),
                    field: format!("outputs[{i}]"),
                    cell: CellId(id.to_string()),
                    block: BlockId(block.clone()),
                });
            }
        }
        reminders
    }

    /// Whether a cell of the order, a person or the outside writes the block.
    fn written(&self, block: &str) -> bool {
        let declared = &self.flow.blocks[block];
        declared.people || declared.outside.is_some() || !self.uses[block].writers.is_empty()
    }

    /// Whether a cell of the order, a condition, a named test or the owner's page reads the block, or the engine does: a
    /// block a source outside the work writes and that holds back the work's rounds (`holds_rounds`) is read by the
    /// walk of the work, before each round.
    fn read(&self, block: &str) -> bool {
        let uses = &self.uses[block];
        let declared = &self.flow.blocks[block];
        declared.shown
            || (declared.holds_rounds && declared.outside.is_some())
            || !uses.readers.is_empty()
            || !uses.conditions.is_empty()
            || !uses.tests.is_empty()
    }

    /// The faults of the declared blocks: values that make no choice, a source the engine does not have, a block with
    /// no writer, and one with no reader.
    fn check_blocks(&self, has: &Has, faults: &mut Vec<Fault>) {
        let has_tree = (self.flow.blocks.values()).any(|b| b.outside.as_deref() == Some(TREE));
        for (name, block) in &self.flow.blocks {
            let at = |field: &str, what| self.places.fault("blocks", name, field, what);
            if let Some(values) = &block.values {
                if values.is_empty() {
                    faults.push(at("values", FaultKind::ValuesEmpty));
                }
                for (field, what) in check_list(values, "values", |_| None) {
                    faults.push(at(&field, what));
                }
            }
            if let Some(default) = &block.default {
                match &block.values {
                    None => faults.push(at("default", FaultKind::DefaultNotAChoice { block: name.clone() })),
                    Some(values) if !values.contains(default) => {
                        let what = FaultKind::DefaultNotAValue {
                            block: name.clone(),
                            default: default.clone(),
                        };
                        faults.push(at("default", what));
                    }
                    Some(_) => {}
                }
            }
            // What a return that writes the choice with a value may hold beside it: a value of the choice, and blocks
            // a cell that writes the choice may write.
            let writers = &self.uses[name.as_str()].writers;
            let may_write =
                |output: &str| (writers.iter()).any(|(_, id)| self.cells[*id].outputs.iter().any(|o| o == output));
            for (value, outputs) in &block.with_nothing_but {
                let field = format!("with_nothing_but.{value}");
                if !block.values.as_ref().is_some_and(|values| values.contains(value)) {
                    let what = FaultKind::NothingButNotAValue {
                        block: name.clone(),
                        value: value.clone(),
                    };
                    faults.push(at(&field, what));
                }
                for (j, output) in outputs.iter().enumerate() {
                    if !may_write(output) {
                        let what = FaultKind::NothingButNotAnOutput {
                            block: name.clone(),
                            value: value.clone(),
                            output: output.clone(),
                        };
                        faults.push(at(&format!("{field}[{j}]"), what));
                    }
                }
            }
            if name == WHEN_TEST {
                faults.push(at("", FaultKind::BlockNamedTest));
            }
            if block.changed_by.is_some() && block.outside.is_none() {
                faults.push(at(
                    "changed_by",
                    FaultKind::ChangedByWithoutSource { block: name.clone() },
                ));
            }
            for (key, said) in [
                ("records_entries", block.records_entries),
                ("verifies_dispositions", block.verifies_dispositions),
                ("interrupts", block.interrupts),
                ("put_in", block.put_in),
                ("names_item", block.names_item),
                ("stops_acts", block.stops_acts != StopsActs::None),
                ("holds_rounds", block.holds_rounds),
            ] {
                if said && block.outside.is_none() {
                    let what = FaultKind::KeyWithoutSource {
                        block: name.clone(),
                        key: key.to_string(),
                    };
                    faults.push(at(key, what));
                }
            }
            if block.holds_rounds && block.default.is_none() {
                let what = FaultKind::HoldsRoundsWithoutDefault { block: name.clone() };
                faults.push(at("holds_rounds", what));
            }
            if block.verifies_dispositions && !block.records_entries {
                faults.push(at(
                    "verifies_dispositions",
                    FaultKind::NotARecord { block: name.clone() },
                ));
            }
            // A version names its item in the place of the text its source writes it in, so a text must hold it.
            let holds_item =
                |text: &String| crate::agents::pieces(text).contains(&crate::agents::Piece::Place(ITEM_PLACE));
            if block.names_item && !block.writes.0.iter().any(|(_, text)| holds_item(text)) {
                let what = FaultKind::MissingPlaceholder {
                    placeholder: format!("{{{ITEM_PLACE}}}"),
                };
                faults.push(at("writes", what));
            }
            let by_agent = (self.uses[name.as_str()].writers.iter())
                .any(|&(_, writer)| self.cells.get(writer).is_some_and(|file| file.kind == Kind::Agent));
            if block.most_lines.is_some() && (block.values.is_some() || block.shape.is_some() || !by_agent) {
                faults.push(at("most_lines", FaultKind::LinesNotChecked { block: name.clone() }));
            }
            for (key, words, takes) in block.page.words() {
                let field = format!("page.{key}");
                if words.trim().is_empty() {
                    faults.push(at(&field, FaultKind::PageWordsEmpty { block: name.clone() }));
                }
                for piece in crate::agents::pieces(words) {
                    if let crate::agents::Piece::Place(place) = piece
                        && !takes.contains(&place)
                    {
                        let what = FaultKind::PageWordsPlace {
                            block: name.clone(),
                            place: place.to_string(),
                        };
                        faults.push(at(&field, what));
                    }
                }
            }
            if block.page.written.is_some() && self.uses[name.as_str()].writers.is_empty() {
                faults.push(at("page.written", FaultKind::WrittenByNoCell { block: name.clone() }));
            }
            if block.names_tree_entries && !has_tree {
                let what = FaultKind::EntriesWithoutTree { block: name.clone() };
                faults.push(at("names_tree_entries", what));
            }
            if let Some(source) = &block.outside
                && source != PROJECT_NOTICE
                && !has.sources.contains(source)
            {
                let what = FaultKind::UnknownSource {
                    block: name.clone(),
                    source: source.clone(),
                };
                // Who writes a block from outside the cells is said by `from`.
                faults.push(at("from", what));
            }
            // The values the engine writes into a block of the source: a choice that offers each.
            if let Some(source) = &block.outside {
                // default: a block with no `values` offers none, which is a legal block.
                let offered = block.values.as_deref().unwrap_or_default();
                let values: Vec<String> = (has.values.get(source).into_iter().flatten())
                    .filter(|value| !offered.contains(value))
                    .cloned()
                    .collect();
                if !values.is_empty() {
                    let what = FaultKind::MissingValue {
                        block: name.clone(),
                        source: source.clone(),
                        values,
                    };
                    faults.push(at("values", what));
                }
            }
            // The texts the engine fills for a block of the source: every one the block gives, where a cell writes it
            // for those the engine fills only then.
            if let Some(source) = &block.outside {
                let written = !self.uses[name.as_str()].writers.is_empty();
                let notice = ["active".to_string(), "inactive".to_string()];
                let notice = (source == PROJECT_NOTICE).then_some(notice.iter());
                let always = has
                    .texts
                    .get(source)
                    .into_iter()
                    .flatten()
                    .chain(notice.into_iter().flatten());
                let with_cells = (has.cell_texts.get(source).filter(|_| written)).into_iter().flatten();
                let turning = (has.turning_texts.get(source).filter(|_| block.interrupts))
                    .into_iter()
                    .flatten();
                let keys: Vec<String> = (always.chain(with_cells).chain(turning))
                    .filter(|key| block.writes.get(key).is_none())
                    .cloned()
                    .collect();
                if !keys.is_empty() {
                    let what = FaultKind::MissingText {
                        block: name.clone(),
                        source: source.clone(),
                        keys,
                    };
                    faults.push(at("writes", what));
                }
            }
            if !self.written(name) {
                let what = FaultKind::NoWriter { block: name.clone() };
                faults.push(self.places.use_fault(name, what));
            }
            if !self.read(name) {
                let what = FaultKind::NoReader { block: name.clone() };
                faults.push(self.places.use_fault(name, what));
            }
        }
    }

    /// When a work leads the merge queue, as `flow.toml` says, with the faults of what it names: a verdict the flow declares, by
    /// a value it offers, and a block the engine writes.
    fn merge_first(&self, faults: &mut Vec<Fault>) -> Option<MergeFirst> {
        let said = self.flow.merge_first.as_ref()?;
        // default: as the flow's other limits, 0 only after its fault, and a flow with a fault is no flow.
        let conflicts = count(said.conflicts).unwrap_or_else(|what| {
            faults.push(fault(FLOW_FILE, "merge_first.conflicts", what));
            0
        });
        let done = &said.done;
        let wrong = match self.flow.blocks.get(&done.block) {
            None => Some(FaultKind::NoSuchBlock {
                block: done.block.clone(),
            }),
            // default: a block with no values offers none, so no value of it can be named.
            Some(declared) if !declared.values.iter().flatten().any(|v| *v == done.value) => {
                Some(FaultKind::NotAValue {
                    block: done.block.clone(),
                    is: done.value.clone(),
                })
            }
            Some(_) => None,
        };
        if let Some(what) = wrong {
            faults.push(fault(FLOW_FILE, "merge_first.done", what));
        }
        if !(self.flow.blocks.values()).any(|b| b.outside.as_deref() == Some(MERGE_FIRST)) {
            let what = FaultKind::NoSuchData {
                name: MERGE_FIRST.to_string(),
            };
            faults.push(fault(FLOW_FILE, "merge_first", what));
        }
        Some(MergeFirst {
            conflicts,
            done: BlockId(done.block.clone()),
            value: done.value.clone(),
        })
    }

    /// The faults of the groups of blocks: a group of no block, one with the name of a block or a datum of the flow,
    /// and a block of one that is not declared, or named twice in it.
    fn check_groups(&self, faults: &mut Vec<Fault>) {
        for (group, blocks) in &self.flow.groups {
            let field = format!("groups.{group}");
            if blocks.is_empty() {
                faults.push(fault(
                    FLOW_FILE,
                    field.clone(),
                    FaultKind::GroupEmpty { group: group.clone() },
                ));
            }
            if self.flow.blocks.contains_key(group) {
                faults.push(fault(
                    FLOW_FILE,
                    field.clone(),
                    FaultKind::GroupNameTaken { group: group.clone() },
                ));
            }
            for (at, what) in check_list(blocks, &field, |block| {
                let what = FaultKind::NoSuchBlock {
                    block: block.to_string(),
                };
                (!self.flow.blocks.contains_key(block)).then_some(what)
            }) {
                faults.push(fault(FLOW_FILE, at, what));
            }
        }
    }

    /// The faults of the declared tests: one that reads no block; a test of a value that names none, and one of
    /// content that names one; a block read that is not declared, or, of a test of a value, is no choice or does not
    /// offer the value looked for; and a test that no cell of the order uses.
    fn check_tests(&self, faults: &mut Vec<Fault>) {
        for (test, declared) in &self.flow.tests {
            let at = |field: &str, what| self.places.fault("tests", test, field, what);
            if declared.reads.is_empty() {
                faults.push(at("reads", FaultKind::ReadsEmpty { test: test.clone() }));
            }
            let content = matches!(declared.kind, TestKind::AnyContent | TestKind::AllContent);
            let answered = declared.kind == TestKind::Answered;
            match (content, answered, &declared.is) {
                (false, false, None) => faults.push(at("is", FaultKind::TestNamesNoValue { test: test.clone() })),
                (true, _, Some(_)) => faults.push(at("is", FaultKind::ContentTestNamesValue { test: test.clone() })),
                (_, true, Some(_)) => faults.push(at("is", FaultKind::AnswerNamesValue { test: test.clone() })),
                _ => {}
            }
            // A test of content reads its blocks for content, and one of an answer for when they were last written, a
            // value either names besides being its fault alone.
            let is = declared.is.as_deref().filter(|_| !content && !answered);
            for (field, what) in check_list(&declared.reads, "reads", |block| self.check_read(block, is)) {
                faults.push(at(&field, what));
            }
            for (field, what) in self.check_question(test, declared) {
                faults.push(at(&field, what));
            }
            if declared.kind == TestKind::NoneStanding {
                for (i, block) in declared.reads.iter().enumerate() {
                    let second = (self.uses.get(block.as_str())).and_then(|u| u.writers.get(1));
                    if let Some(&(_, cell)) = second.filter(|_| !declared.reads[..i].contains(block)) {
                        let what = FaultKind::StandingWrittenByTwo {
                            test: test.clone(),
                            block: block.clone(),
                            cell: cell.to_string(),
                        };
                        faults.push(at(&format!("reads[{i}]"), what));
                    }
                }
            }
            if !self.used.contains(test.as_str()) {
                faults.push(at("", FaultKind::UnusedTest { test: test.clone() }));
            }
        }
    }

    /// The faults of the question a declared test reads, each with its field. A test of an answer names a question by a
    /// name that no test before it names and that is not the name of the engine's question of a protected change, to
    /// be asked in a cell of the order with questions of its own; it gives the question's words, none of them empty,
    /// at least two options, and looks for one of them, counted from one; and that cell writes each block it reads,
    /// and no person or source outside the work does, so that a run of that cell can change what the answer is about.
    /// A test of any other kind names none.
    fn check_question(&self, test: &str, declared: &TestFile) -> Vec<(String, FaultKind)> {
        let named = || test.to_string();
        let Some(question) = &declared.question else {
            return match declared.kind {
                TestKind::Answered => vec![(
                    "question".to_string(),
                    FaultKind::AnswerNamesNoQuestion { test: named() },
                )],
                _ => Vec::new(),
            };
        };
        if declared.kind != TestKind::Answered {
            return vec![(
                "question".to_string(),
                FaultKind::QuestionOfAnotherKind { test: named() },
            )];
        }
        let mut found = Vec::new();
        let mut at = |field: &str, what: FaultKind| found.push((field.to_string(), what));
        // A test before it, in the order of the names, that names the same question.
        let before = (self.flow.tests.iter())
            .take_while(|(other, _)| other.as_str() < test)
            .find(|(_, other)| {
                let names = |q: &QuestionFile| q.name == question.name;
                other.kind == TestKind::Answered && other.question.as_ref().is_some_and(names)
            });
        if question.name.trim().is_empty() {
            at("question.name", FaultKind::AnswerNamesNoQuestion { test: named() });
        } else if let Some((also, _)) = before {
            let what = FaultKind::QuestionNamedTwice {
                test: named(),
                question: question.name.clone(),
                also: also.clone(),
            };
            at("question.name", what);
        } else if self.protected_question == Some(question.name.as_str()) {
            let what = FaultKind::ProtectedQuestion {
                test: named(),
                question: question.name.clone(),
            };
            at("question.name", what);
        }
        let asks = self.questions_of(&question.asked_in).is_some();
        if !asks {
            let what = FaultKind::NoCellToAskIn {
                test: named(),
                cell: question.asked_in.clone(),
            };
            at("question.asked_in", what);
        }
        if (question.ask.as_deref()).is_none_or(|ask| ask.trim().is_empty()) {
            at("question.ask", FaultKind::QuestionUnworded { test: named() });
        }
        match &question.options {
            None => at("question.options", FaultKind::QuestionUnworded { test: named() }),
            Some(options) if options.len() < 2 => {
                let what = FaultKind::TooFewOptions {
                    test: named(),
                    options: options.len(),
                };
                at("question.options", what);
            }
            Some(_) => {}
        }
        for (i, option) in question.options.iter().flatten().enumerate() {
            for (key, words) in [("does", &option.does), ("follows", &option.follows)] {
                if words.trim().is_empty() {
                    let field = format!("question.options[{i}].{key}");
                    at(field.as_str(), FaultKind::QuestionUnworded { test: named() });
                }
            }
        }
        // The option is held to the question's options only where they make a choice: of fewer than two, or none, that
        // fault alone is said, and the option is held only to be counted from one.
        let choice = (question.options.as_ref()).filter(|options| options.len() >= 2);
        let beyond = choice.is_some_and(|options| question.option > options.len() as i64);
        if question.option < 1 || beyond {
            let what = FaultKind::NoSuchOption {
                test: named(),
                option: question.option,
            };
            at("question.option", what);
        }
        for (i, block) in declared.reads.iter().enumerate() {
            // A block not declared, or read twice, is a fault of the list itself.
            let Some(read) = self
                .flow
                .blocks
                .get(block)
                .filter(|_| !declared.reads[..i].contains(block))
            else {
                continue;
            };
            let field = format!("reads[{i}]");
            if read.people || read.outside.is_some() {
                let what = FaultKind::AnswerReadsOutside {
                    test: named(),
                    block: block.clone(),
                };
                at(field.as_str(), what);
            } else if asks && !self.writes(&question.asked_in, block) {
                let what = FaultKind::NotWrittenByCellAskedIn {
                    test: named(),
                    block: block.clone(),
                    cell: question.asked_in.clone(),
                };
                at(field.as_str(), what);
            }
        }
        found
    }

    /// Whether the cell of the order of this id writes the block of this name.
    fn writes(&self, cell: &str, block: &str) -> bool {
        (self.uses.get(block)).is_some_and(|uses| uses.writers.iter().any(|&(_, writer)| writer == cell))
    }

    /// The block among the outputs of the cell of the order of this id that the engine's source of answers writes: the
    /// cell's own questions. None where the order has no such cell with a file, or the cell asks the owner nothing.
    fn questions_of(&self, cell: &str) -> Option<&'a str> {
        let file = self.cells.get(cell).filter(|_| self.place.contains_key(cell))?;
        let asks =
            |block: &&String| self.flow.blocks.get(block.as_str()).and_then(|b| b.outside.as_deref()) == Some(ANSWER);
        file.outputs.iter().find(asks).map(String::as_str)
    }

    /// What a test of an answer looks for, as the deciding code reads it ([`decide::Answer`]): the question, the cell
    /// it is asked in with the block of that cell's questions, and the option. None where that cell has no questions of
    /// its own or the option is not positive, which [`Self::check_question`] refuses before a definition compiles.
    fn answer(&self, question: &QuestionFile) -> Option<Answer> {
        let questions = self.questions_of(&question.asked_in)?;
        // default: an option that is no positive whole number gives no answer to look for, and a definition that names
        // one does not compile ([`Self::check_question`]).
        let option = u64::try_from(question.option).ok().filter(|option| *option > 0)?;
        Some(Answer {
            question: question.name.clone(),
            cell: CellId(question.asked_in.clone()),
            questions: BlockId(questions.to_string()),
            option,
        })
    }

    /// The fault of a block a named test reads, looking for this value, or, with none, for content: not declared, or,
    /// looking for a value, not a choice or not offering the value.
    fn check_read(&self, block: &str, is: Option<&str>) -> Option<FaultKind> {
        let name = block.to_string();
        match (self.flow.blocks.get(block).map(|b| &b.values), is) {
            (None, _) => Some(FaultKind::NoSuchBlock { block: name }),
            (Some(_), None) => None,
            (Some(None), Some(_)) => Some(FaultKind::NotAChoice { block: name }),
            (Some(Some(values)), Some(is)) if !values.iter().any(|v| v == is) => Some(FaultKind::NotAValue {
                block: name,
                is: is.to_string(),
            }),
            (Some(Some(_)), Some(_)) => None,
        }
    }

    /// The faults of the lines: of their sets of rules, a line naming one twice, one there is not, or a part the engine
    /// places itself; of the kinds of the design tree's entries they take whole, a line naming one twice or one there
    /// is not; and a line that says it only reads and changes only the project's tests.
    fn check_lines(&self, parts: &BTreeSet<String>, faults: &mut Vec<Fault>) {
        for (name, line) in &self.flow.lines {
            let known = |rules_name: &str| {
                let name = rules_name.to_string();
                if parts.contains(rules_name) {
                    Some(FaultKind::EnginePart { name })
                } else {
                    (!self.rule_sets.contains(rules_name)).then_some(FaultKind::NoSuchRules { name })
                }
            };
            for (field, what) in check_list(&line.rules, "rules", known) {
                faults.push(self.places.fault("lines", name, &field, what));
            }
            let known_kind = |kind: &str| {
                let name = kind.to_string();
                (!self.known_kinds.contains(kind)).then_some(FaultKind::NoSuchEntryKind { name })
            };
            for (field, what) in check_list(&line.entry_kinds, "entry_kinds", known_kind) {
                faults.push(self.places.fault("lines", name, &field, what));
            }
            if line.reads_only && line.tests_only {
                let what = FaultKind::ReadsOnlyAndTestsOnly;
                faults.push(self.places.fault("lines", name, "tests_only", what));
            }
        }
    }

    /// The faults of the order: empty, naming a cell twice or one with no file, or leaving out a cell's file.
    fn check_order(&self, faults: &mut Vec<Fault>) {
        if self.flow.order.is_empty() {
            faults.push(fault(FLOW_FILE, "order", FaultKind::OrderEmpty));
        }
        for (i, id) in self.flow.order.iter().enumerate() {
            let field = format!("order[{i}]");
            if self.flow.order[..i].contains(id) {
                faults.push(fault(FLOW_FILE, field, FaultKind::Twice { name: id.clone() }));
            } else if !self.cells.contains_key(id) {
                faults.push(fault(FLOW_FILE, field, FaultKind::NoCellFile { cell: id.clone() }));
            }
        }
        for id in self.cells.keys() {
            if !self.flow.order.contains(id) {
                faults.push(fault(
                    &self.places.cell(id),
                    "",
                    FaultKind::NotInOrder { cell: id.clone() },
                ));
            }
        }
    }

    /// Checks one cell of the order and compiles it, as the walk reads it and as the rest of the engine does.
    fn cell(
        &self,
        place: usize,
        id: &str,
        file: &CellFile,
        limits: &Limits,
        has: &Has,
        faults: &mut Vec<Fault>,
    ) -> (Cell, CellSpec) {
        let name = self.places.cell(id);
        let mut found = Vec::new();

        match (file.kind, &file.line) {
            (Kind::Agent, None) => found.push(("line".to_string(), FaultKind::NoLine)),
            (Kind::Agent, Some(line)) if !self.flow.lines.contains_key(line) => {
                found.push(("line".to_string(), FaultKind::NoSuchLine { line: line.clone() }));
            }
            (Kind::Engine, Some(line)) => {
                found.push(("line".to_string(), FaultKind::EngineHasLine { line: line.clone() }));
            }
            _ => {}
        }
        match (file.kind, &file.task) {
            (Kind::Agent, None) => found.push(("task".to_string(), FaultKind::NoTask)),
            (Kind::Agent, Some(Task::Text(task))) if task.trim().is_empty() => {
                found.push(("task".to_string(), FaultKind::NoTask));
            }
            (Kind::Engine, Some(_)) => found.push(("task".to_string(), FaultKind::EngineHasTask)),
            _ => {}
        }
        match (file.kind, &file.act) {
            (Kind::Engine, None) => found.push(("act".to_string(), FaultKind::NoAct)),
            (Kind::Engine, Some(act)) if !has.acts.contains(act) => {
                found.push(("act".to_string(), FaultKind::UnknownAct { act: act.clone() }));
            }
            (Kind::Agent, Some(act)) => {
                found.push(("act".to_string(), FaultKind::AgentHasAct { act: act.clone() }));
            }
            _ => {}
        }
        // The tools a flow names are every agent cell's: the form of a return is one for the whole flow.
        let flow_tools = file.kind == Kind::Agent && !self.tools.is_empty();
        if file.kind == Kind::Engine && !file.tools.is_empty() {
            found.push(("tools".to_string(), FaultKind::EngineHasTools));
        } else if flow_tools && !file.tools.is_empty() {
            let what = FaultKind::Twice {
                name: "tools".to_string(),
            };
            found.push(("tools".to_string(), what));
        } else {
            found.extend(check_list(&file.tools, "tools", |tool| {
                let what = FaultKind::UnknownTool { tool: tool.to_string() };
                (!has.tools.contains(tool)).then_some(what)
            }));
        }
        let runs = match file.limit.map(count) {
            None => limits.runs,
            Some(Ok(runs)) => runs,
            Some(Err(what)) => {
                found.push(("limit".to_string(), what));
                0
            }
        };

        // The cell ends the work where the file of its act says the act ends one.
        let ends_at = |file: &CellFile| {
            file.kind == Kind::Engine && (file.act.as_ref()).is_some_and(|act| self.ending.contains_key(act))
        };
        let ends = ends_at(file);
        let last_end = ends
            && !self.flow.order[place + 1..]
                .iter()
                .any(|later| self.cells.get(later).is_some_and(ends_at));
        if file.when.is_some() && last_end {
            found.push(("when".to_string(), FaultKind::EndHasCondition));
        }
        let applies = self.keys(place, file, "when", file.when.as_ref(), &mut found);
        let requires = self.keys(place, file, "requires", file.requires.as_ref(), &mut found);
        let declared = |block: &str| {
            let what = FaultKind::NoSuchBlock {
                block: block.to_string(),
            };
            (!self.flow.blocks.contains_key(block)).then_some(what)
        };
        let takes = self.watching(file);
        found.extend(self.check_watches(file));
        found.extend(self.check_gathers(file, &takes.runs_on));
        found.extend(check_list(&file.outputs, "outputs", declared));
        found.extend(self.check_own(id, file));
        found.extend(self.check_verdicts(id, file));
        found.extend(self.check_never_new(id, file, &takes.watches));
        // Whether a block is declared is said once, where the outputs name it.
        found.extend(check_list(&file.must_write, "must_write", |block| {
            let what = FaultKind::NotAnOutput {
                block: block.to_string(),
            };
            (!file.outputs.iter().any(|o| o == block)).then_some(what)
        }));
        // The work is described by blocks of the flow with content, whether or not they run the cell: what merges is
        // described again from them before the merge.
        found.extend(check_list(&file.describes, "describes", declared));
        if let Some(what) = file.named_by.as_deref().and_then(declared) {
            found.push(("named_by".to_string(), what));
        }
        faults.extend(found.into_iter().map(|(field, what)| fault(&name, field, what)));

        let cell = Cell {
            id: CellId(id.to_string()),
            applies,
            requires,
            runs_on: takes.runs_on.clone(),
            told_at_most: (takes.given.iter())
                .filter(|g| takes.runs_on.contains(&g.block))
                .filter_map(|g| match g.kind {
                    InputKind::NewEntries(most) => Some((g.block.clone(), most)),
                    _ => None,
                })
                .collect(),
            gathers: (file.gathers.as_ref()).map(|g| Gathers {
                blocks: g.data.iter().map(|b| BlockId(b.clone())).collect(),
                // default: a count out of range is faulted at `gathers.versions`, so one stands only in a cell that
                // does not compile.
                versions: NonZeroU32::new(u32::try_from(g.versions).unwrap_or(0)).unwrap_or(NonZeroU32::MIN),
            }),
            groups: (takes.watches.iter())
                .filter(|w| w.is_group())
                .map(|w| (BlockId(w.name.clone()), w.blocks.clone()))
                .collect(),
            outputs: file.outputs.iter().map(|b| BlockId(b.clone())).collect(),
            limit: runs,
            calls: limits.calls,
            leaves: limits.leaves,
            slot: file.kind == Kind::Agent && file.takes_slot,
            agent: file.kind == Kind::Agent,
            ends,
            turn: file.takes_turn,
            dialogues: self.dialogues(id, file),
            verdicts: self.verdicts(id, file),
            judges: self.judges(id, file),
        };
        let spec = CellSpec {
            id: CellId(id.to_string()),
            title: file.title.clone(),
            kind: file.kind,
            line: file.line.clone(),
            reads_only: file.messages_only
                || (file.line.as_ref()).is_some_and(|line| self.flow.lines.get(line).is_some_and(|l| l.reads_only)),
            tests_only: !file.messages_only
                && (file.line.as_ref()).is_some_and(|line| self.flow.lines.get(line).is_some_and(|l| l.tests_only)),
            follows_main: (file.line.as_ref())
                .is_some_and(|line| self.flow.lines.get(line).is_some_and(|l| l.follows_main)),
            task: match &file.task {
                Some(Task::Text(text)) => Some(text.clone()),
                Some(Task::File(_)) => self.tasks.get(id).cloned(),
                None => None,
            },
            task_file: file.task.as_ref().and_then(Task::file).map(str::to_string),
            act: file.act.clone(),
            must_write: file.must_write.iter().map(|b| BlockId(b.clone())).collect(),
            describes: file.describes.iter().map(|b| BlockId(b.clone())).collect(),
            named_by: file.named_by.as_ref().map(|b| BlockId(b.clone())),
            reads: takes.reads,
            given: takes.given,
            tools: if flow_tools {
                self.tools.to_vec()
            } else {
                file.tools.clone()
            },
            system: (file.line.as_ref())
                .and_then(|line| self.flow.lines.get(line))
                // default: a missing line of an agent cell is faulted, so the empty system only stands for an engine
                // cell.
                .map_or_else(Vec::new, |line| line.rules.clone()),
            returns: limits.returns,
            calls: limits.calls,
            leaves: limits.leaves,
            levels_above: (file.line.as_ref())
                .and_then(|line| self.flow.lines.get(line))
                // default: a missing line of an agent cell is faulted, so zero levels above only stands for an engine
                // cell.
                .map_or(0, |line| line.levels_above),
            takes_main: file.kind == Kind::Agent && file.takes_main,
            takes_turn: file.takes_turn,
            split_question: file.split_question.clone(),
            watches: takes.watches,
            gathers_for: (file.gathers.as_ref()).and_then(|g| {
                Some(GatherWait {
                    written: g.wait.clone(),
                    ms: gather_wait(&g.wait)?,
                })
            }),
        };
        (cell, spec)
    }

    /// The blocks the cell of this id watches by its own file, each group by its blocks: what should make it judge
    /// again (design document `data-and-context`, 38). Its line's messages are none of them: the cell watches them to
    /// be spoken to, answers a message by `conversation`, and no maker's round writes them.
    fn judges_by(&self, id: &str) -> Vec<BlockId> {
        let file = self.cells.get(id).filter(|_| self.place.contains_key(id));
        let conversation =
            |b: &BlockId| self.flow.blocks.get(b.as_str()).and_then(|d| d.outside.as_deref()) == Some(CONVERSATION);
        let mut out: Vec<BlockId> = Vec::new();
        for name in file.into_iter().flat_map(|f| &f.watches) {
            for block in self.members(name) {
                if !conversation(&block) && !out.contains(&block) {
                    out.push(block);
                }
            }
        }
        out
    }

    /// The other side of each dialogue the cell of this id holds (design document `data-and-context`, 36): of each datum
    /// it writes and watches by its name, the other cells of the order that write it and watch it by its name too, each
    /// with whether the cell is the maker: where one side hands in a verdict and the other none, the one that hands in
    /// none, whatever each watches, as the adversarial testing watches no code and judges what the implementation
    /// answers; otherwise the one whose other side watches something else it writes. What a cell watches as one of a
    /// group, such as the plan its makers bring up to date, is no dialogue; nor is a datum two cells write that each
    /// watches something else the other writes: both make what a third judges, as the research and the deep research
    /// make the plan, and neither judges the other.
    fn sides(&self, id: &str, file: &CellFile) -> Vec<(BlockId, &'a str, bool)> {
        let mut sides = Vec::new();
        for block in (file.outputs.iter()).filter(|b| file.watches.contains(b)) {
            let Some(uses) = self.uses.get(block.as_str()) else {
                continue;
            };
            for &(_, other) in uses.writers.iter().filter(|(_, other)| *other != id) {
                let Some(other_file) = self.cells.get(other).filter(|f| f.watches.contains(block)) else {
                    continue;
                };
                let makes = |by: &[BlockId], outputs: &[String]| {
                    (by.iter()).any(|t| t.as_str() != block.as_str() && outputs.contains(&t.0))
                };
                let maker = match (
                    self.verdicts_handed_in(file).is_empty(),
                    self.verdicts_handed_in(other_file).is_empty(),
                ) {
                    // One side judges it by a verdict of its own, and the other hands in none: that one makes it.
                    (true, false) => true,
                    (false, true) => false,
                    _ => {
                        let maker = makes(&self.judges_by(other), &file.outputs);
                        if maker && makes(&self.judges_by(id), &other_file.outputs) {
                            continue;
                        }
                        maker
                    }
                };
                sides.push((BlockId(block.clone()), other, maker));
            }
        }
        sides
    }

    /// Of each dialogue the cell holds as the maker, the blocks the other side watches by its own file that the cell's
    /// round can change: those it writes, and those a source outside the work writes, which its round's end may read,
    /// such as the work's head; never a cell's own questions or words with the owner, nor a line's messages, which
    /// [`Self::judges_by`] leaves out, and nothing the flow has every agent cell watch, which is not what should make the
    /// other side judge again (design document `data-and-context`, 38, 41).
    fn dialogues(&self, id: &str, file: &CellFile) -> BTreeMap<BlockId, Vec<BlockId>> {
        let mut dialogues: BTreeMap<BlockId, Vec<BlockId>> = BTreeMap::new();
        for (dialogue, other, maker) in self.sides(id, file) {
            if !maker {
                continue;
            }
            let changes = |b: &BlockId| {
                let source = self.flow.blocks.get(b.as_str()).and_then(|d| d.outside.as_deref());
                file.outputs.contains(&b.0) || source.is_some_and(|s| s != ANSWER)
            };
            let watched = dialogues.entry(dialogue.clone()).or_default();
            for b in self
                .judges_by(other)
                .into_iter()
                .filter(|b| *b != dialogue && changes(b))
            {
                if !watched.contains(&b) {
                    watched.push(b);
                }
            }
        }
        dialogues
    }

    /// Of each verdict the cell hands in as a judge, the value that does not pass and the dialogue it writes its points
    /// in: a choice the cell writes that a test of what stands reads, the value that test looks for being the one that
    /// does not pass, paired with the one dialogue the cell holds as the judge, not the maker (design document
    /// `data-and-context`, 37). An agent's cell holding no such dialogue, or more than one, is refused
    /// ([`Definition::check_verdicts`]), and pairs none.
    fn verdicts(&self, id: &str, file: &CellFile) -> BTreeMap<BlockId, Verdict> {
        let judged = self.judged(id, file);
        let [dialogue] = judged.as_slice() else {
            return BTreeMap::new();
        };
        (self.verdicts_handed_in(file).into_iter())
            .map(|(_, block, fails)| {
                let verdict = Verdict {
                    fails,
                    dialogue: dialogue.clone(),
                };
                (BlockId(block.clone()), verdict)
            })
            .collect()
    }

    /// Of each dialogue the cell of this id holds as the judge, what it judges: the blocks it watches by its own file
    /// besides the dialogue (design document `data-and-context`, 38).
    fn judges(&self, id: &str, file: &CellFile) -> BTreeMap<BlockId, Vec<BlockId>> {
        (self.judged(id, file).into_iter())
            .map(|dialogue| {
                let judged = (self.judges_by(id).into_iter()).filter(|b| *b != dialogue).collect();
                (dialogue, judged)
            })
            .collect()
    }

    /// The dialogues the cell of this id holds as the judge, each once, in the order of its outputs.
    fn judged(&self, id: &str, file: &CellFile) -> Vec<BlockId> {
        let mut judged = Vec::new();
        for (dialogue, _, maker) in self.sides(id, file) {
            if !maker && !judged.contains(&dialogue) {
                judged.push(dialogue);
            }
        }
        judged
    }

    /// The verdicts the cell hands in, each with where it stands among its outputs and the value of it that does not
    /// pass: each choice among its outputs that a test of what stands reads, the value that test looks for.
    fn verdicts_handed_in<'f>(&self, file: &'f CellFile) -> Vec<(usize, &'f String, String)> {
        let mut out = Vec::new();
        for (i, block) in file.outputs.iter().enumerate() {
            let choice = self.flow.blocks.get(block).is_some_and(|b| b.values.is_some());
            let test = (self.flow.tests.values())
                .find(|t| t.kind == TestKind::NoneStanding && t.reads.contains(block) && t.is.is_some());
            if let (true, Some(test)) = (choice, test) {
                // default: the test is found only where `is` is set, so the empty default of `is` cannot be reached.
                out.push((i, block, test.is.clone().unwrap_or_default()));
            }
        }
        out
    }

    /// The faults of the verdicts an agent's cell hands in: each, where the cell judges in no dialogue, so that its
    /// points go nowhere a maker answers, or in more than one, so that which of them they go in cannot be told (design
    /// document `data-and-context`, 36, 37; principle one-dialogue-for-each-party). An act of the engine is no party to
    /// a dialogue (40), and hands in no verdict.
    fn check_verdicts(&self, id: &str, file: &CellFile) -> Vec<(String, FaultKind)> {
        if file.kind != Kind::Agent {
            return Vec::new();
        }
        let judged = self.judged(id, file);
        (self.verdicts_handed_in(file).into_iter())
            .filter_map(|(i, block, _)| {
                let what = match judged.len() {
                    0 => FaultKind::VerdictWithoutDialogue { verdict: block.clone() },
                    1 => return None,
                    _ => FaultKind::VerdictOfDialogues {
                        verdict: block.clone(),
                        dialogues: judged.iter().map(BlockId::to_string).collect(),
                    },
                };
                Some((format!("outputs[{i}]"), what))
            })
            .collect()
    }

    /// The faults of what a cell watches that can never be new to it where it runs: a datum or group whose every block
    /// has only cells for writers, each of which writes it only where a block has a value that this cell's `when` or
    /// `requires` rules out, and which no cell can change from that value. A person or the outside writing a block, or a
    /// writer with no condition on a block the cell reads, makes it live; so does a test, which is not read here. Of
    /// what the cell watches, only what its own file names is looked at.
    fn check_never_new(&self, id: &str, file: &CellFile, watches: &[Watched]) -> Vec<(String, FaultKind)> {
        let needs = keys_of(file).filter(|(k, _)| *k != WHEN_TEST).collect::<Vec<_>>();
        if needs.is_empty() {
            return Vec::new();
        }
        let mut found = Vec::new();
        for watched in watches {
            let mut writers: Vec<(&str, &CellFile)> = Vec::new();
            let never = watched.blocks.iter().all(|block| {
                let Some(declared) = self.flow.blocks.get(block.as_str()) else {
                    return false;
                };
                let cells = &self.uses[block.as_str()].writers;
                if declared.people || declared.outside.is_some() || cells.is_empty() {
                    return false;
                }
                cells.iter().all(|&(_, writer)| {
                    let Some(writer_file) = self.cells.get(writer) else {
                        return false;
                    };
                    let never = writer != id && self.never_alongside(&needs, writer_file);
                    if never && !writers.iter().any(|&(w, _)| w == writer) {
                        writers.push((writer, writer_file));
                    }
                    never
                })
            });
            let Some(i) = file.watches.iter().position(|w| *w == watched.name).filter(|_| never) else {
                continue;
            };
            let what = FaultKind::NeverNew {
                watched: watched.name.clone(),
                // default: an unknown block or writer answers false so that no fault is raised for it, and unknown
                // names are faulted by `check_watches`; the empty block label only fills the fault's text.
                block: watched.blocks.first().map(BlockId::to_string).unwrap_or_default(),
                needs: written(file),
                writers: writers.iter().map(|&(w, f)| (w.to_string(), written(f))).collect(),
            };
            found.push((format!("watches[{i}]"), what));
        }
        found
    }

    /// Whether the cell with these `needs` (its conditions on the values of blocks) can never run where the writer
    /// does: a block both name has other values in them, and no cell can change it, from the value the writer needs, to
    /// the one the cell does.
    fn never_alongside(&self, needs: &[(&str, &str)], writer: &CellFile) -> bool {
        let theirs: Vec<(&str, &str)> = keys_of(writer).filter(|(k, _)| *k != WHEN_TEST).collect();
        needs.iter().any(|&(block, ours)| {
            theirs
                .iter()
                .any(|&(other, value)| other == block && value != ours && self.stays(block, value))
        })
    }

    /// Whether a block that holds this value when a cell writes under it can never hold another: no person or outside
    /// writes it, and every cell that writes it runs only where it holds a different value.
    fn stays(&self, block: &str, value: &str) -> bool {
        let Some(declared) = self.flow.blocks.get(block) else {
            return false;
        };
        !declared.people
            && declared.outside.is_none()
            && self.uses[block].writers.iter().all(|&(_, w)| {
                self.cells
                    .get(w)
                    .is_some_and(|f| keys_of(f).any(|(k, v)| k == block && v != value))
            })
    }

    /// The kind `[every_agent.kinds]` gives a datum each cell has its own of, under the `{each}_` name that stands for
    /// it: what a cell that names its own takes it as, where its file gives no kind of its own.
    fn every_kind(&self, block: &str) -> Option<InputKind> {
        (self.every.kinds.iter())
            .filter(|(written, _)| written.contains(EACH))
            .find(|(written, _)| {
                (self.own.made.get(&written.replace(EACH, CELL))).is_some_and(|made| made.iter().any(|m| m == block))
            })
            .map(|(_, kind)| *kind)
    }

    /// The fault of giving the block in a kind its source or contents do not support.
    fn unfit(&self, block: &str, kind: InputKind) -> Option<FaultKind> {
        let declared = self.flow.blocks.get(block);
        let outside = declared.and_then(|b| b.outside.as_deref());
        if outside == Some(PROJECT_NOTICE) && kind != InputKind::Latest {
            return Some(FaultKind::NoticeNotLatest {
                block: block.to_string(),
            });
        }
        let record = declared.is_some_and(|b| b.records_entries);
        let block = block.to_string();
        match kind {
            InputKind::LatestEntries(_) | InputKind::NewEntries(_) if !record => Some(FaultKind::NotARecord { block }),
            InputKind::OpenAndNewlyAnswered | InputKind::OpenAndAnswered if outside != Some(ANSWER) => {
                Some(FaultKind::NotQuestions { block })
            }
            _ => None,
        }
    }

    /// The blocks a name a cell watches or reads stands for: a group's, where it names a group of the flow, else the
    /// datum itself.
    fn members(&self, name: &str) -> Vec<BlockId> {
        match self
            .flow
            .groups
            .get(name)
            .filter(|_| !self.flow.blocks.contains_key(name))
        {
            Some(group) => group.iter().map(|b| BlockId(b.clone())).collect(),
            None => vec![BlockId(name.to_string())],
        }
    }

    /// What a cell takes (design document `data-and-context`, 5 to 12, 17): what it watches, each datum or group of it
    /// running it on each of its blocks, what it does when it is new being what its `[do]` says; and what it is given.
    /// An agent cell is given, in this order, what every agent cell reads, then what it reads, then what it watches,
    /// each block in the kind its `[kinds]` gives it, or `[every_agent.kinds]` of what every agent cell takes; a datum
    /// it names itself it takes as it names it. An engine cell is given nothing.
    fn watching(&self, file: &CellFile) -> Takes {
        let agent = file.kind == Kind::Agent;
        let its_own = |block: &str| file.watches.iter().chain(&file.reads).any(|n| n == block);
        // Of what every agent cell reads, each block with the name written that stands for it, but those the cell
        // names itself; none of an engine cell.
        let every = |named: &[Named]| -> Vec<(String, String)> {
            let mut blocks = Vec::new();
            for n in named.iter().filter(|_| agent) {
                for block in n.blocks.iter().filter(|b| !its_own(b.as_str())) {
                    blocks.push((n.written.clone(), block.clone()));
                }
            }
            blocks
        };
        let watches: Vec<Watched> = (file.watches.iter())
            .map(|name| Watched {
                name: name.clone(),
                blocks: self.members(name),
                does: file.does.get(name).cloned(),
                list: Listed::Watches,
            })
            .collect();
        let mut runs_on: Vec<BlockId> = Vec::new();
        for block in watches.iter().flat_map(|w| &w.blocks) {
            if !runs_on.contains(block) {
                runs_on.push(block.clone());
            }
        }
        let mut given: Vec<Given> = Vec::new();
        let mut give = |block: BlockId, kind: Option<InputKind>, list: Listed| {
            if file.messages_only
                && self
                    .flow
                    .blocks
                    .get(block.as_str())
                    .is_some_and(|data| data.outside.as_deref() == Some(PROJECT_NOTICE))
            {
                return;
            }
            if !given.iter().any(|g| g.block == block) {
                // A block given with no kind is a fault of the definition, which then compiles to nothing.
                // default: a block given with no kind is read as `Latest` only where the definition is already faulted
                // (`NoKind`), so it compiles to nothing.
                let kind = kind.unwrap_or(InputKind::Latest);
                given.push(Given { block, kind, list });
            }
        };
        for (written, block) in every(&self.every_reads) {
            give(
                BlockId(block),
                self.every.kinds.get(&written).copied(),
                Listed::EveryAgent,
            );
        }
        let named =
            (file.reads.iter().map(|n| (n, Listed::Reads))).chain(file.watches.iter().map(|n| (n, Listed::Watches)));
        for (name, list) in named.filter(|_| agent) {
            for block in self.members(name) {
                let kind = (file.kinds.get(block.as_str()).copied()).or_else(|| self.every_kind(block.as_str()));
                give(block, kind, list);
            }
        }
        Takes {
            runs_on,
            given,
            watches,
            reads: (file.reads.iter())
                .map(|name| Taken {
                    name: name.clone(),
                    blocks: self.members(name),
                })
                .collect(),
        }
    }

    /// What is wrong with what the cell gathers ([`CellFile::gathers`]): it gathers at least one datum, each datum it
    /// gathers runs it, and none is one by which the owner turns to it; it takes no turn of its project, which a work
    /// would let go while it waits to gather; it waits a time longer than none; and a count of versions from one.
    fn check_gathers(&self, file: &CellFile, runs_on: &[BlockId]) -> Vec<(String, FaultKind)> {
        let Some(gathers) = &file.gathers else {
            return Vec::new();
        };
        let mut found = check_list(&gathers.data, "gathers.data", |name| {
            if !runs_on.iter().any(|b| b.as_str() == name) {
                return Some(FaultKind::GatheredNotWatched {
                    block: name.to_string(),
                });
            }
            (self.flow.blocks.get(name))
                .filter(|b| b.people || b.interrupts)
                .map(|_| FaultKind::GatheredFromTheOwner {
                    block: name.to_string(),
                })
        });
        if gathers.data.is_empty() {
            found.push(("gathers.data".to_string(), FaultKind::NothingGathered));
        }
        if file.takes_turn {
            found.push(("gathers".to_string(), FaultKind::GatheringTakesTheTurn));
        }
        if gather_wait(&gathers.wait).is_none() {
            let what = FaultKind::NoTime {
                text: gathers.wait.clone(),
            };
            found.push(("gathers.wait".to_string(), what));
        }
        if let Err(what) = count(gathers.versions) {
            found.push(("gathers.versions".to_string(), what));
        }
        found
    }

    /// The faults of what a cell names that it watches and reads: an agent cell that nothing runs; a datum or group
    /// named twice, or both watched and read; one the flow does not have; a block taken by two names, by itself and
    /// through a group or through two groups; one an engine cell reads; a block an
    /// agent cell is given whose kind it does not say; a kind of a block it is not given, or other than its latest, of
    /// a block whose lines name entries of the design tree; the entries new to it of a block it does not watch, writes
    /// or that reaches a round under way; what it does for a datum it does not watch; a kind or what it does, of an
    /// engine cell.
    fn check_watches(&self, file: &CellFile) -> Vec<(String, FaultKind)> {
        let mut found = Vec::new();
        let agent = file.kind == Kind::Agent;
        if agent && file.watches.is_empty() {
            found.push(("watches".to_string(), FaultKind::RunByNothing));
        }
        let known = |name: &str| self.flow.blocks.contains_key(name) || self.flow.groups.contains_key(name);
        // Each block taken so far, with the name it was taken by, in the order the file names them.
        let mut taken: Vec<(BlockId, &String)> = Vec::new();
        for (list, names) in [("watches", &file.watches), ("reads", &file.reads)] {
            for (i, name) in names.iter().enumerate() {
                let members = self.members(name);
                let by_another = (members.iter()).find_map(|block| {
                    (taken.iter())
                        .find(|(was, by)| was == block && *by != name)
                        .map(|(_, by)| (block.clone(), *by))
                });
                taken.extend(members.into_iter().map(|block| (block, name)));
                let again = names[..i].contains(name) || (list == "reads" && file.watches.contains(name));
                let kindless = (self.members(name).into_iter())
                    .find(|b| !file.kinds.contains_key(b.as_str()) && self.every_kind(b.as_str()).is_none());
                let notice = list == "watches"
                    && self.members(name).iter().any(|id| {
                        self.flow
                            .blocks
                            .get(id.as_str())
                            .is_some_and(|block| block.outside.as_deref() == Some(PROJECT_NOTICE))
                    });
                let what = if notice {
                    FaultKind::WatchesProjectNotice
                } else if again {
                    FaultKind::Twice { name: name.clone() }
                } else if !known(name) {
                    FaultKind::NoSuchBlock { block: name.clone() }
                } else if let Some((block, first)) = by_another {
                    FaultKind::TakenTwice {
                        block: block.to_string(),
                        first: first.clone(),
                        also: name.clone(),
                    }
                } else if !agent && list == "reads" {
                    FaultKind::EngineIsGiven { block: name.clone() }
                } else if let Some(block) = kindless.filter(|_| agent) {
                    FaultKind::NoKind {
                        block: block.to_string(),
                    }
                } else {
                    continue;
                };
                found.push((format!("{list}[{i}]"), what));
            }
        }
        let given: Vec<BlockId> = (file.watches.iter().chain(&file.reads))
            .flat_map(|name| self.members(name))
            .collect();
        let names_entries = |block: &str| self.flow.blocks.get(block).is_some_and(|b| b.names_tree_entries);
        // Whether the cell may take the block as a queue: it watches it, does not write it, and no version of it reaches
        // a round under way but in its order, put in where the round holds every version before it.
        let watched: Vec<BlockId> = file.watches.iter().flat_map(|name| self.members(name)).collect();
        let queues = |block: &str| {
            watched.iter().any(|w| w.as_str() == block)
                && !file.outputs.iter().any(|o| o == block)
                && !self.flow.blocks.get(block).is_some_and(|b| b.interrupts && !b.put_in)
        };
        for (block, kind) in &file.kinds {
            let what = if !agent {
                FaultKind::EngineIsGiven { block: block.clone() }
            } else if !given.iter().any(|g| g.as_str() == block) {
                FaultKind::NotGiven { block: block.clone() }
            } else if names_entries(block) && *kind != InputKind::Latest {
                FaultKind::EntriesNotLatest { block: block.clone() }
            } else if let Some(what) = self.unfit(block, *kind) {
                what
            } else if matches!(kind, InputKind::NewEntries(_)) && !queues(block.as_str()) {
                FaultKind::CannotQueue { block: block.clone() }
            } else {
                continue;
            };
            found.push((format!("kinds.{block}"), what));
        }
        for datum in file.does.keys() {
            let what = if !agent {
                FaultKind::EngineHasTask
            } else if !file.watches.contains(datum) {
                FaultKind::NotWatched { block: datum.clone() }
            } else {
                continue;
            };
            found.push((format!("do.{datum}"), what));
        }
        found
    }

    /// The faults of the questions of a cell (design document `data-and-context`, 30, 35): a block of its questions it
    /// writes that is not its own; its questions, where it asks, that no cell of its line watches, itself or another,
    /// so that the owner's answer would run no cell; its questions watched only by cells the owner cannot speak to, so
    /// that the owner's words about them would reach no cell; and the question in which it asks how its work is to be
    /// split, where it is an engine's cell or has no questions of its own to ask it in. A cell is spoken to where it
    /// watches its line's owner messages or what is said to the architect (decisions the-owner-speaks-to-a-line,
    /// a-cell-that-asks-has-its-own-questions).
    fn check_own(&self, id: &str, file: &CellFile) -> Vec<(String, FaultKind)> {
        let mut found = Vec::new();
        let mut questions = None;
        for (i, block) in file.outputs.iter().enumerate() {
            if self.source_of(block.as_str()) != Some(ANSWER) {
                continue;
            }
            let field = format!("outputs[{i}]");
            // Another cell's own, or, of one no file beside the flows makes, written by another cell of the order too.
            let shared = || {
                (self.cells.iter()).any(|(other, f)| {
                    other != id && self.place.contains_key(other.as_str()) && f.outputs.contains(block)
                })
            };
            let not_its_own = match self.own.cells.get(block) {
                Some(whose) => whose != id,
                None => shared(),
            };
            if not_its_own {
                found.push((field, FaultKind::NotItsOwn { block: block.clone() }));
            } else {
                questions.get_or_insert((field, block));
            }
        }
        if let Some(question) = &file.split_question
            && (file.kind != Kind::Agent || questions.is_none())
        {
            let what = FaultKind::CannotAskHowToSplit {
                question: question.clone(),
            };
            found.push(("split_question".to_string(), what));
        }
        if let Some((field, asks)) = questions {
            // The cells of the order on its line, itself among them, that watch its questions: the owner's answer runs
            // them.
            let same_line = |other: &str, f: &CellFile| other == id || (file.line.is_some() && f.line == file.line);
            let watchers: Vec<&CellFile> = (self.cells.iter())
                .filter(|(other, f)| self.place.contains_key(other.as_str()) && same_line(other, f))
                .map(|(_, f)| f)
                .filter(|f| self.watching(f).runs_on.iter().any(|b| b.as_str() == asks.as_str()))
                .collect();
            if watchers.is_empty() {
                found.push((field, FaultKind::AsksWithNoAnswer { block: asks.clone() }));
            } else if !watchers.iter().any(|f| self.spoken_to(f)) {
                found.push((field, FaultKind::AsksAndCannotBeSpokenTo { block: asks.clone() }));
            }
        }
        found
    }

    /// The source outside the work that writes the block, where one does.
    fn source_of(&self, block: &str) -> Option<&str> {
        self.flow.blocks.get(block).and_then(|b| b.outside.as_deref())
    }

    /// Whether the owner can speak to the cell: it watches its line's owner messages, the entries of the item's
    /// conversation that turn to the line ([`CONVERSATION`], `interrupts`), or what is said to the architect
    /// ([`TALKS`]).
    fn spoken_to(&self, file: &CellFile) -> bool {
        (self.watching(file).runs_on.iter()).any(|b| {
            (self.flow.blocks.get(b.as_str())).is_some_and(|d| match d.outside.as_deref() {
                Some(CONVERSATION) => d.interrupts,
                Some(TALKS) => true,
                _ => false,
            })
        })
    }

    /// What every agent cell reads, as `flow.toml` writes it, each name with the data it stands for.
    fn every_agent(&self) -> EveryAgent {
        let taken = |named: &[Named]| -> Vec<Taken> {
            (named.iter())
                .map(|n| Taken {
                    name: n.written.clone(),
                    blocks: n.blocks.iter().map(|b| BlockId(b.clone())).collect(),
                })
                .collect()
        };
        EveryAgent {
            reads: taken(&self.every_reads),
            kinds: self.every.kinds.clone(),
        }
    }

    /// The faults of what every agent cell reads: a name given twice; one that is neither the engine's datum the flow
    /// names nor, with `{each}`, a datum each cell has its own of; one with no kind; a kind of what is not named; a
    /// kind that does not fit a datum the name stands for. All in `flow.toml`.
    fn check_every_agent(&self, faults: &mut Vec<Fault>) {
        let every = self.every;
        let known = |written: &str| match written.contains(EACH) {
            true => self.own.made.contains_key(&written.replace(EACH, CELL)),
            false => self.places.data.contains_key(written),
        };
        for (i, name) in every.reads.iter().enumerate() {
            let what = if every.reads[..i].contains(name) {
                FaultKind::Twice { name: name.clone() }
            } else if !known(name.as_str()) {
                FaultKind::NoSuchData { name: name.clone() }
            } else if !every.kinds.contains_key(name) {
                FaultKind::NoKind { block: name.clone() }
            } else {
                continue;
            };
            faults.push(fault(FLOW_FILE, format!("every_agent.reads[{i}]"), what));
        }
        for (name, kind) in &every.kinds {
            let stands_for = (self.every_reads.iter()).find(|n| &n.written == name);
            let unfit = (stands_for.into_iter())
                .flat_map(|n| &n.blocks)
                .find_map(|block| self.unfit(block, *kind));
            let what = match unfit {
                _ if !every.reads.contains(name) => FaultKind::NotGiven { block: name.clone() },
                Some(what) => what,
                None if matches!(kind, InputKind::NewEntries(_)) => FaultKind::CannotQueue { block: name.clone() },
                None => continue,
            };
            faults.push(fault(FLOW_FILE, format!("every_agent.kinds.{name}"), what));
        }
    }

    /// What the item's card shows, compiled, in the order named, with the faults of what it names: a datum named twice
    /// on the whole card, a section's included; a name marked as a part of every work that is none of [`CardPart`]; any
    /// other name that is no datum of the flow, or a datum the engine writes from the item's conversation; and a section
    /// with no title or no data, or that names a part.
    fn compiled_card(&self, faults: &mut Vec<Fault>) -> Vec<CardEntry> {
        let mut card = Vec::new();
        let mut named: Vec<&str> = Vec::new();
        let mut titles: Vec<&str> = Vec::new();
        // What a name on the card stands for, or why it stands for nothing: named before, a part of none, or no datum.
        let mut entry = |name: &'a str| -> Result<CardEntry, FaultKind> {
            if named.contains(&name) {
                return Err(FaultKind::Twice { name: name.to_string() });
            }
            named.push(name);
            match CardEntry::named(name) {
                None => Err(FaultKind::NoSuchCardPart { name: name.to_string() }),
                Some(CardEntry::Datum(block)) if !self.flow.blocks.contains_key(block.as_str()) => {
                    Err(FaultKind::NoSuchBlock { block: block.0 })
                }
                // A line's owner and agent messages are entries of the item's conversation, which the page draws as its
                // messages.
                Some(CardEntry::Datum(block))
                    if self.flow.blocks[block.as_str()].outside.as_deref() == Some(CONVERSATION) =>
                {
                    Err(FaultKind::ConversationOnCard { block: block.0 })
                }
                Some(entry) => Ok(entry),
            }
        };
        for (i, written) in self.card.iter().enumerate() {
            let field = format!("card[{i}]");
            match written {
                CardFileEntry::Name(name) => match entry(name.as_str()) {
                    Ok(compiled) => card.push(compiled),
                    Err(what) => faults.push(fault(FLOW_FILE, field, what)),
                },
                CardFileEntry::Section(section) => {
                    let mut data = Vec::new();
                    let mut sound = true;
                    if section.title.trim().is_empty() {
                        sound = false;
                        faults.push(fault(FLOW_FILE, format!("{field}.title"), FaultKind::SectionUntitled));
                    } else if titles.contains(&section.title.as_str()) {
                        sound = false;
                        let what = FaultKind::Twice {
                            name: section.title.clone(),
                        };
                        faults.push(fault(FLOW_FILE, format!("{field}.title"), what));
                    }
                    titles.push(section.title.as_str());
                    if section.data.is_empty() {
                        sound = false;
                        let what = FaultKind::EmptySection {
                            title: section.title.clone(),
                        };
                        faults.push(fault(FLOW_FILE, format!("{field}.data"), what));
                    }
                    for (j, name) in section.data.iter().enumerate() {
                        let what = match entry(name.as_str()) {
                            Ok(CardEntry::Datum(block)) => {
                                data.push(block);
                                continue;
                            }
                            Ok(_) => FaultKind::PartInSection { name: name.clone() },
                            Err(what) => what,
                        };
                        sound = false;
                        faults.push(fault(FLOW_FILE, format!("{field}.data[{j}]"), what));
                    }
                    if sound {
                        card.push(CardEntry::Section(CardSection {
                            title: section.title.clone(),
                            data,
                            folded: section.folded,
                        }));
                    }
                }
            }
        }
        // The words a block's file gives the page for a section of the card are shown only where a section draws it.
        let drawn: BTreeSet<&str> = (self.card.iter())
            .flat_map(|written| match written {
                CardFileEntry::Section(section) => section.data.iter().map(String::as_str).collect(),
                CardFileEntry::Name(_) => Vec::new(),
            })
            .collect();
        for (name, block) in &self.flow.blocks {
            let page = &block.page;
            let in_section = page.version.is_some() || page.earlier.is_some();
            if in_section && !drawn.contains(name.as_str()) {
                let what = FaultKind::PageWordsUnshown { block: name.clone() };
                faults.push(self.places.fault("blocks", name, "page", what));
            }
        }
        card
    }

    /// The fault of the cell the engine asks in: one the order does not name, and one that cannot change the work, of
    /// an engine or of a line that only reads, that writes no questions to ask in, or that cannot be spoken to, watching
    /// no owner messages of its line (design document `data-and-context`, 34).
    fn check_engine_asks_in(&self, faults: &mut Vec<Fault>) {
        let Some(cell) = self.engine_asks_in else {
            return;
        };
        let what = match self.cells.get(cell).filter(|_| self.place.contains_key(cell)) {
            None => FaultKind::NoCellFile { cell: cell.to_string() },
            Some(file) => {
                let reads_only =
                    (file.line.as_ref()).is_some_and(|l| self.flow.lines.get(l).is_some_and(|l| l.reads_only));
                let writes = |source: &str| {
                    (file.outputs.iter())
                        .any(|b| self.flow.blocks.get(b).and_then(|d| d.outside.as_deref()) == Some(source))
                };
                if file.kind == Kind::Agent && !reads_only && writes(ANSWER) && self.spoken_to(file) {
                    return;
                }
                FaultKind::CannotBeAskedIn { cell: cell.to_string() }
            }
        };
        faults.push(fault(FLOW_FILE, "engine_asks_in", what));
    }

    /// The faults of a condition on the value of a block, for the cell of this file at this place, each with its
    /// field.
    /// A cell's `when` or `requires` (`field`) compiled, each key in the order written, with the faults of each: a
    /// table of no keys; a named test not declared, or not decided before the cell, as [`Self::check_use`] says; a
    /// block's value as [`Self::check_is`] says.
    fn keys(
        &self,
        place: usize,
        file: &CellFile,
        field: &str,
        keys: Option<&Keys>,
        found: &mut Vec<(String, FaultKind)>,
    ) -> Vec<Condition> {
        let Some(keys) = keys else { return Vec::new() };
        if keys.is_empty() {
            found.push((field.to_string(), FaultKind::EmptyCondition));
        }
        let condition = field == "when";
        (keys.0.iter())
            .map(|(key, value)| {
                let at = format!("{field}.{key}");
                if key == WHEN_TEST {
                    if self.flow.tests.contains_key(value) {
                        found.extend(self.check_use(place, file, value, &at, condition));
                    } else {
                        found.push((at, FaultKind::UndeclaredTest { test: value.clone() }));
                    }
                    Condition::Test(TestName(value.clone()))
                } else {
                    found.extend(self.check_is(place, file, key, value, &at, condition));
                    Condition::Is {
                        block: BlockId(key.clone()),
                        value: value.clone(),
                    }
                }
            })
            .collect()
    }

    /// The faults of a key on the value of a block, of the cell of this file at this place, at the key's field: a block
    /// not declared, not a choice or without the value, or not decided before the cell, as [`Self::not_before`] says
    /// of a key of its `when` (`condition`) or of its `requires`.
    fn check_is(
        &self,
        place: usize,
        file: &CellFile,
        block: &str,
        is: &str,
        at: &str,
        condition: bool,
    ) -> Vec<(String, FaultKind)> {
        let field = || at.to_string();
        let name = block.to_string();
        let Some(declared) = self.flow.blocks.get(block) else {
            return vec![(field(), FaultKind::NoSuchBlock { block: name })];
        };
        let mut found = Vec::new();
        match &declared.values {
            None => found.push((field(), FaultKind::NotAChoice { block: name.clone() })),
            Some(values) if !values.iter().any(|v| v == is) => {
                let what = FaultKind::NotAValue {
                    block: name.clone(),
                    is: is.to_string(),
                };
                found.push((field(), what));
            }
            Some(_) => {}
        }
        match self.not_before(place, file, block, declared, true, condition) {
            Some(NotBefore::OwnOutput) => found.push((field(), FaultKind::ConditionOnOwnOutput { block: name })),
            Some(NotBefore::Later | NotBefore::After(_)) => {
                found.push((field(), FaultKind::ConditionNotWrittenBefore { block: name }));
            }
            None => {}
        }
        found
    }

    /// Why the block, which the condition or a precondition of the cell of this file at this place reads, is not
    /// decided before the cell; `None` where it is. A block the cell itself writes is not, but where it is the cell's
    /// `condition` and the cell is the block's only writer: the cell that decides which of two cells is in charge has
    /// that answer as a condition of its own next round (design document `data-and-context`, 27), unwritten as it is
    /// before its first. Nor is a block that neither a cell before it, people nor the outside write. What people or the
    /// outside write can be written before any cell runs. A block a cell after it writes as well is, where
    /// `later_writes_allowed`: that cell's write decides again whether this one runs, a way back. A test of what stands
    /// allows none.
    fn not_before(
        &self,
        place: usize,
        file: &CellFile,
        block: &str,
        declared: &BlockDef,
        later_writes_allowed: bool,
        condition: bool,
    ) -> Option<NotBefore<'a>> {
        let later = self.uses[block].writers.iter().find(|&&(p, _)| p > place);
        let own = file.outputs.iter().any(|o| o == block);
        let only_writer =
            !declared.people && declared.outside.is_none() && self.uses[block].writers.iter().all(|&(p, _)| p == place);
        if own && condition && only_writer {
            None
        } else if own {
            Some(NotBefore::OwnOutput)
        } else if let Some(&(_, cell)) = later.filter(|_| !later_writes_allowed) {
            Some(NotBefore::After(cell))
        } else if !declared.people
            && declared.outside.is_none()
            && !self.uses[block].writers.iter().any(|&(p, _)| p < place)
        {
            Some(NotBefore::Later)
        } else {
            None
        }
    }

    /// The faults of a declared test used by the cell of this file at this place, as its condition or a precondition,
    /// each at the field that names the test, by [`Self::not_before`]; of a test of an answer, also its use as a
    /// precondition, and the cell's own questions, where the cell asks the question. A block the test reads that is not
    /// declared is the test's fault, not the cell's.
    fn check_use(
        &self,
        place: usize,
        file: &CellFile,
        test: &str,
        field: &str,
        condition: bool,
    ) -> Vec<(String, FaultKind)> {
        let mut found = Vec::new();
        let declared_test = &self.flow.tests[test];
        // The question of a test of an answer does not wait for the answer, so a precondition on it would hold the work
        // while the question says the work goes on.
        if !condition && declared_test.kind == TestKind::Answered {
            let what = FaultKind::AnswerRequired { test: test.to_string() };
            found.push((field.to_string(), what));
        }
        let later_writes_allowed = declared_test.kind != TestKind::NoneStanding;
        let reads = &declared_test.reads;
        for (i, block) in reads.iter().enumerate() {
            let Some(declared) = self.flow.blocks.get(block).filter(|_| !reads[..i].contains(block)) else {
                continue;
            };
            let (test, block) = (test.to_string(), block.clone());
            let what = match self.not_before(place, file, &block, declared, later_writes_allowed, condition) {
                Some(NotBefore::OwnOutput) => FaultKind::TestOnOwnOutput { test, block },
                Some(NotBefore::After(cell)) => FaultKind::TestWrittenAfter {
                    test,
                    block,
                    cell: cell.to_string(),
                },
                // A later verdict can replace an earlier one. Until it is written only the earlier choice counts.
                Some(NotBefore::Later) if condition && declared_test.kind == TestKind::Latest => continue,
                Some(NotBefore::Later) => FaultKind::TestNotWrittenBefore { test, block },
                None => continue,
            };
            found.push((field.to_string(), what));
        }
        // A test of an answer reads the questions of the cell its question is asked in as well: that cell would wait
        // before itself for the owner's answer, and could not run to take it.
        let asks = (declared_test.question.as_ref()).filter(|_| declared_test.kind == TestKind::Answered);
        if let Some(questions) = asks.and_then(|question| self.questions_of(&question.asked_in))
            && file.outputs.iter().any(|output| output == questions)
        {
            let what = FaultKind::TestOnOwnOutput {
                test: test.to_string(),
                block: questions.to_string(),
            };
            found.push((field.to_string(), what));
        }
        found
    }

    /// Every block, with its values and who writes and reads it.
    fn blocks(&self) -> BTreeMap<BlockId, Block> {
        let ids = |cells: &[&str]| cells.iter().map(|c| CellId(c.to_string())).collect();
        self.flow
            .blocks
            .iter()
            .map(|(name, declared)| {
                let uses = &self.uses[name.as_str()];
                let writers: Vec<&str> = uses.writers.iter().map(|&(_, id)| id).collect();
                let block = Block {
                    verifies_dispositions: declared.verifies_dispositions,
                    file: self.places.file("blocks", name),
                    values: declared.values.clone(),
                    default: declared.default.clone(),
                    what: declared.what.clone(),
                    words: declared.words.clone(),
                    words_if_marked: declared.words_if_marked.clone(),
                    shape: declared.shape.clone().map(|shape| Shape(toml::Value::Table(shape))),
                    writes: declared.writes.clone(),
                    with_nothing_but: (declared.with_nothing_but.iter())
                        .map(|(value, blocks)| (value.clone(), blocks.iter().map(|b| BlockId(b.clone())).collect()))
                        .collect(),
                    names_tree_entries: declared.names_tree_entries,
                    holds_test_results: declared.holds_test_results,
                    names_item: declared.names_item,
                    given_bytes: declared.given_bytes,
                    most_lines: declared.most_lines,
                    page: declared.page.clone(),
                    writers: Writers {
                        cells: ids(&writers),
                        people: declared.people,
                        outside: declared.outside.clone(),
                        changed_by: declared.changed_by,
                    },
                    readers: Readers {
                        cells: ids(&uses.readers),
                        conditions: ids(&uses.conditions),
                        tests: uses.tests.iter().map(|t| TestName(t.to_string())).collect(),
                        shown: declared.shown,
                    },
                    of_cell: self.own.cells.get(name).map(|id| CellId(id.clone())),
                };
                (BlockId(name.clone()), block)
            })
            .collect()
    }
}

/// What a cell takes: the blocks that run it and those it is given, each list in the order the file names them, what
/// it watches, and what its own file reads.
struct Takes {
    /// The blocks whose new version runs the cell, each once, in the order of what it watches.
    runs_on: Vec<BlockId>,
    given: Vec<Given>,
    watches: Vec<Watched>,
    reads: Vec<Taken>,
}

/// The writer of the action and its judge share one dialogue.
fn check_batch(
    root: Option<crate::Root>,
    roles: Option<&crate::source::BatchRoles>,
    flow: &Flow,
    specs: &[CellSpec],
) -> Result<(), &'static str> {
    let Some(r) = roles.filter(|_| root == Some(crate::Root::Batch)) else {
        return Err("Batch acts need a batch root and its action and approval blocks.");
    };
    let cells = flow.cells();
    let act = |name: &str| {
        specs
            .iter()
            .position(|s| s.act.as_deref() == Some(name))
            .map(|i| &cells[i])
    };
    let gather = act("gather").ok_or("Missing gather act.")?;
    let land = act("land").ok_or("Missing land act.")?;
    if !gather.runs_on.contains(&r.action) || !land.runs_on.contains(&r.approval) {
        return Err("Gather must watch the action. Land must watch the approval.");
    }
    let writer = |b: &BlockId| cells.iter().find(|c| c.agent && c.outputs.contains(b));
    let maker = writer(&r.action).ok_or("An agent must write the action.")?;
    let judge = writer(&r.approval).ok_or("An agent must write the approval.")?;
    if maker.id == judge.id
        || !judge
            .verdicts
            .get(&r.approval)
            .is_some_and(|v| maker.outputs.contains(&v.dialogue) && v.dialogue != r.action)
    {
        return Err("The judge of the action must write the approval and share a dialogue with the maker.");
    }
    Ok(())
}
