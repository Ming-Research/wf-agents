//! The context manager (design document `data-and-context`, 12 to 20): for a round of an agent's cell, the session it
//! runs in, which versions of which data that session holds, and what is to be filled into it, as a function of the
//! flow and the work's records alone.
//!
//! What the manager calls held is what reached the session or was handed in there since it began or the program
//! lost it. A compaction leaves that history intact. It says nothing about which words the summary kept.
//! Only a round whose program put its message into the session put
//! anything into it: one that reached the model, and one whose program said it had taken the message in
//! (`work::sessions::wrote_into`). A version is held by what it is, never by its content: a new version is new, though
//! it says what an earlier one said, as a person saying the same twice, or a datum changed and changed back.
//! Everything is read as the records stood when the round began, so that a round given again is sent the same.
//!
//! The round is filled with what its cell is given and its session lacks, in the order of the message: which work it
//! is, each datum of the cell's context by the kind the cell gives it in, in the order the `context` part names (what
//! every agent cell is given, what the cell reads, what it watches), then what the cell returns, its task, and the
//! results and the reasons for sending back that the round is given. A block the cell writes is a datum of its context
//! only where its file reads or watches it; there is no list of its own blocks (decision
//! `a-cell-is-given-what-it-wrote-only-where-it-reads-it`). A datum with no version yet is left out, and so is one the
//! session holds, but for the line that says so where it is new to the cell.
//!
//! What changed in a datum given `last_and_latest` is what differs in its text, but for a datum whose versions the
//! carrier compares itself, as git compares the versions of the design tree: the carrier gives what changed from each
//! earlier version to the latest ([`Changes`]), which is sent as it is, and from the version the session holds where the
//! cell last worked from none, since such a datum stands for what was read into the session; where the session holds
//! none of it, its latest is sent whole, saying so (design document `data-and-context`, 23). Where the session lacks the
//! version the cell last worked from, as a session begun anew does, what changed from that version to the latest is
//! sent all the same, once in the session, after the latest whole where it lacks that too: a session holds what it was
//! sent as a change, as it holds a version (decision a-datum-is-given-in-a-kind-its-cell-chooses). Of such a datum the
//! carrier may also give the command for the whole change of its latest version ([`Carried::against`]), which is said
//! once in the message: with the latest whole, else with what changed, and not where what changed holds it already.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use decide::{BlockId, HaltId, InputView, Records, RunId, Seq, VersionView, Writer};
use flow::agents::{Agents, Part};
use flow::{CellSpec, Compiled, InputKind};
use work::sessions::began_at;
use work::{Actor, Ask, Back, Fill, Given, Halt, Work};

use crate::diff;
use crate::message::{
    self, By, Datum, Form, HaltHead, Main, NewVersions, Run, Sent, Situation, Span, Standing, Stands, Values, Version,
};
use crate::text::as_written;
use decide::run::Unmet;

/// Which work a round is of, and the item it is done for, by their numbers as the engine writes them (`W1`, `#1`),
/// with the item's title.
#[derive(Clone, Copy, Debug)]
pub struct For<'a> {
    pub work: &'a str,
    pub item: &'a str,
    pub title: &'a str,
}

/// What changed from an earlier version of a datum to its latest, of a datum whose versions the carrier compares
/// itself, by the datum and the earlier version.
pub type Changes = BTreeMap<(BlockId, Seq), String>;

/// Where in what a version is given in place of the records' content each cut of it put what it added to it, the marker
/// with the line breaks around it, as the byte it begins at and the byte it ends before, by the datum and the version.
pub type Added = BTreeMap<(BlockId, Seq), Vec<(usize, usize)>>;

/// What the carrier brings to an entry that neither the flow nor the work's records hold: which work the round is of;
/// what came of taking main in as the run started, where the cell takes main in and the branch did not hold it
/// already; what changed in the data whose versions the carrier compares itself; what a version is given as in place
/// of its own content; the settings the flow's words may name, with their values; and each result given otherwise than
/// the records hold it, as a result of the tool `query` is given cut ([`GivenResult`]).
#[derive(Clone, Copy, Debug)]
pub struct Carried<'a> {
    pub about: For<'a>,
    pub project_notice: Option<(u64, &'a str)>,
    pub main: Option<&'a Main>,
    /// The blocks whose versions the carrier compares itself, as git compares the design tree's and the head's: what
    /// changed in one is what the carrier says, and a session that holds none of its versions is told it has read none
    /// of it.
    pub compared: &'a BTreeSet<BlockId>,
    pub changes: &'a Changes,
    /// Of a block whose versions the carrier compares itself, the command that shows the whole change of its latest
    /// version, which a round given the datum `last_and_latest` is told once, with the latest whole or with what changed
    /// ([`message::Datum::against`]).
    pub against: &'a BTreeMap<BlockId, String>,
    /// What a version is given as in place of its own content, by the block and the version's place: the entries of
    /// the design tree a block's lines name, whole (`names_tree_entries`), as the carrier reads them; or, of a block
    /// that holds test results (`holds_test_results`), the version with what each test said cut; and, of a version new
    /// to the cell that names an item (`names_item`), the version with the item whole after it ([`with_items`]). The
    /// records keep the version as it was written.
    pub given_as: &'a Changes,
    /// Of a version given in `given_as` that is the records' own content cut, where each cut put what it added; a
    /// version given there that is not here is given in place of content the records do not hold.
    pub added: &'a Added,
    pub named: &'a flow::system::Settings,
    pub results: &'a BTreeMap<HaltId, GivenResult>,
}

/// What a round is given of the result of one call of a tool, which the carrier makes: the result as a round is given
/// it, cut at its tool's bound, and the sentence that stands in its place where the round's results together would pass
/// the bytes the words allow (`results.toml`): where its whole is, or, of a result worked out again when asked again,
/// that it may be asked for again. The records hold the result whole where its tool keeps its results.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GivenResult {
    pub full: String,
    pub left_out: String,
}

/// What a round is sent as its cell is entered, and what that fills into its session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entered {
    /// The situation the entry is in.
    pub situation: Situation,
    /// What fills the places of its message.
    pub run: Run,
    /// The message, part by part.
    pub sent: Vec<Sent>,
    /// The message as one text.
    pub text: String,
    /// What the message fills into the session, in the order it does.
    pub fills: Vec<Fill>,
}

/// What the round of this number of the run is sent, in the session it runs in as that session stood when the round
/// began, or, `anew`, in a fresh session, including a replacement for one the program lost during the round.
pub fn enter(
    flow: &Compiled,
    words: &Agents,
    work: &Work,
    run: RunId,
    number: usize,
    carried: &Carried<'_>,
    anew: bool,
) -> Result<Entered, String> {
    entered(flow, words, work, run, number, carried, anew, true)
}

/// The situation the round is in as it is entered, as [`enter`] has it, with no message made: what is sent, its text and
/// what it fills are left empty. For whoever asks only what situation an entry is in, and enters many.
pub fn situation_of(
    flow: &Compiled,
    words: &Agents,
    work: &Work,
    run: RunId,
    number: usize,
    carried: &Carried<'_>,
    anew: bool,
) -> Result<Entered, String> {
    entered(flow, words, work, run, number, carried, anew, false)
}

