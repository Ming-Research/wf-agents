//! How a work stands now, in words: what it waits for, what holds it up and what called. `list`, `show` and `wait`
//! say it alike.

use flow::agents::{capital, sentence};
use web::works::{
    Checked, Ends, Failure, Found, Halt, HeldTurn, ItemHold, Limit, Maker, Now, Outage, Pauser, Person, Summary, Until,
    Waited,
};

use super::said::{Fit, duration, numbers, utc, who};
use super::{clock, item_number, work_number};

/// What the work of the item numbered `item` does now, as a clause.
pub(super) fn now(now: &Now, item: u64, fit: Fit) -> String {
    now_clause(now, item, fit, Naming::InClause)
}

/// The current state in `show`, where the pause's maker and the waits in its summary have their own lines.
pub(super) fn now_for_show(s: &Summary, fit: Fit) -> String {
    let stands = stands_for_show(s, fit);
    match s.merges_first_until {
        Some(until) => format!("{stands}; merges first (until {} at latest)", utc(until)),
        None => stands,
    }
}

fn stands_for_show(s: &Summary, fit: Fit) -> String {
    let naming = if s.paused.is_some() {
        Naming::Elsewhere
    } else {
        Naming::InClause
    };
    match &s.now {
        Now::Waits { at, on } => {
            let reasons: Vec<String> = on
                .iter()
                .filter(|raw| !s.waits.iter().any(|wait| describes_wait(raw, at, &wait.ends)))
                .map(|raw| waited(raw, fit))
                .collect();
            waits_at(at, &reasons)
        }
        Now::OnHold { at, ran, hold, on } => {
            let reasons: Vec<String> = on
                .iter()
                .filter(|raw| !s.waits.iter().any(|wait| describes_wait(raw, at, &wait.ends)))
                .map(|raw| waited(raw, fit))
                .collect();
            on_hold(at, *ran, hold, s.item, &reasons, fit)
        }
        Now::Paused {
            at,
            by: Pauser::Engine,
            ran,
            hold,
            goes_despite_hold,
            ..
        } if s.paused.is_some() && s.waits.iter().any(|wait| matches!(wait.ends, Ends::Resume { .. })) => {
            format!(
                "{}paused at {at}{}",
                not_started(*ran),
                held_too(hold.as_deref(), *goes_despite_hold, s.item, fit)
            )
        }
        _ => now_clause(&s.now, s.item, fit, naming),
    }
}

/// What a pause says of its item's hold too, where the item is on one: lifting the pause alone does not let the work
/// go on, or, where the hold does not keep it (`goes_on`), that it does not. Empty where it is on none.
fn held_too(hold: Option<&ItemHold>, goes_on: bool, item: u64, fit: Fit) -> String {
    let Some(hold) = hold else {
        return String::new();
    };
    let with = match hold.from == item {
        true => String::new(),
        false => format!(" with {}", item_number(hold.from)),
    };
    let so = match goes_on {
        true => "The hold does not keep it: a check or merge of a work that has begun goes on once the pause is lifted",
        false => "It goes on once the hold is lifted too",
    };
    format!(
        ". Its item is also on hold{with}, held by {} since {}: {} {so}",
        who(hold.by.as_ref()),
        utc(hold.time),
        sentence(&fit.text(&hold.reason))
    )
}

/// A work held back by its item's hold, as a clause: that it is on hold, before all else, with the item the hold was put
/// on where it is not the work's own `item`; where it stands; who put the hold on and since when; why; and then what
/// else it waits for, `reasons`, each as a wait says it.
fn on_hold(at: &str, ran: bool, hold: &ItemHold, item: u64, reasons: &[String], fit: Fit) -> String {
    let with = match hold.from == item {
        true => String::new(),
        false => format!(" with {}", item_number(hold.from)),
    };
    let also = match reasons.is_empty() {
        true => String::new(),
        false => format!("; and waits for {}", reasons.join("; and for ")),
    };
    format!(
        "{}on hold{with} at {at}, held by {} since {}: {}{also}",
        not_started(ran),
        who(hold.by.as_ref()),
        utc(hold.time),
        fit.text(&hold.reason)
    )
}

/// Whether a summary wait already gives this reason and what ends it.
fn describes_wait(raw: &Waited, at: &str, ends: &Ends) -> bool {
    match (raw, ends) {
        (Waited::Answer { question }, Ends::Answer { question: named, .. }) => question == named,
        (Waited::Halt { halt, .. }, Ends::GoOn { halt: named }) => halt == named,
        (
            Waited::Exchange {
                sender,
                recipient,
                version,
                ..
            },
            Ends::ReleaseExchange {
                sender: from,
                recipient: to,
                version: at,
            },
        ) => (sender, recipient, version) == (from, to, at),
        (Waited::Limit { .. } | Waited::Calls { .. } | Waited::Left { .. }, Ends::LetGo { cell }) => cell == at,
        (Waited::New { block, by }, Ends::Write { block: written, .. }) => {
            block == written && by.as_slice() == [Maker::Owner]
        }
        _ => false,
    }
}

fn waits_at(at: &str, reasons: &[String]) -> String {
    if reasons.is_empty() {
        format!("waits at {at}")
    } else {
        format!("waits at {at} for {}", reasons.join("; and for "))
    }
}

/// Where a pause names who made it: in its own clause or elsewhere in the output.
#[derive(Clone, Copy)]
enum Naming {
    InClause,
    Elsewhere,
}

