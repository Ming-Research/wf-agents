//! The commands on the engine as a whole: `system`, `open`, `close` and `stop`.

use std::net::SocketAddr;

use hyper::Method;
use web::outside::{By, Cannot};
use web::settings::{AccountMoveBy, AccountsPage};
use web::system::usage::Usage;
use web::system::{
    Blocked, Figure, Going, LISTED, LatestStanding, LeftOf, Past, Rest, System, UnderWay, WaitReason, WaitedFor,
};
use web::works::{Against, Engine, EngineAct, Opened};

use super::said::{call_past, cost_past, dollars, duration, given_by, spent, time_past, utc};
use super::{clock, item_number, send, standing, usage, work_number};

/// How the system ran over this many days.
pub(super) async fn ask_system(address: SocketAddr, days: u64, limit: usize) -> Result<String, String> {
    let from = clock().saturating_sub(days.saturating_mul(DAY));
    let path = format!("/api/v1/system?weeks={from}");
    let system: System = send(address, Method::GET, &path, None::<&()>).await?;
    let going: Vec<Going> = send(address, Method::GET, "/api/v1/system/under-way", None::<&()>).await?;
    let blocked: Vec<Blocked> = send(address, Method::GET, "/api/v1/system/blocked", None::<&()>).await?;
    let mut said = system_said(&system, &going, days, limit);
    said.push_str(&blocked_said(&blocked));
    said.push_str(&lists(address, days, limit).await?);
    Ok(said)
}

/// What `system` lists after its own lines: the dearest models and the dearest accounts.
async fn lists(address: SocketAddr, days: u64, limit: usize) -> Result<String, String> {
    let mut said = String::new();
    for by in ["model", "account"] {
        let usage = usage::read(address, days, by, limit).await?;
        said.push_str(&list_said(&usage, days, by, limit));
    }
    Ok(said)
}

/// Every measurement a machine fault keeps from a machine, each on a line with where it failed and the observation
/// that says it; nothing where none is.
fn blocked_said(blocked: &[Blocked]) -> String {
    if blocked.is_empty() {
        return String::new();
    }
    let mut lines = vec![format!(
        "\nMeasurements kept from a machine until the fault is handled ({}):",
        blocked.len()
    )];
    lines.extend(blocked.iter().map(|b| {
        format!(
            "  {} of {} ({}) on {}: it failed at the step {} of the job {}, observation O{}",
            b.measure, b.workflow, b.project, b.machine, b.step, b.job, b.observation
        )
    }));
    lines.join("\n")
}

/// Whether the engine may move to another account at a usage limit, who switched it and when, and the latest moves.
pub(super) async fn ask_accounts(address: SocketAddr) -> Result<String, String> {
    let page: AccountsPage = send(address, Method::GET, "/api/v1/settings/accounts", None::<&()>).await?;
    Ok(accounts_said(&page))
}

/// The most moves of account listed.
const MOVES_LISTED: usize = 10;

fn mover(by: AccountMoveBy) -> &'static str {
    match by {
        AccountMoveBy::Owner => "the owner",
        AccountMoveBy::Engine => "the engine",
    }
}

fn accounts_said(page: &AccountsPage) -> String {
    let mut lines = vec![format!(
        "The engine {} move to another account at the usage limit of the one in use.",
        if page.moving_on { "may" } else { "may not" }
    )];
    if page.moving_on_changes.is_empty() {
        lines.push("This was never switched.".to_string());
    } else {
        lines.push("Switched, the newest first:".to_string());
        lines.extend(page.moving_on_changes.iter().map(|change| {
            format!(
                "  {} by {} at {}",
                if change.on { "on" } else { "off" },
                mover(change.by),
                utc(change.at)
            )
        }));
        if page.moving_on_older {
            lines.push("  and earlier switchings, not listed.".to_string());
        }
    }
    if page.moves.is_empty() {
        lines.push("No account was taken lately.".to_string());
    } else {
        lines.push("Accounts taken lately, the newest first:".to_string());
        lines.extend(page.moves.iter().take(MOVES_LISTED).map(|moved| {
            format!(
                "  {} at {} by {}{}",
                moved.to,
                utc(moved.at),
                mover(moved.by),
                moved
                    .from
                    .as_ref()
                    // default: a move from no account says none it left.
                    .map_or_else(String::new, |from| format!(", from {from}"))
            )
        }));
        if let Some(more) = page.moves.len().checked_sub(MOVES_LISTED).filter(|more| *more > 0) {
            lines.push(format!("  and {more} before them."));
        }
    }
    lines.join("\n")
}

/// The dearest groups by this key, on lines of their own after what is said before; nothing where there is none.
fn list_said(usage: &Usage, days: u64, by: &str, limit: usize) -> String {
    if usage.rows.is_empty() && usage.left_out == 0 {
        return String::new();
    }
    let more = format!(
        "wf-agents system usage --days {days} --by {by} --limit {}",
        limit + usage.left_out
    );
    format!("\n{}", usage::rows_said(usage, format!("By {by}:"), more).join("\n"))
}

/// A day, in milliseconds.
const DAY: u64 = 24 * 60 * 60 * 1000;

/// How a stop was asked for: at once and not yet confirmed, at once, or once what is under way has ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stopped {
    NotYet,
    AtOnce,
    Once,
}

/// The most rounds under way a stop lists.
const STOP_LISTED: usize = 20;

/// What a stop does to what is under way, as `system` read it just before: each round under way, with how long it has
/// taken and how much longer it is expected to take; for a stop at once not yet confirmed, that nothing was stopped.
fn stop_said(system: &System, stopped: Stopped) -> String {
    let rounds: Vec<&UnderWay> = (system.under_way.iter())
        .filter(|u| matches!(u, UnderWay::Round { .. }))
        .collect();
    let latest = web::system::rest_of_rounds(&system.under_way);
    let mut listed = Vec::new();
    for under_way in &rounds {
        let UnderWay::Round {
            work,
            item,
            cell,
            began,
            rest,
            ..
        } = under_way
        else {
            continue;
        };
        // default: a round with no estimate is taken as longer than any of its history, as `rest_of_rounds` documents.
        let rest = rest.unwrap_or(Rest::Longer {});
        let to_come = match rest {
            Rest::Expected { ms } => format!("about {} more", duration(ms)),
            Rest::Longer {} => "longer than any round of its history".to_string(),
        };
        listed.push(format!(
            "  {work} of {item} at {cell}: {} so far, {to_come}",
            duration(system.now.saturating_sub(*began)),
            work = work_number(*work),
            item = item_number(*item)
        ));
    }
    if listed.len() > STOP_LISTED {
        let left = listed.len() - STOP_LISTED;
        listed.truncate(STOP_LISTED);
        listed.push(format!("  And {left} more."));
    }
    let n = rounds.len();
    let these = if n == 1 {
        "this round".to_string()
    } else {
        format!("these {n} rounds")
    };
    let head = match stopped {
        Stopped::NotYet if n == 0 => {
            return "Nothing is stopped: no round is under way, and `wf-agents stop --now --yes` stops the engine at \
                    once."
                .to_string();
        }
        Stopped::NotYet => format!(
            "Nothing is stopped: `wf-agents stop --now --yes` stops the engine at once and cuts off {these}, which \
             `wf-agents stop` waits for:"
        ),
        Stopped::AtOnce if n == 0 => return "The engine stopped at once; no round was under way.".to_string(),
        Stopped::AtOnce => format!("The engine stopped at once, cutting off {these}:"),
        Stopped::Once if n == 0 => {
            return "Stop requested. No round was under way. Queued works can still merge.".to_string();
        }
        Stopped::Once => {
            let ends = match latest {
                Rest::Expected { ms } => format!("expected in about {}", duration(ms)),
                Rest::Longer {} => "once a round that has taken longer than any before has ended".to_string(),
            };
            format!("The engine will drain the merge queue and finish {these}, {ends}:")
        }
    };
    std::iter::once(head).chain(listed).collect::<Vec<_>>().join("\n")
}

/// Stops the engine, or says what a stop at once would cut off: what is under way is read first, then, but for a stop at
/// once that is not confirmed, the engine is asked to stop and what it waits for is said.
pub(crate) async fn stop(address: SocketAddr, now: bool, yes: bool) -> Result<String, String> {
    let path = format!("/api/v1/system?weeks={}", clock());
    let system: System = send(address, Method::GET, &path, None::<&()>).await?;
    if now && !yes {
        return Ok(stop_said(&system, Stopped::NotYet));
    }
    let act = EngineAct::Stop { now };
    if let Err(why) = send::<(), _>(address, Method::POST, "/api/v1/engine/acts", Some(&act)).await {
        // An engine that ends on the stop may end before its answer is sent: one that no longer answers has stopped.
        if send::<Engine, ()>(address, Method::GET, "/api/v1/engine", None)
            .await
            .is_ok()
        {
            return Err(why);
        }
    }
    Ok(stop_said(&system, if now { Stopped::AtOnce } else { Stopped::Once }))
}

