//! `wait`: what needs whoever plans the work, and the words that say each thing that does.

use std::net::SocketAddr;

use flow::agents::sentence;
use hyper::Method;
use web::attention::{Asked as AskedAhead, Attention, Behind, Line, Mark, Of, Stuck, Unremarked};
use web::system::{NightlyReason, NightlyRed, RedCheck, RedTest, RedWorkflow};
use web::works::{Ends, Now, Pauser, Wait};

use super::present::{self, reason_clause, shared_wait};
use super::said::{Fit, architect_name, cut_title, duration, excerpt, numbers, utc, who};
use super::{clock, item_number, send, work_number};

/// Waits for what needs whoever plans the work.
pub(super) async fn ask_wait(
    address: SocketAddr,
    since: Option<String>,
    longest: Option<u64>,
) -> Result<String, String> {
    // Read here, so that a mark that is none is refused in its own words and never put in a path.
    let mut since =
        (since.as_deref().map(Mark::read).transpose()).map_err(|unreadable| format!("{}.", unreadable.0))?;
    loop {
        // default: `longest` is optional on the command line and defaults to the time the engine holds a
        // look.
        let mut path = format!("/api/v1/attention?wait={}", longest.unwrap_or(HOLD));
        if let Some(mark) = &since {
            path.push_str(&format!("&since={mark}"));
        }
        let answer: Attention = send(address, Method::GET, &path, None::<&()>).await?;
        if longest.is_some() || !answer.lines.is_empty() {
            break Ok(attention(&answer, clock()));
        }
        since = Some(Mark::read(&answer.mark).map_err(|_| {
            format!(
                "The engine answered with a mark that cannot be read: {:?}.",
                answer.mark
            )
        })?);
    }
}

/// How many seconds a request of `wait` with no time of its own is held open before it is asked again with the mark
/// it was answered with: long enough to cost nothing, short enough that an engine gone unanswering is found out.
const HOLD: u64 = 3600;

/// What the engine's own pause of the works going on, as it started, is, in words, with how many it still holds.
fn started_held(works: u64) -> String {
    format!(
        "The engine started with works going on and paused them together until the owner has looked: {works} still wait, \
         and none begins a round but to answer a note, until `wf-agents resume --all` or each is let on"
    )
}

/// What needs the planner, a line each, then how many more there are, and how to ask again from here. An answer to a
/// call with no mark says that what it gives is everything that stands.
fn attention(answer: &Attention, now: u64) -> String {
    let mut lines = Vec::new();
    match (answer.whole, answer.lines.is_empty()) {
        (true, true) => lines.push("Nothing stands to be handled; what comes is given as it comes.".to_string()),
        (false, true) => lines.push("Nothing new since the mark.".to_string()),
        (true, false) => lines.push("Everything that stands to be handled, most pressing first:".to_string()),
        (false, false) => {}
    }
    for line in &answer.lines {
        lines.push(heed(line, now));
    }
    if answer.left_out > 0 {
        lines.push(format!("And {} more, given at once from this mark.", answer.left_out));
    }
    lines.push(format!("Next: wf-agents wait --since {}", answer.mark));
    lines.join("\n")
}