fn now_clause(now: &Now, item: u64, fit: Fit, naming: Naming) -> String {
    match now {
        Now::Fault { words } => format!("it cannot go on: {}", fit.text(words)),
        Now::Broken { words } => format!("its state cannot be worked out: {}", fit.text(words)),
        Now::Merged { .. } => "merged".to_string(),
        Now::Completed { .. } => "completed without changes".to_string(),
        Now::Cancelled { .. } => "cancelled".to_string(),
        Now::Round {
            cell,
            run,
            round,
            queued_for: Some(runner),
            ..
        } => format!("a round of {cell} is under way, queued for {runner}, round {round} of run {run}"),
        Now::Round { cell, run, round, .. } => format!("a round of {cell} is under way, round {round} of run {run}"),
        Now::Paused {
            at,
            by: Pauser::Owner,
            ran,
            why,
            actor,
            hold,
            goes_despite_hold,
        } => format!(
            "{}{}{}",
            not_started(*ran),
            owner_paused(at, actor.as_ref(), why.as_deref(), fit, naming),
            held_too(hold.as_deref(), *goes_despite_hold, item, fit)
        ),
        Now::Paused {
            at,
            by: Pauser::Engine,
            ran,
            why,
            hold,
            goes_despite_hold,
            ..
        } => {
            let by = if matches!(naming, Naming::InClause) {
                " by the engine"
            } else {
                ""
            };
            let reason = match (why, naming) {
                (Some(why), _) => format!(". {}", sentence(&fit.text(why))),
                (None, Naming::InClause) => ", which gave no reason".to_string(),
                (None, Naming::Elsewhere) => ". No reason was given".to_string(),
            };
            let held = held_too(hold.as_deref(), *goes_despite_hold, item, fit);
            format!("{}paused at {at}{by}{reason}{held}", not_started(*ran))
        }
        Now::OnHold { at, ran, hold, on } => {
            let reasons: Vec<String> = on.iter().map(|on| waited(on, fit)).collect();
            on_hold(at, *ran, hold, item, &reasons, fit)
        }
        Now::OutOfScope { at, ran } => format!("{}out of scope at {at}", not_started(*ran)),
        Now::Waits { at, on } => {
            let on: Vec<String> = on.iter().map(|on| waited(on, fit)).collect();
            waits_at(at, &on)
        }
        Now::Next { cell } => format!("about to go on at {cell}"),
        Now::Stalled { at, why, .. } => format!("stalled at {at}. {}", fit.text(why)),
    }
}

/// What begins the words of a pause of a work that has begun no round: that it has not started, as the page says it.
fn not_started(ran: bool) -> &'static str {
    if ran { "" } else { "not started, " }
}

/// The reason a pause was made for, where it gave one, as the end of a line that says the pause: `: ` and the reason,
/// as `fit` gives it.
pub(super) fn reason_clause(why: Option<&str>, fit: Fit) -> String {
    match why {
        Some(why) if !why.trim().is_empty() => format!(": {}", fit.text(why)),
        _ => String::new(),
    }
}

/// A person's pause, as a clause: where it is, who made it (unless the line says it, see `Naming`), and why where the
/// person said.
fn owner_paused(at: &str, actor: Option<&service::Actor>, why: Option<&str>, fit: Fit, naming: Naming) -> String {
    let by = match naming {
        Naming::InClause => format!(" by {}", who(actor)),
        Naming::Elsewhere => String::new(),
    };
    format!("paused at {at}{by}{}", reason_clause(why, fit))
}

/// The measurement that has a machine's turn, as what a wait behind it says: its work, and where it is known, the
/// measurement, the call that asked for it, when it took the turn and the `too_long` the project declares for it.
pub(super) fn held_turn(work: u64, turn: Option<&HeldTurn>) -> String {
    let work = work_number(work);
    let Some(turn) = turn else {
        return format!("work {work}");
    };
    let since = match turn.began {
        Some(began) => format!("on the machine since {}, ", utc(began)),
        None => String::new(),
    };
    format!(
        "work {work}'s measurement {} ({}, {since}too_long {})",
        turn.measure,
        turn.asking,
        duration(turn.too_long_ms)
    )
}

