//! The definition of a flow as it is written: the text of its files, and the shape each file must have.
//!
//! A flow is a directory laid out one thing to a file: `flow.toml` for what is the flow's as a whole, and one file to
//! each cell, line, block and named test, in `cells/`, `lines/`, `blocks/` (in directories of their own, as deep as is
//! useful) and `tests/`, each named by the thing it defines. What every flow shares is beside the flows, defined once:
//! the engine's own data in `../data/`, which a flow names among those it uses, and those each cell has its own of,
//! made where a cell names them; and the sets of rules for the agents that a line names, in
//! `../agents/rules/rules.toml`. The files beside the flows that the engine says words from, every one under
//! `../agents/`, are a part of a flow's files too, so that a version of a flow keeps the words it was run with. A field a
//! file does not know is refused, so that every new kind of field is added on purpose.

use std::collections::BTreeMap;
use std::num::{NonZeroU32, NonZeroUsize};
use std::path::Path;
use std::{fs, io};

use decide::TestKind;
use serde::{Deserialize, Serialize};

use crate::agents;

/// The name of the file that holds what belongs to the flow as a whole.
pub const FLOW_FILE: &str = "flow.toml";

/// The directories of a flow, each holding the files of one kind of thing: its cells, its lines, its blocks, as deep as
/// is useful, and its named tests.
pub const CELLS_DIR: &str = "cells";
pub const LINES_DIR: &str = "lines";
pub const BLOCKS_DIR: &str = "blocks";
pub const TESTS_DIR: &str = "tests";

/// The extension of a Markdown file in the directory of a flow, as deep as is useful, which a cell's task may be written
/// in (`tasks/<name>.md`).
pub const TASK_EXTENSION: &str = "md";

/// The directory beside the flows, from a flow's directory, that holds the engine's own data, as deep as is useful:
/// each defined once for every flow, and used by a flow that names it. In its `of_a_cell/` ([`OF_A_CELL`]), each a
/// datum every cell has its own of, its file's `name` holding `{cell}`, the cell's id in small letters: such a datum is
/// made where a cell names it.
pub const DATA_DIR: &str = "../data";
pub const OF_A_CELL: &str = "of_a_cell";

/// The path, from a flow's directory, of the file beside the flows that names the sets of rules for the agents a line
/// may take: [`agents::RULES_FILE`].
pub fn rules_file() -> String {
    format!("../{}", agents::RULES_FILE)
}

/// The path, from a flow's directory, of the file beside the flows of the design tree's rules as the engine carries
/// them, which names the kinds of the tree's entries a line may take whole: [`agents::TREE_FILE`] in `agents/`.
pub fn tree_file() -> String {
    format!("../{}/{}", agents::AGENTS_DIR, agents::TREE_FILE)
}

/// The path, from a flow's directory, of the file beside the flows that says why a work waits on the owner and why the
/// engine paused a work: [`agents::WAITS_FILE`] in `agents/`.
pub fn waits_file() -> String {
    format!("../{}/{}", agents::AGENTS_DIR, agents::WAITS_FILE)
}

/// The path, from a flow's directory, of the file beside the flows of what the engine itself asks the owner, whose
/// question of a protected change has a name no test of an answer may give: [`agents::ASKS_FILE`] in `agents/`.
pub fn asks_file() -> String {
    format!("../{}/{}", agents::AGENTS_DIR, agents::ASKS_FILE)
}

/// The path, from a flow's directory, of the file beside the flows of what the engine's act of this name writes:
/// `agents/acts/<act>.toml`. Where it says `ends_work = true`, a cell the act carries out ends its work as its run
/// finishes; where it says nothing of it, or the flow's files hold no such file, the act ends no work.
pub fn act_file(act: &str) -> String {
    format!("../{}/{}/{act}.toml", agents::AGENTS_DIR, agents::ACTS_DIR)
}

/// The text of a flow's files.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Source {
    /// The text of `flow.toml`.
    pub flow: String,
    /// The text of each cell's file, by the cell's id: the file's name without `.toml`.
    pub cells: BTreeMap<String, String>,
    /// The text of each of its files but `flow.toml` and its cells', and of each file beside the flows that it may use,
    /// by its path from the flow's directory: `lines/<name>.toml`, `blocks/.../<name>.toml`, `tests/<name>.toml`,
    /// `../data/.../<name>.toml` and each file under `../agents/` ([`agents::read_files`]), among them [`rules_file`]
    /// and [`waits_file`].
    pub files: BTreeMap<String, String>,
}

/// Reads the flow in this directory: `flow.toml`; each `.toml` file directly in `cells/`, `lines/` and `tests/`; each in
/// `blocks/` and `../data/` or in a directory in them; each `.toml` and `.md` file under `../agents/`, where there is
/// such a directory; and each Markdown file in it, as deep as is useful, a task may be written in. Other files and
/// directories are not read.
pub fn read(dir: &Path) -> io::Result<Source> {
    let mut source = Source {
        flow: fs::read_to_string(dir.join(FLOW_FILE))?,
        ..Source::default()
    };
    for (sub, deep) in [
        (CELLS_DIR, false),
        (LINES_DIR, false),
        (BLOCKS_DIR, true),
        (TESTS_DIR, false),
        (DATA_DIR, true),
    ] {
        let at = dir.join(sub);
        if at.is_dir() {
            for (path, text) in files(&at, "toml", deep)? {
                source.add(&format!("{sub}/{path}"), text);
            }
        }
    }
    // Beside the flows: the directory that holds this one holds `agents/`. A directory that has none is read without.
    let beside = dir.join("..");
    if beside.join(agents::AGENTS_DIR).is_dir() {
        let held = agents::read_files(&beside).map_err(io::Error::other)?;
        for (path, text) in held {
            source.add(&format!("../{path}"), text);
        }
    }
    for (path, text) in files(dir, TASK_EXTENSION, true)? {
        source.add(&path, text);
    }
    Ok(source)
}

/// The text of each file in this directory whose name ends in this extension, and, where `deep`, of each in the
/// directories in it, by its path from it.
fn files(dir: &Path, extension: &str, deep: bool) -> io::Result<Vec<(String, String)>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        let within = deep && path.is_dir();
        if !within && !(path.is_file() && path.extension().is_some_and(|e| e == extension)) {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("a file's name in {} is not UTF-8", dir.display()),
            ));
        };
        if within {
            for (inner, text) in self::files(&path, extension, true)? {
                files.push((format!("{name}/{inner}"), text));
            }
        } else {
            files.push((name.to_string(), fs::read_to_string(&path)?));
        }
    }
    Ok(files)
}

