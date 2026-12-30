//! The message a cell's agent is sent as the engine enters the cell, built from the flow's files alone: its parts in
//! the order `message.toml` gives them, each datum of the cell's context as `given.toml` words it for the kind the cell
//! gives it in. The code holds no word an agent is sent, only how the words are put together.
//!
//! What is sent depends on the situation the entry is in ([`Situation`]): which of the parts the session keeps it
//! holds, whether the last return in it handed in blocks, what the cell watches that is new to it, and how the session stands with
//! each datum. The context manager works the situation out from the records (`crate::manager`); the page picks one.
//! The places a run fills ([`Values`]) are filled by the engine, and left open for the page, so that what the page
//! shows for a situation is what the engine sends in it.

use std::collections::BTreeMap;

use decide::run::Unmet;
use decide::{BlockId, HaltId, Seq};
use flow::agents::{Agents, GivenKind, MessagePart, Only, Part};
use flow::system::Settings;
use flow::{CellSpec, Compiled, Given, InputKind};
use serde::{Deserialize, Serialize};

use crate::text::{self, Piece, fill, filled, join, put, with_slots, written};

/// How the session stands with a datum of the cell's context as the cell is entered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Stands {
    /// No one has written it yet: it is left out.
    Unwritten,
    /// The kind the cell is given it in gives none of its versions, as no question of a cell's questions that stands
    /// open or was answered since the cell last worked from them: it is left out.
    NonePicked,
    /// The session lacks its latest version and the version the cell last worked from.
    Lacks,
    /// The session lacks its latest version, the version the cell last worked from, an earlier one, and what changed
    /// from that one to the latest, which is no longer than the latest: the latest is sent whole, saying which version
    /// the cell last worked from, and then what changed since it.
    LacksLast,
    /// The session holds the version the cell last worked from, and lacks a later one.
    HoldsLast,
    /// The session holds its latest version, and it is new to the cell since the version the cell last worked from.
    HoldsLatest,
    /// The session holds its latest version, new to the cell, and lacks both the version the cell last worked from and
    /// what changed from it to the latest, which is no longer than the latest: what changed is sent.
    HoldsLatestLacksLast,
    /// The session holds its latest version, and the cell never worked from it: all of it is new to the cell.
    HoldsNew,
    /// The session holds its latest version, and nothing of it is new to the cell since it last worked from it: nothing
    /// is sent of it.
    Holds,
    /// The session holds no version of a datum whose versions the carrier compares itself, as the design tree, given
    /// `last_and_latest`: its latest is sent whole, saying so (design document `data-and-context`, 23).
    LacksCompared,
    /// The session holds no version of a datum the carrier compares itself, given `last_and_latest`, nor what changed
    /// to its latest from the version the cell last worked from, an earlier one: its latest is sent whole, saying so,
    /// and then what changed since that version, as the carrier says it.
    LacksComparedAndLast,
}

impl Stands {
    /// Its name, in the words the files use.
    pub fn name(self) -> &'static str {
        match self {
            Stands::Unwritten => "unwritten",
            Stands::NonePicked => "none_picked",
            Stands::Lacks => "lacks",
            Stands::LacksLast => "lacks_last",
            Stands::HoldsLast => "holds_last",
            Stands::HoldsLatest => "holds_latest",
            Stands::HoldsLatestLacksLast => "holds_latest_lacks_last",
            Stands::HoldsNew => "holds_new",
            Stands::Holds => "holds",
            Stands::LacksCompared => "lacks_compared",
            Stands::LacksComparedAndLast => "lacks_compared_and_last",
        }
    }
}

/// The situation an entry of a cell is in, which decides what of the message is sent and in which form.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Situation {
    /// The parts of the message the session keeps, those with a `kind`, of which it holds the latest, by `part`.
    pub holds: Vec<String>,
    /// The last return in the session handed in blocks.
    pub after_hand_in: bool,
    /// What the cell watches that ran it, new to it, each datum or group by its name.
    pub new: Vec<String>,
    /// How the session stands with each datum of the cell's context, by name; one not named, as with
    /// [`Stands::Lacks`].
    pub data: BTreeMap<String, Stands>,
    /// What came of taking main in as the run started, by the key of its words in `main.toml`; none where the branch
    /// held main already, or the cell takes none in.
    pub main: Option<String>,
    /// The calls whose results the round is given that its session lacks, each by the key of its words in
    /// `results.toml`, in the order they were made.
    pub results: Vec<String>,
    /// The round is given why what a round of its run returned was sent back, which its session lacks.
    pub sent_back: bool,
    /// The return the round's own reasons are for holds nothing the round's return completes: it asked for calls, or it
    /// could not be read, so the round is told to give it whole (`sent_back.toml`, `again_whole`). Only where
    /// `sent_back`.
    pub whole: bool,
    /// The round completes the return its own reasons were sent back for: it gives only what they list, and is told
    /// no rule of what its return holds. Only where `sent_back`, and never with `whole`.
    pub completes: bool,
    /// The round's cell still waits for the results of calls, or for the answer to a question, as the round begins
    /// ([`decide::run::Told::waits`]): its return is held to no block its cell must hand in every time and to no
    /// verdict, and is told neither.
    pub waits: bool,
    /// Messages to the round's line are all that ran it ([`decide::run::Told::by_messages`]): its return hands in a
    /// block its cell hands in every time only where a message shows the block must change, and is told so.
    pub by_messages: bool,
}

/// What fills the places of a message filled in a run. Either way, each setting that the cell's task, what the cell
/// does when a datum it watches is new, or the words of what the cell returns name is given with the value beside its
/// name, as the system prompt gives a setting.
#[derive(Clone, Copy, Debug)]
pub enum Values<'a> {
    /// Each place is left open, as the page shows it, and each setting given as these settings give it.
    Slots(&'a Settings),
    /// The places as the round fills them.
    Run(&'a Run),
}

/// What a round fills the places of its message with. A version is told by its number among the versions of its datum,
/// never by its place in the records (decision a-version-is-numbered-within-its-datum).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Run {
    /// Each block the last return in the session handed in, with the number of the version it is kept as.
    pub taken: Vec<(BlockId, u64)>,
    /// The work's number.
    pub work: String,
    /// The number of the item the work is done for, and its title.
    pub item: String,
    pub item_title: String,
    /// What came of taking main in as the run started; none where the branch held main already.
    pub main: Option<Main>,
    /// The settings the flow's words may name, with their values.
    pub named: Settings,
    /// Each datum of the cell's context that has a version, by its name.
    pub data: BTreeMap<BlockId, Datum>,
    /// A project notice filled for the flow's read-only context input.
    pub project_notice: Option<(BlockId, String)>,
    /// Of each datum or group the cell watches that is new to it, by its name, each block of it that ran the round,
    /// in the order the flow names them, with the version the cell last worked from and the versions that changed its
    /// meaning (design document `data-and-context`, 10 and 11). A datum has its own block alone.
    pub new: BTreeMap<String, Vec<(BlockId, NewVersions)>>,
    /// The calls whose results the round is given, in the order they were made.
    pub results: Vec<Result>,
    /// Why what the rounds of the run returned was sent back, each with the number of an earlier round, or none for
    /// the round's own, in their order.
    pub sent_back: Vec<(Option<usize>, Vec<Unmet>)>,
    /// The number of each version a reason for sending back names, by its block and the place it was written at.
    pub numbers: BTreeMap<(BlockId, Seq), u64>,
    /// Each version the round's own return would have written over, of a block the cell is not given, which its
    /// session lacks: given with why it was sent back, as a datum given `latest` is.
    pub written_over: Vec<(BlockId, Version)>,
}

