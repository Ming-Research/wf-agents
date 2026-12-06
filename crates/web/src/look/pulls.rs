//! The view of the asking work's project on its host: each open pull request, the smallest number first, with its
//! branch, the items that continue it and how long it has been still; then the branches on the host with no pull
//! request and no item, each with the commit it is at. The host was read once for the request, off the loop, before the
//! view was worked out ([`service::HostRead`]); what it could not say is said with why, never as none.
//!
//! An item continues a pull request where its work keeps it as its own, or the item says it continues it. A branch has
//! an item where it is the branch of a work the driver holds, or an item says it continues it.

use std::collections::BTreeSet;

use decide::Decision;
use driver::{Driver, Kept};
use service::{HostBranch, OpenPull};
use store::Continues;

use super::{Said, ago, fitted, short};
use crate::works::own_pull;

/// What the view of the host gives, in at most the first of `room`'s bytes, the second being its bound.
pub(super) fn view(driver: &Driver, said: &Said<'_>, room: (usize, usize)) -> String {
    let Some(project) = said.project else {
        return said.text("no_own_project", &[]);
    };
    let Some(read) = said.host.filter(|read| read.project == project) else {
        return said.text("host_unread", &[("project", project)]);
    };
    let own: Vec<Kept<'_>> = (driver.works())
        .filter(|kept| kept.item.project.as_deref() == Some(project))
        .collect();
    let mut lines = Vec::new();
    // The branches the open pull requests are on; none known where the host could not say which are open.
    let mut pulled: Option<BTreeSet<&str>> = None;
    match &read.pulls {
        Err(why) => lines.push(said.text("pulls_unknown", &[("project", project), ("why", why)])),
        Ok(None) => lines.push(said.text("pulls_without", &[("project", project)])),
        Ok(Some(open)) => {
            let count = open.len().to_string();
            lines.push(said.text("pulls_head", &[("project", project), ("count", &count)]));
            let mut open: Vec<&OpenPull> = open.iter().collect();
            open.sort_by_key(|pull| pull.number);
            if open.is_empty() {
                lines.push(format!("- {}", said.text("none", &[])));
            }
            for pull in &open {
                lines.push(pull_line(said, &own, pull));
            }
            pulled = Some(open.iter().map(|pull| pull.branch.as_str()).collect());
        }
    }
    match &read.branches {
        Err(why) => lines.push(said.text("branches_unknown", &[("project", project), ("why", why)])),
        Ok(None) => lines.push(said.text("branches_without", &[("project", project)])),
        Ok(Some(branches)) => {
            let unowned: Vec<&HostBranch> = (branches.iter())
                .filter(|branch| !has_item(driver, &own, branch))
                .filter(|branch| {
                    pulled
                        .as_ref()
                        .is_none_or(|pulled| !pulled.contains(branch.name.as_str()))
                })
                .collect();
            let count = unowned.len().to_string();
            let head = match pulled {
                Some(_) => "branches_head",
                None => "branches_head_unknown_pulls",
            };
            lines.push(said.text(head, &[("project", project), ("count", &count)]));
            if unowned.is_empty() {
                lines.push(format!("- {}", said.text("none", &[])));
            }
            for branch in unowned {
                let commit = short(&branch.commit);
                lines.push(said.text("branch_line", &[("name", &branch.name), ("commit", commit)]));
            }
        }
    }
    fitted(said, &lines, room)
}

/// The line of an open pull request: its number, title and branch, how long the host has seen nothing happen to it,
/// and the items that continue it, each marked where its work has ended.
fn pull_line(said: &Said<'_>, own: &[Kept<'_>], pull: &OpenPull) -> String {
    let items: Vec<String> = (own.iter())
        .filter(|kept| continues(kept, pull.number))
        .map(|kept| {
            let named = said.named(kept.item.number.0, &kept.item.title, kept.item.project.as_deref());
            match kept.decision() {
                Decision::Ended(_) => said.text("pull_item_ended", &[("named", &named)]),
                _ => named,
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
fn continues(kept: &Kept<'_>, number: u64) -> bool {
    let kept_as_own = own_pull(kept.work).is_some_and(|pull| pull.number == number);
    kept_as_own || kept.item.continues == Some(Continues::Pull(number))
}

/// Whether the branch has an item: it is the branch of a work the driver holds, or an item of the project says it
/// continues it.
fn has_item(driver: &Driver, own: &[Kept<'_>], branch: &HostBranch) -> bool {
    let of_a_work = branch.work.is_some_and(|work| driver.work(work).is_some());
    let continued =
        (own.iter()).any(|kept| kept.item.continues.as_ref() == Some(&Continues::Branch(branch.name.clone())));
    of_a_work || continued
}