impl Source {
    /// The flow's files, each by its path from the flow's directory and its text, in the order of the paths.
    pub fn files(&self) -> Vec<(String, String)> {
        let mut files: Vec<(String, String)> = std::iter::once((FLOW_FILE.to_string(), self.flow.clone()))
            .chain((self.cells.iter()).map(|(id, text)| (format!("{CELLS_DIR}/{id}.toml"), text.clone())))
            .chain(self.files.iter().map(|(path, text)| (path.clone(), text.clone())))
            .collect();
        files.sort();
        files
    }

    /// Keeps a file, by its path from the flow's directory, where it is one that a flow is made of.
    fn add(&mut self, path: &str, text: String) {
        match kept(path) {
            Some(Kept::Cell(id)) => {
                self.cells.insert(id.to_string(), text);
            }
            Some(Kept::File) => {
                self.files.insert(path.to_string(), text);
            }
            None => {}
        }
    }
}

/// What a file of a flow is kept as.
enum Kept<'a> {
    /// The file of the cell of this id.
    Cell(&'a str),
    /// Another file of the flow, kept by its path.
    File,
}

/// What a file of a flow is kept as, by its path from the flow's directory; none where it is none that the flow is made
/// of.
fn kept(path: &str) -> Option<Kept<'_>> {
    // A Markdown file in the flow's directory, as deep as it is, which a task may be written in.
    if !path.starts_with("../") && path.ends_with(&format!(".{TASK_EXTENSION}")) {
        return Some(Kept::File);
    }
    // A file beside the flows that the engine says words from.
    if path.starts_with(&format!("../{}/", agents::AGENTS_DIR)) {
        return Some(Kept::File);
    }
    let (dir, name) = path.rsplit_once('/')?;
    let stem = name.strip_suffix(".toml")?;
    let under = |root: &str| dir == root || dir.starts_with(&format!("{root}/"));
    if dir == CELLS_DIR {
        Some(Kept::Cell(stem))
    } else if dir == LINES_DIR || dir == TESTS_DIR || under(BLOCKS_DIR) || under(DATA_DIR) {
        Some(Kept::File)
    } else {
        None
    }
}

/// The flow as the compiler holds it: what `flow.toml` says of the flow as a whole, with the lines, blocks and named
/// tests gathered from the files of their own.
#[derive(Clone, Debug)]
pub struct FlowDef {
    /// The flow's name.
    pub name: String,
    /// The ids of the cells, in the order the walk takes them.
    pub order: Vec<String>,
    /// The limits of everything that repeats, for each cell that sets none of its own.
    pub limits: LimitsFile,
    /// The lines: the cells of a work that share one session.
    pub lines: BTreeMap<String, LineFile>,
    /// Every block of a work's state.
    pub blocks: BTreeMap<String, BlockDef>,
    /// The named tests the cells use, by name.
    pub tests: BTreeMap<String, TestFile>,
    /// The groups of the flow's blocks, by name, each with its blocks: a cell watches or reads a group by its name, a
    /// new version of any of its blocks being new to a cell that watches it.
    pub groups: BTreeMap<String, Vec<String>>,
    /// The cell in whose questions the engine asks what it asks of a work, as `flow.toml` names it; none where it names
    /// none.
    pub engine_asks_in: Option<String>,
    /// The table of earlier ids, as `flow.toml` writes it.
    pub earlier_ids: Vec<RenumberingFile>,
    /// When a work of the flow leads the merge queue, as `flow.toml` says.
    pub merge_first: Option<MergeFirstFile>,
}

/// `[merge_first]` of `flow.toml`: when a work that main keeps sending back leads the next lot it waits for.
#[derive(Clone, Debug, Deserialize)]
pub struct MergeFirstFile {
    /// How many times main must fail to merge into its branch, after `done`, before it leads.
    pub conflicts: i64,
    /// The verdict that says its content is done: a block of the flow and the value it says it with.
    pub done: DoneFile,
}

/// A block and a value of it.
#[derive(Clone, Debug, Deserialize)]
pub struct DoneFile {
    pub block: String,
    pub value: String,
}

/// The agent outputs the batch acts consume, independent of watch order.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct BatchRoles {
    pub action: decide::BlockId,
    pub referral: decide::BlockId,
    pub approval: decide::BlockId,
}

/// `flow.toml`: what is the flow's as a whole. Its lines, blocks and named tests are each in a file of its own.
#[derive(Clone, Debug, Deserialize)]
pub struct FlowFile {
    /// The flow's name.
    pub name: String,
    /// The ids of the cells, in the order the walk takes them.
    pub order: Vec<String>,
    /// The limits of everything that repeats, for each cell that sets none of its own.
    pub limits: LimitsFile,
    /// The engine's own data the flow uses, each by its name: a file of `../data/` of that name defines it, and none of
    /// the flow's own blocks has the name.
    #[serde(default)]
    pub data: Vec<String>,
    /// The tools of the engine's that every agent cell of the flow may ask for in its return, by name, each a tool the
    /// engine has: the form of a return is the same for every cell of the flow, so a cell of a flow that names them
    /// names none of its own.
    #[serde(default)]
    pub tools: Vec<String>,
    /// The groups of the flow's blocks, by a name no block, datum or other group has, each with its blocks as the flow
    /// names them: a cell watches or reads a group by its name, a new version of any of its blocks being new to a cell
    /// that watches it.
    #[serde(default)]
    pub groups: BTreeMap<String, Vec<String>>,
    /// What the item's card shows the owner of the work, in this order: data of the flow, each by its name, parts the
    /// page shows of every work, each by its name in [`CardPart`], and sections, each a table of a title and the data
    /// drawn in it. The page shows what this names, and names no datum of its own.
    #[serde(default)]
    pub card: Vec<CardFileEntry>,
    /// The cell in whose questions the engine asks what it asks of a work, such as whether a change of a file the
    /// project protects may merge: one that can change the work as the answer asks, and can be spoken to (design
    /// document `data-and-context`, 34). None where the flow names none.
    pub engine_asks_in: Option<String>,
    /// What every agent cell of the flow reads beside what its own file names, given it first.
    #[serde(default)]
    pub every_agent: EveryAgentFile,
    /// The table of earlier ids: each time cells were numbered anew, oldest first (principle `cell-numbering`). Only
    /// added to.
    #[serde(default)]
    pub earlier_ids: Vec<RenumberingFile>,
    /// The role the flow gives its root. The project can have one of each.
    #[serde(default, deserialize_with = "crate::source::root_role")]
    pub root: Option<crate::Root>,
    pub batch: Option<BatchRoles>,
    /// A return of the flow may name, in `waits_for_questions`, questions its cell waits for. A flow that does not say
    /// so has no such field in its returns.
    #[serde(default)]
    pub named_waits: bool,
    /// How many hours apart the engine tells a work of the flow that keeps what happened in its project which items of
    /// the project are on hold, counted from the latest policy the work adopted (decision
    /// `the-architect-looks-at-the-holds-again`). None where the flow says none, and no such entry is written.
    pub holds_review_hours: Option<i64>,
    /// When a work of the flow that main keeps sending back merges before the others of its project; none where the
    /// flow says none, and no work does.
    pub merge_first: Option<MergeFirstFile>,
}

