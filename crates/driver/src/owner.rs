//! What a work waits on the owner for, defined once (principle one-count-of-what-waits): the page's count, each item's
//! mark, the cards the owner acts on, the browser's notifications, the stretches of a work's bar the owner held it, and
//! what `wf-agents wait` says rests for a person are all read from [`waits`].
//!
//! A work waits on the owner for: a question put to them that holds it, at its cell or at a precondition that only
//! their answers make hold, as the check before the merge does; a cell at its limit, or its run; a
//! precondition the owner makes hold by writing a block, as a review's verdict for them to rule on; a pause the engine
//! made; and the agents' command line where it cannot run, which only the owner mends. Who can make a precondition
//! hold is what the flow declares of each block, as the deciding code reads it ([`Maker::Owner`]). Nothing else is the
//! owner's to end: a fault, a stalled work, the owner's own pause, a slot, a source outside the work, the project's
//! turn, the wait every work shares for any other cause, which the engine lifts by itself, and the owner's own pause of
//! every work, which is the owner's and is said and lifted where it is set.
//!
//! The engine's pause of every work, which it sets as it starts with works going on unless the stop it ended on chose
//! that they go on, is the owner's to lift, and belongs to no work: it is one wait of the installation, however many
//! works it holds, and is read from [`installation_waits`], which the count of the bar and the browser's notifications
//! read beside each work's own.
//!
//! Each is said in a sentence in the words beside the flows ([`flow::agents::OwnerWords`]), of the flow the work runs
//! on, with what the owner does that ends it.

use decide::questions::{self, Standing};
use decide::run::Limit;
use decide::{BlockId, CellId, Condition, Decision, End, HaltId, Holder, Maker, Records, Seq, TestKind, Waited};
use flow::Kind;
use flow::agents::{OwnerWords, fill, sentence};
use work::{Actor, Halt};

use crate::Kept;

/// The key of the engine's pause.
pub const PAUSE: &str = "pause";
/// The key of a cell, or its run, at its limit.
pub const LIMIT: &str = "limit";
/// The key of the agents' command line that cannot run.
pub const AGENTS: &str = "agents";
/// The key of the engine's pause of the works that were going on as it started, the one wait of the installation.
pub const BATCH: &str = "batch";

/// One thing a work waits on the owner for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Waiting {
    /// Names it within its work, the same each time it is read while it stands: the address a notification opens and
    /// the card the owner acts on are found by it.
    pub key: String,
    /// Why the work waits on the owner for it, in a sentence: for a question, what it asks.
    pub why: String,
    /// What the owner does that ends it.
    pub ends: Ends,
}

/// What the owner does that ends a wait on them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ends {
    /// Answers the latest version of the work's question of this name, by one of its options: the version by its number
    /// among the versions of its cell's questions, none where it has none, as a question of a cell with no questions of
    /// its own.
    Answer { question: String, version: Option<u64> },
    /// Lets the run that reached its limit go on, as the result of this halt.
    GoOn { halt: HaltId },
    /// Lets the cell go on past its limit.
    LetGo { cell: CellId },
    /// Writes the block with this value, which makes the precondition hold; none where the block's values do not make
    /// that plain, and the owner says to the cell what is to be done.
    Write { block: BlockId, value: Option<String> },
    /// Lets the work go on, lifting the engine's pause; of the installation's wait, lets every work paused in a batch
    /// go on.
    Resume,
    /// Cancels a work after reviewing a provider safety refusal.
    Cancel,
    /// Does what this says, which no control of the page does; the engine sees it done by itself.
    Outside { what: String },
}

/// The project's architect can end this wait if it can act on the work and the act follows the flow and switch.
pub fn architect_for_wait<'a>(kept: Kept<'a>, answers: bool, ends: &Ends) -> Option<&'a str> {
    let project = kept.item.project.as_deref()?;
    if kept.on.stands_at_root() {
        return None;
    }
    let can_end = match ends {
        Ends::Answer { question, .. } => architect_answer(kept.flow, answers, question).is_ok(),
        Ends::GoOn { .. } | Ends::LetGo { .. } | Ends::Resume => answers,
        Ends::Write { block, value } => {
            value.is_none()
                && kept
                    .flow
                    .blocks
                    .get(block)
                    .is_some_and(|block| block.writers.people && block.values.is_none())
        }
        Ends::Cancel | Ends::Outside { .. } => false,
    };
    can_end.then_some(project)
}

/// What a return that names a block of the architect's waits as dealt with owes for one wait that stands, read once for
/// the batch that disposes of it and the check that sends the return back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Owed {
    /// An act of the architect clears it, and saying why it stays is no disposition: a question the architect may answer.
    Act,
    /// An act of the architect clears it, or a remark or a talk that gives its reference says why it is left to the
    /// owner: a question the owner reserved, a block people write, a pause, a limit.
    ActOrReason,
    /// No act of the architect touches it, so that nothing is owed: a stop after a provider's safety refusal, the
    /// agents' program that cannot run.
    Nothing,
}

/// What a return owes for a wait that ends this way, on this flow.
pub(crate) fn owed(owner_only_questions: &[String], ends: &Ends) -> Owed {
    match ends {
        Ends::Answer { question, .. } if owner_only_questions.iter().any(|name| name == question) => Owed::ActOrReason,
        Ends::Answer { .. } => Owed::Act,
        Ends::Write { .. } | Ends::Resume | Ends::GoOn { .. } | Ends::LetGo { .. } => Owed::ActOrReason,
        Ends::Cancel | Ends::Outside { .. } => Owed::Nothing,
    }
}

/// Why the project's architect cannot answer this question. The flow names both exceptions to the switch.
pub(crate) enum AnswerRefusal {
    SwitchOff,
    OwnersOnly,
}

