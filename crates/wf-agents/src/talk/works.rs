//! The commands on one work: `show`, `text`, the acts on it (pause, resume, cancel, answer) and `clear`.

use std::net::SocketAddr;

use flow::agents::sentence;
use hyper::Method;
use web::record::{Entry, RecordPart};
use web::works::{
    Act, Back, Block, CellState, Dependency, Earlier, Ends, FirstItem, Halt, Message, Now, QuestionPage, Region, Run,
    Said, SessionWhy, SpokenTo, Step, StepsPart, VersionPage, Warned, WorkPage, Writer,
};

use super::present;
use super::said::{
    Fit, PARAGRAPH, architect_name, call_past, continues_words, cost_past, duration, first_line, item_changed, level,
    project, session_name, spent, time_past, utc, who,
};
use super::{LISTED, clock, encoded, item_number, send, warned, work_number};

/// The text of the item's blocks.
pub(super) async fn ask_text(
    address: SocketAddr,
    item: u64,
    block: Option<String>,
    whole: bool,
) -> Result<String, String> {
    // The item's work, as the item's row of its graph names it: the list of every item is not read for one.
    let graph: web::plan::Graph = send(
        address,
        Method::GET,
        &format!("/api/v1/plan/graph/{item}?depth=1"),
        None::<&()>,
    )
    .await?;
    let work = graph.item.work;
    let page: WorkPage = send(address, Method::GET, &format!("/api/v1/works/{work}"), None::<&()>).await?;
    let mut texts = Vec::new();
    for (name, version) in texts_of(&page, block.as_deref())? {
        let path = format!("/api/v1/works/{work}/versions/{}/{version}", encoded(&name));
        let version: VersionPage = send(address, Method::GET, &path, None::<&()>).await?;
        texts.push((name, version.content));
    }
    Ok(text_said(item, &page, &texts, whole, block.is_some()))
}

/// The backgrounds of a project's items that have not ended, a page of them.
pub(super) async fn ask_item_texts(address: SocketAddr, project: String, from: Option<u64>) -> Result<String, String> {
    // default: with no item named to begin at, the first page is asked for.
    let from_said = from.map_or_else(String::new, |from| format!("&from={from}"));
    let path = format!("/api/v1/item-texts?project={}{from_said}", encoded(&project));
    let page: web::item_texts::ItemTexts = send(address, Method::GET, &path, None::<&()>).await?;
    Ok(item_texts_said(&project, &page))
}

fn item_texts_said(project: &str, page: &web::item_texts::ItemTexts) -> String {
    let mut lines = Vec::new();
    for item in &page.items {
        let number = item_number(item.item);
        lines.push(format!("{number} {}", item.title));
        if !item.on.is_empty() {
            let on: Vec<String> = item.on.iter().map(|on| item_number(*on).to_string()).collect();
            lines.push(format!("Depends on {}.", on.join(", ")));
        }
        if let Some(why) = &item.unreadable {
            lines.push(format!("Its background cannot be read: {why}."));
        } else if item.background.is_empty() {
            lines.push("It has no background.".to_string());
        } else {
            lines.push(item.background.clone());
        }
        if let Some(chars) = item.cut {
            lines.push(format!(
                "Cut: {chars} characters in all; the whole: wf-agents text {} background --whole",
                item.item
            ));
        }
        lines.push(String::new());
    }
    lines.push(match page.next {
        Some(next) => format!("Next: wf-agents text --project {project} --from {next}"),
        None if page.items.is_empty() => format!("No item of the project {project} here has not ended."),
        None => "That is the last page.".to_string(),
    });
    lines.join("\n")
}

/// What of a work [`ask_show`] gives: the whole work, or one part of it from a place or a time, or one question.
#[derive(Default)]
pub(super) struct Of {
    pub part: Option<Part>,
    /// The place in the questions to give them from.
    pub from: Option<usize>,
    /// The place of the history to give the runs or the sessions back from.
    pub before: Option<u64>,
    /// The time to give what happened to the item back from.
    pub before_time: Option<u64>,
    /// The name of the one question to give whole.
    pub name: Option<String>,
}

/// One work, or one part of it. The work's history is read from the engine a part at a time: as far back as the latest
/// [`SHOWN`] runs, or, for its runs or its sessions alone, the [`LISTED`] before the place asked for or the latest, each
/// read stopping after [`PARTS_READ`] parts; and its item's record a page at a time: the latest [`SHOWN`] entries, or,
/// for what happened to the item alone, the [`LISTED`] before the time asked for (`before_time`) or the latest.
pub(super) async fn ask_show(address: SocketAddr, work: u64, of: Of, whole: bool) -> Result<String, String> {
    let Of {
        part,
        from,
        before,
        before_time,
        name,
    } = of;
    match (part, from, before.or(before_time)) {
        (part, _, _) if name.is_some() && part != Some(Part::Questions) => {
            return Err("`--name` gives one question whole: use it with the part `questions` alone.".to_string());
        }
        (Some(Part::Runs | Part::Sessions), Some(_), _) => {
            return Err(
                "The runs and the sessions of a work are given back from a place, the latest first: use `--before \
                 PLACE`, not `--from`."
                    .to_string(),
            );
        }
        (Some(Part::Runs | Part::Sessions), _, _) if before_time.is_some() => {
            return Err(
                "The runs and the sessions of a work are given back from a place of its history, not from a time: use \
                 `--before PLACE`, not `--before-time`."
                    .to_string(),
            );
        }
        (Some(Part::History), _, _) if from.is_some() || before.is_some() => {
            return Err(
                "What happened to a work's item is given back from a time, the latest first: use `--before-time \
                 TIME`."
                    .to_string(),
            );
        }
        (Some(Part::Questions), _, Some(_)) => {
            return Err(
                "The questions of a work are given from a place counted from the first: use `--from N`, not \
                 `--before`."
                    .to_string(),
            );
        }
        _ => {}
    }
    let fetch = move |before: u64| async move {
        let path = format!("/api/v1/works/{work}/steps?before={before}");
        send::<StepsPart, ()>(address, Method::GET, &path, None).await
    };
    let path = format!("/api/v1/works/{work}");
    // default: `from` is optional on the command line and the first row is where none is given.
    let from = from.unwrap_or(1);
    match part {
        Some(Part::Runs) => back_from(address, work, Placed::Runs, before, fetch).await,
        Some(Part::Sessions) => back_from(address, work, Placed::Sessions, before, fetch).await,
        Some(Part::History) => {
            let before = before_time;
            let path = match before {
                Some(before) => format!("/api/v1/works/{work}/record?before={before}&count={LISTED}"),
                None => format!("/api/v1/works/{work}/record?count={LISTED}"),
            };
            let record: RecordPart = send(address, Method::GET, &path, None::<&()>).await?;
            Ok(show_record(work, &record, before))
        }
        Some(Part::Questions) => {
            let page: WorkPage = send(address, Method::GET, &path, None::<&()>).await?;
            match name {
                Some(name) => show_question(work, &page, &name),
                None => Ok(show_part(work, Part::Questions, &question_entries(&page), from)),
            }
        }
        None => {
            let mut page: WorkPage = send(address, Method::GET, &path, None::<&()>).await?;
            let latest = format!("/api/v1/works/{work}/record?count={SHOWN}");
            let record: RecordPart = send(address, Method::GET, &latest, None::<&()>).await?;
            let first = StepsPart {
                steps: std::mem::take(&mut page.steps),
                blocks: std::mem::take(&mut page.blocks),
                earlier: page.earlier.take(),
            };
            let read = read_back(first, |steps| placed_of(steps, Placed::Runs) >= SHOWN, fetch).await?;
            (page.steps, page.blocks, page.earlier) = (read.steps, read.blocks, read.earlier);
            Ok(match whole {
                true => show_as(&page, &record, clock(), Fit::Whole),
                false => show(&page, &record, clock()),
            })
        }
    }
}

/// The runs or the sessions of a work given back from before a place, or its latest, read back by `fetch` as far as
/// [`LISTED`] of them.
async fn back_from<F, R>(
    address: SocketAddr,
    work: u64,
    back: Placed,
    before: Option<u64>,
    fetch: F,
) -> Result<String, String>
where
    F: FnMut(u64) -> R,
    R: std::future::Future<Output = Result<StepsPart, String>>,
{
    let path = match before {
        Some(before) => format!("/api/v1/works/{work}/steps?before={before}"),
        None => format!("/api/v1/works/{work}/steps"),
    };
    let first: StepsPart = send(address, Method::GET, &path, None::<&()>).await?;
    let read = read_back(first, |steps| placed_of(steps, back) >= LISTED, fetch).await?;
    Ok(show_steps(work, back, &read.steps, read.earlier.as_ref(), before))
}

/// The most parts of a work's history one command reads: a work with few runs or sessions among many other steps is
/// not read back to its start for them, and what was not read is said with the command that reads on.
const PARTS_READ: usize = 10;

/// The work's history read from this part back, a part before the oldest read at a time as `fetch` reads the part
/// before a place, until `enough` holds of what was read, nothing comes before it, or [`PARTS_READ`] parts were read:
/// the steps, each once, in the order of their places, a run still open read twice kept as the first read gave it, that
/// of the later part of the history; the versions the parts name ([`blocks_joined`]); and what comes before the oldest
/// part read, with what the rows of every part read read from before it ([`earlier_joined`]).
async fn read_back<F, R>(first: StepsPart, enough: impl Fn(&[Step]) -> bool, mut fetch: F) -> Result<StepsPart, String>
where
    F: FnMut(u64) -> R,
    R: std::future::Future<Output = Result<StepsPart, String>>,
{
    let mut read = first;
    for _ in 1..PARTS_READ {
        let Some(before) = read.earlier.as_ref().map(|earlier| earlier.before) else {
            break;
        };
        if enough(&read.steps) {
            break;
        }
        let part = fetch(before).await?;
        let earlier = earlier_joined(read.earlier, part.earlier, &part.steps);
        let mut steps: Vec<Step> = (part.steps.into_iter())
            .filter(|step| !read.steps.iter().any(|held| held.at() == step.at()))
            .collect();
        steps.append(&mut read.steps);
        steps.sort_by_key(Step::at);
        read = StepsPart {
            steps,
            blocks: blocks_joined(read.blocks, part.blocks),
            earlier,
        };
    }
    Ok(read)
}

/// How long the version is, as a line of the terminal says it; of one that cannot be read, that it cannot, and why.
fn characters(version: &web::works::Version) -> String {
    match (version.chars, &version.unreadable) {
        (Some(chars), _) => format!("{chars} characters"),
        (None, Some(why)) => why.clone(),
        (None, None) => "not counted".to_string(),
    }
}

/// The versions of a part read and of the part before it, by block in the order of their names, each version once, as
/// the later part gave it where both did; how many versions a block has and whose they are as the later part says.
fn blocks_joined(later: Vec<Block>, before: Vec<Block>) -> Vec<Block> {
    let mut joined: std::collections::BTreeMap<String, Block> =
        later.into_iter().map(|block| (block.name.clone(), block)).collect();
    for block in before {
        match joined.get_mut(&block.name) {
            Some(held) => {
                for version in block.versions {
                    if !held.versions.iter().any(|was| was.number == version.number) {
                        held.versions.push(version);
                    }
                }
                held.versions.sort_by_key(|version| version.number);
            }
            None => {
                joined.insert(block.name.clone(), block);
            }
        }
    }
    joined.into_values().collect()
}

/// What comes before a part read and the part before it, whose steps are `before_steps`, as the part before says, with
/// what the rows of both read from before them: of each cell, when its run before its first run read began, as the part
/// before says of a cell with a run in it, whose first run read is there, and as the later part says of any other; and
/// the calls each names, once. None where nothing comes before the part before.
fn earlier_joined(later: Option<Earlier>, before: Option<Earlier>, before_steps: &[Step]) -> Option<Earlier> {
    let mut before = before?;
    if let Some(later) = later {
        let ran: std::collections::BTreeSet<&str> = (before_steps.iter())
            .filter_map(|step| match step {
                Step::Run(run) => Some(run.cell.as_str()),
                _ => None,
            })
            .collect();
        for (cell, began) in later.began {
            if !ran.contains(cell.as_str()) {
                before.began.insert(cell, began);
            }
        }
        for halt in later.halts {
            if !before.halts.iter().any(|was| was.halt == halt.halt) {
                before.halts.push(halt);
            }
        }
        before.halts.sort_by_key(|halt| halt.halt);
    }
    Some(before)
}

/// Acts on a work.
pub(super) async fn ask_act(address: SocketAddr, work: u64, act: Act) -> Result<String, String> {
    let path = format!("/api/v1/works/{work}/acts");
    // Words said answer with the cell the engine gave them to; every other act with nothing.
    let said: Option<Said> = send(address, Method::POST, &path, Some(&act)).await?;
    let said = done(work, &act, said.as_ref());
    if !matches!(act, Act::Resume { .. }) {
        return Ok(said);
    }
    // Where the work goes once let on, as it stands now: it may go straight to its check and merge, or be kept back by
    // its item's hold.
    let after: WorkPage = send(address, Method::GET, &format!("/api/v1/works/{work}"), None::<&()>).await?;
    let now = present::now(
        &after.summary.now,
        after.summary.item,
        Fit::Excerpt(after.summary.number),
    );
    Ok(format!("{said} Now: {}", sentence(&now)))
}

/// Clears what is new in the work's item.
pub(super) async fn ask_clear(address: SocketAddr, work: u64, upto: Option<u64>) -> Result<String, String> {
    let page = format!("/api/v1/works/{work}");
    let before: WorkPage = send(address, Method::GET, &page, None::<&()>).await?;
    // default: `upto` is optional on the command line and defaults to what the work has seen.
    let upto = upto.unwrap_or(before.summary.seen);
    let path = format!("/api/v1/works/{work}/acts");
    send::<(), _>(address, Method::POST, &path, Some(&Act::Clear { upto })).await?;
    let (areas, work) = (before.summary.news.len(), work_number(work));
    let (word, verb) = if areas == 1 {
        ("section", "was")
    } else {
        ("sections", "were")
    };
    Ok(format!(
        "Cleared what was new in the card of work {work} up to place {upto}: {areas} {word} {verb} new."
    ))
}

/// Cancels the work.
pub(super) async fn ask_cancel(address: SocketAddr, work: u64, why: String) -> Result<String, String> {
    let page = format!("/api/v1/works/{work}");
    let before: WorkPage = send(address, Method::GET, &page, None::<&()>).await?;
    let mut warnings = Vec::new();
    if !matches!(before.summary.now, Now::Merged { .. } | Now::Cancelled { .. }) {
        let path = format!("/api/v1/works/{work}/acts");
        let act = Act::Cancel { why: Some(why) };
        // A cancel answers with nothing, or with what it says of each item it left with more open
        // children than the warning.
        let answer: Option<Warned> = send(address, Method::POST, &path, Some(&act)).await?;
        // default: an answer with no warnings is no warnings.
        warnings = answer.map(|warned| warned.warnings).unwrap_or_default();
    }
    let after: WorkPage = send(address, Method::GET, &page, None::<&()>).await?;
    let work = work_number(work);
    match after.summary.now {
        Now::Cancelled { .. } => Ok(warned(format!("Work {work} is cancelled."), &warnings)),
        Now::Merged { .. } => Err(format!("Work {work} is not cancelled: it has merged.")),
        // The engine took the cancel, or the request had been refused: the work ends once what is under way of it has.
        now => Ok(warned(
            cancel_taken(after.summary.number, after.summary.item, &now),
            &warnings,
        )),
    }
}