#[allow(clippy::too_many_arguments)]
fn entered(
    flow: &Compiled,
    words: &Agents,
    work: &Work,
    run: RunId,
    number: usize,
    carried: &Carried<'_>,
    anew: bool,
    message: bool,
) -> Result<Entered, String> {
    let about = carried.about;
    let started = (work.records.started_of(run)).ok_or_else(|| format!("the work has no run {}", run.0))?;
    let cell = (flow.cells.iter())
        .find(|c| c.id == started.cell)
        .ok_or_else(|| format!("the flow has no cell {}", started.cell))?;
    let line = (cell.line.as_deref()).ok_or_else(|| format!("the cell {} names no line", cell.id))?;
    // default: a round not yet recorded begins at the next place, as the doc of `start` says.
    let began = began_at(work, run, number).unwrap_or_else(|| work.tick());
    // The records are read as they stood when the round began: what is read of them below reads nothing at that place
    // or after it.
    let records = &work.records;
    let held = match anew {
        true => Held::default(),
        false => held(flow, work, line, run, began),
    };
    // The versions the round's own return would write over, which it is given where its session lacks them.
    let over: Vec<(BlockId, Seq)> = match work.given.get(&(run, number)) {
        Some(Given::SentBack(unmet)) => (unmet.iter())
            .filter_map(|u| match u {
                Unmet::WrittenOver { block, version } => Some((block.clone(), *version)),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    };
    // What the walk reads of the records as the round began, once for the entry: of the cell, and of each block it is
    // given or may write, the versions an entry of the round reads, which is what a round is told of.
    let seen = seen_at(flow, records, cell, &over, began);
    // The versions as the walk reads them by the flow, so that a point the owner ruled on is new to no cell here as
    // there (design document `data-and-context`, 39), which is what `decide::ruled_versions` gives.
    let versions = &seen.blocks;
    let own = |v: &VersionView| matches!(v.by, Writer::Run(r) if of_cell(records, r, cell));
    // A version is told by its number among the versions of its datum (decision
    // a-version-is-numbered-within-its-datum).
    let number_of = |block: &BlockId, at: Seq| numbered(records, block, at);
    let mut situation = Situation {
        after_hand_in: !held.taken.is_empty(),
        ..Situation::default()
    };
    let taken = (held.taken.iter())
        .map(|(block, at)| -> Result<(BlockId, u64), String> { Ok((block.clone(), number_of(block, *at)?)) })
        .collect::<Result<_, String>>()?;
    let mut values = Run {
        taken,
        work: about.work.to_string(),
        item: about.item.to_string(),
        item_title: about.title.to_string(),
        main: carried.main.cloned(),
        named: carried.named.clone(),
        ..Run::default()
    };
    situation.main = values.main.as_ref().map(|m| m.key().to_string());
    // What each datum fills, by its name.
    let mut filling: BTreeMap<&BlockId, Vec<Fill>> = BTreeMap::new();
    let data = message::given(words, cell);
    // The blocks that run the cell, as the walk reads them: the version each was consumed at and those new to it.
    let inputs: Vec<&InputView> = seen.runs_on.iter().collect();
    // Of a block the cell takes as a queue, the version its run was told of, as the walk started it
    // ([`decide::Cell::told_at_most`]): what the round is given of it, what it is told is new of it and what dealing with
    // it consumes end there. None of any other block.
    let queued = |block: &BlockId| {
        let queues = (flow.flow.place(&cell.id)).is_some_and(|p| flow.flow.cells()[p].told_at_most.contains_key(block));
        queues.then(|| records.told(started, block, Some(began)))
    };
    for given in &data {
        let block = &given.block;
        // default: a datum with no versions is told as unwritten just below.
        let all = versions.get(block).map_or(&[][..], Vec::as_slice);
        let Some(latest) = all.last() else {
            situation.data.insert(block.to_string(), Stands::Unwritten);
            continue;
        };
        let version = |v: &VersionView| -> Result<Version, String> {
            let given_content = given_as(work, carried, block, v.at)?;
            // An answered question of the engine's is given without its file differences.
            let without = match given.kind {
                InputKind::OpenAndAnswered => {
                    shortened(records, v.at, Some(began), &given_content, &words.given.diff_left_out)
                }
                _ => None,
            };
            let (content, standing) = match without {
                Some((content, added)) => {
                    let stored = given_content.trim_end_matches('\n').len();
                    (content, Standing::Shortened { stored, added })
                }
                None => (given_content.into_owned(), standing(work, carried, block, v.at)?),
            };
            Ok(Version {
                number: number_of(block, v.at)?,
                place: v.at.0,
                value: v.value.clone(),
                content: shown(flow, work, block, v.at, &content, Some(started.at))?,
                standing,
                by: by(flow, work, block, v),
                replied: replied(flow, work, block, v.at),
            })
        };
        let last = last_worked_from(flow, records, cell, block, &seen.runs_on, began);
        // Read only of a block the cell takes as a queue: the compiler makes each block a cell is given as the entries new
        // to it one, so a datum of that kind is always given as far as its run was told of it.
        let told = queued(block).flatten();
        // Of a kind that gives some of the datum's versions one after another, those it gives; the latest of them
        // stands for the datum's latest in the line that says the session holds it. Where it gives none, nothing of the
        // datum is sent.
        let picked = picks(records, given.kind, all, last, told, began);
        let latest = match picked.as_deref() {
            None => latest,
            Some([.., top]) => *top,
            Some([]) => {
                situation.data.insert(block.to_string(), Stands::NonePicked);
                continue;
            }
        };
        let holds = |at: Seq| held.versions.get(block).is_some_and(|h| h.contains(&at));
        let new = all
            .iter()
            .any(|v| Some(v.at) > last && v.meaning == Some(v.at) && !own(v) && !v.ruled);
        let mut datum = Datum {
            latest: version(latest)?,
            last: last.map(|at| number_of(block, at)).transpose()?,
            ..Datum::default()
        };
        // Of a kind that gives the entries new to the cell up to a bound, how many of them are later than the one its run
        // was told of: they are not given, and come in a later run.
        if let InputKind::NewEntries(_) = given.kind {
            let of = inputs.iter().find(|i| &i.block == block);
            // default: a datum given as the entries new to the cell runs it, so the walk reads it; one it did not read
            // would have nothing new to it later than the one told.
            datum.later = of.map_or(0, |i| i.new_versions.iter().filter(|at| Some(**at) > told).count());
        }
        let whole = |at: Seq| {
            vec![Fill::Whole {
                block: block.clone(),
                version: at,
            }]
        };
        // Whether the session holds no version of the datum: every version it holds is one written before the round
        // began, and so one the datum had then.
        let holds_none = held.versions.get(block).is_none_or(BTreeSet::is_empty);
        let compared = carried.compared.contains(block);
        // The version the cell last worked from, earlier than the latest, where the session holds neither it nor what
        // changed from it to the latest: what changed since it is sent, once in a session, so that the cell sees what
        // it is to look at again however its session began.
        let lacked = last.filter(|l| {
            given.kind == InputKind::LastAndLatest
                && *l < latest.at
                && !holds(*l)
                && !held.changes.contains(&(block.clone(), *l, latest.at))
        });
        let change = |at: Seq| Fill::Change {
            block: block.clone(),
            version: latest.at,
            since: at,
        };
        // Of the versions a kind gives one after another, each the session lacks is sent whole.
        let lacks: Vec<&VersionView> = (picked.iter().flatten()).copied().filter(|v| !holds(v.at)).collect();
        // A latest version the session holds is never sent again, though the session lacks the version the cell last
        // worked from: what changed since that one is sent in its place, where it is no longer than the latest.
        let (stands, fills) = if let (Some(picked), false) = (&picked, lacks.is_empty()) {
            datum.versions = lacks.iter().map(|v| version(v)).collect::<Result<_, String>>()?;
            let fills = lacks.iter().flat_map(|v| whole(v.at)).collect();
            let stands = if holds(picked[0].at) {
                Stands::HoldsLast
            } else {
                Stands::Lacks
            };
            (stands, fills)
        } else if holds(latest.at) {
            // A datum the cell never worked from is new to it whole, the line that it is held naming its version.
            match last {
                None => (Stands::HoldsNew, Vec::new()),
                Some(_) if new => match lacked {
                    Some(since) => match changed(work, carried, block, compared, since, &datum.latest.content)? {
                        Some(diff) => {
                            datum.diff = Some(diff);
                            (Stands::HoldsLatestLacksLast, vec![change(since)])
                        }
                        None => (Stands::HoldsLatest, Vec::new()),
                    },
                    None => (Stands::HoldsLatest, Vec::new()),
                },
                Some(_) => (Stands::Holds, Vec::new()),
            }
        } else {
            let held_before = || (held.versions.get(block)).and_then(|h| h.range(..latest.at).next_back().copied());
            let since = match last.filter(|l| holds(*l) && *l < latest.at) {
                None if compared => held_before(),
                since => since,
            };
            let from = match (given.kind, since) {
                (InputKind::LastAndLatest, Some(since)) => {
                    changed(work, carried, block, compared, since, &datum.latest.content)?.map(|c| (since, c))
                }
                _ => None,
            };
            match from {
                Some((since, diff)) => {
                    // The change is told from the version it is from.
                    (datum.last, datum.diff) = (Some(number_of(block, since)?), Some(diff));
                    (Stands::HoldsLast, vec![change(since)])
                }
                // Where the change is not sent, the latest is sent whole, as where the session lacks what the cell
                // last worked from; of a datum the carrier compares, saying so where the session holds none of it,
                // and then what the carrier says changed since the version the cell last worked from, where it lacks
                // that too.
                None if given.kind == InputKind::LastAndLatest && compared && holds_none => {
                    let diff = match lacked {
                        Some(since) => changed(work, carried, block, compared, since, &datum.latest.content)?,
                        None => None,
                    };
                    match lacked.zip(diff) {
                        Some((since, diff)) => {
                            (datum.lacks_last, datum.diff) = (true, Some(diff));
                            let mut fills = whole(latest.at);
                            fills.push(change(since));
                            (Stands::LacksComparedAndLast, fills)
                        }
                        None => (Stands::LacksCompared, whole(latest.at)),
                    }
                }
                // Where the session lacks the version the cell last worked from, the latest whole says which that was,
                // and what changed since it follows where it is no longer than the latest.
                None if given.kind == InputKind::LastAndLatest => match lacked {
                    Some(since) => {
                        datum.lacks_last = true;
                        match changed(work, carried, block, compared, since, &datum.latest.content)? {
                            Some(diff) => {
                                datum.diff = Some(diff);
                                let mut fills = whole(latest.at);
                                fills.push(change(since));
                                (Stands::LacksLast, fills)
                            }
                            None => (Stands::Lacks, whole(latest.at)),
                        }
                    }
                    None => (Stands::Lacks, whole(latest.at)),
                },
                None if since.is_some() => (Stands::HoldsLast, whole(latest.at)),
                None => (Stands::Lacks, whole(latest.at)),
            }
        };
        // The command for the whole change is sent with a latest version the session lacks, whole or as what changed
        // since a version, but not where what changed already holds it, as where the two cannot be compared.
        let sends_latest = matches!(
            stands,
            Stands::Lacks
                | Stands::LacksLast
                | Stands::HoldsLast
                | Stands::LacksCompared
                | Stands::LacksComparedAndLast
        );
        datum.against = (carried.against.get(block))
            .filter(|command| {
                sends_latest
                    && given.kind == InputKind::LastAndLatest
                    && !datum
                        .diff
                        .as_deref()
                        .is_some_and(|diff| diff.contains(command.as_str()))
            })
            .cloned();
        situation.data.insert(block.to_string(), stands);
        values.data.insert(block.clone(), datum);
        filling.insert(block, fills);
    }
    // What the cell watches that is new to it this entry: each datum, or group of which a block, ran the round, with
    // the version the cell last worked from and each version new to it that changed its meaning, of each block that
    // ran the round, as the walk reads them (design document `data-and-context`, 10 and 11). Whether the cell still
    // waits as the round begins, which decides what it is told of the rules of its return.
    let told = decide::told_before(&flow.flow, records, run, began);
    situation.waits = told.as_ref().is_some_and(|t| t.waits);
    situation.by_messages = told.as_ref().is_some_and(decide::run::Told::by_messages);
    // default: a run with no `told` was refused as not started before this.
    let ran_by = told.map(|t| t.ran_by).unwrap_or_default();
    for watched in cell.ran(&ran_by) {
        // Of a group, each block of it that ran the round, told by its own numbers: those a heading gives it and the
        // tool `version` takes.
        let mut members = Vec::new();
        for block in decide::flow::ran(&watched.blocks, &ran_by) {
            let of = (inputs.iter()).filter(|i| &i.block == block);
            let last = of.clone().filter_map(|i| i.worked).max();
            // Of a block the cell takes as a queue, only the versions its run was told of: the later ones are not given,
            // and stay new to the cell.
            let mut changed: Vec<Seq> = of
                .flat_map(|i| {
                    let told = queued(&i.block);
                    (i.new_versions.iter().copied()).filter(move |at| told.is_none_or(|told| Some(*at) <= told))
                })
                .collect();
            changed.sort();
            changed.dedup();
            let span = match (changed.first(), changed.last()) {
                (Some(first), Some(to)) => Some(Span {
                    first: number_of(block, *first)?,
                    to: number_of(block, *to)?,
                    count: changed.len(),
                }),
                _ => None,
            };
            let new = NewVersions {
                last: last.map(|at| number_of(block, at)).transpose()?,
                changed: span,
            };
            members.push((block.clone(), new));
        }
        values.new.insert(watched.name.clone(), members);
        situation.new.push(watched.name.clone());
    }
    // The results the run's rounds are given, and why what its earlier rounds returned was sent back, that the session
    // lacks; the round's own reasons are always sent.
    let results: Vec<HaltId> = (given_results(work, run, number).into_iter())
        .filter(|call| !held.results.contains(call))
        .collect();
    let mut sent_back: Vec<usize> = Vec::new();
    // Each version given as written over, by its block and place.
    let mut over: Vec<(BlockId, Seq)> = Vec::new();
    for k in 1..=number {
        let given = if k == number {
            work.given.get(&(run, k))
        } else {
            // A round that failed is given again by the next, which tells what it was given.
            let failed = matches!(work.back.get(&(run, k)).map(|b| &**b), Some(Back::Failed { .. }));
            work.given.get(&(run, k)).filter(|_| !failed)
        };
        match given {
            Some(Given::SentBack(unmet)) if k == number || !held.sent_back.contains(&k) => {
                sent_back.push(k);
                let round = (k < number).then_some(k);
                values.sent_back.push((round, unmet.clone()));
                // What a return that asked for calls or could not be read holds itself stands for nothing of what the next
                // gives: the next gives it whole. What stood before it is carried on ([`decide::run::carried`]).
                if k == number {
                    situation.whole = gives_whole(work, run, number);
                    situation.completes = !situation.whole;
                }
                for u in unmet {
                    if let Unmet::WrittenOver { block, version } = u {
                        values
                            .numbers
                            .insert((block.clone(), *version), number_of(block, *version)?);
                    }
                }
                // The version the round's own return would have written over, of a block the cell is not given, is
                // given with it where the session lacks it, so that the agent sees what it is to write over; but where
                // the context gives it already, as the latest of what the cell writes.
                for u in unmet.iter().filter(|_| k == number) {
                    let Unmet::WrittenOver { block, version } = u else {
                        continue;
                    };
                    let whole = Fill::Whole {
                        block: block.clone(),
                        version: *version,
                    };
                    let in_context = filling.get(block).is_some_and(|f| f.contains(&whole));
                    let given = in_context || cell.given.iter().any(|g| &g.block == block);
                    let held = held.versions.get(block).is_some_and(|h| h.contains(version));
                    let of = versions.get(block).and_then(|vs| vs.iter().find(|v| v.at == *version));
                    if let (false, false, Some(v)) = (given, held, of) {
                        let written = Version {
                            number: number_of(block, v.at)?,
                            place: v.at.0,
                            value: v.value.clone(),
                            content: shown(
                                flow,
                                work,
                                block,
                                v.at,
                                &given_as(work, carried, block, v.at)?,
                                Some(started.at),
                            )?,
                            standing: standing(work, carried, block, v.at)?,
                            by: by(flow, work, block, v),
                            replied: replied(flow, work, block, v.at),
                        };
                        values.written_over.push((block.clone(), written));
                        over.push((block.clone(), v.at));
                    }
                }
            }
            _ => {}
        }
    }
    values.results = results_within(work, &results, carried.results, &words.results)?;
    situation.results = values.results.iter().map(|r| r.halt.key().to_string()).collect();
    situation.sent_back = !sent_back.is_empty();
    // The parts the session keeps that it holds, by their text as the round fills them.
    for (part, text) in message::kept(flow, words, cell, Values::Run(&values)) {
        let now = Fill::part(&part, &text);
        if held.parts.iter().any(|held| held.same_part(&now)) {
            situation.holds.push(part);
        }
    }
    if message
        && let Some((id, block)) = cell.project_notice(flow)
        && !engine::replies_only(flow, work, run)
    {
        let revision = carried.project_notice.map(|(revision, _)| revision);
        let notice = match carried.project_notice {
            Some((revision, body)) if held.notice != Some(revision) => {
                let heading = block.writes.must("active").replace("{revision}", &revision.to_string());
                Some(format!("{heading}\n\n{}", crate::text::fenced(body)))
            }
            None if held.notice.is_some() => Some(block.writes.must("inactive").to_string()),
            _ => None,
        };
        if let Some(notice) = notice {
            let chars = notice.chars().count() as u64;
            values.project_notice = Some((id.clone(), notice));
            filling.insert(id, vec![Fill::ProjectNotice { revision, chars }]);
        }
    }
    let sent = match message {
        true => message::message(flow, words, cell, &situation, Values::Run(&values)),
        false => Vec::new(),
    };
    let mut fills = Vec::new();
    for s in &sent {
        match s.part.as_str() {
            name if name == Part::Context.name() => {
                let filled = s.block.as_ref().and_then(|b| filling.get(&BlockId::from(b.as_str())));
                fills.extend(filled.into_iter().flatten().cloned());
            }
            name if name == Part::Results.name() => fills.push(Fill::Results(results.clone())),
            name if name == Part::SentBack.name() => {
                fills.extend(sent_back.iter().map(|round| Fill::SentBack { round: *round }));
                fills.extend(over.iter().map(|(block, at)| Fill::Whole {
                    block: block.clone(),
                    version: *at,
                }));
            }
            name if s.form == Form::Text && kept_part(words, name) => {
                fills.push(Fill::part(name, &as_written(&s.pieces)));
            }
            _ => {}
        }
    }
    Ok(Entered {
        text: if message { message::text(&sent) } else { String::new() },
        situation,
        run: values,
        sent,
        fills,
    })
}

/// The version of the block written at this place, as the tool `version` gives it ([`message::whole_version`]): its
/// number among the block's versions, its value, who wrote it as a round is told it, and its content as the records
/// hold it; why not, where the work has no such version or keeps no content of it.
pub fn given_version(flow: &Compiled, words: &Agents, work: &Work, block: &BlockId, at: Seq) -> Result<String, String> {
    Ok(message::whole_version(
        flow,
        words,
        block,
        &version_of(flow, work, block, at)?,
    ))
}

/// The version of the block written at this place, as a round is told of it; why not, where the work has no such version
/// or keeps no content of it.
pub fn version_of(flow: &Compiled, work: &Work, block: &BlockId, at: Seq) -> Result<Version, String> {
    let records = &work.records;
    let of = decide::version_view(records, block, at).ok_or_else(|| {
        format!(
            "the work has no version of {} written at place {}",
            block.as_str(),
            at.0
        )
    })?;
    Ok(Version {
        number: numbered(records, block, at)?,
        place: at.0,
        value: of.value.clone(),
        content: shown(flow, work, block, at, &content(work, block, at)?, None)?,
        standing: Standing::Own,
        by: by(flow, work, block, &of),
        replied: replied(flow, work, block, at),
    })
}

/// Who wrote the version of the block written at this place, in the words a heading says it in,
/// for what is put into a round outside a message's headings: nothing where nobody is told, as of a line's input, whose
/// entry names its sender.
pub fn written_by(flow: &Compiled, words: &Agents, work: &Work, block: &BlockId, at: Seq) -> String {
    // default: what is put into a round is a version the records hold; where they hold none, no writer is known to say.
    decide::version_view(&work.records, block, at).map_or_else(String::new, |of| {
        message::WholeWords::of(&words.given).by(&by(flow, work, block, &of))
    })
}

/// The calls whose results the rounds of the run up to the one of this number are given, in the order they are given,
/// each once: those each round was given, but a round that failed, which the next gives again; and those of the round
/// itself. The round is sent those its session lacks ([`enter`]), and a fork of it may read the files of those cut.
pub fn given_results(work: &Work, run: RunId, number: usize) -> Vec<HaltId> {
    let inputs = (work.given.range((run, 0)..=(run, number))).filter_map(|(key, given)| {
        // A failed earlier round is given again by the next round, which has its own record.
        (matches!(given, Given::Results(_))
            && key.1 != 0
            && (key.1 == number || !matches!(work.back.get(key).map(|b| &**b), Some(Back::Failed { .. }))))
        .then_some(given)
    });
    given_result_calls(inputs)
}

/// The call IDs in the selected round inputs, in first-seen order and each once.
pub fn given_result_calls<'a>(inputs: impl Iterator<Item = &'a Given>) -> Vec<HaltId> {
    let mut seen = BTreeSet::new();
    inputs
        .filter_map(|given| match given {
            Given::Results(calls) => Some(calls),
            _ => None,
        })
        .flatten()
        .copied()
        .filter(|call| seen.insert(*call))
        .collect()
}

/// What the carrier works out for the round of this number of the run before it is entered ([`Carried`]), so that it
/// works out nothing that neither entry reads, the one going on in the session nor the one anew.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Needs {
    /// The calls whose results the run's rounds are given, of which each entry is sent those its session lacks: what
    /// the carrier gives as each result ([`Carried::results`]).
    pub calls: Vec<HaltId>,
    /// Of each datum the carrier compares itself that the cell is given its latest and its last version of, each
    /// version earlier than the latest that what changed may be told from: the one the cell last worked from, and the
    /// latest one before the latest that the session holds. What changed from each to the latest is what the carrier
    /// says ([`Carried::changes`]).
    pub since: BTreeSet<(BlockId, Seq)>,
    /// Of each block of test results the cell is given (`holds_test_results`), each version a round of it may be given
    /// whole or compared from: those the kind it is given in picks, the latest, and the one the cell last worked from.
    /// What the carrier gives as each, cut, is what [`Carried::given_as`] holds of them.
    pub versions: BTreeSet<(BlockId, Seq)>,
}

