//! What is said to a work's lines, and how a line answers the owner (design document `data-and-context`, 35).
//!
//! A message goes to a role. To a line, it is kept once in the item's talk and written into one of the line's two
//! inputs as a reference to it ([`addressed`]): the owner's messages, and other agents' messages. A line takes the
//! owner's only where one of its cells may ask the owner (principle who-asks-can-be-spoken-to). The work chooses the
//! cell of the line that takes it ([`receiver_of`]): one that has joined the work and can still run
//! ([`decide::reached`]).
//!
//! Each message is given with a header that says what to do with it ([`render`]): the owner's asks for a reply now with
//! the tool `conversation`, which the line sends as its own message to the owner, and then for the work it asks; an
//! agent's asks for the work alone. Where a round of the chosen cell is under way, its carrier is given the message to
//! hand to the round after its next use of a tool ([`Effect::Tell`]); only once it says the round was given it
//! ([`Event::SaidToRound`]) is the version put into the round, so that a round consumes only messages that reached it.
//! A reply covers the owner's messages its run had been given as it was sent ([`replied_through`]).
//!
//! [`Event::SaidToRound`]: crate::Event::SaidToRound

use decide::{BlockId, CellId, Follow, FollowCause, Hurried, Outsider, PutIn, RunId, Seq, Written};
use flow::Compiled;
use flow::agents::fill;
use std::sync::Arc;
use work::Unreadable;
use work::Work;
use work::talk::{Talked, Who};

use crate::event::{Effect, Refused};

/// The text of the owner's messages to a line that heads one the work gives while it is held back.
pub const HELD_BACK: &str = "held_back";
/// The text of the owner's messages to a line that heads one the line's replies cover already.
pub const REPLIED: &str = "replied";
/// The text of a line's input that heads a message as it is given, where neither of the above does.
pub const HEADER: &str = "header";

/// What is said to a round under way, as its carrier is to hand it in ([`Effect::Tell`]): the message as the line is
/// given it ([`render`]), the datum and the version's number among its versions, which the round is told, and the
/// versions, by their places, that are put into the round once it was given them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Telling {
    pub entry: String,
    pub block: BlockId,
    pub number: u64,
    pub versions: Vec<(BlockId, Seq)>,
    /// The round is told to hand in what it has now, because the owner turned to a cell before its own, and not to
    /// answer words said to its own cell.
    pub hurry: bool,
}

/// What the owner's words are said to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum To {
    /// A line of the work's flow, by its name.
    Line(String),
    /// A cell of the work's flow, by its id.
    Cell(CellId),
}

/// Why no cell can take the owner's words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoOne {
    /// The work has ended.
    Ended,
    /// The work is stopping or a round that ends it is under way.
    Ending,
    /// A merge request could have landed, even if its run was abandoned.
    MergeInDoubt,
    /// The flow has no cell on such a line.
    NoSuchLine(String),
    /// The flow has no cell of this id.
    NoSuchCell(CellId),
    /// No receiver has run with conditions that hold now.
    NotReady(String),
    /// No cell of the line takes the owner's messages.
    NoneOfTheLine(String),
    /// The words would go to this cell, and it takes no messages of the owner's.
    NotSpokenTo(CellId),
    /// The words would go to this cell, and its condition is not met now: what runs it would not run it.
    Skipped(CellId),
}

/// Whether the owner can speak to the cell: it watches its line's input of the owner's messages.
pub fn spoken_to(flow: &Compiled, cell: &CellId) -> bool {
    takes(flow, cell, true)
}

/// Whether the cell watches its line's input of the owner's messages, `owner`, or of other agents' messages.
fn takes(flow: &Compiled, cell: &CellId, owner: bool) -> bool {
    flow.flow.line_input(cell, owner).is_some()
}

/// Whether the work can still handle messages to its lines. A round that ends it can already be sending a
/// merge before the request reaches the records. After the round ends the request itself can still be in doubt.
pub fn receiving(flow: &Compiled, work: &Work) -> Result<(), NoOne> {
    let records = &work.records;
    let ending = flow.flow.ending();
    if decide::ended_with(ending, flow.flow.completing(), records).is_some() {
        return Err(NoOne::Ended);
    }
    if work.merge_may_have_landed() {
        return Err(NoOne::MergeInDoubt);
    }
    if decide::stopping(records).is_some() || records.ending_round(ending) {
        return Err(NoOne::Ending);
    }
    Ok(())
}

