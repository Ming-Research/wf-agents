//! The directory of a work that follows main (decision a-work-that-follows-main-has-no-branch). Such a work has no
//! branch: the act `place` makes its directory at the head of main on no branch ([`git::place_on_main`]), and before
//! each new run of a cell on a line that follows main the agents' carrier moves the directory to the head of main the
//! engine keeps, with no merge and no commit ([`follow`]). A branch that took main in would gain a merge commit each
//! time main moved, for as long as the work runs.
//!
//! The head of main is the one the engine keeps in the work's records: the latest version of the block the watch of
//! main writes ([`crate::acts::MAIN`]) as the run's first round began, read back by the block's words. A later round of
//! the run, entered for the results of its calls, works on the same commit, whatever main did since. The watch fetches
//! main, so the move fetches nothing of its own.
//!
//! The directory is changed by nothing but the engine: the lines that follow main only read, and are refused git's
//! commands that change the repository. So the engine keeps, beside the directory, the commit it last put the directory
//! at ([`kept_at`]), and starts git to move it only where the head of main is another commit: a run that main did not
//! move ahead of starts no program for it. A stop between the move and what is kept moves the directory again at the
//! next round, to the same commit.

use std::path::PathBuf;

use decide::{BlockId, RunId};
use flow::agents::fill;
use flow::{Block, Compiled, Kind};
use work::Work;

use crate::git::{self, Place};
use crate::settings::Project;

/// The act that makes the directory of a work that follows main.
pub(crate) const PLACE: &str = "place";

/// The acts that work on a work's branch, which a work that follows main has none of.
const ON_A_BRANCH: [&str; 11] = [
    "start",
    "ahead",
    "precheck",
    "check",
    "mergeable",
    "enter",
    "reach",
    "landable",
    "merge",
    "check_completion",
    "complete_unchanged",
];

/// Where the engine keeps the commit it last put the directory of a work that follows main at: a file beside the
/// directory, named after it, as the checkouts of the work's checks are.
pub(crate) fn kept_at(place: &Place) -> PathBuf {
    let mut at = place.dir.clone().into_os_string();
    at.push(".at");
    PathBuf::from(at)
}