/// A datum of the cell's context, as a round fills it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Datum {
    /// Its latest version.
    pub latest: Version,
    /// The number of the version the cell last worked from; none where it worked from none.
    pub last: Option<u64>,
    /// The session lacks the version the cell last worked from, an earlier one than the latest: a heading of the latest
    /// given whole says which it was.
    pub lacks_last: bool,
    /// What changed from the version last worked from to the latest, where it is sent so.
    pub diff: Option<String>,
    /// The command that shows the whole change of the latest version, where the message says it with this datum
    /// (`{against}` of the words of its kind, said in the `against` words of `given.toml`).
    pub against: Option<String>,
    /// Of a datum given as some of its versions one after another (`all`, `latest_entries`, `new_entries`,
    /// `open_and_newly_answered`), each version sent, the first first.
    pub versions: Vec<Version>,
    /// Of a datum given as the entries new to the cell up to a bound (`new_entries`), how many entries new to the cell
    /// are later than those given, which come in a later run: the round is told how many after what it is given of the
    /// datum; none where none are.
    pub later: usize,
}

/// The versions a round is told of a block new to it, by their numbers among the block's versions, the numbers its
/// headings and the tool `version` use.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewVersions {
    /// The version the cell last worked from: the latest it consumed, wrote itself or the owner ruled on; none where
    /// it worked from none.
    pub last: Option<u64>,
    /// The versions new to the cell that changed the meaning, as far as its run was told of them; none where none did.
    pub changed: Option<Span>,
}

/// Versions new to a cell, told by the first and the last of them and how many there are, so that what a round is told
/// stays short however many came: of a datum, some versions between the two may be no change of its meaning.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub first: u64,
    pub to: u64,
    pub count: usize,
}

/// A version of a datum.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Version {
    /// Its number among the versions of its datum, the first being 1.
    pub number: u64,
    /// Its place in the records, the place of the entry that wrote it, which is `contents.version`.
    pub place: u64,
    /// Its value, where the datum is a choice.
    pub value: Option<String>,
    pub content: String,
    /// What `content` is, against what the records hold of the version.
    pub standing: Standing,
    /// Who wrote it, as the round is told it.
    pub by: By,
    /// It is one of the owner's messages to a line, and the line's replies to the owner cover it
    /// ([`engine::spoken::replied_through`]): its title, where the session holds it, says so.
    pub replied: bool,
}

/// What the `content` of a version is, against what the records hold of it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Standing {
    /// The version's own content, as the records hold it.
    #[default]
    Own,
    /// What the carrier gives of the content the records hold, shorter than it: `stored` is the bytes the records hold,
    /// the lines at its end left out as in `content`, and `added` where in `content` each cut put what it added to the
    /// content, a marker with the line breaks around it, as the byte it begins at and the byte it ends before.
    Shortened { stored: usize, added: Vec<(usize, usize)> },
    /// What the carrier gives in place of the version's own content, which the records do not hold.
    InPlace,
}

/// Who wrote a version, as a round is told it (design document `data-and-context`, 29): the line of the cell whose run
/// wrote it; of a person, the owner, the architect a project's engine runs, a session by its name, or no one the work
/// kept; nobody where an act of the engine wrote it, or the outside with no round. A round is never told the cell.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum By {
    Line(String),
    Owner,
    /// The architect of the named project.
    Architect(String),
    Session(String),
    /// A person wrote it, and the work kept no one for it: a thing done before who did it was kept.
    Unknown,
    #[default]
    Nobody,
}

/// What came of taking main in as a run started, where the work's branch did not hold it already: `name` is the main
/// branch's name and `main` the commit of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Main {
    /// It was merged as the commit `merge`; `set_aside` is where each file the engine moved out of the worktree to merge
    /// it, because it stood where the merge writes a file and no commit holds it, now stands: none where it moved none.
    TookIn {
        name: String,
        main: String,
        merge: String,
        set_aside: Vec<String>,
    },
    /// It merges without a conflict and was left out, an earlier run of the cell having taken main in.
    LeftOut { name: String, main: String },
    Conflict {
        name: String,
        main: String,
        files: Vec<String>,
    },
    /// The worktree holds changes not committed to these files; `merging` where they are a merge under way.
    Uncommitted {
        name: String,
        main: String,
        files: Vec<String>,
        merging: bool,
    },
    /// It could not be taken in, for a cause the round is not told.
    Failed { name: String },
}

impl Main {
    /// The key of its words in the part `main` of `message.toml`.
    pub fn key(&self) -> &'static str {
        match self {
            Main::TookIn { set_aside, .. } if !set_aside.is_empty() => "set_aside",
            Main::TookIn { .. } => "text",
            Main::LeftOut { .. } => "left_out",
            Main::Conflict { .. } => "conflict",
            Main::Uncommitted { merging: true, .. } => "merging",
            Main::Uncommitted { .. } => "uncommitted",
            Main::Failed { .. } => "failed",
        }
    }
}

/// A halt whose result a round is given, with its result; none where it has none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Result {
    pub halt: HaltHead,
    pub result: Option<String>,
}

/// What a halt was, by which its result is headed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HaltHead {
    /// A tool, run on this.
    Tool { name: String, input: String },
    /// The run went on past its limit.
    AtLimit,
    /// A halt the work does not hold.
    Unknown(HaltId),
}

impl HaltHead {
    /// The key of its words in `results.toml`.
    pub fn key(&self) -> &'static str {
        match self {
            HaltHead::Tool { input, .. } if input.is_empty() => "tool_alone",
            HaltHead::Tool { .. } => "tool",
            HaltHead::AtLimit => "at_limit",
            HaltHead::Unknown(_) => "unknown",
        }
    }
}

/// The keys of the words of the part `main` of `message.toml`, and of those of a call in `results.toml`, in the
/// order the files write them.
pub const MAIN: [&str; 7] = [
    "text",
    "set_aside",
    "left_out",
    "conflict",
    "uncommitted",
    "merging",
    "failed",
];
pub const CALLS: [&str; 4] = ["tool", "tool_alone", "at_limit", "unknown"];

/// In which of its forms a part is sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Form {
    /// As its text is written.
    Text,
    /// What stands in its place where the session holds it already.
    Held,
    /// A datum's content whole, in place of its text, where the session lacks what the text needs.
    Whole,
}

/// A part of the message as one entry sends it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sent {
    /// Its `part` in `message.toml`.
    pub part: String,
    /// Of a datum of the context, its name.
    pub block: Option<String>,
    pub form: Form,
    pub pieces: Vec<Piece>,
}

/// A part of the message as the files define it, each of its forms with the places a run fills open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Defined {
    /// Its `part` in `message.toml`.
    pub part: Part,
    /// Of a datum of the context, its name.
    pub block: Option<BlockId>,
    /// The kind the session keeps it in: the part's, or of a datum, the kind the cell gives it in.
    pub kind: Option<InputKind>,
    pub only: Option<Only>,
    /// Its text.
    pub pieces: Vec<Piece>,
    /// What is sent in its place where the session holds it already; nothing where nothing is.
    pub held: Vec<Piece>,
    /// Of a datum, what is sent in its place where the session holds it and the cell never worked from it.
    pub held_new: Vec<Piece>,
    /// Of a datum, what is sent in place of its text where the session lacks what the text needs; of why a return was
    /// sent back, what is sent where the return is given whole again.
    pub whole: Vec<Piece>,
    /// Of what is new to the cell, the line of each datum or group it watches, by its name, in the cell's order: the
    /// lines of those new to it come after `pieces`, and then `after`.
    pub items: Vec<(String, Vec<Piece>)>,
    pub after: Vec<Piece>,
}

/// What a round of the cell is given, in the order the `context` part names (design document `data-and-context`, 14,
/// 15, 21): each datum the definition gives it, by where it gives it, each list in its own order. A block the cell
/// writes is given only where its file reads or watches it.
pub fn given(words: &Agents, cell: &CellSpec) -> Vec<Given> {
    let mut given = cell.given.clone();
    let context = words.message.parts.iter().find(|p| p.part == Part::Context);
    // default: a message with no context part has no order, and the order of that part is checked when the files are
    // read.
    let order = context.and_then(|p| p.order.as_deref()).unwrap_or_default();
    given.sort_by_key(|g| order.iter().position(|l| *l == g.list));
    given
}