pub(crate) fn architect_answer(flow: &flow::Compiled, answers: bool, question: &str) -> Result<(), AnswerRefusal> {
    if flow
        .cells
        .iter()
        .any(|cell| cell.split_question.as_deref() == Some(question))
    {
        Ok(())
    } else if !answers {
        Err(AnswerRefusal::SwitchOff)
    } else if flow.owner_only_questions.iter().any(|name| name == question) {
        Err(AnswerRefusal::OwnersOnly)
    } else {
        Ok(())
    }
}

/// One thing the whole installation waits on the owner for, which no work does: since when it has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstallationWaiting {
    pub waiting: Waiting,
    pub since: work::Time,
}

/// What the installation waits on the owner for, as the works paused in a batch stand: where the engine pressed it, as
/// it started with works going on, and some work still stands paused in it, one wait, however many works that is, said
/// in the words beside the flows with how many; where the owner pressed it, or none stands, none, since it is the
/// owner's own and ends when they say. The owner lifts it with Start all, or work by work.
pub fn installation_waits(together: crate::PausedTogether, words: &OwnerWords) -> Vec<InstallationWaiting> {
    match together.engine_since.filter(|_| together.by_engine > 0) {
        Some(since) => vec![InstallationWaiting {
            waiting: Waiting {
                key: BATCH.to_string(),
                why: fill(&words.held, &[("works", &together.by_engine.to_string())]),
                ends: Ends::Resume,
            },
            since,
        }],
        None => Vec::new(),
    }
}

/// What holds every work at once at a moment, which whoever reads a work's stretches reads: what the agents' command
/// line said, where it cannot run and their wait holds their rounds, which the owner mends.
#[derive(Clone, Copy, Debug, Default)]
pub struct Shared<'a> {
    pub cannot_run: Option<&'a str>,
}

/// The cell whose round the work would begin on this decision, were nothing outside the work to hold it: the one that
/// would run, or go on, its own pause (`held`) not holding it. What the wait every work shares holds is read by this in
/// the owner's count ([`waits`]) and in the time bar (module `time`), so that the two cannot read it differently.
pub fn would_begin(decision: &Decision, held: Option<Holder>) -> Option<&CellId> {
    match decision {
        Decision::Run { cell, .. } => Some(cell),
        Decision::GoOn { cell, .. } if !matches!(held, Some(Holder::Pause)) => Some(cell),
        _ => None,
    }
}

/// Why a safety-stopped architect is out of service, on the existing project root.
pub fn safety_root(kept: &Kept<'_>) -> Option<String> {
    if !kept.on.stands_at_root() || kept.work.records.cancelled().is_some() {
        return None;
    }
    let reason = sentence(kept.work.safety_refusal()?);
    Some(fill(&kept.flow.waits.owner.safety_root, &[("reason", &reason)]))
}

/// Everything the work, on these records and so decided, waits on the owner for, in the order it waits for them: the
/// engine's pause, then what it waits for at its cell, then the agents' command line. `held` is what holds back the
/// round it would begin next, where anything does, and is read here only to tell whether the wait every work shares
/// holds a round the work would otherwise begin. The engine's pause of the works that were going on as it started is
/// none of the work's own waits: the one wait of the installation says it ([`installation_waits`]).
pub fn waits(
    kept: &Kept<'_>,
    records: &Records,
    before: Option<Seq>,
    decision: &Decision,
    held: Option<Holder>,
    shared: Shared<'_>,
) -> Vec<Waiting> {
    let words = &kept.flow.waits.owner;
    let mut waits = Vec::new();
    if before.is_none()
        && !matches!(decision, Decision::Ended(_))
        && let Some(reason) = kept.work.safety_refusal()
    {
        if !kept.on.stands_at_root() {
            push(
                &mut waits,
                PAUSE.to_string(),
                fill(&words.safety_review, &[("reason", &sentence(reason))]),
                Ends::Cancel,
            );
        }
        return waits;
    }
    // A round under way goes on under a pause, and a run that answers the owner's words begins under it: the pause
    // holds the work once they are done.
    if let Decision::Fault(_) | Decision::Busy { .. } | Decision::Hurry { .. } | Decision::Abandon { .. } = decision {
        return waits;
    }
    let pause_holds = !matches!(decision, Decision::Run { .. });
    // A work that ended is paused by the engine only where letting go of what it held failed after it ended.
    let ended = match decision {
        Decision::Ended(end) => Some(decide::ended_at_before(*end, records, before)),
        _ => None,
    };
    // The engine's pause holds the work for the owner under a pause an architect made after it, which does not hide it:
    // a work the engine paused waits on the owner first, and a pause of an architect after it is no let-on, so the work
    // stays in the owner's list ([`by_architects_alone`]). A pause the owner made after it is the owner's own word on
    // the work, which then waits on that pause.
    if pause_holds
        && let Some(pause) = decide::engine_hold_before(records, before).filter(|pause| pause.batch.is_none())
        && by_architects_alone(kept.work, records, pause.at, before)
        && ended.is_none_or(|at| at.is_some_and(|at| pause.at > at))
    {
        let why = match &pause.why {
            Some(reason) => fill(&words.paused, &[("reason", &sentence(reason))]),
            None => words.no_reason.clone(),
        };
        push(&mut waits, PAUSE.to_string(), why, Ends::Resume);
    }
    if ended.is_some() {
        return waits;
    }
    let agent = |cell: &CellId| (kept.flow.cells.iter()).any(|spec| spec.id == *cell && spec.kind == Kind::Agent);
    // The cell whose agent's next round the wait every work shares holds, where it holds one: one that would begin a
    // round ([`would_begin`]), or that waits for a slot or for the turn alone, which the owner's mend of the wait ends
    // for it as for every other.
    let shared_holds = would_begin(decision, held).or(match decision {
        Decision::Wait { at, on } if matches!(on.as_slice(), [Waited::Slot] | [Waited::Turn(_)]) => Some(at),
        _ => None,
    });
    if let Decision::Wait { at, on } = decision {
        for waited in on {
            at_cell(kept, (records, before), words, at, waited, &mut waits);
        }
    }
    if let (Some(cell), Some(why)) = (shared_holds, shared.cannot_run)
        && agent(cell)
    {
        let what = Ends::Outside {
            what: words.mend.clone(),
        };
        push(
            &mut waits,
            AGENTS.to_string(),
            fill(&words.agents, &[("why", &sentence(why))]),
            what,
        );
    }
    waits
}