/// The rounds under way as the engine says them, each in a line of words that names it, in the order the engine gives
/// them: what a stop waits for, read again to see which have ended.
pub(crate) async fn rounds_under_way(address: SocketAddr) -> Result<Vec<String>, String> {
    let path = format!("/api/v1/system?weeks={}", clock());
    let system: System = send(address, Method::GET, &path, None::<&()>).await?;
    Ok(system
        .under_way
        .iter()
        .filter_map(|under_way| match under_way {
            UnderWay::Round { work, item, cell, .. } => {
                Some(format!("{} of {} at {cell}", work_number(*work), item_number(*item)))
            }
            _ => None,
        })
        .collect())
}

/// Opens or closes items in the running scope, and says what an open did and how the engine stands after it.
pub(super) async fn scope(address: SocketAddr, act: EngineAct) -> Result<String, String> {
    let did = match act {
        EngineAct::Open { item } => {
            let opened: Opened = send(address, Method::POST, "/api/v1/engine/acts", Some(&act)).await?;
            Some(opened_said(&opened, item))
        }
        _ => {
            send::<(), _>(address, Method::POST, "/api/v1/engine/acts", Some(&act)).await?;
            None
        }
    };
    let after: Engine = send(address, Method::GET, "/api/v1/engine", None::<&()>).await?;
    let now = standing(&after);
    Ok(match did {
        Some(did) => format!("{did}\n{now}"),
        None => now,
    })
}

/// How many items of other projects the answer of an open names; the rest it counts.
const AWAITED_LISTED: usize = 10;

/// What an open did, in lines: what came to run in each project, what that waits for in other projects and does not
/// run, and the hold on the item opened.
fn opened_said(opened: &Opened, item: Option<u64>) -> String {
    let mut lines = Vec::new();
    if let (Some(item), Some(by)) = (item, opened.held) {
        let item = item_number(item);
        let by = item_number(by);
        lines.push(format!(
            "{item} is on hold by the hold of {by}: it does not run until that hold is lifted."
        ));
    }
    if opened.projects.is_empty() {
        lines.push("No item that did not run before runs now.".to_string());
    }
    for of in &opened.projects {
        // default: an item kept before items had projects is of none.
        let project = of.project.as_deref().unwrap_or("no project");
        let items = if of.running == 1 { "item runs" } else { "items run" };
        lines.push(format!(
            "{project}: {} more {items} now, {} of them waiting for items.",
            of.running, of.waiting
        ));
    }
    if !opened.awaited.is_empty() {
        lines.push("They wait for these items of other projects, which do not run:".to_string());
        for awaited in opened.awaited.iter().take(AWAITED_LISTED) {
            let number = item_number(awaited.item);
            // default: an item kept before items had projects is of none.
            let project = awaited.project.as_deref().unwrap_or("no project");
            let why = match awaited.hold {
                Some(by) => format!("on hold by the hold of {}; lift that hold first", item_number(by)),
                None => format!("outside the running scope; `wf-agents open {}` runs it", awaited.item),
            };
            lines.push(format!("  {number} ({project}): {why}."));
        }
        let more = opened.awaited.len().saturating_sub(AWAITED_LISTED);
        if more > 0 {
            lines.push(format!(
                "  and {more} more; `wf-agents layer <item>` lists what an item depends on and how each stands."
            ));
        }
    }
    lines.join("\n")
}

/// A measure of a round under way, in words: what it is, and whether it is past the line it is judged by, with what
/// gives the line, where it has one.
fn figure_said(what: &str, figure: &Figure, unit: impl Fn(u64) -> String) -> String {
    match &figure.line {
        Some(line) => format!(
            "{what} {}, {} the line of {} that {}",
            unit(figure.value),
            if figure.past { "past" } else { "within" },
            unit(line.value),
            given_by(line)
        ),
        None => format!("{what} {}, no line yet", unit(figure.value)),
    }
}

/// When a work's time begins and what works waited for in the span. Each cause has its total time, completed stops,
/// median and longest. The other lines give time waiting for CI, time in the CI queue, slots held, works running,
/// and time whose cause is not known.
fn waited_said(waited: &WaitedFor) -> Vec<String> {
    if waited.by.is_empty() {
        return Vec::new();
    }
    let many = |n: usize, one: &str| format!("{n} {one}{}", if n == 1 { "" } else { "s" });
    let ends = |stopped: &web::system::Stopped| match (stopped.median_ms, stopped.longest_ms) {
        (Some(median), Some(longest)) => format!("median {}, longest {}", duration(median), duration(longest)),
        _ => "none ended".to_string(),
    };
    let mut lines = vec![
        "Waited (total time, completed stops, and their median and longest. Time begins at a work's first release \
         or first round, whichever came first):"
            .to_string(),
    ];
    for by in &waited.by {
        let cause = match by.reason {
            WaitReason::Owner => "the owner",
            WaitReason::Items => "the items its item depends on",
            WaitReason::Slot => "a slot",
            WaitReason::Turn => "the turn to check and merge",
            WaitReason::Paused => "a pause",
            WaitReason::UsageLimit => "the usage limit to lift",
            WaitReason::Offline => "the network to return",
            WaitReason::Unavailable => "the model service to respond",
            WaitReason::HostLimit => "the GitHub limit to lift",
            WaitReason::HostFault => "GitHub to recover",
            WaitReason::NoRunner => "a CI runner to take the run",
        };
        lines.push(format!(
            "  for {cause}: {}, {} in all; {}",
            many(by.stopped.stops, "stop"),
            duration(by.stopped.total_ms),
            ends(&by.stopped)
        ));
    }
    let ci = &waited.ci;
    let queued = match (ci.queued_median_ms, ci.queued_longest_ms) {
        (Some(median), Some(longest)) => format!(
            "; {} said how long {} waited for a runner, median {}, longest {}",
            many(ci.jobs, "job"),
            if ci.jobs == 1 { "it" } else { "they" },
            duration(median),
            duration(longest)
        ),
        _ => "; no job said how long it waited for a runner".to_string(),
    };
    lines.push(format!(
        "  for CI (a call or a round that waited for a run): {}, {} in all; {}{queued}",
        many(ci.waited.stops, "wait"),
        duration(ci.waited.total_ms),
        ends(&ci.waited)
    ));
    let slots = &waited.occupancy;
    let of = match (slots.slots, slots.recorded) {
        (Some(most), true) => format!(", of {most} slots"),
        (Some(most), false) => format!(", of {most} slots (the slots were kept only from part of the span)"),
        (None, _) => ", the slots not having been kept".to_string(),
    };
    let thousandths = |n: u64| format!("{}.{:01}", n / 1000, n % 1000 / 100);
    lines.push(format!(
        "  slots: on average {} works held one, at most {}{of}; on average {} ran, at most {}",
        thousandths(slots.taking_avg),
        slots.taking_peak,
        thousandths(slots.running_avg),
        slots.running_peak
    ));
    if waited.unseparated.total_ms > 0 {
        lines.push(format!(
            "  {} of waiting has an unknown cause in the records",
            duration(waited.unseparated.total_ms)
        ));
    }
    if waited.uncounted > 0 {
        lines.push(format!(
            "  works not counted, their flow's version not having been kept: {}",
            waited.uncounted
        ));
    }
    lines
}

