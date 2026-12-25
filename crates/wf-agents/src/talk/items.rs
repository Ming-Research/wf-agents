//! The commands on items: `add`, `change`, `list` and `pulls`, each the request it sends and the words that say what
//! came back.

use std::net::SocketAddr;

use flow::agents::sentence;
use hyper::Method;
use web::pulls::{OpenPull, Pulls};
use web::works::{
    Added, ChangeAsked, Continues, Engine, ItemChanges, Items, ItemsChanged, LayerOrdered, NewItem, NewWrite, Now,
    ProjectsPage, State,
};

use super::present::{self, shared_wait};
use super::said::{Fit, continues_words, duration, item_ref, level};
use super::{LISTED, clock, encoded, item_number, running, send, standing, warned, work_number};

/// Adds the item, which runs while it is in the running scope.
pub(super) async fn ask_add(address: SocketAddr, item: NewItem) -> Result<String, String> {
    let added: Added = send(address, Method::POST, "/api/v1/items", Some(&item)).await?;
    let (item, work) = (item_number(added.item), work_number(added.work));
    let said = format!(
        "Added item {item} with its work {work}: it runs while it is open or a running item of its project depends on \
         it; `wf-agents open {}` opens it.",
        added.item
    );
    Ok(warned(said, &added.warnings))
}

/// Lists the items as asked.
pub(super) async fn ask_list(address: SocketAddr, listing: Listing) -> Result<String, String> {
    if let Some(project) = &listing.project {
        let named: ProjectsPage = send(address, Method::GET, "/api/v1/projects", None::<&()>).await?;
        if !named.names.contains(project) {
            return Err(format!(
                "There is no project {project}; the projects are: {}.",
                named.names.join(", ")
            ));
        }
    }
    let engine: Engine = send(address, Method::GET, "/api/v1/engine", None::<&()>).await?;
    let items: Items = send(address, Method::GET, "/api/v1/items", None::<&()>).await?;
    Ok(format!(
        "{}\n{}\n{}",
        running(&engine),
        standing(&engine),
        list(&items, &listing, clock())
    ))
}

/// Changes items together, for this reason.
pub(super) async fn ask_change(address: SocketAddr, why: String, changes: Vec<ChangeAsked>) -> Result<String, String> {
    let asked = ItemChanges {
        why,
        changes: changes.clone(),
    };
    let done: ItemsChanged = send(address, Method::POST, "/api/v1/items/changes", Some(&asked)).await?;
    // A reopen says how to let the work on, and a dependency whether the item depended on is cancelled:
    // each needs the items as they now are.
    let looked = (changes.iter()).any(|c| matches!(c, ChangeAsked::Reopen { .. } | ChangeAsked::DependsOn { .. }));
    let works = match looked {
        true => Some(send::<Items, ()>(address, Method::GET, "/api/v1/items", None).await?),
        false => None,
    };
    Ok(warned(changed(&changes, &done.changed, works.as_ref()), &done.warnings))
}

/// Puts the layer of the item in this order, for this reason.
pub(super) async fn ask_order_layer(
    address: SocketAddr,
    why: String,
    item: u64,
    items: Vec<u64>,
) -> Result<String, String> {
    let asked = LayerOrdered { why, item, items };
    let done: ItemsChanged = send(address, Method::POST, "/api/v1/items/order-layer", Some(&asked)).await?;
    Ok(warned(layer_ordered(item, done.changed.len()), &done.warnings))
}

/// What an order of a layer made: how many moves, none where the layer stood so already.
fn layer_ordered(item: u64, moves: usize) -> String {
    let item = item_number(item);
    match moves {
        0 => format!("What {item} depends on stood in that order already."),
        1 => format!("What {item} depends on is in that order: one item moved."),
        n => format!("What {item} depends on is in that order: {n} items moved."),
    }
}

/// The pull requests open on the hosts of the projects.
pub(super) async fn ask_pulls(
    address: SocketAddr,
    project: Option<String>,
    from: Option<u64>,
) -> Result<String, String> {
    let path = match &project {
        Some(project) => format!("/api/v1/pulls?project={}", encoded(project)),
        None => "/api/v1/pulls".to_string(),
    };
    let pulls: Pulls = send(address, Method::GET, &path, None::<&()>).await?;
    Ok(pulls_said(&pulls, from, clock()))
}

/// What is written for a new item, each `BLOCK=WHAT`: texts, the contents of files, and choices.
pub struct Written<'a> {
    pub texts: &'a [String],
    pub files: &'a [String],
    pub choices: &'a [String],
}

/// The new item, with what is written for it: each text, then each file's content, then each choice, in the order
/// given.
pub fn new_item(
    title: String,
    level: Option<String>,
    project: String,
    flow: String,
    depends_on: Vec<u64>,
    tags: Vec<String>,
    written: Written<'_>,
) -> Result<NewItem, String> {
    let Written { texts, files, choices } = written;
    let mut writes = Vec::new();
    for text in texts {
        let (block, content) = split(text, "--write")?;
        writes.push(NewWrite {
            block,
            content,
            value: None,
        });
    }
    for file in files {
        let (block, path) = split(file, "--write-file")?;
        let content = std::fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))?;
        writes.push(NewWrite {
            block,
            content,
            value: None,
        });
    }
    for choice in choices {
        let (block, value) = split(choice, "--choose")?;
        writes.push(NewWrite {
            block,
            content: String::new(),
            value: Some(value),
        });
    }
    Ok(NewItem {
        title,
        level,
        project,
        depends_on,
        tags,
        continues: None,
        flow,
        writes,
        follow: true,
        under: Vec::new(),
        root: false,
    })
}

/// What `--continue-branch` and `--continue-pull` ask an item to continue; none where neither is given. The command
/// line refuses both together.
pub fn continues(branch: Option<String>, pull: Option<u64>) -> Option<Continues> {
    match (branch, pull) {
        (Some(name), _) => Some(Continues::Branch { name }),
        (None, Some(number)) => Some(Continues::Pull { number }),
        (None, None) => None,
    }
}