/// One thing for the planner: the item and its work, what it does, and since when.
pub(super) fn heed(line: &Line, now: u64) -> String {
    let (of, said) = match line {
        Line::UsageCeiling {
            account,
            ceiling,
            until,
            ..
        } => {
            return format!(
                "{account} reached its {}% ceiling for {}. New rounds wait until {}.",
                ceiling.percent,
                ceiling.window,
                utc(*until)
            );
        }
        Line::ProviderLimit { account, until, .. } => {
            return match until {
                Some(at) => format!(
                    "The provider reported a usage limit for {account}. New rounds wait until {}.",
                    utc(*at)
                ),
                None => format!("New rounds wait for the provider to lift {account}'s usage limit."),
            };
        }
        Line::Together {
            since,
            by_owner,
            by_engine,
        } => {
            let mut said = Vec::new();
            if *by_engine > 0 {
                said.push(format!("{}.", started_held(*by_engine)));
            }
            if *by_owner > 0 {
                said.push(format!(
                    "The owner, a session or an architect of a project paused {by_owner} works together: none begins a round but to answer a person's words to its cell."
                ));
            }
            return format!("{} For {}.", said.join(" "), duration(now.saturating_sub(*since)));
        }
        Line::MainRed {
            since,
            project,
            tests,
            checks,
            workflows,
            works,
            nightly,
        } => {
            let red = RedOnMain {
                tests,
                checks,
                workflows,
                works,
                nightly,
            };
            return main_red(project, red, duration(now.saturating_sub(*since)));
        }
        Line::NightlyUnknown {
            since,
            project,
            workflow,
            reason,
        } => {
            return nightly_unknown(project, workflow, reason, *since, now);
        }
        // The engine moved the agents to another account at a usage limit: told once, as it comes.
        Line::Moved {
            since,
            from,
            to,
            left_resets,
            left_ceiling,
        } => {
            return account_moved(
                from.as_deref(),
                to,
                *left_resets,
                left_ceiling.as_ref(),
                duration(now.saturating_sub(*since)),
            );
        }
        // The engine added an observation, for a work or for none, which stands until handled.
        Line::Observed {
            of,
            since,
            observation,
            title,
        } => {
            let title = title
                .as_deref()
                // default: an observation the engine added with no title is said by its number alone.
                .map_or_else(String::new, |title| format!(" \"{title}\""));
            // default: an observation of no work is said without the item and the work it is for.
            let for_the_work = of.as_ref().map_or_else(String::new, |of| {
                format!(
                    " for item {item} \"{item_title}\", work {work}",
                    item = item_number(of.item),
                    item_title = cut_title(&of.title),
                    work = work_number(of.work),
                )
            });
            return format!(
                "The engine added observation O{observation}{title}{for_the_work}, {held} ago; it stands until an item \
                 takes it in or it is deleted (`wf-agents observations` lists it).",
                held = duration(now.saturating_sub(*since)),
            );
        }
        // The shared wait, and where the agents' command line cannot run, what the owner does, said here alone.
        Line::Agents { since, outage: o, mend } => {
            let held = duration(now.saturating_sub(*since));
            return shared_wait(o, Some(&held), mend.as_deref());
        }
        // How long first, as what a stall says ends as a sentence.
        Line::Fault { of, since, now: is }
        | Line::Broken { of, since, now: is }
        | Line::Stalled { of, since, now: is } => (
            of,
            format!(
                "for {}, {}",
                duration(now.saturating_sub(*since)),
                present::now(is, Fit::Excerpt(of.work))
            ),
        ),
        Line::Turn {
            since,
            project,
            holder,
            now: is,
            waiting,
        } => {
            let project = project
                .as_deref()
                // default: an optional project is left out of the turn line, the `_ => String::new()` arms leave out "
                // at CELL" for states that have no cell, and `_ => "none of which is going on"` is the plural wording.
                .map_or_else(String::new, |project| format!(" of {project}"));
            let waiting: Vec<String> = waiting.iter().map(|of| work_number(of.work)).collect();
            return format!(
                "The turn{project} to check and merge is held by item {item} \"{title}\", work {work}, whose round or \
                 call has been under way for {held}; now {is}. Waiting for the turn: {waiting}.",
                item = item_number(holder.item),
                title = cut_title(&holder.title),
                work = work_number(holder.work),
                held = duration(now.saturating_sub(*since)),
                is = present::now(is, Fit::Excerpt(holder.work)),
                waiting = waiting.join(", ")
            );
        }
        Line::Queued {
            of,
            since,
            runner,
            now: is,
        } => (
            of,
            format!(
                "has waited for the runner {runner} for {}: {}",
                duration(now.saturating_sub(*since)),
                present::now(is, Fit::Excerpt(of.work))
            ),
        ),
        Line::Machine {
            of,
            since,
            machine,
            behind,
            now: is,
        } => {
            let behind = match behind {
                Some(holder) => format!(
                    "behind item {item} \"{title}\", work {work}",
                    item = item_number(holder.item),
                    title = cut_title(&holder.title),
                    work = work_number(holder.work)
                ),
                None => "behind a run there the engine's turns do not hold".to_string(),
            };
            (
                of,
                format!(
                    "its measurement has waited for its turn on the machine {machine} for {}, {behind}: {}",
                    duration(now.saturating_sub(*since)),
                    present::now(is, Fit::Excerpt(of.work))
                ),
            )
        }
        Line::Ahead { of, questions, .. } => {
            let asked: Vec<String> = (questions.iter())
                .map(|AskedAhead { name, since }| format!("{name} ({})", duration(now.saturating_sub(*since))))
                .collect();
            let them = if questions.len() == 1 {
                "a question"
            } else {
                "questions"
            };
            (
                of,
                format!("has {them} the owner may answer ahead: {}", asked.join(", ")),
            )
        }
        Line::Unexplained {
            of,
            since,
            actor,
            now: is,
        } => (
            of,
            format!(
                "{} paused it {} ago and said no reason; now {}",
                who(actor.as_ref()),
                duration(now.saturating_sub(*since)),
                if matches!(is, Now::Paused { by: Pauser::Owner, .. }) {
                    present::now_after_the_pauser(is, Fit::Excerpt(of.work))
                } else {
                    present::now(is, Fit::Excerpt(of.work))
                }
            ),
        ),
        Line::Slots {
            since,
            project,
            slots,
            free,
            items,
        } => {
            let items = match *items {
                1 => "1 item of it could".to_string(),
                n => format!("{n} items of it could"),
            };
            return format!(
                "{free} of {slots} slots of the project {project} are free while {items} be let on, the first of them \
                 for {} (`wf-agents candidates` lists them).",
                duration(now.saturating_sub(*since))
            );
        }
        Line::Roots {
            items, more, others, ..
        } => {
            let said: Vec<String> = (items.iter())
                .map(|root| {
                    format!(
                        "item {item} \"{title}\"{ended} for {since}",
                        item = item_number(root.of.item),
                        title = cut_title(&root.of.title),
                        ended = if root.ended { " (ended)" } else { "" },
                        since = duration(now.saturating_sub(root.since))
                    )
                })
                .collect();
            // The items past those said whole are named by their numbers, as many as the line holds; the rest come as
            // these are given a parent.
            let more = match *more {
                0 => String::new(),
                n => {
                    let named: Vec<String> = others.iter().map(|item| item_number(*item)).collect();
                    let past = n.saturating_sub(named.len() as u64);
                    let past = match past {
                        0 => String::new(),
                        past => format!(", and {past} more, which come as these are given a parent"),
                    };
                    format!(" {n} more are not said whole: {}{past}.", named.join(", "))
                }
            };
            return format!(
                "Items stand at a root of the tree, with no parent of their own project and on no flow whose items stand \
                 at one: {}.{more} An item that has not ended needs a parent of its own project that has not ended; \
                 give each a parent with `wf-agents change PARENT:depends-on=N`, PARENT an item of the same project.",
                said.join("; ")
            );
        }
        Line::ForAPerson {
            of,
            since,
            waits,
            now: is,
        } => {
            let at = match is {
                Now::Waits { at, .. } | Now::Stalled { at, .. } | Now::Paused { at, .. } => format!(" at {at}"),
                Now::Round { cell, .. } | Now::Next { cell } => format!(" at {cell}"),
                _ => String::new(),
            };
            let waited = duration(now.saturating_sub(*since));
            let project = waits.first().and_then(deciding_architect);
            let same = waits.iter().all(|wait| deciding_architect(wait) == project);
            let why = waits
                .iter()
                .map(|wait| {
                    let reason = excerpt(&wait.why, of.work);
                    let said = if same {
                        sentence(&reason)
                    } else {
                        format!("{} ({})", sentence(&reason), wait_makers(deciding_architect(wait)))
                    };
                    with_withdrawal_notice(said, wait)
                })
                .collect::<Vec<_>>()
                .join(" ");
            let waits_for = if same {
                format!("waits for {}{at}", wait_makers(project))
            } else {
                format!("waits{at}")
            };
            (of, format!("{waits_for} for {waited}: {why}"))
        }
        // The step it stands for is the overseer's: the blocks it writes are named, and `wf-agents write` writes them.
        Line::ForTheOverseer {
            of,
            since,
            blocks,
            behind,
        } => (
            of,
            format!(
                "waits for the overseer to write {}, for {}: `wf-agents show {}` says what the step is{}",
                blocks.join(", "),
                duration(now.saturating_sub(*since)),
                of.work,
                still_waiting_for(of.work, behind)
            ),
        ),
        Line::ItemsNotGoingOn {
            of,
            since,
            now: is,
            items,
        } => {
            let at = match is {
                Now::Waits { at, .. } => format!(" at {at}"),
                _ => String::new(),
            };
            let why: Vec<String> = (items.iter())
                .map(|on| format!("{} {}", item_number(on.item), stuck(on.why)))
                .collect();
            let none = match items.len() {
                1 => "which is not going on",
                _ => "none of which is going on",
            };
            let items = numbers(&items.iter().map(|on| on.item).collect::<Vec<_>>());
            let waited = duration(now.saturating_sub(*since));
            (
                of,
                format!("waits{at} for {items}, {none} ({}), for {waited}", why.join(", ")),
            )
        }
        Line::PauseOver {
            of,
            since,
            items,
            now: is,
        } => {
            let has = if items.len() == 1 {
                "which has"
            } else {
                "each of which has"
            };
            (
                of,
                format!(
                    "its pause waited for {}, {has} merged or been cancelled, {} ago: it is paused still, and only \
                     `wf-agents resume {}` lets it on{}",
                    numbers(items),
                    duration(now.saturating_sub(*since)),
                    of.work,
                    pause_reason(is, Fit::Excerpt(of.work))
                ),
            )
        }
        Line::Talk { of, since, messages } => (
            of,
            format!(
                "the owner said {} in its talk that the architect has not answered, the oldest {} ago: `wf-agents talk {}` \
                 reads it",
                match messages {
                    1 => "1 message".to_string(),
                    n => format!("{n} messages"),
                },
                duration(now.saturating_sub(*since)),
                of.item
            ),
        ),
        Line::Requests {
            of,
            since,
            project,
            requests,
        } => (
            of,
            format!(
                "the architect of {project} asked the overseer {} the overseer has not answered, the oldest {} ago: \
                 `wf-agents overseer-messages {project}` reads them",
                match requests {
                    1 => "1 thing".to_string(),
                    n => format!("{n} things"),
                },
                duration(now.saturating_sub(*since)),
            ),
        ),
        Line::Unremarked { of, questions, .. } => {
            let each: Vec<String> = (questions.iter())
                .map(|Unremarked { name, version, since }| {
                    format!("version {version} of {name} ({})", duration(now.saturating_sub(*since)))
                })
                .collect();
            let (them, they) = if questions.len() == 1 {
                ("a question", "it")
            } else {
                ("questions", "them")
            };
            (
                of,
                format!(
                    "has {them} the architect has written no remark on: {}: `wf-agents show {} questions` gives {they}",
                    each.join(", "),
                    of.work
                ),
            )
        }
        Line::Ended { of, since, now: is } => (
            of,
            format!(
                "{}, {} ago",
                present::now(is, Fit::Excerpt(of.work)),
                duration(now.saturating_sub(*since))
            ),
        ),
    };
    let (item, work) = (item_number(of.item), work_number(of.work));
    format!(
        "Item {item} \"{}\", work {work}: {}",
        cut_title(&of.title),
        sentence(&said)
    )
}

/// How many of the tests, checks and full workflows that are red on main a line of `wait` names.
const RED_NAMED: usize = 5;

/// How many of the items a step for the overseer still waits for a line of `wait` names, each with how its work stands.
const BEHIND_NAMED: usize = 5;