/// The cell the owner's words said to this reach, as the engine chooses it, or why no cell can take them.
pub fn receiver(flow: &Compiled, work: &Work, to: &To) -> Result<CellId, NoOne> {
    receiver_of(flow, work, to, true)
}

/// The cell a message said to this reaches, as the engine chooses it, or why no cell can take it: of the owner's,
/// `owner`, among the cells that take the owner's messages; of another agent's, among those that take agents'.
pub fn receiver_of(flow: &Compiled, work: &Work, to: &To, owner: bool) -> Result<CellId, NoOne> {
    receiving(flow, work)?;
    let records = &work.records;
    let cell = match to {
        To::Cell(cell) => {
            if flow.flow.place(cell).is_none() {
                return Err(NoOne::NoSuchCell(cell.clone()));
            }
            cell.clone()
        }
        To::Line(line) => {
            let of_line: Vec<&CellId> = (flow.cells.iter())
                .filter(|c| c.line.as_deref() == Some(line.as_str()))
                .map(|c| &c.id)
                .collect();
            if of_line.is_empty() {
                return Err(NoOne::NoSuchLine(line.clone()));
            }
            // Only a cell that takes messages of the sender's kind counts as where the line stands: one that takes none,
            // as the reading of the tree a reopened session begins with, is passed over.
            let can: Vec<CellId> = (of_line.into_iter())
                .filter(|c| takes(flow, c, owner))
                .cloned()
                .collect();
            if can.is_empty() {
                return Err(NoOne::NoneOfTheLine(line.clone()));
            }
            return decide::reached(&flow.flow, records, &can).ok_or_else(|| NoOne::NotReady(line.clone()));
        }
    };
    if !takes(flow, &cell, owner) {
        return Err(NoOne::NotSpokenTo(cell));
    }
    if !decide::applies(&flow.flow, records, &cell) {
        return Err(NoOne::Skipped(cell));
    }
    let line = flow.cells[flow.flow.place(&cell).expect("the cell exists")]
        .line
        .as_ref()
        .ok_or_else(|| NoOne::NotSpokenTo(cell.clone()))?;
    decide::reached(&flow.flow, records, std::slice::from_ref(&cell)).ok_or_else(|| NoOne::NotReady(line.clone()))
}

/// The owner's words follow the item where it is not followed, from this follow on, whoever they were said to: what comes
/// back after them is new to the owner, and what stood before is not. One followed already keeps the follow that stands.
pub(crate) fn follow_by_words(work: &mut Work, cause: FollowCause) {
    if work.records.followed() {
        return;
    }
    let at = work.tick();
    work.records.push_follows(Follow {
        at,
        followed: true,
        cause,
        baseline: Some(at),
    });
}

/// Keep one item message. A line input and the answer output hold only its number.
pub(crate) fn talked(work: &mut Work, who: Who, to: Who, after: u64, text: String) -> Result<u64, Refused> {
    if who == to {
        return Err(Refused::SameRole);
    }
    if text.trim().is_empty() {
        return Err(Refused::SaysNothing);
    }
    let latest = work::talk::latest(work);
    if after > latest {
        return Err(Refused::ReadTooFar { after, latest });
    }
    let at = work.tick();
    let from_owner = who == Who::Owner;
    let n = latest + 1;
    work::talk::keep_message(
        work,
        Talked {
            at,
            n,
            who,
            to,
            after,
            text,
            question: None,
        },
    );
    if from_owner {
        follow_by_words(work, FollowCause::Talked);
    }
    Ok(n)
}

pub(crate) fn reference(n: u64) -> String {
    format!("message/{n}")
}

/// On the move to line delivery the old write stays where it was. Its place
/// identifies it even after another move renumbers the original cell.
pub fn carry_owner_message(work: &mut Work, owner_messages: &BlockId, original: &BlockId, place: Seq) {
    write(work, owner_messages, format!("words/{}/{original}", place.0), None);
}