/// The changes `wf-agents change` is given, each `ITEM:KIND` or `ITEM:KIND=VALUE`, in the order given.
pub fn changes(given: &[String]) -> Result<Vec<ChangeAsked>, String> {
    let usage = |given: &str, why: &str| {
        format!(
            "{given:?} is no change: {why}. A change is ITEM:KIND or ITEM:KIND=VALUE, the kind one of title=TEXT, \
             level=LEVEL, depends-on=ITEM, no-longer-depends-on=ITEM, main=ITEM, tag=TAG, untag=TAG, \
             continue-branch=BRANCH, continue-pull=PULL, no-longer-continues, account=ACCOUNT, no-account, \
             hold-before-merge, no-hold-before-merge, queue-first, no-queue-first, cancel, merged-outside=PULL and reopen"
        )
    };
    let mut changes = Vec::new();
    for change in given {
        let Some((item, rest)) = change.split_once(':') else {
            return Err(usage(change, "it names no item before a colon"));
        };
        let item: u64 = (item.trim().trim_start_matches('#').parse())
            .map_err(|_| usage(change, "what is before the colon is no item's number"))?;
        let (kind, value) = match rest.split_once('=') {
            Some((kind, value)) => (kind, Some(value.to_string())),
            None => (rest, None),
        };
        let number = |value: Option<String>| -> Result<u64, String> {
            (value
                .as_deref()
                .map(|v| v.trim().trim_start_matches('#').parse::<u64>()))
            // default: a text that is no number is refused below as a missing one is: `usage` says what the change
            // needs after the `=`.
            .and_then(Result::ok)
            .ok_or_else(|| usage(change, "it needs an item's number after ="))
        };
        let text = |value: Option<String>| value.ok_or_else(|| usage(change, "it needs a value after ="));
        let none = |value: &Option<String>| match value {
            Some(_) => Err(usage(change, "it takes no value")),
            None => Ok(()),
        };
        changes.push(match kind {
            "title" => ChangeAsked::Title {
                item,
                title: text(value)?,
            },
            "level" => ChangeAsked::Level {
                item,
                level: text(value)?,
            },
            "depends-on" => ChangeAsked::DependsOn {
                item,
                on: number(value)?,
            },
            "no-longer-depends-on" => ChangeAsked::NoLongerDependsOn {
                item,
                on: number(value)?,
            },
            "main" => ChangeAsked::Main {
                item,
                on: number(value)?,
            },
            "tag" => ChangeAsked::Tag {
                item,
                tag: text(value)?,
            },
            "untag" => ChangeAsked::Untag {
                item,
                tag: text(value)?,
            },
            "continue-branch" => ChangeAsked::Continues {
                item,
                continues: Some(Continues::Branch { name: text(value)? }),
            },
            "continue-pull" => ChangeAsked::Continues {
                item,
                continues: Some(Continues::Pull {
                    number: (value.as_deref().map(|v| v.trim().parse::<u64>()))
                        // default: a text that is no number is refused below as a missing one is: `usage` says what the
                        // change needs after the `=`.
                        .and_then(Result::ok)
                        .ok_or_else(|| usage(change, "it needs a pull request's number after ="))?,
                }),
            },
            "no-longer-continues" => {
                none(&value)?;
                ChangeAsked::Continues { item, continues: None }
            }
            "account" => ChangeAsked::Account {
                item,
                account: Some(text(value)?),
            },
            "no-account" => {
                none(&value)?;
                ChangeAsked::Account { item, account: None }
            }
            "hold-before-merge" => {
                none(&value)?;
                ChangeAsked::HoldsBeforeMerge { item, holds: true }
            }
            "no-hold-before-merge" => {
                none(&value)?;
                ChangeAsked::HoldsBeforeMerge { item, holds: false }
            }
            "queue-first" => {
                none(&value)?;
                ChangeAsked::QueueFirst { item, first: true }
            }
            "no-queue-first" => {
                none(&value)?;
                ChangeAsked::QueueFirst { item, first: false }
            }
            "cancel" => {
                none(&value)?;
                ChangeAsked::Cancel { item }
            }
            "merged-outside" => ChangeAsked::MergedOutside {
                item,
                pull: (value.as_deref().map(|v| v.trim().parse::<u64>()))
                    // default: a text that is no number is refused below as a missing one is: `usage` says what the
                    // change needs after the `=`.
                    .and_then(Result::ok)
                    .ok_or_else(|| usage(change, "it needs the number of the pull request that merged it after ="))?,
            },
            "reopen" => {
                none(&value)?;
                ChangeAsked::Reopen { item }
            }
            _ => return Err(usage(change, "its kind is none of these")),
        });
    }
    Ok(changes)
}

/// `BLOCK=WHAT` as its block and what is written of it.
fn split(given: &str, flag: &str) -> Result<(String, String), String> {
    match given.split_once('=') {
        Some((block, what)) if !block.is_empty() => Ok((block.to_string(), what.to_string())),
        _ => Err(format!("{flag} takes BLOCK=WHAT, and was given {given:?}")),
    }
}

/// Which items a list gives: those carrying the tag alone, where one is given; those of the project alone, where one
/// is given; from the item given; and those that ended, only where `all`. Where `followed`, those
/// the owner follows alone, those that ended among them.
#[derive(Clone, Debug, Default)]
pub struct Listing {
    pub tag: Option<String>,
    pub project: Option<String>,
    pub from: Option<u64>,
    pub all: bool,
    pub followed: bool,
}

/// A state, in the command line's words: its reader is whoever plans the work, so what waits on the owner is said as
/// waiting for the owner, not as the page says it to the owner.
fn state_words(state: State) -> &'static str {
    match state {
        State::Owner => "waiting for the owner",
        State::Running => "running",
        State::Calling => "waiting for calls",
        State::Items => "waiting for items",
        State::Waiting => "waiting",
        State::Idle => "idle",
        State::Paused => "paused",
        State::NotStarted => "not started",
        State::OnHold => "on hold",
        State::OutOfScope => "out of scope",
        State::Stuck => "stuck",
        State::Broken => "broken",
        State::Merged => "merged",
        State::Cancelled => "cancelled",
        State::Completed => "completed without changes",
    }
}

/// How many items are in each state, a line for each project, by its name, none where it names none, the projects in
/// the order of their names: its items that have not ended and in which states they are, in the order of
/// [`State::place`], and, where `ended`, how many have merged, been cancelled or completed without changes. Every state is counted:
/// what the states say adds up to the count of the items that have not ended.
fn counts_said(items: &[&web::works::Item], ended: bool) -> Vec<String> {
    type Counts = std::collections::BTreeMap<usize, (State, usize)>;
    let mut projects: std::collections::BTreeMap<Option<&str>, Counts> = std::collections::BTreeMap::new();
    for item in items {
        let state = item.work.state;
        projects
            .entry(item.project.as_deref())
            .or_default()
            .entry(state.place())
            .or_insert((state, 0))
            .1 += 1;
    }
    let over = |state: State| matches!(state, State::Merged | State::Cancelled | State::Completed);
    let said = |counts: &Counts, wanted: bool| -> Vec<String> {
        (counts.values())
            .filter(|(state, _)| over(*state) == wanted)
            .map(|(state, n)| format!("{n} {}", state_words(*state)))
            .collect()
    };
    projects
        .into_iter()
        .map(|(project, counts)| {
            let open: usize = (counts.values())
                .filter(|(state, _)| !over(*state))
                .map(|(_, n)| n)
                .sum();
            // default: an item of no project is counted under `no project`, in words.
            let mut line = format!("{}: {open} not ended", project.unwrap_or("no project"));
            let kinds = said(&counts, false);
            if !kinds.is_empty() {
                line.push_str(&format!(" ({})", kinds.join(", ")));
            }
            let done = if ended { said(&counts, true) } else { Vec::new() };
            if !done.is_empty() {
                line.push_str(&format!("; {}", done.join(", ")));
            }
            line.push('.');
            line
        })
        .collect()
}