/// The items a step for the overseer still waits for, the first few each with how its work stands, then how many more
/// there are and the command that says them; nothing where it waits for none.
fn still_waiting_for(work: u64, behind: &[Behind]) -> String {
    let mut said: Vec<String> = (behind.iter().take(BEHIND_NAMED))
        .map(|waited| {
            format!(
                "still waiting for item {item} \"{title}\": {now}",
                item = item_number(waited.of.item),
                title = cut_title(&waited.of.title),
                now = present::now(&waited.now, Fit::Excerpt(waited.of.work))
            )
        })
        .collect();
    if let Some(more) = behind.len().checked_sub(BEHIND_NAMED).filter(|more| *more > 0) {
        said.push(format!(
            "and {more} more items (`wf-agents show {work}` says what it waits for)"
        ));
    }
    said.iter().map(|each| format!("; {each}")).collect()
}

/// What is red on main of a project, as a line of `wait` says it: the tests, the checks and the full workflows that fail
/// on its head, the works that wait for it to pass, and the nightly workflows that failed on it.
struct RedOnMain<'a> {
    tests: &'a [RedTest],
    checks: &'a [RedCheck],
    workflows: &'a [RedWorkflow],
    works: &'a [Of],
    nightly: &'a [NightlyRed],
}

/// That the main branch of a project fails these tests, checks and full workflows on its head, and which works wait for
/// it to pass, and that these nightly workflows failed on it, which no work waits for; since when it has been red, as the
/// earliest of them.
fn main_red(project: &str, red: RedOnMain<'_>, red_for: String) -> String {
    let RedOnMain {
        tests,
        checks,
        workflows,
        works,
        nightly,
    } = red;
    let mut said = String::new();
    if !tests.is_empty() || !checks.is_empty() || !workflows.is_empty() || nightly.is_empty() {
        // The tests, then the checks, then the full workflows, each by its name.
        let red: Vec<&str> = (tests.iter().map(|test| test.name.as_str()))
            .chain(checks.iter().map(|check| check.name.as_str()))
            .chain(workflows.iter().map(|workflow| workflow.name.as_str()))
            .collect();
        let named: Vec<String> = (red.iter().take(RED_NAMED)).map(|name| format!("`{name}`")).collect();
        let more = match red.len().saturating_sub(RED_NAMED) {
            0 => String::new(),
            left => format!(" and {left} more"),
        };
        let mut heads: Vec<&str> = (tests.iter().map(|test| test.head.as_str()))
            .chain(checks.iter().map(|check| check.head.as_str()))
            .chain(workflows.iter().map(|workflow| workflow.head.as_str()))
            .collect();
        heads.sort_unstable();
        heads.dedup();
        let heads: Vec<String> = heads.iter().map(|head| head.chars().take(12).collect()).collect();
        let waiting = if works.is_empty() {
            "No work waits for it.".to_string()
        } else {
            let waiting: Vec<String> = (works.iter())
                .map(|of| {
                    let (work, item) = (work_number(of.work), item_number(of.item));
                    format!("{work} for item {item}")
                })
                .collect();
            format!("Waiting for it to pass: {}.", waiting.join(", "))
        };
        said = format!(
            "The main branch of {project} is red: {}{more} fail{} on its head {}, for {red_for}. {waiting}",
            named.join(", "),
            if red.len() == 1 { "s" } else { "" },
            heads.join(", ")
        );
    }
    if !nightly.is_empty() {
        let each: Vec<String> = nightly.iter().map(nightly_red).collect();
        said = if said.is_empty() {
            format!(
                "The main branch of {project} is red, for {red_for}: {}. No work waits for it.",
                each.join("; ")
            )
        } else {
            format!("{said} Also, {}.", each.join("; "))
        };
        said.push_str(" The System view says more.");
    }
    said
}

/// That a nightly workflow failed on main, on which commit and where a person sees the run, which jobs failed, and
/// which tests, as the run's results say, or why they could not be read: a job and a test are named by the first few
/// and counted, and what a failed step printed is left to the System view.
fn nightly_red(red: &NightlyRed) -> String {
    let commit: String = red.commit.chars().take(12).collect();
    let mut said = format!(
        "the nightly workflow {} failed on commit {commit} ({})",
        red.workflow, red.url
    );
    match &red.jobs_unreadable {
        Some(why) => said.push_str(&format!("; its jobs could not be read: {why}")),
        None if !red.jobs.is_empty() => {
            let names: Vec<&str> = red.jobs.iter().map(|job| job.name.as_str()).collect();
            said.push_str(&format!("; failed jobs: {}", counted(&names, 0)));
        }
        None => {}
    }
    match &red.tests_unreadable {
        Some(why) => said.push_str(&format!("; the results of its tests could not be read: {why}")),
        None => {
            if !red.failed.is_empty() || red.more > 0 {
                let names: Vec<&str> = red.failed.iter().map(|test| test.name.as_str()).collect();
                said.push_str(&format!("; failed tests: {}", counted(&names, red.more)));
            }
            if !red.unbuilt.is_empty() {
                let units: Vec<&str> = red.unbuilt.iter().map(|unit| unit.unit.as_str()).collect();
                said.push_str(&format!("; units not built: {}", counted(&units, 0)));
            }
        }
    }
    said
}

/// The first few of these names, each in backquotes, and how many more there are: those the list leaves out, and the
/// ones it holds beyond what a line of `wait` names.
fn counted(names: &[&str], left_out: u64) -> String {
    let shown: Vec<String> = names.iter().take(RED_NAMED).map(|name| format!("`{name}`")).collect();
    match (names.len().saturating_sub(RED_NAMED) as u64).saturating_add(left_out) {
        0 => shown.join(", "),
        more => format!("{} and {more} more", shown.join(", ")),
    }
}

/// That the engine moved the agents from one account to another, how long ago, and why: the usage limit of the account
/// it left was reached, which resets at the time said where it was said.
fn account_moved(
    from: Option<&str>,
    to: &str,
    left_resets: Option<u64>,
    ceiling: Option<&store::CeilingReason>,
    held: String,
) -> String {
    let (left, limit) = match from {
        Some(from) => (
            format!("from {from} "),
            match (ceiling, left_resets) {
                (Some(ceiling), Some(at)) => format!(
                    "{from} reached its {}% ceiling for {}, which resets at {}",
                    ceiling.percent,
                    ceiling.window,
                    utc(at)
                ),
                (Some(ceiling), None) => {
                    format!("{from} reached its {}% ceiling for {}", ceiling.percent, ceiling.window)
                }
                (None, Some(at)) => format!("{from}'s usage limit was reached, and resets at {}", utc(at)),
                (None, None) => format!("{from}'s usage limit was reached, and when it resets was not said"),
            },
        ),
        None => (String::new(), "no account was in use".to_string()),
    };
    format!("The engine moved the agents {left}to {to}, {held} ago: {limit}.")
}

/// That a nightly workflow of a project has not run on main as it usually does, or that GitHub refused the engine's read
/// of it, since when, and why.
fn nightly_unknown(project: &str, workflow: &str, reason: &NightlyReason, since: u64, now: u64) -> String {
    let held = duration(now.saturating_sub(since));
    match reason {
        NightlyReason::NotRun { why, last } => {
            let last = match last {
                Some(last) => format!("; its latest run began {} ago", duration(now.saturating_sub(*last))),
                None => String::new(),
            };
            format!(
                "The nightly workflow {workflow} of {project} has not run on main as it usually does, for {held}: \
                 {why}{last}."
            )
        }
        NightlyReason::Unreadable { why, .. } => format!(
            "GitHub refused the engine's read of the nightly workflow {workflow} of {project}, which waiting does not \
             mend, for {held}: {why}."
        ),
        NightlyReason::CadenceUnknown => format!(
            "The nightly workflow {workflow} of {project} has run once, so how often it runs is not known, for {held}."
        ),
    }
}