/// What the system says of the main branch of each project it reads the commits of: how many commits did not come in
/// through the flow, how many merges it records that main does not hold and how many commits main holds that are not
/// by the installation's identity, from when it counts, each listed, at most `limit` of each, the latest first; or why
/// it cannot say. `more` says how many are left out and how to see them.
fn outside_said(system: &System, limit: usize, more: &dyn Fn(usize) -> String) -> Vec<String> {
    let mut lines = Vec::new();
    for main in &system.outside_main {
        let project = &main.project;
        match &main.cannot {
            Some(Cannot::Unreadable { since, why }) => {
                lines.push(format!(
                    "The commits of the main branch of {project} could not be read since {}: {why}",
                    utc(*since)
                ));
                continue;
            }
            Some(Cannot::Without) => {
                lines.push(format!(
                    "{project} has no pull requests: the engine cannot say which commits of its main came in through the flow."
                ));
                continue;
            }
            None => {}
        }
        // default: a project with no work has no time to count from, and is said so in words, not given a time.
        let from = main.since.map_or_else(|| "no time".to_string(), utc);
        lines.push(format!(
            "The main branch of {project}, counted from {from}: {} commits did not come in through the flow, {} merges are \
             recorded that main does not hold, and {} commits are not by the installation's identity.",
            main.commits.len(),
            main.unreachable.len(),
            main.not_by.len()
        ));
        for untold in main.untold.iter().take(limit) {
            lines.push(format!(
                "  {} of {} merged {} with no pull request kept: no commit of main is counted before it.",
                work_number(untold.work),
                item_number(untold.item),
                utc(untold.at)
            ));
        }
        if main.untold.len() > limit {
            lines.push(more(main.untold.len() - limit));
        }
        for commit in main.commits.iter().take(limit) {
            let pulls = match commit.pulls.as_slice() {
                [] => "no pull request".to_string(),
                [one] => format!("pull request {one}"),
                many => format!(
                    "pull requests {}",
                    many.iter().map(u64::to_string).collect::<Vec<_>>().join(", ")
                ),
            };
            lines.push(format!(
                "  {} {} {}: {} ({pulls})",
                &commit.sha[..commit.sha.len().min(9)],
                utc(commit.time),
                commit.author,
                commit.subject
            ));
        }
        if main.commits.len() > limit {
            lines.push(more(main.commits.len() - limit));
        }
        for merge in main.unreachable.iter().take(limit) {
            let how = match merge.by {
                By::Engine => "merged by the engine",
                By::Outside => "ended as merged outside the engine",
            };
            // default: a merge the engine made has no word of whoever recorded it, and one ended outside the engine may
            // have none: the line then says nothing more, as there is nothing more to say.
            let why = merge.why.as_deref().map_or_else(String::new, |why| format!(" ({why})"));
            lines.push(format!(
                "  {} of {}, {how} {}: pull request {} is the pull request of no commit of main{why}",
                work_number(merge.work),
                item_number(merge.item),
                utc(merge.at),
                merge.pull
            ));
        }
        if main.unreachable.len() > limit {
            lines.push(more(main.unreachable.len() - limit));
        }
        for commit in main.not_by.iter().take(limit) {
            lines.push(format!(
                "  {} came into main {}, by {}, committed by {}: {}",
                &commit.sha[..commit.sha.len().min(9)],
                utc(commit.time),
                commit.author,
                commit.committer,
                commit.subject
            ));
        }
        if main.not_by.len() > limit {
            lines.push(more(main.not_by.len() - limit));
        }
    }
    lines
}

/// What is said of the rest of a list of the span that has `total` rows, of which the engine gave `listed`, its first
/// [`LISTED`] at most, the latest first, and `limit` are said: how many more there are, and how to see those the engine
/// gave; the earliest it did not give it counts alone, and no `--days` reaches them, the span ending now.
fn rest_said(total: usize, listed: usize, limit: usize, days: u64) -> Option<String> {
    let shown = listed.min(limit);
    let left = total.max(listed).saturating_sub(shown);
    if left == 0 {
        return None;
    }
    let mut said = if listed > shown {
        format!(
            "  And {left} more: wf-agents system --days {days} --limit {}",
            limit + (listed - shown)
        )
    } else {
        format!("  And {left} more")
    };
    let unlisted = total.saturating_sub(listed);
    if unlisted > 0 {
        said.push_str(&format!(
            ", the earliest {unlisted} of them past the latest {LISTED} the engine lists, and counted alone"
        ));
    }
    Some(said)
}

/// What the program of a round under way reported as its error and has not gone on from.
pub(super) fn reported_said(reported: &web::system::Reported) -> String {
    format!(
        "its program has reported \"{}\" since {}",
        reported.message,
        utc(reported.since)
    )
}

/// How the system ran over the last `days`: what its rounds took, what ended past the lines of its history, the latest
/// first, and what is under way against its own, the oldest first, each agent's round with what its calls have come to
/// so far as `going` says it, at most `limit` of each, with how many more there are and how to see them.
fn system_said(system: &System, going: &[Going], days: u64, limit: usize) -> String {
    let mut lines = vec![format!(
        "Over the last {days} {}: {}.",
        if days == 1 { "day" } else { "days" },
        spent(&system.spent)
    )];
    let more = |left: usize| {
        format!(
            "  And {left} more: wf-agents system --days {days} --limit {}",
            limit + left
        )
    };
    lines.extend(waited_said(&system.waited));
    if system.past.is_empty() {
        lines.push("Nothing ended past the lines of its history.".to_string());
    } else {
        lines.push("Past the lines of their history, the latest first:".to_string());
    }
    for past in system.past.iter().take(limit) {
        lines.push(match past {
            Past::Round {
                work,
                item,
                cell,
                run,
                round,
                ended,
                judged,
            } => {
                let mut said = Vec::new();
                if let Some(cost) = judged.cost.filter(|cost| cost.past) {
                    said.push(cost_past(&cost));
                }
                if let Some(time) = judged.time.filter(|time| time.past) {
                    said.push(time_past("took", &time));
                }
                format!(
                    "  {work} of {item}, round {round} of run {run} of {cell}, ended {}: {}",
                    utc(*ended),
                    said.join("; "),
                    work = work_number(*work),
                    item = item_number(*item)
                )
            }
            Past::Call {
                work,
                item,
                cell,
                run,
                call,
                tool,
                done,
                time,
                size,
            } => format!(
                "  {work} of {item}, call {call} of the tool {tool} by run {run} of {cell}, done {}: {}",
                utc(*done),
                call_past(true, *time, *size).join("; "),
                work = work_number(*work),
                item = item_number(*item)
            ),
        });
    }
    lines.extend(rest_said(system.whole.counts.past, system.past.len(), limit, days));
    if let Some(stop) = &system.stopping {
        let how = if stop.at_once {
            "at once"
        } else {
            "after draining the merge queue"
        };
        let ends = match stop.rest {
            Rest::Expected { ms } => format!("expected to end in about {}", duration(ms)),
            Rest::Longer {} => "to end once a round that has taken longer than any before has ended".to_string(),
        };
        lines.push(format!(
            "The engine was asked {} to stop {how}. The current rounds are {ends}.",
            utc(stop.since)
        ));
    }
    // A head of main the engine could not read is not a main it found well: it is said, as the page says it.
    for unread in &system.unreadable_main {
        lines.push(format!(
            "The head of the main branch of {} could not be read since {}: {}",
            unread.project,
            utc(unread.since),
            unread.why
        ));
    }
    lines.extend(outside_said(system, limit, &more));
    if system.under_way.is_empty() {
        lines.push("Nothing is under way.".to_string());
    } else {
        lines.push("Under way, the oldest first:".to_string());
    }
    let so_far = |time: &Option<Against>, since: u64, what: &str| match time {
        Some(time) => format!(
            "{} so far, {} the line of {} that {}",
            duration(time.value),
            if time.past { "past" } else { "within" },
            duration(time.line.value),
            given_by(&time.line)
        ),
        None => format!(
            "{} so far, no line yet, too few {what} having ended",
            duration(system.now.saturating_sub(since))
        ),
    };
    for under_way in system.under_way.iter().take(limit) {
        lines.push(match under_way {
            UnderWay::Round {
                work,
                item,
                cell,
                run,
                round,
                began,
                time,
                rest,
            } => {
                let rest = match rest {
                    Some(Rest::Expected { ms }) => format!("; about {} more", duration(*ms)),
                    Some(Rest::Longer {}) => "; longer than any round of its history".to_string(),
                    None => String::new(),
                };
                // What its calls have come to so far, against the lines of its history; nothing before its
                // carrier says any.
                let calls = going
                    .iter()
                    .find(|g| g.work == *work && g.run == *run && g.round == *round)
                    // default: a round that no entry of `going` matches says nothing of its calls.
                    .map_or_else(String::new, |g| {
                        let said = [
                            g.context.map(|context| format!("its context is {context} tokens")),
                            g.cost.map(|f| figure_said("its calls cost", &f, dollars)),
                            g.reported.as_ref().map(reported_said),
                        ];
                        let said: Vec<String> = said.into_iter().flatten().collect();
                        if said.is_empty() {
                            String::new()
                        } else {
                            format!("; {}", said.join(", "))
                        }
                    });
                format!(
                    "  {work} of {item}, round {round} of run {run} of {cell}, since {}: {}{rest}{calls}",
                    utc(*began),
                    so_far(time, *began, "rounds of its cell"),
                    work = work_number(*work),
                    item = item_number(*item)
                )
            }
            UnderWay::Call {
                work,
                item,
                cell,
                run,
                call,
                tool,
                made,
                time,
            } => format!(
                "  {work} of {item}, call {call} of the tool {tool} by run {run} of {cell}, since {}: {}",
                utc(*made),
                so_far(time, *made, "calls of its tool"),
                work = work_number(*work),
                item = item_number(*item)
            ),
        });
    }
    if system.under_way.len() > limit {
        lines.push(more(system.under_way.len() - limit));
    }
    if !system.left_behind.is_empty() {
        lines.push("Left running by a program as it ended, and stopped, the latest first:".to_string());
    }
    for left in system.left_behind.iter().take(limit) {
        let of = match &left.of {
            LeftOf::Try {
                cell,
                run,
                round,
                attempt,
            } => format!("try {attempt} of round {round} of run {run} of {cell}"),
            LeftOf::Act { cell, run, round } => format!("the check of round {round} of run {run} of {cell}"),
            LeftOf::Call { cell, run, call, tool } => {
                format!("the check of call {call} of the tool {tool} by run {run} of {cell}")
            }
            LeftOf::Ping { line, session } => format!("a keep-warm ping of session {session} of the line {line}"),
            LeftOf::Fork { cell, run, round } => format!("a fork of round {round} of run {run} of {cell}"),
        };
        lines.push(format!(
            "  {} of {}, {of}, ended {}: {} {}",
            work_number(left.work),
            item_number(left.item),
            utc(left.at),
            left.processes,
            if left.processes == 1 { "process" } else { "processes" }
        ));
    }
    lines.extend(rest_said(
        system.whole.counts.left_behind,
        system.left_behind.len(),
        limit,
        days,
    ));
    if !system.short_of_time.is_empty() {
        lines.push(
            "Calls of run_tests the fast check's budget kept tests of from their end, by day, the latest first:"
                .to_string(),
        );
    }
    for day in system.short_of_time.iter().take(limit) {
        lines.push(format!(
            "  {} on the day from {}: {} {}; tests stopped {}, not started {}, refused {}",
            // default: a day of no project is said as `no project`, in words.
            day.project.as_deref().unwrap_or("no project"),
            utc(day.day),
            day.calls,
            if day.calls == 1 { "call" } else { "calls" },
            day.stopped,
            day.not_started,
            day.refused
        ));
    }
    if system.short_of_time.len() > limit {
        lines.push(more(system.short_of_time.len() - limit));
    }
    for tests in &system.tests {
        lines.extend(tests_said(tests, days, limit));
    }
    lines.join("\n")
}

