//! A single view of item messages and earlier cell dialogues. Page by work place so
//! that no dialogue entry needs a new message number or changes an old reference.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use decide::{BlockId, CellId, Seq};
use work::talk::Who;

use crate::Kept;

/// The same notice beside the architect's current item and recipient reads.
pub fn merge_notice(kept: Kept<'_>) -> Result<Option<String>, work::Unreadable> {
    use engine::merge_check::{Status, current, lot_block};

    let Some((_, lot)) = lot_block(kept.flow) else {
        return Ok(None);
    };
    let Some(action) = lot.writes.get("notice_request") else {
        return Ok(None);
    };
    let state = match current(kept.flow, kept.work, &kept.decision())? {
        Some(Status::Running) => lot.writes.get("notice_running"),
        Some(Status::Passed) => lot.writes.get("notice_passed"),
        None => return Ok(None),
    };
    Ok(state.map(|state| format!("{state} {action}")))
}

#[derive(Clone, Debug)]
pub enum Source {
    Message {
        n: u64,
        after: u64,
    },
    Words {
        block: BlockId,
        original: BlockId,
        cell: CellId,
    },
}

#[derive(Clone, Debug)]
pub struct Entry<'a> {
    pub at: Seq,
    pub source: Source,
    pub from: Who,
    pub to: Who,
    /// What was said; of words that cannot be read, that they cannot, and why.
    pub text: Cow<'a, str>,
}

struct Dialogue<'a> {
    since: Seq,
    current: CellId,
    cell: &'a flow::outline::OutlinedCell,
    words: &'a flow::outline::OutlinedWords,
}

// The records are read through the renumberings. Keep the original names beside
// the current block id to say who was addressed on the version at the time.
fn dialogues<'a>(
    work: &work::Work,
    passed: &'a [Arc<flow::Outline>],
    current: Option<&'a flow::Outline>,
) -> BTreeMap<BlockId, Vec<Dialogue<'a>>> {
    let mut by_block = BTreeMap::<BlockId, Vec<Dialogue<'a>>>::new();
    let Some(now) = current else { return by_block };
    let versions = passed.iter().map(|o| &**o).chain([now]);
    let places = work.flows.iter().filter(|on| on.version.is_some());
    for (on, outline) in places.zip(versions) {
        let reading = flow::reading(now, outline.earlier_ids.len());
        for cell in &outline.cells {
            if let Some(words) = &cell.words {
                by_block.entry(reading.block(&words.block)).or_default().push(Dialogue {
                    since: on.at,
                    current: reading.cell(&cell.id),
                    cell,
                    words,
                });
            }
        }
    }
    by_block
}

/// Whether the flow of this outline has a block the conversation's messages are written to.
pub(crate) fn has_messages(outline: &flow::Outline) -> bool {
    outline.from.values().any(|from| from == flow::CONVERSATION)
}