/// The architect who can handle a decision, where the engine gives it. An owner pause reserves the decision.
fn deciding_architect(wait: &Wait) -> Option<&str> {
    match wait.ends {
        Ends::OwnerPause { .. } => None,
        _ => wait.architect.as_deref(),
    }
}

/// Who the work waits for, and whether the architect can withdraw the request.
pub(super) fn wait_makers_line(wait: &Wait) -> String {
    with_withdrawal_notice(format!("Waiting for {}.", wait_makers(deciding_architect(wait))), wait)
}

fn with_withdrawal_notice(mut said: String, wait: &Wait) -> String {
    if matches!(wait.ends, Ends::OwnerPause { .. })
        && let Some(project) = wait.architect.as_deref()
    {
        said.push_str(&format!(" The architect of {project} can withdraw this wait."));
    }
    said
}

fn wait_makers(project: Option<&str>) -> String {
    let owner = who(Some(&service::Actor::Owner));
    match project {
        Some(project) => format!("{owner} or {}", architect_name(project)),
        None => owner,
    }
}

/// Why an item waited for is not going on, after its number.
fn stuck(why: Stuck) -> &'static str {
    match why {
        Stuck::Paused => "paused",
        Stuck::ForAPerson => "waiting for the owner",
        Stuck::Stalled => "stalled",
        Stuck::ItemsNotGoingOn => "waiting in turn for items none of which is going on",
        Stuck::Fault => "unable to go on",
    }
}