/// The historical identity, where this queue entry points to a cell dialogue.
pub fn earlier_place(work: &Work, block: &BlockId, at: Seq) -> Result<Option<Seq>, Unreadable> {
    let Some(key) = work.content(block, at)? else {
        return Ok(None);
    };
    let place = key
        .strip_prefix("words/")
        .and_then(|reference| reference.split_once('/'));
    // default: only an exact reference to a place is a carried owner message. The delivery reader reports bad references.
    Ok(place.and_then(|(place, _)| place.parse().ok()).map(Seq))
}

enum OwnerMessage<'a> {
    Message(&'a Talked),
    Earlier { name: String, at: Seq, text: Arc<str> },
}

fn referenced<'w>(work: &'w Work, block: &BlockId, at: Seq) -> Result<OwnerMessage<'w>, String> {
    let missing = || format!("missing message reference for {block} at {}", at.0);
    let key = work.content(block, at)?.ok_or_else(missing)?;
    if let Some(reference) = key.strip_prefix("words/") {
        let (place, name) = reference.split_once('/').ok_or_else(missing)?;
        let place = Seq(place
            .parse()
            .map_err(|e| format!("invalid words reference {reference}: {e}"))?);
        let writes = &work.records.written;
        let index = writes.partition_point_held(|w| w.at < place);
        let source = writes
            .get(index)
            .filter(|w| w.at == place && w.at < at)
            .ok_or_else(missing)?;
        let text = work.content(&source.block, place)?.ok_or_else(missing)?;
        let name = name.to_string();
        return Ok(OwnerMessage::Earlier { name, at: place, text });
    }
    let n = key
        .strip_prefix("message/")
        .ok_or_else(missing)?
        .parse()
        .map_err(|e| format!("invalid message number for {block} at {}: {e}", at.0))?;
    work::talk::message(work, n)
        .map(OwnerMessage::Message)
        .ok_or_else(|| format!("missing message {n} for {block} at {}", at.0))
}

/// The latest version of a line's input that the run had been given by this place: as it began, or put into its round
/// since. None where it was given none.
fn given_by(work: &Work, run: RunId, block: &BlockId, by: Seq) -> Option<Seq> {
    let started = work.records.started_of(run)?;
    work.records.told(started, block, Some(by))
}

/// The latest version of the line's owner messages, `block`, that the line's replies to the owner cover: of each message
/// the line sent to the owner, the latest version the run that sent it had been given as it sent it. None where no
/// reply covers one.
pub fn replied_through(work: &Work, block: &BlockId, line: &str) -> Option<Seq> {
    let who = Who::Line(line.to_owned());
    (work.talked.iter())
        .filter(|m| m.who == who && m.to == Who::Owner)
        .filter_map(|m| match work.acted_for(m.at).map(|a| &a.by) {
            Some(work::Actor::Line { run, .. }) => given_by(work, *run, block, m.at),
            _ => None,
        })
        .max()
}

/// The number of the latest of the owner's messages the run had been given by this place, which a message it sends the
/// owner answers; none where it was given none with a number.
pub fn answering(flow: &Compiled, work: &Work, run: RunId, by: Seq) -> Result<u64, String> {
    let Some(started) = work.records.started_of(run) else {
        return Ok(0);
    };
    let Some(block) = flow.flow.line_input(&started.cell, true) else {
        return Ok(0);
    };
    let Some(at) = given_by(work, run, block, by) else {
        return Ok(0);
    };
    Ok(match referenced(work, block, at)? {
        OwnerMessage::Message(m) => m.n,
        // default: words carried from a cell's own words before line inputs have no number in the item's talk.
        OwnerMessage::Earlier { .. } => 0,
    })
}

/// How a version of a line's owner messages is named to the line that owes it a reply: the message's number in the
/// item's talk, or, of words carried from a cell's own words, their cell's words and place.
pub fn named(work: &Work, block: &BlockId, at: Seq) -> Result<String, String> {
    Ok(match referenced(work, block, at)? {
        OwnerMessage::Message(m) => m.n.to_string(),
        OwnerMessage::Earlier { name, at, .. } => format!("{name} @{}", at.0),
    })
}

/// Whether the block is a line's input that no cell watches: the line's messages that ask for nothing (`fyi`). A cell
/// of the line is only given it, so a version of it starts no round.
fn asks_nothing(flow: &Compiled, block: &BlockId) -> bool {
    !flow.flow.is_words(block) && flow.flow.receivers(block).is_some_and(|cells| cells.is_empty())
}

