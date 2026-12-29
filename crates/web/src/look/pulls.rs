//! The view of the asking work's project on its host: each open pull request, the smallest number first, with its
//! branch, the items that continue it and how long it has been still; then the branches on the host with no pull
//! request and no item, each with the commit it is at. The host was read once for the request, off the loop, before the
//! view was worked out ([`service::HostRead`]); what it could not say is said with why, never as none. Past the view's
//! room the lines end with the view that gives the rest: the pull requests after a number, or the branches after a name,
//! the branches given in the order of their names.
//!
//! An item continues a pull request where its work keeps it as its own, or the item says it continues it. A branch has
//! an item where it is the branch of a work the driver holds, or an item says it continues it.

use std::collections::BTreeSet;

use driver::Driver;
use serde_json::{Value, json};
use service::{HostBranch, OpenPull};
use store::Continues;

use super::{Said, ago, short};
use crate::ended::Shown;

/// Where a view of the host starts: the pull requests numbered above `after`, or only the branches named after
/// `after_branch`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct From {
    pub after: Option<u64>,
    pub after_branch: Option<String>,
}

/// A line of the view and, of a line that gives a pull request or a branch, the view that gives what follows it.
type Line = (String, Option<Value>);

/// What the view of the host gives, in at most the first of `room`'s bytes, the second being its bound.
pub(super) fn view(driver: &Driver, said: &Said<'_>, from: &From, room: (usize, usize)) -> String {
    let Some(project) = said.project else {
        return said.text("no_own_project", &[]);
    };
    let Some(read) = said.host.filter(|read| read.project == project) else {
        return said.text("host_unread", &[("project", project)]);
    };
    let own: Vec<Shown<'_>> = (driver.works())
        .filter(|listed| listed.item.project.as_deref() == Some(project))
        .filter_map(|listed| Shown::of(driver, &listed))
        .collect();
    let mut lines: Vec<Line> = Vec::new();
    let plain = |line: String| (line, None);
    let none = || plain(format!("- {}", said.text("none", &[])));
    // The branches the open pull requests are on; none known where the host could not say which are open.
    let mut pulled: Option<BTreeSet<&str>> = None;
    match &read.pulls {
        Err(why) if from.after_branch.is_none() => {
            lines.push(plain(said.text("pulls_unknown", &[("project", project), ("why", why)])));
        }
        Ok(None) if from.after_branch.is_none() => {
            lines.push(plain(said.text("pulls_without", &[("project", project)])));
        }
        // default: a view of the branches after a name leaves the pull section out, said or not.
        Err(_) | Ok(None) => {}
        Ok(Some(open)) => {
            pulled = Some(open.iter().map(|pull| pull.branch.as_str()).collect());
            if from.after_branch.is_none() {
                let mut open: Vec<&OpenPull> = (open.iter())
                    .filter(|pull| from.after.is_none_or(|after| pull.number > after))
                    .collect();
                open.sort_by_key(|pull| pull.number);
                let count = open.len().to_string();
                lines.push(plain(
                    said.text("pulls_head", &[("project", project), ("count", &count)]),
                ));
                if open.is_empty() {
                    lines.push(none());
                }
                for pull in open {
                    let next = json!({ "pulls": 0, "after": pull.number });
                    lines.push((pull_line(driver, said, &own, pull), Some(next)));
                }
            }
        }
    }
    match &read.branches {
        Err(why) => lines.push(plain(
            said.text("branches_unknown", &[("project", project), ("why", why)]),
        )),
        Ok(None) => lines.push(plain(said.text("branches_without", &[("project", project)]))),
        Ok(Some(branches)) => {
            let mut unowned: Vec<&HostBranch> = (branches.iter())
                .filter(|branch| (from.after_branch.as_deref()).is_none_or(|after| branch.name.as_str() > after))
                .filter(|branch| !has_item(driver, &own, branch))
                .filter(|branch| {
                    pulled
                        .as_ref()
                        .is_none_or(|pulled| !pulled.contains(branch.name.as_str()))
                })
                .collect();
            unowned.sort_by(|a, b| a.name.cmp(&b.name));
            let count = unowned.len().to_string();
            let head = match pulled {
                Some(_) => "branches_head",
                None => "branches_head_unknown_pulls",
            };
            lines.push(plain(said.text(head, &[("project", project), ("count", &count)])));
            if unowned.is_empty() {
                lines.push(none());
            }
            for branch in unowned {
                let commit = short(&branch.commit);
                let line = said.text("branch_line", &[("name", &branch.name), ("commit", commit)]);
                lines.push((line, Some(json!({ "pulls": 0, "after_branch": branch.name }))));
            }
        }
    }
    paged(said, &lines, room)
}