/// The reason of the owner's pause, as the end of the line of a pause that is over.
fn pause_reason(pause: &Now, fit: Fit) -> String {
    match pause {
        Now::Paused {
            by: Pauser::Owner,
            why: Some(why),
            ..
        } if !why.trim().is_empty() => format!("; its reason{}", reason_clause(Some(why), fit)),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use web::works::{Checked, Failure, Found, Outage, Until};

    use crate::talk::fixtures::{item, long_text, paused_for};
    use crate::talk::said::PARAGRAPH;

    // A pause that is over says the reason it was made for, so that whoever lets the work on reads it first: its first
    // line, and where more is left out, that and where the whole is; with no reason it says none.
    #[test]
    fn a_pause_that_is_over_says_its_reason_and_that_it_was_cut_and_where_more_is() {
        let said = |why: Option<&str>| {
            let line = Line::PauseOver {
                of: web::attention::Of {
                    work: 5,
                    item: 40,
                    title: "Greet".to_string(),
                },
                since: 0,
                items: vec![12],
                now: paused_for(why),
            };
            heed(&line, 3_600_000)
        };
        let head = "Item #40 \"Greet\", work W5: its pause waited for #12, which has merged or been cancelled, 1h 00m ago: \
                    it is paused still, and only `wf-agents resume 5` lets it on";
        assert_eq!(said(None), format!("{head}."));
        assert_eq!(said(Some("  ")), format!("{head}."));
        assert_eq!(
            said(Some("Built in the session, after #553.")),
            format!("{head}; its reason: Built in the session, after #553.")
        );
        assert_eq!(
            said(Some("Built in the session.\nThen the page is tuned.")),
            format!("{head}; its reason: Built in the session. (cut; more in `wf-agents show 5`).")
        );
        let long = "x".repeat(PARAGRAPH + 1);
        assert_eq!(
            said(Some(&long)),
            format!(
                "{head}; its reason: {}… (cut; more in `wf-agents show 5`).",
                "x".repeat(PARAGRAPH)
            )
        );
    }

    // `wait` says what the owner does about the agents' command line once, on the line of the wait every work shares,
    // in the words beside the flows; a work's own line says its reasons alone.
    #[test]
    fn wait_says_how_to_mend_the_command_line_once_on_the_line_of_the_wait_every_work_shares() {
        let hour = 3_600_000;
        let mend = "Choose an account on the Settings view, add its token again, or install the command line. The \
                    engine lets the work go on once its check finds that the command line runs.";
        let outage = Outage {
            service: web::works::Service::Agents,
            failure: Failure::CannotRun,
            why: "Not logged in".to_string(),
            work: 1,
            run: 2,
            round: 1,
            since: hour,
            checked: None,
            until: Until::Checked { at: 3 * hour },
            holds: true,
            first: None,
            may_move: false,
            unchecked: false,
        };
        let line = Line::Agents {
            since: hour,
            outage,
            mend: Some(mend.to_string()),
        };
        let said = heed(&line, 2 * hour);
        assert!(
            said.starts_with(
                "No agent's round of any work begins, for 1h 00m. The agents' command line cannot run since "
            ),
            "{said}"
        );
        assert!(
            said.ends_with(&format!("Round 1 of run 2 of W1 met it. Not logged in. {mend}")),
            "{said}"
        );
        assert_eq!(said.matches("Choose an account").count(), 1, "{said}");
    }

    // A pause with no reason names its maker in the line's lead, whatever the work is doing, a round under way included:
    // the state it is in follows after. Fails where the lead says the owner, or names no one.
    #[test]
    fn a_pause_with_no_reason_names_its_maker_whatever_the_work_is_doing() {
        let hour = 3_600_000;
        let of = |work| web::attention::Of {
            work,
            item: work,
            title: format!("item {work}"),
        };
        let said = |now: Now| {
            heed(
                &Line::Unexplained {
                    of: of(4),
                    since: hour,
                    actor: Some(service::Actor::Session("architect".to_string())),
                    now,
                },
                3 * hour,
            )
        };
        let round = Now::Round {
            cell: "plan".to_string(),
            run: 5,
            round: 2,
            since: hour,
            at: None,
            queued_for: None,
        };
        assert!(
            said(round).starts_with(
                "Item #4 \"item 4\", work W4: the session architect paused it 2h 00m ago and said no reason; now a round of plan is under way, round 2 of run 5"
            ),
            "{}",
            said(Now::Merged { time: None })
        );
        // Nothing under way, the work is paused: the state names the maker again, as the summary does.
        let not_started = Now::Paused {
            at: "plan".to_string(),
            by: Pauser::Owner,
            ran: false,
            why: None,
            waits_for: Vec::new(),
            open: Vec::new(),
            actor: Some(service::Actor::Session("architect".to_string())),
        };
        assert_eq!(
            said(not_started),
            "Item #4 \"item 4\", work W4: the session architect paused it 2h 00m ago and said no reason; now not started, paused at plan."
        );
    }

    // The batch line says who paused the works together, the owner, a session or an architect, and that none of them
    // begins a round. Fails where the line says the owner alone paused them.
    #[test]
    fn the_batch_line_says_who_paused_the_works_together() {
        let hour = 3_600_000;
        let said = heed(
            &Line::Together {
                since: 0,
                by_owner: 3,
                by_engine: 0,
            },
            hour,
        );
        assert!(
            said.starts_with(
                "The owner, a session or an architect of a project paused 3 works together: none begins a round but to answer a person's words to its cell."
            ),
            "{said}"
        );
    }

    // `wait` says that every work goes on once the check finds the account at its usage limit well, and, for any other
    // cause, that one round goes first. Fails where a usage limit is said to let one round go first.
    #[test]
    fn wait_says_every_work_goes_on_once_a_usage_limit_is_found_well_and_one_round_goes_first_for_other_causes() {
        let hour = 3_600_000;
        let said = |failure| {
            let outage = Outage {
                service: web::works::Service::Agents,
                failure,
                why: "You've hit your limit".to_string(),
                work: 1,
                run: 2,
                round: 1,
                since: hour,
                checked: None,
                until: Until::Checked { at: 3 * hour },
                holds: true,
                first: None,
                may_move: false,
                unchecked: false,
            };
            heed(
                &Line::Agents {
                    since: hour,
                    outage,
                    mend: None,
                },
                2 * hour,
            )
        };
        let limit = said(Failure::UsageLimit);
        assert!(limit.contains("and every work goes on once it is well."), "{limit}");
        assert!(!limit.contains("goes first"), "{limit}");
        let offline = said(Failure::Offline);
        assert!(
            offline.contains("and one round goes first once it is well."),
            "{offline}"
        );
    }

    #[test]
    fn wait_says_a_red_main_with_its_tests_the_head_and_the_works_that_wait_for_it() {
        let hour = 3_600_000;
        let test = |name: &str, head: &str| RedTest {
            unit: "carry".to_string(),
            name: name.to_string(),
            head: head.to_string(),
        };
        let of = |work, item| Of {
            work,
            item,
            title: "Greet".to_string(),
        };
        let line = |tests: Vec<RedTest>, works: Vec<Of>| Line::MainRed {
            since: hour,
            project: "Firn-wf".to_string(),
            tests,
            checks: Vec::new(),
            workflows: Vec::new(),
            works,
            nightly: Vec::new(),
        };
        assert_eq!(
            heed(
                &line(
                    vec![test("tools::a", "0123456789abcdef0123")],
                    vec![of(184, 90), of(185, 91)]
                ),
                3 * hour
            ),
            "The main branch of Firn-wf is red: `tools::a` fails on its head 0123456789ab, for 2h 00m. Waiting for it \
             to pass: W184 for item #90, W185 for item #91."
        );
        // Many tests are named by the first few and counted; no work waiting is said so.
        let many: Vec<RedTest> = (1..=7).map(|n| test(&format!("t{n}"), "abc")).collect();
        assert_eq!(
            heed(&line(many, vec![]), 2 * hour),
            "The main branch of Firn-wf is red: `t1`, `t2`, `t3`, `t4`, `t5` and 2 more fail on its head abc, for 1h \
             00m. No work waits for it."
        );
        // A check that fails on the head is named beside the tests, in the same sentence; a check alone is a red main.
        let check = |name: &str, head: &str| RedCheck {
            name: name.to_string(),
            head: head.to_string(),
        };
        let with_checks = |tests: Vec<RedTest>, checks: Vec<RedCheck>| Line::MainRed {
            since: hour,
            project: "Firn-wf".to_string(),
            tests,
            checks,
            workflows: Vec::new(),
            works: vec![of(184, 90)],
            nightly: Vec::new(),
        };
        assert_eq!(
            heed(
                &with_checks(vec![], vec![check("lint", "0123456789abcdef0123")]),
                3 * hour
            ),
            "The main branch of Firn-wf is red: `lint` fails on its head 0123456789ab, for 2h 00m. Waiting for it to \
             pass: W184 for item #90."
        );
        assert_eq!(
            heed(
                &with_checks(vec![test("tools::a", "abc")], vec![check("lint", "abc")]),
                2 * hour
            ),
            "The main branch of Firn-wf is red: `tools::a`, `lint` fail on its head abc, for 1h 00m. Waiting for it to \
             pass: W184 for item #90."
        );
        // A full workflow that fails on the head is named after the checks, in the same sentence; one alone is a red main.
        let with_workflow = |checks: Vec<RedCheck>| Line::MainRed {
            since: hour,
            project: "Firn-wf".to_string(),
            tests: Vec::new(),
            checks,
            workflows: vec![RedWorkflow {
                name: "gate.yml".to_string(),
                head: "abc".to_string(),
            }],
            works: vec![of(184, 90)],
            nightly: Vec::new(),
        };
        assert_eq!(
            heed(&with_workflow(vec![check("lint", "abc")]), 2 * hour),
            "The main branch of Firn-wf is red: `lint`, `gate.yml` fail on its head abc, for 1h 00m. Waiting for it to \
             pass: W184 for item #90."
        );
        assert_eq!(
            heed(&with_workflow(Vec::new()), 2 * hour),
            "The main branch of Firn-wf is red: `gate.yml` fails on its head abc, for 1h 00m. Waiting for it to pass: \
             W184 for item #90."
        );
    }

    // A nightly workflow that failed is a red main with no test of its own: it says which workflow, on which commit and
    // where the run is, which jobs failed and which tests, the first few by name and the rest counted, and where the
    // results could not be read, that, with why; what a job's step printed is left to the System view. With tests that fail
    // on the head as well, the nightly follows the sentence of the tests.
    #[test]
    fn wait_says_a_nightly_workflow_that_failed_on_main_with_its_commit_its_run_and_what_failed() {
        let hour = 3_600_000;
        let job = |name: &str| web::system::NightlyJob {
            name: name.to_string(),
            url: Some(format!("https://github.example/jobs/{name}")),
            tail: None,
        };
        let test = |name: &str| web::system::NightlyTest {
            unit: "io".to_string(),
            name: name.to_string(),
        };
        let red = web::system::NightlyRed {
            workflow: "nightly.yml".to_string(),
            url: "https://github.example/actions/runs/77".to_string(),
            commit: "0123456789abcdef0123".to_string(),
            ended: hour,
            jobs: vec![job("sanitizers"), job("io-hosts")],
            jobs_unreadable: None,
            failed: (1..=7).map(|n| test(&format!("t{n}"))).collect(),
            unbuilt: Vec::new(),
            more: 3,
            tests_unreadable: None,
        };
        let line = |nightly: Vec<NightlyRed>, tests: Vec<RedTest>| Line::MainRed {
            since: hour,
            project: "Firn-wf".to_string(),
            tests,
            checks: Vec::new(),
            workflows: Vec::new(),
            works: Vec::new(),
            nightly,
        };
        let said = heed(&line(vec![red.clone()], Vec::new()), 3 * hour);
        assert_eq!(
            said,
            "The main branch of Firn-wf is red, for 2h 00m: the nightly workflow nightly.yml failed on commit \
             0123456789ab (https://github.example/actions/runs/77); failed jobs: `sanitizers`, `io-hosts`; failed \
             tests: `t1`, `t2`, `t3`, `t4`, `t5` and 5 more. No work waits for it. The System view says more."
        );
        assert!(!said.contains("its head"), "{said}");
        // Where the run's results could not be read, that is said with why, and no test is said to have failed.
        let unread = NightlyRed {
            failed: Vec::new(),
            more: 0,
            tests_unreadable: Some("the run uploaded no artifact test-results".to_string()),
            jobs: Vec::new(),
            jobs_unreadable: Some("HTTP 404: Not Found".to_string()),
            ..red.clone()
        };
        let said = heed(&line(vec![unread], Vec::new()), 3 * hour);
        assert!(
            said.contains(
                "; its jobs could not be read: HTTP 404: Not Found; the results of its tests could not be read: the \
                 run uploaded no artifact test-results. No work waits"
            ),
            "{said}"
        );
        assert!(!said.contains("failed tests"), "{said}");
        // Units that were not built are named, and the jobs beyond the first few are counted.
        let unbuilt = NightlyRed {
            failed: Vec::new(),
            more: 0,
            unbuilt: vec![web::system::NightlyUnbuilt {
                unit: "soak".to_string(),
                why: "error[E0432]".to_string(),
            }],
            jobs: (1..=6).map(|n| job(&format!("j{n}"))).collect(),
            ..red.clone()
        };
        let said = heed(&line(vec![unbuilt], Vec::new()), 3 * hour);
        assert!(
            said.contains("failed jobs: `j1`, `j2`, `j3`, `j4`, `j5` and 1 more; units not built: `soak`."),
            "{said}"
        );
        // Beside tests that fail on the head, the nightly is said after them, and the work that waits is still said.
        let test = RedTest {
            unit: "carry".to_string(),
            name: "tools::a".to_string(),
            head: "abc".to_string(),
        };
        let said = heed(&line(vec![red], vec![test]), 3 * hour);
        assert!(
            said.starts_with(
                "The main branch of Firn-wf is red: `tools::a` fails on its head abc, for 2h 00m. No work waits for \
                 it. Also, the nightly workflow nightly.yml failed on commit 0123456789ab"
            ),
            "{said}"
        );
    }

    // The engine's move of the agents to another account is said in one sentence: from which account to which, how long
    // ago, and why, with when the account left resets where that was said and that it was not where it was not.
    #[test]
    fn wait_says_the_engines_move_to_another_account_from_which_to_which_how_long_ago_and_why() {
        let hour = 3_600_000;
        let line = |from: Option<&str>, left_resets, left_ceiling| Line::Moved {
            since: hour,
            from: from.map(str::to_string),
            to: "second".to_string(),
            left_resets,
            left_ceiling,
        };
        assert_eq!(
            heed(&line(Some("first"), Some(3 * hour), None), hour + hour / 2),
            "The engine moved the agents from first to second, 30m 00s ago: first's usage limit was reached, and resets at \
             1970-01-01 03:00 UTC."
        );
        assert_eq!(
            heed(&line(Some("first"), None, None), 2 * hour),
            "The engine moved the agents from first to second, 1h 00m ago: first's usage limit was reached, and when \
             it resets was not said."
        );
        let ceiling = store::CeilingReason {
            window: "seven_day".to_string(),
            percent: "90".to_string(),
        };
        assert_eq!(
            heed(&line(Some("first"), Some(3 * hour), Some(ceiling.clone())), 2 * hour),
            "The engine moved the agents from first to second, 1h 00m ago: first reached its 90% ceiling for \
             seven_day, which resets at 1970-01-01 03:00 UTC."
        );
        assert_eq!(
            heed(
                &Line::UsageCeiling {
                    account: "first".to_string(),
                    since: hour,
                    until: 3 * hour,
                    ceiling,
                },
                2 * hour
            ),
            "first reached its 90% ceiling for seven_day. New rounds wait until 1970-01-01 03:00 UTC."
        );
    }

    // A nightly workflow that has not run on main as it usually does, and one GitHub refused, are lines of their own, said
    // with since when and why, and with when the workflow last ran where it did; one that ran once says its pace is not
    // known.
    #[test]
    fn wait_says_a_nightly_workflow_that_has_not_run_or_that_github_refused_with_since_when_and_why() {
        let (hour, day) = (3_600_000, 86_400_000);
        let line = |reason| Line::NightlyUnknown {
            since: hour,
            project: "Firn-wf".to_string(),
            workflow: "nightly.yml".to_string(),
            reason,
        };
        assert_eq!(
            heed(
                &line(NightlyReason::NotRun {
                    why: "its latest run began longer ago than the longest gap between its recent runs, 1d".to_string(),
                    last: Some(hour),
                }),
                hour + 2 * day
            ),
            "The nightly workflow nightly.yml of Firn-wf has not run on main as it usually does, for 2d 00h: its \
             latest run began longer ago than the longest gap between its recent runs, 1d; its latest run began 2d \
             00h ago."
        );
        assert_eq!(
            heed(
                &line(NightlyReason::NotRun {
                    why: "it has no run on main".to_string(),
                    last: None,
                }),
                2 * hour
            ),
            "The nightly workflow nightly.yml of Firn-wf has not run on main as it usually does, for 1h 00m: it has no \
             run on main."
        );
        assert_eq!(
            heed(
                &line(NightlyReason::Unreadable {
                    why: "HTTP 404: Not Found".to_string(),
                    held: false,
                }),
                2 * hour
            ),
            "GitHub refused the engine's read of the nightly workflow nightly.yml of Firn-wf, which waiting does not \
             mend, for 1h 00m: HTTP 404: Not Found."
        );
        assert_eq!(
            heed(&line(NightlyReason::CadenceUnknown), 2 * hour),
            "The nightly workflow nightly.yml of Firn-wf has run once, so how often it runs is not known, for 1h 00m."
        );
    }

    // An observation the engine added for a work that had ended is said with its number and title, the item and the work
    // it was added for, how long it has stood, and that it stands until an item takes it in or it is deleted.
    #[test]
    fn wait_says_an_observation_the_engine_added_with_its_number_title_and_work_and_how_it_is_handled() {
        let hour = 3_600_000;
        let line = |title: Option<&str>| Line::Observed {
            of: Some(Of {
                work: 184,
                item: 90,
                title: "Greet".to_string(),
            }),
            since: hour,
            observation: 7,
            title: title.map(str::to_string),
        };
        assert_eq!(
            heed(&line(Some("A refusal for a work that had ended")), 3 * hour),
            "The engine added observation O7 \"A refusal for a work that had ended\" for item #90 \"Greet\", work \
             W184, 2h 00m ago; it stands until an item takes it in or it is deleted (`wf-agents observations` lists it)."
        );
        assert!(heed(&line(None), 2 * hour).starts_with("The engine added observation O7 for item #90"));
        // One that says a step became slower from a commit no work merged is of no work.
        let none = Line::Observed {
            of: None,
            since: hour,
            observation: 8,
            title: Some("A step became slower: compiling (whole-rebuild)".to_string()),
        };
        assert_eq!(
            heed(&none, 3 * hour),
            "The engine added observation O8 \"A step became slower: compiling (whole-rebuild)\", 2h 00m ago; it \
             stands until an item takes it in or it is deleted (`wf-agents observations` lists it)."
        );
    }

    #[test]
    fn wait_says_a_stalled_work_by_the_engines_sentence_after_how_long_it_stood_so() {
        let hour = 3_600_000;
        let stalled = item(2, false, &[], &[]);
        let line = Line::Stalled {
            of: web::attention::Of {
                work: 2,
                item: 2,
                title: "item 2".to_string(),
            },
            since: hour,
            now: stalled.work.now,
        };
        assert_eq!(
            heed(&line, 2 * hour),
            "Item #2 \"item 2\", work W2: for 1h 00m, stalled at merge. Nothing new runs this last cell, and no cell can \
             write what runs it."
        );
    }

    // A work that waits for the overseer alone is said with the blocks the overseer writes and how long it has waited,
    // and with the command that says what the step is. Fails where the line names no block or no time.
    #[test]
    fn wait_says_a_work_that_waits_for_the_overseer_by_the_blocks_it_writes() {
        let hour = 3_600_000;
        let line = Line::ForTheOverseer {
            of: web::attention::Of {
                work: 5,
                item: 4,
                title: "Make the runner group".to_string(),
            },
            since: hour,
            blocks: vec!["outside_step".to_string()],
            behind: Vec::new(),
        };
        assert_eq!(
            heed(&line, 3 * hour),
            "Item #4 \"Make the runner group\", work W5: waits for the overseer to write outside_step, for 2h 00m: \
             `wf-agents show 5` says what the step is."
        );
    }

    // A step for the overseer that still waits for items says each item as #N with its title and how its work stands,
    // in the words every state is said in, the pause's reason among them; with none left it says none. Fails where an
    // item is named bare or not at all, where its state is not said, or where one is said for a step that waits for none.
    #[test]
    fn wait_says_a_step_for_the_overseer_with_each_item_it_still_waits_for_and_where_it_stands() {
        let hour = 3_600_000;
        let paused = Now::Paused {
            at: "plan".to_string(),
            by: Pauser::Owner,
            ran: false,
            why: Some("Wait for the engine to be installed".to_string()),
            waits_for: Vec::new(),
            open: Vec::new(),
            actor: Some(service::Actor::Session("architect".to_string())),
        };
        let waiting = Now::Waits {
            at: "D1".to_string(),
            on: Vec::new(),
        };
        let behind = |item: u64, title: &str, now: &Now| Behind {
            of: web::attention::Of {
                work: item + 100,
                item,
                title: title.to_string(),
            },
            now: now.clone(),
        };
        let line = |behind: Vec<Behind>| Line::ForTheOverseer {
            of: web::attention::Of {
                work: 5,
                item: 4,
                title: "Make the runner group".to_string(),
            },
            since: hour,
            blocks: vec!["outside_step".to_string()],
            behind,
        };
        let step = "Item #4 \"Make the runner group\", work W5: waits for the overseer to write outside_step, for 2h 00m: \
                    `wf-agents show 5` says what the step is";
        let paused_words = present::now(&paused, Fit::Excerpt(101));
        assert!(
            paused_words.contains("Wait for the engine to be installed"),
            "{paused_words}"
        );
        let waiting_words = present::now(&waiting, Fit::Excerpt(102));
        assert_eq!(
            heed(&line(vec![behind(1, "Install the engine", &paused)]), 3 * hour),
            format!("{step}; still waiting for item #1 \"Install the engine\": {paused_words}.")
        );
        assert_eq!(
            heed(
                &line(vec![
                    behind(1, "Install the engine", &paused),
                    behind(2, "Build it", &waiting)
                ]),
                3 * hour
            ),
            format!(
                "{step}; still waiting for item #1 \"Install the engine\": {paused_words}; still waiting for item #2 \
                 \"Build it\": {waiting_words}."
            )
        );
        assert_eq!(heed(&line(Vec::new()), 3 * hour), format!("{step}."));
    }

    // A step that waits behind many items names the first few and says how many more there are and the command that says
    // them. Fails where the line grows with the items, or where it leaves the rest unsaid.
    #[test]
    fn wait_names_at_most_five_items_a_step_for_the_overseer_waits_behind_and_says_how_many_more() {
        let hour = 3_600_000;
        let now = Now::Waits {
            at: "D1".to_string(),
            on: Vec::new(),
        };
        let behind: Vec<Behind> = (1..=7)
            .map(|item| Behind {
                of: web::attention::Of {
                    work: item + 100,
                    item,
                    title: format!("Item {item}"),
                },
                now: now.clone(),
            })
            .collect();
        let said = heed(
            &Line::ForTheOverseer {
                of: web::attention::Of {
                    work: 5,
                    item: 4,
                    title: "Make the runner group".to_string(),
                },
                since: hour,
                blocks: vec!["outside_step".to_string()],
                behind,
            },
            3 * hour,
        );
        assert_eq!(said.matches("still waiting for item #").count(), 5, "{said}");
        assert!(said.contains("#5"), "{said}");
        assert!(!said.contains("#6"), "{said}");
        assert!(
            said.ends_with("; and 2 more items (`wf-agents show 5` says what it waits for)."),
            "{said}"
        );
    }

    // What holds work back with no one asked, what the owner may answer ahead, a pause with no reason and an item at a
    // root are each said with how long they have stood; an answer that gives what stands whole says so first.
    #[test]
    fn wait_says_each_thing_that_stands_with_how_long_it_has_stood() {
        let (minute, hour) = (60_000, 3_600_000);
        let of = |work| web::attention::Of {
            work,
            item: work,
            title: format!("item {work}"),
        };
        let round = Now::Round {
            cell: "merge".to_string(),
            run: 3,
            round: 1,
            since: hour,
            at: Some("https://ci.example/runs/9".to_string()),
            queued_for: Some("14900k".to_string()),
        };
        let turn = Line::Turn {
            since: hour,
            project: Some("Whitefoot".to_string()),
            holder: of(7),
            now: round.clone(),
            waiting: vec![of(8), of(9)],
        };
        assert_eq!(
            heed(&turn, 2 * hour),
            "The turn of Whitefoot to check and merge is held by item #7 \"item 7\", work W7, whose round or call has \
             been under way for 1h 00m; now a round of merge is under way, queued for 14900k, round 1 of run 3. Waiting \
             for the turn: W8, W9."
        );
        let queued = Line::Queued {
            of: of(7),
            since: hour,
            runner: "14900k".to_string(),
            now: round,
        };
        assert_eq!(
            heed(&queued, hour + 20 * minute),
            "Item #7 \"item 7\", work W7: has waited for the runner 14900k for 20m 00s: a round of merge is under way, \
             queued for 14900k, round 1 of run 3."
        );
        let machine = Line::Machine {
            of: of(4),
            since: hour,
            machine: "14900k".to_string(),
            behind: Some(of(7)),
            now: Now::Merged { time: Some(hour) },
        };
        assert_eq!(
            heed(&machine, 2 * hour + 5 * minute),
            "Item #4 \"item 4\", work W4: its measurement has waited for its turn on the machine 14900k for 1h 05m, \
             behind item #7 \"item 7\", work W7: merged."
        );
        let ahead = Line::Ahead {
            of: of(3),
            since: hour,
            questions: vec![
                AskedAhead {
                    name: "scope".to_string(),
                    since: hour,
                },
                AskedAhead {
                    name: "bench".to_string(),
                    since: hour + 50 * minute,
                },
            ],
        };
        assert_eq!(
            heed(&ahead, 2 * hour),
            "Item #3 \"item 3\", work W3: has questions the owner may answer ahead: scope (1h 00m), bench (10m 00s)."
        );
        let mut unremarked = vec![
            Unremarked {
                name: "bench".to_string(),
                version: 2,
                since: hour + 50 * minute,
            },
            Unremarked {
                name: "scope".to_string(),
                version: 1,
                since: hour,
            },
        ];
        let no_remark = |questions: &[Unremarked]| {
            let line = Line::Unremarked {
                of: of(3),
                since: hour,
                questions: questions.to_vec(),
            };
            heed(&line, 2 * hour)
        };
        assert_eq!(
            no_remark(&unremarked),
            "Item #3 \"item 3\", work W3: has questions the architect has written no remark on: version 2 of bench (10m \
             00s), version 1 of scope (1h 00m): `wf-agents show 3 questions` gives them."
        );
        unremarked.truncate(1);
        assert_eq!(
            no_remark(&unremarked),
            "Item #3 \"item 3\", work W3: has a question the architect has written no remark on: version 2 of bench (10m \
             00s): `wf-agents show 3 questions` gives it."
        );
        let paused = item(4, false, &[], &[]).work.now;
        let unexplained = Line::Unexplained {
            of: of(4),
            since: hour,
            actor: Some(service::Actor::Owner),
            now: paused,
        };
        assert!(
            heed(&unexplained, 3 * hour)
                .starts_with("Item #4 \"item 4\", work W4: the owner paused it 2h 00m ago and said no reason; now "),
            "{}",
            heed(&unexplained, 3 * hour)
        );
        let slots = Line::Slots {
            since: hour,
            project: "wf".to_string(),
            slots: 16,
            free: 11,
            items: 121,
        };
        assert_eq!(
            heed(&slots, 2 * hour),
            "11 of 16 slots of the project wf are free while 121 items of it could be let on, the first of them for \
             1h 00m (`wf-agents candidates` lists them)."
        );
        let root = Line::Roots {
            since: hour,
            items: vec![
                web::attention::Rooted {
                    of: of(5),
                    ended: false,
                    since: hour,
                },
                web::attention::Rooted {
                    of: of(6),
                    ended: true,
                    since: 2 * hour,
                },
            ],
            more: 3,
            others: vec![7, 8, 9],
        };
        assert_eq!(
            heed(&root, 26 * hour),
            "Items stand at a root of the tree, with no parent of their own project and on no flow whose items stand at \
             one: item #5 \"item 5\" for 1d 01h; item #6 \"item 6\" (ended) for 1d 00h. 3 more are not said whole: \
             #7, #8, #9. An item that has not ended needs a parent of its own project that has not ended; give each a \
             parent with `wf-agents change PARENT:depends-on=N`, PARENT an item of the same project."
        );
        // Past the numbers the line names, it says how many there are, and that they come as these are given a parent.
        let many = Line::Roots {
            since: hour,
            items: vec![],
            more: 130,
            others: (7..107).collect(),
        };
        let said = heed(&many, 2 * hour);
        assert!(
            said.contains(" 130 more are not said whole: #7, #8, ")
                && said.contains(", #105, #106, and 30 more, which come as these are given a parent."),
            "{said}"
        );
        let answer = Attention {
            whole: true,
            lines: vec![root],
            left_out: 2,
            mark: "m1.2.1".to_string(),
        };
        let said = attention(&answer, 26 * hour);
        assert_eq!(
            said.lines().next(),
            Some("Everything that stands to be handled, most pressing first:")
        );
        assert!(
            said.ends_with("And 2 more, given at once from this mark.\nNext: wf-agents wait --since m1.2.1"),
            "{said}"
        );
    }

    // A wait every work shares that holds nothing any more is said whole in the past, as the engine's check found it
    // well, with nothing to mend: no part of it says the command line cannot run, or that the owner is to do anything.
    #[test]
    fn a_wait_every_work_shares_that_holds_nothing_any_more_is_said_whole_in_the_past() {
        let hour = 3_600_000;
        let outage = Outage {
            service: web::works::Service::Agents,
            failure: Failure::CannotRun,
            why: "Not logged in".to_string(),
            work: 1,
            run: 2,
            round: 1,
            since: hour,
            checked: Some(Checked {
                at: 2 * hour,
                taken: 1,
                found: Found::Well,
            }),
            until: Until::Well { at: 2 * hour },
            holds: false,
            first: None,
            may_move: false,
            unchecked: false,
        };
        let line = Line::Agents {
            since: hour,
            outage,
            mend: Some("Choose an account on the Settings view.".to_string()),
        };
        assert_eq!(
            heed(&line, 3 * hour),
            "The agents' command line could not run from 1970-01-01 01:00 UTC. The engine's check at 1970-01-01 02:00 \
             UTC found it well. Round 1 of run 2 of W1 met it. Not logged in."
        );
    }

    // The line of `wait` for what the owner said in a talk says how many messages and since when, and which command reads
    // them. Fails where the line names no item or no command.
    #[test]
    fn what_the_owner_said_in_a_talk_is_said_in_a_line_of_wait_with_the_command_that_reads_it() {
        let hour = 3_600_000;
        let of = Of {
            work: 3,
            item: 7,
            title: "Greet".to_string(),
        };
        let line = Line::Talk {
            of,
            since: hour,
            messages: 2,
        };
        assert_eq!(
            heed(&line, 3 * hour),
            "Item #7 \"Greet\", work W3: the owner said 2 messages in its talk that the architect has not answered, the \
             oldest 2h 00m ago: `wf-agents talk 7` reads it."
        );
    }

    // The line of `wait` for what a project's architect asked the overseer says the project, how many things and since
    // when, on the line of the architect's own item and work, and the command that reads them. Fails where it names no
    // project or no command, or counts or times wrong.
    #[test]
    fn what_an_architect_asked_the_overseer_is_said_in_a_line_of_wait() {
        let hour = 3_600_000;
        let of = Of {
            work: 3,
            item: 1,
            title: "wf-agents".to_string(),
        };
        let line = Line::Requests {
            of,
            since: hour,
            project: "wf-agents".to_string(),
            requests: 2,
        };
        assert_eq!(
            heed(&line, 3 * hour),
            "Item #1 \"wf-agents\", work W3: the architect of wf-agents asked the overseer 2 things the overseer \
             has not answered, the oldest 2h 00m ago: `wf-agents overseer-messages wf-agents` reads them."
        );
    }

    #[test]
    fn a_wait_line_distinguishes_an_architects_withdrawal_from_the_owners_decision() {
        let mut line = Line::ForAPerson {
            of: web::attention::Of {
                work: 5,
                item: 40,
                title: "Greet".to_string(),
            },
            since: 0,
            waits: vec![web::works::Wait {
                key: "owner-decides".to_string(),
                why: "Choose a design.".to_string(),
                architect: Some("trial".to_string()),
                ends: web::works::Ends::OwnerPause {
                    pause: 17,
                    overlaid_why: None,
                    can_deliver: false,
                },
            }],
            now: Now::Next {
                cell: "plan".to_string(),
            },
        };
        let said = heed(&line, 0);
        assert!(said.contains("waits for the owner at plan"), "{said}");
        assert!(
            said.contains("The architect of trial can withdraw this wait."),
            "{said}"
        );
        let Line::ForAPerson { waits, .. } = &mut line else {
            unreachable!()
        };
        waits.push(web::works::Wait {
            key: "limit".to_string(),
            why: "The round reached its limit.".to_string(),
            architect: Some("trial".to_string()),
            ends: web::works::Ends::GoOn { halt: 1 },
        });
        let said = heed(&line, 0);
        assert!(
            said.contains("Choose a design. (the owner) The architect of trial can withdraw this wait."),
            "{said}"
        );
        assert!(
            said.contains("The round reached its limit. (the owner or the architect of trial)"),
            "{said}"
        );
    }

    // A line of `wait` for what waits on the owner, and the lines of a halt, give the first line of a reason, say it was
    // cut and where the whole is.
    #[test]
    fn a_wait_line_cuts_a_reason_and_says_so() {
        let of = |work| web::attention::Of {
            work,
            item: 40,
            title: "Greet".to_string(),
        };
        let for_a_person = Line::ForAPerson {
            of: of(5),
            since: 0,
            waits: vec![web::works::Wait {
                key: "answer-way".to_string(),
                why: long_text(),
                architect: None,
                ends: web::works::Ends::Answer {
                    question: "way".to_string(),
                    version: Some(1),
                },
            }],
            now: Now::Next {
                cell: "plan".to_string(),
            },
        };
        let said = heed(&for_a_person, 0);
        assert!(said.contains("(cut; more in `wf-agents show 5`)"), "{said}");
        assert!(
            said.chars().count() <= 500,
            "{} characters: {said}",
            said.chars().count()
        );
        let engine = Line::Unexplained {
            of: of(6),
            since: 0,
            actor: None,
            now: Now::Paused {
                at: "plan".to_string(),
                by: Pauser::Engine,
                ran: true,
                why: Some(long_text()),
                waits_for: Vec::new(),
                open: Vec::new(),
                actor: None,
            },
        };
        let said = heed(&engine, 0);
        assert!(said.contains("(cut; more in `wf-agents show 6`)"), "{said}");
        assert!(
            said.chars().count() <= 500,
            "{} characters: {said}",
            said.chars().count()
        );
        let stalled = Line::Stalled {
            of: of(7),
            since: 0,
            now: Now::Stalled {
                at: "merge".to_string(),
                on: Vec::new(),
                by: Vec::new(),
                why: long_text(),
            },
        };
        let said = heed(&stalled, 0);
        assert!(said.contains("(cut; more in `wf-agents show 7`)"), "{said}");
        assert!(
            said.chars().count() <= 500,
            "{} characters: {said}",
            said.chars().count()
        );
    }

    // Read the same JSON shape as the command. An older answer with no architect names the owner.
    #[test]
    fn a_wait_line_names_who_can_end_each_wait() {
        use serde_json::json;

        let said = |waits| {
            let line = serde_json::from_value(json!({
                "kind": "forAPerson",
                "of": { "work": 5, "item": 40, "title": "Greet" },
                "since": 0,
                "now": { "kind": "next", "cell": "plan" },
                "waits": waits,
            }))
            .unwrap();
            heed(&line, 0)
        };
        let mut answer = json!({
            "key": "answer-way", "why": "Which way?",
            "ends": { "kind": "answer", "question": "way", "version": 1 },
        });
        let owner = said(json!([answer.clone()]));
        answer["architect"] = json!("wf-agents");
        let shared = said(json!([answer.clone()]));
        let mixed = said(json!([answer, {
            "key": "agents", "why": "The command line could not run.",
            "ends": { "kind": "outside", "what": "Repair the command line." },
        }]));
        assert_eq!(
            owner,
            "Item #40 \"Greet\", work W5: waits for the owner at plan for 0s: Which way?"
        );
        assert_eq!(
            shared,
            "Item #40 \"Greet\", work W5: waits for the owner or the architect of wf-agents at plan for 0s: Which way?"
        );
        assert_eq!(
            mixed,
            "Item #40 \"Greet\", work W5: waits at plan for 0s: Which way? (the owner or the architect of wf-agents) The command line could not run. (the owner)."
        );
    }
}