/// The first lines of a question: its name, cell and version, by its number, who asked it where the engine did, and
/// whether the work waits for it.
fn question_head(q: &QuestionPage) -> String {
    let by = if q.engine { ", asked by the engine" } else { "" };
    let waits = if q.waits { ", waits" } else { "" };
    // default: a question with no version is said as "none".
    let version = q.version.map_or_else(|| "none".to_string(), |n| n.to_string());
    format!("  {} (of {}, version {version}{by}{waits}", q.name, q.cell)
}

/// Where a question's ask has more than its first line, the command that gives the question whole.
fn ask_cut(q: &QuestionPage) -> String {
    format!(" (cut: wf-agents show <work> questions --name {})", q.name)
}

/// The options of a question, a line each, the recommended one said.
fn ways_said(q: &QuestionPage) -> impl Iterator<Item = String> {
    (q.options.iter()).enumerate().map(|(i, way)| {
        let n = i as u64 + 1;
        let recommended = if q.recommends == Some(n) { " (recommended)" } else { "" };
        format!("    {n}. {}: {}{recommended}", way.does, way.follows)
    })
}

/// The line of the answer a question has, or of how to give one.
fn answer_said(q: &QuestionPage) -> String {
    match &q.answer {
        Some(a) => {
            // default: an answer's reason is optional and is left out where none was said.
            let why = a.why.as_deref().map_or_else(String::new, |why| format!(": \"{why}\""));
            format!("    answered {}{why}, by {}", a.option, who(a.actor.as_ref()))
        }
        None if q.withdrawn.is_some() => "    withdrawn unanswered".to_string(),
        None => match q.version {
            Some(number) => format!(
                "    unanswered: wf-agents answer <work> {} {number} <option> --why TEXT",
                q.name
            ),
            None => "    unanswered, and no version of its cell's questions names it to answer by".to_string(),
        },
    }
}

/// A question as it stands, in lines: its head, the first line of what it asks, its options, the owner's answer and the
/// architect's remark, whole or its first line alone; of one withdrawn, why alone. Where the ask has more than what is
/// shown, the command that gives the question whole is said. Where `ask_above` says the work's waits give what it asks
/// already, with who can answer, it says only that, and the ask is not given twice.
fn question(q: &QuestionPage, whole: bool, ask_above: bool) -> Vec<String> {
    let above = if ask_above && q.withdrawn.is_none() {
        ", its ask is above"
    } else {
        ""
    };
    let head = format!("{}{above})", question_head(q));
    if let Some(why) = &q.withdrawn {
        // default: a question of which no version that asked is kept has no ask to give whole, so no command is said.
        let cut = q.ask.as_ref().map_or_else(String::new, |_| ask_cut(q));
        return vec![format!("{head}: withdrawn: {why}{cut}")];
    }
    // default: the empty first line is only of a blank ask, a question that stands always asking.
    let ask = q.ask.as_deref().unwrap_or_default().trim();
    // default: a blank ask has no first line, and the empty line is what it says.
    let first = ask.lines().next().unwrap_or_default();
    let cut = if first == ask { String::new() } else { ask_cut(q) };
    let mut lines = vec![match above {
        "" => format!("{head}: {first}{cut}"),
        _ => head,
    }];
    lines.extend(ways_said(q));
    lines.push(answer_said(q));
    lines.extend(remark(q, whole));
    lines
}

/// One question whole, in lines: its head, why it was withdrawn where it was, every line of what it asks or last asked,
/// its options, the answer to that asking with its reason, or that it was withdrawn unanswered, and the architect's
/// remark.
fn question_whole(q: &QuestionPage) -> Vec<String> {
    let head = format!("{})", question_head(q));
    let mut lines = vec![match &q.withdrawn {
        Some(why) => format!("{head}: withdrawn: {why}"),
        None => format!("{head}:"),
    }];
    // default: a question withdrawn of which no version that asked is kept has no ask to give.
    let ask = q.ask.as_deref().unwrap_or_default();
    lines.extend(ask.lines().map(|line| format!("    {line}")));
    lines.extend(ways_said(q));
    lines.push(answer_said(q));
    lines.extend(remark(q, true));
    lines
}

/// The architect's remark on a question, in lines: when it was written, that it is on what was asked before where the
/// question was asked anew since, and what it says, whole or its first line alone, then saying how to see the rest; and
/// of a question that stands unanswered, where its latest version has none yet, how to write one.
fn remark(q: &QuestionPage, whole: bool) -> Vec<String> {
    let mut lines = Vec::new();
    for remark in [&q.reservation, &q.remark].into_iter().flatten() {
        let before = if remark.version.is_some() && remark.version == q.version {
            ""
        } else {
            " on what was asked before"
        };
        let head = format!(
            "    remark{before}, {}, by {}:",
            utc(remark.at),
            who(remark.actor.as_ref())
        );
        let text = remark.text.trim();
        let first = first_line(text);
        match (whole, first == text) {
            (true, false) => {
                lines.push(head);
                lines.extend(text.lines().map(|line| format!("      {line}")));
            }
            (false, false) => lines.push(format!("{head} {first} (cut: wf-agents show <work> questions)")),
            (_, true) => lines.push(format!("{head} {first}")),
        }
    }
    if let Some(awaits) = &q.awaits {
        lines.push(format!("    awaits: {awaits}"));
    }
    if let (true, false, Some(version)) = (open(q), q.remarked(), q.version) {
        lines.push(format!(
            "    no remark on it yet: wf-agents remark <work> {} {version} --text TEXT",
            q.name
        ));
    }
    lines
}

/// What a cancel the engine took says where the work has not ended yet: what it does now, after which it ends.
fn cancel_taken(number: u64, item: u64, now: &Now) -> String {
    let work = work_number(number);
    format!(
        "The cancel of work {work} is taken: it ends once what is under way of it stops. Now: {}",
        sentence(&present::now(now, item, Fit::Excerpt(number)))
    )
}

/// What a command that acts says once it is done, with what the engine answered: of words said, the cell it gave them
/// to.
fn done(work: u64, act: &Act, said: Option<&Said>) -> String {
    let work = work_number(work);
    match act {
        Act::Write { block, .. } => format!("Wrote {block} for work {work}."),
        Act::ReleaseExchange {
            sender,
            recipient,
            version,
        } => format!("Work {work} can deliver input {version} from {sender} to {recipient}."),
        Act::LetGo { cell } => format!("Cell {cell} of work {work} goes on."),
        Act::GoOn { halt } => format!("The run of work {work} whose halt {halt} was at its limit goes on."),
        Act::Resume { .. } => format!("Work {work} goes on."),
        Act::Cancel { .. } => format!("Work {work} is cancelled."),
        Act::CancelMeasure { call, name, .. } => {
            format!("The measurement {name} of halt {call} of work {work} is cancelled.")
        }
        Act::EndRound { .. } => format!(
            "The round under way of work {work} is ended, and its run is given it again. Where what the round cost is \
             not known, or takes the work over its budget, the work first waits for the owner."
        ),
        Act::Answer {
            question,
            version,
            option,
            ..
        } => format!("Version {version} of the question {question} of work {work} is answered with option {option}."),
        Act::AnswerItemQuestion {
            message,
            version,
            option,
            ..
        } => {
            format!("Option {option} answered version {version} of question {message} in the talk of work {work}.")
        }
        Act::Remark { question, version, .. } => {
            format!("The remark on version {version} of the question {question} of work {work} is kept.")
        }
        Act::Follow { .. } => format!("The item of work {work} is followed."),
        Act::Unfollow { .. } => format!("The item of work {work} is not followed any more."),
        Act::Clear { upto } => format!("What was new in the card of work {work} is cleared up to place {upto}."),
        Act::Mark { of, read } => {
            let message = match of {
                Message::Reply { block, at } => format!("The reply in {block} written at place {at}"),
                Message::Talk { n } => format!("Message {n} of the architect in the item's talk"),
            };
            let state = if *read { "read" } else { "unread" };
            format!("{message} of work {work} is marked {state}.")
        }
        Act::Say { to, .. } => {
            // default: `said.map_or("the cell the engine chose", ..)` names no cell instead of a wrong one where the
            // engine's answer to the words said lacks the cell.
            let cell = said.map_or("the cell the engine chose", |s| s.reached.as_str());
            // default: words that wait for nothing say nothing of waiting.
            let waits = said.and_then(|s| s.held_at.as_deref()).map_or_else(String::new, |at| {
                format!(" The words wait until work {work} goes on: it is held back at {at}.")
            });
            match to {
                SpokenTo::Line { line } => {
                    format!("Said to {cell} of work {work}, where the line {line} stands.{waits}")
                }
                SpokenTo::Cell { .. } => format!("Said to {cell} of work {work}.{waits}"),
            }
        }
    }
}

/// The most sections and unread messages that `show` names, the rest being counted.
const NEWS_SHOWN: usize = 10;

/// What is new to the owner in the work's item, in lines: whether it is followed, how many messages of its conversation
/// are unread and how many sections of its card are new, and each of them, at most [`NEWS_SHOWN`], then how many more
/// there are.
fn news_said(summary: &web::works::Summary) -> Vec<String> {
    if !summary.followed {
        return vec!["Followed: no.".to_string()];
    }
    let (unread, sections) = (summary.unread_messages.len(), summary.news.len());
    if unread + sections == 0 {
        return vec!["Followed: yes, and nothing is new.".to_string()];
    }
    let messages = if unread == 1 { "message" } else { "messages" };
    let cards = if sections == 1 { "section" } else { "sections" };
    let mut lines = vec![format!(
        "Followed: yes, with {unread} unread {messages} and {sections} new {cards} of the card (clear the sections with `wf-agents clear {}`):",
        summary.number
    )];
    for region in summary
        .news
        .iter()
        .chain(summary.unread_messages.iter())
        .take(NEWS_SHOWN)
    {
        lines.push(match region {
            Region::Section { block, .. } => format!("  section {block}"),
            Region::Reply { block, version, .. } => format!("  reply in {block}, version {version}"),
            Region::Talk { n } => format!("  message {n} of the architect in the item's talk"),
            Region::Part { part } => format!("  what it shows of {part}"),
        });
    }
    if unread + sections > NEWS_SHOWN {
        lines.push(format!("  and {} more", unread + sections - NEWS_SHOWN));
    }
    lines
}

/// The most entries of each part of a work that grows with it, what happened to its item, its questions, its runs and
/// its sessions, that `show` gives with the rest of the work.
const SHOWN: usize = 10;

/// A part of a work that grows with it, which `show` gives alone, a page at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum Part {
    /// What happened to the work's item since it was added, as its record holds it: each change made to it, and each
    /// thing a person did to its work, such as a pause, a letting on, a text written, a cancel and a reopen.
    History,
    /// Each question put to the owner, as it stands, in the order of their names.
    Questions,
    /// Each run of a cell, in the order they started, the latest back from a place of the work's history.
    Runs,
    /// Each new session of a line, in the order they began, the latest back from a place of the work's history.
    Sessions,
}

impl Part {
    /// Its name, as the command is given it.
    fn name(self) -> String {
        let value = clap::ValueEnum::to_possible_value(&self).expect("every part is given by its name");
        value.get_name().to_string()
    }

    /// What it is of the work, in words.
    fn said(self) -> &'static str {
        match self {
            Part::History => "what happened to its item",
            Part::Questions => "its questions",
            Part::Runs => "its runs",
            Part::Sessions => "its sessions",
        }
    }
}

/// One work: what it does now, when something last happened to it, its pull request, what its item depends on and what
/// depends on it, its cells and blocks and what it took; and of each part that grows with it, at most [`SHOWN`] entries, the latest, or of the questions those not
/// answered first, with how many more there are and the command that gives them. Each free text of it, a reason or a
/// fault or the words of a wait, is given up to [`super::said::SHOWN_TEXT`] characters, with how many were left out and the command
/// that gives the whole. What happened to its item is the latest page of the item's record, `record`. `now` is the time
/// it is shown, to say how long ago that was.
pub(super) fn show(page: &WorkPage, record: &RecordPart, now: u64) -> String {
    show_as(page, record, now, Fit::Within(page.summary.number))
}