/// The lines whole where they fit in `room` bytes, and else as many as fit before the view that gives the rest, asked
/// after the last pull request or branch given. Where not even one fits, the request's other views having left the view
/// too little, or the bound being too small, the note says how many lines are left, as of a view with no part.
fn paged(said: &Said<'_>, lines: &[Line], (room, bound): (usize, usize)) -> String {
    let held = |given: usize| -> String { lines[..given].iter().map(|(line, _)| format!("{line}\n")).collect() };
    let whole: Vec<&str> = lines.iter().map(|(line, _)| line.as_str()).collect();
    let whole = whole.join("\n");
    if whole.len() <= room {
        return whole;
    }
    // The note after the first `given` lines, where one of them says what follows it.
    let note = |given: usize| {
        let next = lines[..given].iter().rev().find_map(|(_, next)| next.as_ref())?;
        let left = lines[given..].iter().filter(|(_, next)| next.is_some()).count();
        Some(said.text(
            "pulls_left",
            &[("count", &left.to_string()), ("ask", &next.to_string())],
        ))
    };
    let mut size = 0;
    let mut given = 0;
    let mut fits = 0;
    for (at, (line, next)) in lines.iter().enumerate() {
        size += line.len() + 1;
        if size > room {
            break;
        }
        // A page ends after a pull request or a branch, so that the view it asks for goes on past it.
        if next.is_some() && note(at + 1).is_some_and(|note| size + note.len() <= room) {
            fits = at + 1;
        }
        given = at + 1;
    }
    if let Some(note) = note(fits) {
        return format!("{}{note}", held(fits));
    }
    let name = match room < bound {
        true => "left_alone",
        false => "left_bound",
    };
    loop {
        let (count, bytes) = ((lines.len() - given).to_string(), room.to_string());
        let left = said.text(name, &[("count", &count), ("bytes", &bytes)]);
        let held = held(given);
        if held.len() + left.len() <= room || given == 0 {
            return format!("{held}{left}");
        }
        given -= 1;
    }
}

/// The line of an open pull request: its number, title and branch, how long the host has seen nothing happen to it,
/// and the items that continue it, each marked where its work has ended.
fn pull_line(driver: &Driver, said: &Said<'_>, own: &[Shown<'_>], pull: &OpenPull) -> String {
    let items: Vec<String> = (own.iter())
        .filter(|of| continues(of, pull.number) || works_branch(driver, pull, of.head().number))
        .map(|of| {
            let item = of.item();
            let named = said.named(item.number.0, &item.title, item.project.as_deref());
            match of.end() {
                Some(_) => said.text("pull_item_ended", &[("named", &named)]),
                None => named,
            }
        })
        .collect();
    let by = match items.is_empty() {
        true => said.text("pull_no_item", &[]),
        false => said.text("pull_by", &[("items", &items.join(", "))]),
    };
    let draft = match pull.draft {
        true => said.text("pull_draft", &[]),
        false => String::new(),
    };
    said.text(
        "pull_line",
        &[
            ("pull", &said.text("pull", &[("number", &pull.number.to_string())])),
            ("title", &pull.title),
            ("draft", &draft),
            ("branch", &pull.branch),
            ("ago", &ago(said.now.0.saturating_sub(pull.updated))),
            ("by", &by),
        ],
    )
}

/// Whether the item of the work continues the pull request of this number: its work keeps it as its own, or the item
/// says it continues it.
fn continues(of: &Shown<'_>, number: u64) -> bool {
    let kept_as_own = of.pull().is_some_and(|pull| pull.number == number);
    kept_as_own || of.item().continues == Some(Continues::Pull(number))
}

pub(super) fn works_branch(driver: &Driver, pull: &OpenPull, work: store::WorkNumber) -> bool {
    pull.own_main
        && pull.branch_work == Some(work)
        && driver
            .work(work)
            .is_some_and(|kept| driver::changes::placed(kept.flow, kept.work))
}

/// Whether the branch has an item: it is the branch of a work the driver holds, or an item of the project says it
/// continues it.
fn has_item(driver: &Driver, own: &[Shown<'_>], branch: &HostBranch) -> bool {
    let of_a_work = branch.work.is_some_and(|work| driver.work_listed(work).is_some());
    let continued =
        (own.iter()).any(|of| of.item().continues.as_ref() == Some(&Continues::Branch(branch.name.clone())));
    of_a_work || continued
}