/// A part the page shows of every work, whatever its flow, that an item's card may name beside the flow's data: the
/// card names it by [`CardPart::MARK`] and a word, and names no other part.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CardPart {
    /// What the work did: its runs that did something, newest first, each with what woke it and what it did.
    Did,
    /// The item's talk between the owner and the architect.
    Talk,
}

impl CardPart {
    /// Every part, in the order of their names.
    pub const ALL: [CardPart; 2] = [CardPart::Did, CardPart::Talk];

    /// The names of the parts a card could name before that the page shows no more: what the work does now (`@now`),
    /// whose round and state the window's head says, and every round it ran (`@rounds`), which what it did took the
    /// place of. An outline kept while a card named one reads it as naming nothing, so that the work it was kept for
    /// still reads (principle the-past-as-it-ran); a flow that names one now is refused, as any name of no part is.
    pub const RETIRED: [&str; 2] = ["@now", "@rounds"];

    /// What a name on the card begins with where it names a part: one that begins with it is read as a part, never as
    /// a datum.
    pub const MARK: char = '@';

    /// The part's name, as the card writes it.
    pub fn name(self) -> &'static str {
        match self {
            CardPart::Did => "@did",
            CardPart::Talk => "@talk",
        }
    }

    /// The part of this name, as the card writes it; none where it names none.
    pub fn named(name: &str) -> Option<CardPart> {
        CardPart::ALL.into_iter().find(|part| part.name() == name)
    }
}

/// A renumbering of the table of earlier ids, as `flow.toml` writes it: each cell whose id changed, by the id it had,
/// with the id it took, and each cell taken out, by the id it had.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct RenumberingFile {
    #[serde(default)]
    pub ids: BTreeMap<String, String>,
    #[serde(default)]
    pub taken_out: Vec<String>,
}

/// What every agent cell of a flow reads, as its `flow.toml` writes it: each the engine's datum the flow names in
/// `data`, or `{each}_` and the rest of the name of a datum each cell has its own of (`../data/of_a_cell/`), standing
/// for that datum of each cell that has one. A cell watches or reads a datum this names only once, as its own file
/// names it where it does.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct EveryAgentFile {
    /// The data every agent cell is given that run nothing, in the order named.
    #[serde(default)]
    pub reads: Vec<String>,
    /// The kind each is given in, by its name as written.
    #[serde(default)]
    pub kinds: BTreeMap<String, InputKind>,
}

/// The limits as written. They are read as any whole number so that one that is not positive is a fault of the
/// definition, not of its shape.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct LimitsFile {
    /// How many times in a row one cell may send a cell back, as a way round, before the work waits for the owner.
    pub runs: i64,
    /// How often a return may be sent back within one run.
    pub returns: i64,
    /// How many calls one run may make.
    pub calls: i64,
    /// How many returns in a row, each asking for no call, may leave the same versions of what runs a cell undealt
    /// with, nothing new coming, before the work waits for the owner instead of entering the cell again.
    pub leaves: i64,
}

/// The file of a line, `lines/<name>.toml`.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct LineFile {
    /// The line's agents only read: they edit no file and change nothing of the repository. A line that writes code,
    /// tests or anything else it commits leaves it out.
    #[serde(default)]
    pub reads_only: bool,
    /// The line's agents change only the project's tests, the files `paths` of `[tests]` in the project's declaration
    /// matches: a round of the line is sent back for any other file its run changed. A line that writes anything else
    /// leaves it out.
    #[serde(default)]
    pub tests_only: bool,
    /// The line's work follows the head of main and has no branch of its own: its agents are told that the directory
    /// they work in holds main's latest commit. A line whose work has a branch leaves it out.
    #[serde(default)]
    pub follows_main: bool,
    /// Allow a level to start fresh between runs at `new_session_at`. Without a limit, the line
    /// keeps its session through compaction. The program can still compact during a round.
    #[serde(default)]
    pub anew_at_limit: bool,
    /// How many levels above its item's level the line's file writes, as written; none where it is left out. It is not
    /// the level a round really runs at: the work's `cell_level` and `raise` say that.
    #[serde(default)]
    pub levels_above: u32,
    /// The sets of rules for the agents that the system prompt of the line's session holds, each by its name in
    /// [`agents::RULES_FILE`], in the order they stand in it; none where it is left out. The rest of the system
    /// prompt, but the files of the design tree the line takes whole (`entry_kinds`), is the same for every line, and
    /// is said beside the flows.
    #[serde(default)]
    pub rules: Vec<String>,
    /// The kinds of the design tree's entries, each by its name in [`agents::TREE_FILE`], whose files the system prompt
    /// of the line's session holds whole, read from the work's directory, in the order named: every Markdown file under
    /// the kind's directory of the project's tree; none where it is left out. A line whose agents are to know every
    /// rule of the project at once, such as its principles, names their kind here.
    #[serde(default)]
    pub entry_kinds: Vec<String>,
}

/// The value of `from` that says the owner writes a block, by the owner's acts on the page; any other value names a
/// source outside the work. The two stay apart because a paused work still lets through what the owner writes, and
/// nothing a source outside writes.
pub const OWNER: &str = "owner";