/// Every item a list gives, a line each, with what its work does now and when something last happened to it, at most
/// [`LISTED`]: how many more there are, and how to see them, is said, and how many ended are left out. Before them,
/// how many items of each project are in each state, of every item the project, tag and followed choices give, whatever
/// `from` and the most listed leave out. `now` is the time the list is made, to say how long ago that was.
pub(super) fn list(items: &Items, listing: &Listing, now: u64) -> String {
    if items.items.is_empty() {
        return "No items.".to_string();
    }
    let (tag, from) = (listing.tag.as_deref(), listing.from);
    // The items the owner follows are all given, those that ended too: ending does not stop the owner following one.
    let all = listing.all || listing.followed;
    let chosen_of: Vec<_> = (items.items.iter())
        .filter(|item| tag.is_none_or(|tag| item.tags.iter().any(|t| t == tag)))
        .filter(|item| {
            listing
                .project
                .as_deref()
                .is_none_or(|p| item.project.as_deref() == Some(p))
        })
        .filter(|item| !listing.followed || item.work.followed)
        .collect();
    let mut lines: Vec<String> = (items.outage.iter())
        .filter(|o| o.holds)
        .map(|o| shared_wait(o, None, None))
        .collect();
    lines.extend(counts_said(&chosen_of, all));
    let ended = |item: &&web::works::Item| {
        matches!(
            item.work.now,
            Now::Merged { .. } | Now::Cancelled { .. } | Now::Completed { .. }
        )
    };
    let asked: Vec<_> = (chosen_of.iter().copied())
        .filter(|item| from.is_none_or(|from| item.number >= from))
        .collect();
    let chosen: Vec<_> = asked.iter().copied().filter(|item| all || !ended(item)).collect();
    let hidden = asked.len() - chosen.len();
    if chosen.is_empty() {
        let open = match (listing.followed, listing.all) {
            (true, _) => " that is followed",
            (false, true) => "",
            (false, false) => " that has not ended",
        };
        // default: a list asked for no project says nothing of one.
        let of = (listing.project.as_deref()).map_or_else(String::new, |project| format!(" of the project {project}"));
        lines.push(match tag {
            Some(tag) => format!("No item{open}{of} carries the tag {tag}{}.", from_words(from)),
            None => format!("No item{open}{of}{}.", from_words(from)),
        });
    }
    for item in chosen.iter().take(LISTED) {
        let after = if item.depends_on.is_empty() {
            String::new()
        } else {
            let on: Vec<String> = item.depends_on.iter().map(|on| item_number(*on)).collect();
            format!(", after {}", on.join(", "))
        };
        let tags = match item.tags.is_empty() {
            true => String::new(),
            false => format!(", tagged {}", item.tags.join(", ")),
        };
        let tags = match &item.continues {
            Some(continues) => format!("{tags}, continuing {}", continues_words(continues)),
            None => tags,
        };
        // What it does now says which items it waits for, as the engine says.
        let work = &item.work;
        lines.push(format!(
            "{} \"{}\" at {}, {} on {}{after}{tags}{}: {} ({})",
            item_ref(item.number, item.project.as_deref()),
            item.title,
            level(item.level.as_deref()),
            work_number(work.number),
            work.flow,
            if listing.followed {
                followed_said(work)
            } else {
                String::new()
            },
            present::now(&work.now, item.number, Fit::Excerpt(work.number)),
            last_said(work.last, now)
        ));
    }
    // default: `tag.map_or_else(String::new, ..)` and `from.map_or_else(String::new, ..)` write the `--tag` and
    // `--from` of the follow-up command only where the filters were given.
    let tag = tag.map_or_else(String::new, |tag| format!(" --tag {tag}"));
    let tag = match &listing.project {
        Some(project) => format!(" --project {project}{tag}"),
        None => tag,
    };
    let all = if listing.all { " --all" } else { "" };
    let all = if listing.followed {
        format!("{all} --followed")
    } else {
        all.to_string()
    };
    if let Some(next) = chosen.get(LISTED) {
        lines.push(format!(
            "And {} more: wf-agents list{tag}{all} --from {}",
            chosen.len() - LISTED,
            next.number
        ));
    }
    if hidden > 0 {
        let items = if hidden == 1 {
            "item that ended"
        } else {
            "items that ended"
        };
        // default: `tag.map_or_else(String::new, ..)` and `from.map_or_else(String::new, ..)` write the `--tag` and
        // `--from` of the follow-up command only where the filters were given.
        let from = from.map_or_else(String::new, |from| format!(" --from {from}"));
        lines.push(format!("And {hidden} {items}: wf-agents list{tag} --all{from}"));
    }
    lines.join("\n")
}

/// The open pull requests, a line each, at most [`LISTED`]: each says its project, number, title, whether it is a draft,
/// when it was last updated, its address and the work that keeps it, what that work does now and when something last
/// happened to it, or that no work keeps it. A project whose host could not say, and one whose host has no pull
/// requests, are each said on a line of their own first. What is left out is said by project, with the command that
/// gives it. `now` is the time it is said, to say how long ago things were.
fn pulls_said(pulls: &Pulls, from: Option<u64>, now: u64) -> String {
    let mut lines: Vec<String> = (pulls.failed.iter())
        .map(|unsaid| {
            format!(
                "Project {}: its host could not say which pull requests are open. {}",
                unsaid.project,
                sentence(&unsaid.why)
            )
        })
        .collect();
    lines.extend((pulls.without.iter()).map(|project| format!("Project {project}: its host has no pull requests.")));
    let chosen: Vec<&OpenPull> = (pulls.pulls.iter())
        .filter(|pull| from.is_none_or(|from| pull.number >= from))
        .collect();
    if chosen.is_empty() && lines.is_empty() {
        return format!(
            "No pull request is open{}.",
            // default: no `from` words the filter as none given.
            from.map_or_else(String::new, |from| format!(" numbered {from} or more"))
        );
    }
    lines.extend(chosen.iter().take(LISTED).map(|pull| pull_line(pull, now)));
    // default: the tail of a list that is not longer than the limit is empty.
    let rest = chosen.get(LISTED..).unwrap_or_default();
    let mut said: Vec<&str> = Vec::new();
    for pull in rest {
        if said.contains(&pull.project.as_str()) {
            continue;
        }
        said.push(&pull.project);
        let of: Vec<&&OpenPull> = rest.iter().filter(|other| other.project == pull.project).collect();
        lines.push(format!(
            "And {} more of {}: wf-agents pulls --project {} --from {}",
            of.len(),
            pull.project,
            pull.project,
            pull.number
        ));
    }
    lines.join("\n")
}

/// An open pull request, as a line of the list of them.
fn pull_line(pull: &OpenPull, now: u64) -> String {
    let draft = if pull.draft { " (draft)" } else { "" };
    let keeper = match &pull.work {
        Some(kept) => {
            let (work, item) = (work_number(kept.work), item_number(kept.item));
            format!(
                "{work} of item {item}: {} ({})",
                present::now(&kept.now, kept.item, Fit::Excerpt(kept.work)),
                last_said(kept.last, now)
            )
        }
        None => "no work keeps it.".to_string(),
    };
    format!(
        "{} pull request {} \"{}\"{draft}, updated {} ago, {}: {keeper}",
        pull.project,
        pull.number,
        pull.title,
        duration(now.saturating_sub(pull.updated)),
        pull.url
    )
}

/// How a work is followed, as a part of its line in a list: nothing where its item is not followed, else that it is and
/// how many messages of its conversation the owner has not read.
fn followed_said(work: &web::works::Summary) -> String {
    match (work.followed, work.unread_messages.len()) {
        (false, _) => String::new(),
        (true, 0) => ", followed".to_string(),
        (true, unread) => format!(", followed with {unread} unread"),
    }
}

/// From where a list begins, as the end of a sentence.
fn from_words(from: Option<u64>) -> String {
    // default: no `from` gives no clause because the filter is optional.
    from.map_or_else(String::new, |from| format!(" from {} on", item_number(from)))
}

/// When something last happened to a work, how long ago, as a clause: none where nothing has.
fn last_said(last: Option<u64>, now: u64) -> String {
    match last {
        Some(at) => format!("last happened {} ago", duration(now.saturating_sub(at))),
        None => "nothing has happened yet".to_string(),
    }
}