/// A time of a test or a job, in milliseconds or seconds.
fn millis_said(ms: u64) -> String {
    if ms < 1000 {
        format!("{ms} ms")
    } else {
        format!("{:.1} s", ms as f64 / 1000.0)
    }
}

/// What a project's merged checks say of how long its tests and jobs took, each list at most `limit` long, with how
/// many more there are and how to see them.
fn tests_said(tests: &web::system::TestTimes, days: u64, limit: usize) -> Vec<String> {
    // default: a project with no name is said as "a project with no name" in words.
    let project = tests.project.as_deref().unwrap_or("a project with no name");
    let mut lines = vec![format!(
        "Times of the tests and jobs of {project}, from its {} merged checks:",
        tests.checks
    )];
    let more = |left: usize| {
        format!(
            "  And {left} more: wf-agents system --days {days} --limit {}",
            limit + left
        )
    };
    if tests.machines.is_empty() {
        lines.push("  No machine is known of the tests of these merged checks.".to_string());
    }
    for m in tests.machines.iter().take(limit) {
        lines.push(match &m.standing {
            LatestStanding::Judged(l) => format!(
                "  Machine {}: {} merged checks; in the latest, {}'s, the {} tests it shares with the ones before it took {} \
                 against a median of {} in those, {} the line of {}.",
                m.machine,
                m.checks,
                work_number(l.work),
                l.tests,
                millis_said(l.sum),
                millis_said(l.median),
                if l.slower { "past" } else { "under" },
                millis_said(l.line)
            ),
            LatestStanding::TooFew => format!(
                "  Machine {}: {} merged checks, too few to judge how long its tests took.",
                m.machine, m.checks
            ),
            LatestStanding::Unshared => format!(
                "  Machine {}: {} merged checks; its latest has no test that is in every one of the ones before it, so \
                 nothing was compared.",
                m.machine, m.checks
            ),
        });
    }
    if tests.machines.len() > limit {
        lines.push(more(tests.machines.len() - limit));
    }
    lines.push("  The latest merges, the latest last, with what each check took and the tests it added:".to_string());
    let skipped = tests.merges.len().saturating_sub(limit);
    for m in tests.merges.iter().skip(skipped) {
        let jobs: Vec<String> = (m.jobs.iter())
            .map(|j| format!("{} {}", j.name, millis_said(j.millis)))
            .collect();
        lines.push(format!(
            "    {}: jobs {}; the tests {}; {} tests added, {}",
            work_number(m.work),
            if jobs.is_empty() {
                "none read".to_string()
            } else {
                jobs.join(", ")
            },
            millis_said(m.tests_millis),
            m.added,
            millis_said(m.added_millis)
        ));
    }
    if skipped > 0 {
        lines.push(more(skipped));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use web::system::{Counts, Whole};
    use web::works::{Awaited, OpenedProject, Spent};

    // The system view says, by project and day, the latest first and bounded as every list is, how many calls of
    // run_tests the fast check's budget kept tests of from their end, and how many tests it stopped, did not start and
    // refused. Microseconds.
    // Every measurement kept from a machine is said, not only the first, so that all of them are seen at once.
    // Who switched the moving on and when, and the latest moves, are said, so that a change no one remembers is found.
    #[test]
    fn the_switching_of_moving_on_and_the_latest_moves_are_said_bounded() {
        let moved = |n: u64| web::settings::AccountMove {
            at: n,
            from: Some("first".to_string()),
            to: format!("account-{n}"),
            by: AccountMoveBy::Engine,
            left_resets: None,
            left_ceiling: None,
        };
        let page = AccountsPage {
            now: 0,
            accounts: Vec::new(),
            in_use: None,
            moving_on: true,
            moving_on_changes: vec![web::settings::Switching {
                on: true,
                by: AccountMoveBy::Owner,
                at: 0,
            }],
            moving_on_older: true,
            moves: (0..12).map(moved).collect(),
            programs: Vec::new(),
            closed: None,
        };
        let said = accounts_said(&page);
        assert!(said.contains(&format!("\n  on by the owner at {}\n", utc(0))), "{said}");
        assert!(
            said.contains("account-9 at") && !said.contains("account-10 at"),
            "{said}"
        );
        assert!(said.ends_with("\n  and 2 before them."), "{said}");
        assert!(said.contains("\n  and earlier switchings, not listed.\n"), "{said}");
    }

    #[test]
    fn every_blocked_measurement_is_listed() {
        let blocked = |measure: &str| Blocked {
            project: "trial".to_string(),
            workflow: "measure.yml".to_string(),
            measure: measure.to_string(),
            machine: "nuc".to_string(),
            job: "measure".to_string(),
            step: "Set up".to_string(),
            observation: 7,
        };
        let said = blocked_said(&[blocked("compare"), blocked("regression")]);
        assert_eq!(
            said,
            "\nMeasurements kept from a machine until the fault is handled (2):\n  compare of measure.yml (trial) on \
             nuc: it failed at the step Set up of the job measure, observation O7\n  regression of measure.yml (trial) \
             on nuc: it failed at the step Set up of the job measure, observation O7"
        );
        assert_eq!(blocked_said(&[]), "");
    }

    #[test]
    fn the_system_says_by_project_and_day_how_often_the_fast_budget_kept_tests_from_their_end() {
        let day = |day: u64, calls: usize| web::system::ShortDay {
            project: Some("Firn-wf".to_string()),
            day,
            calls,
            stopped: 2,
            not_started: 3,
            refused: 0,
        };
        let system = System {
            now: 0,
            from: None,
            spent: Spent::default(),
            pinged: Spent::default(),
            weeks: Vec::new(),
            by_project: Vec::new(),
            by_cell: Vec::new(),
            by_model: Vec::new(),
            by_level: Vec::new(),
            by_work: Vec::new(),
            merged: Vec::new(),
            cancelled: Vec::new(),
            added: Vec::new(),
            sent_back: Vec::new(),
            failed: Vec::new(),
            past: Vec::new(),
            under_way: Vec::new(),
            tests: Vec::new(),
            left_behind: Vec::new(),
            short_of_time: vec![day(2 * 86_400_000, 1), day(86_400_000, 4), day(0, 2)],
            stopping: None,
            red_main: Vec::new(),
            nightly_unknown: Vec::new(),
            unreadable_main: Vec::new(),
            outside_main: Vec::new(),
            load: Default::default(),
            waited: WaitedFor::default(),
            whole: Default::default(),
        };
        let said = system_said(&system, &[], 7, 2);
        assert!(
            said.ends_with(
                "Calls of run_tests the fast check's budget kept tests of from their end, by day, the latest first:\n  \
                 Firn-wf on the day from 1970-01-03 00:00 UTC: 1 call; tests stopped 2, not started 3, refused 0\n  \
                 Firn-wf on the day from 1970-01-02 00:00 UTC: 4 calls; tests stopped 2, not started 3, refused 0\n  \
                 And 1 more: wf-agents system --days 7 --limit 3"
            ),
            "{said}"
        );
    }

    // The system view says, for each cause, how many stops ended and how long they took with the median and the longest,
    // what CI took, and the slots held; what it does not know it says so, never as nothing.
    #[test]
    fn the_system_says_what_the_works_waited_for_and_what_of_it_is_not_known() {
        let stopped =
            |stops: usize, total_ms: u64, median_ms: Option<u64>, longest_ms: Option<u64>| web::system::Stopped {
                stops,
                total_ms,
                median_ms,
                longest_ms,
            };
        let by = |reason: WaitReason, stopped: web::system::Stopped| web::system::WaitedBy { reason, stopped };
        let system = System {
            now: 0,
            from: None,
            spent: Spent::default(),
            pinged: Spent::default(),
            weeks: Vec::new(),
            by_project: Vec::new(),
            by_cell: Vec::new(),
            by_model: Vec::new(),
            by_level: Vec::new(),
            by_work: Vec::new(),
            merged: Vec::new(),
            cancelled: Vec::new(),
            added: Vec::new(),
            sent_back: Vec::new(),
            failed: Vec::new(),
            past: Vec::new(),
            under_way: Vec::new(),
            tests: Vec::new(),
            left_behind: Vec::new(),
            short_of_time: Vec::new(),
            stopping: None,
            red_main: Vec::new(),
            nightly_unknown: Vec::new(),
            unreadable_main: Vec::new(),
            outside_main: Vec::new(),
            load: Default::default(),
            waited: WaitedFor {
                by: vec![
                    by(
                        WaitReason::Owner,
                        stopped(3, 5_400_000, Some(1_800_000), Some(3_600_000)),
                    ),
                    by(WaitReason::Items, stopped(0, 0, None, None)),
                    by(WaitReason::Slot, stopped(1, 90_000, None, None)),
                    by(WaitReason::Turn, stopped(2, 20_000, Some(10_000), Some(15_000))),
                    by(WaitReason::Paused, stopped(0, 0, None, None)),
                ],
                unseparated: stopped(0, 7_200_000, None, None),
                ci: web::system::CiWaited {
                    waited: stopped(4, 3_660_000, Some(900_000), Some(1_200_000)),
                    jobs: 1,
                    queued_median_ms: Some(5_000),
                    queued_longest_ms: Some(5_000),
                },
                occupancy: web::system::Occupancy {
                    taking_avg: 1_500,
                    taking_peak: 3,
                    running_avg: 1_250,
                    running_peak: 2,
                    slots: Some(4),
                    recorded: false,
                },
                uncounted: 2,
            },
            whole: Default::default(),
        };
        let said = system_said(&system, &[], 7, 2);
        let waited: Vec<&str> = said
            .lines()
            .skip_while(|line| !line.starts_with("Waited"))
            .take_while(|line| line.starts_with("Waited") || line.starts_with("  "))
            .collect();
        assert_eq!(
            waited,
            [
                "Waited (total time, completed stops, and their median and longest. Time begins at a work's first \
                 release or first round, whichever came first):",
                "  for the owner: 3 stops, 1h 30m in all; median 30m 00s, longest 1h 00m",
                "  for the items its item depends on: 0 stops, 0s in all; none ended",
                "  for a slot: 1 stop, 1m 30s in all; none ended",
                "  for the turn to check and merge: 2 stops, 20s in all; median 10s, longest 15s",
                "  for a pause: 0 stops, 0s in all; none ended",
                "  for CI (a call or a round that waited for a run): 4 waits, 1h 01m in all; median 15m 00s, longest \
                 20m 00s; 1 job said how long it waited for a runner, median 5s, longest 5s",
                "  slots: on average 1.5 works held one, at most 3, of 4 slots (the slots were kept only from part of \
                 the span); on average 1.2 ran, at most 2",
                "  2h 00m of waiting has an unknown cause in the records",
                "  works not counted, their flow's version not having been kept: 2",
            ],
            "{said}"
        );
    }

    // The system view lists what each program run for a work left running and had stopped, the latest first, saying
    // which program it was: a try of a round, the check of an act's round or of a call, a keep-warm ping or a fork.
    // Microseconds.
    #[test]
    fn the_system_says_which_program_left_processes_running_and_how_many() {
        let left = |at: u64, of: LeftOf, processes: usize| web::system::LeftBehind {
            work: 4,
            item: 9,
            of,
            at,
            processes,
        };
        let system = System {
            now: 600_000,
            from: None,
            spent: Spent::default(),
            pinged: Spent::default(),
            weeks: Vec::new(),
            by_project: Vec::new(),
            by_cell: Vec::new(),
            by_model: Vec::new(),
            by_level: Vec::new(),
            by_work: Vec::new(),
            merged: Vec::new(),
            cancelled: Vec::new(),
            added: Vec::new(),
            sent_back: Vec::new(),
            failed: Vec::new(),
            past: Vec::new(),
            under_way: Vec::new(),
            tests: Vec::new(),
            left_behind: vec![
                left(
                    300_000,
                    LeftOf::Fork {
                        cell: "I1".to_string(),
                        run: 7,
                        round: 1,
                    },
                    2,
                ),
                left(
                    240_000,
                    LeftOf::Ping {
                        line: "engineer".to_string(),
                        session: 2,
                    },
                    1,
                ),
                left(
                    180_000,
                    LeftOf::Call {
                        cell: "I1".to_string(),
                        run: 7,
                        call: 3,
                        tool: "run_tests".to_string(),
                    },
                    2,
                ),
                left(
                    120_000,
                    LeftOf::Act {
                        cell: "M1".to_string(),
                        run: 8,
                        round: 1,
                    },
                    3,
                ),
                left(
                    60_000,
                    LeftOf::Try {
                        cell: "I1".to_string(),
                        run: 7,
                        round: 2,
                        attempt: 1,
                    },
                    1,
                ),
            ],
            short_of_time: Vec::new(),
            stopping: None,
            red_main: Vec::new(),
            nightly_unknown: Vec::new(),
            unreadable_main: Vec::new(),
            outside_main: Vec::new(),
            load: Default::default(),
            waited: WaitedFor::default(),
            whole: Default::default(),
        };
        let said = system_said(&system, &[], 7, 10);
        assert!(
            said.ends_with(
                "Left running by a program as it ended, and stopped, the latest first:\n  W4 of #9, a fork of round 1 \
                 of run 7 of I1, ended 1970-01-01 00:05 UTC: 2 processes\n  W4 of #9, a keep-warm ping of session 2 of \
                 the line engineer, ended 1970-01-01 00:04 UTC: 1 process\n  W4 of #9, the check of call 3 \
                 of the tool run_tests by run 7 of I1, ended 1970-01-01 00:03 UTC: 2 processes\n  W4 of #9, the check of \
                 round 1 of run 8 of M1, ended 1970-01-01 00:02 UTC: 3 processes\n  W4 of #9, try 1 of round 2 of run 7 \
                 of I1, ended 1970-01-01 00:01 UTC: 1 process"
            ),
            "{said}"
        );
    }

    // A list the engine cut to its latest `LISTED` rows says how many of the earliest it did not give, which it counts
    // alone; a list it gave whole says how to see the rest as before. Fails where a cut list reads as whole.
    #[test]
    fn a_list_the_engine_cut_says_how_many_of_its_rows_it_did_not_give() {
        assert_eq!(
            rest_said(300, LISTED, 10, 7).as_deref(),
            Some(
                "  And 290 more: wf-agents system --days 7 --limit 50, the earliest 250 of them past the latest 50 the \
                 engine lists, and counted alone"
            )
        );
        assert_eq!(
            rest_said(300, LISTED, 60, 7).as_deref(),
            Some("  And 250 more, the earliest 250 of them past the latest 50 the engine lists, and counted alone")
        );
        assert_eq!(
            rest_said(12, 12, 10, 7).as_deref(),
            Some("  And 2 more: wf-agents system --days 7 --limit 12")
        );
        assert_eq!(rest_said(12, 12, 12, 7), None);
    }

    #[test]
    fn the_system_lists_at_most_its_limit_of_what_went_past_its_lines_and_says_how_to_see_the_rest() {
        let line = web::works::Line {
            value: 25_000,
            samples: 19,
            scope: web::works::Scope::Cell,
        };
        let time = Against {
            value: 100_000,
            line,
            past: true,
        };
        let past = |n: u64| Past::Round {
            work: n,
            item: n,
            cell: "I1".to_string(),
            run: 1,
            round: 1,
            ended: 0,
            judged: web::works::Judged {
                cost: None,
                time: Some(time),
            },
        };
        let system = System {
            now: 0,
            from: Some(0),
            spent: Spent::default(),
            pinged: Spent::default(),
            weeks: Vec::new(),
            by_project: Vec::new(),
            by_cell: Vec::new(),
            by_model: Vec::new(),
            by_level: Vec::new(),
            by_work: Vec::new(),
            merged: Vec::new(),
            cancelled: Vec::new(),
            added: Vec::new(),
            sent_back: Vec::new(),
            failed: Vec::new(),
            past: (1..=12).map(past).collect(),
            under_way: Vec::new(),
            tests: Vec::new(),
            left_behind: Vec::new(),
            short_of_time: Vec::new(),
            stopping: None,
            red_main: Vec::new(),
            nightly_unknown: Vec::new(),
            unreadable_main: Vec::new(),
            outside_main: Vec::new(),
            load: Default::default(),
            waited: WaitedFor::default(),
            whole: Whole {
                counts: Counts {
                    past: 12,
                    ..Counts::default()
                },
                ..Whole::default()
            },
        };
        let said = system_said(&system, &[], 7, 10);
        let lines: Vec<&str> = said.lines().collect();
        assert_eq!(lines.len(), 14, "{said}");
        assert_eq!(lines[1], "Past the lines of their history, the latest first:");
        assert_eq!(
            lines[2],
            "  W1 of #1, round 1 of run 1 of I1, ended 1970-01-01 00:00 UTC: took 1m 40s, past the line of 25s that 19 \
             rounds of its cell give"
        );
        assert_eq!(lines[12], "  And 2 more: wf-agents system --days 7 --limit 12");
        assert_eq!(lines[13], "Nothing is under way.");
    }

    // A project whose main's head the engine could not read is said with since when and why, in the report as on the
    // page; one whose head is read is said nothing of.
    #[test]
    fn a_head_of_main_the_engine_could_not_read_is_said_with_since_when_and_why() {
        let system = |unreadable_main: Vec<web::system::UnreadableMain>| System {
            now: 0,
            from: Some(0),
            spent: Spent::default(),
            pinged: Spent::default(),
            weeks: Vec::new(),
            by_project: Vec::new(),
            by_cell: Vec::new(),
            by_model: Vec::new(),
            by_level: Vec::new(),
            by_work: Vec::new(),
            merged: Vec::new(),
            cancelled: Vec::new(),
            added: Vec::new(),
            sent_back: Vec::new(),
            failed: Vec::new(),
            past: Vec::new(),
            under_way: Vec::new(),
            tests: Vec::new(),
            left_behind: Vec::new(),
            short_of_time: Vec::new(),
            stopping: None,
            red_main: Vec::new(),
            nightly_unknown: Vec::new(),
            unreadable_main,
            outside_main: Vec::new(),
            load: Default::default(),
            waited: WaitedFor::default(),
            whole: Default::default(),
        };
        let unread = web::system::UnreadableMain {
            project: "Firn-wf".to_string(),
            since: 3_600_000,
            why: "GitHub answered 502".to_string(),
        };
        let said = system_said(&system(vec![unread]), &[], 7, 10);
        assert!(
            said.contains(
                "The head of the main branch of Firn-wf could not be read since 1970-01-01 01:00 UTC: GitHub answered 502\n"
            ),
            "{said}"
        );
        let said = system_said(&system(Vec::new()), &[], 7, 10);
        assert!(!said.contains("could not be read"), "{said}");
    }

    // The commits of a project's main that did not come in through the flow and the merges main does not hold are said
    // as the page says them, each list at most the limit with how many more there are and how to see them, so that a
    // long history is a short report; a project the engine cannot say them of is said with why and no count. Fails where
    // a list is not cut at the limit, or a project that cannot say is read as having none.
    #[test]
    fn the_commits_outside_the_flow_are_said_bounded_and_a_project_that_cannot_say_is_said_why() {
        use web::outside::{NotByCommit, OutsideCommit, OutsideMain, UnreachableMerge, Untold};
        let system = |outside_main: Vec<OutsideMain>| System {
            now: 0,
            from: Some(0),
            spent: Spent::default(),
            pinged: Spent::default(),
            weeks: Vec::new(),
            by_project: Vec::new(),
            by_cell: Vec::new(),
            by_model: Vec::new(),
            by_level: Vec::new(),
            by_work: Vec::new(),
            merged: Vec::new(),
            cancelled: Vec::new(),
            added: Vec::new(),
            sent_back: Vec::new(),
            failed: Vec::new(),
            past: Vec::new(),
            under_way: Vec::new(),
            tests: Vec::new(),
            left_behind: Vec::new(),
            short_of_time: Vec::new(),
            stopping: None,
            red_main: Vec::new(),
            nightly_unknown: Vec::new(),
            unreadable_main: Vec::new(),
            outside_main,
            load: Default::default(),
            waited: WaitedFor::default(),
            whole: Default::default(),
        };
        let commit = |n: u64| OutsideCommit {
            sha: format!("{n}{}", "0".repeat(39)),
            time: n * 60_000,
            author: "Ada".to_string(),
            subject: format!("Fix {n}"),
            pulls: if n == 1 { vec![4] } else { Vec::new() },
        };
        let not_by = |n: u64| NotByCommit {
            sha: format!("{n}{}", "1".repeat(39)),
            time: n * 60_000,
            author: "Ada <ada@example.org>".to_string(),
            committer: "GitHub <noreply@github.com>".to_string(),
            subject: format!("Merge {n}"),
        };
        let merge = |n: u64| UnreachableMerge {
            work: n,
            item: n + 100,
            at: n * 60_000,
            pull: 500 + n,
            by: By::Outside,
            why: Some("in a session".to_string()),
        };
        let main = OutsideMain {
            project: "Firn-wf".to_string(),
            cannot: None,
            since: Some(60_000),
            untold: (3..=5)
                .map(|n| Untold {
                    work: n,
                    item: n + 100,
                    at: 60_000,
                })
                .collect(),
            commits: (1..=5).rev().map(commit).collect(),
            unreachable: (1..=3).rev().map(merge).collect(),
            not_by: (1..=3).rev().map(not_by).collect(),
        };
        let said = system_said(&system(vec![main]), &[], 7, 2);
        let lines: Vec<&str> = said.lines().collect();
        let at = lines
            .iter()
            .position(|l| l.starts_with("The main branch of Firn-wf"))
            .expect("the project is said");
        assert_eq!(
            lines[at],
            "The main branch of Firn-wf, counted from 1970-01-01 00:01 UTC: 5 commits did not come in through the flow, 3 \
             merges are recorded that main does not hold, and 3 commits are not by the installation's identity."
        );
        assert_eq!(
            lines[at + 1],
            "  W3 of #103 merged 1970-01-01 00:01 UTC with no pull request kept: no commit of main is counted before it."
        );
        assert!(lines[at + 2].starts_with("  W4 of #104 merged "), "{said}");
        assert_eq!(lines[at + 3], "  And 1 more: wf-agents system --days 7 --limit 3");
        assert_eq!(
            lines[at + 4],
            "  500000000 1970-01-01 00:05 UTC Ada: Fix 5 (no pull request)"
        );
        assert!(lines[at + 5].starts_with("  400000000 "), "{said}");
        assert_eq!(lines[at + 6], "  And 3 more: wf-agents system --days 7 --limit 5");
        assert_eq!(
            lines[at + 7],
            "  W3 of #103, ended as merged outside the engine 1970-01-01 00:03 UTC: pull request 503 is the pull request \
             of no commit of main (in a session)"
        );
        assert!(lines[at + 8].starts_with("  W2 of #102, "), "{said}");
        assert_eq!(lines[at + 9], "  And 1 more: wf-agents system --days 7 --limit 3");
        assert_eq!(
            lines[at + 10],
            "  311111111 came into main 1970-01-01 00:03 UTC, by Ada <ada@example.org>, committed by GitHub <noreply@github.com>: Merge 3"
        );
        assert!(lines[at + 11].starts_with("  211111111 "), "{said}");
        assert_eq!(lines[at + 12], "  And 1 more: wf-agents system --days 7 --limit 3");
        // One that cannot be said is said with why, and no count.
        let unread = OutsideMain {
            project: "Firn-wf".to_string(),
            cannot: Some(Cannot::Unreadable {
                since: 3_600_000,
                why: "git failed".to_string(),
            }),
            since: None,
            untold: Vec::new(),
            commits: Vec::new(),
            unreachable: Vec::new(),
            not_by: Vec::new(),
        };
        let said = system_said(&system(vec![unread]), &[], 7, 2);
        assert!(
            said.contains(
                "The commits of the main branch of Firn-wf could not be read since 1970-01-01 01:00 UTC: git failed\n"
            ),
            "{said}"
        );
        assert!(!said.contains("did not come in through the flow"), "{said}");
        let without = OutsideMain {
            cannot: Some(Cannot::Without),
            ..OutsideMain {
                project: "Local".to_string(),
                cannot: None,
                since: None,
                untold: Vec::new(),
                commits: Vec::new(),
                unreachable: Vec::new(),
                not_by: Vec::new(),
            }
        };
        let said = system_said(&system(vec![without]), &[], 7, 2);
        assert!(
            said.contains("Local has no pull requests: the engine cannot say"),
            "{said}"
        );
    }

    // What a project's merged checks say of time is bounded as every list of the report is: the machines and the latest
    // merges each at most the limit, with how many more there are and how to see them; a machine with too few checks is
    // said so, and a latest that is past its line is said as past it.
    #[test]
    fn the_times_of_a_projects_merged_checks_are_said_bounded_with_how_many_more_there_are() {
        use web::system::{JobTime, LatestTime, MachineTime, MergeTimes, TestTimes};
        let machine = |name: &str, checks: usize, standing: LatestStanding| MachineTime {
            machine: name.to_string(),
            checks,
            standing,
        };
        let latest = |slower: bool| LatestTime {
            work: 22,
            sum: 1_100_000,
            median: 600_000,
            line: 1_020_000,
            tests: 2_771,
            slower,
        };
        let tests = TestTimes {
            project: Some("wf-agents".to_string()),
            checks: 40,
            machines: vec![
                machine("14900k", 38, LatestStanding::Judged(latest(true))),
                machine("ci-a", 30, LatestStanding::Judged(latest(false))),
                machine("ci-b", 2, LatestStanding::TooFew),
                machine("ci-c", 1, LatestStanding::TooFew),
            ],
            merges: (1..=8)
                .map(|n| MergeTimes {
                    work: n,
                    jobs: vec![JobTime {
                        name: "lint".to_string(),
                        millis: 7_000,
                    }],
                    tests_millis: 100_000 + n * 10,
                    added: 2,
                    added_millis: 300,
                })
                .collect(),
        };
        let said = tests_said(&tests, 7, 3);
        assert_eq!(said.len(), 10, "{said:#?}");
        assert_eq!(
            said[0],
            "Times of the tests and jobs of wf-agents, from its 40 merged checks:"
        );
        assert_eq!(
            said[1],
            "  Machine 14900k: 38 merged checks; in the latest, W22's, the 2771 tests it shares with the ones before it \
             took 1100.0 s against a median of 600.0 s in those, past the line of 1020.0 s."
        );
        assert!(
            said[2].ends_with("in those, under the line of 1020.0 s."),
            "{}",
            said[2]
        );
        assert_eq!(
            said[3],
            "  Machine ci-b: 2 merged checks, too few to judge how long its tests took."
        );
        assert_eq!(said[4], "  And 1 more: wf-agents system --days 7 --limit 4");
        assert_eq!(
            said[6],
            "    W6: jobs lint 7.0 s; the tests 100.1 s; 2 tests added, 300 ms"
        );
        assert_eq!(
            said[8],
            "    W8: jobs lint 7.0 s; the tests 100.1 s; 2 tests added, 300 ms"
        );
        assert_eq!(said[9], "  And 5 more: wf-agents system --days 7 --limit 8");
        let none = TestTimes {
            machines: Vec::new(),
            merges: Vec::new(),
            ..tests
        };
        let said = tests_said(&none, 7, 3);
        assert_eq!(said.len(), 3, "{said:#?}");
        assert_eq!(said[1], "  No machine is known of the tests of these merged checks.");
    }

    // A machine whose merged checks are enough but whose latest shares no test with the ones before it is said so, and not
    // as having too few checks, which is false of it. Fails where it is said to have too few.
    #[test]
    fn a_machine_whose_latest_check_shares_no_test_with_the_ones_before_it_is_not_said_to_have_too_few() {
        use web::system::{MachineTime, TestTimes};
        let tests = TestTimes {
            project: Some("wf-agents".to_string()),
            checks: 26,
            machines: vec![MachineTime {
                machine: "ci-d".to_string(),
                checks: 25,
                standing: LatestStanding::Unshared,
            }],
            merges: Vec::new(),
        };
        let said = tests_said(&tests, 7, 3);
        assert_eq!(
            said[1],
            "  Machine ci-d: 25 merged checks; its latest has no test that is in every one of the ones before it, so nothing was compared."
        );
        assert!(!said.iter().any(|line| line.contains("too few")), "{said:#?}");
    }

    // A round under way is said with what its calls have come to so far, each against the line of its history and
    // whether it is past it, and one whose carrier has said nothing yet is said as before. Fails where a figure is
    // left out, joined to another round's, or its line or its being past it is misread. Microseconds.
    #[test]
    fn a_round_under_way_is_said_with_what_its_calls_have_come_to_against_their_lines() {
        let round = |work: u64| UnderWay::Round {
            work,
            item: work + 10,
            cell: "I1".to_string(),
            run: 2,
            round: 1,
            began: 0,
            time: None,
            rest: None,
        };
        let system = System {
            now: 600_000,
            from: Some(0),
            spent: Spent::default(),
            pinged: Spent::default(),
            weeks: Vec::new(),
            by_project: Vec::new(),
            by_cell: Vec::new(),
            by_model: Vec::new(),
            by_level: Vec::new(),
            by_work: Vec::new(),
            merged: Vec::new(),
            cancelled: Vec::new(),
            added: Vec::new(),
            sent_back: Vec::new(),
            failed: Vec::new(),
            past: Vec::new(),
            under_way: vec![round(3), round(4)],
            tests: Vec::new(),
            left_behind: Vec::new(),
            short_of_time: Vec::new(),
            stopping: None,
            red_main: Vec::new(),
            nightly_unknown: Vec::new(),
            unreadable_main: Vec::new(),
            outside_main: Vec::new(),
            load: Default::default(),
            waited: WaitedFor::default(),
            whole: Default::default(),
        };
        let going = [Going {
            work: 3,
            run: 2,
            round: 1,
            context: Some(12_000),
            cost: Some(Figure {
                value: 250_000,
                line: None,
                past: false,
            }),
            reported: Some(web::system::Reported {
                message: "Reconnecting... 1/5 (Selected model is at capacity.)".to_string(),
                since: 1_700_000_000_000,
            }),
        }];
        let said = system_said(&system, &going, 7, 10);
        let lines: Vec<&str> = said.lines().filter(|l| l.starts_with("  W")).collect();
        assert_eq!(lines.len(), 2, "{said}");
        assert!(
            lines[0].ends_with(&format!(
                "; its context is 12000 tokens, its calls cost $0.25, no line yet, its program has reported \
                 \"Reconnecting... 1/5 (Selected model is at capacity.)\" since {}",
                crate::talk::said::utc(1_700_000_000_000)
            )),
            "{}",
            lines[0]
        );
        assert!(
            !lines[1].contains("context"),
            "a round its carrier has said nothing of has no figures: {}",
            lines[1]
        );
    }

    // A stop says each round under way it waits for, or would cut off, with how long it has taken and how much longer
    // it is expected to take, and when the engine is expected to end, the latest of them; the system view says the
    // stop that stands and each round's rest. Fails where a round is left out, its rest misread, or the end not the
    // latest. Microseconds.
    #[test]
    fn a_stop_says_the_rounds_it_waits_for_or_would_cut_off_with_how_long_each_has_to_go() {
        let round = |work: u64, began: u64, rest| UnderWay::Round {
            work,
            item: work + 10,
            cell: "I1".to_string(),
            run: 2,
            round: 1,
            began,
            time: None,
            rest,
        };
        let mut system = System {
            now: 600_000,
            from: Some(0),
            spent: Spent::default(),
            pinged: Spent::default(),
            weeks: Vec::new(),
            by_project: Vec::new(),
            by_cell: Vec::new(),
            by_model: Vec::new(),
            by_level: Vec::new(),
            by_work: Vec::new(),
            merged: Vec::new(),
            cancelled: Vec::new(),
            added: Vec::new(),
            sent_back: Vec::new(),
            failed: Vec::new(),
            past: Vec::new(),
            under_way: vec![
                round(1, 0, Some(Rest::Expected { ms: 120_000 })),
                round(2, 540_000, Some(Rest::Expected { ms: 300_000 })),
            ],
            tests: Vec::new(),
            left_behind: Vec::new(),
            short_of_time: Vec::new(),
            stopping: None,
            red_main: Vec::new(),
            nightly_unknown: Vec::new(),
            unreadable_main: Vec::new(),
            outside_main: Vec::new(),
            load: Default::default(),
            waited: WaitedFor::default(),
            whole: Default::default(),
        };
        let listed =
            "  W1 of #11 at I1: 10m 00s so far, about 2m 00s more\n  W2 of #12 at I1: 1m 00s so far, about 5m 00s more";
        assert_eq!(
            stop_said(&system, Stopped::NotYet),
            format!(
                "Nothing is stopped: `wf-agents stop --now --yes` stops the engine at once and cuts off these 2 rounds, \
                 which `wf-agents stop` waits for:\n{listed}"
            )
        );
        assert_eq!(
            stop_said(&system, Stopped::Once),
            format!(
                "The engine will drain the merge queue and finish these 2 rounds, expected in about \
                 5m 00s:\n{listed}"
            )
        );
        system.under_way[0] = round(1, 0, Some(Rest::Longer {}));
        assert!(
            stop_said(&system, Stopped::Once).starts_with(
                "The engine will drain the merge queue and finish these 2 rounds, once a round \
                 that has taken longer than any before has ended:\n  W1 of #11 at I1: 10m 00s so far, longer than any \
                 round of its history\n"
            ),
            "{}",
            stop_said(&system, Stopped::Once)
        );
        system.stopping = Some(web::system::Stop {
            since: 0,
            at_once: false,
            rest: Rest::Longer {},
        });
        let said = system_said(&system, &[], 7, 10);
        assert!(
            said.contains(
                "The engine was asked 1970-01-01 00:00 UTC to stop after draining the merge queue. \
                 The current rounds are to end once a round that has taken longer than any before has ended.\nUnder way"
            ),
            "{said}"
        );
        assert!(
            said.contains(
                "Under way, the oldest first:\n  W1 of #11, round 1 of run 2 of I1, since 1970-01-01 00:00 UTC: 10m 00s \
                 so far, no line yet, too few rounds of its cell having ended; longer than any round of its history\n  \
                 W2 of #12, round 1 of run 2 of I1, since 1970-01-01 00:09 UTC: 1m 00s so far, no line yet, too few \
                 rounds of its cell having ended; about 5m 00s more"
            ),
            "{said}"
        );
    }

    #[test]
    fn a_call_past_its_line_by_the_size_of_its_result_is_said_with_its_bytes_beside_its_time() {
        let line = |value| web::works::Line {
            value,
            samples: 2,
            scope: web::works::Scope::Tool,
        };
        let against = |value, line_at, past| Against {
            value,
            line: line(line_at),
            past,
        };
        let call = |time, size| Past::Call {
            work: 7,
            item: 3,
            cell: "I1".to_string(),
            run: 2,
            call: 9,
            tool: "run_tests".to_string(),
            done: 0,
            time,
            size,
        };
        let system = System {
            now: 0,
            from: Some(0),
            spent: Spent::default(),
            pinged: Spent::default(),
            weeks: Vec::new(),
            by_project: Vec::new(),
            by_cell: Vec::new(),
            by_model: Vec::new(),
            by_level: Vec::new(),
            by_work: Vec::new(),
            merged: Vec::new(),
            cancelled: Vec::new(),
            added: Vec::new(),
            sent_back: Vec::new(),
            failed: Vec::new(),
            past: vec![
                call(Some(against(2_000, 2_000, false)), Some(against(60_000, 12_500, true))),
                call(
                    Some(against(100_000, 25_000, true)),
                    Some(against(60_000, 12_500, true)),
                ),
            ],
            under_way: Vec::new(),
            tests: Vec::new(),
            left_behind: Vec::new(),
            short_of_time: Vec::new(),
            stopping: None,
            red_main: Vec::new(),
            nightly_unknown: Vec::new(),
            unreadable_main: Vec::new(),
            outside_main: Vec::new(),
            load: Default::default(),
            waited: WaitedFor::default(),
            whole: Default::default(),
        };
        let said = system_said(&system, &[], 7, 10);
        let lines: Vec<&str> = said.lines().collect();
        let head = "  W7 of #3, call 9 of the tool run_tests by run 2 of I1, done 1970-01-01 00:00 UTC: ";
        let size = "returned 60000 bytes, past the line of 12500 bytes that 2 calls of its tool give";
        assert_eq!(lines[2], format!("{head}{size}"), "{said}");
        assert_eq!(
            lines[3],
            format!("{head}took 1m 40s, past the line of 25s that 2 calls of its tool give; {size}"),
            "{said}"
        );
    }

    // `system` lists spend by a key cut to the limit, with how many more there are and how to see them.
    #[test]
    fn a_list_of_spend_says_how_many_the_limit_left_out() {
        use web::system::usage::{Stats, UsageRow};

        let usage = Usage {
            by: vec!["account".to_string()],
            total: Stats::default(),
            rows: vec![UsageRow {
                key: vec![Some("work".to_string())],
                stats: Stats {
                    usd_micros: 1_500_000,
                    ..Stats::default()
                },
            }],
            left_out: 2,
            empty_rounds: 0,
        };
        let said = list_said(&usage, 7, "account", 1);
        for part in [
            "\nBy account:\n",
            "work: 0 rounds, pings and forks, $1.50",
            "And 2 more: wf-agents system usage --days 7 --by account --limit 3",
        ] {
            assert!(said.contains(part), "{part:?} is not in:\n{said}");
        }
    }

    // `system` asks for the spend by model and by account, each cut to the limit, and lists both.
    #[tokio::test]
    async fn system_lists_spend_by_model_and_by_account() {
        use std::io::{Read, Write};

        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).expect("a port is free");
        let address = listener.local_addr().expect("the port is known");
        let asked = std::thread::spawn(move || {
            let mut asked = Vec::new();
            for by in ["model", "account"] {
                let (mut stream, _) = listener.accept().expect("asked");
                let mut head = Vec::new();
                let mut byte = [0u8; 1];
                while !head.ends_with(b"\r\n\r\n") && matches!(stream.read(&mut byte), Ok(1)) {
                    head.push(byte[0]);
                }
                asked.push(String::from_utf8_lossy(&head).to_string());
                let body = format!(
                    "{{\"by\":[\"{by}\"],\"total\":{stats},\"rows\":[{{\"key\":[\"a {by}\"],{fields}}}],\
                     \"left_out\":0,\"empty_rounds\":0}}",
                    stats = serde_json::to_string(&web::system::usage::Stats::default()).expect("JSON"),
                    fields = serde_json::to_string(&web::system::usage::Stats::default())
                        .expect("JSON")
                        .trim_matches(['{', '}']),
                );
                let response = format!(
                    "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\
                     connection: close\r\n\r\n{body}",
                    body.len()
                );
                stream.write_all(response.as_bytes()).expect("answered");
            }
            asked
        });
        let said = lists(address, 7, 3).await.expect("listed");
        for part in [
            "By model:",
            "a model: 0 rounds, pings and forks",
            "By account:",
            "a account: 0 rounds, pings and forks",
        ] {
            assert!(said.contains(part), "{part:?} is not in:\n{said}");
        }
        let asked = asked.join().expect("the server ran");
        assert!(asked[0].contains("by=model&limit=3"), "{}", asked[0]);
        assert!(asked[1].contains("by=account&limit=3"), "{}", asked[1]);
    }

    // What an open did is said per project, with each item of another project it waits for told as outside the scope or
    // held, and no more than ten of them. Reference: the plan of #1805, its acceptance 6. Fails where a held item is
    // told to be opened, where the hold on the opened item is left out, or where the list is not cut.
    #[test]
    fn an_open_says_what_came_to_run_and_what_it_waits_for_elsewhere() {
        let awaited = |item: u64, hold: Option<u64>| Awaited {
            item,
            project: Some("q".into()),
            hold,
        };
        let opened = Opened {
            projects: vec![OpenedProject {
                project: Some("p".into()),
                running: 3,
                waiting: 1,
            }],
            awaited: vec![awaited(20, None), awaited(21, Some(30))],
            held: None,
        };
        assert_eq!(
            opened_said(&opened, Some(7)),
            "p: 3 more items run now, 1 of them waiting for items.\n\
             They wait for these items of other projects, which do not run:\n  \
             #20 (q): outside the running scope; `wf-agents open 20` runs it.\n  \
             #21 (q): on hold by the hold of #30; lift that hold first."
        );

        let held = Opened {
            projects: Vec::new(),
            awaited: (1..=12).map(|item| awaited(item, None)).collect(),
            held: Some(2),
        };
        let said = opened_said(&held, Some(7));
        assert!(
            said.starts_with("#7 is on hold by the hold of #2: it does not run until that hold is lifted.\n"),
            "{said}"
        );
        assert!(said.contains("\nNo item that did not run before runs now.\n"), "{said}");
        assert!(said.contains("#10 (q)") && !said.contains("#11 (q)"), "{said}");
        assert!(
            said.ends_with("and 2 more; `wf-agents layer <item>` lists what an item depends on and how each stands."),
            "{said}"
        );
    }
}