/// The message as the files define it for the cell: each part, each datum of its context a part of its own.
pub fn defined(flow: &Compiled, words: &Agents, cell: &CellSpec) -> Vec<Defined> {
    // The page shows the words as the files write them, each setting by its name alone.
    let as_written = Settings::default();
    let build = Build {
        flow,
        words,
        cell,
        values: Values::Slots(&as_written),
        situation: None,
    };
    let mut out = Vec::new();
    for part in &words.message.parts {
        let made = |pieces: Vec<Piece>| Defined {
            part: part.part,
            block: None,
            kind: part.kind,
            only: part.only,
            pieces,
            held: build.held(part),
            held_new: Vec::new(),
            whole: Vec::new(),
            items: Vec::new(),
            after: Vec::new(),
        };
        match part.part {
            Part::Context => {
                for given in &self::given(words, cell) {
                    let datum = build.datum(&given.block, given.kind);
                    out.push(Defined {
                        part: part.part,
                        block: Some(given.block.clone()),
                        kind: Some(given.kind),
                        only: None,
                        pieces: datum.text,
                        held: datum.held,
                        held_new: datum.held_new,
                        whole: datum.whole,
                        items: Vec::new(),
                        after: Vec::new(),
                    });
                }
            }
            Part::Main if !cell.takes_main && part.only == Some(Only::TakesMain) => {}
            // Each of its texts, by its key.
            Part::Main => {
                let items = MAIN
                    .iter()
                    .map(|key| (key.to_string(), build.main_words(key)))
                    .collect();
                out.push(Defined {
                    items,
                    ..made(Vec::new())
                });
            }
            Part::Results => {
                let items = CALLS
                    .iter()
                    .map(|key| (key.to_string(), build.halt_words(key)))
                    .collect();
                out.push(Defined {
                    items,
                    after: build.results_after(),
                    ..made(build.results_heading())
                });
            }
            Part::New => {
                let items = (cell.watches.iter())
                    .map(|w| (w.name.clone(), build.watched(part, w)))
                    .collect();
                out.push(Defined {
                    items,
                    // default: `text` gives none only where a run has nothing to send of the part, which the doc says,
                    // and the page shows that part empty.
                    after: part.after.as_deref().map_or_else(Vec::new, with_slots),
                    ..made(build.own(part))
                });
            }
            // The reasons a return was sent back for, in the form a return given whole again is sent them in.
            Part::SentBack => {
                let whole = Situation {
                    sent_back: true,
                    whole: true,
                    ..Situation::default()
                };
                let again_whole = Build {
                    situation: Some(&whole),
                    ..build
                };
                out.push(Defined {
                    // default: `text` gives none only where a run has nothing to send of the part, which the doc says,
                    // and the page shows that part empty.
                    whole: again_whole.text(part).unwrap_or_default(),
                    // default: `text` gives none only where a run has nothing to send of the part, which the doc says,
                    // and the page shows that part empty.
                    ..made(build.text(part).unwrap_or_default())
                });
            }
            // Every rule the cell's returns are held to; nothing for a cell held to none.
            Part::HandsIn => out.extend(build.text(part).map(made)),
            // default: `text` gives none only where a run has nothing to send of the part, which the doc says, and the
            // page shows that part empty.
            _ => out.push(made(build.text(part).unwrap_or_default())),
        }
    }
    out
}

/// The message one entry in this situation sends, part by part in the order sent, its places filled by these values.
pub fn message(
    flow: &Compiled,
    words: &Agents,
    cell: &CellSpec,
    situation: &Situation,
    values: Values<'_>,
) -> Vec<Sent> {
    let build = Build {
        flow,
        words,
        cell,
        values,
        situation: Some(situation),
    };
    let mut out = Vec::new();
    let sent = |part: &MessagePart, form: Form, pieces: Vec<Piece>| Sent {
        part: part.part.name().to_string(),
        block: None,
        form,
        pieces,
    };
    for part in &words.message.parts {
        let applies = match part.only {
            Some(Only::AfterHandIn) => situation.after_hand_in,
            Some(Only::TakesMain) => cell.takes_main,
            None => true,
        };
        if !applies {
            continue;
        }
        match part.part {
            Part::Context => {
                for given in &self::given(words, cell) {
                    let name = given.block.as_str();
                    if let Values::Run(run) = values
                        && let Some((block, text)) = &run.project_notice
                        && block == &given.block
                    {
                        out.push(Sent {
                            part: part.part.name().to_string(),
                            block: Some(name.to_string()),
                            form: Form::Text,
                            pieces: vec![Piece::Text { text: text.clone() }],
                        });
                        continue;
                    }
                    // default: a datum the situation has no entry for is taken as lacked, which sends it whole, the
                    // safe side.
                    let stands = situation.data.get(name).copied().unwrap_or(Stands::Lacks);
                    if let Some((form, pieces)) = build.datum_as(&given.block, given.kind, stands) {
                        out.push(Sent {
                            part: part.part.name().to_string(),
                            block: Some(name.to_string()),
                            form,
                            pieces,
                        });
                    }
                }
            }
            Part::New => {
                let new: Vec<_> = (cell.watches.iter())
                    .filter(|w| situation.new.contains(&w.name))
                    .collect();
                if new.is_empty() {
                    continue;
                }
                let mut pieces = build.own(part);
                for watched in new {
                    pieces.extend(build.watched(part, watched));
                }
                // default: a part with no `after` words says nothing after.
                pieces.extend(part.after.as_deref().map_or_else(Vec::new, with_slots));
                out.push(sent(part, Form::Text, join(pieces)));
            }
            Part::Results if situation.results.is_empty() => {}
            Part::SentBack if !situation.sent_back => {}
            Part::HandsIn if situation.completes => {}
            _ if part.kind.is_some() && situation.holds.iter().any(|h| h == part.part.name()) => {
                let held = build.held(part);
                if !held.is_empty() {
                    out.push(sent(part, Form::Held, held));
                }
            }
            _ => {
                if let Some(pieces) = build.text(part) {
                    out.push(sent(part, Form::Text, pieces));
                }
            }
        }
    }
    out
}

/// The text of each part of the message the session keeps, those with a `kind`, by `part`, as these values fill it:
/// what tells a version of it the session holds from another.
pub fn kept(flow: &Compiled, words: &Agents, cell: &CellSpec, values: Values<'_>) -> Vec<(String, String)> {
    let build = Build {
        flow,
        words,
        cell,
        values,
        situation: None,
    };
    (words.message.parts.iter())
        .filter(|p| p.kind.is_some() && p.part != Part::Context)
        .filter_map(|p| Some((p.part.name().to_string(), text::as_written(&build.text(p)?))))
        .collect()
}

/// A version of a datum whole, as the tool `version` gives it: in the words of a datum given `latest`, its content set
/// apart in its fence as a message sets it, and not cut, the tool's result being cut where it is given.
pub fn whole_version(flow: &Compiled, words: &Agents, block: &BlockId, version: &Version) -> String {
    let is_choice = (flow.blocks.get(block)).is_some_and(|declared| declared.values.is_some());
    whole_in(&WholeWords::of(&words.given), block.as_str(), is_choice, version)
}

/// The words of one version of the flow that say how a version of a datum stands whole: the text of a datum given
/// `latest` and what its places say.
pub(crate) struct WholeWords<'a> {
    pub latest: &'a str,
    pub choice: &'a str,
    pub by_line: &'a str,
    pub by_owner: &'a str,
    pub by_architect: &'a str,
    pub by_session: &'a str,
    pub by_unknown: &'a str,
}