/// Recover only the owner messages still due at the first move to line delivery.
/// The move and its references are saved together. Later starts read that
/// queue directly, including the receipts of runs on the new version.
pub(crate) fn carry_owner_messages(
    work: &mut work::Work,
    passed: &[Arc<flow::Outline>],
    now: &flow::Outline,
    flow: &flow::Compiled,
) -> Result<(), store::Fault> {
    if !has_messages(now) || passed.is_empty() || passed.iter().any(|o| has_messages(o)) {
        return Ok(());
    }
    let sources = dialogues(work, passed, Some(now));
    let records = &work.records;
    let mut covered = BTreeMap::new();
    let mut hooks = BTreeSet::new();
    // A finish can answer the whole basis and just the later versions actually
    // delivered. A hook that succeeded out of order says nothing about a gap.
    for finish in records.finished.iter() {
        for answer in &finish.writes {
            let block = &answer.block;
            if answer.empty
                || !sources.contains_key(block)
                || finish.dealt_with.as_ref().is_some_and(|dealt| !dealt.contains(block))
            {
                continue;
            }
            let invalid = || store::Fault::Value {
                table: "finished",
                message: format!("cannot read the reply in {block} at place {}", finish.at.0),
            };
            let started = records.started_of(finish.run).ok_or_else(invalid)?;
            let Some(dialogue) = sources[block].iter().rev().find(|d| d.since <= finish.at) else {
                return Err(invalid());
            };
            // A reply that cannot be read covers nothing: the words it may have answered are carried again, so that
            // none is lost.
            let text = match work.content(block, finish.at) {
                Ok(text) => text.ok_or_else(invalid)?,
                // default: a reply that cannot be read covers nothing, so the words it may have answered are carried
                // again.
                Err(_) => continue,
            };
            if body(dialogue, false, &text).trim().is_empty() {
                continue;
            }
            let key = (started.cell.clone(), block.clone());
            if let Some(&Some(at)) = started.basis.get(block) {
                let through = covered.entry(key.clone()).or_insert(at);
                *through = (*through).max(at);
            }
            for put in records.put_in_of(finish.run) {
                if &put.block == block && put.at < finish.at {
                    hooks.insert((key.clone(), put.version));
                }
            }
        }
    }
    let mut pending = Vec::new();
    for w in records.written.iter().filter(|w| !w.empty) {
        let Some(history) = sources.get(&w.block) else { continue };
        let missing = || store::Fault::Value {
            table: "written",
            message: format!("no receiving line for earlier {} at place {}", w.block, w.at.0),
        };
        let old = history.iter().rev().find(|d| d.since <= w.at).ok_or_else(missing)?;
        let key = (old.current.clone(), w.block.clone());
        if covered.get(&key).is_some_and(|at| *at >= w.at) || hooks.contains(&(key, w.at)) {
            continue;
        }
        let line = old.cell.line.as_ref().ok_or_else(missing)?;
        let owner_messages = flow
            .cells
            .iter()
            .filter(|c| c.line.as_ref() == Some(line))
            .find_map(|c| flow.flow.line_input(&c.id, true))
            .ok_or_else(missing)?;
        pending.push((owner_messages, &old.words.block, w.at));
    }
    for (owner_messages, original, at) in pending {
        engine::spoken::carry_owner_message(work, owner_messages, original, at);
    }
    Ok(())
}

/// An earlier answer was written with a prefix and suffix supplied by its flow.
/// Keep the original text if the old format is unknown.
fn body<'a>(dialogue: &Dialogue<'_>, owner: bool, text: &'a str) -> &'a str {
    let (key, slot) = if owner {
        ("owner", "{words}")
    } else {
        ("reply", "{reply}")
    };
    if let Some((_, template)) = dialogue.words.writes.iter().find(|(k, _)| k == key)
        && let Some((start, end)) = template.split_once(slot)
        && let Some(original) = text.strip_prefix(start).and_then(|s| s.strip_suffix(end))
    {
        return original;
    }
    text
}

/// Take the latest messages strictly before the cursor, in chronological order.
/// Each source contributes one candidate. The index contains original
/// messages only, so paging past a long run of answer references takes
/// no more work than paging the same number of old owner messages.
pub fn page<'a>(
    kept: Kept<'a>,
    words: &crate::news::Words,
    before: Option<Seq>,
    count: usize,
) -> Result<Vec<Entry<'a>>, String> {
    let work = kept.work;
    let mut at = work.talked.partition_point_held(|m| before.is_none_or(|b| m.at < b));
    let sources = dialogues(work, kept.passed, kept.on.outline());
    let mut next = Vec::new();
    for block in sources.keys() {
        if let Some(said) = words.of(block) {
            let end = said.messages.partition_point(|v| before.is_none_or(|b| *v < b));
            next.push((block, said, end));
        }
    }
    let mut result = Vec::new();
    while result.len() < count {
        let previous = at.checked_sub(1).and_then(|i| work.talked.get(i));
        let old = next
            .iter()
            .enumerate()
            .filter_map(|(i, (_, said, end))| end.checked_sub(1).map(|j| (i, said.messages[j])))
            .max_by_key(|&(_, v)| v);
        if let Some(m) = previous
            && old.is_none_or(|(_, v)| m.at > v)
        {
            result.push(Entry {
                at: m.at,
                source: Source::Message { n: m.n, after: m.after },
                from: m.who.clone(),
                to: m.to.clone(),
                // default: a message that asks no question says its own words; a question says only what it asks.
                text: Cow::Borrowed(m.question.as_ref().map_or(&m.text, |question| &question.ask)),
            });
            at -= 1;
            continue;
        }
        let Some((i, v)) = old else { break };
        next[i].2 -= 1;
        let (block, said, _) = next[i];
        // Of words that cannot be read this entry alone says so: the others are given.
        let read = match work.content(block, v) {
            Ok(text) => Ok(text.ok_or_else(|| format!("missing {block} at {}", v.0))?),
            Err(why) => Err(why.to_string()),
        };
        let dialogue = sources[block]
            .iter()
            .rev()
            .find(|d| d.since <= v)
            .ok_or_else(|| format!("no historical dialogue for {block} at {}", v.0))?;
        let line = dialogue
            .cell
            .line
            .clone()
            .ok_or_else(|| format!("no line for {block} at {}", v.0))?;
        let owner = !said.is_reply(v);
        let role = Who::Line(line);
        let (from, to) = if owner { (Who::Owner, role) } else { (role, Who::Owner) };
        result.push(Entry {
            at: v,
            source: Source::Words {
                block: block.clone(),
                original: dialogue.words.block.clone(),
                cell: dialogue.cell.id.clone(),
            },
            from,
            to,
            text: Cow::Owned(match read {
                Ok(text) => body(dialogue, owner, &text).to_string(),
                Err(why) => why,
            }),
        });
    }
    result.reverse();
    Ok(result)
}