/// What the carrier works out for the round of this number of the run before it is entered ([`Needs`]), read as the
/// records stood when the round began, as [`enter`] reads them: the calls the run's rounds are given; and, where the
/// cell is given a datum the carrier compares itself (`compared`) or a block of test results, what [`enter`] reads of
/// each such datum, found as it finds it. The versions of the cell's data are read only where it is given such a datum.
/// None of the second part where the work has no such run.
pub fn needs(flow: &Compiled, work: &Work, run: RunId, number: usize, compared: &BTreeSet<BlockId>) -> Needs {
    let mut needs = Needs {
        calls: given_results(work, run, number),
        ..Needs::default()
    };
    let records = &work.records;
    let Some(started) = records.started_of(run) else {
        return needs;
    };
    let Some(cell) = flow.cells.iter().find(|c| c.id == started.cell) else {
        return needs;
    };
    let tests = |block: &BlockId| flow.blocks.get(block).is_some_and(|b| b.holds_test_results);
    let read: Vec<&flow::Given> = (cell.given.iter())
        .filter(|given| compared.contains(&given.block) || tests(&given.block))
        .collect();
    if read.is_empty() {
        return needs;
    }
    // default: a round not yet recorded begins at the next place, as the doc of `start` says.
    let began = began_at(work, run, number).unwrap_or_else(|| work.tick());
    let seen = seen_at(flow, records, cell, &[], began);
    // What the session holds, read only of a cell given a datum the carrier compares: what changed in one is told from
    // the latest version before the latest that the session holds, where it does not hold the one the cell last worked
    // from. A round anew holds nothing.
    let held = match cell.line.as_deref() {
        Some(line) if read.iter().any(|given| compared.contains(&given.block)) => held(flow, work, line, run, began),
        _ => Held::default(),
    };
    for given in read {
        let block = &given.block;
        // default: a datum with no versions is given none.
        let all = seen.blocks.get(block).map_or(&[][..], Vec::as_slice);
        let Some(last_of_all) = all.last() else {
            continue;
        };
        let last = last_worked_from(flow, records, cell, block, &seen.runs_on, began);
        // As the round is given it ([`entered`]): of a queue, as far as its run was told of it.
        let told = records.told(started, block, Some(began));
        let picked = picks(records, given.kind, all, last, told, began);
        let latest = match picked.as_deref() {
            None => last_of_all,
            Some([.., top]) => *top,
            Some([]) => continue,
        };
        // What changed since the version the cell last worked from is told of a datum given its last and its latest.
        let since = last.filter(|at| given.kind == InputKind::LastAndLatest && *at < latest.at);
        if compared.contains(block) && given.kind == InputKind::LastAndLatest {
            let held_before = (held.versions.get(block)).and_then(|h| h.range(..latest.at).next_back().copied());
            needs
                .since
                .extend(since.into_iter().chain(held_before).map(|at| (block.clone(), at)));
        }
        if tests(block) {
            let versions = (picked.iter().flatten().map(|v| v.at)).chain([latest.at]).chain(since);
            needs.versions.extend(versions.map(|at| (block.clone(), at)));
        }
    }
    needs
}