/// Which of the engine's acts under way a new version of a block stops, as its file's `stops_acts` says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StopsActs {
    /// None: the key is left out, or says `false`.
    #[default]
    None,
    /// Every act (`true`).
    Every,
    /// A lot's check that has no verdict yet (`"lot_check"`).
    LotCheck,
}

impl<'de> Deserialize<'de> for StopsActs {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Said;
        impl serde::de::Visitor<'_> for Said {
            type Value = StopsActs;

            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("true, false or \"lot_check\"")
            }

            fn visit_bool<E: serde::de::Error>(self, every: bool) -> Result<StopsActs, E> {
                Ok(if every { StopsActs::Every } else { StopsActs::None })
            }

            fn visit_str<E: serde::de::Error>(self, value: &str) -> Result<StopsActs, E> {
                match value {
                    "lot_check" => Ok(StopsActs::LotCheck),
                    other => Err(E::invalid_value(serde::de::Unexpected::Str(other), &self)),
                }
            }
        }
        deserializer.deserialize_any(Said)
    }
}

/// A block as the compiler holds it, from the file of its own or of the engine's own data.
#[derive(Clone, Debug, Default)]
pub struct BlockDef {
    /// The values of a block that is a choice; a block with none is not one.
    pub values: Option<Vec<String>>,
    /// People write the block.
    pub people: bool,
    /// The source outside the work that writes the block, where one does: a name of a source the engine has.
    pub outside: Option<String>,
    /// The owner's page reads the block, so it needs no other reader.
    pub shown: bool,
    /// Of a choice, the value it counts as before anyone has written it, wherever a cell's `when` or `requires` or a
    /// named test reads it: one of its values. None where it has no value until it is written.
    pub default: Option<String>,
    /// What the block is, in a sentence, for whoever reads the flow: the owner's page shows it with the block and with
    /// each cell that reads or writes it.
    pub what: Option<String>,
    /// What a cell that writes the block is told of writing it, after the list of what it returns.
    pub words: Option<String>,
    /// What a cell that writes the block is told after those words, where it also has a block it must hand in every
    /// time.
    pub words_if_marked: Option<String>,
    /// The shape a return holds the block to, where it is neither a text nor a choice.
    pub shape: Option<toml::Table>,
    /// Of a block a source of the engine's writes, what it writes: each text by its name, in the order written, a
    /// `{name}` in it a place the engine fills in a run.
    pub writes: Texts,
    /// Of a block a source outside the work writes, who changes what it writes by their acts, where only one does.
    pub changed_by: Option<ChangedBy>,
    /// Of a block a source outside the work writes, each version of it is an entry beside those before it, which
    /// replaces none: it is a record of entries.
    pub records_entries: bool,
    /// Of a block a source outside the work writes, its entries are waits whose disposition the engine verifies, as
    /// the declaration of the block says.
    pub verifies_dispositions: bool,
    /// Of a block a source outside the work writes, a new version of it is the owner turning to the cells it runs.
    pub interrupts: bool,
    /// Of a block a source outside the work writes, a new version of it is put into a round under way of a cell it
    /// runs.
    pub put_in: bool,
    /// Of a block a source outside the work writes, each version of it names an item, in the place `{item}` of the text
    /// the source writes it in: a round given a version new to its cell is given the item whole after it.
    pub names_item: bool,
    /// The most bytes of one version of the block a message gives, where its file says (`given_bytes`).
    pub given_bytes: Option<NonZeroUsize>,
    /// The most lines a version of the block holds, where its file says (`most_lines`): a return that writes it in
    /// more is sent back. Only a text, no choice and no block of a shape of its own, takes one.
    pub most_lines: Option<NonZeroUsize>,
    /// Of a block a source outside the work writes, which of the engine's acts under way a new version of it stops.
    pub stops_acts: StopsActs,
    /// Of a choice a source outside the work writes, that while its latest value is not its default the work begins no
    /// round of an agent's cell, nor any round at all before it has begun one of a cell that takes a slot, but to answer
    /// the owner's words to a cell that has run.
    pub holds_rounds: bool,
    /// Of a choice, by a value of it, the other blocks a return that writes it with that value may hold, and no more
    /// of what its cell may write; none where it says none.
    pub with_nothing_but: BTreeMap<String, Vec<String>>,
    /// Its lines name entries of the project's design tree, one to a line, as the tree's format (`agents/tree.toml`)
    /// refers to one: a return that writes it is sent back for a line that names none the tree on the work's branch
    /// holds, and a round is given each entry named whole in place of the names, as the tree's latest version has it.
    pub names_tree_entries: bool,
    /// Its text is what the project's CI found of the tests, as the words of the tool `run_tests` write a result
    /// (`[result]` of its file): a round is given each test's output cut as those words say, the records keeping it
    /// whole.
    pub holds_test_results: bool,
    /// What the owner's page says of the block in place of the words it says of every block (`[page]`).
    pub page: BlockPage,
}

/// Who changes what a source outside the work writes of a block, by their acts: the owner, as the record of the
/// questions changes only as the owner answers them, so that a precondition that reads the block waits on the owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangedBy {
    Owner,
}