/// What a work waits for, as a clause.
fn waited(waited: &Waited, fit: Fit) -> String {
    match waited {
        Waited::Halt {
            halt,
            who: Some(who),
            what,
            ..
        } => format!("the {} to answer halt {halt}: {}", person(*who), called(what, fit)),
        Waited::Halt {
            halt,
            who: None,
            what,
            held: Some(held),
            ..
        } => format!(
            "halt {halt}, {}, held until {} ({} in a row): {}",
            called(what, fit),
            utc(held.until),
            held.failed,
            obstacle(held.obstacle),
        ),
        Waited::Halt {
            halt,
            who: None,
            what,
            machine: Some(machine),
            ..
        } => format!(
            "halt {halt}, {}, waiting since {} for its turn on the machine {}, where one measurement runs at a time, \
             {}",
            called(what, fit),
            utc(machine.since),
            machine.machine,
            match machine.behind {
                Some(work) => format!("behind {}", held_turn(work, machine.turn.as_ref())),
                None => "behind a run there the engine's turns do not hold".to_string(),
            },
        ),
        Waited::Halt {
            halt,
            who: None,
            what,
            at,
            queued_for,
            ..
        } => match (at, queued_for) {
            (Some(at), Some(runner)) => format!("halt {halt}, {}, queued for {runner} at {at}", called(what, fit)),
            (Some(at), None) => format!("halt {halt}, {}, running at {at}", called(what, fit)),
            (None, _) => format!("halt {halt}, {}", called(what, fit)),
        },
        Waited::Precondition { words, by, .. } => {
            let by: Vec<String> = by.iter().map(maker).collect();
            format!("{}: {}", by.join(" or "), fit.text(words))
        }
        Waited::Exchange {
            sender,
            recipient,
            version,
            runs,
        } => format!(
            "the owner or overseer to let {recipient} take input {version} from {sender} after {runs} consecutive deliveries"
        ),
        Waited::Limit { runs, by } => {
            let times = if *runs == 1 {
                "once".to_string()
            } else {
                format!("{runs} times in a row")
            };
            format!("the owner to let it go on, {by} having sent it back {times}")
        }
        Waited::Calls { runs } => format!(
            "the owner to let it go on, its last {runs} runs having each asked for calls and dealt with nothing"
        ),
        Waited::Left { runs, blocks } => format!(
            "the owner to let it go on, its last {runs} returns having each asked for no call and left {} undealt with at the same version",
            blocks.join(", ")
        ),
        Waited::Slot {} => "a free slot".to_string(),
        Waited::Answer { question } => format!("the owner to answer the question {question}"),
        Waited::Turn {
            holder, first: true, ..
        } => {
            let holder = work_number(*holder);
            format!("work {holder}, which merges first, to merge")
        }
        Waited::Turn { holder, lot, .. } => match lot.as_slice() {
            [] | [_] => {
                let holder = work_number(*holder);
                format!("the project's turn to check and merge, which work {holder} has")
            }
            lot => {
                let works: Vec<String> = lot.iter().map(|work| work_number(*work)).collect();
                let works = works.join(", ");
                format!("the project's turn to check and merge, which works {works} have together")
            }
        },
        Waited::Agents { outage: o } => match o.first {
            Some(first) => {
                let what = if o.service == web::works::Service::Host {
                    "act"
                } else {
                    "round"
                };
                let first = work_number(first);
                format!("{first}'s {what} to come back: it is well again, and that {what} goes first")
            }
            None => {
                let resets = match (o.resets, down_by_usage_limit(o)) {
                    (Some(at), true) => format!(", resetting at {}", utc(at)),
                    _ => String::new(),
                };
                // Another cause outside every work holds the rounds of every work, an account's own wait included.
                // default: a wait that is not an account's own, or whose cause is no usage limit, leaves the clause out.
                let own = if o.own && down_by_usage_limit(o) {
                    "; only the works pinned to it wait"
                } else {
                    ""
                };
                format!("the agents' rounds to begin again, as {}{resets}{own}", cause(o))
            }
        },
        Waited::UsageCeiling {
            account,
            ceiling,
            until,
            ..
        } => format!(
            "{account}'s {}% ceiling for {} to reset at {}",
            ceiling.percent,
            ceiling.window,
            utc(*until)
        ),
        Waited::ProviderLimit {
            account,
            until,
            windows,
            ..
        } => {
            // default: windows the engine has not read leave the clause without them.
            let windows = if windows.is_empty() {
                String::new()
            } else {
                format!(" ({})", windows.join(", "))
            };
            match until {
                Some(at) => format!("{account}'s provider limit{windows} to reset at {}", utc(*at)),
                None => format!("{account}'s provider to lift its usage limit{windows}"),
            }
        }
        Waited::Stopping { since } => format!(
            "the engine to start again, as it was asked to stop {} ago",
            duration(clock().saturating_sub(*since))
        ),
        Waited::Outside { source, cell, why } => {
            format!("the outside ({source}), before {cell} runs again: {}", fit.text(why))
        }
        Waited::Items { items } => format!("the items it depends on to end: {}", numbers(items)),
        Waited::New { block, by } => {
            let by: Vec<String> = by.iter().map(maker).collect();
            format!("{}: a new version of {block}", by.join(" or "))
        }
        Waited::First { block, by } => {
            let by: Vec<String> = by.iter().map(maker).collect();
            format!("{}: the first version of {block}", by.join(" or "))
        }
        Waited::Gathering {
            until,
            gathered,
            versions,
            data,
        } => format!(
            "the engine to run it at {}, or once {versions} versions of {} are new ({gathered} now)",
            utc(*until),
            data.join(", ")
        ),
    }
}

/// What a wait every work shares has as its cause, as the latest check of the outside found it or else as the round
/// that met it did, as a clause.
fn cause(outage: &Outage) -> String {
    let failure = match &outage.checked {
        Some(Checked {
            found: Found::Down { failure, .. },
            ..
        }) if outage.holds => Some(*failure),
        _ => None,
    };
    match outage.down().0 {
        Failure::UsageLimit => format!("{} was reached", usage_limit(outage)),
        Failure::CannotRun => format!("the agents' command line cannot run{}", met_under(outage)),
        Failure::Offline => "the network cannot be reached".to_string(),
        Failure::Unavailable => "the agents' service is down, overloaded or not answering".to_string(),
        _ if failure.is_some() => "the engine's check of the outside failed".to_string(),
        _ => "a round failed for a cause every work shares".to_string(),
    }
}

/// The account a command line that cannot run was met under, where the wait says it, in parentheses after a space.
fn met_under(outage: &Outage) -> String {
    // default: a wait that names no account leaves the clause out.
    (outage.down_account()).map_or_else(String::new, |account| format!(" (met under account {account})"))
}

/// Whose usage limit it is, and in which windows the service refuses calls where the engine has read them, as a noun
/// phrase: of the account the cause was found under, where the wait says it.
fn usage_limit(outage: &Outage) -> String {
    match outage.down_account() {
        Some(account) => {
            // default: windows the engine has not read leave the phrase without them.
            let windows = if outage.windows.is_empty() {
                String::new()
            } else {
                format!(" ({})", outage.windows.join(", "))
            };
            format!("the usage limit of account {account}{windows}")
        }
        None => "the account's usage limit".to_string(),
    }
}

/// Whether what holds the rounds, as the latest check found it where it found it down and else as the round met it, is
/// a usage limit.
fn down_by_usage_limit(outage: &Outage) -> bool {
    outage.down().0 == Failure::UsageLimit
}