impl<'a> WholeWords<'a> {
    pub(crate) fn of(given: &'a flow::agents::Given) -> Self {
        Self {
            latest: &given.latest.text,
            choice: &given.choice,
            by_line: &given.by_line,
            by_owner: &given.by_owner,
            by_architect: &given.by_architect,
            by_session: &given.by_session,
            by_unknown: &given.by_unknown,
        }
    }

    /// Who wrote a version, in the words a heading of it says it in: nothing where nobody is told.
    pub(crate) fn by(&self, by: &By) -> String {
        match by {
            By::Line(line) => self.by_line.replace("{line}", line),
            By::Owner => self.by_owner.to_string(),
            By::Architect(project) => self.by_architect.replace("{project}", project),
            By::Session(name) => self.by_session.replace("{name}", name),
            By::Unknown => self.by_unknown.to_string(),
            By::Nobody => String::new(),
        }
    }
}

/// A version of a datum whole in these words, its value said where the block is a choice.
pub(crate) fn whole_in(words: &WholeWords<'_>, block: &str, is_choice: bool, version: &Version) -> String {
    let choice = if is_choice { words.choice } else { "" };
    let pieces = fill(&words.latest.replace("{choice}", choice), &[("block", block)]);
    let content = match version.content.trim_end_matches('\n') {
        "" => String::new(),
        content => text::fenced(content),
    };
    let (number, by) = (version.number.to_string(), words.by(&version.by));
    let places = [
        ("by", by.as_str()),
        ("number", number.as_str()),
        // default: a version with no value fills the place empty, which is what it is for such a version.
        ("value", version.value.as_deref().unwrap_or_default()),
        ("content", content.as_str()),
    ];
    text::as_written(&filled(pieces, &places))
}

/// The message as one text: its parts in order, each without the line breaks it ends with, a blank line between two of
/// them.
pub fn text(sent: &[Sent]) -> String {
    let parts: Vec<String> = (sent.iter())
        .map(|s| text::as_written(&s.pieces).trim_end_matches('\n').to_string())
        .collect();
    let mut text = parts.join("\n\n");
    text.push('\n');
    text
}

/// The forms of a datum's content: its kind's text, what stands in its place where the session holds it, as the cell
/// worked from an earlier version or from none, and its content whole where the kind's text needs what the session
/// lacks.
struct DatumForms {
    text: Vec<Piece>,
    /// The text where it follows the latest whole in one part, which has said the command for the whole change.
    text_after: Vec<Piece>,
    held: Vec<Piece>,
    held_new: Vec<Piece>,
    whole: Vec<Piece>,
    lacks_compared: Vec<Piece>,
}

#[derive(Clone, Copy)]
struct Build<'a> {
    flow: &'a Compiled,
    words: &'a Agents,
    cell: &'a CellSpec,
    values: Values<'a>,
    /// The situation of the entry, where one is built; none where the parts are defined.
    situation: Option<&'a Situation>,
}