/// A block as written in a file of a flow's `blocks/`, or, of the engine's own data, in a file of `../data/`: who
/// writes it from outside the cells is said by one key, `from`.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct BlockFile {
    /// The values of a block that is a choice; a block with none is not one.
    pub values: Option<Vec<String>>,
    /// Who writes the block from outside the cells, where anyone does: [`OWNER`], or a name of a source outside the
    /// work that the engine has.
    pub from: Option<String>,
    /// The owner's page reads the block, so it needs no other reader.
    #[serde(default)]
    pub shown: bool,
    /// Of a choice, the value it counts as before anyone has written it, wherever a cell's `when` or `requires` or a
    /// named test reads it: one of its values. None where it has no value until it is written.
    pub default: Option<String>,
    /// What the block is, in a sentence, for whoever reads the flow: the owner's page shows it with the block and with
    /// each cell that reads or writes it.
    pub what: Option<String>,
    /// What a cell that writes the block is told of writing it, after the list of what it returns.
    pub words: Option<String>,
    /// What a cell that writes the block is told after those words, where it also has a block it must hand in every
    /// time.
    pub words_if_marked: Option<String>,
    /// The shape a return holds the block to, where it is neither a text nor a choice.
    pub shape: Option<toml::Table>,
    /// Of a block a source of the engine's writes, what it writes: each text by its name, in the order written, a
    /// `{name}` in it a place the engine fills in a run. The words are the flow's, so the code holds none of them.
    #[serde(default)]
    pub writes: Texts,
    /// Of a block a source outside the work writes, who changes what it writes by their acts, where only one does: the
    /// owner, so that a precondition that reads it waits on the owner.
    pub changed_by: Option<ChangedBy>,
    /// Of a block a source outside the work writes, each version of it is an entry beside those before it, which
    /// replaces none, as a cell's words and its questions are: it is a record of entries, which a cell may be given as
    /// its latest entries (`latest_entries`) or as the entries new to the cell (`new_entries`). A block that leaves it
    /// out is no record.
    #[serde(default)]
    pub records_entries: bool,
    /// The entries of this block are waits whose disposition the engine verifies: a verified disposition of one ends
    /// a streak of calls, and a return of the cell that names the block as dealt with while an entry the run was given
    /// still stands with no disposition is sent back, where the architects answer. A block that leaves it out has no
    /// entry so checked. Its text writes the entry's reference as its first line.
    #[serde(default)]
    pub verifies_dispositions: bool,
    /// Of a block a source outside the work writes, a new version of it is the owner turning to the cells it runs, as
    /// the owner's words to a cell and an answer are: it stops a round under way of a cell after the one it runs,
    /// enters a cell that waits for the results of its calls or for the answer to its question, and is answered while
    /// the work is paused. A block that leaves it out reaches the cells it runs at their next round.
    #[serde(default)]
    pub interrupts: bool,
    /// Of a block a source outside the work writes, a new version of it is put into a round under way of a cell it
    /// runs, after the round's next use of a tool, as a message reaches its line as soon as it can: where the round
    /// holds every earlier version and the work is not paused or the version is the owner's. A block that leaves it out
    /// reaches a round under way only where it `interrupts`, and else the cells it runs at their next round.
    #[serde(default)]
    pub put_in: bool,
    /// Of a block a source outside the work writes, each version of it names an item, in the place `{item}` of a text
    /// of its `writes`, as each entry of the owner's words in the talks of a project's items names the item: a round
    /// given a version new to its cell is given after it the item whole, as the view `item` of the tool `look` gives it
    /// as the round is handed out. A block that leaves it out is given as it is.
    #[serde(default)]
    pub names_item: bool,
    /// The most bytes of one version of the block a message gives, its beginning and its end where it is longer, in
    /// place of the bound of every block (`[bound] content_bytes`) where this is the smaller. A version is kept whole,
    /// and the tool `version` gives it as it gives any. A block that leaves it out is given by the bound of every block.
    #[serde(default)]
    pub given_bytes: Option<NonZeroUsize>,
    /// The most lines a version of the block holds, counted after the whitespace at its end is cut, blank lines among
    /// them: a return that writes it in more is sent back, saying how many lines over, so that a text read again and
    /// again, as the architect's notes are at every round, does not grow with the work (principle
    /// what-grows-is-read-in-bounded-parts). Only a text takes one: no choice, and no block of a shape of its own. A
    /// block that leaves it out holds any number.
    #[serde(default)]
    pub most_lines: Option<NonZeroUsize>,
    /// Of a block a source outside the work writes, that a new version of it stops a round under way of an act of the
    /// engine's at a cell it is new to, or at a cell after one it is new to, so that the act begins again on it: of
    /// every act (`true`), what the act was doing being for what the version before said, or only of a lot's check
    /// with no verdict yet (`"lot_check"`), the work then not merging with that lot.
    #[serde(default)]
    pub stops_acts: StopsActs,
    /// Of a choice a source outside the work writes, that while its latest value is not its default the work begins no
    /// round of an agent's cell, nor any round at all before it has begun one of a cell that takes a slot, but to answer
    /// the owner's words to a cell that has run: as the item's hold and the running scope hold a work back.
    #[serde(default)]
    pub holds_rounds: bool,
    /// Of a choice, by a value of it, the other blocks a return that writes it with that value may hold, and no more
    /// of what its cell may write, its questions and its words among them; none where it says none.
    #[serde(default)]
    pub with_nothing_but: BTreeMap<String, Vec<String>>,
    /// Its lines name entries of the project's design tree, one to a line, as the tree's format (`agents/tree.toml`)
    /// refers to one: a return that writes it is sent back for a line that names none the tree on the work's branch
    /// holds, and a round is given each entry named whole in place of the names, as the tree's latest version has it.
    #[serde(default)]
    pub names_tree_entries: bool,
    /// Its text is what the project's CI found of the tests, as the words of the tool `run_tests` write a result
    /// (`[result]` of its file): a round is given each test's output cut as those words say, the records keeping it
    /// whole.
    #[serde(default)]
    pub holds_test_results: bool,
    /// What the owner's page says of the block in place of the words it says of every block (`[page]`); a block that
    /// leaves it out is said in those.
    #[serde(default)]
    pub page: BlockPage,
}

/// What the owner's page says of a block in place of the words it says of every block, as the block's file writes it
/// (`[page]`), so that the page names no block (principle engine-knows-no-cell) and shows the words as the file writes
/// them (principle definitions-shown-as-written).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlockPage {
    /// What it says of a run's write of the block, among what the run did; none where the page says the block's name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub written: Option<PageWritten>,
    /// What it says of the version of the block it shows, in a section of the item's card, [`AGE_PLACE`] standing for
    /// how long ago it was written; none where it says who wrote it and when.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// What its button that shows the block's earlier versions says, [`COUNT_PLACE`] standing for how many there are;
    /// none where it says the words it says of every block.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub earlier: Option<String>,
}

/// How many lines a text holds, as a block's `most_lines` counts them: after the whitespace at its end is cut, blank
/// lines among them. One rule, which the check of a return and the owner's page both read.
pub fn lines(text: &str) -> usize {
    text.trim_end().lines().count()
}

/// What stands, in the words a block's file gives the page (`[page] version`), for how long ago the version was written.
pub const AGE_PLACE: &str = "age";

/// What stands, in the words a block's file gives the page (`[page] earlier`), for how many earlier versions there are.
pub const COUNT_PLACE: &str = "n";

impl BlockPage {
    /// Whether it says nothing in place of the words the page says of every block.
    pub fn is_empty(&self) -> bool {
        self.written.is_none() && self.version.is_none() && self.earlier.is_none()
    }