/// A wait every work shares, in sentences: what is down and since when; what the engine does next, moving to another
/// account included where the owner lets it; what the latest check of the outside found, where it found it down; and the
/// round that met it, with what it said.
fn outage(outage: &Outage) -> String {
    let what = capital(&cause(outage));
    let resets = match (outage.resets, down_by_usage_limit(outage)) {
        (Some(at), true) => format!(" It resets at {}.", utc(at)),
        _ => String::new(),
    };
    let until = match (outage.until, outage.first) {
        // A check that finds the account well ends its usage limit for every work; any other cause lets one round go
        // first.
        (Until::Checked { at }, _) if outage.failure == Failure::UsageLimit => format!(
            "The engine checks the outside itself at {}, touching no work's session, and every work goes on once it \
             is well.",
            utc(at)
        ),
        (Until::Checked { at }, _) => format!(
            "The engine checks the outside itself at {}, touching no work's session, and one round goes first once it \
             is well.",
            utc(at)
        ),
        (Until::Well { at }, Some(first)) => format!(
            "The engine's check at {} found it well: {first}'s round goes first, and every work goes on once it comes \
             back.",
            utc(at),
            first = work_number(first)
        ),
        (Until::Well { at }, None) => format!(
            "The engine's check at {} found it well, and one round goes first.",
            utc(at)
        ),
        (Until::Looked { .. }, Some(first)) => {
            let first = work_number(first);
            format!("A look reached the host: {first}'s act goes first, and every act goes on once it comes back.")
        }
        (Until::Looked { at }, None) => format!(
            "The host is looked at from {} every half minute, and one act goes first once it is reached.",
            utc(at)
        ),
    };
    // Where the owner lets the engine move at a usage limit and another account may yet be moved to, the wait ends
    // by that as well as by the limit's reset.
    let moves = if outage.may_move && outage.holds {
        " The engine also checks the other accounts and moves every work to the first one it finds well."
    } else {
        ""
    };
    let checked = match &outage.checked {
        Some(
            checked @ Checked {
                found: Found::Down { why, .. },
                ..
            },
        ) if outage.holds => format!(
            " The check at {}, the {} in the wait, found it down. {}",
            utc(checked.at),
            ordinal(checked.taken),
            sentence(why)
        ),
        _ => String::new(),
    };
    format!(
        "{what} since {}.{resets} {until}{moves}{checked} Round {} of run {} of {} met it. {}",
        utc(outage.since),
        outage.round,
        outage.run,
        work_number(outage.work),
        sentence(&outage.why)
    )
}

/// The wait every work shares, as one line, for `list` and `wait` alike. While it holds rounds, it says that none begins
/// (for how long, where that is known), what is down and what the owner does about it (`mend`, where there is one).
/// Once the engine's check found the outside well and it holds nothing, it says in the past what was down and that it
/// was found well, and gives nothing to mend.
pub(super) fn shared_wait(o: &Outage, held: Option<&str>, mend: Option<&str>) -> String {
    if !o.holds {
        return outage_over(o);
    }
    // default: a wait not held for a time leaves the clause out.
    let held = held.map_or_else(String::new, |held| format!(", for {held}"));
    // default: a wait with nothing said to mend it leaves the clause out.
    let mend = mend.map_or_else(String::new, |mend| format!(" {}", sentence(mend)));
    format!("No agent's round of any work begins{held}. {}{mend}", outage(o))
}

/// A wait every work shares that holds nothing any more, in the past: what was down, since when, that the engine's
/// check found it well where it did, and the round that met it, with what it said.
fn outage_over(outage: &Outage) -> String {
    let what = capital(&match outage.failure {
        Failure::UsageLimit => format!("{} was reached", usage_limit(outage)),
        Failure::CannotRun => format!("the agents' command line could not run{}", met_under(outage)),
        Failure::Offline => "the network could not be reached".to_string(),
        Failure::Unavailable => "the agents' service was down, overloaded or not answering".to_string(),
        _ => "a round failed for a cause every work shares".to_string(),
    });
    let well = match outage.until {
        Until::Well { at } => format!(" The engine's check at {} found it well.", utc(at)),
        Until::Checked { .. } | Until::Looked { .. } => String::new(),
    };
    format!(
        "{what} from {}.{well} Round {} of run {} of {} met it. {}",
        utc(outage.since),
        outage.round,
        outage.run,
        work_number(outage.work),
        sentence(&outage.why)
    )
}

/// A count as a place in order: 1st, 2nd, 3rd, 4th, 11th, 21st.
fn ordinal(n: u32) -> String {
    let end = match (n % 10, n % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{n}{end}")
}

/// What kept the host from carrying a call out for now, as a clause.
fn obstacle(obstacle: web::works::Obstacle) -> &'static str {
    match obstacle {
        web::works::Obstacle::Limit => "GitHub's limit on its requests",
        web::works::Obstacle::Fault => "GitHub failed",
        web::works::Obstacle::NoRunner => "no machine took the run",
        web::works::Obstacle::Network => "the network failed",
    }
}

/// What a call is, as a clause.
fn called(call: &Halt, fit: Fit) -> String {
    match call {
        Halt::Tool { name, input } => match fit {
            Fit::Excerpt(work) => format!("the tool {name} (its input is in `wf-agents show {work}`)"),
            Fit::Whole | Fit::Within(_) => format!("the tool {name} on {}", fit.quoted(input)),
        },
        Halt::Question { question, .. } => fit.quoted(question),
        Halt::AtLimit {
            limit: Limit::Returns { sent_back },
        } => format!("its run reached its limit, {sent_back} returns having been sent back"),
        Halt::AtLimit {
            limit: Limit::Calls { made },
        } => format!("its run reached its limit, {made} calls having been made"),
        Halt::Wait {
            until,
            failed,
            obstacle: None,
        } => format!(
            "the engine's wait until {}, before the round that failed in passing ({failed} in a row) is tried again",
            utc(*until)
        ),
        Halt::Wait {
            until,
            failed,
            obstacle: Some(why),
        } => format!(
            "the engine's wait until {}, before the round the host kept from running is tried again: {} ({failed} in a row)",
            utc(*until),
            obstacle(*why)
        ),
    }
}

/// Who can make a precondition hold, as a noun.
fn maker(maker: &Maker) -> String {
    match maker {
        Maker::Owner => "the owner".to_string(),
        Maker::Outside { source } => format!("the outside ({source})"),
        Maker::Cell { cell } => format!("cell {cell}"),
    }
}