/// What changes made together did, a line each in the order asked: what each item is now, or that it was so already.
/// A reopened item says when its work runs, and an item that came to depend on a cancelled one says that its work does
/// not wait for it.
fn changed(changes: &[ChangeAsked], done: &[bool], items: Option<&Items>) -> String {
    let of = |item: u64| items.and_then(|items| items.items.iter().find(|i| i.number == item));
    let cancelled = |item: u64| of(item).is_some_and(|i| matches!(i.work.now, Now::Cancelled { .. }));
    let lines: Vec<String> = (changes.iter().zip(done))
        .map(|(change, done)| match (change, *done) {
            (ChangeAsked::Title { item, title }, true) => {
                format!(
                    "{item} is titled \"{title}\"; the title it had is kept in its history.",
                    item = item_number(*item)
                )
            }
            (ChangeAsked::Title { item, title }, false) => {
                format!("{item} was titled \"{title}\" already.", item = item_number(*item))
            }
            (ChangeAsked::Level { item, level }, true) => {
                format!(
                    "{item} is at level {level}: its work's rounds run on it from now on.",
                    item = item_number(*item)
                )
            }
            (ChangeAsked::Level { item, level }, false) => {
                format!("{item} was at level {level} already.", item = item_number(*item))
            }
            (ChangeAsked::DependsOn { item, on }, true) if cancelled(*on) => {
                format!(
                    "{item} depends on {on}, which is cancelled: its work does not wait for it.",
                    item = item_number(*item),
                    on = item_number(*on)
                )
            }
            (ChangeAsked::DependsOn { item, on }, true) => {
                format!(
                    "{item} depends on {on}: its work waits for it to end.",
                    item = item_number(*item),
                    on = item_number(*on)
                )
            }
            (ChangeAsked::DependsOn { item, on }, false) => format!(
                "{item} depended on {on} already.",
                item = item_number(*item),
                on = item_number(*on)
            ),
            (ChangeAsked::NoLongerDependsOn { item, on }, _) => format!(
                "{item} no longer depends on {on}.",
                item = item_number(*item),
                on = item_number(*on)
            ),
            (ChangeAsked::Main { item, on }, true) => format!(
                "{item} depends on {on} by its main dependency: the page draws {on} whole under {item}.",
                item = item_number(*item),
                on = item_number(*on)
            ),
            (ChangeAsked::Main { item, on }, false) => format!(
                "{item} depended on {on} by its main dependency already.",
                item = item_number(*item),
                on = item_number(*on)
            ),
            (ChangeAsked::Tag { item, tag }, true) => format!("{item} is tagged {tag}.", item = item_number(*item)),
            (ChangeAsked::Tag { item, tag }, false) => {
                format!("{item} was tagged {tag} already.", item = item_number(*item))
            }
            (ChangeAsked::Untag { item, tag }, _) => {
                format!("{item} is no longer tagged {tag}.", item = item_number(*item))
            }
            (
                ChangeAsked::Continues {
                    item,
                    continues: Some(continues),
                },
                true,
            ) => format!(
                "{item} continues {}: its work starts from the head of that, until its branch is made.",
                continues_words(continues),
                item = item_number(*item)
            ),
            (
                ChangeAsked::Continues {
                    item,
                    continues: Some(continues),
                },
                false,
            ) => format!(
                "{item} continued {} already.",
                continues_words(continues),
                item = item_number(*item)
            ),
            (ChangeAsked::Continues { item, continues: None }, true) => {
                format!(
                    "{item} continues nothing: its work starts from the head of main.",
                    item = item_number(*item)
                )
            }
            (ChangeAsked::Continues { item, continues: None }, false) => {
                format!("{item} continued nothing already.", item = item_number(*item))
            }
            (
                ChangeAsked::Account {
                    item,
                    account: Some(account),
                },
                true,
            ) => format!(
                "{item} is pinned to the account {account}: every round of its work, its keep-warm pings and its forks run under it and the program it was added for, and wait for it alone at its usage limit.",
                item = item_number(*item)
            ),
            (
                ChangeAsked::Account {
                    item,
                    account: Some(account),
                },
                false,
            ) => format!(
                "{item} was pinned to the account {account} already.",
                item = item_number(*item)
            ),
            (ChangeAsked::Account { item, account: None }, true) => format!(
                "{item} is pinned to no account: its work runs under the account in use from now on.",
                item = item_number(*item)
            ),
            (ChangeAsked::Account { item, account: None }, false) => {
                format!("{item} was pinned to no account already.", item = item_number(*item))
            }
            (ChangeAsked::HoldsBeforeMerge { item, holds: true }, true) => format!(
                "{item} holds its work before its merge: once everything before the check has passed, the work waits for the owner's answer to the question it asks, and cancelling the item merges nothing.",
                item = item_number(*item)
            ),
            (ChangeAsked::HoldsBeforeMerge { item, holds: true }, false) => {
                format!("{item} held its work before its merge already.", item = item_number(*item))
            }
            (ChangeAsked::HoldsBeforeMerge { item, holds: false }, true) => format!(
                "{item} no longer holds its work before its merge; a question it asked already stays until it is answered.",
                item = item_number(*item)
            ),
            (ChangeAsked::HoldsBeforeMerge { item, holds: false }, false) => {
                format!("{item} did not hold its work before its merge already.", item = item_number(*item))
            }
            (ChangeAsked::QueueFirst { item, first: true }, true) => format!(
                "{item} is first in the merge queue: the next lot lists its work ahead of those that wait, once it has come to its check, and it passes every check as they do.",
                item = item_number(*item)
            ),
            (ChangeAsked::QueueFirst { item, first: true }, false) => {
                format!("{item} was first in the merge queue already.", item = item_number(*item))
            }
            (ChangeAsked::QueueFirst { item, first: false }, true) => format!(
                "{item} is no longer first in the merge queue: its work waits by the time it has wanted its turn.",
                item = item_number(*item)
            ),
            (ChangeAsked::QueueFirst { item, first: false }, false) => {
                format!("{item} was not first in the merge queue already.", item = item_number(*item))
            }
            (ChangeAsked::Hold { item, .. }, true) => format!(
                "{item} is put on hold: its work begins no round until it is taken off hold.",
                item = item_number(*item)
            ),
            (ChangeAsked::Hold { item, .. }, false) => {
                format!("{item} was on hold for that reason already.", item = item_number(*item))
            }
            (ChangeAsked::Unhold { item }, _) => format!(
                "{item} is taken off hold: its work runs while it is open or a running item of its project depends on it, \
                 and no other hold stops it.",
                item = item_number(*item)
            ),
            (ChangeAsked::Order { item, under, .. }, false) => format!(
                "{item} stood there among what {under} depends on already.",
                item = item_number(*item),
                under = item_number(*under)
            ),
            (
                ChangeAsked::Order {
                    item,
                    under,
                    before,
                    first,
                },
                true,
            ) => {
                let place = match (before, first) {
                    (Some(before), _) => format!("before {}", item_number(*before)),
                    (None, true) => "first".to_string(),
                    (None, false) => "last".to_string(),
                };
                format!(
                    "{item} is moved {place} among what {under} depends on.",
                    item = item_number(*item),
                    under = item_number(*under)
                )
            }
            (ChangeAsked::Cancel { item }, _) => format!("{item} is cancelled.", item = item_number(*item)),
            (ChangeAsked::MergedOutside { item, pull }, _) => format!(
                "{item} is ended as merged by pull request {pull}, outside the engine.",
                item = item_number(*item)
            ),
            (ChangeAsked::Reopen { item }, _) => format!(
                "{item} is reopened: it runs again while it is open or a running item of its project depends on it, and \
                 it is not on hold.",
                item = item_number(*item)
            ),
        })
        .collect();
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use web::works::{Checked, Failure, Found, Item, Outage, Pauser, Region, Until, Waited};

    use crate::talk::fixtures::{item, items, listed_doing, long_text, texted};
    use crate::talk::said::PARAGRAPH;

    /// An open pull request of a project, a draft where its number is 2, updated an hour into the time, kept by this work.
    fn pull(project: &str, number: u64, work: Option<web::pulls::PullWork>) -> OpenPull {
        OpenPull {
            project: project.to_string(),
            number,
            title: format!("Pull {number}"),
            url: format!("https://host.example/pull/{number}"),
            draft: number == 2,
            updated: 3_600_000,
            work,
        }
    }

    // The open pull requests are a line each, with the work that keeps one, what it does and when something last happened
    // to it, or that no work keeps it; a project whose host could not say, and one whose host has no pull requests, are
    // said by themselves first, and the first is never said as having none.
    #[test]
    fn the_open_pull_requests_are_a_line_each_and_a_project_whose_host_could_not_say_is_said_by_itself() {
        let hour = 3_600_000;
        let kept = web::pulls::PullWork {
            work: 5,
            item: 40,
            now: Now::Cancelled { time: Some(hour) },
            last: Some(2 * hour),
        };
        let pulls = Pulls {
            pulls: vec![pull("wf", 1, Some(kept)), pull("wf", 2, None)],
            failed: vec![web::pulls::Unsaid {
                project: "halo".to_string(),
                why: "gh api GET repos/o/r/pulls failed: HTTP 403: rate limit".to_string(),
            }],
            without: vec!["local".to_string()],
        };
        assert_eq!(
            pulls_said(&pulls, None, 3 * hour),
            "Project halo: its host could not say which pull requests are open. gh api GET repos/o/r/pulls failed: \
             HTTP 403: rate limit.\n\
             Project local: its host has no pull requests.\n\
             wf pull request 1 \"Pull 1\", updated 2h 00m ago, https://host.example/pull/1: W5 of item #40: cancelled \
             (last happened 1h 00m ago)\n\
             wf pull request 2 \"Pull 2\" (draft), updated 2h 00m ago, https://host.example/pull/2: no work keeps it."
        );
        let nothing = Pulls {
            pulls: Vec::new(),
            failed: Vec::new(),
            without: Vec::new(),
        };
        assert_eq!(pulls_said(&nothing, None, hour), "No pull request is open.");
        assert_eq!(
            pulls_said(&nothing, Some(30), hour),
            "No pull request is open numbered 30 or more."
        );
        // From a number on, those numbered less are left out.
        let from = pulls_said(&pulls, Some(2), 3 * hour);
        assert!(
            from.contains(" pull request 2 ") && !from.contains(" pull request 1 "),
            "{from}"
        );
    }

    // At most a hundred are said, and what is left out is said by project, with the command that gives it from its first.
    #[test]
    fn the_open_pull_requests_past_the_most_said_are_counted_by_project_with_the_command_that_gives_them() {
        let many = |project: &str, from: u64, to: u64| (from..=to).map(|n| pull(project, n, None)).collect::<Vec<_>>();
        let pulls = Pulls {
            pulls: [many("a", 1, 60), many("b", 1, 60)].concat(),
            failed: Vec::new(),
            without: Vec::new(),
        };
        let said = pulls_said(&pulls, None, 3_600_000);
        let lines: Vec<&str> = said.lines().collect();
        assert_eq!(lines.len(), LISTED + 1, "{said}");
        assert_eq!(
            lines[LISTED], "And 20 more of b: wf-agents pulls --project b --from 41",
            "{said}"
        );
        assert!(lines[LISTED - 1].starts_with("b pull request 40 "), "{said}");
    }

    // A work whose state the engine could not work out is said as that, with the engine's words, on its own line of the list,
    // and the lines of the other items are as they are. Fails where the list says nothing of it or says it as a fault.
    #[test]
    fn a_list_says_a_state_that_cannot_be_worked_out_on_that_items_line_alone() {
        let mut broken = item(2, false, &[], &[]);
        broken.work.now = Now::Broken {
            words: "the driver says neither whose turn the work waits for nor since when".to_string(),
        };
        broken.work.state = State::Broken;
        broken.work.unreadable = true;
        let others = [item(1, false, &[], &[]), item(3, true, &[], &[])];
        let said = list(
            &items(vec![others[0].clone(), broken, others[1].clone()]),
            &Listing::default(),
            0,
        );
        let alone = list(&items(others.to_vec()), &Listing::default(), 0);
        let lines: Vec<&str> = said.lines().collect();
        // The first line counts the items by project and state.
        assert!(lines[0].contains("2 not ended (1 stuck, 1 broken)"), "{said}");
        assert!(
            lines[2].contains(
                "its state cannot be worked out: the driver says neither whose turn the work waits for nor since when"
            ),
            "{said}"
        );
        assert!(!lines[2].contains("cannot go on"), "{said}");
        assert_eq!(lines[1], alone.lines().nth(1).unwrap(), "{said}");
    }

    // The list says what is down while the wait holds, as the latest check found it, since when, and when the engine
    // checks next; once a check found the outside well it holds nothing, and the list says nothing of it.
    #[test]
    fn a_list_says_what_is_down_since_when_and_when_the_engine_checks_next() {
        let hour = 3_600_000;
        let mut waiting = items(vec![item(1, false, &[], &[])]);
        waiting.outage = Some(Outage {
            service: web::works::Service::Agents,
            failure: Failure::Unavailable,
            why: "API Error: 529 Overloaded".to_string(),
            work: 1,
            run: 2,
            round: 1,
            since: hour,
            checked: Some(Checked {
                at: 2 * hour,
                account: None,
                taken: 2,
                found: Found::Down {
                    failure: Failure::CannotRun,
                    why: "No account is in use: choose one on the Settings view.".to_string(),
                },
            }),
            until: Until::Checked { at: 3 * hour },
            holds: true,
            first: None,
            may_move: false,
            unchecked: false,
            account: None,
            own: false,
            resets: None,
            windows: Vec::new(),
        });
        let said = list(&waiting, &Listing::default(), 0);
        let first = said.lines().next().unwrap_or_default();
        assert_eq!(
            first,
            "No agent's round of any work begins. The agents' command line cannot run since 1970-01-01 01:00 UTC. The \
             engine checks the outside itself at 1970-01-01 03:00 UTC, touching no work's session, and one round goes \
             first once it is well. The check at 1970-01-01 02:00 UTC, the 2nd in the wait, found it down. No account is \
             in use: choose one on the Settings view. Round 1 of run 2 of W1 met it. API Error: 529 Overloaded."
        );
        let outage = waiting.outage.as_mut().unwrap();
        outage.until = Until::Well { at: 2 * hour };
        outage.holds = false;
        assert!(
            list(&waiting, &Listing::default(), 0)
                .lines()
                .nth(1)
                .unwrap()
                .starts_with("#1 ")
        );
    }

    // Where the owner lets the engine move at a usage limit and another account may yet be moved to, the planner is told
    // the wait ends by the engine's move as well; where it may not, or the wait holds nothing, the sentence is not there.
    #[test]
    fn a_wait_at_a_usage_limit_says_the_engine_may_move_to_another_account_only_where_it_may() {
        let hour = 3_600_000;
        let mut waiting = items(vec![item(1, false, &[], &[])]);
        waiting.outage = Some(Outage {
            service: web::works::Service::Agents,
            failure: Failure::UsageLimit,
            why: "You've hit your limit".to_string(),
            work: 1,
            run: 2,
            round: 1,
            since: hour,
            checked: None,
            until: Until::Checked { at: 3 * hour },
            holds: true,
            first: None,
            may_move: true,
            unchecked: false,
            account: None,
            own: false,
            resets: None,
            windows: Vec::new(),
        });
        let moves = "The engine also checks the other accounts and moves every work to the first one it finds well.";
        let said = list(&waiting, &Listing::default(), 0);
        let first = said.lines().next().unwrap_or_default();
        assert_eq!(first.matches(moves).count(), 1, "{first}");
        assert!(first.contains("once it is well. The engine also checks"), "{first}");
        waiting.outage.as_mut().unwrap().may_move = false;
        let said = list(&waiting, &Listing::default(), 0);
        assert!(!said.contains(moves), "{said}");
    }

    // A dependency on a cancelled item holds nothing, and the words for it say so; one on an item that has not ended
    // is waited for.
    #[test]
    fn an_item_that_comes_to_depend_on_a_cancelled_one_is_said_not_to_wait_for_it() {
        let mut cancelled = item(1, false, &[], &[]);
        cancelled.work.now = Now::Cancelled { time: None };
        let some = items(vec![cancelled, item(2, false, &[], &[]), item(3, false, &[1, 2], &[])]);
        let asked = [
            ChangeAsked::DependsOn { item: 3, on: 1 },
            ChangeAsked::DependsOn { item: 3, on: 2 },
        ];
        assert_eq!(
            changed(&asked, &[true, true], Some(&some)),
            "#3 depends on #1, which is cancelled: its work does not wait for it.\n#3 depends on #2: its work waits \
             for it to end."
        );
    }

    #[test]
    fn a_list_gives_at_most_a_hundred_items_and_says_how_to_see_the_rest() {
        let many = items((1..=105).map(|n| item(n, false, &[], &[])).collect());
        let said = list(&many, &Listing::default(), 0);
        let lines: Vec<&str> = said.lines().collect();
        // The count of every item comes first, then each of the hundred, then what is left out.
        assert_eq!(lines.len(), LISTED + 2);
        assert_eq!(lines[0], "script: 105 not ended (105 stuck).");
        assert_eq!(lines[LISTED + 1], "And 5 more: wf-agents list --from 101");
        let from = Listing {
            from: Some(101),
            ..Listing::default()
        };
        let rest = list(&many, &from, 0);
        // Which items are given from changes no count.
        assert_eq!(rest.lines().next(), Some("script: 105 not ended (105 stuck)."));
        assert_eq!(rest.lines().count(), 6);
        assert!(rest.lines().nth(1).unwrap().starts_with("#101 "), "{rest}");
    }

    #[test]
    fn a_list_by_tag_gives_the_items_that_carry_it_and_says_what_one_waits_for() {
        // The engine says which items the work waits for; the list says what the engine says.
        let mut waiting = item(2, false, &[1], &["page"]);
        waiting.work.now = Now::Waits {
            at: "S1".to_string(),
            on: vec![Waited::Items { items: vec![1] }],
        };
        let some = items(vec![item(1, false, &[], &[]), waiting, item(3, true, &[], &["page"])]);
        let page = |all: bool| Listing {
            tag: Some("page".to_string()),
            project: None,
            from: None,
            all,
            followed: false,
        };
        // What ended is left out, and counted, unless all are asked for.
        assert_eq!(
            list(&some, &page(false), 0),
            "script: 1 not ended (1 stuck).\n#2 (project script) \"item 2\" at level 1, W2 on trial, after #1, tagged \
             page: waits at S1 for the items it depends on to end: #1 (nothing has happened yet)\nAnd 1 item that \
             ended: wf-agents list --tag page --all"
        );
        assert_eq!(
            list(&some, &page(true), 0),
            "script: 1 not ended (1 stuck); 1 merged.\n#2 (project script) \"item 2\" at level 1, W2 on trial, after \
             #1, tagged page: waits at S1 for the items it depends on to end: #1 (nothing has happened yet)\n#3 \
             (project script) \"item 3\" at level 1, W3 on trial, tagged page: merged (nothing has happened yet)"
        );
        let none = Listing {
            tag: Some("none".to_string()),
            ..Listing::default()
        };
        assert_eq!(
            list(&some, &none, 0),
            "No item that has not ended carries the tag none."
        );
        // A list of none that has not ended still says how many ended.
        let ended = items(vec![item(3, true, &[], &[])]);
        assert_eq!(
            list(&ended, &Listing::default(), 0),
            "script: 0 not ended.\nNo item that has not ended.\nAnd 1 item that ended: wf-agents \
             list --all"
        );
    }

    // The items the owner follows are given with how many messages are unread in each, those that ended among them, and an item
    // that is not followed is left out; the others say nothing of it.
    #[test]
    fn a_list_of_the_followed_gives_the_items_that_ended_too_and_says_how_much_is_new_in_each() {
        let mut ended = item(1, true, &[], &[]);
        ended.work.followed = true;
        let mut open = item(2, false, &[], &[]);
        open.work.followed = true;
        open.work.unread_messages = vec![
            Region::Reply {
                block: "plan_words".to_string(),
                at: 7,
                version: 2,
            },
            Region::Talk { n: 2 },
        ];
        let other = item(3, false, &[], &[]);
        let some = items(vec![ended, open, other]);
        let followed = Listing {
            followed: true,
            ..Listing::default()
        };
        let said = list(&some, &followed, 0);
        let lines: Vec<&str> = said.lines().collect();
        assert_eq!(lines.len(), 3, "{said}");
        assert_eq!(lines[0], "script: 1 not ended (1 stuck); 1 merged.");
        assert!(
            lines[1].starts_with("#1 ") && lines[1].contains(", followed: merged"),
            "{said}"
        );
        assert!(
            lines[2].starts_with("#2 ") && lines[2].contains(", followed with 2 unread: "),
            "{said}"
        );
        // A list of everything not ended says nothing of what is followed: it is for what the works do.
        let all = list(&some, &Listing::default(), 0);
        assert_eq!(all.lines().count(), 4, "{all}");
        assert!(!all.contains("followed"), "{all}");
        let none = list(&items(vec![item(3, false, &[], &[])]), &followed, 0);
        assert_eq!(none, "No item that is followed.");
    }

    #[test]
    fn a_list_says_each_items_project_and_an_item_kept_before_projects_as_none() {
        let mut other = item(1, false, &[], &[]);
        other.project = Some("wf-agents".to_string());
        let mut kept = item(2, false, &[], &[]);
        kept.project = None;
        let said = list(&items(vec![other, kept]), &Listing::default(), 0);
        let lines: Vec<&str> = said.lines().collect();
        // Each project is counted on a line of its own, the one that names none first.
        assert_eq!(lines[0], "no project: 1 not ended (1 stuck).");
        assert_eq!(lines[1], "wf-agents: 1 not ended (1 stuck).");
        assert!(
            lines[2].starts_with("#1 (project wf-agents) \"item 1\" at level 1, W1 on trial: "),
            "{said}"
        );
        assert!(
            lines[3].starts_with("#2 (no project) \"item 2\" at level 1, W2 on trial: "),
            "{said}"
        );
    }

    #[test]
    fn a_change_is_read_as_item_kind_and_value_and_a_wrong_one_is_refused_saying_how() {
        let given: Vec<String> = [
            "12:title=Parse: the header",
            "#3:depends-on=#9",
            "4:cancel",
            "4:reopen",
            "5:tag=a",
            "#6:merged-outside=559",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        assert_eq!(
            changes(&given),
            Ok(vec![
                ChangeAsked::Title {
                    item: 12,
                    title: "Parse: the header".to_string()
                },
                ChangeAsked::DependsOn { item: 3, on: 9 },
                ChangeAsked::Cancel { item: 4 },
                ChangeAsked::Reopen { item: 4 },
                ChangeAsked::Tag {
                    item: 5,
                    tag: "a".to_string()
                },
                ChangeAsked::MergedOutside { item: 6, pull: 559 },
            ])
        );
        for wrong in [
            "3:merged-outside",
            "3:merged-outside=x",
            "3:merged-outside=#559",
            "title=x",
            "x:title=y",
            "3:depends-on=x",
            "3:cancel=now",
            "3:title",
            "3:frob",
        ] {
            let refused = changes(&[wrong.to_string()]).expect_err(wrong);
            assert!(
                refused.contains("A change is ITEM:KIND or ITEM:KIND=VALUE"),
                "{refused}"
            );
        }
    }

    #[test]
    fn what_an_item_continues_is_given_by_two_flags_and_changed_by_three_kinds() {
        assert_eq!(continues(None, None), None);
        assert_eq!(
            continues(Some("old".to_string()), None),
            Some(Continues::Branch {
                name: "old".to_string()
            })
        );
        assert_eq!(continues(None, Some(226)), Some(Continues::Pull { number: 226 }));
        let given: Vec<String> = [
            "3:continue-branch=work-226-0a1b2c3d",
            "#4:continue-pull=226",
            "5:no-longer-continues",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        assert_eq!(
            changes(&given),
            Ok(vec![
                ChangeAsked::Continues {
                    item: 3,
                    continues: Some(Continues::Branch {
                        name: "work-226-0a1b2c3d".to_string()
                    })
                },
                ChangeAsked::Continues {
                    item: 4,
                    continues: Some(Continues::Pull { number: 226 })
                },
                ChangeAsked::Continues {
                    item: 5,
                    continues: None
                },
            ])
        );
        for wrong in [
            "3:continue-branch",
            "3:continue-pull=x",
            "3:continue-pull",
            "3:no-longer-continues=x",
        ] {
            let refused = changes(&[wrong.to_string()]).expect_err(wrong);
            assert!(
                refused.contains("A change is ITEM:KIND or ITEM:KIND=VALUE"),
                "{refused}"
            );
        }
    }

    // The account an item runs under, and whether it stops before its merge, are changed by four kinds; the two that take
    // no value refuse one, and the one that takes an account refuses none. Fails where a kind is read as another or a
    // wrong one is taken.
    #[test]
    fn the_account_and_the_hold_of_an_item_are_changed_by_four_kinds() {
        let given: Vec<String> = [
            "3:account=gpt-2",
            "#4:no-account",
            "5:hold-before-merge",
            "6:no-hold-before-merge",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        assert_eq!(
            changes(&given),
            Ok(vec![
                ChangeAsked::Account {
                    item: 3,
                    account: Some("gpt-2".to_string())
                },
                ChangeAsked::Account { item: 4, account: None },
                ChangeAsked::HoldsBeforeMerge { item: 5, holds: true },
                ChangeAsked::HoldsBeforeMerge { item: 6, holds: false },
            ])
        );
        for wrong in [
            "3:account",
            "3:no-account=x",
            "3:hold-before-merge=yes",
            "3:no-hold-before-merge=x",
        ] {
            let refused = changes(&[wrong.to_string()]).expect_err(wrong);
            assert!(
                refused.contains("A change is ITEM:KIND or ITEM:KIND=VALUE"),
                "{refused}"
            );
        }
    }

    // An item's work is put first in its project's merge queue and taken back by two kinds that take no value, and each
    // change is said as what was done. Fails where a kind is read as another, a value is taken, or the two read alike.
    #[test]
    fn an_item_is_put_first_in_the_merge_queue_and_taken_back_by_two_kinds() {
        let given: Vec<String> = ["5:queue-first", "#6:no-queue-first"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(
            changes(&given),
            Ok(vec![
                ChangeAsked::QueueFirst { item: 5, first: true },
                ChangeAsked::QueueFirst { item: 6, first: false },
            ])
        );
        for wrong in ["5:queue-first=yes", "6:no-queue-first=x"] {
            let refused = changes(&[wrong.to_string()]).expect_err(wrong);
            assert!(
                refused.contains("A change is ITEM:KIND or ITEM:KIND=VALUE"),
                "{refused}"
            );
        }
        let said = |first, taken| changed(&[ChangeAsked::QueueFirst { item: 5, first }], &[taken], None);
        assert_ne!(said(true, true), said(false, true));
        assert_ne!(said(true, true), said(true, false));
        assert_ne!(said(false, true), said(false, false));
    }

    // A change that holds an item's work before its merge says whom the work then waits for: the owner, by name, and
    // the owner alone, since a session reads the line and would take `your` for itself. Fails where the line speaks of
    // `your` answer or leaves out who answers.
    #[test]
    fn a_hold_before_the_merge_says_the_work_waits_for_the_owners_answer_by_name() {
        let said = changed(&[ChangeAsked::HoldsBeforeMerge { item: 5, holds: true }], &[true], None);
        assert!(
            said.contains("the work waits for the owner's answer to the question it asks"),
            "{said}"
        );
        assert!(!said.contains("your"), "{said}");
    }

    // The lines of a list are bounded: whatever free text a clause holds, the line gives its first line cut to a
    // paragraph and where more is. Fails where a source of text enters a line whole, or the pointer is not a command
    // that runs: `show` takes the work's number bare.
    #[test]
    fn a_list_line_is_bounded_whatever_text_its_clause_holds() {
        let pointer = " (cut; more in `wf-agents show 1`)";
        for (source, now_of) in texted() {
            let base = listed_doing(now_of("Short.")).lines().nth(1).unwrap().chars().count();
            let said = listed_doing(now_of(&long_text()));
            let line = said.lines().nth(1).unwrap();
            assert!(line.contains(pointer), "{source}: {line}");
            assert!(
                line.chars().count() <= base + PARAGRAPH + 1 + pointer.chars().count(),
                "{source}: a line of {} characters, where its skeleton takes {base}",
                line.chars().count()
            );
            assert!(!said.contains(&"b".repeat(10)), "{source}: {line}");
        }
    }

    // A hundred lines of a list, each holding the longest text, stay a hundred bounded lines.
    #[test]
    fn a_list_of_a_hundred_items_with_long_texts_is_a_hundred_bounded_lines() {
        let one = |text: &str| {
            let mut one = item(1, false, &[], &[]);
            one.work.now = Now::Fault {
                words: text.to_string(),
            };
            one
        };
        let line = list(&items(vec![one("Short.")]), &Listing::default(), 0)
            .lines()
            .nth(1)
            .unwrap()
            .chars()
            .count();
        let many = items(
            (1..=LISTED as u64)
                .map(|n| {
                    let mut it = one(&long_text());
                    it.number = n;
                    it.work.number = n;
                    it
                })
                .collect(),
        );
        let said = list(&many, &Listing::default(), 0);
        let bound = LISTED * (line + 10 + PARAGRAPH + 50) + 200;
        assert!(
            said.chars().count() <= bound,
            "{} characters of a list",
            said.chars().count()
        );
    }

    // A paused item's line says who paused it and why, on the item's one line: a pause holds no item it waits for, as
    // only the engine's pause holds a work.
    #[test]
    fn a_paused_item_says_who_paused_it_and_why_on_one_line() {
        let said = listed_doing(Now::Paused {
            at: "plan".to_string(),
            by: Pauser::Engine,
            ran: true,
            why: Some("A round of it failed.".to_string()),
            actor: None,
            hold: None,
            goes_despite_hold: false,
        });
        assert!(
            said.contains("paused at plan by the engine. A round of it failed."),
            "{said}"
        );
        assert!(!said.contains("until #"), "{said}");
    }

    /// An item of this project in this state, with the work doing what it does in that state.
    fn in_state(number: u64, project: &str, state: State) -> Item {
        let mut it = item(number, false, &[], &["t"]);
        it.project = Some(project.to_string());
        it.work.state = state;
        it.work.now = match state {
            State::Merged => Now::Merged { time: None },
            State::Cancelled => Now::Cancelled { time: None },
            State::Completed => Now::Completed { time: None },
            _ => Now::Next {
                cell: "plan".to_string(),
            },
        };
        it
    }

    // The head of a list counts, for each project, the items that have not ended and the state of each, from the state the
    // engine gives; those that ended only where they are listed; and whichever items `from` leaves out.
    #[test]
    fn the_counts_say_each_project_by_state() {
        let some = items(vec![
            in_state(1, "a", State::Owner),
            in_state(2, "a", State::Running),
            in_state(3, "a", State::Paused),
            in_state(4, "b", State::NotStarted),
            in_state(5, "b", State::Merged),
            in_state(6, "a", State::Cancelled),
            in_state(7, "b", State::Calling),
        ]);
        let head = |listing: &Listing| list(&some, listing, 0).lines().take(2).collect::<Vec<_>>().join("|");
        let open = "a: 3 not ended (1 waiting for the owner, 1 running, 1 paused).|b: 2 not ended (1 waiting for calls, 1 not started).";
        assert_eq!(head(&Listing::default()), open);
        // Those that ended are counted where they are listed: with `--all`, and with `--followed`.
        let ended = "a: 3 not ended (1 waiting for the owner, 1 running, 1 paused); 1 cancelled.|b: 2 not ended (1 waiting for calls, 1 not started); 1 merged.";
        assert_eq!(
            head(&Listing {
                all: true,
                ..Listing::default()
            }),
            ended
        );
        let mut followed = some.clone();
        followed.items.iter_mut().for_each(|item| item.work.followed = true);
        assert_eq!(
            list(
                &followed,
                &Listing {
                    followed: true,
                    ..Listing::default()
                },
                0
            )
            .lines()
            .take(2)
            .collect::<Vec<_>>()
            .join("|"),
            ended
        );
        // Where the list begins changes none of it.
        assert_eq!(
            head(&Listing {
                from: Some(6),
                ..Listing::default()
            }),
            open
        );
        // What waits on the owner is said as the command line says it, to whoever plans the work.
        assert!(!open.contains("you"));
        // The tag chooses what is counted; the others are left out of it.
        let tagged = list(
            &some,
            &Listing {
                tag: Some("t".to_string()),
                ..Listing::default()
            },
            0,
        );
        assert_eq!(tagged.lines().take(2).collect::<Vec<_>>().join("|"), open);
    }

    /// Every state a work is in.
    const EVERY_STATE: [State; 15] = [
        State::Owner,
        State::Running,
        State::Calling,
        State::Items,
        State::Waiting,
        State::Idle,
        State::Paused,
        State::NotStarted,
        State::OnHold,
        State::OutOfScope,
        State::Stuck,
        State::Broken,
        State::Merged,
        State::Cancelled,
        State::Completed,
    ];

    // The words of every state are different from each other, and each state has a place of its own in a count.
    #[test]
    fn each_state_has_words_and_a_place_of_its_own_in_the_command_line() {
        let words: std::collections::BTreeSet<&str> = EVERY_STATE.iter().map(|state| state_words(*state)).collect();
        assert_eq!(words.len(), EVERY_STATE.len());
        let places: Vec<usize> = EVERY_STATE.iter().map(|state| state.place()).collect();
        assert_eq!(places, (0..EVERY_STATE.len()).collect::<Vec<_>>());
    }

    // What a line of the counts says of each state adds up to the items it counts as not ended, whichever states they
    // are in: no state is left out of the count. Fails where a state has no place in the count.
    #[test]
    fn the_counts_name_every_state_an_item_is_in() {
        let some = items(
            EVERY_STATE
                .iter()
                .enumerate()
                .flat_map(|(k, state)| (0..=k as u64).map(move |n| in_state(100 * k as u64 + n + 1, "a", *state)))
                .collect(),
        );
        let said = counts_said(&some.items.iter().collect::<Vec<_>>(), true);
        assert_eq!(said.len(), 1);
        let line = &said[0];
        let not_ended = line.split(" not ended").next().unwrap().trim_start_matches("a: ");
        let (inside, after) = line.split_once('(').unwrap().1.split_once(')').unwrap();
        let sum: usize = inside
            .split(", ")
            .map(|part| part.split(' ').next().unwrap().parse::<usize>().unwrap())
            .sum();
        assert_eq!(not_ended.parse::<usize>().unwrap(), sum, "{line}");
        // The ended are named after them, as many as each state's place in the list gives.
        let ended = |state| EVERY_STATE.iter().position(|s| *s == state).unwrap() + 1;
        let named = format!(
            "{} merged, {} cancelled, {} completed without changes",
            ended(State::Merged),
            ended(State::Cancelled),
            ended(State::Completed)
        );
        assert!(after.contains(&named), "{line}");
        for state in EVERY_STATE
            .iter()
            .filter(|s| !matches!(s, State::Merged | State::Cancelled | State::Completed))
        {
            assert!(inside.contains(state_words(*state)), "{line}");
        }
    }

    // A list of a project gives its items and counts alone, and says to go on in the same project.
    #[test]
    fn a_list_by_project_gives_that_projects_items_and_counts_and_goes_on_in_it() {
        let mut many: Vec<Item> = (1..=105).map(|n| in_state(n, "a", State::Running)).collect();
        many.push(in_state(106, "b", State::Running));
        let some = items(many);
        let by = Listing {
            project: Some("a".to_string()),
            tag: Some("t".to_string()),
            ..Listing::default()
        };
        let said = list(&some, &by, 0);
        assert_eq!(said.lines().next(), Some("a: 105 not ended (105 running)."));
        assert!(!said.contains("b: "), "{said}");
        assert!(!said.contains("#106"), "{said}");
        assert!(
            said.ends_with("And 5 more: wf-agents list --project a --tag t --from 101"),
            "{said}"
        );
        let none = Listing {
            project: Some("c".to_string()),
            ..Listing::default()
        };
        assert_eq!(list(&some, &none, 0), "No item that has not ended of the project c.");
    }
}
