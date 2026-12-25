//! The check of a waiting work before its turn: where a project's declaration names workflows to run on waiting works
//! (`ci.full.precheck`), the driver asks the engine's cell that watches the block here to check each work that waits, on
//! top of the works being checked, and to send it back where it failed once those have landed (decision
//! a-waiting-work-is-checked-on-top-of-the-lot-being-checked). An empty version withdraws what was asked.

use decide::Seq;
use store::WorkNumber;
use work::{Unreadable, Work};

use flow::Compiled;

/// The source of the block the driver writes into a waiting work.
pub const PRECHECK: &str = "precheck";

/// The source of the block of the work's head.
const HEAD_SOURCE: &str = "head";

/// The engine's act that carries out what the block asks.
const ACT: &str = "precheck";

/// The value of the choice the act hands in of a run that failed.
const RED: &str = "red";

/// The places in the block's texts.
const HEAD: &str = "head";
const BASE: &str = "base";
const WORK: &str = "work";

/// The words of the block: what asks for a run, what asks to send the work back, one work beneath, and none beneath.
pub(crate) const RUN: &str = "run";
pub(crate) const DELIVER: &str = "deliver";
pub(crate) const ONE: &str = "one";
pub(crate) const ALONE: &str = "alone";

/// What a version of the block asks of a work: to run the check, or to send it back on what a run of it found, of its
/// head on top of these works, each with its head; none beneath where on main itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ask {
    pub deliver: bool,
    pub head: String,
    pub base: Vec<(WorkNumber, String)>,
}

/// What the driver reads of a work's earlier asks and what came of them.
#[derive(Clone, Debug, Default)]
pub(crate) struct Stood {
    /// The work's head, as its latest version of the flow's head says it.
    pub head: Option<String>,
    /// The latest ask, where nothing has answered it yet: a run with no result, or a delivery the check's block does not
    /// say yet.
    pub open: Option<Ask>,
    /// Every run asked for that has a result, and the one open: a run withdrawn before it had one is asked again.
    pub asked: Vec<Ask>,
    /// The run that failed, of the work's head, that nothing has been asked to send it back on yet.
    pub red: Option<Ask>,
}

impl Stood {
    /// Whether a run is asked for and has no result.
    pub fn running(&self) -> bool {
        self.open.as_ref().is_some_and(|ask| !ask.deliver)
    }
}

/// The block of the flow whose source is [`PRECHECK`], with its definition, where the flow has one.
pub fn block_of(flow: &Compiled) -> Option<(&decide::BlockId, &flow::Block)> {
    (flow.blocks.iter()).find(|(_, b)| b.writers.outside.as_deref() == Some(PRECHECK))
}

/// Whether the block of [`PRECHECK`] can be read back as the driver writes it.
pub fn readable(declared: &flow::Block) -> bool {
    let holds = |key: &str| {
        (declared.writes.get(key)).is_some_and(|text| {
            text.split_once("{head}")
                .is_some_and(|(_, rest)| rest.contains("{base}"))
        })
    };
    let one = (declared.writes.get(ONE)).is_some_and(|one| one.contains("{work}") && one.contains("{head}"));
    declared.values.is_none()
        && declared.writers.cells.is_empty()
        && holds(RUN)
        && holds(DELIVER)
        && one
        && (declared.writes.get(ALONE)).is_some_and(|alone| !alone.is_empty())
        && (declared.writes.get(crate::BETWEEN)).is_some_and(|between| !between.is_empty())
}

/// The works beneath, in the words of the block.
fn said_base(declared: &flow::Block, base: &[(WorkNumber, String)]) -> String {
    if base.is_empty() {
        return declared.writes.must(ALONE).to_string();
    }
    let works: Vec<String> = (base.iter())
        .map(|(work, head)| flow::agents::fill(declared.writes.must(ONE), &[(WORK, &work.to_string()), (HEAD, head)]))
        .collect();
    works.join(declared.writes.must(crate::BETWEEN))
}

/// The works beneath as the act says them; empty where the flow has no block.
pub fn base_said(flow: &Compiled, base: &[(WorkNumber, String)]) -> String {
    // default: a flow with no block asks for no run, so nothing is said of one.
    block_of(flow).map_or_else(String::new, |(_, declared)| said_base(declared, base))
}

/// What the block says of this ask.
fn content(declared: &flow::Block, ask: &Ask) -> String {
    let text = declared.writes.must(if ask.deliver { DELIVER } else { RUN });
    flow::agents::fill(text, &[(HEAD, &ask.head), (BASE, &said_base(declared, &ask.base))])
}