    /// Each of its words by its key, with the places the key fills: what the compiler checks of them.
    pub fn words(&self) -> Vec<(&'static str, &str, &'static [&'static str])> {
        let mut words = Vec::new();
        if let Some(written) = &self.written {
            words.push(("written.words", written.words.as_str(), &[][..]));
        }
        if let Some(version) = &self.version {
            words.push(("version", version.as_str(), &[AGE_PLACE][..]));
        }
        if let Some(earlier) = &self.earlier {
            words.push(("earlier", earlier.as_str(), &[COUNT_PLACE][..]));
        }
        words
    }
}

/// What the owner's page says of a run's write of a block, as the block's file writes it (`[page.written]`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PageWritten {
    /// The words it is said in, in place of the block's name.
    pub words: String,
    /// Whether it is one of the big things a run did, which the page draws with its words semibold, all of them, as the
    /// drawing of the architect's Item tab the owner approved draws "Proposed a new policy".
    #[serde(default)]
    pub big: bool,
}

/// Who writes a block from outside the cells, as `from` says it: whether the owner does, and the source outside the
/// work that does, where one does.
pub fn who_writes(from: Option<&str>) -> (bool, Option<String>) {
    match from {
        Some(OWNER) => (true, None),
        Some(source) => (false, Some(source.to_string())),
        None => (false, None),
    }
}

impl From<BlockFile> for BlockDef {
    fn from(block: BlockFile) -> Self {
        let (people, outside) = who_writes(block.from.as_deref());
        BlockDef {
            values: block.values,
            people,
            outside,
            shown: block.shown,
            default: block.default,
            what: block.what,
            words: block.words,
            words_if_marked: block.words_if_marked,
            shape: block.shape,
            writes: block.writes,
            changed_by: block.changed_by,
            records_entries: block.records_entries,
            verifies_dispositions: block.verifies_dispositions,
            interrupts: block.interrupts,
            put_in: block.put_in,
            names_item: block.names_item,
            given_bytes: block.given_bytes,
            most_lines: block.most_lines,
            stops_acts: block.stops_acts,
            holds_rounds: block.holds_rounds,
            with_nothing_but: block.with_nothing_but,
            names_tree_entries: block.names_tree_entries,
            holds_test_results: block.holds_test_results,
            page: block.page,
        }
    }
}

/// A named test as written: a test of the blocks of the work itself.
#[derive(Clone, Debug, Deserialize)]
pub struct TestFile {
    /// The words shown for the test.
    pub says: String,
    /// How the blocks it reads make it hold: `all`, `any`, `none`, `none_standing`, `any_content`, `all_content` or
    /// `answered`; another is refused.
    pub kind: TestKind,
    /// The blocks it reads: each a choice, or, of a test of content or of an answer, any block.
    pub reads: Vec<String>,
    /// The value it looks for in each block it reads; none of a test of content or of an answer, which look for no
    /// value.
    pub is: Option<String>,
    /// Of a test of an answer, `answered`, the question whose answer it looks for; none of every other kind.
    pub question: Option<QuestionFile>,
}

/// The question a test of an answer reads, as its file writes it: the question's name, the cell in whose questions it
/// is asked (`asked_in`), the option, counted from one, that the owner's answer takes, and the words the engine asks it
/// in: what it asks, `ask`, and its options, each what the work does by it and what follows from it. The engine asks
/// it, never the cell's agent (design document `data-and-context`, 34). The option is read as any whole number, and the
/// words as written or not, so that an option that is none of the question's and words left out are faults of the
/// definition, not of its shape.
#[derive(Clone, Debug, Deserialize)]
pub struct QuestionFile {
    pub name: String,
    pub asked_in: String,
    pub option: i64,
    pub ask: Option<String>,
    pub options: Option<Vec<agents::AskOption>>,
}

/// The file of one cell.
#[derive(Clone, Debug, Deserialize)]
pub struct CellFile {
    /// What the cell is called on the chart.
    pub title: String,
    /// Who carries the cell out.
    pub kind: Kind,
    /// The line whose session an agent cell runs in.
    pub line: Option<String>,
    /// Handle previously accepted messages when the line's ordinary cells no longer apply.
    /// This task can only read the worktree.
    #[serde(default)]
    pub messages_only: bool,
    /// What an agent cell's agent is told to do: the cell's task, written in place or in a file of its own.
    pub task: Option<Task>,
    /// The act of the engine's own that carries out an engine cell: a name of an act the engine has.
    pub act: Option<String>,
    /// When the cell runs at all: every key holds; with none it always may.
    pub when: Option<Keys>,
    /// What must hold before the cell: every key; the work waits before the cell while one does not.
    pub requires: Option<Keys>,
    /// What runs the cell, by its data: each datum, or group of the flow's blocks, whose version new to the cell runs
    /// it, by its name, in the order it names them (design document `data-and-context`, 5, 12).
    #[serde(default)]
    pub watches: Vec<String>,
    /// The data the cell is given that run nothing, each a datum or a group by its name, in the order it names them, none
    /// it watches. Only an agent cell is given data.
    #[serde(default)]
    pub reads: Vec<String>,
    /// What the cell does when a datum or group it watches is new, by its name: each among `watches`.
    #[serde(default, rename = "do")]
    pub does: BTreeMap<String, String>,
    /// The kind the cell is given each block it watches or reads in, by the block's name, a group's each by its own:
    /// what its session must hold of it.
    #[serde(default)]
    pub kinds: BTreeMap<String, InputKind>,
    /// The blocks the cell may write.
    #[serde(default)]
    pub outputs: Vec<String>,
    /// The blocks among its outputs that every hand-in of the cell includes.
    #[serde(default)]
    pub must_write: Vec<String>,
    /// The blocks that say what the work is where the host of the project's repository shows the work, as the body of
    /// its pull request, whether or not they run the cell; an engine cell's act reads them.
    #[serde(default)]
    pub describes: Vec<String>,
    /// The block whose first line names the work's merge where the host shows it, as the title of its pull request
    /// and of the commit the merge makes; the act of an engine cell that merges reads it.
    pub named_by: Option<String>,
    /// How many times in a row one cell may send this cell back, if not the flow's limit.
    pub limit: Option<i64>,
    /// Whether the work's branch takes the latest main in as the agent cell's first run starts. As a later run starts,
    /// but one entered for the results of calls, main is only tried for a conflict, which the run is told.
    #[serde(default)]
    pub takes_main: bool,
    /// Whether the cell takes the turn of its work's project: the works of a project take turns at the cells that
    /// say so, a lot of them at a time, from its first round of such a cell while its walk stays at them.
    #[serde(default)]
    pub takes_turn: bool,
    /// Whether each round of an agent cell takes one of the slots of its work's project: it does unless the cell says
    /// `takes_slot = false`. An engine cell's act takes none, whatever it says.
    #[serde(default = "takes_a_slot")]
    pub takes_slot: bool,
    /// What the cell gathers before it runs, where it gathers: new versions of these data wait until enough have come,
    /// or the earliest has waited long enough, or something else new runs the cell.
    pub gathers: Option<GathersFile>,
    /// The tools of the engine's that an agent cell may ask for in its return, by name, each a tool the engine has.
    #[serde(default)]
    pub tools: Vec<String>,
    /// The name of the question in which an agent cell asks how its work is to be split, one of the questions of its
    /// own: the flow names it, so that the engine's code names no question (principle engine-knows-no-cell). None
    /// where the cell asks no such question.
    pub split_question: Option<String>,
}