/// The item each version names, as the version writes it (`#721`), of the versions the round of this number of the run
/// is given that are new to its cell, of each datum whose versions each name an item (`names_item`): the versions the
/// kind the cell gives the datum in picks, later than the one the cell last worked from, written by no run of the cell,
/// as a round is told what is new to it. A round is given each such item whole after the version, as the item stands
/// when the round is handed out ([`with_items`]); an item several of them name is given once, after the latest, which
/// comes after what each before it said. A version whose words name no item, as one its file no longer has the words
/// of, names none. Read as the records stood when the round began, as [`enter`] reads them; none where the work has no
/// such run, or its cell is given no such datum.
pub fn named_items(flow: &Compiled, work: &Work, run: RunId, number: usize) -> BTreeMap<(BlockId, Seq), String> {
    latest_named_items(&named_item_entries(flow, work, run, number))
}

/// Each new entry that names an item, with its own reference kept even when another entry names that item.
pub fn named_item_entries(flow: &Compiled, work: &Work, run: RunId, number: usize) -> BTreeMap<(BlockId, Seq), String> {
    let started = work.records.started_of(run);
    let Some(cell) = started.and_then(|s| flow.cells.iter().find(|c| c.id == s.cell)) else {
        return BTreeMap::new();
    };
    let naming = |given: &&flow::Given| flow.blocks.get(&given.block).is_some_and(|b| b.names_item);
    let given: Vec<&flow::Given> = cell.given.iter().filter(naming).collect();
    if given.is_empty() {
        return BTreeMap::new();
    }
    // default: a round not yet recorded begins at the next place, as the doc of `start` says.
    let began = began_at(work, run, number).unwrap_or_else(|| work.tick());
    // Read as the records stood when the round began, as [`entered`] reads them.
    let records = &work.records;
    let seen = seen_at(flow, records, cell, &[], began);
    let own = |v: &VersionView| matches!(v.by, Writer::Run(r) if of_cell(records, r, cell));
    let mut entries = BTreeMap::new();
    for given in given {
        let block = &given.block;
        // default: a datum with no versions names nothing.
        let all = seen.blocks.get(block).map_or(&[][..], Vec::as_slice);
        let last = last_worked_from(flow, records, cell, block, &seen.runs_on, began);
        // As the round is given it ([`entered`]): of a queue, as far as its run was told of it.
        let told = started.and_then(|s| records.told(s, block, Some(began)));
        let picked = picks(records, given.kind, all, last, told, began);
        // default: a kind that gives the latest alone, or what changed in it, gives the latest version.
        let picked = picked.unwrap_or_else(|| all.last().into_iter().collect());
        let new = picked
            .into_iter()
            .filter(|&v| Some(v.at) > last && v.meaning == Some(v.at) && !own(v) && !v.ruled);
        for v in new {
            // default: an entry that cannot be read names no item, and the round is refused as it is given that
            // version.
            let named = (work.content(block, v.at).ok().flatten())
                .and_then(|content| flow.blocks.get(block)?.item_named(&content).map(str::to_owned));
            if let Some(item) = named {
                entries.insert((block.clone(), v.at), item);
            }
        }
    }
    entries
}

/// The latest of the given entries that name each item, by the block and place of that entry.
pub fn latest_named_items(entries: &BTreeMap<(BlockId, Seq), String>) -> BTreeMap<(BlockId, Seq), String> {
    let mut latest: BTreeMap<&str, &(BlockId, Seq)> = BTreeMap::new();
    for (version, item) in entries {
        if latest.get(item.as_str()).is_none_or(|previous| previous.1 < version.1) {
            latest.insert(item, version);
        }
    }
    (latest.into_iter())
        .map(|(item, version)| (version.clone(), item.to_string()))
        .collect()
}

/// Puts after what each version is given as the item it names whole, as [`named_items`] says which, a blank line
/// between: after what the carrier gives in place of the version's own content where it gives something
/// ([`Carried::given_as`]), and else after its own content. The records keep the version as it was written. A version
/// the work keeps no content of is left as it is: a round is not given one.
pub fn with_items(work: &Work, given_as: &mut Changes, items: &BTreeMap<(BlockId, Seq), String>) {
    for (version, item) in items {
        // default: a version that cannot be read is left as it is, and the round is refused as it is given it.
        let kept = work.content(&version.0, version.1).ok().flatten();
        let Some(given) = (given_as.get(version).map(String::as_str)).or(kept.as_deref()) else {
            continue;
        };
        let with = format!("{}\n\n{}", given.trim_end_matches('\n'), item.trim_end_matches('\n'));
        given_as.insert(version.clone(), with);
    }
}

/// The versions of a datum that a kind giving some of them one after another gives, in order: of `all`, every one; of
/// `latest_entries`, the latest so many, or every one where there are fewer; of `new_entries`, those later than the
/// version the cell last worked from up to the one its run was told of, `told`, which the walk started the run from as
/// the last of the earliest so many new ones ([`decide::Cell::told_at_most`]), none where it was told of none; of
/// `open_and_newly_answered`, those [`open_and_newly_answered`] gives; of `open_and_answered`, those
/// [`decide::questions::open_and_answered`] names. None of a kind that gives the latest or what
/// changed in it.
fn picks<'v>(
    records: &Records,
    kind: InputKind,
    all: &'v [VersionView],
    last: Option<Seq>,
    told: Option<Seq>,
    began: Seq,
) -> Option<Vec<&'v VersionView>> {
    match kind {
        InputKind::Latest | InputKind::LastAndLatest => None,
        InputKind::All => Some(all.iter().collect()),
        InputKind::LatestEntries(count) => {
            let from = all.len().saturating_sub(count.get() as usize);
            Some(all[from..].iter().collect())
        }
        InputKind::NewEntries(_) => Some(all.iter().filter(|v| Some(v.at) > last && Some(v.at) <= told).collect()),
        InputKind::OpenAndNewlyAnswered => Some(open_and_newly_answered(records, all, last, began)),
        InputKind::OpenAndAnswered => {
            // The version of the datum an entry of the records wrote is the one at the place right after it.
            let entries = decide::questions::open_and_answered(records, began);
            let of_entry = |v: &&VersionView| v.at.0.checked_sub(1).is_some_and(|at| entries.contains(&Seq(at)));
            Some(all.iter().filter(of_entry).collect())
        }
    }
}