/// Whether every pause made after this place, and before the place `before` where one is given, as these records hold
/// them, was made by the architect of a project, as the work keeps who made it ([`work::Work::acted_for`]); so where
/// none was made. A pause whose maker is not kept is the owner's, as one kept before makers were kept.
fn by_architects_alone(work: &work::Work, records: &Records, after: Seq, before: Option<Seq>) -> bool {
    (records.pauses.iter())
        .filter(|pause| pause.paused && pause.at > after && before.is_none_or(|before| pause.at < before))
        .all(|pause| matches!(work.acted_for(pause.at), Some(acted) if matches!(acted.by, Actor::Architect { .. })))
}

/// The place at which the work ended, as the walk says it ([`decide::ended_at`]); none where the records do not say.
pub(crate) fn ended_at(records: &Records, end: End) -> Option<Seq> {
    decide::ended_at(end, records)
}

/// What lets the work go on past this limit it waits at, with no words: the cell let go on, where the wait is a
/// cell's limit of send-backs or of calls, and the run's halt given its result to go on, where the wait is a halt the
/// run rests at its limit. None of any other wait, and of a halt that is not at its limit. [`waits`] says it in words,
/// and a project's architect lets a work on past it by the same ([`limit_ends`]).
pub fn limit_end(work: &work::Work, at: &CellId, waited: &Waited) -> Option<Ends> {
    match waited {
        Waited::Halt { halt, .. } => {
            matches!(work.halts.get(halt), Some(Halt::AtLimit(_))).then_some(Ends::GoOn { halt: *halt })
        }
        Waited::Limit { .. } | Waited::Calls { .. } => Some(Ends::LetGo { cell: at.clone() }),
        Waited::Precondition { .. }
        | Waited::Slot
        | Waited::Turn(_)
        | Waited::Answer { .. }
        | Waited::Outside { .. }
        | Waited::New { .. }
        | Waited::First { .. }
        | Waited::Gathering { .. } => None,
    }
}

/// What lets the work go on past each limit it waits at as this decision says, with no words: the owner's to end
/// ([`limit_end`]).
pub fn limit_ends(work: &work::Work, decision: &Decision) -> Vec<Ends> {
    match decision {
        Decision::Wait { at, on } => on.iter().filter_map(|waited| limit_end(work, at, waited)).collect(),
        _ => Vec::new(),
    }
}

/// What the work waits on the owner for of this, which it waits for at this cell, its records as they stood before the
/// place given, or as they stand where none is.
fn at_cell(
    kept: &Kept<'_>,
    (records, before): (&Records, Option<Seq>),
    words: &OwnerWords,
    at: &CellId,
    waited: &Waited,
    waits: &mut Vec<Waiting>,
) {
    let cell = at.as_str();
    match waited {
        Waited::Halt { halt: call, .. } => {
            if let (Some(Halt::AtLimit(limit)), Some(ends)) =
                (kept.work.halts.get(call), limit_end(kept.work, at, waited))
            {
                let why = match limit {
                    Limit::Returns { sent_back } => {
                        let sent_back = sent_back.to_string();
                        fill(&words.returns, &[("cell", cell), ("sent_back", sent_back.as_str())])
                    }
                    Limit::Calls { made } => {
                        let made = made.to_string();
                        fill(&words.made, &[("cell", cell), ("made", made.as_str())])
                    }
                };
                push(waits, LIMIT.to_string(), why, ends);
            }
        }
        Waited::Precondition { on: key, by } if by.contains(&Maker::Owner) => {
            for block in decide::keeping_before(&kept.flow.flow, records, at, key, before) {
                let Some(outsiders) = kept.flow.flow.outsiders(&block) else {
                    continue;
                };
                if outsiders.people {
                    let requires = key_words(key);
                    let places = [("block", block.as_str()), ("cell", cell), ("key", requires.as_str())];
                    let ends = Ends::Write {
                        value: holding(kept, key, &block),
                        block: block.clone(),
                    };
                    push(waits, format!("write-{block}"), fill(&words.ruling, &places), ends);
                } else if outsiders.by_owner {
                    unanswered(kept, (records, before), waits);
                }
            }
        }
        // At its last cell, which nothing new runs, the work waits for a new version of a block that runs it, and the
        // owner may write one: no value ends that wait, as a precondition's key says one, so the control gives none.
        Waited::New { block, by } if by.contains(&Maker::Owner) => {
            let Some(outsiders) = kept.flow.flow.outsiders(block) else {
                return;
            };
            if outsiders.people {
                let places = [("block", block.as_str()), ("cell", cell)];
                let ends = Ends::Write {
                    block: block.clone(),
                    value: None,
                };
                push(waits, format!("write-{block}"), fill(&words.new_version, &places), ends);
            } else if outsiders.by_owner {
                unanswered(kept, (records, before), waits);
            }
        }
        Waited::Limit { runs, by } => {
            let runs = runs.to_string();
            let why = fill(
                &words.limit,
                &[("cell", cell), ("by", by.as_str()), ("runs", runs.as_str())],
            );
            if let Some(ends) = limit_end(kept.work, at, waited) {
                push(waits, LIMIT.to_string(), why, ends);
            }
        }
        Waited::Calls { runs } => {
            let runs = runs.to_string();
            let (text, samples, allowed) = match decide::calls_line_before(records, at, before) {
                Some(line) if line.whole_flow => (&words.calls_flow, line.samples, line.allowed),
                Some(line) => (&words.calls_own, line.samples, line.allowed),
                None => (&words.calls, 0, 0),
            };
            let (samples, allowed) = (samples.to_string(), allowed.to_string());
            let why = fill(
                text,
                &[
                    ("cell", cell),
                    ("runs", runs.as_str()),
                    ("samples", samples.as_str()),
                    ("allowed", allowed.as_str()),
                ],
            );
            if let Some(ends) = limit_end(kept.work, at, waited) {
                push(waits, LIMIT.to_string(), why, ends);
            }
        }
        Waited::Answer { question: name } => {
            if let Some(standing) = questions::question(records, name, before) {
                question(kept, name, &standing, waits);
            }
        }
        Waited::Precondition { .. }
        | Waited::New { .. }
        | Waited::First { .. }
        | Waited::Slot
        | Waited::Turn(_)
        | Waited::Outside { .. }
        | Waited::Gathering { .. } => {}
    }
}