/// [`show`], each free text as `fit` gives it.
fn show_as(page: &WorkPage, record: &RecordPart, now: u64, fit: Fit) -> String {
    let summary = &page.summary;
    let work = summary.number;
    let (named_work, named_item) = (work_number(work), item_number(summary.item));
    let now_words = present::now_for_show(summary, fit);
    let mut lines = vec![
        format!(
            "Work {named_work} of item {named_item} \"{}\" at {}, {}, on the flow {}.",
            page.title,
            level(page.level.as_deref()),
            project(page.project.as_deref()),
            summary.flow
        ),
        format!("Now: {}", sentence(&now_words)),
        // Only the engine's pause holds a work (`decide::pause`): a person's, kept from before, is said in the history.
        format!(
            "Paused: {}.",
            if summary.paused.is_some() {
                "by the engine"
            } else {
                "no"
            }
        ),
        format!(
            "Tags: {}.",
            if page.tags.is_empty() {
                "none".to_string()
            } else {
                page.tags.join(", ")
            }
        ),
        format!("Spent: {}.", spent(&summary.spent)),
        format!(
            "Last happened: {}.",
            match summary.last {
                Some(at) => format!("{}, {} ago", utc(at), duration(now.saturating_sub(at))),
                None => "nothing yet".to_string(),
            }
        ),
        format!(
            "Pull request: {}.",
            match &summary.pull {
                Some(pull) => format!("{}, {}", pull.number, pull.url),
                None if summary.look_pending => "not known yet, the engine is still looking".to_string(),
                None => "none".to_string(),
            }
        ),
        format!("Depends on: {}.", dependencies(&page.dependencies.on)),
        format!("Depended on by: {}.", dependencies(&page.dependencies.by)),
    ];
    if let Some(reported) = &page.reported {
        lines.push(format!(
            "Of the round under way, {}.",
            super::system::reported_said(reported)
        ));
    }
    lines.extend(waits_said(summary, fit));
    // What is new to the owner comes before the item's own line, which ends where its history begins.
    lines.extend(news_said(summary));
    lines.push(format!(
        "Item {named_item} {}",
        added(&record.first, record.entries == 1)
    ));
    // The latest of what happened to the item since, with how many came before them, its adding said above.
    if let Some(earlier) = record.earlier
        && earlier.entries > 1
    {
        lines.push(format!(
            "  And {} earlier: wf-agents show {work} history --before-time {}",
            earlier.entries - 1,
            earlier.before
        ));
    }
    lines.extend(history_entries(record, fit).into_iter().flatten());
    lines.push("Cells:".to_string());
    for cell in &summary.cells {
        // default: a cell with no open run leaves out `in run N`.
        let run = |run: Option<u64>| run.map_or_else(String::new, |run| format!(" in run {run}"));
        let failure = |open: Option<u64>| {
            let run = open.and_then(|open| runs(page).find(|run| run.run == open));
            // default: a last round that gave no failure leaves out the reason, and the cell is still said as failed.
            run.and_then(failure).map_or_else(String::new, |why| format!(": {why}"))
        };
        let state = match cell.state {
            CellState::Running => format!("a round under way{}", run(cell.open)),
            CellState::Calling => format!("a call under way{}", run(cell.open)),
            CellState::Resting => format!("resting{}", run(cell.open)),
            CellState::Failed => format!(
                "its last round failed{}, and is given again once the work is let on{}",
                run(cell.open),
                failure(cell.open)
            ),
            CellState::Skipped => "skipped".to_string(),
            CellState::NotYet => "not yet".to_string(),
            CellState::Again => format!("runs again, its record being run {}", run_or_none(cell.record)),
            CellState::Done => format!("done, its record being run {}", run_or_none(cell.record)),
            CellState::NotRun => "did not run".to_string(),
        };
        lines.push(format!("  {}: {state}", cell.cell));
    }
    lines.push("Blocks:".to_string());
    for block in &page.blocks {
        let Some(latest) = block.versions.last() else {
            continue;
        };
        let count = block.count;
        let what = match &latest.value {
            Some(value) => value.clone(),
            None => characters(latest),
        };
        let versions = if count == 1 {
            "1 version".to_string()
        } else {
            format!("{count} versions")
        };
        lines.push(format!(
            "  {}: {versions}, the latest {what}, by {}",
            block.name,
            writer(&latest.by)
        ));
    }
    if !page.questions.is_empty() {
        lines.push("Questions:".to_string());
        // Those not answered first, which may hold the work for the owner.
        let (waiting, other): (Vec<&QuestionPage>, Vec<&QuestionPage>) = page.questions.iter().partition(|q| open(q));
        let order: Vec<&QuestionPage> = waiting.iter().chain(&other).copied().collect();
        // What a question that the work waits on for a person asks is said once, by the wait, with who can answer.
        let asked_above = |q: &QuestionPage| {
            (summary.waits.iter())
                .any(|wait| matches!(&wait.ends, Ends::Answer { question, .. } if *question == q.name))
        };
        lines.extend(
            (order.iter())
                .take(SHOWN)
                .flat_map(|q| question(q, false, asked_above(q))),
        );
        let more = order.len().saturating_sub(SHOWN);
        if more > 0 {
            let of = match waiting.len().saturating_sub(SHOWN) {
                0 => String::new(),
                n => format!(", {n} of them not answered"),
            };
            lines.push(format!("  And {more} more{of}: wf-agents show {work} questions"));
        }
    }
    lines.push("Runs:".to_string());
    lines.extend(latest_placed(
        &page.steps,
        page.earlier.as_ref(),
        work,
        Placed::Runs,
        SHOWN,
    ));
    let sessions = latest_placed(&page.steps, page.earlier.as_ref(), work, Placed::Sessions, SHOWN);
    if !sessions.is_empty() {
        lines.push("Sessions:".to_string());
        lines.extend(sessions);
    }
    lines.join("\n")
}

/// A part of a work given back from a place of its history, the latest first: its runs, or its sessions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Placed {
    Runs,
    Sessions,
}

impl Placed {
    /// The part it is.
    fn part(self) -> Part {
        match self {
            Placed::Runs => Part::Runs,
            Placed::Sessions => Part::Sessions,
        }
    }

    /// Whether the step is one of its entries: a run, or a new session.
    fn holds(self, step: &Step) -> bool {
        match self {
            Placed::Runs => matches!(step, Step::Run(_)),
            Placed::Sessions => matches!(step, Step::Session { .. }),
        }
    }

    /// How many of its entries come before what comes before a part says it begins at.
    fn before(self, earlier: &Earlier) -> u64 {
        match self {
            Placed::Runs => earlier.runs,
            Placed::Sessions => earlier.sessions,
        }
    }
}

/// How many of these steps are entries of the part.
fn placed_of(steps: &[Step], back: Placed) -> usize {
    steps.iter().filter(|step| back.holds(step)).count()
}

/// The lines of an entry of a part given back from a place: a run, or a new session; none of another step.
fn placed_said(step: &Step) -> Vec<String> {
    match step {
        Step::Run(run) => run_said(run),
        Step::Session { at, line, why, .. } => vec![format!("  {line} at {at}: {}", session_why(why))],
        _ => Vec::new(),
    }
}

/// The latest `most` entries of the part among the steps read, in their order, each its lines, after how many come
/// before them, where any do, with the command that gives those back from a place. The place is the oldest given among
/// those at or after where the oldest part read begins, so that a run still open read with the latest part from before
/// that skips none; where fewer were read than `most`, it is where the oldest part read begins. How many come before
/// it, and are not given, are those what comes before the oldest part read counts, less the runs still open from before
/// it that are given, and the entries read from where that part begins to the place.
fn latest_placed(steps: &[Step], earlier: Option<&Earlier>, work: u64, back: Placed, most: usize) -> Vec<String> {
    let all: Vec<&Step> = steps.iter().filter(|step| back.holds(step)).collect();
    let shown = &all[all.len().saturating_sub(most)..];
    // default: with nothing before the parts read, they reach back to the work's first step.
    let begins = earlier.map_or(0, |earlier| earlier.before);
    let from = match shown.len() == most {
        true => (shown.iter().map(|step| step.at()))
            .find(|at| *at >= begins)
            // default: where every entry given is a run still open from before the parts read, they are read back from
            // where the oldest part read begins.
            .or(earlier.map(|earlier| earlier.before)),
        false => earlier.map(|earlier| earlier.before),
    };
    let mut lines = Vec::new();
    if let Some(from) = from {
        // default: with nothing before the parts read, no entry is counted before them.
        let before = earlier.map_or(0, |earlier| back.before(earlier));
        let given = shown.iter().filter(|step| step.at() < begins).count() as u64;
        let unread = before.saturating_sub(given);
        let read = (all.iter()).filter(|step| (begins..from).contains(&step.at())).count() as u64;
        if unread + read > 0 {
            lines.push(format!(
                "  And {} earlier: wf-agents show {work} {} --before {from}",
                unread + read,
                back.part().name()
            ));
        }
    }
    lines.extend(shown.iter().flat_map(|step| placed_said(step)));
    lines
}

/// A part of a work given back from a place, its runs or its sessions: at most [`LISTED`] entries before the place,
/// or the latest where none is given, in their order, with how many come before them and the command that gives those.
fn show_steps(number: u64, back: Placed, steps: &[Step], earlier: Option<&Earlier>, before: Option<u64>) -> String {
    let (work, said) = (work_number(number), back.part().said());
    let held: Vec<Step> = (steps.iter())
        .filter(|step| before.is_none_or(|before| step.at() < before))
        .cloned()
        .collect();
    let place = match before {
        Some(before) => format!(" before place {before}"),
        None => String::new(),
    };
    let lines = latest_placed(&held, earlier, number, back, LISTED);
    let given = placed_of(&held, back).min(LISTED);
    if given == 0 && lines.is_empty() {
        return format!("Work {work}, {said}{place}: none.");
    }
    let head = match given {
        0 => format!("Work {work}, {said}{place}: none read."),
        n => format!("Work {work}, {said}{place}, the latest {n}:"),
    };
    let mut said_lines = vec![head];
    said_lines.extend(lines);
    said_lines.join("\n")
}

/// What the work waits on the owner for, each by what names it and why as `fit` gives the reason: the lines of `list`
/// and `wait` give only the first line of a reason and point here. None where it waits for nothing of the owner.
fn waits_said(summary: &web::works::Summary, fit: Fit) -> Vec<String> {
    if summary.waits.is_empty() {
        return Vec::new();
    }
    let mut lines = vec!["Waits for a person:".to_string()];
    for wait in &summary.waits {
        let why = fit.text(&wait.why);
        let makers = super::attention::wait_makers_line(wait);
        let said = format!("{} {makers}", sentence(&why));
        let said = said.trim_start();
        // default: a reason of one line has no lines after it.
        let (first, rest) = said.split_once('\n').unwrap_or((said, ""));
        lines.push(format!("  {}: {first}", wait.key));
        lines.extend(rest.lines().map(|line| format!("    {line}")));
        let number = summary.number;
        match &wait.ends {
            Ends::GoOn { halt } => lines.push(format!("    let it go on: wf-agents let-go {number} --halt {halt}")),
            Ends::LetGo { cell } => lines.push(format!("    let it go on: wf-agents let-go {number} {cell}")),
            _ => {}
        }
    }
    lines
}

/// The other item of each dependency, in their order, each that is the main dependency of the item depended on marked;
/// `none` where there is no dependency.
fn dependencies(with: &[Dependency]) -> String {
    if with.is_empty() {
        return "none".to_string();
    }
    let each: Vec<String> = (with.iter())
        .map(|dependency| match dependency.main {
            true => format!("{} (by the main dependency)", item_number(dependency.item)),
            false => item_number(dependency.item),
        })
        .collect();
    each.join(", ")
}

/// One part of a work alone, its history or its questions, of these entries: at most [`LISTED`] of them in their
/// order, from the one at this place, the first being one, with how many more there are and the command that gives them.
fn show_part(number: u64, part: Part, all: &[Vec<String>], from: usize) -> String {
    let said = part.said();
    let work = work_number(number);
    let from = from.max(1);
    if all.is_empty() {
        return format!("Work {work}, {said}: none.");
    }
    if from > all.len() {
        return format!("Work {work}, {said}: {}, fewer than {from}.", all.len());
    }
    let to = all.len().min(from - 1 + LISTED);
    let mut lines = vec![format!("Work {work}, {said}, {from} to {to} of {}:", all.len())];
    lines.extend(all[from - 1..to].iter().flatten().cloned());
    if to < all.len() {
        lines.push(format!(
            "And {} more: wf-agents show {number} {} --from {}",
            all.len() - to,
            part.name(),
            to + 1
        ));
    }
    lines.join("\n")
}

/// Whether a question is neither answered nor withdrawn.
fn open(q: &QuestionPage) -> bool {
    q.answer.is_none() && q.withdrawn.is_none()
}

/// The runs of a work, in the order they started.
fn runs(page: &WorkPage) -> impl Iterator<Item = &Run> {
    page.steps.iter().filter_map(|step| match step {
        Step::Run(run) => Some(run),
        _ => None,
    })
}

/// The words that end a line of the history with why it was done, a reason as `fit` gives it, with the comma before them.
fn because(why: Option<&str>, fit: Fit) -> String {
    // default: a change, a pause or a write may be made with no reason, and then the line says none beyond what it does.
    why.map_or_else(String::new, |why| format!(", because {}", fit.quoted(why)))
}

/// What happened to a work's item since it was added, as a page of its record holds it ([`RecordPart`]): the changes
/// made to it, and what a person did to its work, each at its time and by whom, in the order they happened, each its
/// lines, each free text as `fit` gives it. The adding is said by the item's own line ([`added`]).
fn history_entries(record: &RecordPart, fit: Fit) -> Vec<Vec<String>> {
    let mut happened = Vec::new();
    for entry in record.in_order() {
        let line = match entry {
            Entry::Added(_) => continue,
            Entry::Change(numbered) => {
                let change = &numbered.change;
                let why = because(change.why.as_deref(), fit);
                format!(
                    "  {}: {}, by {}{why}",
                    utc(change.time),
                    item_changed(&change.what),
                    who(change.by.as_ref())
                )
            }
            Entry::Step(step) => match step {
                Step::Cancelled { time, why, actor, .. } => {
                    // default: a cancel with no reason is said as `no reason being given`.
                    let why = (why.as_deref()).map_or_else(
                        || ", no reason being given".to_string(),
                        |why| format!(", because {}", fit.quoted(why)),
                    );
                    format!("  {}: cancelled, by {}{why}", utc(*time), who(actor.as_ref()))
                }
                Step::MergedOutside { time, why, actor, .. } => {
                    // default: a merge outside with no reason is said as `no reason being given`.
                    let why = (why.as_deref()).map_or_else(
                        || ", no reason being given".to_string(),
                        |why| format!(", because {}", fit.quoted(why)),
                    );
                    format!(
                        "  {}: merged outside the engine, by {}{why}",
                        utc(*time),
                        who(actor.as_ref())
                    )
                }
                Step::Reopened { time, why, actor, .. } => format!(
                    "  {}: reopened, by {}, because {}",
                    utc(*time),
                    who(actor.as_ref()),
                    fit.quoted(why)
                ),
                Step::Paused { time, why, actor, .. } => {
                    let why = because(why.as_deref(), fit);
                    format!("  {}: paused, by {}{why}", utc(*time), who(actor.as_ref()))
                }
                Step::OwnerWaitWithdrawn {
                    time,
                    actor,
                    item_question: Some(message),
                    ..
                } => {
                    format!(
                        "  {}: moved the owner wait to question {message} in the talk, by {}",
                        utc(*time),
                        who(actor.as_ref())
                    )
                }
                Step::OwnerWaitWithdrawn {
                    time,
                    actor,
                    item_question: None,
                    ..
                } => {
                    format!("  {}: withdrew the owner wait, by {}", utc(*time), who(actor.as_ref()))
                }
                Step::Resumed { time, actor, why, .. } => {
                    let why = because(why.as_deref(), fit);
                    format!("  {}: let on, by {}{why}", utc(*time), who(actor.as_ref()))
                }
                Step::ReleaseExchange {
                    time,
                    sender,
                    recipient,
                    version,
                    actor,
                    why,
                    ..
                } => {
                    let why = because(why.as_deref(), fit);
                    format!(
                        "  {}: let {recipient} take input {version} from {sender} past the exchange limit, by {}{why}",
                        utc(*time),
                        who(actor.as_ref())
                    )
                }
                Step::LetGo {
                    time, cell, actor, why, ..
                } => {
                    let why = because(why.as_deref(), fit);
                    format!("  {}: let {cell} go on, by {}{why}", utc(*time), who(actor.as_ref()))
                }
                Step::Wrote {
                    time,
                    block,
                    actor,
                    why,
                    ..
                } => {
                    let why = because(why.as_deref(), fit);
                    format!("  {}: wrote {block}, by {}{why}", utc(*time), who(actor.as_ref()))
                }
                Step::Session {
                    time,
                    line,
                    why: SessionWhy::Architect,
                    actor,
                    reason,
                    ..
                } => {
                    let why = because(reason.as_deref(), fit);
                    format!(
                        "  {}: requested a new session for {line}, by {}{why}",
                        utc(*time),
                        who(actor.as_ref())
                    )
                }
                // The session requests above are the session entries shown in the item record.
                Step::Run(_) | Step::Session { .. } => continue,
            },
        };
        happened.push(vec![line]);
    }
    happened
}

/// What happened to a work's item given back from a time: the entries of a page of its record, at most [`LISTED`] and
/// those made at the time of the oldest of them, in their order, with how many come before them, its adding not among
/// them, and the command that gives those; `before` the time it was given back from, where one was.
fn show_record(number: u64, record: &RecordPart, before: Option<u64>) -> String {
    let (work, said) = (work_number(number), Part::History.said());
    let time = match before {
        Some(before) => format!(" before {}", utc(before)),
        None => String::new(),
    };
    let entries = history_entries(record, Fit::Within(number));
    // default: a page that reaches the adding has none before it.
    let earlier = record.earlier.map_or(0, |earlier| earlier.entries.saturating_sub(1));
    if entries.is_empty() && earlier == 0 {
        return format!("Work {work}, {said}{time}: none.");
    }
    let mut lines = vec![format!("Work {work}, {said}{time}, the latest {}:", entries.len())];
    if let Some(from) = record.earlier.filter(|_| earlier > 0) {
        lines.push(format!(
            "  And {earlier} earlier: wf-agents show {number} history --before-time {}",
            from.before
        ));
    }
    lines.extend(entries.into_iter().flatten());
    lines.join("\n")
}