/// The ask a text of the block says, read back as [`content`] wrote it; none where it is not so written, as the empty
/// version that withdraws one is not.
fn read(declared: &flow::Block, content: &str) -> Option<Ask> {
    let parts = |key: &str| {
        let text = declared.writes.get(key)?;
        let head = flow::agents::filled_place(text, content, HEAD)?;
        let base = flow::agents::filled_place(text, content, BASE)?;
        Some((head.to_string(), base))
    };
    let (deliver, (head, base)) = match parts(DELIVER) {
        Some(parts) => (true, parts),
        None => (false, parts(RUN)?),
    };
    let base = if base == declared.writes.must(ALONE) {
        Vec::new()
    } else {
        let one = declared.writes.must(ONE);
        (base.split(declared.writes.must(crate::BETWEEN)))
            .map(|said| {
                let work = flow::agents::filled_place(one, said, WORK)?;
                let head = flow::agents::filled_place(one, said, HEAD)?;
                // default: a part that names no work makes the text no ask the driver wrote, which reads as none.
                let number = work.strip_prefix('W')?.parse().ok().map(WorkNumber)?;
                Some((number, head.to_string()))
            })
            .collect::<Option<Vec<_>>>()?
    };
    Some(Ask { deliver, head, base })
}

/// The content of the block's latest version; none where there is none.
fn latest(work: &Work, block: &decide::BlockId) -> Result<Option<(Seq, String)>, Unreadable> {
    let Some(at) = decide::latest_version(&work.records, block, None) else {
        return Ok(None);
    };
    Ok(work.content(block, at)?.map(|content| (at, content.to_string())))
}

/// What the latest version of the work's block of [`PRECHECK`] asks: none where its flow has no such block, no version
/// was written, or the latest withdraws it.
pub fn asked(flow: &Compiled, work: &Work) -> Result<Option<Ask>, Unreadable> {
    let Some((block, declared)) = block_of(flow) else {
        return Ok(None);
    };
    Ok(latest(work, block)?.and_then(|(_, content)| read(declared, &content)))
}

/// The two blocks the act writes: the choice of what came of a run, and the check's.
fn outputs(flow: &Compiled) -> Option<(&decide::BlockId, &decide::BlockId)> {
    let cell = (flow.cells.iter()).find(|cell| cell.act.as_deref() == Some(ACT))?;
    let place = flow.flow.place(&cell.id)?;
    let of = |valued: bool| {
        (flow.flow.cells()[place].outputs.iter())
            .find(|output| flow.blocks.get(*output).is_some_and(|b| b.values.is_some() == valued))
    };
    Some((of(true)?, of(false)?))
}

/// What the latest run of the work found, where it failed: the text the check's block says as the work is sent back.
pub fn found(flow: &Compiled, work: &Work) -> Result<Option<String>, Unreadable> {
    let Some((run, _)) = outputs(flow) else {
        return Ok(None);
    };
    let versions = decide::versions_of_blocks(&work.records, std::slice::from_ref(run));
    let red =
        (versions.get(run).and_then(|versions| versions.last())).filter(|latest| latest.value.as_deref() == Some(RED));
    let Some(red) = red else {
        return Ok(None);
    };
    Ok(work.content(run, red.at)?.map(|content| content.to_string()))
}

/// What the work's records say of the checks before its turn ([`Stood`]).
pub(crate) fn stood(flow: &Compiled, work: &Work) -> Result<Stood, Unreadable> {
    let (Some((block, declared)), Some((run, check))) = (block_of(flow), outputs(flow)) else {
        return Ok(Stood::default());
    };
    let head_block = (flow.blocks.iter()).find(|(_, b)| b.writers.outside.as_deref() == Some(HEAD_SOURCE));
    let head = match head_block {
        Some((block, _)) => latest(work, block)?.map(|(_, content)| content.trim().to_string()),
        None => None,
    };
    let blocks = [block.clone(), run.clone(), check.clone()];
    let versions = decide::versions_of_blocks(&work.records, &blocks);
    // default: a block never written has no version.
    let of = |block: &decide::BlockId| versions.get(block).map(Vec::as_slice).unwrap_or_default();
    let mut asks: Vec<(Seq, Option<Ask>)> = Vec::new();
    for version in of(block) {
        let ask = work
            .content(block, version.at)?
            .and_then(|content| read(declared, &content));
        asks.push((version.at, ask));
    }
    let answered = |at: Seq, ask: &Ask| {
        let by = if ask.deliver { check } else { run };
        of(by).iter().any(|version| version.at > at)
    };
    let open = (asks.last()).and_then(|(at, ask)| ask.as_ref().filter(|ask| !answered(*at, ask)).cloned());
    // The latest result of a run answers the latest run asked for before it.
    let red = (of(run).last())
        .filter(|result| result.value.as_deref() == Some(RED))
        .and_then(|result| {
            (asks.iter().rev())
                .filter(|(at, _)| *at < result.at)
                .find_map(|(_, ask)| ask.as_ref().filter(|ask| !ask.deliver))
        })
        .filter(|red| head.as_deref() == Some(red.head.as_str()))
        .filter(|red| {
            !(asks.iter()).any(|(_, ask)| {
                (ask.as_ref()).is_some_and(|ask| ask.deliver && ask.head == red.head && ask.base == red.base)
            })
        })
        .cloned();
    let has_result = |at: Seq, until: Option<Seq>| {
        (of(run).iter()).any(|result| result.at > at && until.is_none_or(|until| result.at < until))
    };
    let nexts: Vec<Option<Seq>> = (asks.iter().skip(1).map(|(at, _)| Some(*at))).chain([None]).collect();
    let asked = (asks.into_iter().zip(nexts))
        .filter(|((at, _), next)| next.is_none() || has_result(*at, *next))
        .filter_map(|((_, ask), _)| ask.filter(|ask| !ask.deliver))
        .collect();
    Ok(Stood { head, open, asked, red })
}