impl Build<'_> {
    /// The run's values, where the places are filled.
    fn run(&self) -> Option<&Run> {
        match self.values {
            Values::Slots(_) => None,
            Values::Run(run) => Some(run),
        }
    }

    /// The text with each setting it names given its value beside its name; as it is where a setting has none, which
    /// the engine refuses to start with.
    fn named(&self, text: &str) -> String {
        let settings = match self.values {
            Values::Slots(settings) => settings,
            Values::Run(run) => &run.named,
        };
        // default: a setting with no value leaves the text as it is, and `system::check` says it and the engine refuses
        // to start.
        settings.named_in(text).unwrap_or_else(|_| text.to_string())
    }

    /// The part's own text, with the places the flow fills filled: the cell's title and task.
    fn own(&self, part: &MessagePart) -> Vec<Piece> {
        // default: a cell with no task, an engine cell, has an empty task.
        let task = self.named(self.cell.task.as_deref().unwrap_or_default().trim_end());
        let known = [("title", self.cell.title.as_str()), ("task", task.as_str())];
        // default: a part with no `text` in the file has no words of its own.
        part.text.as_deref().map_or_else(Vec::new, |text| fill(text, &known))
    }

    /// What stands in the part's place where the session holds it, with the places the flow fills filled.
    fn held(&self, part: &MessagePart) -> Vec<Piece> {
        let known = [("title", self.cell.title.as_str())];
        // default: a part with no `held` words has nothing sent in its place, which the file format allows.
        part.held.as_deref().map_or_else(Vec::new, |held| fill(held, &known))
    }

    /// The part as it is sent where it is sent as written, its places filled by the values; none where a run has
    /// nothing to send of it.
    fn text(&self, part: &MessagePart) -> Option<Vec<Piece>> {
        let own = self.own(part);
        let run = self.run();
        Some(match part.part {
            Part::Taken => match run {
                None => own,
                Some(run) => {
                    // default: a `taken` part with no `each` words is refused when the files beside the flows are read.
                    let each = part.each.as_deref().unwrap_or_default();
                    let items: Vec<String> = (run.taken.iter())
                        .map(|(block, number)| {
                            let number = number.to_string();
                            text::as_written(&fill(each, &[("block", block.as_str()), ("number", &number)]))
                        })
                        .collect();
                    // default: a part with no `between` words puts nothing between the items.
                    let taken = items.join(part.between.as_deref().unwrap_or_default());
                    filled(own, &[("taken", &taken)])
                }
            },
            Part::Work => match run {
                None => own,
                Some(run) => filled(
                    own,
                    &[
                        ("work", &run.work),
                        ("item", &run.item),
                        ("item_title", &run.item_title),
                    ],
                ),
            },
            Part::Main => match run {
                None => self.main_words(self.situation?.main.as_deref()?),
                Some(run) => self.main(run.main.as_ref()?),
            },
            Part::Outputs => self.outputs(),
            Part::Results => self.results(),
            Part::SentBack => self.sent_back(),
            Part::HandsIn => self.hands_in()?,
            Part::Heading | Part::Task | Part::Context | Part::New => own,
        })
    }

    /// The text of this key of the part `main` of `message.toml`, its places open; nothing where it has none of the
    /// key.
    fn main_words(&self, key: &str) -> Vec<Piece> {
        let Some(part) = self.words.message.parts.iter().find(|p| p.part == Part::Main) else {
            return Vec::new();
        };
        let text = match key {
            "text" => &part.text,
            "set_aside" => &part.set_aside,
            "left_out" => &part.left_out,
            "conflict" => &part.conflict,
            "uncommitted" => &part.uncommitted,
            "merging" => &part.merging,
            "failed" => &part.failed,
            _ => return Vec::new(),
        };
        text.as_deref()
            // default: a `main` part with no words for the key says nothing for it, as the doc says.
            .map_or_else(Vec::new, |text| with_slots(text.trim_end()))
    }

    /// What came of taking main in, in one line, in the words of the part `main`: a list in it, the files, with its
    /// `between` between two of them.
    fn main(&self, main: &Main) -> Vec<Piece> {
        let part = self.words.message.parts.iter().find(|p| p.part == Part::Main);
        // default: no `between` words means no separator between the files.
        let between = part.and_then(|p| p.between.as_deref()).unwrap_or_default();
        let places: Vec<(&str, String)> = match main {
            Main::TookIn {
                name,
                main,
                merge,
                set_aside,
            } => vec![
                ("name", name.clone()),
                ("main", main.clone()),
                ("merge", merge.clone()),
                ("files", set_aside.join(between)),
            ],
            Main::LeftOut { name, main } => vec![("name", name.clone()), ("main", main.clone())],
            Main::Conflict { name, main, files } => vec![
                ("name", name.clone()),
                ("main", main.clone()),
                ("files", files.join(between)),
            ],
            Main::Uncommitted { name, main, files, .. } => vec![
                ("name", name.clone()),
                ("main", main.clone()),
                ("changes", files.join(between)),
            ],
            Main::Failed { name } => vec![("name", name.clone())],
        };
        let places: Vec<(&str, &str)> = places.iter().map(|(n, v)| (*n, v.as_str())).collect();
        filled(self.main_words(main.key()), &places)
    }

    /// What the cell writes, with its task: its blocks, each on a line with its marks and its words, as `[outputs]` of
    /// `return.toml` says; after the list its `owner_reads`, once, where a block of it is one the owner reads; then
    /// what the cell is told of writing each block whose file says it, each a paragraph, in the order of the list,
    /// with what its file says after it where the cell has a block it must hand in every time; that it writes none,
    /// where it writes none.
    fn outputs(&self) -> Vec<Piece> {
        let told = &self.words.returns.outputs;
        let place = self.flow.flow.place(&self.cell.id);
        // default: a cell with no place has no outputs, as `given` says.
        let outputs = place.map_or(&[][..], |p| &self.flow.flow.cells()[p].outputs[..]);
        let lines: Vec<String> = (outputs.iter())
            .map(|block| {
                let declared = self.flow.blocks.get(block);
                let values = declared.and_then(|b| b.values.as_ref());
                // default: a block with no values has no choice to tell.
                let choice = values.map_or_else(String::new, |values| {
                    let ticked: Vec<String> = values.iter().map(|v| format!("`{v}`")).collect();
                    told.choice.replace("{values}", &ticked.join(", "))
                });
                let shown = if declared.is_some_and(|b| b.readers.shown) {
                    told.shown.as_str()
                } else {
                    ""
                };
                let must = if self.cell.must_write.contains(block) {
                    told.must_write.as_str()
                } else {
                    ""
                };
                // default: a block with no `what` has no description to tell.
                let what = declared.and_then(|d| d.what.as_deref()).unwrap_or_default();
                let places = [
                    ("block", block.as_str()),
                    ("choice", choice.as_str()),
                    ("shown", shown),
                    ("must_write", must),
                    ("what", what),
                ];
                text::as_written(&fill(&told.block, &places))
            })
            .collect();
        let list = if lines.is_empty() {
            told.none.clone()
        } else {
            lines.join("\n")
        };
        let shown = (outputs.iter()).any(|block| self.flow.blocks.get(block).is_some_and(|b| b.readers.shown));
        let reads = shown.then(|| told.owner_reads.trim().to_string());
        let marked = (outputs.iter()).any(|block| self.cell.must_write.contains(block));
        let words = (outputs.iter())
            .filter_map(|block| self.flow.blocks.get(block))
            .flat_map(|block| {
                let after = block.words_if_marked.as_deref().filter(|_| marked);
                (block.words.as_deref().into_iter()).chain(after)
            })
            .map(|words| words.trim().to_string());
        let parts: Vec<String> = [told.heading.clone(), list]
            .into_iter()
            .chain(reads)
            .chain(words)
            .collect();
        written(&self.named(&parts.join("\n\n")))
    }

    /// The rules of which blocks the round's return holds, from the list the check of a return reads
    /// ([`Compiled::return_rules`]), as `[hands_in]` of `return.toml` words them: for each block the cell writes, in
    /// their order, that it hands the block in every time, each value of it that stands with nothing but some blocks,
    /// and where its points go where it is a verdict; then what follows a block handed in every time. A round whose
    /// cell waits is told no block it hands in every time and no verdict, as the check holds it to neither; a round run
    /// only by messages to its line, that it hands such a block in only where a message shows it must change; the page,
    /// which shows no round, every rule. None where nothing is left to tell.
    fn hands_in(&self) -> Option<Vec<Piece>> {
        let told = &self.words.returns.hands_in;
        let place = self.flow.flow.place(&self.cell.id)?;
        let rules = self.flow.return_rules(place);
        let waits = self.situation.is_some_and(|s| s.waits);
        let by_messages = self.situation.is_some_and(|s| s.by_messages);
        let tick = |block: &BlockId| text::as_written(&fill(&told.only, &[("block", block.as_str())]));
        let mut lines: Vec<String> = Vec::new();
        let mut every_time = false;
        for block in &self.flow.flow.cells()[place].outputs {
            let name = block.as_str();
            if !waits && rules.must_write.contains(block) {
                let text = match by_messages {
                    true => &told.by_messages,
                    false => {
                        every_time = true;
                        &told.every_time
                    }
                };
                lines.push(text::as_written(&fill(text, &[("block", name)])));
            }
            for (value, only) in rules.nothing_but.get(block).into_iter().flatten() {
                let line = match only.is_empty() {
                    true => fill(&told.alone, &[("block", name), ("value", value.as_str())]),
                    false => {
                        let only: Vec<String> = only.iter().map(tick).collect();
                        let only = only.join(&told.between);
                        fill(
                            &told.nothing_but,
                            &[("block", name), ("value", value.as_str()), ("only", only.as_str())],
                        )
                    }
                };
                lines.push(text::as_written(&line));
            }
            if let Some(verdict) = rules.verdicts.get(block).filter(|_| !waits) {
                let places = [
                    ("block", name),
                    ("fails", verdict.fails.as_str()),
                    ("dialogue", verdict.dialogue.as_str()),
                ];
                lines.push(text::as_written(&fill(&told.verdict, &places)));
            }
        }
        if lines.is_empty() {
            return None;
        }
        let items: Vec<String> = (lines.iter())
            .map(|line| text::as_written(&fill(&told.item, &[("text", line.as_str())])))
            .collect();
        let parts: Vec<String> = [told.heading.clone(), items.join("\n")]
            .into_iter()
            .chain(every_time.then(|| told.every_time_after.trim().to_string()))
            .collect();
        Some(written(&parts.join("\n\n")))
    }

    /// What comes before the results of the calls, in the words of `results.toml`.
    fn results_heading(&self) -> Vec<Piece> {
        written(&format!("{}\n\n", self.words.results.heading))
    }

    /// What follows them.
    fn results_after(&self) -> Vec<Piece> {
        written(&format!("\n\n{}", self.words.results.after))
    }

    /// A halt of this key with its result, in the words of `results.toml`, the halt's places and its result open.
    fn halt_words(&self, key: &str) -> Vec<Piece> {
        let words = &self.words.results;
        let head = match key {
            "tool" => &words.tool,
            "tool_alone" => &words.tool_alone,
            "at_limit" => &words.at_limit,
            "unknown" => &words.unknown,
            _ => return Vec::new(),
        };
        let mut pieces = with_slots(head);
        pieces.extend(written("\n\n"));
        pieces.push(Piece::Slot { name: "result".into() });
        join(pieces)
    }

    /// The results of the halts the round is given, in the words of `results.toml`; on the page, each halt's places
    /// and its result open.
    fn results(&self) -> Vec<Piece> {
        let words = &self.words.results;
        let mut pieces = self.results_heading();
        let calls: Vec<Vec<Piece>> = match self.run() {
            None => (self.situation.into_iter())
                .flat_map(|s| s.results.iter())
                .map(|key| self.halt_words(key))
                .collect(),
            Some(run) => (run.results.iter())
                .map(|r| {
                    let places: Vec<(&str, String)> = match &r.halt {
                        HaltHead::Tool { name, input } => vec![("name", name.clone()), ("input", input.clone())],
                        HaltHead::AtLimit => Vec::new(),
                        HaltHead::Unknown(halt) => vec![("halt", halt.0.to_string())],
                    };
                    let result = r
                        .result
                        .as_deref()
                        .map(str::trim_end)
                        // default: a call with no result is told with the `none` words of `results.toml` ("It has
                        // no result."), so it is said.
                        .unwrap_or(&words.none)
                        .to_string();
                    let places: Vec<(&str, &str)> = (places.iter().map(|(n, v)| (*n, v.as_str())))
                        .chain([("result", result.as_str())])
                        .collect();
                    filled(self.halt_words(r.halt.key()), &places)
                })
                .collect(),
        };
        for (n, call) in calls.into_iter().enumerate() {
            if n > 0 {
                pieces.extend(written("\n\n"));
            }
            pieces.extend(call);
        }
        pieces.extend(self.results_after());
        join(pieces)
    }

    /// Why what the rounds of the run returned was sent back, in the words of `sent_back.toml`: each earlier round its
    /// session lacks under `earlier`, then the round's own under `heading`, and `again`; on the page, the earlier rounds
    /// and the round's own reasons are each one place.
    fn sent_back(&self) -> Vec<Piece> {
        let words = &self.words.sent_back;
        let slot = |name: &str| Piece::Slot { name: name.into() };
        // The ending is the situation's: a return given whole again ends in its own words, on the page as in a round.
        let again = if self.situation.is_some_and(|s| s.whole) {
            &words.again_whole
        } else {
            &words.again
        };
        let Some(run) = self.run() else {
            let mut pieces = vec![slot("earlier")];
            pieces.extend(written(&format!("{}\n\n", words.heading)));
            pieces.push(slot("sent_back"));
            pieces.extend(written(&format!("\n\n{again}")));
            return join(pieces);
        };
        let reasons = |unmet: &[Unmet]| -> String {
            // Keep each fault in the records. Give the round one correction for a long list of missing questions.
            const SAMPLE: usize = 3;
            let mut names = Vec::new();
            let mut count = 0;
            for u in unmet {
                if let Unmet::NoSuchQuestion { name } = u {
                    count += 1;
                    if names.len() < SAMPLE {
                        names.push(format!("`{name}`"));
                    }
                }
            }
            let summary = words.missing_questions.as_deref().filter(|_| count > SAMPLE);
            let mut shown = false;
            let mut items = Vec::new();
            for u in unmet {
                let reason = if let (Some(summary), Unmet::NoSuchQuestion { .. }) = (summary, u) {
                    if shown {
                        continue;
                    }
                    shown = true;
                    flow::agents::fill(
                        summary,
                        &[("count", &count.to_string()), ("names", &names.join(&words.between))],
                    )
                } else {
                    self.fault(u)
                };
                items.push(words.item.replace("{text}", &reason));
            }
            items.join("\n")
        };
        let mut text = String::new();
        for (round, unmet) in &run.sent_back {
            match round {
                Some(round) => {
                    let heading = words.earlier.replace("{round}", &round.to_string());
                    text.push_str(&format!("{heading}\n\n{}\n\n", reasons(unmet)));
                }
                None => {
                    let heading = &words.heading;
                    text.push_str(&format!("{heading}\n\n{}\n\n", reasons(unmet)));
                    for (block, version) in &run.written_over {
                        let latest = self.datum(block, InputKind::Latest).text;
                        let datum = Datum::default();
                        let written = text::as_written(&self.filled_by(latest, block, &datum, version));
                        text.push_str(&format!("{written}\n\n"));
                    }
                    text.push_str(again);
                }
            }
        }
        written(&text)
    }

    /// One thing wrong with a return, in the words of `sent_back.toml`, its places filled.
    fn fault(&self, unmet: &Unmet) -> String {
        let words = &self.words.sent_back;
        let f = &words.faults;
        let values = |block: &BlockId| {
            let values = self.flow.blocks.get(block).and_then(|b| b.values.as_ref());
            let ticked: Vec<String> = values.into_iter().flatten().map(|v| format!("`{v}`")).collect();
            ticked.join(&words.between)
        };
        // What the return dealt with is named as the cell watches it: the datum, or a group it is of.
        let watched = |block: &BlockId| {
            let named = (self.cell.watches.iter()).find(|w| w.name == block.as_str() || w.blocks.contains(block));
            // default: a block that no watch names is told by its own name.
            named.map_or_else(|| block.to_string(), |w| w.name.clone())
        };
        let block = |block: &BlockId| ("block", block.to_string());
        let places: Vec<(&str, String)> = match unmet {
            Unmet::AsksNothing => vec![],
            Unmet::NotAnOutput { block: b } => vec![block(b)],
            Unmet::WrittenTwice { block: b } => vec![block(b)],
            Unmet::NoValue { block: b } => vec![block(b), ("values", values(b))],
            Unmet::NotAValue { block: b, value } => {
                vec![block(b), ("values", values(b)), ("value", value.clone())]
            }
            Unmet::NotAChoice { block: b } => vec![block(b)],
            Unmet::NotHandedIn { block: b } => vec![block(b)],
            Unmet::NothingBut {
                block: b,
                value,
                besides,
            } => {
                let ticked: Vec<String> = besides.iter().map(|b| format!("`{b}`")).collect();
                let besides = ticked.join(&words.between);
                vec![block(b), ("value", value.clone()), ("besides", besides)]
            }
            Unmet::Unreadable { why } => vec![("why", why.clone())],
            Unmet::NotRunBy { block: b } => vec![("name", watched(b))],
            Unmet::DealtWithTwice { block: b } => vec![("name", watched(b))],
            Unmet::DealtWithNothing => vec![],
            Unmet::WrittenOver { block: b, version } => {
                let numbers = self.run().map(|run| &run.numbers);
                let number = numbers.and_then(|n| n.get(&(b.clone(), *version)));
                // default: the empty number is the page's open form, and a version's number is always set in a run for
                // a version written over.
                vec![block(b), ("version", number.map_or_else(String::new, u64::to_string))]
            }
            Unmet::ChoiceChanged { block: b } => vec![block(b)],
            Unmet::UnchangedDialogue { block: b } => vec![block(b)],
            Unmet::UnchangedFirst { block: b } => vec![block(b)],
            Unmet::AsksAndWorks => vec![],
            Unmet::NoSuchWait { name } => vec![("name", name.clone())],
            Unmet::NothingLeftToWait => vec![],
            Unmet::NotWatched { name } => vec![("name", name.clone())],
            Unmet::NotATool { name } => vec![("name", name.clone())],
            Unmet::UnchangedNotWritten { block: b } => vec![block(b)],
            Unmet::QuestionTaken { name } => vec![("name", name.clone())],
            Unmet::NoSuchQuestion { name } => vec![("name", name.clone())],
            Unmet::QuestionAnswered { name } => vec![("name", name.clone())],
            Unmet::QuestionTwice { name } => vec![("name", name.clone())],
            Unmet::NotAnOption { name } => vec![("name", name.clone())],
            Unmet::NotAnswerable { name } => vec![("name", name.clone())],
            Unmet::NotAnswered { name } => vec![("name", name.clone())],
            Unmet::Unexplained { path } => vec![("path", path.clone())],
            Unmet::Refused { path } => vec![("path", path.clone())],
            Unmet::UnexplainedExpected { path } => vec![("path", path.clone())],
            Unmet::NotATest { path, from, agents } => {
                let mut places = vec![("path", path.clone())];
                places.extend(from.clone().map(|from| ("from", from)));
                places.extend(agents.clone().map(|agents| ("agents", agents)));
                places
            }
            Unmet::NotByIdentity {
                commit,
                author,
                committer,
                identity,
            } => vec![
                ("commit", commit.clone()),
                ("author", author.clone()),
                ("committer", committer.clone()),
                ("identity", identity.clone()),
            ],
            Unmet::Uncommitted { changes } => vec![("changes", changes.clone())],
            Unmet::Merging { changes } => vec![("changes", changes.clone())],
            Unmet::TreeUnchanged { name, .. } => vec![("name", name.clone())],
            Unmet::NotAnEntry { line, .. } => vec![("line", line.clone())],
            Unmet::TreeForm { lines } => vec![("faults", lines.join("\n"))],
            Unmet::Unanswered { block, runs } => {
                let ticked: Vec<String> = runs.iter().map(|b| format!("`{b}`")).collect();
                vec![("block", block.to_string()), ("runs", ticked.join(&words.between))]
            }
            Unmet::WordOwed { name, watched } => {
                let ticked: Vec<String> = watched.iter().map(|b| format!("`{b}`")).collect();
                let watched = ticked.join(&words.between);
                vec![("name", name.to_string()), ("watched", watched)]
            }
            Unmet::WordOwedAlone { name } => vec![("name", name.to_string())],
            Unmet::NoPoint { block: b, value, name } => {
                vec![block(b), ("value", value.clone()), ("name", name.to_string())]
            }
            Unmet::WouldStall { blocks } | Unmet::ChangedWhileHeldBack { blocks } => {
                let ticked: Vec<String> = blocks.iter().map(|b| format!("`{b}`")).collect();
                vec![("blocks", ticked.join(&words.between))]
            }
            Unmet::WaitStands { block: b, reference }
            | Unmet::WaitAnswerable { block: b, reference }
            | Unmet::NotReplied { block: b, reference }
            | Unmet::OwnerMessage { block: b, reference } => {
                vec![block(b), ("reference", reference.clone())]
            }
            Unmet::TooManyRequests { name, count, most } => {
                vec![
                    ("name", name.clone()),
                    ("count", count.to_string()),
                    ("most", most.to_string()),
                ]
            }
            // How many lines past the bound is said beside the two, so that the agent sees how much to cut.
            Unmet::TooManyLines { block: b, lines, most } => vec![
                block(b),
                ("lines", lines.to_string()),
                ("most", most.to_string()),
                ("over", lines.saturating_sub(*most).to_string()),
            ],
        };
        // The sentence is the file's for the key the page shows (`Unmet::key`); every key has one (a test holds it).
        let text = f
            .text(unmet.key())
            .expect("every key of a reason a return is sent back for has its sentence");
        let places: Vec<(&str, &str)> = places.iter().map(|(name, value)| (*name, value.as_str())).collect();
        text::as_written(&fill(text.trim_end(), &places))
    }

    /// The line of a datum or group the cell watches, new to it: its `each`, with its versions, the one the cell last
    /// worked from, where it worked from one, and each that changed its meaning, where one did (design document
    /// `data-and-context`, 10 and 11), and what the cell does where it says. Of a group, the versions are those of each
    /// of its blocks that ran the round, by the block's own numbers. The page is shown the versions as one place left
    /// open, which a run fills with the words of either.
    fn watched(&self, part: &MessagePart, watched: &flow::Watched) -> Vec<Piece> {
        // default: a `new` part with no `each` words is refused when the files beside the flows are read.
        let each = with_slots(part.each.as_deref().unwrap_or_default());
        // default: words a part does not give are empty, and the part tells nothing of them.
        let words = |text: &Option<String>| text.as_deref().unwrap_or_default().to_string();
        // What is told of one block's versions: the one the cell last worked from, and those that changed its meaning.
        let told = |new: &NewVersions| {
            let mut pieces = match new.last {
                Some(last) => fill(&words(&part.since), &[("last", &last.to_string())]),
                None => Vec::new(),
            };
            match new.changed {
                Some(span) if span.count == 1 => {
                    pieces.extend(fill(&words(&part.changed_one), &[("changed", &span.first.to_string())]));
                }
                Some(span) => {
                    let (count, first, to) = (span.count.to_string(), span.first.to_string(), span.to.to_string());
                    let places = [
                        ("count", count.as_str()),
                        ("first", first.as_str()),
                        ("to", to.as_str()),
                    ];
                    pieces.extend(fill(&words(&part.changed_many), &places));
                }
                None => {}
            }
            join(pieces)
        };
        let versions = match self.run() {
            None => vec![Piece::Slot {
                name: "versions".to_string(),
            }],
            Some(run) => match run.new.get(&watched.name) {
                Some(members) if watched.is_group() => {
                    // Each block that ran the round is named, and told by its own numbers.
                    let told_of = |(block, new): &(BlockId, NewVersions)| {
                        let member = put(with_slots(&words(&part.member)), "versions", &told(new));
                        filled(member, &[("block", block.as_str())])
                    };
                    let between = with_slots(&words(&part.members_between));
                    let mut all = Vec::new();
                    for (i, member) in members.iter().enumerate() {
                        if i > 0 {
                            all.extend(between.iter().cloned());
                        }
                        all.extend(told_of(member));
                    }
                    put(with_slots(&words(&part.group)), "members", &join(all))
                }
                // A datum has its own block alone, told as it always was, with no block named.
                Some(members) => members.iter().flat_map(|(_, new)| told(new)).collect(),
                None => Vec::new(),
            },
        };
        // The words of what the cell does are sent as they are: nothing in them is filled.
        let does = match (&watched.does, &part.does) {
            (Some(words), Some(does)) => put(with_slots(does), "do", &written(&self.named(words.trim()))),
            _ => Vec::new(),
        };
        let line = put(put(each, "versions", &versions), "do", &does);
        filled(line, &[("datum", &watched.name)])
    }

    /// The forms of a datum's content as `given.toml` words them for its kind, the places of a run open or filled.
    fn datum(&self, block: &BlockId, kind: InputKind) -> DatumForms {
        let given = &self.words.given;
        let words = self.kind(kind);
        let choice = match self.flow.blocks.get(block) {
            Some(declared) if declared.values.is_some() => given.choice.as_str(),
            _ => "",
        };
        let form = |text: &str| fill(&text.replace("{choice}", choice), &[("block", block.as_str())]);
        let datum = self.run().and_then(|run| run.data.get(block));
        let text = match (kind, datum) {
            (_, Some(datum)) if kind.one_by_one() => self.versions(&form(&words.text), block, &datum.versions),
            (_, Some(datum)) => self.filled_by(form(&words.text), block, datum, &datum.latest),
            (_, None) => form(&words.text),
        };
        let text_after = match datum {
            Some(datum) if datum.against.is_some() && !kind.one_by_one() => {
                let said = Datum {
                    against: None,
                    ..datum.clone()
                };
                self.filled_by(form(&words.text), block, &said, &datum.latest)
            }
            _ => text.clone(),
        };
        let whole_of = |text: Option<&str>| {
            // default: a block with no values has no choice words, and a kind's `whole` or `lacks_compared` words are optional.
            text.map_or_else(Vec::new, |whole| match datum {
                Some(datum) => self.filled_by(form(whole), block, datum, &datum.latest),
                None => form(whole),
            })
        };
        let (whole, lacks_compared) = (
            whole_of(words.whole.as_deref()),
            whole_of(words.lacks_compared.as_deref()),
        );
        let held_as = |text: &str| match datum {
            Some(datum) => self.filled_by(form(text), block, datum, &datum.latest),
            None => form(text),
        };
        // How many entries new to the cell are later than those a kind that gives them up to a bound gives is said after
        // what is given of the datum, in the kind's words for one or for more.
        let more = datum.filter(|datum| datum.later > 0).and_then(|datum| {
            let words = match datum.later {
                1 => words.more_one.as_deref(),
                _ => words.more.as_deref(),
            }?;
            Some(filled(form(words), &[("left", &datum.later.to_string())]))
        });
        let then_more = |mut pieces: Vec<Piece>| match &more {
            Some(more) => {
                pieces.push(Piece::Text {
                    text: "\n\n".to_string(),
                });
                pieces.extend(more.iter().cloned());
                join(pieces)
            }
            None => pieces,
        };
        DatumForms {
            text: then_more(text),
            text_after: then_more(text_after),
            held: then_more(held_as(&given.held)),
            held_new: then_more(held_as(&given.held_new)),
            whole,
            lacks_compared,
        }
    }

    /// A datum's content as an entry in this situation sends it: none where nothing is sent of it.
    fn datum_as(&self, block: &BlockId, kind: InputKind, stands: Stands) -> Option<(Form, Vec<Piece>)> {
        let forms = self.datum(block, kind);
        let whole = !forms.whole.is_empty();
        // The latest whole in these words, and after it what changed since the version last worked from, one datum's
        // part.
        let then_change = |mut pieces: Vec<Piece>, text: Vec<Piece>| {
            pieces.push(Piece::Text {
                text: "\n\n".to_string(),
            });
            pieces.extend(text);
            Some((Form::Whole, join(pieces)))
        };
        match stands {
            Stands::Unwritten | Stands::NonePicked | Stands::Holds => None,
            Stands::HoldsLatest => Some((Form::Held, forms.held)),
            Stands::HoldsNew => Some((Form::Held, forms.held_new)),
            Stands::Lacks if whole => Some((Form::Whole, forms.whole)),
            Stands::LacksLast if whole => then_change(forms.whole, forms.text_after),
            Stands::LacksCompared if !forms.lacks_compared.is_empty() => Some((Form::Whole, forms.lacks_compared)),
            Stands::LacksCompared if whole => Some((Form::Whole, forms.whole)),
            Stands::LacksComparedAndLast if !forms.lacks_compared.is_empty() => {
                then_change(forms.lacks_compared, forms.text_after)
            }
            Stands::LacksComparedAndLast if whole => then_change(forms.whole, forms.text_after),
            Stands::LacksCompared => Some((Form::Text, forms.text)),
            Stands::Lacks
            | Stands::LacksLast
            | Stands::LacksComparedAndLast
            | Stands::HoldsLast
            | Stands::HoldsLatestLacksLast => Some((Form::Text, forms.text)),
        }
    }

    /// The words of a kind.
    fn kind(&self, kind: InputKind) -> &GivenKind {
        let given = &self.words.given;
        match kind {
            InputKind::Latest => &given.latest,
            InputKind::LastAndLatest => &given.last_and_latest,
            InputKind::All => &given.all,
            InputKind::LatestEntries(_) => &given.latest_entries,
            InputKind::NewEntries(_) => &given.new_entries,
            InputKind::OpenAndNewlyAnswered => &given.open_and_newly_answered,
            InputKind::OpenAndAnswered => &given.open_and_answered,
        }
    }

    /// A text of a datum with the places of this version of it filled: its content and what changed in it, each set
    /// apart from the message's own words in a fence, so that no heading or list in what an agent wrote reads as the
    /// message's own structure (principle agent-writing-is-data), the lines at its end left out; a content with nothing
    /// in it stays empty. Each is at most the bytes `bound` allows, its beginning and its end where it is longer, and
    /// after its fence, as the message's own words, what was left out.
    fn filled_by(&self, pieces: Vec<Piece>, block: &BlockId, datum: &Datum, version: &Version) -> Vec<Piece> {
        let bound = &self.words.given.bound;
        // default: a block whose file says no bound of its own is given by the bound of every block.
        let own = (self.flow.blocks.get(block)).and_then(|declared| declared.given_bytes);
        // default: a block that names no bound of its own is bounded by the message's alone.
        let most = own.map_or(bound.content_bytes, |own| bound.content_bytes.min(own.get()));
        let number = version.number.to_string();
        // A text in its fence, and beneath it, where something was left out, the line that says so in these words: of
        // what the records hold of it, `held` with the bytes in what is given of it where each cut put what it added to
        // it, how many of its bytes the fence leaves out; or else of the text itself.
        let apart = |said: &str, cut: &str, held: Option<(usize, &[(usize, usize)])>| match said.trim_end_matches('\n')
        {
            "" => String::new(),
            said => {
                let at = flow::system::within_cut(said, most, &bound.inside);
                let fence = text::fenced(&at.text);
                let (size, shown) = match held {
                    // What is kept of the text at its two ends, less the bytes the cuts of each test added to it.
                    Some((stored, added)) => {
                        let ends = [(0, at.head), (said.len() - at.tail, said.len())];
                        let own = |(from, to): (usize, usize)| {
                            let marks: usize = (added.iter())
                                .map(|&(a, b)| b.min(to).saturating_sub(a.max(from)))
                                .sum();
                            (to - from) - marks
                        };
                        (stored, ends.into_iter().map(own).sum())
                    }
                    None => (said.len(), said.len() - at.out),
                };
                let left = size.saturating_sub(shown);
                if left == 0 {
                    return fence;
                }
                let (left, size) = (left.to_string(), size.to_string());
                let slots = [
                    ("left", left.as_str()),
                    ("size", size.as_str()),
                    ("block", block.as_str()),
                    ("number", number.as_str()),
                ];
                format!("{fence}\n\n{}", text::as_written(&text::fill(cut, &slots)))
            }
        };
        // What the records hold of the version, which the tool `version` gives whole.
        let (cut, held) = match &version.standing {
            Standing::InPlace => (&bound.cut_given, None),
            Standing::Own => (&bound.cut, None),
            Standing::Shortened { stored, added } => (&bound.cut, Some((*stored, added.as_slice()))),
        };
        // default: a datum with no diff fills the place empty, which is what it is for such a version.
        let diff = apart(datum.diff.as_deref().unwrap_or_default(), &bound.cut_change, None);
        let content = apart(&version.content, cut, held);
        // default: a datum with no last version fills the place empty, which is what it is for such a version.
        let last = datum.last.map(|l| l.to_string()).unwrap_or_default();
        let given = &self.words.given;
        let since = match datum.lacks_last {
            true => given.since.replace("{last_number}", &last),
            false => String::new(),
        };
        let by = WholeWords::of(given).by(&version.by);
        let replied = if version.replied { given.replied.as_str() } else { "" };
        // default: a datum with no command for the whole change fills the place empty, which is what it is for such a
        // version.
        let against = match datum.against.as_deref() {
            Some(command) => given.against.replace("{command}", command),
            None => String::new(),
        };
        let places = [
            ("by", by.as_str()),
            ("replied", replied),
            ("against", against.as_str()),
            ("since", since.as_str()),
            ("number", number.as_str()),
            ("last_number", last.as_str()),
            ("first_number", number.as_str()),
            // default: a version with no value fills the place empty, which is what it is for such a version.
            ("value", version.value.as_deref().unwrap_or_default()),
            ("diff", diff.as_str()),
            ("content", content.as_str()),
        ];
        filled(pieces, &places)
    }

    /// The text of a datum given as some of its versions one after another, as `all`, with each of these versions: the
    /// first as the text says, and in place of `{each_version}` each later one as the first, as what stands before that
    /// place says it, and between two of them what stands between the first and that place.
    fn versions(&self, pieces: &[Piece], block: &BlockId, versions: &[Version]) -> Vec<Piece> {
        let each = pieces
            .iter()
            .position(|p| matches!(p, Piece::Slot { name } if name == "each_version"));
        // default: a text with no `{each_version}` place is given as it is.
        let mut one = each.map_or_else(|| pieces.to_vec(), |at| pieces[..at].to_vec());
        let mut between = String::new();
        if let Some(Piece::Text { text }) = one.last_mut() {
            let kept = text.trim_end().len();
            between = text[kept..].to_string();
            text.truncate(kept);
        }
        let datum = Datum::default();
        // default: a datum with no later version has an empty list of them, and one version only is given as it is.
        let (Some(first), later) = (versions.first(), versions.get(1..).unwrap_or_default()) else {
            return pieces.to_vec();
        };
        let later: Vec<String> = (later.iter())
            .map(|v| text::as_written(&self.filled_by(one.clone(), block, &datum, v)))
            .collect();
        let filled = self.filled_by(pieces.to_vec(), block, &datum, first);
        put(filled, "each_version", &written(&later.join(&between)))
    }
}