/// The question of a work of this name, whole.
fn show_question(number: u64, page: &WorkPage, name: &str) -> Result<String, String> {
    let q = (page.questions.iter()).find(|q| q.name == name).ok_or_else(|| {
        let work = work_number(number);
        format!("Work {work} has no question named {name}: `wf-agents show {number} questions` lists them.")
    })?;
    Ok(question_whole(q).join("\n"))
}

/// The entries of a work's questions, in the order of their names, each its lines.
fn question_entries(page: &WorkPage) -> Vec<Vec<String>> {
    page.questions.iter().map(|q| question(q, true, false)).collect()
}

/// How a round missed its session's cache and why: what differed from the call before, that nothing did, which is a
/// fault of wf-agents, or that the records do not say.
fn missed_said(number: usize, missed: &web::works::Missed) -> String {
    let cause = match (missed.differs.is_empty(), missed.unknown) {
        (false, _) => format!("{} differed from the call before", missed.differs.join(", ")),
        (true, true) => "the cause is not known: the records do not say what the call before was given, or the \
            prompt grew shorter with no compaction recorded"
            .to_string(),
        (true, false) => "nothing before the messages differed, a fault of wf-agents".to_string(),
    };
    format!(
        "    round {number} missed its session's cache: read {} of the {} tokens it held; {cause}",
        missed.read, missed.held
    )
}

/// A run, in lines: its rounds and halts, the context its last round ended with, its session's compactions and how it
/// ended; then each of its rounds that missed its session's prompt cache, with what differed before the messages, or
/// that nothing did, which is a fault of wf-agents, or that the records do not say; then what of it went past the
/// lines of its history.
fn run_said(run: &Run) -> Vec<String> {
    let rounds = if run.rounds.len() == 1 {
        "1 round".to_string()
    } else {
        format!("{} rounds", run.rounds.len())
    };
    let halts: Vec<String> = run.halts.iter().map(|halt| halt.halt.to_string()).collect();
    let halts = if halts.is_empty() {
        String::new()
    } else {
        format!(", halts {}", halts.join(", "))
    };
    let end = match (&run.end, failure(run)) {
        (None, Some(why)) => format!("open, its last round failed: {why}"),
        (None, None) => "open".to_string(),
        (Some(web::works::RunEnd::Finished { .. }), _) => "finished".to_string(),
        (Some(web::works::RunEnd::Abandoned { .. }), _) => "abandoned".to_string(),
    };
    let last = run.rounds.iter().rev().find(|round| round.ended.is_some());
    let context = last
        .and_then(|round| round.context)
        // default: a last ended round with no context leaves it out of the line.
        .map_or_else(String::new, |context| {
            format!(", its last round ending with a context of {context} tokens")
        });
    let compactions: u32 = run.rounds.iter().map(|round| round.compactions).sum();
    let compacted = match compactions {
        0 => String::new(),
        1 => ", its session compacted once".to_string(),
        n => format!(", its session compacted {n} times"),
    };
    let mut lines = vec![format!(
        "  run {} of {}: {rounds}{halts}{context}{compacted}, {end}",
        run.run, run.cell
    )];
    lines.extend(run.rounds.iter().filter_map(end_asked_said));
    for round in &run.rounds {
        let Some(missed) = &round.missed else {
            continue;
        };
        lines.push(missed_said(round.number, missed));
    }
    lines.extend(past_of(run));
    lines.extend(sent_of(run));
    lines
}

/// Who asked to end a round while its agent was at work and why, and whether the round came back first.
fn end_asked_said(round: &web::works::Round) -> Option<String> {
    let asked = round.asked_to_end.as_ref()?;
    let came = match asked.came_back_first {
        true => "; it had come back before the stop reached it, so what came back was taken",
        false => "",
    };
    Some(format!(
        "    round {}: {} asked to end it: {}{came}",
        round.number,
        who(asked.actor.as_ref()),
        asked.why
    ))
}

/// What an item was as it was added, as the end of a sentence about it, and whether anything happened to it since.
fn added(first: &FirstItem, unchanged: bool) -> String {
    let after = if first.depends_on.is_empty() {
        String::new()
    } else {
        let on: Vec<String> = first.depends_on.iter().map(|on| item_number(*on)).collect();
        format!(", after {}", on.join(", "))
    };
    let tags = match first.tags.is_empty() {
        true => String::new(),
        false => format!(", tagged {}", first.tags.join(", ")),
    };
    let tags = match &first.continues {
        Some(continues) => format!("{tags}, continuing {}", continues_words(continues)),
        None => tags,
    };
    format!(
        "was added as \"{}\" at {}{after}{tags}, by {}{}",
        first.title,
        level(first.level.as_deref()),
        who(first.by.as_ref()),
        if unchanged {
            ", and has not changed."
        } else {
            "; changed since:"
        }
    )
}

/// Why a session of a line began, as a clause.
fn session_why(why: &SessionWhy) -> String {
    match why {
        SessionWhy::Limit { context, limit } => {
            format!("a new one, its context of {context} tokens having reached the limit of {limit}")
        }
        SessionWhy::Program { was } => format!("a new one, its rounds running with another agents' program than {was}"),
        SessionWhy::Model { was } => format!("a new one, its rounds running on another model than {was}"),
        SessionWhy::Changed { context } => {
            let changed =
                "a new one, the rules or the form of return its agents are given having changed since it began";
            match context {
                Some(context) => format!("{changed}, the session it left holding {context} tokens of context"),
                None => changed.to_string(),
            }
        }
        SessionWhy::Account => "a new one, its rounds running under another account".to_string(),
        SessionWhy::Owner => "a new one, as the owner asked".to_string(),
        SessionWhy::Batch => "a new batch".to_string(),
        SessionWhy::Architect => "a new one, as the project architect asked".to_string(),
        SessionWhy::Flagged => "a new one, the service's safety check having flagged its last round".to_string(),
        SessionWhy::Guarded => "a new one, the run guard having stopped its last round".to_string(),
        SessionWhy::TooLong => "a new one, its last round's prompt having been too long for the model".to_string(),
        SessionWhy::Lost => "begun again, the agents' program having lost it".to_string(),
        SessionWhy::Compacted => "compacted: it holds only a summary of what it read".to_string(),
    }
}

/// The blocks whose text is to be read, with the number of the version of each: the one named, or every block people
/// write, as the flow declares them, whose latest version a person wrote, which is the item's own text. A person's
/// words to a cell and answers are a person's too, and no text of the item's.
fn texts_of(page: &WorkPage, block: Option<&str>) -> Result<Vec<(String, u64)>, String> {
    let latest = |b: &web::works::Block| b.versions.last().map(|v| (b.name.clone(), v.number));
    match block {
        Some(name) => {
            let found = page.blocks.iter().find(|b| b.name == name).and_then(latest);
            found.map(|found| vec![found]).ok_or_else(|| {
                let names: Vec<&str> = page.blocks.iter().map(|b| b.name.as_str()).collect();
                format!(
                    "{} has no version of {name}: the blocks it has are {}.",
                    item_number(page.summary.item),
                    names.join(", ")
                )
            })
        }
        None => {
            // As the flow declares them; a work that ended is given no flow, and its item's text is what the card of
            // the version it ran on shows (decision a-works-past-is-drawn-from-its-outline).
            let people = |name: &str| match &page.flow {
                Some(flow) => (flow.blocks.iter()).any(|b| b.name == name && b.written_by.people),
                None => page.outline.data().any(|shown| shown == name),
            };
            Ok((page.blocks.iter())
                .filter(|b| people(&b.name) && b.versions.last().is_some_and(|v| v.by.by_a_person()))
                .filter_map(latest)
                .collect())
        }
    }
}

/// The text of an item's blocks: each in short, of each section its heading and first paragraph, cut, with the length
/// of the whole; or one whole, where asked. Without a block named, the other blocks the work has are named after.
fn text_said(item: u64, page: &WorkPage, texts: &[(String, String)], whole: bool, named: bool) -> String {
    let mut lines = vec![format!("{} \"{}\":", item_number(item), page.title)];
    if texts.is_empty() {
        lines.push("  No person has written a block of it.".to_string());
    }
    for (name, content) in texts {
        // The content given of a version that cannot be read is the reason: it is said as that, and not counted.
        let latest = (page.blocks.iter().find(|b| &b.name == name)).and_then(|b| b.versions.last());
        if let Some(why) = latest.and_then(|v| v.unreadable.as_ref()) {
            lines.push(format!("{name}: {why}"));
            continue;
        }
        if whole {
            lines.push(format!("{name}:"));
            lines.push(content.clone());
            continue;
        }
        let chars = content.chars().count();
        lines.push(format!("{name} ({chars} characters):"));
        let short = short(content);
        lines.extend(short.lines.iter().map(|line| format!("  {line}")));
        if short.cut {
            lines.push(format!("  (in short; whole: wf-agents text {item} {name} --whole)"));
        }
    }
    let shown: Vec<&str> = texts.iter().map(|(name, _)| name.as_str()).collect();
    let others: Vec<String> = (page.blocks.iter())
        .filter(|b| !shown.contains(&b.name.as_str()))
        .filter_map(|b| b.versions.last().map(|v| format!("{} ({})", b.name, characters(v))))
        .collect();
    if !named && !others.is_empty() {
        lines.push(format!(
            "Its other blocks: {}; one is read with wf-agents text {item} BLOCK.",
            others.join(", ")
        ));
    }
    lines.join("\n")
}

/// A text in short, and whether anything was left out.
struct Short {
    lines: Vec<String>,
    cut: bool,
}

/// A text in short: of each section, a heading line of Markdown starting one, its heading and its first paragraph, each
/// paragraph cut to [`super::said::PARAGRAPH`] characters, a cut marked with `…`. A text with no heading is one section.
fn short(text: &str) -> Short {
    let mut lines = Vec::new();
    let mut cut = false;
    // Each section: its heading, where it has one, and its paragraphs, each its lines joined.
    let mut sections: Vec<(Option<String>, Vec<String>)> = vec![(None, Vec::new())];
    let mut paragraph = String::new();
    let end = |sections: &mut Vec<(Option<String>, Vec<String>)>, paragraph: &mut String| {
        if !paragraph.trim().is_empty()
            && let Some(section) = sections.last_mut()
        {
            section.1.push(paragraph.trim().to_string());
        }
        paragraph.clear();
    };
    for line in text.lines() {
        if line.trim_start().starts_with('#') {
            end(&mut sections, &mut paragraph);
            sections.push((Some(line.trim().to_string()), Vec::new()));
        } else if line.trim().is_empty() {
            end(&mut sections, &mut paragraph);
        } else {
            if !paragraph.is_empty() {
                paragraph.push(' ');
            }
            paragraph.push_str(line.trim());
        }
    }
    end(&mut sections, &mut paragraph);
    for (heading, paragraphs) in sections {
        if heading.is_none() && paragraphs.is_empty() {
            continue;
        }
        if let Some(heading) = heading {
            lines.push(heading);
        }
        cut |= paragraphs.len() > 1;
        if let Some(first) = paragraphs.first() {
            if first.chars().count() > PARAGRAPH {
                cut = true;
                lines.push(format!("{}…", first.chars().take(PARAGRAPH).collect::<String>()));
            } else {
                lines.push(first.clone());
            }
        }
    }
    Short { lines, cut }
}

/// Why the run's last round failed, where it did: nothing came back of it.
fn failure(run: &Run) -> Option<&str> {
    match &run.rounds.last()?.back {
        Some(Back::Failed { why, .. }) => Some(why),
        _ => None,
    }
}

fn run_or_none(run: Option<u64>) -> String {
    // default: a missing run is said as "none" in words.
    run.map_or_else(|| "none".to_string(), |run| run.to_string())
}

fn writer(writer: &Writer) -> String {
    match writer {
        Writer::Owner => who(Some(&service::Actor::Owner)),
        Writer::Architect { project } => architect_name(project),
        Writer::Session { name } => session_name(name),
        Writer::Unknown => who(None),
        Writer::Outside => "the outside".to_string(),
        Writer::Run { run, cell } => format!("{cell} in run {run}"),
    }
}

/// What the rounds of the run that failed for a prompt that was too long were sent, the largest first.
fn sent_of(run: &Run) -> Vec<String> {
    (run.rounds.iter())
        .filter_map(|round| Some(sent_lines(round.number, round.sent.as_ref()?)))
        .flatten()
        .collect()
}

/// What one round was sent, a line each, the largest first; what has no length kept comes last.
fn sent_lines(round: usize, sent: &web::works::Sent) -> Vec<String> {
    let of = sent
        .message
        // default: a message whose characters were not kept leaves them out.
        .map_or_else(String::new, |chars| format!(", of a message of {chars} characters"));
    let mut lines = vec![format!("    round {round} was sent, largest first{of}:")];
    let mut parts: Vec<&web::works::SentPart> = sent.parts.iter().collect();
    parts.sort_by_key(|part| std::cmp::Reverse(part.chars));
    lines.extend(parts.into_iter().map(|part| {
        let chars = match part.chars {
            Some(chars) => format!("{chars} characters"),
            None => "length not recorded".to_string(),
        };
        format!("      {}: {chars}", part.what)
    }));
    lines
}