/// The commit the engine last put the work's directory at ([`kept_at`]); none where it has kept none.
async fn kept(place: &Place) -> Result<Option<String>, String> {
    let at = kept_at(place);
    match tokio::fs::read_to_string(&at).await {
        Ok(commit) => Ok(Some(commit.trim().to_string())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{}: {e}", at.display())),
    }
}

/// Keeps the commit the engine put the work's directory at ([`kept_at`]), written whole or not at all, so that a stop
/// in the middle leaves no file that names part of a commit.
pub(crate) async fn keep(place: &Place, commit: &str) -> Result<(), String> {
    let at = kept_at(place);
    let writing = at.with_extension("at.part");
    tokio::fs::write(&writing, commit)
        .await
        .map_err(|e| format!("{}: {e}", writing.display()))?;
    tokio::fs::rename(&writing, &at)
        .await
        .map_err(|e| format!("{}: {e}", at.display()))
}

/// The flow's block that the watch of main writes, with its definition; none where the flow has none.
pub(crate) fn main_block(flow: &Compiled) -> Option<(&BlockId, &Block)> {
    (flow.blocks.iter()).find(|(_, block)| block.writers.outside.as_deref() == Some(crate::acts::MAIN))
}

/// The head of main a content of the block of main says, read back by the block's words, `{main}` filled with the name
/// of the main branch: a whole id of a commit, and none where the content gives none.
pub(crate) fn head_in(content: &str, words: &str, main: &str) -> Option<String> {
    let (before, after) = words.split_once("{head}")?;
    let (before, after) = (fill(before, &[("main", main)]), fill(after, &[("main", main)]));
    let head = content.strip_prefix(before.as_str())?.strip_suffix(after.as_str())?;
    git::is_an_id(head).then(|| head.to_string())
}

/// The head of main the rounds of the run are to see: what the latest version of the flow's block of main says, of the
/// versions written before the run's first round began, the main branch being named `main`. None where the flow has no
/// such block or the work has no version of it yet: the directory then stays where `place` made it or the engine last
/// put it, at the newest head the engine knew of. Why where that version gives no commit.
pub(crate) fn head_of_main(flow: &Compiled, work: &Work, run: RunId, main: &str) -> Result<Option<String>, String> {
    let Some((block, declared)) = main_block(flow) else {
        return Ok(None);
    };
    let began = work::sessions::start(work, run, 1);
    let Some(latest) = decide::latest_version(&work.records, block, Some(began)) else {
        return Ok(None);
    };
    let content = (work.content(block, latest)?)
        .ok_or_else(|| format!("no content is kept of the version of {block} the run is to see"))?;
    let words = (declared.writes.get(driver::TEXT))
        .ok_or_else(|| format!("the block {block} gives no words that say the head of main"))?;
    match head_in(&content, words, main) {
        Some(head) => Ok(Some(head)),
        None => Err(format!(
            "the block {block} says {content:?}, which gives no commit of main by its words"
        )),
    }
}

/// Moves the work's directory to the head of main the run is to see ([`head_of_main`]), before a round of the run of a
/// cell on a line that follows main; gives whether it moved it. Nothing is done where the head is not known yet, or is
/// the commit the engine last put the directory at.
pub(crate) async fn follow(
    project: &Project,
    place: &Place,
    (flow, work, run): (&Compiled, &Work, RunId),
) -> Result<bool, String> {
    match head_of_main(flow, work, run, &project.main)? {
        Some(head) => moved(project, place, &head).await,
        None => Ok(false),
    }
}

/// Puts the work's directory at `head`, a commit of main, where the engine did not put it there last ([`kept_at`]), and
/// gives whether it did. The repository's configuration is refused first, as before every act, since a checkout runs
/// the filters it names; then the directory is put at the head with no merge, no commit and no branch
/// ([`git::move_to`]), and the head is kept. Where the engine put it there last, no program is started.
pub(crate) async fn moved(project: &Project, place: &Place, head: &str) -> Result<bool, String> {
    if kept(place).await?.as_deref() == Some(head) {
        return Ok(false);
    }
    git::configuration(project, place).await?;
    git::move_to(place, head).await?;
    keep(place, head).await?;
    Ok(true)
}

/// What is wrong with a flow for the directory that follows main, each in words with the flow. Where a cell of it is
/// the act `place` or is on a line that follows main, its work follows main: it has a cell of `place`, which makes the
/// work's directory; every agent cell of it is on a line that follows main and only reads, and none takes main in by a
/// merge (`takes_main`); it has no cell of an act that works on a branch (`start`, `check`, `mergeable`, `merge`) and
/// no block of the work's head; and it has a block of main whose words give the head back, which the directory is moved
/// to. A flow with any of these is not run with the real carriers ([`crate::acts::faults`]).
pub(crate) fn faults(flow: &Compiled) -> Vec<String> {
    let placing = flow.cells.iter().any(|cell| cell.act.as_deref() == Some(PLACE));
    if !placing && !crate::branch::follows_main(flow) {
        return Vec::new();
    }
    let at = format!("the flow {}, whose work follows main", flow.name);
    let mut faults = Vec::new();
    if !placing {
        faults.push(format!(
            "{at}: no cell of it is the act {PLACE}, which makes the work's directory"
        ));
    }
    for cell in &flow.cells {
        let id = &cell.id;
        if let Some(act) = cell.act.as_deref().filter(|act| ON_A_BRANCH.contains(act)) {
            faults.push(format!("{at}: its cell {id} is the act {act}, which works on a branch"));
        }
        if cell.kind == Kind::Agent && !(cell.follows_main && cell.reads_only) {
            faults.push(format!(
                "{at}: its cell {id} is on a line that does not both follow main and only read"
            ));
        }
        if cell.takes_main {
            faults.push(format!(
                "{at}: its cell {id} takes main in by a merge, and the work has no branch to merge it into"
            ));
        }
    }
    if (flow.blocks.values()).any(|block| block.writers.outside.as_deref() == Some(crate::head::HEAD)) {
        faults.push(format!(
            "{at}: it has a block of the work's head, which is read on the work's branch"
        ));
    }
    let head = "0123456789abcdef0123456789abcdef01234567";
    match main_block(flow).map(|(_, block)| block.writes.get(driver::TEXT)) {
        None => faults.push(format!(
            "{at}: it has no block of main, whose head the work's directory is moved to"
        )),
        Some(words) => {
            let said = |words: &str| fill(words, &[("main", "main"), ("head", head)]);
            let read = words.and_then(|words| head_in(&said(words), words, "main"));
            if read.as_deref() != Some(head) {
                faults.push(format!(
                    "{at}: the words of its block of main do not give back the head, which the work's directory is \
                     moved to"
                ));
            }
        }
    }
    faults
}

#[cfg(test)]
mod tests;