fn person(person: Person) -> &'static str {
    match person {
        Person::Owner => "owner",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::talk::fixtures::{item, long_text};

    #[test]
    fn the_command_line_names_completion_without_changes() {
        assert_eq!(
            now(&Now::Completed { time: None }, 3, Fit::Whole),
            "completed without changes",
        );
    }

    // The person's pause is said with who made it and its reason, and the engine's keeps its words. Fails where a
    // person's pause is said without who made it.
    #[test]
    fn the_owners_pause_is_said_with_who_made_it_and_its_reason() {
        let paused = |by, actor: Option<service::Actor>, why: Option<&str>| {
            now(
                &Now::Paused {
                    at: "plan".to_string(),
                    by,
                    ran: true,
                    why: why.map(str::to_string),
                    actor,
                    hold: None,
                    goes_despite_hold: false,
                },
                3,
                Fit::Excerpt(7),
            )
        };
        let owner = Pauser::Owner;
        let me = || Some(service::Actor::Owner);
        assert_eq!(paused(owner, me(), None), "paused at plan by the owner");
        assert_eq!(
            paused(owner, me(), Some("After the base.")),
            "paused at plan by the owner: After the base."
        );
        assert_eq!(
            paused(Pauser::Engine, None, Some("A round failed")),
            "paused at plan by the engine. A round failed."
        );
        // A pause of an item that is on hold too says the hold, and where the work stands, which is the next cell.
        let held = now(
            &Now::Paused {
                at: "check".to_string(),
                by: owner,
                ran: true,
                why: None,
                actor: me(),
                hold: Some(Box::new(web::works::ItemHold {
                    from: 2,
                    reason: "Wait for the base.".to_string(),
                    by: me(),
                    time: 0,
                })),
                goes_despite_hold: false,
            },
            3,
            Fit::Excerpt(7),
        );
        assert!(
            held.starts_with(
                "paused at check by the owner. Its item is also on hold with #2, held by the owner since "
            ),
            "{held}"
        );
        assert!(
            held.ends_with("Wait for the base. It goes on once the hold is lifted too"),
            "{held}"
        );
        // Before a check or merge of a work that has begun, the hold does not keep it, which the pause says.
        let passed = now(
            &Now::Paused {
                at: "merge".to_string(),
                by: owner,
                ran: true,
                why: None,
                actor: me(),
                hold: Some(Box::new(web::works::ItemHold {
                    from: 2,
                    reason: "Wait for the base.".to_string(),
                    by: me(),
                    time: 0,
                })),
                goes_despite_hold: true,
            },
            3,
            Fit::Excerpt(7),
        );
        assert!(
            passed.ends_with(
                "Wait for the base. The hold does not keep it: a check or merge of a work that has begun goes on once \
                 the pause is lifted"
            ),
            "{passed}"
        );
        // A reason cut to its first line says so, and where the whole is, wherever the pause is said.
        assert_eq!(
            paused(owner, me(), Some("After the base.\nThen the page.")),
            "paused at plan by the owner: After the base. (cut; more in `wf-agents show 7`)"
        );
    }

    // A work its item's hold or the running scope stops says which, where it stands, and whether it has begun. A hold is
    // said first, with the item it was put on where that is not the work's own, who put it on, since when and why, and
    // then what else the work waits for. Fails where the two are said alike, a work that has not begun is said as one
    // that has, a hold of another item is said as the item's own, or what else it waits for is left out.
    #[test]
    fn a_hold_and_the_running_scope_say_where_the_work_stands_and_whether_it_began() {
        let at = || "plan".to_string();
        let fit = Fit::Excerpt(7);
        let hold = |from: u64| ItemHold {
            from,
            reason: "After the release.".to_string(),
            by: Some(service::Actor::Owner),
            time: 0,
        };
        let held = |ran: bool, from: u64, on: Vec<Waited>| Now::OnHold {
            at: at(),
            ran,
            hold: hold(from),
            on,
        };
        assert_eq!(
            now(&held(true, 3, Vec::new()), 3, fit),
            "on hold at plan, held by the owner since 1970-01-01 00:00 UTC: After the release."
        );
        assert_eq!(
            now(&held(false, 3, Vec::new()), 3, fit),
            "not started, on hold at plan, held by the owner since 1970-01-01 00:00 UTC: After the release."
        );
        assert_eq!(
            now(&held(true, 1, vec![Waited::Items { items: vec![5] }]), 3, fit),
            "on hold with #1 at plan, held by the owner since 1970-01-01 00:00 UTC: After the release.; and waits for \
             the items it depends on to end: #5"
        );
        assert_eq!(
            now(&Now::OutOfScope { at: at(), ran: true }, 3, fit),
            "out of scope at plan"
        );
        assert_eq!(
            now(&Now::OutOfScope { at: at(), ran: false }, 3, fit),
            "not started, out of scope at plan"
        );
    }

    // A person's pause says who made it in each form a person takes: the owner, a session by its name, the architect of
    // a project by the project's name, and a pause whose maker was not kept, which is never said as the owner's. Fails
    // where a form is said as another, or where the maker is left out.
    #[test]
    fn a_pause_names_the_person_who_made_it_in_each_form_a_person_takes() {
        let paused = |actor: Option<service::Actor>, ran: bool| {
            now(
                &Now::Paused {
                    at: "plan".to_string(),
                    by: Pauser::Owner,
                    ran,
                    why: None,
                    actor,
                    hold: None,
                    goes_despite_hold: false,
                },
                3,
                Fit::Excerpt(7),
            )
        };
        assert_eq!(
            paused(Some(service::Actor::Session("architect".to_string())), true),
            "paused at plan by the session architect"
        );
        let architect: service::Actor = serde_json::from_value(serde_json::json!({
            "Architect": { "project": "wf-agents", "work": 7, "run": 12, "call": 30 }
        }))
        .expect("the architect is an actor");
        assert_eq!(
            paused(Some(architect), true),
            "paused at plan by the architect of wf-agents"
        );
        assert_eq!(
            paused(Some(service::Actor::Owner), false),
            "not started, paused at plan by the owner"
        );
        assert_eq!(paused(None, true), "paused at plan by someone who was not kept");
        assert_eq!(
            paused(Some(service::Actor::Session("architect".to_string())), false),
            "not started, paused at plan by the session architect"
        );
        // A session's pause with its reason names the session before the reason, as the owner's pause does.
        assert_eq!(
            now(
                &Now::Paused {
                    at: "plan".to_string(),
                    by: Pauser::Owner,
                    ran: true,
                    why: Some("After the base.".to_string()),
                    actor: Some(service::Actor::Session("architect".to_string())),
                    hold: None,
                    goes_despite_hold: false,
                },
                3,
                Fit::Excerpt(7),
            ),
            "paused at plan by the session architect: After the base."
        );
    }

    // A work that waits for one that merges first says so. Fails where it is said as an ordinary turn.
    #[test]
    fn a_wait_for_a_work_that_merges_first_says_so() {
        let waited_for = Waited::Turn {
            holder: 7,
            lot: vec![7],
            since: 0,
            first: true,
        };
        assert_eq!(
            waited(&waited_for, Fit::Excerpt(7)),
            "work W7, which merges first, to merge"
        );
    }

    // `show` says of a work that merges first that it does, and the latest it lasts to. Fails where the words are left
    // out.
    #[test]
    fn show_says_that_a_work_merges_first_and_until_when() {
        let mut work = item(1, false, &[], &[]).work;
        work.merges_first_until = Some(3_600_000);
        let said = now_for_show(&work, Fit::Excerpt(7));
        assert!(
            said.ends_with(&format!("; merges first (until {} at latest)", utc(3_600_000))),
            "{said}"
        );
    }

    // The wait for the project's turn names the works of the lot that holds it, in their order, and the holder alone
    // where it holds the turn alone. Fails where a work of the lot is left out, or the order is lost.
    #[test]
    fn the_wait_for_the_turn_names_every_work_of_the_lot_that_holds_it() {
        let turn = |lot: &[u64]| {
            let waited_for = Waited::Turn {
                holder: 7,
                lot: lot.to_vec(),
                since: 0,
                first: false,
            };
            waited(&waited_for, Fit::Excerpt(7))
        };
        assert_eq!(turn(&[7]), "the project's turn to check and merge, which work W7 has");
        assert_eq!(
            turn(&[7, 3, 12]),
            "the project's turn to check and merge, which works W7, W3, W12 have together"
        );
    }

    // A work the wait every work shares holds while one round goes first says it waits for that round, not for the
    // cause the check found gone, and for the act that goes first where the wait is the acts'. Microseconds.
    #[test]
    fn a_work_held_while_one_round_goes_first_says_it_waits_for_that_one() {
        let mut outage = Outage {
            service: web::works::Service::Agents,
            failure: Failure::Offline,
            why: "Unable to connect to API".to_string(),
            work: 1,
            run: 2,
            round: 1,
            since: 0,
            checked: Some(Checked {
                at: 30_000,
                account: None,
                taken: 1,
                found: Found::Well,
            }),
            until: Until::Well { at: 30_000 },
            holds: true,
            first: Some(3),
            may_move: false,
            unchecked: false,
            account: None,
            own: false,
            resets: None,
            windows: Vec::new(),
        };
        assert_eq!(
            waited(&Waited::Agents { outage: outage.clone() }, Fit::Whole),
            "W3's round to come back: it is well again, and that round goes first"
        );
        outage.service = web::works::Service::Host;
        assert_eq!(
            waited(&Waited::Agents { outage: outage.clone() }, Fit::Whole),
            "W3's act to come back: it is well again, and that act goes first"
        );
        outage.first = None;
        assert!(
            waited(&Waited::Agents { outage }, Fit::Whole).starts_with("the agents' rounds to begin again, as "),
            "a wait no round goes first in says its cause"
        );
    }

    // A usage limit is said as the usage limit of an account, with the windows the service refuses calls in where the
    // engine read them and when it resets, and, where it is the account's own wait, that only the works pinned to it wait;
    // one that names no account is said as it was. Fails where the account, the windows, the reset or the pin is left
    // out, or an account's limit is said as no account's. Microseconds.
    #[test]
    fn a_usage_limit_is_said_with_its_account_its_windows_and_its_reset() {
        let hour = 3_600_000;
        let limit = |account: Option<&str>, own: bool| Outage {
            service: web::works::Service::Agents,
            failure: Failure::UsageLimit,
            why: "You've hit your limit".to_string(),
            work: 1,
            run: 2,
            round: 1,
            since: 0,
            checked: None,
            until: Until::Checked { at: 30_000 },
            holds: true,
            first: None,
            may_move: false,
            unchecked: false,
            account: account.map(str::to_string),
            own,
            resets: Some(3 * hour),
            windows: vec!["seven_day".to_string()],
        };
        let own = limit(Some("codex"), true);
        assert_eq!(
            waited(&Waited::Agents { outage: own.clone() }, Fit::Whole),
            "the agents' rounds to begin again, as the usage limit of account codex (seven_day) was reached, \
             resetting at 1970-01-01 03:00 UTC; only the works pinned to it wait"
        );
        let said = shared_wait(&own, None, None);
        assert!(
            said.contains(
                "The usage limit of account codex (seven_day) was reached since 1970-01-01 00:00 UTC. It resets at \
                 1970-01-01 03:00 UTC."
            ),
            "{said}"
        );
        let shared = limit(Some("home"), false);
        assert_eq!(
            waited(&Waited::Agents { outage: shared }, Fit::Whole),
            "the agents' rounds to begin again, as the usage limit of account home (seven_day) was reached, resetting \
             at 1970-01-01 03:00 UTC"
        );
        let nameless = Outage {
            windows: Vec::new(),
            resets: None,
            ..limit(None, false)
        };
        assert_eq!(
            waited(&Waited::Agents { outage: nameless }, Fit::Whole),
            "the agents' rounds to begin again, as the account's usage limit was reached"
        );
        let provider = Waited::ProviderLimit {
            account: "codex".to_string(),
            since: 0,
            until: Some(3 * hour),
            windows: vec!["five_hour".to_string(), "seven_day".to_string()],
        };
        assert_eq!(
            waited(&provider, Fit::Whole),
            "codex's provider limit (five_hour, seven_day) to reset at 1970-01-01 03:00 UTC"
        );
    }

    // A cause outside every work holds the rounds of every work, so an account's own wait with such a cause, or whose
    // round's usage limit a later check found to be such a cause, is not said to hold the pinned works alone, and the
    // cause said is the one found. Fails where either says the pin, or the round's usage limit where the check found
    // the network down. Microseconds.
    #[test]
    fn an_account_wait_whose_cause_is_no_usage_limit_is_not_said_to_hold_the_pinned_works_alone() {
        let wait = |failure: Failure, checked: Option<Checked>| Outage {
            service: web::works::Service::Agents,
            failure,
            why: "You've hit your limit".to_string(),
            work: 1,
            run: 2,
            round: 1,
            since: 0,
            checked,
            until: Until::Checked { at: 30_000 },
            holds: true,
            first: None,
            may_move: false,
            unchecked: false,
            account: Some("codex".to_string()),
            own: true,
            resets: None,
            windows: vec!["seven_day".to_string()],
        };
        let offline = wait(Failure::Offline, None);
        assert_eq!(
            waited(&Waited::Agents { outage: offline }, Fit::Whole),
            "the agents' rounds to begin again, as the network cannot be reached"
        );
        let found = Checked {
            at: 20_000,
            account: None,
            taken: 2,
            found: Found::Down {
                failure: Failure::Offline,
                why: "no network".to_string(),
            },
        };
        let overtaken = wait(Failure::UsageLimit, Some(found));
        assert_eq!(
            waited(&Waited::Agents { outage: overtaken }, Fit::Whole),
            "the agents' rounds to begin again, as the network cannot be reached"
        );
    }

    // A wait names the account its cause was found under: the check's where the cause said is the check's, else the
    // round's, and none where the wait names none. Fails where the round's account is said for the checked cause, or
    // the checked one for the round's. Microseconds.
    #[test]
    fn a_wait_names_the_account_its_cause_was_found_under() {
        let wait = |failure: Failure, account: Option<&str>, checked: Option<(Failure, &str)>| Outage {
            service: web::works::Service::Agents,
            failure,
            why: "refused".to_string(),
            work: 1,
            run: 2,
            round: 1,
            since: 0,
            checked: checked.map(|(failure, account)| Checked {
                at: 20_000,
                account: Some(account.to_string()),
                taken: 1,
                found: Found::Down {
                    failure,
                    why: "refused".to_string(),
                },
            }),
            until: Until::Checked { at: 30_000 },
            holds: true,
            first: None,
            may_move: false,
            unchecked: false,
            account: account.map(str::to_string),
            own: false,
            resets: None,
            windows: Vec::new(),
        };
        let said = |outage: Outage| waited(&Waited::Agents { outage }, Fit::Whole);
        let cannot = "the agents' rounds to begin again, as the agents' command line cannot run";
        assert_eq!(
            said(wait(
                Failure::CannotRun,
                Some("first"),
                Some((Failure::CannotRun, "second"))
            )),
            format!("{cannot} (met under account second)")
        );
        assert_eq!(
            said(wait(
                Failure::CannotRun,
                Some("first"),
                Some((Failure::UsageLimit, "second"))
            )),
            "the agents' rounds to begin again, as the usage limit of account second was reached"
        );
        assert_eq!(
            said(wait(Failure::CannotRun, Some("first"), None)),
            format!("{cannot} (met under account first)")
        );
        assert_eq!(said(wait(Failure::CannotRun, None, None)), cannot);
    }

    // A cell at its limit of send-backs names the cell that sent it back, and a single send is said once, not "1 times".
    // Fails where the sender is left out or the count is said as it is for a row.
    #[test]
    fn a_cell_at_its_limit_of_send_backs_names_the_cell_that_sent_it_back() {
        let limit = |runs| Waited::Limit {
            runs,
            by: "T2".to_string(),
        };
        assert_eq!(
            waited(&limit(3), Fit::Whole),
            "the owner to let it go on, T2 having sent it back 3 times in a row"
        );
        assert_eq!(
            waited(&limit(1), Fit::Whole),
            "the owner to let it go on, T2 having sent it back once"
        );
    }

    #[test]
    fn a_work_waiting_for_items_is_said_to_wait_for_them_to_end() {
        let items = Waited::Items { items: vec![5, 7] };
        assert_eq!(waited(&items, Fit::Whole), "the items it depends on to end: #5 and #7");
    }

    // The engine's wait before a round is tried again is said with the time it is until and how many times in a row, and,
    // where the host only kept the round's act from running for now, what kept it.
    #[test]
    fn the_engines_wait_before_a_round_is_said_with_what_kept_the_host_where_the_host_did() {
        use web::works::Obstacle;
        let wait = |obstacle| {
            called(
                &Halt::Wait {
                    until: 1_700_000_000_000,
                    failed: 3,
                    obstacle,
                },
                Fit::Whole,
            )
        };
        let until = utc(1_700_000_000_000);
        assert_eq!(
            wait(None),
            format!(
                "the engine's wait until {until}, before the round that failed in passing (3 in a row) is tried again"
            )
        );
        for (obstacle, why) in [
            (Obstacle::Limit, "GitHub's limit on its requests"),
            (Obstacle::Fault, "GitHub failed"),
            (Obstacle::NoRunner, "no machine took the run"),
            (Obstacle::Network, "the network failed"),
        ] {
            assert_eq!(
                wait(Some(obstacle)),
                format!(
                    "the engine's wait until {until}, before the round the host kept from running is tried again: {why} (3 in a row)"
                )
            );
        }
    }

    // A call the host could not carry out for now is said with the time its wait is until, how many times in a row it
    // was held and what kept the host, and a call not held as it was.
    #[test]
    fn a_call_held_is_said_with_the_time_of_its_wait_and_what_kept_the_host() {
        let call = |held| Waited::Halt {
            halt: 2,
            who: None,
            what: Halt::Tool {
                name: "run_tests".to_string(),
                input: "x".to_string(),
            },
            made: 1,
            at: None,
            queued_for: None,
            waiting_for_resume: false,
            machine: None,
            held,
        };
        let held = |obstacle| {
            Some(web::works::HeldCall {
                until: 1_700_000_000_000,
                failed: 2,
                obstacle,
            })
        };
        let said = |obstacle| waited(&call(held(obstacle)), Fit::Whole);
        let until = utc(1_700_000_000_000);
        assert_eq!(
            said(web::works::Obstacle::Limit),
            format!(
                "halt 2, the tool run_tests on \"x\", held until {until} (2 in a row): GitHub's limit on its requests"
            )
        );
        assert!(said(web::works::Obstacle::Fault).ends_with(": GitHub failed"));
        assert!(said(web::works::Obstacle::NoRunner).ends_with(": no machine took the run"));
        assert!(said(web::works::Obstacle::Network).ends_with(": the network failed"));
        assert_eq!(waited(&call(None), Fit::Whole), "halt 2, the tool run_tests on \"x\"");
        // A call that waits for its turn on a machine says which and since when.
        let waits = Waited::Halt {
            halt: 2,
            who: None,
            what: Halt::Tool {
                name: "run_tests".to_string(),
                input: "x".to_string(),
            },
            made: 1,
            at: None,
            queued_for: None,
            waiting_for_resume: false,
            machine: Some(web::works::MachineWait {
                machine: "14900k".to_string(),
                since: 1_700_000_000_000,
                behind: Some(33),
                turn: Some(web::works::HeldTurn {
                    asking: "call/4".to_string(),
                    measure: "rust-build".to_string(),
                    began: Some(1_700_000_000_000),
                    too_long_ms: 1_200_000,
                }),
            }),
            held: None,
        };
        assert_eq!(
            waited(&waits, Fit::Whole),
            format!(
                "halt 2, the tool run_tests on \"x\", waiting since {until} for its turn on the machine 14900k, where \
                 one measurement runs at a time, behind work W33's measurement rust-build (call/4, on the machine \
                 since {since}, too_long {limit})",
                since = utc(1_700_000_000_000),
                limit = duration(1_200_000)
            )
        );
    }

    // A work that waits for two things says both: a long text of the first is cut where it enters the clause, and the
    // second is whole after it.
    #[test]
    fn a_work_waiting_for_two_things_keeps_the_second_whole() {
        let on = vec![
            Waited::Outside {
                source: "main".to_string(),
                cell: "merge".to_string(),
                why: long_text(),
            },
            Waited::Slot {},
        ];
        let said = now(
            &Now::Waits {
                at: "merge".to_string(),
                on,
            },
            3,
            Fit::Excerpt(4),
        );
        assert!(
            said.ends_with("(cut; more in `wf-agents show 4`); and for a free slot"),
            "{said}"
        );
    }

    // A tool's call is named by the tool in a list and its input, a request's JSON, is left to `show`, which gives it.
    #[test]
    fn a_tool_call_is_named_without_its_input_in_the_list() {
        let input = format!("{{\"checks\":[\"{}\"]}}", "lint".repeat(1_000));
        let tool = Waited::Halt {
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
        };
        assert_eq!(
            waited(&tool, Fit::Excerpt(4)),
            "halt 2, the tool run_tests (its input is in `wf-agents show 4`)"
        );
        assert!(waited(&tool, Fit::Whole).contains(&"lint".repeat(1_000)));
    }

    // A cell that gathers is said as waiting for the engine, with the time it runs, the count of new versions that runs
    // it at once and how many are new now, so that `list`, `show` and `wait` say when it will run.
    #[test]
    fn a_gathering_cell_is_said_with_when_and_at_how_many_it_runs() {
        let gathering = Waited::Gathering {
            until: 1_800_000_600_000,
            gathered: 3,
            versions: 20,
            data: vec!["happened".to_string(), "architects".to_string()],
        };
        assert_eq!(
            waited(&gathering, Fit::Excerpt(4)),
            "the engine to run it at 2027-01-15 08:10 UTC, or once 20 versions of happened, architects are new (3 now)"
        );
    }

    // A cell held for returns that each left the same versions is said as waiting for the owner, with how many returns
    // and which blocks, so that `list`, `show` and `wait` say why it is held.
    #[test]
    fn a_cell_whose_returns_left_the_same_versions_is_said_with_how_many_and_which() {
        let left = Waited::Left {
            runs: 3,
            blocks: vec!["owner_waits".to_string(), "happened".to_string()],
        };
        assert_eq!(
            waited(&left, Fit::Excerpt(4)),
            "the owner to let it go on, its last 3 returns having each asked for no call and left owner_waits, happened undealt with at the same version"
        );
    }

    // A work that has not begun is said as waiting for the first version of what runs its first cell, by whom writes it.
    #[test]
    fn a_work_that_has_not_begun_is_said_with_the_first_version_it_waits_for() {
        let first = Waited::First {
            block: "background".to_string(),
            by: vec![Maker::Owner],
        };
        assert_eq!(
            waited(&first, Fit::Excerpt(4)),
            "the owner: the first version of background"
        );
    }
}