/// What its source writes changes as the owner answers the work's questions: each that stands without the owner's
/// answer to its latest version, which the cell waits for, is a wait on them. Read of the questions not answered
/// alone, as they stood before the place given or stand where none is ([`questions::unanswered`]).
fn unanswered(kept: &Kept<'_>, (records, before): (&Records, Option<Seq>), waits: &mut Vec<Waiting>) {
    for (name, standing) in questions::unanswered(records, before) {
        question(kept, name, &standing, waits);
    }
}

/// The wait for the owner's answer to the latest version of a question of the work, said by what it asks.
fn question(kept: &Kept<'_>, name: &str, standing: &Standing<'_>, waits: &mut Vec<Waiting>) {
    let why = match kept.work.question(standing.latest) {
        Some(work::Question::Asked { ask, .. }) => ask.clone(),
        _ => name.to_string(),
    };
    let latest = standing.latest;
    let ends = Ends::Answer {
        question: name.to_string(),
        version: kept.question_version(&latest.cell, latest.at),
    };
    let key = format!("answer-{name}");
    if !waits.iter().any(|w| w.key == key) {
        waits.push(Waiting { key, why, ends });
    }
}

/// Adds the wait, where none of its key is there already: a question the work waits for both at its cell and at the
/// merge is one.
fn push(waits: &mut Vec<Waiting>, key: String, why: String, ends: Ends) {
    if !waits.iter().any(|w| w.key == key) {
        waits.push(Waiting { key, why, ends });
    }
}

/// A key of a cell's `requires` as the cell's file writes it: `review_ok = yes`, `test = settled`.
fn key_words(key: &Condition) -> String {
    match key {
        Condition::Is { block, value } => format!("{block} = {value}"),
        Condition::Test(name) => format!("test = {name}"),
    }
}