/// The content of a version of a cell's questions without its file differences, and where in it the words `left_out`
/// stand for each, as the byte they begin at and the byte they end before: of a version the engine asked and that was
/// answered before the place `before`, or by now where none is given. A file difference is each block from a line that
/// opens a `diff` fence to the next line that closes one, as the engine writes it (`[protected] file` of
/// `agents/asks.toml`); no line of a difference closes it, each beginning with its mark. None of any other version, or
/// of one that holds no such block.
pub fn shortened(
    records: &Records,
    at: Seq,
    before: Option<Seq>,
    content: &str,
    left_out: &str,
) -> Option<(String, Vec<(usize, usize)>)> {
    // The version of a question is written at the place right after its entry.
    let entry = Seq(at.0.checked_sub(1)?);
    if !decide::questions::engine_asked_and_answered(records, entry, before) {
        return None;
    }
    let mut out = String::with_capacity(content.len());
    let mut added = Vec::new();
    let mut rest = content;
    while let Some(open) = line_of(rest, "```diff") {
        let body = &rest[open + "```diff".len()..];
        let Some(close) = line_of(body, "```") else {
            break;
        };
        out.push_str(&rest[..open]);
        added.push((out.len(), out.len() + left_out.len()));
        out.push_str(left_out);
        rest = &body[close + "```".len()..];
    }
    out.push_str(rest);
    (!added.is_empty()).then_some((out, added))
}

/// Where the first line of `text` that is exactly `line` begins.
fn line_of(text: &str, line: &str) -> Option<usize> {
    let mut at = 0;
    for each in text.split_inclusive('\n') {
        if each.trim_end_matches('\n') == line {
            return Some(at);
        }
        at += each.len();
    }
    None
}

/// Of a cell's questions, the versions given as `open_and_newly_answered`, in order: of each question that stands with
/// no answer to its latest version, that version; of each whose latest version was answered in a version later than
/// the one the cell last worked from, its latest version and that answer. A question withdrawn, one answered in a
/// version the cell has worked from, and one whose latest version is in another cell's questions give none. The
/// version of the datum an entry of the records wrote, a question asked, asked anew or withdrawn, or an answer, is the
/// one at the place right after it, written in the same act ([`decide::questions`]). The questions are read as they
/// stood before the place the round began at.
fn open_and_newly_answered<'v>(
    records: &Records,
    all: &'v [VersionView],
    last: Option<Seq>,
    began: Seq,
) -> Vec<&'v VersionView> {
    let written = |entry: Seq| all.iter().find(|v| v.at == Seq(entry.0 + 1));
    let mut given: Vec<&VersionView> = Vec::new();
    // Of the questions as they stood before the round began, those open then and those answered since the version the
    // cell last worked from: no other gives a version ([`decide::questions::open_or_answered_since`]).
    for standing in decide::questions::open_or_answered_since(records, began, last).values() {
        let asked = written(standing.latest.at).filter(|_| standing.stands());
        let answered = standing.answer.map(|answer| written(answer.at));
        match (asked, answered) {
            (Some(asked), None) => given.push(asked),
            (Some(asked), Some(Some(answer))) if Some(answer.at) > last => given.extend([asked, answer]),
            _ => {}
        }
    }
    given.sort_by_key(|v| v.at);
    given
}

/// What changed in a datum from its version at `since` to its latest, as a round is sent it: of a datum whose versions
/// the carrier compares itself, what the carrier says, as it is, however long; of another, what differs in the text the
/// two are given as, where that is no longer than the latest. None where neither is.
fn changed(
    work: &Work,
    carried: &Carried<'_>,
    block: &BlockId,
    compared: bool,
    since: Seq,
    latest: &str,
) -> Result<Option<String>, String> {
    Ok(match compared {
        true => carried.changes.get(&(block.clone(), since)).cloned(),
        false => diff::diff(&given_as(work, carried, block, since)?, latest).filter(|d| d.len() <= latest.len()),
    })
}

/// The number of the block's version written at this place, by which a round is told it: its place among the
/// block's versions, counted from one ([`Records::number`]).
fn numbered(records: &Records, block: &BlockId, at: Seq) -> Result<u64, String> {
    (records.number(block, at)).ok_or_else(|| format!("the work has no version of {block} written at place {}", at.0))
}

/// Whether the return sent back for the round of this number holds nothing the next completes: it asked for calls, or
/// it could not be read. It is the latest round before this one that came back or failed unreadable, a round that failed
/// in some other way returning nothing. The run's fold reads such a return so ([`decide::run::carried`]), and the round
/// is told to give it whole.
fn gives_whole(work: &Work, run: RunId, number: usize) -> bool {
    let returned = (1..number)
        .rev()
        .find_map(|round| match work.back.get(&(run, round)).map(|back| &**back) {
            Some(Back::Failed { failure, .. }) if *failure != decide::run::Failure::Unreadable => None,
            back => Some(back),
        });
    match returned.flatten() {
        Some(Back::Asked(_)) => true,
        Some(Back::Returned { asks, .. }) => !asks.is_empty(),
        Some(Back::Failed { .. }) => true,
        _ => false,
    }
}

/// Whether the part of this name is one the session keeps: one with a `kind`.
fn kept_part(words: &Agents, name: &str) -> bool {
    (words.message.parts.iter()).any(|p| p.part.name() == name && p.kind.is_some() && p.part != Part::Context)
}

/// The content a version of a block is given as: what the carrier gives in its place, where it gives something
/// ([`Carried::given_as`]), or else its own.
fn given_as<'a>(work: &Work, carried: &'a Carried<'_>, block: &BlockId, at: Seq) -> Result<Cow<'a, str>, String> {
    match carried.given_as.get(&(block.clone(), at)) {
        Some(text) => Ok(Cow::Borrowed(text)),
        None => Ok(Cow::Owned(content(work, block, at)?.to_string())),
    }
}

/// What the content a version of a block is given as is, against what the records hold of it: its own; the records'
/// content cut, where the carrier says where each cut put what it added; or what the carrier gives in place of it.
fn standing(work: &Work, carried: &Carried<'_>, block: &BlockId, at: Seq) -> Result<Standing, String> {
    let key = (block.clone(), at);
    Ok(match (carried.given_as.contains_key(&key), carried.added.get(&key)) {
        (false, _) => Standing::Own,
        (true, Some(added)) => Standing::Shortened {
            stored: content(work, block, at)?.trim_end_matches('\n').len(),
            added: added.clone(),
        },
        (true, None) => Standing::InPlace,
    })
}

/// A watched message is kept by number and read as the same entry the hook would give the run that began at `began`
/// ([`engine::spoken::render`]).
fn shown(
    flow: &Compiled,
    work: &Work,
    block: &BlockId,
    at: Seq,
    value: &str,
    began: Option<Seq>,
) -> Result<String, String> {
    if flow.flow.receivers(block).is_some() {
        engine::spoken::render(flow, work, block, at, began)
    } else {
        Ok(value.to_owned())
    }
}

/// The content of a version of a block; why not, where the work keeps none or it cannot be read: a round is not given a
/// version as empty.
fn content(work: &Work, block: &BlockId, at: Seq) -> Result<Arc<str>, String> {
    (work.content(block, at)?)
        .ok_or_else(|| format!("the work keeps no content of {} at place {}", block.as_str(), at.0))
}

/// What the walk reads as the round of the cell began, at the place `began`: of the blocks that run the cell, as
/// [`decide::seen_by`] reads them, and of each block it is given or may write, the versions an entry of the round
/// reads, each from the place [`from_of`] says on ([`decide::versions_from`]): a block it writes and is not given, from
/// the earliest of `over` that is of it, the versions its round's own return would write over, or else its latest.
fn seen_at(flow: &Compiled, records: &Records, cell: &CellSpec, over: &[(BlockId, Seq)], began: Seq) -> decide::Seen {
    let runs_on = decide::runs_on(&flow.flow, records, &cell.id, Some(began));
    let mut blocks: Vec<(&BlockId, Option<Seq>)> = (cell.given.iter())
        .map(|given| (&given.block, from_of(flow, records, cell, given, &runs_on, began)))
        .collect();
    let outputs = (flow.flow.place(&cell.id)).map(|p| &flow.flow.cells()[p].outputs);
    for block in outputs.into_iter().flatten() {
        if cell.given.iter().any(|given| &given.block == block) {
            continue;
        }
        let over = over.iter().filter(|(of, _)| of == block).map(|(_, at)| *at);
        let latest = decide::latest_version(records, block, Some(began));
        blocks.push((block, over.chain(latest).min()));
    }
    // A batch has its own sessions. Earlier discussions and fixes belong to the
    // closed batch, even where no new version has been written yet.
    if flow.root == Some(flow::Root::Batch)
        && let Some(i) = flow.cells.iter().position(|cell| cell.act.as_deref() == Some("land"))
        && let Some(closed) = flow.flow.cells()[i].outputs.first()
        && let Some(at) = decide::latest_version(records, closed, Some(began))
    {
        for (_, from) in &mut blocks {
            *from = (*from).max(Some(at));
        }
    }
    decide::Seen {
        blocks: decide::versions_from(&flow.flow, records, &blocks, Some(began)),
        runs_on,
    }
}