/// What a cell's file that says nothing of `takes_slot` says: each round of an agent cell takes a slot.
fn takes_a_slot() -> bool {
    true
}

/// What a cell gathers before it runs, as its file's `[gathers]` writes it.
#[derive(Clone, Debug, Deserialize)]
pub struct GathersFile {
    /// The data it gathers, each a datum it watches, by its name.
    pub data: Vec<String>,
    /// How long the earliest new version of them waits at most before the cell runs: a time such as `10m`.
    pub wait: String,
    /// How many new versions of them, all together, run the cell at once.
    pub versions: i64,
}

/// What the context of a cell's session must hold of a block it is given when the cell runs. A kind is written by its
/// name, and one that counts by its name and the count, as `{ latest_entries = 20 }`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum InputKind {
    /// Only the latest version.
    Latest,
    /// The version the cell last worked from and the latest, so that the agent sees what changed between them.
    LastAndLatest,
    /// Every version.
    All,
    /// The latest so many versions of a record of entries, each an entry beside those before it, as a cell's words
    /// are: so that what a work that never ends gives a round stays bounded.
    LatestEntries(NonZeroU32),
    /// Of a record of entries the cell watches, each version new to the cell, later than the one it last worked from,
    /// up to so many: the earliest of them where more are new, a run being told of those alone, so that dealing with
    /// the datum consumes those and the later ones run the cell again, the round being told how many wait. So a cell
    /// that deals with every entry is given each, oldest first, however many came while it did not run, and what a
    /// round is given stays bounded.
    NewEntries(NonZeroU32),
    /// Of a cell's questions, each question that stands with no answer, and each answered since the version the cell
    /// last worked from: its latest version and the answer. A question answered before that version is not given again.
    OpenAndNewlyAnswered,
    /// Of a cell's questions, each question as it stands and each answer given: its latest version, and each version of
    /// it that was answered with the last answer to it, a question the engine asked given without its file differences
    /// once answered. A version replaced or withdrawn before it was answered is not given.
    OpenAndAnswered,
}

impl<'de> Deserialize<'de> for InputKind {
    /// Read counted kinds as fields so the strict reader can name extra keys in their table.
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        use serde::de::{Error, MapAccess, Visitor, value::MapAccessDeserializer};

        #[derive(Deserialize)]
        struct Counts {
            latest_entries: Option<NonZeroU32>,
            new_entries: Option<NonZeroU32>,
        }

        struct NameOrCount;
        impl<'de> Visitor<'de> for NameOrCount {
            type Value = InputKind;

            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("an input kind name or a table with one entry count")
            }

            fn visit_str<E: Error>(self, name: &str) -> Result<InputKind, E> {
                match name {
                    "latest" => Ok(InputKind::Latest),
                    "last_and_latest" => Ok(InputKind::LastAndLatest),
                    "all" => Ok(InputKind::All),
                    "open_and_newly_answered" => Ok(InputKind::OpenAndNewlyAnswered),
                    "open_and_answered" => Ok(InputKind::OpenAndAnswered),
                    _ => Err(E::invalid_value(serde::de::Unexpected::Str(name), &self)),
                }
            }

            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<InputKind, A::Error> {
                let counts = Counts::deserialize(MapAccessDeserializer::new(map))?;
                match (counts.latest_entries, counts.new_entries) {
                    (Some(count), None) => Ok(InputKind::LatestEntries(count)),
                    (None, Some(count)) => Ok(InputKind::NewEntries(count)),
                    _ => Err(A::Error::custom(
                        "expected exactly one of `latest_entries` and `new_entries`",
                    )),
                }
            }
        }

        deserializer.deserialize_any(NameOrCount)
    }
}

impl InputKind {
    /// The kind's name, as it is written.
    pub fn name(self) -> &'static str {
        match self {
            InputKind::Latest => "latest",
            InputKind::LastAndLatest => "last_and_latest",
            InputKind::All => "all",
            InputKind::LatestEntries(_) => "latest_entries",
            InputKind::NewEntries(_) => "new_entries",
            InputKind::OpenAndNewlyAnswered => "open_and_newly_answered",
            InputKind::OpenAndAnswered => "open_and_answered",
        }
    }

    /// Whether a datum given in this kind is given as some of its versions, each whole, one after another: every one,
    /// the latest entries, the new entries, or the questions open and answered or newly answered; and not as its latest, or what
    /// changed in it.
    pub fn one_by_one(self) -> bool {
        match self {
            InputKind::Latest | InputKind::LastAndLatest => false,
            InputKind::All
            | InputKind::LatestEntries(_)
            | InputKind::NewEntries(_)
            | InputKind::OpenAndNewlyAnswered
            | InputKind::OpenAndAnswered => true,
        }
    }

    /// The kind as a cell's file writes it: its name, and of one that counts, the count after it, as in
    /// `latest_entries = 20`.
    pub fn written(self) -> String {
        match self {
            InputKind::LatestEntries(count) | InputKind::NewEntries(count) => format!("{} = {count}", self.name()),
            _ => self.name().to_string(),
        }
    }
}