/// The value of the block that makes the key hold, where the block's values make it plain: the key's own value, or the
/// named test's where it holds when a block has it; where it holds when none has it, the block's only other value.
/// None where that is not plain, as of a test of content or of an answer, which look for no value.
fn holding(kept: &Kept<'_>, key: &Condition, block: &BlockId) -> Option<String> {
    let values: &[String] = (kept.flow.blocks.get(block))
        .and_then(|b| b.values.as_deref())
        // default: a block that declares no values gives an empty list and so no value to write, which the Write end
        // carries as none.
        .unwrap_or_default();
    let has = |value: &str| values.iter().any(|v| v == value).then(|| value.to_string());
    match key {
        Condition::Is { value, .. } => has(value),
        Condition::Test(name) => {
            let test = kept.flow.flow.tests().get(name)?;
            let is = test.is.as_deref()?;
            match test.kind {
                TestKind::All | TestKind::Any => has(is),
                TestKind::None | TestKind::NoneStanding => {
                    let others: Vec<&String> = values.iter().filter(|v| v.as_str() != is).collect();
                    match others.as_slice() {
                        [other] => Some((*other).clone()),
                        _ => None,
                    }
                }
                TestKind::AnyContent | TestKind::AllContent | TestKind::Answered => None,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    //! Each kind the one definition names is counted, with its key, its reason in the words beside the flows and the
    //! act that ends it; each kind that is not the owner's to end is not. The decisions are given by hand, so that each
    //! kind is tried on its own, whatever records would bring it about.

    use std::collections::BTreeMap;

    use decide::{Outsider, Pause, Pauser, Questioned, Returned, RunId, Who, Written};
    use flow::{Compiled, Has, Source, compile};
    use store::{First, Item, ItemNumber, WorkHead, WorkNumber};
    use work::{Back, Question, Said, Time, Work};

    use super::*;

    /// A writer, which writes a text and a verdict that people may write too, and the merge, which requires the verdict
    /// to be `yes` and the questions to have the owner's answers: what the engine writes of them only the owner's
    /// answers change. With the words beside the repository's flows.
    fn flow() -> Compiled {
        let text = r#"
            name = "small"
            order = ["write", "merge"]
            [limits]
            runs = 3
            returns = 2
            calls = 3
        "#;
        let write = r#"
            title = "Write"
            kind = "agent"
            effort = "high"
            line = "main"
            task = "Write the text the request asks for."
            watches = ["request"]
            outputs = ["text", "verdict"]

            [kinds]
            request = "last_and_latest"
        "#;
        let merge = r#"
            title = "Merge"
            kind = "engine"
            act = "merge"
            requires = { verdict = "yes", asked = "answered" }
            watches = ["text"]
            outputs = ["merged"]
        "#;
        let source = Source {
            flow: text.to_string(),
            cells: [("write", write), ("merge", merge)]
                .iter()
                .map(|(id, text)| (id.to_string(), text.to_string()))
                .collect(),
            files: test_support::texts(&[
                (&flow::waits_file(), include_str!("../../../flow/agents/waits.toml")),
                (
                    &flow::act_file("merge"),
                    include_str!("../../../flow/agents/acts/merge.toml"),
                ),
                ("lines/main.toml", ""),
                ("blocks/request.toml", "from = \"owner\"\n"),
                ("blocks/text.toml", ""),
                ("blocks/verdict.toml", "values = [\"yes\", \"no\"]\nfrom = \"owner\"\n"),
                (
                    "blocks/asked.toml",
                    "values = [\"waiting\", \"answered\"]\ndefault = \"answered\"\nfrom = \"asked\"\n\
                     changed_by = \"owner\"\n",
                ),
                ("blocks/merged.toml", "shown = true\n"),
            ]),
        };
        let has = Has {
            sources: ["asked".to_string()].into(),
            acts: ["merge".to_string()].into(),
            ..Has::default()
        };
        compile(&source, &has).expect("the definition compiles")
    }

    fn head() -> WorkHead {
        WorkHead {
            number: WorkNumber(12),
            item: ItemNumber(3),
            flow: "small".to_string(),
            added: Time(0),
        }
    }

    fn item() -> Item {
        let first = First {
            title: "Greet".to_string(),
            level: None,
            project: None,
            depends_on: Vec::new(),
            tags: Vec::new(),
            continues: None,
        };
        Item::new(ItemNumber(3), Time(0), first, Vec::new())
    }

    /// What the work on these records, so decided, waits on the owner for, nothing holding every work.
    fn of(work: &Work, decision: &Decision) -> Vec<Waiting> {
        of_with(work, decision, None, Shared::default())
    }

    fn of_with(work: &Work, decision: &Decision, held: Option<Holder>, shared: Shared<'_>) -> Vec<Waiting> {
        let (flow, head, item) = (flow(), head(), item());
        let on = crate::On::installed_flow(&flow);
        let kept = Kept {
            head: &head,
            item: &item,
            flow: &flow,
            on: &on,
            accounts: None,
            passed: &[],
            work,
        };
        waits(&kept, &work.records, None, decision, held, shared)
    }

    fn at(cell: &str, on: Vec<Waited>) -> Decision {
        Decision::Wait { at: cell.into(), on }
    }

    fn going(cell: &str) -> Decision {
        Decision::GoOn {
            cell: cell.into(),
            run: RunId(1),
        }
    }

    /// The work's first run asked these questions, by their names and whether its cell waits for each, each asking
    /// `Which way for NAME?`; the owner answered those named.
    fn asking(asked: &[(&str, bool)], answered: &[&str]) -> Work {
        let mut work = Work::default();
        work.records.push_returned(Returned {
            run: RunId(1),
            at: Seq(2),
            ended: decide::Ending::CameBack,
            calls_line: None,
        });
        let questions = (asked.iter())
            .map(|(name, waits)| Question::Asked {
                name: name.to_string(),
                waits: *waits,
                recommends: Some(1),
                ask: format!("Which way for {name}?"),
                options: Vec::new(),
                about: None,
                reasons: BTreeMap::new(),
            })
            .collect();
        let said = Said {
            questions,
            observations: Vec::new(),
        };
        work.back.insert(
            (RunId(1), 1),
            Back::Returned {
                dealt_with: Vec::new(),
                handed: Vec::new(),
                asks: Vec::new(),
                found: Vec::new(),
                said: Box::new(said),
                engine: Vec::new(),
                waits_for: None,
                read: Vec::new(),
                seen: Vec::new(),
                protected: Default::default(),
                expected: Default::default(),
            }
            .into(),
        );
        for (i, (name, waits)) in asked.iter().enumerate() {
            work.records.push_questions(Questioned {
                name: name.to_string(),
                cell: "write".into(),
                run: RunId(1),
                engine: false,
                waits: *waits,
                withdrawn: false,
                at: Seq(3 + i as u64),
            });
        }
        for name in answered {
            let version = (work.records.questions.iter()).find(|q| q.name == *name).map(|q| q.at);
            work.records.push_answers(decide::Answered {
                question: name.to_string(),
                version: version.expect("asked"),
                option: 1,
                why: None,
                at: Seq(20),
            });
        }
        work
    }

    /// A version of the block, written from outside the cells with this value.
    fn written(work: &mut Work, block: &str, by: Outsider, value: &str, at: u64) {
        work.records.push_written(Written {
            block: block.into(),
            by,
            matters: true,
            value: Some(value.to_string()),
            empty: false,
            said_to: None,
            at: Seq(at),
        });
    }

    fn paused(work: &mut Work, by: Pauser, why: Option<&str>) {
        work.records.push_pauses(Pause {
            paused: true,
            at: Seq(30),
            by,
            why: why.map(str::to_string),
            waits_for: Vec::new(),
            batch: None,
        });
    }

    fn batch_paused(work: &mut Work, by: Pauser, why: &str) {
        work.records.push_pauses(Pause {
            paused: true,
            at: Seq(30),
            by,
            why: Some(why.to_string()),
            waits_for: Vec::new(),
            batch: Some(1),
        });
    }

    fn keys(waits: &[Waiting]) -> Vec<&str> {
        waits.iter().map(|wait| wait.key.as_str()).collect()
    }

    #[test]
    fn a_question_the_work_waits_for_at_its_cell_is_the_owners_said_by_what_it_asks() {
        let work = asking(&[("way", true)], &[]);
        let decision = at(
            "write",
            vec![Waited::Answer {
                question: "way".to_string(),
            }],
        );
        // The cell has no questions of its own in this flow, so no version of them names the question.
        let ends = Ends::Answer {
            question: "way".to_string(),
            version: None,
        };
        assert_eq!(
            of(&work, &decision),
            [Waiting {
                key: "answer-way".to_string(),
                why: "Which way for way?".to_string(),
                ends,
            }]
        );
    }

    #[test]
    fn the_merge_waiting_for_the_owners_answers_waits_for_each_question_that_stands_unanswered() {
        let mut work = asking(&[("a", false), ("b", false), ("c", false)], &["c"]);
        written(&mut work, "asked", Outsider::Outside, "waiting", 10);
        let key = Condition::Is {
            block: "asked".into(),
            value: "answered".to_string(),
        };
        // Who can make it hold is what the flow declares of the block: the owner, whose answers alone change it.
        let decision = at(
            "merge",
            vec![Waited::Precondition {
                on: key,
                by: vec![Maker::Owner],
            }],
        );
        let waits = of(&work, &decision);
        assert_eq!(keys(&waits), ["answer-a", "answer-b"]);
        // Each is said by what it asks, and nothing else is said of why the merge waits for it.
        assert_eq!(waits[1].why, "Which way for b?");
    }

    #[test]
    fn a_block_the_owner_may_write_that_keeps_a_precondition_is_a_ruling_with_the_value_that_makes_it_hold() {
        let mut work = Work::default();
        written(&mut work, "verdict", Outsider::Person, "no", 4);
        let key = Condition::Is {
            block: "verdict".into(),
            value: "yes".to_string(),
        };
        let by = vec![Maker::Owner, Maker::Cell { cell: "write".into() }];
        let decision = at("merge", vec![Waited::Precondition { on: key.clone(), by }]);
        let ends = Ends::Write {
            block: "verdict".into(),
            value: Some("yes".to_string()),
        };
        assert_eq!(
            of(&work, &decision),
            [Waiting {
                key: "write-verdict".to_string(),
                why: "`verdict` keeps `verdict = yes` from holding.".to_string(),
                ends,
            }]
        );
        // One only cells can make hold is not the owner's.
        let by = vec![Maker::Cell { cell: "write".into() }];
        assert_eq!(
            of(&work, &at("merge", vec![Waited::Precondition { on: key, by }])),
            Vec::<Waiting>::new()
        );
    }

    #[test]
    fn a_new_version_of_a_block_the_owner_writes_that_the_last_cell_waits_for_is_the_owners_to_write() {
        let work = Work::default();
        let new = |by: Vec<Maker>| Waited::New {
            block: "request".into(),
            by,
        };
        let by = vec![Maker::Owner, Maker::Cell { cell: "write".into() }];
        // Nothing says what value would end the wait, as a precondition's key does: the control writes none, and the
        // reason says what the work waits for.
        assert_eq!(
            of(&work, &at("merge", vec![new(by)])),
            [Waiting {
                key: "write-request".to_string(),
                why: "Nothing new runs `merge`, and a new version of `request` would.".to_string(),
                ends: Ends::Write {
                    block: "request".into(),
                    value: None,
                },
            }]
        );
        // One only cells or a source outside the work can write is not the owner's.
        let others = vec![
            Maker::Cell { cell: "write".into() },
            Maker::Outside {
                source: "dependencies".to_string(),
            },
        ];
        assert_eq!(of(&work, &at("merge", vec![new(others)])), Vec::<Waiting>::new());
        // Nor is one the owner is said to write that people do not: the flow's declaration decides who writes it.
        let by = vec![Maker::Owner];
        let text = Waited::New {
            block: "text".into(),
            by,
        };
        assert_eq!(of(&work, &at("merge", vec![text])), Vec::<Waiting>::new());
    }

    #[test]
    fn a_new_version_of_a_block_the_owner_changes_by_answering_is_the_owners_answers_to_the_questions_that_stand() {
        let mut work = asking(&[("a", false), ("b", false), ("c", false)], &["c"]);
        written(&mut work, "asked", Outsider::Outside, "waiting", 10);
        let new = || Waited::New {
            block: "asked".into(),
            by: vec![Maker::Owner],
        };
        // The owner writes `asked` only by answering: each question that stands without his answer is a wait, said by
        // what it asks, as for a precondition on the same block.
        let waits = of(&work, &at("merge", vec![new()]));
        assert_eq!(keys(&waits), ["answer-a", "answer-b"]);
        assert_eq!(waits[1].why, "Which way for b?");
        // Where every question has its answer there is nothing for him to answer.
        let answered = asking(&[("a", false)], &["a"]);
        assert_eq!(of(&answered, &at("merge", vec![new()])), Vec::<Waiting>::new());
    }

    #[test]
    fn a_cell_and_a_run_at_their_limits_are_the_owners_with_what_lets_them_go_on() {
        let mut work = Work::default();
        work.halts
            .insert(HaltId(9), Halt::AtLimit(Limit::Returns { sent_back: 2 }));
        let at_limit = Waited::Halt {
            halt: HaltId(9),
            on: Some(Who::Owner),
        };
        let run = of(&work, &at("write", vec![at_limit]));
        assert_eq!(keys(&run), [LIMIT]);
        // Each said beside the cell, which it does not name.
        assert_eq!(
            run[0].why,
            "The cell's run had 2 returns sent back, which is its limit."
        );
        assert_eq!(run[0].ends, Ends::GoOn { halt: HaltId(9) });
        let cell = of(
            &work,
            &at(
                "write",
                vec![Waited::Limit {
                    runs: 3,
                    by: "check".into(),
                }],
            ),
        );
        assert_eq!(
            cell[0].why,
            "`check` sent the cell back, 3 in a row, which is its limit."
        );
        assert_eq!(cell[0].ends, Ends::LetGo { cell: "write".into() });
        let calls = of(&work, &at("write", vec![Waited::Calls { runs: 3 }]));
        assert_eq!(keys(&calls), [LIMIT]);
        assert!(
            calls[0].why.contains("the flow's"),
            "no line was given: {}",
            calls[0].why
        );
    }

    #[test]
    fn a_limit_of_calls_says_whose_history_gave_the_line_it_stands_at() {
        let kept_with = |whole_flow| {
            let mut work = Work::default();
            work.records.push_started(decide::Started {
                run: RunId(1),
                cell: "write".into(),
                at: Seq(1),
                because: Vec::new(),
                basis: BTreeMap::new(),
            });
            work.records.push_returned(Returned {
                run: RunId(1),
                at: Seq(2),
                ended: decide::Ending::CameBack,
                calls_line: Some(decide::CallsLine {
                    allowed: 5,
                    samples: 30,
                    whole_flow,
                }),
            });
            work.records.push_finished(decide::Finished {
                run: RunId(1),
                at: Seq(3),
                writes: Vec::new(),
                dealt_with: Some(Vec::new()),
                waits_for: None,
            });
            work
        };
        let wait = at("write", vec![Waited::Calls { runs: 5 }]);
        assert_eq!(
            of(&kept_with(false), &wait)[0].why,
            "The cell ran 5 times in a row dealing with nothing and asking for calls with nothing new among them, which is past its limit: the \
             line of its own 30 such rows of runs allows 5 at most."
        );
        assert_eq!(
            of(&kept_with(true), &wait)[0].why,
            "The cell ran 5 times in a row dealing with nothing and asking for calls with nothing new among them, which is past its limit: the \
             line of 30 such rows of runs of every cell of the flow allows 5 at most, the cell's own being too few."
        );
    }

    #[test]
    fn the_engines_pause_is_the_owners_with_its_reason_and_the_owners_own_is_not() {
        let mut work = Work::default();
        paused(&mut work, Pauser::Engine, Some("It spent more than it may."));
        let held = Decision::Paused { cell: "write".into() };
        let waits = of(&work, &held);
        assert_eq!(keys(&waits), [PAUSE]);
        assert_eq!(waits[0].why, "The engine paused the work. It spent more than it may.");
        assert_eq!(waits[0].ends, Ends::Resume);
        // Its round under way goes on, and the pause holds the work once it ends.
        let busy = Decision::Busy {
            cell: "write".into(),
            run: RunId(1),
        };
        assert_eq!(of(&work, &busy), Vec::<Waiting>::new());
        let mut work = Work::default();
        paused(&mut work, Pauser::Person, None);
        assert_eq!(of(&work, &held), Vec::<Waiting>::new());
    }

    // A pause an architect made over the engine's does not hide the engine's hold: the work still waits on the owner
    // for it, with its reason. A pause the owner made over it is the owner's own word on the work, which then waits on
    // that pause, as the time bar draws it. Fails where only the latest pause is read, which made the engine's hold
    // vanish from what waits on the owner under the architect's pause, or where the owner's own pause is taken for no
    // word.
    #[test]
    fn the_engines_pause_beneath_an_architects_later_pause_is_still_the_owners_and_beneath_the_owners_is_not() {
        let held = Decision::Paused { cell: "write".into() };
        let over = |by: Option<Actor>| {
            let mut work = Work::default();
            paused(&mut work, Pauser::Engine, Some("It spent more than it may."));
            work.records.push_pauses(Pause {
                paused: true,
                at: Seq(31),
                by: Pauser::Person,
                why: Some("Wait for the greeting.".to_string()),
                waits_for: Vec::new(),
                batch: None,
            });
            if let Some(by) = by {
                work.moments.push(work::Moment {
                    from: Seq(31),
                    at: work::Time(31),
                    launch: None,
                });
                work.acted.insert(Seq(31), work::Acted::by(by));
            }
            work
        };
        let architect = Actor::Architect {
            project: "trial".to_string(),
            work: 1,
            run: RunId(1),
            call: HaltId(1),
        };
        let waits = of(&over(Some(architect)), &held);
        assert_eq!(keys(&waits), [PAUSE]);
        assert_eq!(waits[0].why, "The engine paused the work. It spent more than it may.");
        assert_eq!(of(&over(Some(Actor::Owner)), &held), Vec::<Waiting>::new());
        assert_eq!(
            of(&over(None), &held),
            Vec::<Waiting>::new(),
            "a pause whose maker is not kept is the owner's"
        );
    }

    // The reason is a whole sentence of the engine's words, the cause after a colon, so that the card reads whole
    // whatever the cause begins with: a lower case word, a path or a quote.
    #[test]
    fn a_reason_with_its_cause_after_a_colon_is_said_whole_after_the_engines_own_sentence() {
        for cause in [
            "the command line's result holds no structured return",
            "/tmp/a: not found",
            "\"x\" is quoted",
        ] {
            let reason = format!("The round failed. The cause: {cause}.");
            let mut work = Work::default();
            paused(&mut work, Pauser::Engine, Some(&reason));
            let waits = of(&work, &Decision::Paused { cell: "write".into() });
            assert_eq!(waits[0].why, format!("The engine paused the work. {reason}"));
        }
    }

    #[test]
    fn a_pause_written_in_a_batch_is_no_wait_of_the_works_own_whoever_pressed_it() {
        // The pause of the works that were going on as the engine started is one thing, said and lifted where it stands:
        // a work it holds waits on the owner for nothing of it, so that one press over five works is one thing waiting
        // and not five (the wait of the installation, below), while the engine's pause of one work alone is its own.
        let held = Decision::Paused { cell: "write".into() };
        for pauser in [Pauser::Engine, Pauser::Person] {
            let mut work = Work::default();
            batch_paused(&mut work, pauser, "Paused together.");
            assert_eq!(of(&work, &held), Vec::<Waiting>::new(), "{pauser:?}");
        }
        let mut alone = Work::default();
        paused(&mut alone, Pauser::Engine, Some("It spent more than it may."));
        assert_eq!(keys(&of(&alone, &held)), [PAUSE]);
    }

    #[test]
    fn the_agents_command_line_that_cannot_run_is_the_owners_and_says_what_to_do() {
        let work = Work::default();
        let cannot = Shared {
            cannot_run: Some("No account is in use: choose one on the Settings view."),
        };
        let waits = of_with(&work, &going("write"), None, cannot);
        assert_eq!(keys(&waits), [AGENTS]);
        assert_eq!(
            waits[0].why,
            "The agents' command line cannot run. The cause: No account is in use: choose one on the Settings view."
        );
        let mend = "Choose an account on the Settings view, add its token again, or install the command line. The \
                    engine lets the work go on once its check finds that the command line runs.";
        assert_eq!(waits[0].ends, Ends::Outside { what: mend.to_string() });
        assert_eq!(
            keys(&of_with(&work, &at("write", vec![Waited::Slot]), None, cannot)),
            [AGENTS]
        );
        // It holds only an agent's round; any other cause of the wait every work shares the engine lifts by itself.
        assert_eq!(of_with(&work, &going("merge"), None, cannot), Vec::<Waiting>::new());
        assert_eq!(
            of_with(&work, &going("write"), None, Shared::default()),
            Vec::<Waiting>::new()
        );
    }

    #[test]
    fn a_fault_a_stall_a_slot_and_a_source_outside_the_work_are_not_the_owners() {
        let work = Work::default();
        let stalled = Decision::Stalled {
            at: "merge".into(),
            on: Vec::new(),
            by: Vec::new(),
        };
        let outside = Waited::Outside {
            source: "main".to_string(),
            run: RunId(1),
            block: "text".into(),
        };
        for decision in [
            Decision::Fault(decide::RecordFault::WithoutEnd),
            stalled,
            at("write", vec![Waited::Slot]),
            at("merge", vec![outside]),
        ] {
            assert_eq!(of(&work, &decision), Vec::<Waiting>::new(), "{decision:?}");
        }
    }
    /// The works paused in a batch, by who pressed it, the engine's earliest batch pressed at this time.
    fn together(by_owner: usize, by_engine: usize, since: Option<u64>) -> crate::PausedTogether {
        crate::PausedTogether {
            by_owner,
            by_engine,
            owner_since: None,
            engine_since: since.map(Time),
        }
    }

    #[test]
    fn the_works_the_engine_paused_together_are_one_wait_of_the_installation_which_no_work_waits_on_the_owner_for() {
        let flow = flow();
        let words = &flow.waits.owner;
        let waits = installation_waits(together(0, 93, Some(4000)), words);
        assert_eq!(
            waits,
            vec![InstallationWaiting {
                waiting: Waiting {
                    key: BATCH.to_string(),
                    why: fill(&words.held, &[("works", "93")]),
                    ends: Ends::Resume,
                },
                since: Time(4000),
            }]
        );
        assert!(words.held.contains("{works}"), "the sentence says how many still stand");
        assert!(waits[0].waiting.why.contains("93") && !waits[0].waiting.why.contains("{works}"));
        // It is one wait however many works it holds: no work waits on the owner for it (the test before this), and
        // one let on makes it say one fewer.
        let fewer = installation_waits(together(0, 92, Some(4000)), words);
        assert_eq!(fewer.len(), 1);
        assert!(fewer[0].waiting.why.contains("92"));
    }

    #[test]
    fn the_owners_own_batch_and_none_standing_are_no_wait_of_the_installation() {
        let flow = flow();
        let words = &flow.waits.owner;
        assert_eq!(installation_waits(together(7, 0, None), words), Vec::new());
        assert_eq!(installation_waits(together(0, 0, None), words), Vec::new());
    }

    #[test]
    fn the_engines_batch_stays_a_wait_while_the_owner_has_paused_more_works_in_a_batch_of_their_own() {
        let flow = flow();
        let words = &flow.waits.owner;
        let waits = installation_waits(together(1, 93, Some(4000)), words);
        assert_eq!(waits.len(), 1);
        assert_eq!(waits[0].since, Time(4000));
    }

    // What a return owes for a wait is told by how it ends and, for a question, by whether the owner reserved it. Fails
    // where a kind owes what another does: a safety stop that is asked about, a pause that cannot be left to the owner,
    // or a question the architect may answer that can be explained away.
    #[test]
    fn what_a_return_owes_for_a_wait_is_told_by_how_it_ends() {
        let reserved = ["scope".to_string()];
        let answer = |question: &str| Ends::Answer {
            question: question.to_string(),
            version: Some(1),
        };
        let owed = |ends: Ends| owed(&reserved, &ends);
        assert_eq!(owed(answer("other")), Owed::Act);
        assert_eq!(owed(answer("scope")), Owed::ActOrReason);
        let write = Ends::Write {
            block: decide::BlockId::from("verdict"),
            value: None,
        };
        assert_eq!(owed(write), Owed::ActOrReason);
        assert_eq!(owed(Ends::Resume), Owed::ActOrReason);
        assert_eq!(owed(Ends::GoOn { halt: HaltId(1) }), Owed::ActOrReason);
        assert_eq!(
            owed(Ends::LetGo {
                cell: CellId::from("write")
            }),
            Owed::ActOrReason
        );
        assert_eq!(owed(Ends::Cancel), Owed::Nothing);
        assert_eq!(
            owed(Ends::Outside {
                what: "mend it".to_string()
            }),
            Owed::Nothing
        );
    }
}