/// The write of a version of the block that asks this, or, given none, that withdraws what was asked; none where the
/// flow has no such block.
pub(crate) fn write(flow: &Compiled, ask: Option<&Ask>) -> Option<engine::Event> {
    let (block, declared) = block_of(flow)?;
    Some(engine::Event::Wrote {
        block: block.clone(),
        by: decide::Outsider::Outside,
        // default: an empty version withdraws what the one before it asked.
        content: ask.map(|ask| content(declared, ask)).unwrap_or_default(),
        matters: true,
        value: None,
    })
}

#[cfg(test)]
mod tests {
    use flow::{Has, Source, compile};

    use super::*;

    /// A flow of the one cell that checks a waiting work, which is all that [`stood`] reads of a flow.
    fn flow() -> Compiled {
        let flow = r#"
            name = "waiting"
            order = ["before"]
            [limits]
            runs = 5
            returns = 2
            calls = 3
            leaves = 3
        "#;
        let before = r#"
            title = "Before the turn"
            kind = "engine"
            act = "precheck"
            watches = ["precheck"]
            outputs = ["precheck_run", "found"]
        "#;
        let source = Source {
            flow: flow.to_string(),
            cells: test_support::texts(&[("before", before)]),
            files: test_support::texts(&[
                (&flow::waits_file(), include_str!("../../../flow/agents/waits.toml")),
                ("lines/main.toml", ""),
                ("blocks/head.toml", "from = \"head\"\nshown = true\n"),
                (
                    "blocks/precheck.toml",
                    "from = \"precheck\"\nstops_acts = true\n\
                     writes = { run = \"Check {head} on {base}.\", deliver = \"Send {head} back on {base}.\", \
                     one = \"{work} at {head}\", alone = \"main\", between = \", \" }\n",
                ),
                (
                    "blocks/precheck_run.toml",
                    "values = [\"green\", \"red\", \"none\"]\nshown = true\n",
                ),
                ("blocks/found.toml", "shown = true\n"),
            ]),
        };
        let has = Has {
            sources: [PRECHECK.to_string(), HEAD_SOURCE.to_string()].into(),
            acts: [ACT.to_string()].into(),
            ..Has::default()
        };
        compile(&source, &has).expect("the flow compiles")
    }

    fn wrote(work: &mut Work, event: engine::Event) {
        let engine::Event::Wrote {
            block,
            by,
            content,
            matters,
            value,
        } = event
        else {
            panic!("a write: {event:?}");
        };
        engine::write_version(work, &block, by, content, matters, value);
    }

    fn outside(work: &mut Work, block: &str, content: &str, value: Option<&str>) {
        wrote(
            work,
            engine::Event::Wrote {
                block: block.into(),
                by: decide::Outsider::Outside,
                content: content.to_string(),
                matters: true,
                value: value.map(str::to_string),
            },
        );
    }

    // What has been asked is read from the work's records alone, so that a driver opened anew does not ask it again
    // (principle state-from-records). Fails where a run with a result is not among those asked.
    #[test]
    fn a_run_with_a_result_stays_asked_as_the_records_are_read_afresh() {
        let flow = flow();
        let mut work = Work::default();
        outside(&mut work, "head", "h3", None);
        let ask = Ask {
            deliver: false,
            head: "h3".to_string(),
            base: vec![(WorkNumber(1), "h1".to_string())],
        };
        wrote(&mut work, write(&flow, Some(&ask)).expect("the flow has the block"));
        outside(&mut work, "precheck_run", "It passed.", Some("green"));
        let stood = stood(&flow, &work).expect("the records are read");
        assert_eq!((stood.open, stood.asked, stood.red), (None, vec![ask], None));
    }
}