/// The place from which an entry of the round reads the versions of a datum the cell is given, by the kind it is given
/// in: every version of `all` and of `open_and_answered`; of `open_and_newly_answered`, those from the earliest version a question open or newly
/// answered was written in; of `latest_entries`, the latest so many and every one since the version the cell last
/// worked from; of `new_entries`, those since the version the cell last worked from, or every one where it worked from
/// none; of the others, those since the version the cell last worked from, or the latest where it worked from none.
/// None reads every version.
fn from_of(
    flow: &Compiled,
    records: &Records,
    cell: &CellSpec,
    given: &flow::Given,
    runs_on: &[InputView],
    began: Seq,
) -> Option<Seq> {
    let block = &given.block;
    let last = last_worked_from(flow, records, cell, block, runs_on, began);
    match given.kind {
        InputKind::All | InputKind::OpenAndAnswered => None,
        InputKind::OpenAndNewlyAnswered => {
            // The versions the questions open then, or answered since the version the cell last worked from, were
            // written in, each at the place after its entry, read from the earliest of them, or from the version the
            // cell last worked from where that is earlier: what [`open_and_newly_answered`] picks among.
            let questions = decide::questions::open_or_answered_since(records, began, last);
            let entries = (questions.values()).flat_map(|q| [Some(q.latest.at), q.answer.map(|a| a.at)]);
            let written = entries.flatten().map(|at| Seq(at.0 + 1));
            (written.chain(last).min()).or_else(|| decide::latest_version(records, block, Some(began)))
        }
        InputKind::LatestEntries(count) => {
            // default: a count past what this machine counts asks for every version, as no place does.
            let count = usize::try_from(count.get()).ok()?;
            // A datum with fewer versions than the count is read whole.
            let nth = decide::version_from_end(&flow.flow, records, block, count, Some(began))?;
            // default: a cell that worked from no version reads the latest so many alone.
            Some(last.map_or(nth, |last| last.min(nth)))
        }
        InputKind::NewEntries(_) => last,
        InputKind::Latest | InputKind::LastAndLatest => {
            last.or_else(|| decide::latest_version(records, block, Some(began)))
        }
    }
}

/// Whether the run is one of the cell's: its start, as the index kept of the records finds it, names the cell.
fn of_cell(records: &Records, run: RunId, cell: &CellSpec) -> bool {
    records.started_of(run).is_some_and(|s| s.cell == cell.id)
}

pub use engine::asked::Author;

/// Who wrote a version, worked out from the records and the flow, never stored (design document `data-and-context`,
/// 29): a run's version by its run; a person's by a person. Of what the outside writes, the owner's words by a person;
/// a version of a cell's questions by its own record, which the engine writes in the same act, just before it: an ask by
/// the asking run, an answer by a person, and the engine's own question by nobody. Anything else the outside wrote,
/// read of the branch and put into a round or not, and what an act of the engine wrote, by nobody (decision
/// a-version-read-at-a-rounds-end-is-that-rounds).
pub fn author(flow: &Compiled, records: &Records, block: &BlockId, version: &VersionView) -> Author {
    let from = |block: &BlockId| (flow.blocks.get(block)).and_then(|b| b.writers.outside.clone());
    author_from(&from, records, block, version)
}

/// Who wrote a version, as [`author`] says, where each block written from outside the work comes from as `from` says:
/// the flow of the version a work is on, read where that version is no longer installed. Of a write from outside, the
/// one rule the driver's tally reads too ([`engine::asked::outside_author`]).
pub fn author_from(
    from: &dyn Fn(&BlockId) -> Option<String>,
    records: &Records,
    block: &BlockId,
    version: &VersionView,
) -> Author {
    match version.by {
        Writer::Run(run) => Author::Run(run),
        Writer::Person => Author::Person,
        Writer::Outside => engine::asked::outside_author(from(block).as_deref(), records, version.at),
    }
}

/// Whether the version at this place is one of the owner's messages to a line that the line's replies to the owner
/// cover ([`engine::spoken::replied_through`]).
fn replied(flow: &Compiled, work: &Work, block: &BlockId, at: Seq) -> bool {
    let cells = flow.flow.receivers(block).filter(|_| flow.flow.is_words(block));
    let line = cells.and_then(|cells| (flow.cells.iter()).find(|c| cells.contains(&c.id))?.line.as_deref());
    line.is_some_and(|line| engine::spoken::replied_through(work, block, line) >= Some(at))
}

/// Who wrote a version, as a round is told it: the line of the cell of the run that wrote it, as the flow declares it,
/// nobody where the cell is on no line; of a person's, the person the work kept for the entry that wrote it: the owner,
/// the architect a project's engine runs, or a session by its name, and not recorded where none was kept; or nobody
/// ([`author`]). A session's name is told as the name, whatever it is: no name makes a session the architect.
fn by(flow: &Compiled, work: &Work, block: &BlockId, version: &VersionView) -> By {
    match author(flow, &work.records, block, version) {
        Author::Run(run) => {
            let cell = work.records.started_of(run).map(|s| &s.cell);
            let line = cell.and_then(|cell| flow.cells.iter().find(|c| &c.id == cell)?.line.clone());
            // default: a writer whose cell is on no line, or not in the flow, is told as written by nobody, as the doc
            // says.
            line.map_or(By::Nobody, By::Line)
        }
        Author::Person => match work.acted_for(version.at).map(|acted| &acted.by) {
            Some(Actor::Line { line, .. }) => By::Line(line.clone()),
            Some(Actor::Owner) => By::Owner,
            Some(Actor::Architect { project, .. }) => By::Architect(project.clone()),
            Some(Actor::Session(name)) => By::Session(name.clone()),
            None => By::Unknown,
        },
        Author::Nobody => By::Nobody,
    }
}

/// The version of the datum the cell last worked from (design document `data-and-context`, 10). Where the datum runs
/// the cell, it is the walk's own ([`decide::InputView::worked`]), which a cause records as a run begins: the latest of
/// the one the cell consumed, one a run of it wrote and one the owner ruled on. Of another datum it is the latest its
/// last finished run was given, which is the one written last before that run's last round began, every round being
/// filled with the latest; or the latest a run of the cell wrote, where that is later, a cell's own version being no
/// change to it; or the latest version of the block the owner ruled on, where that is later, as the walk reads them: a
/// point the owner ruled on is new to no cell (39), so what came before it is no change to the cell.
///
/// `runs_on` is what the walk reads of the blocks that run the cell ([`decide::runs_on`]), read once for the entry, as
/// the records stood before the place `began`, at which the round began. The rest is read through the index kept of
/// the records as they stood then too, with no version of the datum read but those these name.
fn last_worked_from(
    flow: &Compiled,
    records: &Records,
    cell: &CellSpec,
    block: &BlockId,
    runs_on: &[InputView],
    began: Seq,
) -> Option<Seq> {
    let place = flow.flow.place(&cell.id);
    let runs_it = place.is_some_and(|p| flow.flow.cells()[p].runs_on.contains(block));
    if runs_it {
        // The walk's own reading, which a cause records alike.
        return runs_on.iter().find(|i| &i.block == block).and_then(|i| i.worked);
    }
    // A run writes only a block its cell may write, a return that writes another being sent back: of any other block,
    // no run of the cell wrote a version, and none is read back for one.
    let writes = place.is_some_and(|p| flow.flow.cells()[p].outputs.contains(block));
    let wrote = writes
        .then(|| decide::latest_by_cell(&flow.flow, records, block, &cell.id, Some(began)))
        .flatten();
    // The last round before the round began of the cell's latest run that finished before it, both read through the
    // index kept of the records.
    let round = records.last_finish_of_cell(&cell.id, began).and_then(|f| {
        let places = records.round_places(f.run);
        let k = places.partition_point(|at| *at < began);
        k.checked_sub(1).map(|k| places[k])
    });
    let given = round.and_then(|round| decide::latest_version(records, block, Some(round)));
    let ruled = decide::latest_ruled(&flow.flow, records, block, Some(began));
    given.max(wrote).max(ruled)
}

/// A halt whose result the round is given, as the carrier gives it, or else as the work reads it
/// ([`Work::result_text`]).
fn result(work: &Work, halt: HaltId, given: &BTreeMap<HaltId, GivenResult>) -> Result<message::Result, String> {
    let head = match work.halts.get(&halt) {
        Some(Halt::Asked(Ask::Tool { name, input })) => HaltHead::Tool {
            name: name.clone(),
            input: input.clone(),
        },
        Some(Halt::AtLimit(_)) => HaltHead::AtLimit,
        // The engine's wait before a round is tried again is no result a round is given, nor is a question for a person,
        // which no round is given a result of now.
        Some(Halt::Asked(Ask::Person { .. }) | Halt::Wait { .. }) | None => HaltHead::Unknown(halt),
    };
    let result = match given.get(&halt) {
        Some(given) => Some(given.full.clone()),
        None => work.result_text(halt)?.map(|text| text.to_string()),
    };
    Ok(message::Result { halt: head, result })
}