/// Where the flow's definition gives a cell a datum, as the `context` part of the message orders what a round is given
/// (design document `data-and-context`, 14, 15, 21).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Listed {
    /// What the flow gives every agent cell (`[every_agent]` of `flow.toml`).
    EveryAgent,
    /// What the cell only reads.
    Reads,
    /// What the cell watches.
    Watches,
}

impl Listed {
    /// Every list, as the files write them.
    pub const ALL: [Listed; 3] = [Listed::EveryAgent, Listed::Reads, Listed::Watches];

    /// The list's name, as it is written.
    pub fn name(self) -> &'static str {
        match self {
            Listed::EveryAgent => "every_agent",
            Listed::Reads => "reads",
            Listed::Watches => "watches",
        }
    }
}

/// Who carries a cell out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// An agent, in the session of the cell's line.
    Agent,
    /// The engine itself.
    Engine,
}

/// An entry of the item's card as `flow.toml` writes it: a name, of a datum or of a part the page shows of every work;
/// or a section, a table (`{ title = "Policy", data = ["policy", "policy_draft"], folded = false }`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CardFileEntry {
    Name(String),
    Section(CardSectionFile),
}

/// A section of the item's card as `flow.toml` writes it: the title the page shows over it, as written; the data drawn
/// in it, in order, the first the one it shows and each later one drawn inside it; and whether it is drawn folded at
/// first.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct CardSectionFile {
    pub title: String,
    pub data: Vec<String>,
    #[serde(default)]
    pub folded: bool,
}

impl<'de> Deserialize<'de> for CardFileEntry {
    /// A text is read as a name and a table as a section, by a visitor and not as an untagged choice between the two,
    /// which no reader could name an unknown key of ([`crate::strict`]).
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct NameOrSection;
        impl<'de> serde::de::Visitor<'de> for NameOrSection {
            type Value = CardFileEntry;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a name, or a table of a `title` and the `data` of a section")
            }
            fn visit_str<E: serde::de::Error>(self, text: &str) -> Result<CardFileEntry, E> {
                Ok(CardFileEntry::Name(text.to_string()))
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(self, map: A) -> Result<CardFileEntry, A::Error> {
                CardSectionFile::deserialize(serde::de::value::MapAccessDeserializer::new(map))
                    .map(CardFileEntry::Section)
            }
        }
        deserializer.deserialize_any(NameOrSection)
    }
}

/// A cell's task as written: its text in place (`task = '''...'''`), or a Markdown file whose whole text it is
/// (`task = { file = "tasks/better_way.md" }`, from the flow's directory), so that cells told the same are told it from
/// one place.
#[derive(Clone, Debug)]
pub enum Task {
    Text(String),
    File(TaskFile),
}

impl<'de> Deserialize<'de> for Task {
    /// A text is read as a text and a table as the file it names, by a visitor and not as an untagged choice between
    /// the two, which no reader could name an unknown key of ([`crate::strict`]).
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct InPlaceOrInAFile;
        impl<'de> serde::de::Visitor<'de> for InPlaceOrInAFile {
            type Value = Task;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a text, or a table that names a `file`")
            }
            fn visit_str<E: serde::de::Error>(self, text: &str) -> Result<Task, E> {
                Ok(Task::Text(text.to_string()))
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(self, map: A) -> Result<Task, A::Error> {
                TaskFile::deserialize(serde::de::value::MapAccessDeserializer::new(map)).map(Task::File)
            }
        }
        deserializer.deserialize_any(InPlaceOrInAFile)
    }
}

/// A task written in a file of its own.
#[derive(Clone, Debug, Deserialize)]
pub struct TaskFile {
    /// The file, from the flow's directory, which it does not leave.
    pub file: String,
}

impl Task {
    /// The file it is written in, where it is not written in place.
    pub fn file(&self) -> Option<&str> {
        match self {
            Task::Text(_) => None,
            Task::File(file) => Some(&file.file),
        }
    }
}

/// A cell's `when` or `requires` as written: a table of one key or more, every one of which holds, in the order
/// written: a block's or a datum's name, with the value it must have (`when = { deep_needed = "yes" }`, `requires = {
/// dependencies = "merged" }`); or [`WHEN_TEST`], a named test that holds (`requires = { test = "settled" }`). So no
/// block is named `test`.
pub type Keys = Texts;

/// The key of a cell's `when` or `requires` that names a named test, which no block's name may be.
pub const WHEN_TEST: &str = "test";

/// Texts by their names, in the order the file writes them: a table of texts, read keeping its order, which this
/// crate's `toml` keeps.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Texts(pub Vec<(String, String)>);

impl Texts {
    /// The text of this name, where there is one.
    pub fn get(&self, name: &str) -> Option<&str> {
        self.0.iter().find(|(n, _)| n == name).map(|(_, text)| text.as_str())
    }

    /// The text of this name in the `writes` of a block of a source the engine fills texts for: the compiler refuses a
    /// flow whose block lacks one the engine names to it ([`crate::Has::texts`]), so a block of a flow that compiled
    /// has it, and a flow compiled with no such names to refuse is one the engine must not run. Where it is missing,
    /// the engine stops, saying which: no text is written empty in its place.
    pub fn must(&self, name: &str) -> &str {
        self.get(name).unwrap_or_else(|| {
            panic!(
                "the writes of a block lack the text `{name}`, which the engine fills: the compiler refuses a flow \
                 whose block lacks it, so this flow was not compiled with what the engine needs of it"
            )
        })
    }

    /// Whether it holds no text.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl<'de> Deserialize<'de> for Texts {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct InOrder;
        impl<'de> serde::de::Visitor<'de> for InOrder {
            type Value = Texts;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a table of texts")
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(self, mut map: A) -> Result<Texts, A::Error> {
                let mut texts = Vec::new();
                while let Some(entry) = map.next_entry::<String, String>()? {
                    texts.push(entry);
                }
                Ok(Texts(texts))
            }
        }
        deserializer.deserialize_map(InOrder)
    }
}

/// What a project keeps this root for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Root {
    Architect,
    Batch,
}

/// Earlier flows and outlines had only the architect's root.
pub(crate) fn root_role<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Root>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Said {
        Role(Root),
        Earlier(bool),
    }
    Ok(Option::<Said>::deserialize(d)?.and_then(|said| match said {
        Said::Role(role) => Some(role),
        Said::Earlier(root) => root.then_some(Root::Architect),
    }))
}