fn given(cell: &flow::CellSpec, block: &BlockId) -> bool {
    cell.given.iter().any(|given| &given.block == block)
}

/// The line whose input the block is: the line of the cells it runs, or, where it runs none, of the cells given it.
fn line_of<'f>(flow: &'f Compiled, block: &BlockId) -> Option<&'f String> {
    let cells = flow.flow.receivers(block)?;
    let none = asks_nothing(flow, block);
    (flow.cells.iter())
        .find(|c| cells.contains(&c.id) || none && given(c, block))
        .and_then(|c| c.line.as_ref())
}

/// Takes an agent's message to a line that asks for nothing: it is kept in the talk and written into the line's input
/// no cell watches, and given to a round under way. It is no one's exchange, having no limit to count toward. Refused
/// of the owner, of a role that is no line, and of a line the work's flow gives no such input.
pub(crate) fn fyi(
    flow: &Compiled,
    work: &mut Work,
    who: Who,
    to: Who,
    after: u64,
    text: String,
    effects: &mut Vec<Effect>,
) -> Result<(), Refused> {
    let Who::Line(line) = to else {
        return Err(Refused::NoFyi);
    };
    if who == Who::Owner {
        return Err(Refused::NoFyi);
    }
    receiving(flow, work).map_err(Refused::NoOneSpokenTo)?;
    let block = (flow.blocks.keys())
        .find(|block| asks_nothing(flow, block) && line_of(flow, block) == Some(&line))
        .ok_or(Refused::NoFyi)?
        .clone();
    let n = talked(work, who, Who::Line(line), after, text)?;
    let at = write(work, &block, reference(n), None);
    put_in(flow, work, &block, at, effects)
}

/// A version of a line's input as the line is given it, through a hook or in its next round: the block's text, with the
/// header that says what to do with it. `began` is where the run it is given to began, none where it is given to no
/// run, as the tool `version` gives it. Of the owner's messages, the header is `replied` where the line's replies cover
/// the version already, else `held_back` where that run began while what holds the work back now held it, the engine's
/// pause, the item's hold or the running scope ([`decide::began_while_held_back`]), else `header`: a run begun before
/// finishes the work it began. Of an agent's, `header`, except of the architect's to a line that commits to the branch,
/// given to a run, where the block has the words: `merge_checked` where the check running, or passed and awaiting merge,
/// when it was sent has passed by the time it is given, else `merge_checking` where that check was running when it was
/// sent ([`crate::merge_check`]).
pub fn render(flow: &Compiled, work: &Work, block: &BlockId, at: Seq, began: Option<Seq>) -> Result<String, String> {
    render_for_delivery(flow, work, block, at, began, began)
}

fn render_for_delivery(
    flow: &Compiled,
    work: &Work,
    block: &BlockId,
    at: Seq,
    began: Option<Seq>,
    delivery: Option<Seq>,
) -> Result<String, String> {
    let writes = &flow.blocks[block].writes;
    let owner = flow.flow.is_words(block);
    let line = line_of(flow, block).ok_or_else(|| format!("{block} is the input of no line"))?;
    let said = referenced(work, block, at)?;
    let (sender, message, words) = match &said {
        OwnerMessage::Earlier { name, at, text } if owner => (Who::Owner, format!("{name} @{}", at.0), &**text),
        OwnerMessage::Earlier { .. } => return Err(format!("{block} cannot receive earlier owner words")),
        OwnerMessage::Message(m) => {
            if m.to != Who::Line(line.clone()) || owner != (m.who == Who::Owner) {
                return Err(format!("message {} does not belong to {block}", m.n));
            }
            (m.who.clone(), m.n.to_string(), m.text.as_str())
        }
    };
    let held_back = |began| decide::began_while_held_back(decide::held_back_since(&flow.flow, &work.records), began);
    let mut key = match owner {
        true if replied_through(work, block, line) >= Some(at) => REPLIED,
        true if began.is_some_and(held_back) => HELD_BACK,
        _ => HEADER,
    };
    if sender == Who::Architect
        && writes.get("merge_checked").is_some()
        && let Some(delivery) = delivery
        && (flow.cells.iter()).any(|cell| cell.line.as_deref() == Some(line) && !cell.reads_only && !cell.follows_main)
    {
        use crate::merge_check::Status;
        key = match crate::merge_check::before_edit(flow, work, at, delivery).map_err(|why| why.to_string())? {
            Some(Status::Running) => "merge_checking",
            Some(Status::Passed) => "merge_checked",
            None => key,
        };
    }
    let header = writes
        .get(key)
        .ok_or_else(|| format!("{block} gives no text `{key}`"))?;
    let header = fill(header, &[("sender", sender.name())]);
    Ok(fill(
        writes.must(crate::TEXT),
        &[
            ("sender", sender.name()),
            ("message", &message),
            ("header", &header),
            ("words", words),
        ],
    ))
}