/// Every role the owner may write to on the item, in the order the owner's page offers them, each with why it cannot
/// take a message now, where it cannot. The architect comes first and always can. Then, except on an item at a root,
/// come the lines of the work's version, in the order of the walk. A line is offered where one of its cells takes the
/// owner's messages; a line whose cells ask the owner nothing, as one that reviews or tests, is never offered
/// (principle who-asks-can-be-spoken-to). A work that no flow decides now has ended, and each line of its version one
/// of whose cells may ask the owner is offered as ended. The roles that can take a message now are those
/// [`recipients`] gives the owner.
pub fn offered_to_owner(kept: Kept<'_>) -> Vec<(Who, Option<engine::spoken::NoOne>)> {
    let mut offered = vec![(Who::Architect, None)];
    if kept.on.stands_at_root() {
        return offered;
    }
    // A work on no version kept ended before versions were kept, and nothing says which lines it had.
    let Some(outline) = kept.on.outline() else {
        return offered;
    };
    let mut lines: Vec<&str> = Vec::new();
    for line in outline.cells.iter().filter_map(|cell| cell.line.as_deref()) {
        if !lines.contains(&line) {
            lines.push(line);
        }
    }
    for line in lines {
        let refused = if kept.on.installed() {
            let spoken_to = (kept.flow.cells.iter())
                .any(|c| c.line.as_deref() == Some(line) && engine::spoken::spoken_to(kept.flow, &c.id));
            if !spoken_to {
                continue;
            }
            let to = engine::spoken::To::Line(line.to_string());
            engine::spoken::receiver(kept.flow, kept.work, &to).err()
        } else {
            // The version's outline says which cells may ask the owner, and not which take the owner's messages.
            let asks = (outline.cells.iter()).any(|c| c.line.as_deref() == Some(line) && c.questions.is_some());
            if !asks {
                continue;
            }
            Some(engine::spoken::NoOne::Ended)
        };
        offered.push((Who::Line(line.to_string()), refused));
    }
    offered
}

/// Only a root may request another item. The owner is always reachable by a line.
/// A sender cannot send to itself.
pub fn recipients(kept: Kept<'_>, sender: &Who) -> Vec<Who> {
    let mut roles: Vec<_> = [Who::Owner, Who::Architect]
        .into_iter()
        .filter(|who| who != sender)
        .collect();
    if !kept.on.stands_at_root() && kept.on.installed() {
        for line in kept.flow.lines.keys() {
            let role = Who::Line(line.clone());
            if &role == sender {
                continue;
            }
            let to = engine::spoken::To::Line(line.clone());
            // Only offer a line that accepts this sender's kind of messages now.
            if engine::spoken::receiver_of(kept.flow, kept.work, &to, *sender == Who::Owner).is_ok() {
                roles.push(role);
            }
        }
    }
    roles
}
