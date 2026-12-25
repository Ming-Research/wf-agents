//! The early run of the lot that follows the one that has the turn: where a project's declaration names workflows to
//! run ahead (`ci.full.ahead`), the driver writes, as it gives the turn to a new lot, the works of both into the first
//! work of the lot that would follow whose check before its turn is not running, and asks nothing where each one's is
//! (decision the-next-lots-slowest-checks-start-early). The engine's cell that watches the block starts the runs, and
//! the check of that lot waits for one of what it checks. Where what is checked next is no longer what was written, the
//! driver writes an empty version, at which the cell cancels its runs; it waits to write it while that work's check
//! before its turn runs.

use store::WorkNumber;
use work::{Unreadable, Work};

use flow::Compiled;

/// The source of the block the driver writes into a work of the next lot.
pub const AHEAD: &str = "ahead";

/// The place in the block's text that the works of the lot that has the turn fill.
const WORKS: &str = "works";

/// The place in the block's text that the works of the next lot fill.
pub const NEXT: &str = "next";

/// What a version of the block of [`AHEAD`] asks: the lot that has the turn, and the lot that follows, to be run ahead.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ahead {
    pub turn: Vec<WorkNumber>,
    pub next: Vec<WorkNumber>,
}

/// The block of the flow whose source is [`AHEAD`], with its definition, where the flow has one.
pub fn block_of(flow: &Compiled) -> Option<(&decide::BlockId, &flow::Block)> {
    (flow.blocks.iter()).find(|(_, b)| b.writers.outside.as_deref() == Some(AHEAD))
}

/// The three parts of the text of the block around the places the two lists fill, where the text holds each once, the
/// works that have the turn first.
fn around(declared: &flow::Block) -> Option<(&str, &str, &str)> {
    let text = declared.writes.get(crate::TEXT)?;
    let (before, rest) = text.split_once(&format!("{{{WORKS}}}"))?;
    let (middle, after) = rest.split_once(&format!("{{{NEXT}}}"))?;
    (!middle.is_empty()).then_some((before, middle, after))
}

/// Whether the block of [`AHEAD`] can be read back as the driver writes it.
pub fn readable(declared: &flow::Block) -> bool {
    declared.values.is_none()
        && declared.writers.cells.is_empty()
        && around(declared).is_some()
        && (declared.writes.get(crate::BETWEEN)).is_some_and(|between| !between.is_empty())
}

/// What the block says of these lists, in the words its definition gives.
pub fn content(declared: &flow::Block, ahead: &Ahead) -> String {
    let between = declared.writes.must(crate::BETWEEN);
    let said = |list: &[WorkNumber]| {
        let works: Vec<String> = list.iter().map(WorkNumber::to_string).collect();
        works.join(between)
    };
    flow::agents::fill(
        declared.writes.must(crate::TEXT),
        &[(WORKS, &said(&ahead.turn)), (NEXT, &said(&ahead.next))],
    )
}

/// The lists a text of the block says, read back as [`content`] wrote them; none where it is not so written, as the
/// empty version that withdraws them is not.
pub fn read(declared: &flow::Block, content: &str) -> Option<Ahead> {
    let (before, middle, after) = around(declared)?;
    let between = declared.writes.get(crate::BETWEEN)?;
    let (turn, next) = (content.strip_prefix(before)?.strip_suffix(after)?).split_once(middle)?;
    let list = |said: &str| -> Option<Vec<WorkNumber>> {
        (said.split(between))
            // default: a part that is no work's number makes the text no list the driver wrote, which reads as none.
            .map(|work| work.strip_prefix('W')?.parse().ok().map(WorkNumber))
            .collect()
    };
    Some(Ahead {
        turn: list(turn)?,
        next: list(next)?,
    })
}

/// What the latest version of the work's block of [`AHEAD`] asks: none where its flow has no such block, no version
/// was written, or the latest withdraws it.
pub fn asked(flow: &Compiled, work: &Work) -> Result<Option<Ahead>, Unreadable> {
    let Some((block, declared)) = block_of(flow) else {
        return Ok(None);
    };
    let Some(latest) = decide::latest_version(&work.records, block, None) else {
        return Ok(None);
    };
    Ok((work.content(block, latest)?).and_then(|content| read(declared, &content)))
}

/// The write of a version of the block that asks this, or, given none, that withdraws what was asked; none where the
/// flow has no such block.
pub(crate) fn write(flow: &Compiled, ahead: Option<&Ahead>) -> Option<engine::Event> {
    let (block, declared) = block_of(flow)?;
    Some(engine::Event::Wrote {
        block: block.clone(),
        by: decide::Outsider::Outside,
        // default: an empty version withdraws what the one before it asked.
        content: ahead.map(|ahead| content(declared, ahead)).unwrap_or_default(),
        matters: true,
        value: None,
    })
}