/// What of the run went past the lines of its history, a line each: a round whose cost or time did, one under way
/// that has taken longer so far than its line, and a call of a tool whose time did, or whose result's size did, or that
/// has waited longer for its result.
fn past_of(run: &Run) -> Vec<String> {
    let mut lines = Vec::new();
    for round in &run.rounds {
        let mut said = Vec::new();
        if let Some(cost) = round.judged.cost.filter(|cost| cost.past) {
            said.push(cost_past(&cost));
        }
        if let Some(time) = round.judged.time.filter(|time| time.past) {
            let took = match round.ended {
                Some(_) => "took",
                None => "has been under way for",
            };
            said.push(time_past(took, &time));
        }
        if !said.is_empty() {
            lines.push(format!("    round {} {}", round.number, said.join("; ")));
        }
    }
    for halt in &run.halts {
        let Halt::Tool { name, .. } = &halt.what else {
            continue;
        };
        let said = call_past(halt.done.is_some(), halt.time, halt.size);
        if !said.is_empty() {
            lines.push(format!("    call {} of the tool {name} {}", halt.halt, said.join("; ")));
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use web::works::{Continues, ItemChanged, Pauser, Waited};

    /// What happened to the item of work 1 given alone, the latest first, as a page of its record holds it.
    fn history_said(record: &RecordPart) -> String {
        show_record(1, record, None)
    }

    /// A work's questions given alone, from the entry at this place.
    fn questions_said(page: &WorkPage, from: usize) -> String {
        show_part(page.summary.number, Part::Questions, &question_entries(page), from)
    }

    use crate::talk::fixtures::{first_of, long_text, paused_for, record, texted, work};
    use crate::talk::said::SHOWN_TEXT;

    // `show` says the pause in its `Now` line with the reason as the owner gave it where it is within the bound, which the
    // lines of `list` and `wait` cut to the first line and point to `show` for.
    // What a round with a too long prompt was sent is listed with the largest first, so the part to shorten is seen.
    // A page says how to get the whole of what it cuts and how to go on.
    #[test]
    fn a_page_of_backgrounds_names_the_whole_of_what_it_cuts_and_the_next_page() {
        let page = web::item_texts::ItemTexts {
            items: vec![web::item_texts::ItemText {
                item: 3,
                title: "Install the engine".to_string(),
                on: vec![2],
                background: "Words".to_string(),
                cut: Some(9_000),
                unreadable: None,
            }],
            next: Some(5),
        };
        assert_eq!(
            item_texts_said("trial", &page),
            "#3 Install the engine\nDepends on #2.\nWords\nCut: 9000 characters in all; the whole: wf-agents text 3 \
             background --whole\n\nNext: wf-agents text --project trial --from 5"
        );
    }

    // Words said to a work held back are said to wait, with the cell it is held at; other words say nothing of waiting.
    #[test]
    fn words_said_to_a_work_held_back_are_said_to_wait_where_it_is_held() {
        let act = Act::Say {
            to: SpokenTo::Cell {
                cell: "build".to_string(),
            },
            words: "Keep it short.".to_string(),
        };
        let said = |held_at: Option<&str>| {
            let said = Said {
                reached: "build".to_string(),
                held_at: held_at.map(str::to_string),
            };
            done(3, &act, Some(&said))
        };
        assert_eq!(said(None), "Said to build of work W3.");
        assert_eq!(
            said(Some("plan")),
            "Said to build of work W3. The words wait until work W3 goes on: it is held back at plan."
        );
    }

    #[test]
    fn what_a_round_was_sent_is_listed_largest_first() {
        let part = |what: &str, chars| web::works::SentPart {
            what: what.to_string(),
            chars,
        };
        let sent = web::works::Sent {
            message: Some(90_000),
            parts: vec![
                part("plan version 2", Some(10)),
                part("why round 1 was sent back", None),
                part("test_runs version 7", Some(80_000)),
            ],
        };
        assert_eq!(
            sent_lines(3, &sent),
            [
                "    round 3 was sent, largest first, of a message of 90000 characters:",
                "      test_runs version 7: 80000 characters",
                "      plan version 2: 10 characters",
                "      why round 1 was sent back: length not recorded",
            ]
        );
    }

    #[test]
    fn show_prints_the_whole_reason_of_the_owners_pause_where_the_pause_is_said_cut() {
        let said = |why: Option<&str>| {
            let mut page = work(0, 0, 0, 0, 0);
            page.summary.now = paused_for(why);
            show(&page, &record(0, &[], SHOWN), 0)
        };
        let whole = said(Some("Built in the session.\nThen the page is tuned."));
        assert!(
            whole.contains(": Built in the session.\nThen the page is tuned."),
            "{whole}"
        );
        assert!(!whole.contains("(cut;"), "{whole}");
        assert!(!said(None).contains("Reason for the pause"));
    }

    // A person's pause kept from before the item's hold, which holds nothing now, is said in the item's history with
    // who made it and its reason. Fails where the history drops the maker or the reason of a pause of the past.
    #[test]
    fn the_history_says_who_made_a_pause_of_the_past_and_why() {
        let actor = service::Actor::Session("assistant".to_string());
        let why = "Wait for the review.\nThe review covers both changes.";
        let records = record(
            0,
            &[Step::Paused {
                at: 3,
                time: 18,
                by: Pauser::Owner,
                why: Some(why.to_string()),
                actor: Some(actor),
            }],
            SHOWN,
        );
        let history = history_said(&records);
        assert!(history.contains("paused, by the session assistant"), "{history}");
        assert!(history.contains("The review covers both changes."), "{history}");
    }

    #[test]
    fn show_names_who_can_end_each_wait() {
        let mut page = work(0, 0, 0, 2, 2);
        for (question, (name, ask)) in page
            .questions
            .iter_mut()
            .zip([("hold_before_merge", "May it merge?"), ("approach", "Which approach?")])
        {
            question.name = name.to_string();
            question.ask = Some(ask.to_string());
            question.version = Some(1);
        }
        page.summary.now = Now::Waits {
            at: "merge".to_string(),
            on: ["hold_before_merge", "approach"]
                .into_iter()
                .map(|name| Waited::Answer {
                    question: name.to_string(),
                })
                .collect(),
        };
        page.summary.waits = serde_json::from_value(serde_json::json!([
            { "key": "answer-hold_before_merge", "why": "May it merge?", "ends": { "kind": "answer", "question": "hold_before_merge", "version": 1 } },
            { "key": "answer-approach", "why": "Which approach?", "architect": "trial", "ends": { "kind": "answer", "question": "approach", "version": 1 } }
        ])).unwrap();
        let said = show(&page, &record(0, &[], SHOWN), 0);
        assert!(said.contains("May it merge? Waiting for the owner."), "{said}");
        assert!(
            said.contains("Which approach? Waiting for the owner or the architect of trial."),
            "{said}"
        );
        assert_eq!(said.matches("May it merge?").count(), 1, "{said}");
        assert_eq!(said.matches("Which approach?").count(), 1, "{said}");
        let questions = questions_said(&page, 1);
        assert!(questions.contains("May it merge?"), "{questions}");
        assert!(questions.contains("Which approach?"), "{questions}");
        page.reported = Some(web::system::Reported {
            message: "Selected model is at capacity.".to_string(),
            since: 0,
        });
        let said = show(&page, &record(0, &[], SHOWN), 0);
        assert!(
            said.contains(&format!(
                "\nOf the round under way, its program has reported \"Selected model is at capacity.\" since {}.\n",
                utc(0)
            )),
            "{said}"
        );
    }

    // What `show` says of the follow is bounded: it names at most NEWS_SHOWN areas and counts the rest, however many a
    // work holds.
    #[test]
    fn show_says_whether_the_item_is_followed_and_names_the_areas_that_are_new_up_to_a_bound() {
        let mut page = work(0, 0, 0, 0, 0);
        assert!(show(&page, &record(0, &[], SHOWN), 0).contains("\nFollowed: no.\n"));
        // What the program of the round under way reported as its error is said with since when.
        page.reported = Some(web::system::Reported {
            message: "Reconnecting... 1/5".to_string(),
            since: 0,
        });
        let shown = show(&page, &record(0, &[], SHOWN), 0);
        assert!(
            shown.contains("\nOf the round under way, ") && shown.contains("\"Reconnecting... 1/5\" since 1970-01-01"),
            "{shown}"
        );
        page.reported = None;
        page.summary.followed = true;
        assert!(show(&page, &record(0, &[], SHOWN), 0).contains("\nFollowed: yes, and nothing is new.\n"));
        // A reply is named by its version's number among its block's versions, not by the place of the entry that wrote it.
        page.summary.unread_messages = vec![Region::Reply {
            block: "plan_words".to_string(),
            at: 14,
            version: 3,
        }];
        let shown = show(&page, &record(0, &[], SHOWN), 0);
        assert!(
            shown.contains("\nFollowed: yes, with 1 unread message and 0 new sections of the card (clear the sections with `wf-agents clear 1`):\n  reply in plan_words, version 3\n"),
            "{shown}"
        );
        assert!(!shown.contains("place 14"), "{shown}");
        // A message of the architect in the item's talk is named by its number there.
        page.summary.unread_messages.push(Region::Talk { n: 3 });
        let shown = show(&page, &record(0, &[], SHOWN), 0);
        assert!(
            shown.contains("\n  reply in plan_words, version 3\n  message 3 of the architect in the item's talk\n"),
            "{shown}"
        );
        page.summary.unread_messages.clear();
        page.summary.news = (0..NEWS_SHOWN + 7)
            .map(|n| Region::Section {
                block: format!("block{n}"),
                read: None,
            })
            .collect();
        let long = show(&page, &record(0, &[], SHOWN), 0);
        let named = long.lines().filter(|l| l.starts_with("  section block")).count();
        assert_eq!(named, NEWS_SHOWN, "{long}");
        assert!(long.contains("\n  and 7 more\n"), "{long}");
        // The bound is on what is named: a hundred times as many areas make no longer a text.
        page.summary.news = (0..NEWS_SHOWN * 100)
            .map(|n| Region::Section {
                block: format!("block{n}"),
                read: None,
            })
            .collect();
        assert_eq!(
            show(&page, &record(0, &[], SHOWN), 0).lines().count(),
            long.lines().count()
        );
    }

    // What a work grows by, its item's history, its questions, its runs and its sessions, is shown at most ten of each,
    // with how many more there are and the command that gives them, so that a work a thousand runs long shows in as
    // many lines as one of twenty.
    // A session begun because what a new one would begin with changed says so, and says the tokens of context of the
    // session it left only where one was told. Milliseconds; the one test of these words.
    #[test]
    fn a_session_begun_for_a_changed_prompt_or_form_says_the_context_it_left_only_where_one_was_told() {
        let changed = "a new one, the rules or the form of return its agents are given having changed since it began";
        assert_eq!(
            session_why(&SessionWhy::Changed { context: Some(86_953) }),
            format!("{changed}, the session it left holding 86953 tokens of context")
        );
        assert_eq!(session_why(&SessionWhy::Changed { context: None }), changed);
    }

    #[test]
    fn a_work_is_shown_in_as_many_lines_however_long_it_grows_and_says_what_it_left_out_and_how_to_see_it() {
        let shown = show(&work(25, 13, 12, 14, 12), &record(12, &[], SHOWN), 0);
        let lines: Vec<&str> = shown.lines().collect();
        let runs: Vec<&str> = lines.iter().copied().filter(|l| l.starts_with("  run ")).collect();
        assert_eq!(runs.len(), SHOWN, "{shown}");
        assert!(runs[0].starts_with("  run 16 of plan: ") && runs[9].starts_with("  run 25 of plan: "));
        assert!(
            lines.contains(&"  And 15 earlier: wf-agents show 1 runs --before 16"),
            "{shown}"
        );
        // The latest of the item's history: the third change on, each with who made it where that was kept.
        let history = format!(
            "; changed since:\n  And 2 earlier: wf-agents show 1 history --before-time 30\n  {}: tagged t3, by someone who was not kept\n  {}: tagged t4, by the session architect\n",
            utc(30),
            utc(40)
        );
        assert!(shown.contains(&history), "{shown}");
        let sessions = lines.iter().filter(|l| l.starts_with("  engineer at ")).count();
        assert_eq!(sessions, SHOWN, "{shown}");
        assert!(
            lines.contains(&"  And 3 earlier: wf-agents show 1 sessions --before 4"),
            "{shown}"
        );
        // The questions not answered come first: of the twelve, ten are shown, and the four left out are said with how
        // many of them are not answered.
        let asked = lines.iter().filter(|l| l.contains(": Which way, ")).count();
        assert_eq!(asked, SHOWN, "{shown}");
        assert!(
            lines.contains(&"  q001 (of plan, version 1, waits): Which way, 1?"),
            "{shown}"
        );
        assert!(
            !shown.contains("Which way, 13?"),
            "an answered one is left out first: {shown}"
        );
        assert!(
            lines.contains(&"  And 4 more, 2 of them not answered: wf-agents show 1 questions"),
            "{shown}"
        );
        let long = show(&work(1000, 400, 300, 200, 150), &record(300, &[], SHOWN), 0);
        assert_eq!(long.lines().count(), lines.len(), "{long}");
        assert!(
            long.contains("  And 990 earlier: wf-agents show 1 runs --before 991\n"),
            "{long}"
        );
        assert!(
            long.contains("  And 390 earlier: wf-agents show 1 sessions --before 391"),
            "{long}"
        );
        assert!(long.contains("  And 190 more, 140 of them not answered: wf-agents show 1 questions"));
        // Fewer than the bound are each shown, and nothing is said of more.
        let few = show(&work(3, 3, 0, 1, 1), &record(0, &[], SHOWN), 0);
        assert_eq!(
            few.lines().filter(|l| l.starts_with("  engineer at ")).count(),
            3,
            "{few}"
        );
        assert_eq!(few.lines().filter(|l| l.starts_with("  run ")).count(), 3, "{few}");
        assert!(!few.contains(" earlier: ") && !few.contains(" more"), "{few}");
    }

    /// Question `scope` of version 2 as its page gives it, not answered, with this remark.
    fn scope(remark: Option<web::works::RemarkPage>) -> QuestionPage {
        QuestionPage {
            name: "scope".to_string(),
            cell: "plan".to_string(),
            version: Some(2),
            engine: false,
            waits: true,
            withdrawn: None,
            ask: Some("Which scope?".to_string()),
            options: Vec::new(),
            recommends: None,
            answer: None,
            remark,
            reservation: None,
            awaits: None,
            skipped: None,
        }
    }

    /// The remark of this version, written at the start of 1970, saying this.
    fn remark_of(version: Option<u64>, text: &str) -> Option<web::works::RemarkPage> {
        Some(web::works::RemarkPage {
            version,
            at: 0,
            text: text.to_string(),
            actor: Some(service::Actor::Session("architect".to_string())),
        })
    }

    /// The lines of a question after what it asks and whether it is answered: those of its remark.
    fn remark_lines(q: &QuestionPage, whole: bool) -> Vec<String> {
        question(q, whole, false).split_off(2)
    }

    const NONE_YET: &str = "    no remark on it yet: wf-agents remark <work> scope 2 --text TEXT";

    // The answer to a question, the remark on it and the add of an item are each said with who made them, as the engine
    // kept it; where no one was kept they say so, and none of them reads as the owner's. Fails where one leaves out who,
    // says another maker, or says the owner for none.
    #[test]
    fn an_answer_a_remark_and_the_add_say_who_made_them_and_say_not_kept_for_none() {
        let said = |answer: Option<service::Actor>, remark: Option<service::Actor>| {
            let mut page = scope(remark_of(Some(2), "Take 1."));
            page.remark.as_mut().expect("the remark").actor = remark;
            page.answer = Some(web::works::AnswerPage {
                option: 1,
                at: 5,
                time: None,
                why: None,
                actor: answer,
                wrote: None,
            });
            question(&page, false, false)
        };
        let lines = said(
            Some(service::Actor::Session("assistant".to_string())),
            Some(service::Actor::Owner),
        );
        assert!(
            lines
                .iter()
                .any(|entry| entry == "    answered 1, by the session assistant"),
            "{lines:?}"
        );
        assert!(
            lines
                .iter()
                .any(|entry| entry == "    remark, 1970-01-01 00:00 UTC, by the owner: Take 1."),
            "{lines:?}"
        );
        let mut awaiting = scope(remark_of(Some(2), "Take 1."));
        awaiting.awaits = Some("#7".to_string());
        assert!(
            question(&awaiting, false, false)
                .iter()
                .any(|line| line == "    awaits: #7")
        );
        let lines = said(None, None);
        assert!(
            lines
                .iter()
                .any(|entry| entry == "    answered 1, by someone who was not kept"),
            "{lines:?}"
        );
        assert!(
            lines
                .iter()
                .any(|entry| entry == "    remark, 1970-01-01 00:00 UTC, by someone who was not kept: Take 1."),
            "{lines:?}"
        );
        let mut first = first_of(1, &[]);
        assert!(added(&first, true).contains("at level 1, by someone who was not kept, and has not changed."));
        first.by = Some(service::Actor::Session("architect".to_string()));
        assert!(added(&first, false).ends_with("at level 1, by the session architect; changed since:"));
    }

    // Reference: `wf-agents help show` and `help remark`: under each question its remark, when it was written and that
    // it is on what was asked before where the question was asked anew since; and that its latest version has none,
    // with how to write one, where it stands unanswered. Fails where a remark on an earlier version is taken for one on
    // the latest, or where an answered question or one no version names is said to want one.
    #[test]
    fn a_question_is_shown_with_its_remark_or_that_its_latest_version_has_none_yet() {
        assert_eq!(remark_lines(&scope(None), false), [NONE_YET]);
        // The command that answers it asks for a reason.
        let unanswered = answer_said(&scope(None));
        assert!(
            unanswered.starts_with("    unanswered: wf-agents answer <work> ") && unanswered.ends_with(" --why TEXT"),
            "{unanswered}"
        );
        assert_eq!(
            remark_lines(&scope(remark_of(Some(2), "Take 1.")), false),
            ["    remark, 1970-01-01 00:00 UTC, by the session architect: Take 1."]
        );
        for earlier in [Some(1), None] {
            assert_eq!(
                remark_lines(&scope(remark_of(earlier, "Take 1.")), false),
                [
                    "    remark on what was asked before, 1970-01-01 00:00 UTC, by the session architect: Take 1.",
                    NONE_YET
                ]
            );
        }
        // Answered, it wants no remark, and the one it has is shown.
        let answered = |remark| QuestionPage {
            answer: Some(web::works::AnswerPage {
                option: 1,
                at: 5,
                time: None,
                why: None,
                actor: Some(service::Actor::Owner),
                wrote: None,
            }),
            ..scope(remark)
        };
        assert_eq!(remark_lines(&answered(None), false), Vec::<String>::new());
        assert_eq!(
            remark_lines(&answered(remark_of(Some(2), "Take 1.")), false),
            ["    remark, 1970-01-01 00:00 UTC, by the session architect: Take 1."]
        );
        // No version of its cell's questions names it, so none can be written on it.
        let unnamed = QuestionPage {
            version: None,
            ..scope(None)
        };
        assert_eq!(remark_lines(&unnamed, false), Vec::<String>::new());
    }

    // Reference: principle a-look-brings-back-little: among the rest of a work a remark is one line, cut and saying how
    // to see it whole, however long it is; the questions alone give it whole, line by line. Fails where a remark's
    // length reaches what `show` prints of the work, or where the whole is not given or the cut not said.
    #[test]
    fn a_remark_is_one_line_among_the_rest_of_a_work_and_whole_among_its_questions() {
        let lines = scope(remark_of(Some(2), "Take 1.\n\nIt is short.\n"));
        assert_eq!(
            remark_lines(&lines, false),
            [
                "    remark, 1970-01-01 00:00 UTC, by the session architect: Take 1. (cut: wf-agents show <work> questions)"
            ]
        );
        assert_eq!(
            remark_lines(&lines, true),
            [
                "    remark, 1970-01-01 00:00 UTC, by the session architect:",
                "      Take 1.",
                "      ",
                "      It is short."
            ]
        );
        let long = scope(remark_of(Some(2), &"字".repeat(5_000)));
        let cut = remark_lines(&long, false);
        assert_eq!(cut.len(), 1);
        assert!(cut[0].chars().count() < 2 * PARAGRAPH, "{}", cut[0].chars().count());
        assert!(
            cut[0].ends_with("… (cut: wf-agents show <work> questions)"),
            "{}",
            cut[0]
        );
        assert!(remark_lines(&long, true).concat().contains(&"字".repeat(5_000)));
        // The part of a work that is its questions gives each remark so.
        let mut page = work(0, 0, 0, 1, 1);
        page.questions[0].remark = remark_of(Some(1), "Take 1.\nIt is short.");
        assert!(
            questions_said(&page, 1).ends_with(":\n      Take 1.\n      It is short."),
            "{}",
            questions_said(&page, 1)
        );
        assert!(show(&page, &record(0, &[], SHOWN), 0).contains(": Take 1. (cut: wf-agents show <work> questions)\n"));
    }

    /// The question `scope` asking these lines, with two options.
    fn asking(ask: &str) -> QuestionPage {
        QuestionPage {
            ask: Some(ask.to_string()),
            options: vec![
                web::works::WayPage {
                    does: "All".to_string(),
                    follows: "Slow.".to_string(),
                },
                web::works::WayPage {
                    does: "Part".to_string(),
                    follows: "Fast.".to_string(),
                },
            ],
            recommends: Some(2),
            ..scope(None)
        }
    }

    /// The same question answered with option 1 for this reason.
    fn answered_why(q: QuestionPage, why: &str) -> QuestionPage {
        QuestionPage {
            answer: Some(web::works::AnswerPage {
                option: 1,
                at: 5,
                time: None,
                why: Some(why.to_string()),
                actor: Some(service::Actor::Owner),
                wrote: None,
            }),
            ..q
        }
    }

    // Reference: `help show`: the list gives the first line of what each asks, and where the ask has more, or the
    // question is withdrawn, the command that gives it whole. Fails where a second line is in the list, or where the
    // command is missing or given for an ask that is one line.
    #[test]
    fn the_list_of_questions_gives_the_first_line_of_an_ask_and_the_command_for_the_rest() {
        let long = question(&asking("Which scope?\nSay why."), false, false);
        assert_eq!(
            long[0],
            "  scope (of plan, version 2, waits): Which scope? (cut: wf-agents show <work> questions --name scope)"
        );
        assert!(!long.concat().contains("Say why."), "{long:?}");
        // The work's waits give an ask that is above whole, or say how to read the rest of it.
        let above = question(&asking("Which scope?\nSay why."), false, true);
        assert_eq!(above[0], "  scope (of plan, version 2, waits, its ask is above)");
        let short = question(&asking("Which scope?"), false, false);
        assert_eq!(short[0], "  scope (of plan, version 2, waits): Which scope?");
        let withdrawn = QuestionPage {
            withdrawn: Some("Not needed.".to_string()),
            ..asking("Which scope?")
        };
        assert_eq!(
            question(&withdrawn, false, false),
            [
                "  scope (of plan, version 2, waits): withdrawn: Not needed. (cut: wf-agents show <work> questions --name scope)"
            ]
        );
    }

    // Reference: `help show`, of `--name`: one question whole, every line of its ask, its options, the answer and its
    // reason; of one withdrawn what it last asked, saying it was not answered where it was not. Fails where a line or the
    // reason is left out, where an unanswered withdrawn question is given a command to answer it, or a name the work does
    // not have is not refused.
    #[test]
    fn one_question_is_given_whole_by_its_name_withdrawn_or_not() {
        let mut page = work(0, 0, 0, 1, 1);
        let ask = "Which scope?\nSay why.";
        let withdrawn = |q: QuestionPage| QuestionPage {
            withdrawn: Some("Not needed.".to_string()),
            ..q
        };
        let ways = ["    1. All: Slow.", "    2. Part: Fast. (recommended)"];
        page.questions = vec![answered_why(asking(ask), "It is all.")];
        let said = show_question(7, &page, "scope").expect("the question is given");
        let whole =
            |head: &str, last: &str| [head, "    Which scope?", "    Say why.", ways[0], ways[1], last].join("\n");
        assert_eq!(
            said,
            whole(
                "  scope (of plan, version 2, waits):",
                "    answered 1: \"It is all.\", by the owner"
            )
        );
        page.questions = vec![withdrawn(answered_why(asking(ask), "It is all."))];
        assert_eq!(
            show_question(7, &page, "scope").expect("the question is given"),
            whole(
                "  scope (of plan, version 2, waits): withdrawn: Not needed.",
                "    answered 1: \"It is all.\", by the owner"
            )
        );
        page.questions = vec![withdrawn(asking(ask))];
        let said = show_question(7, &page, "scope").expect("the question is given");
        assert_eq!(
            said,
            whole(
                "  scope (of plan, version 2, waits): withdrawn: Not needed.",
                "    withdrawn unanswered"
            )
        );
        assert!(!said.contains("wf-agents answer"), "{said}");
        let refused = show_question(7, &page, "nothing").expect_err("no question has the name");
        assert!(refused.contains("`wf-agents show 7 questions`"), "{refused}");
    }

    // `--name` gives a question of the part `questions` alone, and is not given with `--from`. Fails where it is read with
    // another part, with no part or with a place.
    #[tokio::test]
    async fn a_question_is_named_only_with_the_part_questions_and_no_place() {
        use clap::Parser;
        let parsed = |args: &[&str]| {
            crate::Cli::try_parse_from(["wf-agents", "show", "7"].into_iter().chain(args.iter().copied()))
        };
        assert!(parsed(&["questions", "--name", "scope"]).is_ok());
        assert!(parsed(&["--name", "scope"]).is_err());
        assert!(parsed(&["questions", "--name", "scope", "--from", "2"]).is_err());
        // Nothing listens at this address: a command that reads anything fails to reach the engine instead.
        let nowhere = SocketAddr::from(([127, 0, 0, 1], 9));
        let of = Of {
            part: Some(Part::Runs),
            name: Some("scope".to_string()),
            ..Of::default()
        };
        let runs = ask_show(nowhere, 7, of, false).await;
        assert!(runs.is_err_and(|why| why.contains("the part `questions` alone")));
    }

    // A remark that is kept is said with what it is on.
    #[test]
    fn a_remark_that_is_kept_is_said_with_the_version_and_the_question_it_is_on() {
        let act = Act::Remark {
            question: "scope".to_string(),
            version: 2,
            text: "Take 1.".to_string(),
        };
        assert_eq!(
            done(7, &act, None),
            "The remark on version 2 of the question scope of work W7 is kept."
        );
    }

    // A remark is on a version of a question of a work, and is given its text by one of two ways: the command has no
    // default for any of them. Fails where it is read with one left out, with both texts or with a version that is no
    // number.
    #[test]
    fn a_remark_is_refused_where_it_does_not_say_what_it_is_on_or_what_it_says() {
        use clap::Parser;
        let said = |args: &[&str]| crate::Cli::try_parse_from(["wf-agents"].into_iter().chain(args.iter().copied()));
        assert!(said(&["remark", "7", "scope", "2", "--text", "Take 1."]).is_ok());
        assert!(said(&["remark", "7", "scope", "2", "--file", "remark.md"]).is_ok());
        assert!(said(&["remark", "7", "scope", "2"]).is_err());
        assert!(said(&["remark", "7", "scope", "--text", "Take 1."]).is_err());
        assert!(said(&["remark", "7", "scope", "latest", "--text", "Take 1."]).is_err());
        assert!(said(&["remark", "7", "scope", "2", "--text", "Take 1.", "--file", "remark.md"]).is_err());
    }

    // A round's miss of its session's cache says why: what differed, that the records do not say, or that nothing
    // before the messages differed, which is a fault of wf-agents.
    #[test]
    fn a_round_that_missed_its_cache_says_why_by_what_differed_or_that_it_is_not_known_or_a_fault() {
        let missed = |differs: &[&str], unknown: bool| web::works::Missed {
            read: 1_200,
            held: 34_340,
            differs: differs.iter().map(|part| part.to_string()).collect(),
            unknown,
        };
        assert_eq!(
            missed_said(2, &missed(&["model", "program_tools"], false)),
            "    round 2 missed its session's cache: read 1200 of the 34340 tokens it held; model, program_tools differed from the call before"
        );
        let unknown = missed_said(2, &missed(&[], true));
        assert!(
            unknown.contains("the cause is not known") && !unknown.contains("fault"),
            "{unknown}"
        );
        let fault = missed_said(2, &missed(&[], false));
        assert!(
            fault.ends_with("nothing before the messages differed, a fault of wf-agents"),
            "{fault}"
        );
    }

    // The runs or the sessions of a work given alone come a hundred at a time, the latest first, each answer saying how
    // many are before them and the place to give those back from; the history and the questions come from a place counted
    // from the first. Fails where an answer gives more than a hundred, or says nothing of what is before it.
    #[test]
    fn a_part_of_a_work_is_given_alone_a_hundred_at_a_time_from_the_place_asked() {
        let page = work(250, 0, 0, 0, 0);
        let latest = show_steps(1, Placed::Runs, &page.steps, None, None);
        let lines: Vec<&str> = latest.lines().collect();
        assert_eq!(lines[0], "Work W1, its runs, the latest 100:");
        assert_eq!(lines[1], "  And 150 earlier: wf-agents show 1 runs --before 151");
        assert_eq!(lines.len(), LISTED + 2);
        assert!(lines[2].starts_with("  run 151 of plan: ") && lines[LISTED + 1].starts_with("  run 250 of plan: "));
        let before = show_steps(1, Placed::Runs, &page.steps, None, Some(151));
        assert!(
            before.starts_with("Work W1, its runs before place 151, the latest 100:\n  And 50 earlier: wf-agents show 1 runs --before 51\n  run 51 of plan: "),
            "{before}"
        );
        let first = show_steps(1, Placed::Runs, &page.steps, None, Some(51));
        assert!(
            first.starts_with("Work W1, its runs before place 51, the latest 50:\n  run 1 of plan: "),
            "{first}"
        );
        assert_eq!(first.lines().count(), 51, "the first answer says nothing more: {first}");
        assert_eq!(
            show_steps(1, Placed::Runs, &page.steps, None, Some(1)),
            "Work W1, its runs before place 1: none."
        );
        assert_eq!(
            show_steps(1, Placed::Sessions, &page.steps, None, None),
            "Work W1, its sessions: none."
        );
        let asked = work(0, 0, 0, 250, 0);
        assert!(
            questions_said(&asked, 101).starts_with("Work W1, its questions, 101 to 200 of 250:"),
            "{}",
            questions_said(&asked, 101)
        );
    }

    // What was read of a work's history is a part of it: the runs before the place given back from are those what comes
    // before the oldest part read counts, and those read from where it begins; the place is the oldest given among those
    // from where the oldest part read begins, never a run still open read with the latest part from before it, which
    // would skip every run between; where fewer runs were read than are given, the earlier ones are given back from where
    // the oldest part read begins, those left out counted, the open run given already not among them. Fails where an open
    // run read from before is taken for the place, where a run read twice is counted twice, or where what was not read
    // is left uncounted.
    #[test]
    fn the_runs_given_back_from_a_place_are_counted_and_skip_none_where_an_open_run_was_read_from_before() {
        // Steps 41 to 60 read, runs at each, and run 3, still open, read with the latest part from before them.
        let page = work(60, 0, 0, 0, 0);
        let mut steps: Vec<Step> = page.steps.iter().filter(|step| step.at() > 40).cloned().collect();
        steps.insert(0, page.steps[2].clone());
        let earlier = Earlier {
            before: 41,
            runs: 40,
            sessions: 0,
            began: Default::default(),
            halts: Vec::new(),
        };
        let shown = latest_placed(&steps, Some(&earlier), 1, Placed::Runs, SHOWN);
        assert_eq!(shown[0], "  And 50 earlier: wf-agents show 1 runs --before 51");
        assert!(shown[1].starts_with("  run 51 of plan: "), "{shown:?}");
        // Fewer read than given: all are given, run 3 among them, and the 39 left out from where the part begins.
        let few = latest_placed(&steps, Some(&earlier), 1, Placed::Runs, 100);
        assert_eq!(few[0], "  And 39 earlier: wf-agents show 1 runs --before 41");
        assert!(few[1].starts_with("  run 3 of plan: "), "{few:?}");
        // A hundred given, run 3 the oldest of them: the place is the oldest of those the parts read in their order.
        let page = work(200, 0, 0, 0, 0);
        let mut steps: Vec<Step> = page.steps.iter().filter(|step| step.at() >= 102).cloned().collect();
        steps.insert(0, page.steps[2].clone());
        let earlier = Earlier {
            before: 102,
            runs: 101,
            sessions: 0,
            began: Default::default(),
            halts: Vec::new(),
        };
        let hundred = latest_placed(&steps, Some(&earlier), 1, Placed::Runs, LISTED);
        assert_eq!(hundred[0], "  And 100 earlier: wf-agents show 1 runs --before 102");
        assert!(
            hundred[1].starts_with("  run 3 of plan: ") && hundred[2].starts_with("  run 102 of plan: "),
            "{hundred:?}"
        );
    }

    // The sessions before the parts read are those what comes before the oldest part read counts: four sessions read,
    // and nine before them. Fails where the sessions not read are left out.
    #[test]
    fn the_sessions_not_read_are_counted_as_what_comes_before_the_part_read_says() {
        let page = work(0, 13, 0, 0, 0);
        let steps: Vec<Step> = page.steps.iter().filter(|step| step.at() >= 10).cloned().collect();
        let earlier = Earlier {
            before: 10,
            runs: 0,
            sessions: 9,
            began: Default::default(),
            halts: Vec::new(),
        };
        let shown = latest_placed(&steps, Some(&earlier), 1, Placed::Sessions, SHOWN);
        assert_eq!(shown[0], "  And 9 earlier: wf-agents show 1 sessions --before 10");
        assert_eq!(shown.len(), 5, "{shown:?}");
    }

    /// The part of the history of [`work`] of `runs` runs before a place, of fifty runs, as the engine gives it, with its
    /// run 3 still open where it is the latest part, and a copy of run 3 marked by a run of no cell where it is not.
    fn engine_part(runs: u64, before: Option<u64>) -> StepsPart {
        let page = work(runs, 0, 0, 0, 0);
        // default: the latest part is of the steps before none.
        let below: Vec<Step> = (page.steps.into_iter())
            .filter(|step| step.at() < before.unwrap_or(u64::MAX))
            .collect();
        let from = below.len().saturating_sub(50);
        let mut steps = below[from..].to_vec();
        if before.is_none() && from > 2 {
            steps.insert(0, below[2].clone());
        }
        if before.is_some()
            && from <= 2
            && below.len() > 2
            && let Step::Run(run) = &mut steps[2 - from]
        {
            run.cell = String::new();
        }
        let earlier = (from > 0).then(|| Earlier {
            before: below[from].at(),
            runs: from as u64,
            sessions: 0,
            began: Default::default(),
            halts: Vec::new(),
        });
        StepsPart {
            steps,
            blocks: Vec::new(),
            earlier,
        }
    }

    // Two parts read back are joined: each block's versions once, the later part's copy of one both hold kept, its
    // counts the later part's, and a block only the part before names taken whole; of what comes before them, the part
    // before's place and counts, when a cell ran before its first run read as the part before says of a cell with a run
    // in it and else as the later part does, and each call once. Fails where a version or a call is held twice or lost,
    // the later part's word on a block or a version is not kept, or a cell's run before is taken from the later part
    // where its first run read is in the part before.
    #[test]
    fn two_parts_read_back_are_joined_each_version_and_call_once_and_the_part_before_says_what_came_before() {
        use web::works::{Block, HaltRow, Version};
        let version = |number: u64, read: bool| Version {
            at: number * 10,
            number,
            time: number * 10,
            by: Writer::Owner,
            meaning: Some(number),
            value: None,
            said_to: None,
            chars: Some(5),
            unreadable: None,
            empty: false,
            reply: false,
            read,
            taken: false,
            replies_to: None,
        };
        let block = |name: &str, count: u64, versions: Vec<Version>| Block {
            name: name.to_string(),
            count,
            held: count,
            writer: None,
            lines: None,
            versions,
        };
        let later = vec![block("text", 9, vec![version(7, true), version(9, true)])];
        let before = vec![
            block("text", 7, vec![version(3, false), version(7, false)]),
            block("request", 2, vec![version(2, false)]),
        ];
        let joined = blocks_joined(later, before);
        assert_eq!(
            joined,
            vec![
                block("request", 2, vec![version(2, false)]),
                block("text", 9, vec![version(3, false), version(7, true), version(9, true)]),
            ]
        );
        let halt = |halt: u64| HaltRow {
            halt,
            what: Halt::Tool {
                name: "run_tests".to_string(),
                input: String::new(),
            },
            actor: None,
            made: halt,
            done: Some(halt + 1),
            chars: None,
            unreadable: None,
            sent_in: None,
            time: None,
            size: None,
        };
        let earlier = |before: u64, began: &[(&str, u64)], halts: &[u64]| Earlier {
            before,
            runs: before / 10,
            sessions: 0,
            began: (began.iter()).map(|(cell, at)| (cell.to_string(), *at)).collect(),
            halts: halts.iter().map(|at| halt(*at)).collect(),
        };
        // The part before holds runs of `plan`, and of `review`, whose first run read is there with no run before it.
        let mut steps: Vec<Step> = (work(2, 0, 0, 0, 0).steps.into_iter())
            .filter(|step| matches!(step, Step::Run(_)))
            .collect();
        let mut review = steps[0].clone();
        if let Step::Run(run) = &mut review {
            run.cell = "review".to_string();
        }
        steps.push(review);
        let later = earlier(500, &[("plan", 450), ("build", 300), ("review", 420)], &[40, 70]);
        let before = earlier(100, &[("plan", 50)], &[40, 20]);
        assert_eq!(
            earlier_joined(Some(later.clone()), Some(before), &steps),
            Some(earlier(100, &[("plan", 50), ("build", 300)], &[20, 40, 70]))
        );
        assert_eq!(
            earlier_joined(Some(later), None, &steps),
            None,
            "nothing comes before the part before"
        );
    }

    // A work's history is read back a part at a time until what is read is enough, nothing comes before it, or ten parts
    // were read, and a run still open read twice is kept once, as the first read gave it. Fails where the reading goes on
    // past what is enough or past ten parts, or keeps a run twice or the later copy.
    #[tokio::test]
    async fn a_works_history_is_read_back_a_part_at_a_time_to_a_bound() {
        let fetched = std::cell::RefCell::new(Vec::new());
        let fetch = |runs: u64| {
            let fetched = &fetched;
            move |before: u64| {
                fetched.borrow_mut().push(before);
                std::future::ready(Ok(engine_part(runs, Some(before))))
            }
        };
        // Enough once a hundred runs are read: the latest part and one before it.
        let read = read_back(
            engine_part(1000, None),
            |steps| placed_of(steps, Placed::Runs) >= 100,
            fetch(1000),
        )
        .await
        .expect("read");
        assert_eq!(fetched.borrow().as_slice(), [951]);
        assert_eq!(placed_of(&read.steps, Placed::Runs), 101);
        // Never enough: ten parts are read, the first and nine before it, and what comes before the oldest is said.
        fetched.borrow_mut().clear();
        let read = read_back(engine_part(1000, None), |_| false, fetch(1000))
            .await
            .expect("read");
        assert_eq!(fetched.borrow().len(), PARTS_READ - 1);
        assert_eq!(read.earlier.map(|earlier| earlier.before), Some(501));
        // Back to the first step of a short work: run 3, open, read with the latest part and again with the first, is
        // kept once, as the latest part gave it.
        fetched.borrow_mut().clear();
        let read = read_back(engine_part(120, None), |_| false, fetch(120))
            .await
            .expect("read");
        assert_eq!(fetched.borrow().as_slice(), [71, 21]);
        assert_eq!(read.earlier, None);
        let threes: Vec<&Step> = read.steps.iter().filter(|step| step.at() == 3).collect();
        assert!(
            matches!(threes.as_slice(), [Step::Run(run)] if run.cell == "plan"),
            "{threes:?}"
        );
        assert_eq!(placed_of(&read.steps, Placed::Runs), 120);
    }

    /// An engine that answers each path the way `answer` gives, and any other with "404 Not Found", on a thread of its
    /// own; its address, and every path it was asked, in the order asked.
    fn answering(
        answer: impl Fn(&str) -> Option<String> + Send + 'static,
    ) -> (SocketAddr, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
        use std::io::{Read, Write};

        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).expect("a port is free");
        let address = listener.local_addr().expect("the port is known");
        let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let kept = asked.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else {
                    return;
                };
                let mut head = Vec::new();
                let mut byte = [0u8; 1];
                while !head.ends_with(b"\r\n\r\n") && matches!(stream.read(&mut byte), Ok(1)) {
                    head.push(byte[0]);
                }
                let head = String::from_utf8_lossy(&head).to_string();
                let path = head.split_whitespace().nth(1).unwrap_or_default().to_string();
                kept.lock().expect("the paths are kept").push(path.clone());
                let (status, body) = match answer(&path) {
                    Some(body) => ("200 OK", body),
                    None => ("404 Not Found", "{\"error\": \"Nothing is here.\"}".to_string()),
                };
                let response = format!(
                    "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\
                     connection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(response.as_bytes());
            }
        });
        (address, asked)
    }

    // `text` finds the item's work by the item's graph, whose row names it, and reads that work: the list of every item,
    // which grows with the project, is not asked for. Fails where `text` reads every item to find one.
    #[tokio::test]
    async fn text_finds_the_items_work_by_its_graph_and_not_the_list_of_items() {
        let page = work(0, 0, 0, 0, 0);
        let number = page.summary.number;
        let graph = web::plan::Graph {
            item: web::plan::Row {
                item: 1,
                work: number,
                title: page.title.clone(),
                level: None,
                project: None,
                tags: Vec::new(),
                standing: web::plan::Standing::Going,
            },
            up: Vec::new(),
            down: Vec::new(),
            left_out: 0,
        };
        let work_path = format!("/api/v1/works/{number}");
        let (address, asked) = answering(move |path| match path {
            "/api/v1/plan/graph/1?depth=1" => serde_json::to_string(&graph).ok(),
            path if path == work_path => serde_json::to_string(&page).ok(),
            _ => None,
        });
        let said = ask_text(address, 1, None, false).await;
        assert!(said.is_ok(), "{said:?}");
        let asked = asked.lock().expect("the paths are kept").clone();
        assert_eq!(
            asked,
            [
                "/api/v1/plan/graph/1?depth=1".to_string(),
                format!("/api/v1/works/{number}")
            ]
        );
    }

    // The runs and the sessions are given back from a place with `--before`, and the history and the questions from a
    // time and from a place counted from the first, with `--before` and `--from` in turn: the other flag is refused
    // before anything is read. Fails where a flag of the other kind is taken.
    #[tokio::test]
    async fn the_flag_of_the_other_kind_of_part_is_refused_before_anything_is_read() {
        // Nothing listens at this address: a command that reads anything fails to reach the engine instead.
        let nowhere = SocketAddr::from(([127, 0, 0, 1], 9));
        let of = |part, from, before, before_time| Of {
            part: Some(part),
            from,
            before,
            before_time,
            name: None,
        };
        let runs = ask_show(nowhere, 1, of(Part::Runs, Some(1), None, None), false).await;
        assert_eq!(
            runs,
            Err("The runs and the sessions of a work are given back from a place, the latest first: use `--before PLACE`, \
                 not `--from`."
                .to_string())
        );
        let from_time =
            "What happened to a work's item is given back from a time, the latest first: use `--before-time TIME`.";
        for (from, before) in [(Some(1), None), (None, Some(5))] {
            let history = ask_show(nowhere, 1, of(Part::History, from, before, None), false).await;
            assert_eq!(history, Err(from_time.to_string()));
        }
        let sessions = ask_show(nowhere, 1, of(Part::Sessions, None, None, Some(5)), false).await;
        assert!(sessions.is_err_and(|why| why.ends_with("use `--before PLACE`, not `--before-time`.")));
        let questions = ask_show(nowhere, 1, of(Part::Questions, None, Some(5), None), false).await;
        assert_eq!(
            questions,
            Err("The questions of a work are given from a place counted from the first: use `--from N`, not `--before`."
                .to_string())
        );
    }

    // What happened to an item is one history in the order it happened, as the latest page of its record holds it: the
    // changes made to it, the cancels and reopens of its work, and what a person did to the work, each by whom; with how
    // many came before the page and the command that gives them, the adding not counted. The pause a reopen makes is the
    // engine's record's to leave out (`web::record`).
    #[test]
    fn an_items_history_holds_its_changes_cancels_and_reopens_in_the_order_they_happened() {
        let steps = [
            Step::Cancelled {
                at: 1,
                time: 15,
                why: None,
                actor: Some(service::Actor::Session("assistant".to_string())),
            },
            Step::Reopened {
                at: 2,
                time: 25,
                why: "Wanted after all.".to_string(),
                actor: Some(service::Actor::Owner),
            },
            Step::Paused {
                at: 3,
                time: 17,
                by: Pauser::Owner,
                why: Some("Wait for the review.".to_string()),
                actor: None,
            },
        ];
        let lines = [
            "Work W1, what happened to its item, the latest 5:".to_string(),
            format!("  {}: tagged t1, by someone who was not kept", utc(10)),
            format!(
                "  {}: cancelled, by the session assistant, no reason being given",
                utc(15)
            ),
            format!(
                "  {}: paused, by someone who was not kept, because \"Wait for the review.\"",
                utc(17)
            ),
            format!("  {}: tagged t2, by the session architect", utc(20)),
            format!("  {}: reopened, by the owner, because \"Wanted after all.\"", utc(25)),
        ];
        assert_eq!(history_said(&record(2, &steps, LISTED)), lines.join("\n"));
        // A page that does not reach the adding says how many came before it, the adding not among them.
        let latest = [
            "Work W1, what happened to its item, the latest 2:".to_string(),
            "  And 3 earlier: wf-agents show 1 history --before-time 20".to_string(),
            lines[4].clone(),
            lines[5].clone(),
        ];
        assert_eq!(history_said(&record(2, &steps, 2)), latest.join("\n"));
        let page = work(0, 0, 2, 0, 0);
        assert!(show(&page, &record(2, &steps, SHOWN), 0).contains("; changed since:\n"));
        let unchanged = record(0, &[], SHOWN);
        assert!(show(&work(0, 0, 0, 0, 0), &unchanged, 0).contains(", and has not changed.\nCells:\n"));
    }

    // A text a person wrote, a letting on, a letting go and an end as merged outside the engine are each said in the
    // history with who did it, the architect of a project by the project's name, and with no one kept they say that it
    // was not kept, never the owner; a letting on and a letting go say why where a reason was kept with them. Fails
    // where one of these lines leaves out who, gives another, or says the owner for none, or where a letting on or a
    // letting go leaves out its reason.
    #[test]
    fn a_text_written_a_letting_on_a_letting_go_and_a_merge_outside_say_who_did_them() {
        let page = |actor: Option<service::Actor>| {
            let steps = [
                Step::Wrote {
                    at: 1,
                    time: 10,
                    block: "request".to_string(),
                    by: web::works::Writer::Owner,
                    changed: true,
                    value: None,
                    chars: Some(9),
                    unreadable: None,
                    actor: actor.clone(),
                    why: Some("It was too vague.".to_string()),
                },
                Step::Resumed {
                    at: 2,
                    time: 20,
                    actor: actor.clone(),
                    why: Some("The review it waited for is done.".to_string()),
                },
                Step::LetGo {
                    at: 3,
                    time: 30,
                    cell: "plan".to_string(),
                    actor: actor.clone(),
                    why: Some("The round that followed it made progress.".to_string()),
                },
                Step::MergedOutside {
                    at: 4,
                    time: 40,
                    why: Some("It went in by hand.".to_string()),
                    actor,
                },
            ];
            record(0, &steps, LISTED)
        };
        let lines = |who: &str| {
            [
                "Work W1, what happened to its item, the latest 4:".to_string(),
                format!("  {}: wrote request, by {who}, because \"It was too vague.\"", utc(10)),
                format!(
                    "  {}: let on, by {who}, because \"The review it waited for is done.\"",
                    utc(20)
                ),
                format!(
                    "  {}: let plan go on, by {who}, because \"The round that followed it made progress.\"",
                    utc(30)
                ),
                format!(
                    "  {}: merged outside the engine, by {who}, because \"It went in by hand.\"",
                    utc(40)
                ),
            ]
            .join("\n")
        };
        let session = Some(service::Actor::Session("assistant".to_string()));
        assert_eq!(history_said(&page(session)), lines("the session assistant"));
        assert_eq!(history_said(&page(Some(service::Actor::Owner))), lines("the owner"));
        assert_eq!(history_said(&page(None)), lines("someone who was not kept"));
        // The architect of a project, as the engine's interface gives it.
        let architect: service::Actor =
            serde_json::from_str(r#"{"Architect":{"project":"wf-agents","work":1,"run":4,"call":9}}"#)
                .expect("the architect is read");
        assert_eq!(
            history_said(&page(Some(architect))),
            lines("the architect of wf-agents")
        );
    }

    #[test]
    fn the_record_shows_an_architects_session_request_and_keeps_the_owners_session_wording() {
        let actor = serde_json::from_str(r#"{"Architect":{"project":"wf-agents","work":1,"run":4,"call":9}}"#)
            .expect("the architect is read");
        let step = |at, why, actor, reason| Step::Session {
            at,
            time: at,
            line: "engineer".to_string(),
            why,
            actor,
            reason,
        };
        let request = step(
            10,
            SessionWhy::Architect,
            Some(actor),
            Some("Begin the next review fresh.".into()),
        );
        let historical = step(20, SessionWhy::Owner, None, None);
        let history = history_said(&record(0, &[request, historical], LISTED));
        assert!(history.contains(
            "requested a new session for engineer, by the architect of wf-agents, because \"Begin the next review fresh.\""
        ), "{history}");
        assert_eq!(session_why(&SessionWhy::Owner), "a new one, as the owner asked");
    }

    // The item's own text is what a person wrote in a block people write, as the flow declares them, the architect and a
    // session as much as the owner: never a person's words to a cell or an answer, nor what a cell or the outside wrote.
    #[test]
    fn the_item_s_own_text_is_what_a_person_wrote_in_the_blocks_people_write() {
        use web::view::{Block as Declared, ReadBy, WrittenBy};
        use web::works::{Block, Version};

        let declared = |name: &str, people: bool, outside: Option<&str>| Declared {
            name: name.to_string(),
            values: None,
            default: None,
            what: None,
            writes: Vec::new(),
            written_by: WrittenBy {
                cells: Vec::new(),
                people,
                outside: outside.map(str::to_string),
                changed_by: None,
            },
            read_by: ReadBy {
                cells: Vec::new(),
                conditions: Vec::new(),
                tests: Vec::new(),
                shown: false,
            },
        };
        let written = |name: &str, at: u64, by: Writer| Block {
            name: name.to_string(),
            count: 1,
            held: 1,
            lines: None,
            writer: match &by {
                Writer::Run { cell, .. } => Some(cell.clone()),
                Writer::Owner
                | Writer::Architect { .. }
                | Writer::Session { .. }
                | Writer::Unknown
                | Writer::Outside => None,
            },
            versions: vec![Version {
                at,
                number: 1,
                time: at,
                by,
                meaning: Some(1),
                value: None,
                said_to: None,
                chars: Some(5),
                unreadable: None,
                empty: false,
                reply: false,
                read: false,
                taken: false,
                replies_to: None,
            }],
        };
        let mut page = work(0, 0, 0, 0, 0);
        page.flow.as_mut().expect("a work going on has its flow").blocks = vec![
            declared("request", true, None),
            declared("plan_words", false, Some("words")),
            declared("plan_questions", false, Some("answer")),
            declared("main", false, Some("main")),
        ];
        page.blocks = vec![
            written("request", 1, Writer::Owner),
            written("plan_words", 2, Writer::Owner),
            written("plan_questions", 3, Writer::Owner),
            written("main", 4, Writer::Outside),
        ];
        assert_eq!(texts_of(&page, None), Ok(vec![("request".to_string(), 1)]));
        // The architect's, a session's, and one whose writer the work did not keep are the item's own text as well.
        for by in [
            Writer::Architect {
                project: "wf-agents".to_string(),
            },
            Writer::Session {
                name: "architect".to_string(),
            },
            Writer::Unknown,
        ] {
            page.blocks[0] = written("request", 1, by);
            assert_eq!(texts_of(&page, None), Ok(vec![("request".to_string(), 1)]));
        }
        // A work that ended is given no flow: its item's text is what the card of its version shows.
        page.flow = None;
        page.outline.card = vec![web::view::CardShown::Name("request".to_string())];
        assert_eq!(texts_of(&page, None), Ok(vec![("request".to_string(), 1)]));
    }

    #[test]
    fn a_text_that_cannot_be_read_is_said_to_be_so_and_given_no_count() {
        use web::works::{Block, Version};

        let why = "request cannot be read: the store is gone";
        let mut page = work(0, 0, 0, 0, 0);
        page.blocks = vec![Block {
            name: "request".to_string(),
            count: 1,
            held: 1,
            lines: None,
            writer: None,
            versions: vec![Version {
                at: 1,
                number: 1,
                time: 1,
                by: Writer::Owner,
                meaning: Some(1),
                value: None,
                said_to: None,
                chars: None,
                unreadable: Some(why.to_string()),
                empty: false,
                reply: false,
                read: false,
                taken: false,
                replies_to: None,
            }],
        }];
        // What the version's page gives as the content of such a version is the reason it cannot be read.
        let texts = [("request".to_string(), why.to_string())];
        for whole in [false, true] {
            let said = text_said(1, &page, &texts, whole, true);
            assert_eq!(said.lines().skip(1).collect::<Vec<_>>(), [format!("request: {why}")]);
        }
    }

    #[test]
    fn a_text_in_short_is_each_sections_heading_and_first_paragraph_cut() {
        let long = "word ".repeat(100);
        let text = format!("Before any heading.\n\n# One\nFirst of one.\n\nSecond of one.\n## Two\n{long}\n");
        let said = short(&text);
        assert!(said.cut);
        assert_eq!(
            said.lines[..4],
            ["Before any heading.", "# One", "First of one.", "## Two"]
        );
        assert_eq!(said.lines[4].chars().count(), PARAGRAPH + 1);
        assert!(said.lines[4].ends_with('…'));
        let whole = short("Only this.");
        assert_eq!((whole.lines, whole.cut), (vec!["Only this.".to_string()], false));
    }

    #[test]
    fn an_item_that_continues_something_says_so_where_it_is_listed_and_where_its_history_is_told() {
        let continuing = Some(Continues::Pull { number: 226 });
        let mut first = first_of(1, &[]);
        assert!(!added(&first, true).contains("continuing"));
        first.continues = continuing.clone();
        assert!(
            added(&first, true).contains(", continuing pull request 226"),
            "{}",
            added(&first, true)
        );
        assert_eq!(
            item_changed(&ItemChanged::Continues {
                continues: Some(Continues::Branch {
                    name: "old".to_string()
                })
            }),
            "came to continue the branch old"
        );
        assert_eq!(
            item_changed(&ItemChanged::Continues { continues: None }),
            "no longer continues anything"
        );
    }

    // `show` is where more of each text is, which a line of `list` cuts to its first line: its `Now` line gives each up
    // to a bound, and a reason of a wait on the owner is in its own section, given so too; each says how many characters
    // it left out and the command that gives the whole, and `show --whole` gives the whole. Fails where a text enters
    // `show` past the bound, or is cut without saying so, or is not whole where the whole is asked for.
    #[test]
    fn show_gives_each_text_the_list_cuts_within_a_bound_and_whole_where_asked() {
        let text = long_text();
        let length = text.chars().count();
        let left = format!(" (cut: {SHOWN_TEXT} of {length} characters; the whole: `wf-agents show 1 --whole`)");
        let head: String = text.chars().take(SHOWN_TEXT).collect();
        // What the first SHOWN_TEXT characters hold of the text's second line, and one more than that.
        let past = "b".repeat(SHOWN_TEXT - 301 + 1);
        assert!(length > SHOWN_TEXT && head.contains(&past[1..]) && !head.contains(&past));
        for (source, now_of) in texted() {
            let mut page = work(0, 0, 0, 0, 0);
            let base = {
                page.summary.now = now_of("Short.");
                show(&page, &record(0, &[], SHOWN), 0).chars().count()
            };
            page.summary.now = now_of(&text);
            let shown = show(&page, &record(0, &[], SHOWN), 0);
            // A question for a person is said in quotes, its newline written as the two characters of it.
            let (said_head, said_whole) = if source == "a question for a person" {
                (format!("{head:?}"), format!("{text:?}"))
            } else {
                (head.clone(), text.clone())
            };
            assert!(shown.contains(&format!("{said_head}{left}")), "{source}: {shown}");
            assert!(
                !shown.contains(&past),
                "{source}: more than the bound of the text is in `show`"
            );
            assert!(
                shown.chars().count() <= base + SHOWN_TEXT + left.chars().count() + 1,
                "{source}: `show` of {} characters, where its skeleton takes {base}",
                shown.chars().count()
            );
            let whole = show_as(&page, &record(0, &[], SHOWN), 0, Fit::Whole);
            assert!(
                whole.contains(&said_whole),
                "{source}: the whole text is not in `show --whole`"
            );
            assert!(!whole.contains("(cut"), "{source}");
        }
        let mut page = work(0, 0, 0, 0, 0);
        page.summary.waits = vec![web::works::Wait {
            key: "answer-way".to_string(),
            why: text.clone(),
            architect: None,
            ends: web::works::Ends::Answer {
                question: "way".to_string(),
                version: Some(1),
            },
        }];
        let shown = show(&page, &record(0, &[], SHOWN), 0);
        assert!(shown.contains("\nWaits for a person:\n  answer-way: "), "{shown}");
        for line in head.lines() {
            assert!(shown.contains(line), "a line of the reason's beginning is left out");
        }
        assert!(shown.contains(&left), "{shown}");
        assert!(!shown.contains(&past), "{shown}");
        let whole = show_as(&page, &record(0, &[], SHOWN), 0, Fit::Whole);
        for line in text.lines() {
            assert!(
                whole.contains(line),
                "a line of the reason is left out of `show --whole`"
            );
        }
        assert!(!whole.contains("(cut"), "{whole}");
    }

    // A text within the bound is given as it is, where `show` is not asked for the whole, and a tool's call is given
    // with its input, cut as any text is.
    #[test]
    fn show_gives_a_text_within_the_bound_as_it_is_and_a_tool_calls_input_cut() {
        let mut page = work(0, 0, 0, 0, 0);
        let short = "c".repeat(SHOWN_TEXT);
        page.summary.now = Now::Fault { words: short.clone() };
        let shown = show(&page, &record(0, &[], SHOWN), 0);
        assert!(shown.contains(&short) && !shown.contains("(cut"), "{shown}");
        page.summary.now = Now::Fault {
            words: format!("{short}c"),
        };
        assert!(show(&page, &record(0, &[], SHOWN), 0).contains("(cut: 2000 of 2001 characters;"));
        let input = format!("{{\"checks\":[\"{}\"]}}", "lint".repeat(1_000));
        page.summary.now = Now::Waits {
            at: "plan".to_string(),
            on: vec![Waited::Halt {
                halt: 2,
                who: None,
                what: Halt::Tool {
                    name: "run_tests".to_string(),
                    input: input.clone(),
                },
                made: 0,
                at: None,
                queued_for: None,
                waiting_for_resume: false,
                machine: None,
                held: None,
            }],
        };
        let shown = show(&page, &record(0, &[], SHOWN), 0);
        assert!(
            shown.contains("the tool run_tests on \"{\\\"checks\\\":[\\\"lintlint"),
            "{shown}"
        );
        assert!(shown.contains("wf-agents show 1 --whole"), "{shown}");
        assert!(!shown.contains(&"lint".repeat(1_000)), "{shown}");
        assert!(show_as(&page, &record(0, &[], SHOWN), 0, Fit::Whole).contains(&"lint".repeat(1_000)));
    }

    // A wait that is let go on by a command of its own says it beneath. Fails where a limit's wait names no command.
    #[test]
    fn a_wait_at_a_limit_is_listed_with_the_command_that_lets_it_go_on() {
        let mut page = work(0, 0, 0, 0, 0);
        let wait = |ends: serde_json::Value| {
            serde_json::from_value(serde_json::json!({ "key": "limit", "why": "At its limit.", "ends": ends }))
                .expect("a wait reads")
        };
        page.summary.waits = vec![
            wait(serde_json::json!({ "kind": "goOn", "halt": 3 })),
            wait(serde_json::json!({ "kind": "letGo", "cell": "plan" })),
        ];
        let number = page.summary.number;
        let said = waits_said(&page.summary, Fit::Whole).join("\n");
        assert!(
            said.contains(&format!("let it go on: wf-agents let-go {number} --halt 3")),
            "{said}"
        );
        assert!(
            said.contains(&format!("let it go on: wf-agents let-go {number} plan")),
            "{said}"
        );
    }

    // A cancel taken while the work has not ended says what it does, as a line of a list does: a long text of it is cut to its
    // first line with where more is. Fails where the text enters the message whole.
    #[test]
    fn a_cancel_taken_says_what_the_work_still_does_within_a_line() {
        let said = cancel_taken(4, 3, &Now::Fault { words: long_text() });
        assert!(said.starts_with("The cancel of work W4 is taken: "), "{said}");
        assert!(said.contains("(cut; more in `wf-agents show 4`)"), "{said}");
        assert!(!said.contains(&"b".repeat(10)), "{said}");
    }
}