pub(crate) fn addressed(
    flow: &Compiled,
    work: &mut Work,
    who: Who,
    line: String,
    after: u64,
    text: String,
    effects: &mut Vec<Effect>,
) -> Result<(), Refused> {
    let owner = who == Who::Owner;
    let cell = receiver_of(flow, work, &To::Line(line.clone()), owner).map_err(Refused::NoOneSpokenTo)?;
    let Some(block) = flow.flow.line_input(&cell, owner) else {
        return Err(Refused::NoOneSpokenTo(NoOne::NoneOfTheLine(line)));
    };
    let exchange = (!owner).then(|| decide::Exchange {
        sender: who.name().to_string(),
        recipient: line.clone(),
    });
    let n = talked(work, who, Who::Line(line), after, text)?;
    let block = block.clone();
    let at = write(work, &block, reference(n), exchange);
    put_in(flow, work, &block, at, effects)?;
    Ok(())
}

/// Gives the version just written at this place of a block put into a round under way ([`decide::Flow::puts_in`]) to
/// the round under way of each cell it runs, through its carrier after the round's next use of a tool
/// ([`Effect::Tell`]): of a line's input as the line is given it ([`render`]), of any other block as it was written. A
/// round that does not hold the version before it is given none, so that a round never holds a later message without an
/// earlier one. Of messages that ask for nothing, which run no cell and of which a round is given only the latest, each
/// goes to the round under way of each cell given the block, whatever that round holds. And while the work is paused
/// only the owner's messages are given. The limit of an exchange withholds nothing from a round under way, which
/// something else has paid for.
pub(crate) fn put_in(
    flow: &Compiled,
    work: &Work,
    block: &BlockId,
    at: Seq,
    effects: &mut Vec<Effect>,
) -> Result<(), Refused> {
    if !flow.flow.puts_in(block) {
        return Ok(());
    }
    let owner = flow.flow.is_words(block);
    if !owner && decide::paused(&work.records) {
        return Ok(());
    }
    let number = (work.records.number(block, at)).expect("a version written has a number among its block's");
    let before = work.records.place(block, number - 1);
    let fyi = asks_nothing(flow, block);
    let cells = (flow.flow.cells().iter().zip(&flow.cells)).filter(|(cell, spec)| match fyi {
        true => given(spec, block),
        false => cell.runs_on.contains(block),
    });
    for (cell, _) in cells {
        let Some(run) = work.run_under_way(&cell.id) else {
            continue;
        };
        let Some(started) = work.records.started_of(run) else {
            continue;
        };
        if !fyi && work.records.told(started, block, None) != before {
            continue;
        }
        let line = flow.flow.receivers(block).is_some();
        let entry = match line {
            true => render_for_delivery(flow, work, block, at, Some(started.at), Some(work.tick()))
                .map_err(Refused::Unreadable)?,
            false => written_content(work, block, at)?,
        };
        effects.push(tell(run, block, number, entry, at));
    }
    Ok(())
}

/// What a version that was written says.
fn written_content(work: &Work, block: &BlockId, at: Seq) -> Result<String, Refused> {
    let content = work.content(block, at)?;
    let content = content.ok_or_else(|| Refused::Unreadable(format!("{block} at {} has no content", at.0)))?;
    Ok(content.to_string())
}