/// The results of these calls, oldest first, as a round is given them within `words.bytes`: counted from the latest,
/// each is given whole as long as the whole given so far is within `words.bytes`, and the latest always is; the first
/// that would pass it and every older one stands as the sentence the carrier made of it, where the carrier made one:
/// where its whole is, or that it may be asked for again. A call the carrier gave no result of (the owner's word at a
/// limit, a call the work does not hold) is always given and counts by its text.
fn results_within(
    work: &Work,
    halts: &[HaltId],
    given: &BTreeMap<HaltId, GivenResult>,
    words: &flow::agents::Results,
) -> Result<Vec<message::Result>, String> {
    let (mut total, mut over) = (0usize, false);
    let mut latest_first: Vec<message::Result> = Vec::with_capacity(halts.len());
    for (n, halt) in halts.iter().rev().enumerate() {
        let mut whole = result(work, *halt, given)?;
        // What is given of a call with no result is the words that say it has none.
        let size = match &whole.result {
            Some(text) => text.len(),
            None => words.none.len(),
        };
        match given.get(halt) {
            Some(g) if over || (n > 0 && total + size > words.bytes) => {
                over = true;
                whole.result = Some(g.left_out.clone());
            }
            _ => total += size,
        }
        latest_first.push(whole);
    }
    latest_first.reverse();
    Ok(latest_first)
}

/// What a session holds as a round of it begins.
#[derive(Clone, Debug, Default)]
struct Held {
    /// The versions of each block.
    versions: BTreeMap<BlockId, BTreeSet<Seq>>,
    /// What changed in each block it was given, from the earlier version to the later, by the block and both places.
    changes: BTreeSet<(BlockId, Seq, Seq)>,
    /// The parts of the message it keeps, as they were filled.
    parts: Vec<Fill>,
    /// The active revision the session still holds.
    notice: Option<u64>,
    /// The calls whose results it was given.
    results: BTreeSet<HaltId>,
    /// The rounds of the round's own run whose reasons for sending back it was given, by their numbers.
    sent_back: BTreeSet<usize>,
    /// What the last return in it handed in: each block, with the version it is kept as.
    taken: Vec<(BlockId, Seq)>,
}

/// What the session a round of the run runs in, on this line, holds as the round begins, at this place.
fn held(flow: &Compiled, work: &Work, line: &str, run: RunId, began: Seq) -> Held {
    let records = &work.records;
    // Whether a run is of the line: the cell its start names, as the index kept of the records finds it, is on it.
    let on_line = |r: RunId| {
        let cell = records.started_of(r).map(|s| &s.cell);
        let spec = cell.and_then(|cell| flow.cells.iter().find(|c| &c.id == cell));
        spec.and_then(|c| c.line.as_deref()) == Some(line)
    };
    // The session the round runs in is the latest of the line's sessions with an id of their own recorded before the
    // round began (`work::sessions::number_at`), read back from the latest session recorded, as the engine records each
    // at the next place. Only loss of the session starts its delivery history over under the same id. Compactions
    // within a round or a ping leave the earlier deliveries in that history.
    let mut start = Seq(0);
    let mut top = Seq(0);
    for s in work.sessions.back().filter(|s| s.line == line && s.at < began) {
        if s.why.own_id() {
            start = s.at;
            break;
        }
        if s.why == work::Why::Lost {
            top = top.max(s.at);
        }
    }
    top = top.max(start);
    // Each round of the line that began in the session before this one, with its number among its run's rounds and
    // where it began and ended, read from the session's start on: each run's rounds and returns through the index.
    let mut of_runs: BTreeMap<RunId, (Vec<Seq>, Vec<Seq>)> = BTreeMap::new();
    let mut in_session: Vec<(RunId, usize, Seq, Option<Seq>)> = Vec::new();
    for round in records.rounds.since(start, |r| r.at).iter() {
        if round.at <= start || round.at >= began || !on_line(round.run) {
            continue;
        }
        let (places, ends) = of_runs.entry(round.run).or_insert_with(|| {
            let ends = records.returns_of_run(round.run).iter().map(|r| r.at).collect();
            (records.round_places(round.run), ends)
        });
        let k = places.partition_point(|at| *at < round.at) + 1;
        in_session.push((round.run, k, round.at, ends.get(k - 1).copied()));
    }
    // The round begins the session where no round of the line before it in the session put its message into it
    // (`work::sessions::of_round`): one that came back or failed, and reached the model.
    let went_on = (in_session.iter()).any(|&(r, k, ..)| {
        let ended = work.spent.contains_key(&(r, k)) || work.back.contains_key(&(r, k));
        ended && work::sessions::wrote_into(work, r, k)
    });
    if !went_on {
        return Held::default();
    }
    // Each round of the line that ran in the session and ended before this one began, with where it began and ended.
    let rounds: Vec<(RunId, usize, Seq, Seq)> = (in_session.iter())
        .filter_map(|&(r, k, from, ended)| Some((r, k, from, ended.filter(|ended| *ended < began)?)))
        .collect();
    let reached = |r: RunId, k: usize| work::sessions::wrote_into(work, r, k);
    let mut held = Held::default();
    let hold = |held: &mut Held, block: &BlockId, at: Seq| {
        held.versions.entry(block.clone()).or_default().insert(at);
    };
    // What the session took in at a place before a move it holds only where each move since left the datum's name as it
    // was: a datum a move renamed, or whose name it gave another's, is given again whole. What was filled keeps the
    // name it was filled under; what was put in and handed in is read through the moves, by the name it has now.
    let since = |at: Seq| {
        (work.readings.since(at, |read| read.at).iter())
            .filter(move |read| at < read.at)
            .map(|read| &read.reading)
    };
    let given_to = |reading: &decide::Reading, block: &BlockId| reading.blocks.values().any(|b| b == block);
    let filled_kept = |block: &BlockId, at: Seq| since(at).all(|r| !r.renames(block) && !given_to(r, block));
    let read_kept = |block: &BlockId, at: Seq| since(at).all(|r| !given_to(r, block));
    // Read the fills newest first so an earlier notice is checked only if no later one reached the session.
    let mut notice = None;
    for f in work.filled.since(top, |f| f.at).iter().rev() {
        if f.at <= top || f.at >= began {
            continue;
        }
        let before = rounds.partition_point(|&(_, _, from, _)| from < f.at);
        let Some(&(r, k, _, ended)) = before.checked_sub(1).and_then(|i| rounds.get(i)) else {
            continue;
        };
        if r != f.run || k != f.round || f.at >= ended {
            continue;
        }
        let round_reached = reached(f.run, f.round);
        for fill in &f.fills {
            if let Fill::ProjectNotice { revision, .. } = fill {
                if notice.is_none() && work::sessions::filling_reached(work, f, ended) {
                    notice = Some(*revision);
                }
                continue;
            }
            if !round_reached {
                continue;
            }
            match fill {
                Fill::Whole { block, version } => {
                    if filled_kept(block, f.at) {
                        hold(&mut held, block, *version);
                    }
                }
                Fill::Change { block, version, since } => {
                    if filled_kept(block, f.at) {
                        hold(&mut held, block, *version);
                        held.changes.insert((block.clone(), *since, *version));
                    }
                }
                Fill::Part { .. } => held.parts.push(fill.clone()),
                Fill::ProjectNotice { .. } => {}
                Fill::Results(calls) => held.results.extend(calls.iter().copied()),
                Fill::SentBack { round } if f.run == run => {
                    held.sent_back.insert(*round);
                }
                Fill::SentBack { .. } => {}
            }
        }
    }
    held.notice = notice.flatten();
    // What the rounds handed in, and what was put into each that reached the model while it ran; and what the last
    // return in the session handed in, a round that failed having returned nothing.
    let mut last: Option<(Seq, Vec<(BlockId, Seq)>)> = None;
    for (r, k, from, ended) in &rounds {
        let into = |p: &&decide::PutIn| p.run == *r && p.at > *from && p.at < *ended && p.at > top;
        if reached(*r, *k) {
            for p in records
                .put_in_of(*r)
                .into_iter()
                .filter(into)
                // The acknowledgment of a request to hurry carries no message for this session.
                .filter(|p| {
                    !flow.flow.is_words(&p.block)
                        || records
                            .started_of(*r)
                            .and_then(|start| flow.flow.place(&start.cell))
                            .is_some_and(|i| flow.flow.cells()[i].runs_on.contains(&p.block))
                })
                .filter(|p| read_kept(&p.block, p.at))
            {
                hold(&mut held, &p.block, p.version);
            }
        }
        // The run's finish, as the index kept of the records finds it, where this is the run's last round.
        let begun = records.rounds_of(*r).0;
        let finished = records.finish_of(*r).filter(|f| *k == begun && f.at > *ended);
        let mut taken = Vec::new();
        if let Some(f) = finished.filter(|f| f.at > top && f.at < began) {
            for w in f.writes.iter().filter(|w| read_kept(&w.block, f.at)) {
                hold(&mut held, &w.block, f.at);
                taken.push((w.block.clone(), f.at));
            }
        }
        let returned = !matches!(work.back.get(&(*r, *k)).map(|b| &**b), Some(Back::Failed { .. }) | None);
        if returned && *ended >= top && last.as_ref().is_none_or(|(at, _)| at < ended) {
            last = Some((*ended, taken));
        }
    }
    // default: no return handed in means an empty `taken`.
    held.taken = last.map(|(_, taken)| taken).unwrap_or_default();
    held
}

#[cfg(test)]
mod tests {
    use work::Why;

    use super::*;
    use crate::sim::Sim;

    /// A work of a flow of two cells: `talk`, on the line `one`, run by the owner's `request` and writing `said`; and
    /// `hear`, on the line `two`, run by `said`.
    fn talking() -> Sim {
        let flow = "name = \"talking\"\norder = [\"talk\", \"hear\"]\n\n[limits]\nruns = 1000\nreturns = 1000\ncalls = 1000\nleaves = 1000\n";
        let files = test_support::texts(&[
            ("lines/one.toml", ""),
            ("lines/two.toml", ""),
            ("blocks/request.toml", "from = \"owner\"\n"),
            ("blocks/said.toml", ""),
            (
                "blocks/notice.toml",
                include_str!("../../../flow/data/project_notice.toml"),
            ),
        ]);
        let cell = |title: &str, line: &str, rest: &str| {
            let head = format!("title = \"{title}\"\nkind = \"agent\"\n");
            format!("{head}line = \"{line}\"\ntask = \"{title}.\"\n{rest}")
        };
        let talk = cell(
            "Talk",
            "one",
            "watches = [\"request\"]\nreads = [\"notice\"]\noutputs = [\"said\"]\n\n[kinds]\nrequest = \"latest\"\nnotice = \"latest\"\n",
        );
        let hear = cell(
            "Hear",
            "two",
            "watches = [\"said\"]\noutputs = []\n\n[kinds]\nsaid = \"latest\"\n",
        );
        let source = flow::Source {
            flow: flow.to_string(),
            cells: [("talk".to_string(), talk), ("hear".to_string(), hear)].into(),
            files,
        };
        let compiled = flow::compile(&source, &flow::Has::default()).expect("the flow compiles");
        Sim::of(compiled, repo_flows::beside())
    }

    #[test]
    fn a_resumed_session_reads_the_current_notice_or_that_its_old_notice_expired() {
        for current in [Some((2, "Batch CI requests.")), None] {
            let mut sim = talking();
            let enter_notice = |sim: &mut Sim, request: &str, notice| {
                sim.writes("request", request);
                let round = sim.round().expect("an ordinary agent round");
                let anew = sim.begins(&round);
                let carried = Carried {
                    project_notice: notice,
                    about: crate::sim::FOR,
                    main: None,
                    compared: &BTreeSet::new(),
                    changes: &BTreeMap::new(),
                    against: &BTreeMap::new(),
                    given_as: &BTreeMap::new(),
                    added: &BTreeMap::new(),
                    named: &sim.named,
                    results: &BTreeMap::new(),
                };
                let entered = enter(
                    &sim.flow,
                    &sim.words,
                    &sim.work,
                    round.run,
                    round.number,
                    &carried,
                    anew,
                )
                .expect("the round receives its input");
                sim.tries(&round, 1, entered.fills);
                sim.hands_in(&round, &[("said", request, None)]);
                carry(sim, &[]);
                entered.text
            };
            let original = enter_notice(&mut sim, "First request.", Some((1, "Merge main only where needed.")));
            assert!(original.contains("Merge main only where needed."));
            let resumed = enter_notice(&mut sim, "Second request.", current);
            assert!(!resumed.contains("Merge main only where needed."));
            if current.is_some() {
                assert!(resumed.contains("This notice replaces all earlier project notices."));
                assert!(resumed.contains("Batch CI requests."));
            } else {
                assert!(resumed.contains("All earlier project notices have expired."));
                assert!(!resumed.contains("Batch CI requests."));
            }
            let writes = &mut std::sync::Arc::make_mut(&mut sim.flow)
                .blocks
                .get_mut(&BlockId::from("notice"))
                .expect("the notice block")
                .writes;
            for (name, text) in &mut writes.0 {
                match name.as_str() {
                    "active" => *text = "Project notice {revision}. It replaces every earlier notice.".into(),
                    "inactive" => *text = "Earlier project notices have expired.".into(),
                    _ => {}
                }
            }
            let later = enter_notice(&mut sim, "Third request.", current);
            assert!(!later.contains("Batch CI requests."));
            assert!(!later.contains("project notices have expired."));
        }
    }

    #[test]
    fn notice_receipt_reads_only_its_attempt_and_stops_at_the_latest_delivery() {
        let mut sim = talking();
        sim.writes("request", "Read the notice.");
        let round = sim.round().expect("the first talk round");
        let notice = |revision| Fill::ProjectNotice {
            revision: Some(revision),
            chars: 10,
        };
        let measure = |run, attempt, received| engine::Event::Measured {
            run,
            attempt,
            measures: work::Measures {
                received,
                ..Default::default()
            },
        };
        sim.tries(&round, 1, vec![notice(1)]);
        sim.take(measure(round.run, 1, false));
        sim.tries(&round, 2, vec![notice(2)]);
        sim.take(measure(round.run, 2, true));
        sim.hands_in(&round, &[("said", "Done.", None)]);
        let ended = sim.work.records.returns_of_run(round.run)[0].at;
        let first = sim.work.filled.first().expect("the first attempt's fill").clone();
        let read_first_attempt = |work: &Work| {
            let before = decide::entries_read();
            let received = work::sessions::filling_reached(work, &first, ended);
            (received, decide::entries_read() - before)
        };
        let before_later_rounds = read_first_attempt(&sim.work);
        let hear = sim.round().expect("the hear round");
        sim.tries(&hear, 1, vec![]);
        sim.take(measure(hear.run, 1, true));
        sim.hands_in(&hear, &[]);
        sim.writes("request", "Read again.");
        let next = sim.round().expect("the next talk round");
        let began = began_at(&sim.work, next.run, next.number).expect("the round began");
        let read_notice = |work: &Work| {
            let before = decide::entries_read();
            let revision = held(&sim.flow, work, "one", next.run, began).notice;
            (revision, decide::entries_read() - before)
        };
        let with_old_notice = read_notice(&sim.work);
        let mut without_old_notice = sim.work.clone();
        without_old_notice.filled[0].fills.clear();

        assert_eq!(
            before_later_rounds,
            (false, 2),
            "read the next try boundary and the first try's measure"
        );
        assert_eq!(
            read_first_attempt(&sim.work),
            before_later_rounds,
            "later rounds add no receipt reads"
        );
        assert_eq!(with_old_notice.0, Some(2));
        assert_eq!(
            with_old_notice,
            read_notice(&without_old_notice),
            "a newer delivered notice ends the search"
        );
    }

    /// The round under way is carried out in its session as it stands, and hands these blocks in.
    fn carry(sim: &mut Sim, blocks: &[(&str, &str, Option<&str>)]) {
        let round = sim.round().expect("a round is given");
        let entered = sim.enter(&round, sim.begins(&round));
        sim.tries(&round, 1, entered.fills);
        sim.hands_in(&round, blocks);
    }

    /// In a new session of the line `one`, two requests, each carried out by `talk` and then `hear`: how many entries
    /// reading what the session holds as the second request's round of `talk` begins reads.
    fn held_in_a_new_session(sim: &mut Sim) -> u64 {
        sim.anew("one", Why::Owner);
        sim.writes("request", "Say hello.");
        carry(sim, &[("said", "Hello.", None)]);
        carry(sim, &[]);
        sim.writes("request", "Say it again.");
        let round = sim.round().expect("the talk is given the second request");
        // default: a round not yet recorded begins at the next place, as `entered` reads it.
        let began = began_at(&sim.work, round.run, round.number).unwrap_or_else(|| sim.work.tick());
        let before = decide::entries_read();
        let held = held(&sim.flow, &sim.work, "one", round.run, began);
        let read = decide::entries_read() - before;
        assert!(
            !held.versions.is_empty(),
            "the session holds what the first request's round was given and handed in"
        );
        carry(sim, &[("said", "Hello again.", None)]);
        carry(sim, &[]);
        read
    }

    // What a session holds is read from the session's start on: the rounds, fills and versions put in since, each run's
    // rounds and finish through the index kept of the records. So it reads as many entries in a session as long after
    // four sessions as after two. Fails where it reads every start, round, return or fill of the work, as it did.
    #[test]
    fn what_a_session_holds_is_read_from_where_it_began() {
        let mut sim = talking();
        let reads: Vec<u64> = (0..4).map(|_| held_in_a_new_session(&mut sim)).collect();
        assert!(reads[1] > 0, "reading what the session holds reads its rounds");
        assert_eq!(
            reads[3], reads[1],
            "entries read of what a session as long holds, after four sessions and after two"
        );
    }

    /// One more request, in a new session of the line `one`, carried out by `talk` and then `hear`: how many entries
    /// entering `talk`'s round reads, in its session as it stands.
    fn entered_after_one_more(sim: &mut Sim, n: usize) -> u64 {
        sim.anew("one", Why::Owner);
        sim.writes("request", &format!("Say hello {n} times."));
        let round = sim.round().expect("the talk is given the request");
        let anew = sim.begins(&round);
        let (changes, given_as, added, results) = (BTreeMap::new(), BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
        let compared = BTreeSet::new();
        let carried = Carried {
            project_notice: None,
            about: crate::sim::FOR,
            main: None,
            compared: &compared,
            changes: &changes,
            against: &BTreeMap::new(),
            given_as: &given_as,
            added: &added,
            named: &sim.named,
            results: &results,
        };
        let before = decide::entries_read();
        let entered = enter(
            &sim.flow,
            &sim.words,
            &sim.work,
            round.run,
            round.number,
            &carried,
            anew,
        );
        let read = decide::entries_read() - before;
        let entered = entered.expect("the round is entered");
        sim.tries(&round, 1, entered.fills);
        sim.hands_in(&round, &[("said", "Hello.", None)]);
        carry(sim, &[]);
        read
    }

    // Entering a round reads of each datum the versions the kind it is given in may give: of a datum given its latest,
    // from the version the cell last worked from on, not every version the datum has. So entering one more request's
    // round reads as many entries after six requests as after four. The first rounds read fewer, as a datum's first
    // versions have none before them for the reading of their meaning. Fails where it reads every version of the
    // request or of what the cell writes, as it did.
    #[test]
    fn entering_a_round_reads_the_versions_its_kinds_give_and_no_other() {
        let mut sim = talking();
        let reads: Vec<u64> = (0..6).map(|n| entered_after_one_more(&mut sim, n)).collect();
        assert!(reads[3] > 0, "entering the round reads the records");
        assert_eq!(
            reads[5], reads[3],
            "entries read entering one more request's round, after six requests and after four: {reads:?}"
        );
    }
}