/// Takes the owner's words to a line or a cell: the owner's message to the line of the cell [`receiver`] chooses, after
/// the latest message of the item's talk, as the owner's item window sends them (decision the-owner-speaks-to-a-line);
/// or why no cell can take them.
pub(crate) fn said(
    flow: &Compiled,
    work: &mut Work,
    to: To,
    words: String,
    effects: &mut Vec<Effect>,
) -> Result<(), Refused> {
    let cell = receiver(flow, work, &to).map_err(Refused::NoOneSpokenTo)?;
    let line = (flow.cells[flow.flow.place(&cell).expect("the receiver is a cell of the flow")]
        .line
        .clone())
    .expect("a cell that takes its line's owner messages has a line");
    let after = work::talk::latest(work);
    addressed(flow, work, Who::Owner, line, after, words, effects)
}

fn tell(run: RunId, block: &BlockId, number: u64, entry: String, at: Seq) -> Effect {
    let telling = Telling {
        entry,
        block: block.clone(),
        number,
        versions: vec![(block.clone(), at)],
        hurry: false,
    };
    Effect::Tell {
        run,
        telling: Box::new(telling),
    }
}

/// Begins to tell the round of the run, which is under way, to hand in what it has now, for this version of a block the
/// owner wrote to turn to a cell before the run's: records that it is told, which the walk reads so that a round is
/// told once for a version, and gives its carrier the version to hand to the round after its next use of a tool
/// ([`Effect::Tell`]). The round is put the version only once its carrier says it was given it ([`heard`]).
pub(crate) fn hurry(
    flow: &Compiled,
    work: &mut Work,
    run: RunId,
    block: BlockId,
    version: Seq,
    effects: &mut Vec<Effect>,
) -> Result<(), Refused> {
    let at = work.tick();
    work.records.push_hurried(Hurried {
        run,
        block: block.clone(),
        version,
        at,
    });
    // Acknowledge the interrupt by version so that the return can omit unfinished work. Only
    // the addressee gets the body of a message. Formal decisions still reach every line.
    let entry = if flow.flow.is_words(&block) {
        String::new()
    } else {
        written_content(work, &block, version)?
    };
    let number = (work.records.number(&block, version)).expect("a version written has a number among its block's");
    let telling = Telling {
        entry,
        block: block.clone(),
        number,
        versions: vec![(block, version)],
        hurry: true,
    };
    effects.push(Effect::Tell {
        run,
        telling: Box::new(telling),
    });
    Ok(())
}

/// Puts into the round of the run that is under way these versions, which the engine gave its carrier to tell the
/// round ([`Effect::Tell`]) and the carrier says the round was given; or why they cannot be: no round of the run is
/// under way, or one of them is no version of a block that turns to a cell or is put into a round. Of a run abandoned
/// meanwhile, whose round is being stopped, they are put in all the same, so that its session is known to hold them;
/// its return is dropped, and they stay new to the cell. A version put into the run already is not put in again, as
/// where the round is given again after the process of the engine that said it ended, and its carrier says it again
/// from what the round's hook kept.
pub(crate) fn heard(
    flow: &Compiled,
    work: &mut Work,
    run: RunId,
    versions: Vec<(BlockId, Seq)>,
) -> Result<(), Refused> {
    // The run's rounds, its finish, the versions and what was put in to it, each as the index kept of the records finds
    // it.
    let r = &work.records;
    if !r.run_unended(run) || r.run_finished(run) {
        return Err(Refused::NoRoundUnderWay(run));
    }
    for (block, version) in &versions {
        let turning = flow.flow.interrupts(block) || flow.flow.puts_in(block);
        let written = r.written_at(block, *version).is_some();
        if !turning || !written {
            return Err(Refused::NoSuchBlock(block.clone()));
        }
    }
    for (block, version) in versions {
        let put = |p: &&PutIn| p.block == block && p.version == version;
        if work.records.put_in_of(run).iter().any(put) {
            continue;
        }
        let at = work.tick();
        work.records.push_put_in(PutIn {
            adopted_main: false,
            run,
            block,
            version,
            at,
        });
    }
    Ok(())
}

/// Writes a version of the block with this content, as the engine's source of the owner's words, and gives its place.
fn write(work: &mut Work, block: &BlockId, content: String, exchange: Option<decide::Exchange>) -> Seq {
    let at = work.tick();
    let empty = decide::holds_nothing(None, &content);
    work.contents.insert((block.clone(), at), content.into());
    work.records.push_written(Written {
        block: block.clone(),
        by: Outsider::Outside,
        matters: true,
        value: None,
        empty,
        said_to: None,
        exchange,
        at,
    });
    at
}
