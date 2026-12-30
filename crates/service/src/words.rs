//! What stops the loop, and why something asked of it was refused, in plain words for the owner's interface and the
//! command line alike, so that both say a thing the same way.

use std::fmt;

use decide::End;
use driver::{Crowded, Failed, NotMade, Placing, Unchangeable};
use store::{Continues, ItemNumber};

use crate::{Fault, Missing, PullNot, PullNotMerged, Refusal};

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Fault::Driver(fault) => f.write_str(&driver_fault(fault)),
            Fault::Clock(words) => write!(f, "the clock cannot be read: {words}"),
            Fault::Answer { work, failed } => {
                let failed = failed_words(failed);
                write!(
                    f,
                    "what was said to have come of something to be done for {work}: {failed}"
                )
            }
            Fault::ForkEndNotKept { work, run, round, n } => {
                write!(
                    f,
                    "the end of fork {n} of round {round} of run {} of {work} was not saved",
                    run.0
                )
            }
            Fault::Stray { todo, missing } => {
                let what = match missing {
                    Missing::Work => "a work it does not hold".to_string(),
                    Missing::Flow(flow) => format!("the flow {flow}, which it was not given"),
                    Missing::Cell(cell) => format!("the cell {cell}, which its flow does not have"),
                    Missing::Run(run) => format!("run {}, which never started", run.0),
                    Missing::Given(run) => format!("a round under way of run {} that was given nothing", run.0),
                    Missing::Halt(halt) => format!("halt {}, which was never made", halt.0),
                    Missing::Records(why) => format!("a work that cannot be read: {why}"),
                };
                write!(
                    f,
                    "the driver gave something to be done for {} that names {what}",
                    todo.work
                )
            }
        }
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refusal::Failed(Failed::Stopped { fault, kept }) => {
                let stopped = sentence(&format!("the engine stopped: {}", driver_fault(fault)));
                let kept = if *kept {
                    "What you asked was kept: do not give it again."
                } else {
                    "What you asked was not kept: give it again once the engine runs."
                };
                write!(f, "{stopped} {kept}")
            }
            Refusal::Failed(failed) => f.write_str(&sentence(&failed_words(failed))),
            Refusal::ItemAnswerNeedsOwner => {
                f.write_str("The owner answers the question in the item's talk, or the overseer for them.")
            }
            Refusal::ItemAnswerNeedsWhy => {
                f.write_str("The overseer answers it with why, such as where the owner said to.")
            }
            Refusal::ItemAnswerStartsTheItem => {
                f.write_str("Its answer acts on whether the item starts, which the owner alone decides.")
            }
            Refusal::EndRoundNeedsOwner => f.write_str("The owner ends a round, or the overseer for them."),
            Refusal::EndRoundNeedsWhy => f.write_str("A round is ended with why."),
            Refusal::NoAgentRound(work) => write!(
                f,
                "{work} has no round of an agent under way: only such a round is ended, not an act of the engine's, a \
                 check or a merge."
            ),
            Refusal::CancelMeasureNeedsOwner => {
                f.write_str("The owner cancels a measurement, or the overseer for them.")
            }
            Refusal::CancelMeasureNeedsWhy => f.write_str("A measurement is cancelled with why."),
            Refusal::NoMeasurement(call, asked) if asked.is_empty() => write!(
                f,
                "Halt {halt} is no call of the tests under way that measures anything.",
                halt = call.0
            ),
            Refusal::NoMeasurement(call, asked) => write!(
                f,
                "Halt {halt} measures no such measurement: it measures {asked}.",
                halt = call.0,
                asked = asked.join("; ")
            ),
            Refusal::SeveralMeasurements(asked) => write!(
                f,
                "The call measures it more than once: say which with --place. {asked}.",
                asked = asked.join("; ")
            ),
            Refusal::MeasurementEnded => {
                f.write_str("The measurement came to its end: nothing of it is left to cancel.")
            }
            Refusal::NotAtItsLimit(halt) => {
                write!(
                    f,
                    "Halt {halt} is no run at its limit, which is all that is let go on.",
                    halt = halt.0
                )
            }
            Refusal::NotKept(why) => f.write_str(&sentence(&format!("no account was added: {why}"))),
            Refusal::Closed(why) => f.write_str(&sentence(&format!("no account can be added or taken: {why}"))),
            Refusal::AtFault(work) => write!(
                f,
                "{work} is held at fault: nothing more is decided of it, and what was asked was not kept."
            ),
            Refusal::TooLong { bytes, most } => write!(
                f,
                "The words are {bytes} bytes, more than the {most} an architect is told at once: say what was done or \
                 why not in fewer words."
            ),
            // One change asked is refused in its own words; of several, each refused is named by its place, and none was
            // made, as the driver's refusals are.
            Refusal::PullNotMerged { asked: 1, refused } if refused.len() == 1 => {
                f.write_str(&sentence(&pull_not_merged_words(&refused[0])))
            }
            Refusal::PullNotMerged { refused, .. } => {
                let said: Vec<String> = (refused.iter())
                    .map(|refused| format!("change {}: {}", refused.at + 1, pull_not_merged_words(refused)))
                    .collect();
                f.write_str(&sentence(&format!(
                    "{}; so none of the changes was made",
                    said.join("; ")
                )))
            }
            Refusal::Settings(why) => f.write_str(&sentence(&format!("the settings were not put in force: {why}"))),
            Refusal::Gone => f.write_str("The engine is not running."),
        }
    }
}

/// Why a pull request is not taken as ending an item as merged outside the engine, as a clause.
fn pull_not_merged_words(refused: &PullNotMerged) -> String {
    let PullNotMerged { item, pull, why, .. } = refused;
    match why {
        PullNot::NoProject => format!(
            "{item} belongs to no project, so no host can say whether pull request {pull} is merged: it was not ended \
             as merged outside the engine"
        ),
        PullNot::NotMerged(why) => format!(
            "pull request {pull} is not merged into the main of the project of {item}, so it was not ended as merged \
             outside the engine: {why}"
        ),
        PullNot::Unasked {
            why,
            after: Some(seconds),
        } => format!(
            "pull request {pull} was not checked, because the host could not answer for now ({why}), so {item} was \
             not ended as merged outside the engine: ask again in {seconds} seconds"
        ),
        PullNot::Unasked { why, after: None } => format!(
            "pull request {pull} could not be checked ({why}), so {item} was not ended as merged outside the engine"
        ),
    }
}

/// Why a pull request is not taken as merged, as the architect's batch is told.
pub(crate) fn pull_why(why: &PullNot) -> String {
    match why {
        PullNot::NoProject => "it belongs to no project".to_string(),
        PullNot::NotMerged(why) => why.clone(),
        PullNot::Unasked {
            why,
            after: Some(seconds),
        } => format!("the host could not answer for now ({why}): ask again in {seconds} seconds"),
        PullNot::Unasked { why, after: None } => format!("the host could not be asked ({why})"),
    }
}

/// Why the driver did not do what it was asked, as a clause.
pub fn failed_words(failed: &Failed) -> String {
    match failed {
        Failed::NoSuchItem(item) => format!("there is no item {item}"),
        // One change asked is refused in its own words; of several, each refused is named by its place, and none was
        // made.
        Failed::NotChanged { asked: 1, refused } if refused.len() == 1 => why_not_made(&refused[0]),
        Failed::NotChanged { refused, .. } => {
            let said: Vec<String> = (refused.iter())
                .map(|refused| format!("change {}: {}", refused.at + 1, why_not_made(refused)))
                .collect();
            format!("{}; so none of the changes was made", said.join("; "))
        }
        Failed::Crowded(_) | Failed::Detour(_) | Failed::NotMain(_) | Failed::Orphaned(_) | Failed::Several(_) => {
            format!("{}; so nothing was changed", act_parts(failed).join("; "))
        }
        Failed::BlankTitle => blank_title().to_string(),
        Failed::ScopeIsTheOwners => {
            "only the owner, or a session on their word, opens and closes items in the running \
            scope: an architect orders its items and puts them on hold"
                .to_string()
        }
        Failed::BadTag(tag) => bad_tag(tag),
        Failed::BadContinues(continues) => bad_continues(continues),
        Failed::NoStart(flow) => no_start(flow),
        Failed::NoPlace(placing) => no_place(placing),
        Failed::WrongLevel {
            flow,
            asked,
            root_level,
        } => format!(
            "an item on the flow {flow}, whose items stand at a root, is at level {root_level} \
             (items.root_level in the settings), and level {asked} is another: leave the level out or give \
             {root_level}"
        ),
        Failed::NoSuchWork(work) => format!("there is no work {work}"),
        Failed::Unreadable { work, fault } => format!("the records of {work} cannot be read: {}", driver_fault(fault)),
        Failed::NoSuchFlow(flow) => format!("there is no flow named {flow}"),
        // Said in the words beside the flow, which the driver filled as it refused ([`driver::refused_clause`]).
        Failed::Refused { said, .. } => said.clone(),
        Failed::Unsaved(fault) => format!(
            "the store did not take it: {}. What was asked was not kept",
            store_fault_words(fault)
        ),
        Failed::AnswerNoticeRefused { work, why } => {
            format!("the choice could not be sent to {work}: {why}. The answer was not kept")
        }
        Failed::Stopped { fault, .. } => format!("the engine stopped: {}", driver_fault(fault)),
        Failed::AccountName(why) => why.clone(),
        Failed::NameInUse { name, program } => {
            format!("an account named {name} is added already, for {program}: give the new one another name")
        }
        Failed::NoSuchAccount(name) => format!("there is no account named {name}"),
        Failed::UsageCeiling(why) => why.clone(),
        Failed::ProgramCannotRun { name, program } => format!(
            "{name} was added for {program}, which the settings give no table [agents.programs.{program}]: no round \
             would run under it, so it is not taken; write the table in the settings first"
        ),
        Failed::RemovingInUse(name) => {
            format!("the agents run under {name}: take another account first, then remove it")
        }
        Failed::NoArchitect(project) => {
            format!(
                "the project {project} has no architect to tell: none of its works keeps what its architect is told"
            )
        }
        Failed::NotRead { after, latest } => format!(
            "the words say the overseer read the project's messages up to message {after}, but the latest is {latest}"
        ),
        Failed::Pinned { name, items } => {
            let items: Vec<String> = items.iter().map(ToString::to_string).collect();
            format!(
                "{name} is the account of {}, whose work has not ended: put it at another account or none first, \
                 then remove it",
                items.join(", ")
            )
        }
    }
}

/// Each way an act, an item added or changes asked together, leaves the items wrong, each as a clause, in the order the
/// driver found them: of the one it was refused for, or of each of several.
fn act_parts(failed: &Failed) -> Vec<String> {
    match failed {
        Failed::Crowded(crowded) => (crowded.iter())
            .map(|crowded| {
                let item = match crowded.item {
                    Some(item) => item.to_string(),
                    None => "the new item".to_string(),
                };
                format!(
                    "{item} would have {} open children, more than {} ({}): group some of them under a deliver \
                     item first",
                    crowded.children, crowded.limit, CHILDREN_MAX
                )
            })
            .collect(),
        Failed::Detour(detours) => (detours.iter())
            .map(|detour| {
                format!(
                    "{of} would stand under {main} by its main dependency, but {main} reaches {of} through \
                     {through}, which depends on {of} too: make the dependency of {through} on {of} the main one",
                    of = detour.of,
                    main = detour.main,
                    through = detour.through
                )
            })
            .collect(),
        Failed::NotMain(not_main) => (not_main.iter())
            .map(|not| {
                let instead = match not.instead {
                    Some(instead) => format!("the dependency of {instead} on it"),
                    None => "none, as no item would depend on it".to_string(),
                };
                format!(
                    "the dependency of {asked} on {of} would not be its main one: {asked} would no longer depend on \
                     {of}; or {asked} would be of another project beside an item of {of}'s own that depends on it; or \
                     {asked} would be cancelled beside an item of {of}'s project that depends on it and is not; and \
                     the main one would be {instead}",
                    of = not.of,
                    asked = not.asked,
                )
            })
            .collect(),
        Failed::Orphaned(orphans) => (orphans.iter())
            .map(|orphan| {
                let depending = if orphan.unfinished {
                    "no item of its own project that has not ended depending on it"
                } else {
                    "no item of its own project depending on it"
                };
                match orphan.item {
                    Some(item) => format!(
                        "{item} would stand at a root of the tree, with {depending}: in the same change, make an item \
                         of its project depend on it (PARENT:depends-on={})",
                        item.0
                    ),
                    None => format!(
                        "the new item would stand at a root of the tree, with {depending}: add it under an item of \
                         its own project that waits for it (--under)"
                    ),
                }
            })
            .collect(),
        Failed::Several(several) => several.iter().flat_map(act_parts).collect(),
        // default: only the failures above are an act's leaving the items wrong, and the callers pass no other.
        _ => Vec::new(),
    }
}

/// The key of the installation's settings that holds how many open children an act may leave an item with.
const CHILDREN_MAX: &str = "items.children_max";

/// The key of the installation's settings past which an act that leaves an item with more open children is warned of.
const CHILDREN_WARN: &str = "items.children_warn";

/// What is said of each item whose main dependency moved between these: the item it was drawn under and the one it is
/// drawn under now. An item that had none is not said.
pub(crate) fn moved_mains(was: &store::Mains, is: &store::Mains) -> Vec<String> {
    (was.iter())
        .filter_map(|(item, before)| {
            let now = is.get(item)?;
            (now != before).then(|| format!("{item} is now drawn under {now}, not under {before}."))
        })
        .collect()
}

/// What an act that was done says of an item it left with more open children than the warning, as a sentence.
pub fn crowded_words(crowded: &Crowded) -> String {
    let item = crowded
        .item
        // default: `Crowded::item` is `None` only for the item an act adds, which has no number yet, so "The new item"
        // is true.
        .map_or_else(|| "The new item".to_string(), |item| item.to_string());
    format!(
        "{item} has {} open children now, more than {} ({CHILDREN_WARN}): group some of them under a deliver item.",
        crowded.children, crowded.limit
    )
}

/// Why an item is refused for the place it was added at, as a clause.
fn no_place(placing: &Placing) -> String {
    match placing {
        Placing::Nowhere => {
            "an item is added under the item of its own project that waits for it (--under), or, where \
                             its project has no root yet, as the root of the project (--root): say which"
                .to_string()
        }
        Placing::UnderAndRoot => "an item added under an item (--under) is no root (--root): say only one".to_string(),
        Placing::NotARoot(flow) => format!(
            "a root is an item on a flow whose items stand at a root (root = architect or batch in its flow.toml), and flow {flow} \
             says no such thing: add the item under the item of its own project that waits for it (--under)"
        ),
        Placing::HasRoot { project, root } => format!(
            "project {project} has its root already, {root}, for this role. Add ordinary work under the architect or under an \
             item below it (--under), on a flow whose items do not stand at a root"
        ),
    }
}

/// Why a title of no words is refused, as a clause.
fn blank_title() -> &'static str {
    "a title says what the item is to deliver, and one of no words says nothing: give it words"
}

/// Why a tag is refused, as a clause.
fn bad_tag(tag: &str) -> String {
    format!(
        "{tag:?} is no tag: a tag is a name of 1 to {} characters with no space and no comma",
        driver::changes::TAG_CHARS
    )
}

/// Why what an item was to continue is refused, as a clause.
fn bad_continues(continues: &Continues) -> String {
    match continues {
        Continues::Branch(name) => format!(
            "{name:?} is no branch an item may continue: a branch name is not empty, begins with no dash or \
             slash, ends with no dot or slash, has no part between slashes that begins with a dot or ends with \
             `.lock`, and holds no space, control character, `..`, `//`, `@{{` or any of ~ ^ : ? * [ \\"
        ),
        Continues::Pull(number) => format!("{number} is no pull request an item may continue: its number is 1 or more"),
    }
}

/// Why an item whose flow has nothing that starts a work may continue nothing, as a clause.
fn no_start(flow: &str) -> String {
    format!(
        "the flow {flow} has no cell that starts a work, so nothing would read what the item continues: leave it out"
    )
}

/// Items by number, in words: `#3`, `#3 and #5`, `#3, #5 and #9`.
fn items(numbers: &[ItemNumber]) -> String {
    let named: Vec<String> = numbers.iter().map(|n| n.to_string()).collect();
    match named.as_slice() {
        [] => "no item".to_string(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// Why a change was refused, as a clause.
fn why_not_made(refused: &NotMade) -> String {
    match &refused.why {
        driver::changes::Refused::NoSuchItem(item) => format!("there is no item {item}"),
        driver::changes::Refused::BlankTitle => blank_title().to_string(),
        driver::changes::Refused::BadTag(tag) => bad_tag(tag),
        driver::changes::Refused::BadContinues(continues) => bad_continues(continues),
        driver::changes::Refused::NoStart => format!(
            "the flow of the work of {item} has no cell that starts a work, so nothing would read what the item \
             continues: leave it out",
            item = refused.item
        ),
        driver::changes::Refused::BadPull => "a pull request that ended an item has a number above 0".to_string(),
        driver::changes::Refused::BlankHold => format!(
            "a hold says why, for whoever lets {item} go on: give a reason with words",
            item = refused.item
        ),
        driver::changes::Refused::Unchangeable(why) => unchangeable_words(refused.item, why),
    }
}

/// Why an item may not be changed so, as a clause.
fn unchangeable_words(item: ItemNumber, why: &Unchangeable) -> String {
    match why {
        Unchangeable::Ended(End::Merged) => {
            format!("{item} has merged: an item that has ended takes no change, and is what it ended as")
        }
        Unchangeable::Ended(End::Completed) => format!("{item} completed without changes and takes no change"),
        Unchangeable::Ended(End::Cancelled) => format!(
            "{item} is cancelled: an item that has ended takes no change, and is what it ended as; reopen it first"
        ),
        Unchangeable::Ended(End::MergedOutside) => format!(
            "{item} was ended as merged outside the engine: an item that has ended takes no change, and is what it \
             ended as"
        ),
        Unchangeable::MergeUnderWay => format!(
            "the merge of the work of {item} is under way and counts if it lands, so it is not cancelled now: cancel \
             again if the work does not merge"
        ),
        Unchangeable::MergeInDoubt => format!(
            "the engine sent the request to merge the work of {item} and does not know whether it landed: the merge may \
             be on main, so the work is not cancelled now. Its next round of the merge asks GitHub what became of \
             the request, so let the work go on; to keep it from merging, close its pull request on GitHub first, let the \
             work go on so that the merge reads that, and cancel it then"
        ),
        Unchangeable::Merging(on) => format!(
            "the work of {item} is merging, and a merged item depends on nothing that has not ended: {item} cannot \
             depend on {on}, which has not ended"
        ),
        Unchangeable::Placed => format!(
            "the work of {item} has made its branch, and what an item continues changes only until its work's \
             branch is made: the branch was made from it"
        ),
        Unchangeable::Circle(way) if way.len() == 1 => format!("{item} cannot depend on itself"),
        Unchangeable::Circle(way) => {
            let way: Vec<String> = way.iter().map(|on| on.to_string()).collect();
            format!(
                "{item} cannot depend on {}, which depends on it already: {}",
                way[0],
                way.join(" depends on ")
            )
        }
        Unchangeable::NotDependent(on) | Unchangeable::MainNotDependent { on, reversed: false } => {
            format!("{item} does not depend on {on}")
        }
        Unchangeable::MainNotDependent { on, reversed: true } => {
            format!("{item} does not depend on {on}; {on} depends on {item}, so `main` is set on {on}, to {item}")
        }
        Unchangeable::NotTagged(tag) => format!("{item} does not carry the tag {tag}"),
        Unchangeable::MergedDependants(merged) => format!(
            "{} merged depending on {item}, and a merged item depends on nothing that has not ended",
            items(merged)
        ),
        Unchangeable::MergingDependants(merging) => {
            let (depend, works, they) = match merging.len() {
                1 => ("depends", "its work is", "it merges"),
                _ => ("depend", "their works are", "they merge"),
            };
            format!(
                "{} {depend} on {item}, and {works} merging: a merged item depends on nothing that has not ended, \
                 so {item} is not reopened until {they}",
                items(merging)
            )
        }
        Unchangeable::NotCancelled => format!("{item} is not cancelled: only a cancelled item is reopened"),
        Unchangeable::LettingGo => {
            format!("the cancel of {item} is still letting go of what its work held: reopen it once that is done")
        }
        Unchangeable::RootLevel(level) => format!(
            "{item} stands at a root of its project, and an item there is at level {level} \
             (items.root_level in the settings), so it is put at no other level"
        ),
        Unchangeable::NotHeld => format!(
            "{item} was not put on hold itself: an item on hold only with the items that depend on it goes on once one \
             of them does"
        ),
        Unchangeable::NotAmong(on) => format!("{item} does not depend on {on}, so {on} has no place in its order"),
        Unchangeable::NotTheLayer { missing, extra, twice } => {
            let mut faults = Vec::new();
            if !missing.is_empty() {
                faults.push(format!("it leaves out {}, which {item} depends on", items(missing)));
            }
            if !extra.is_empty() {
                let be = if extra.len() == 1 { "is" } else { "are" };
                faults.push(format!(
                    "{} {be} not among the items {item} depends on that have not ended",
                    items(extra)
                ));
            }
            if !twice.is_empty() {
                faults.push(format!("it names {} more than once", items(twice)));
            }
            format!(
                "the order of {item}'s layer names each item {item} depends on that has not ended, once: {}",
                faults.join("; ")
            )
        }
    }
}

/// What stopped the driver, as a clause.
fn driver_fault(fault: &driver::Fault) -> String {
    use driver::Fault as F;
    match fault {
        F::Store(fault) => format!("the store failed: {}", store_fault_words(fault)),
        F::RequiredEntryRefused { work, why } => format!("{work} refused a required entry: {why}"),
        F::FlowTwice(flow) => format!("two of the flows are named {flow}"),
        F::NotDependencies { flow, block } => format!(
            "the block {block} of the flow {flow} is written by the source {}, but is no choice of {} and {} that no cell \
             writes",
            driver::DEPENDENCIES,
            driver::WAITING,
            driver::MERGED,
        ),
        F::DependenciesTwice { flow } => format!(
            "more than one block of the flow {flow} is written by the source {}",
            driver::DEPENDENCIES
        ),
        F::NotLot { flow, block } => format!(
            "the block {block} of the flow {flow} is written by the source {}, but is a choice, is written by a cell, or \
             its text does not hold {{{}}} once with a between to split by",
            driver::lot::LOT,
            driver::lot::WORKS,
        ),
        F::NotAhead { flow, block } => format!(
            "the block {block} of the flow {flow} is written by the source {}, but is a choice, is written by a cell, or \
             its text does not hold the places of its two lists once each with a between to split by",
            driver::ahead::AHEAD,
        ),
        F::AheadTwice { flow } => format!(
            "more than one block of the flow {flow} is written by the source {}",
            driver::ahead::AHEAD
        ),
        F::NotPrecheck { flow, block } => format!(
            "the block {block} of the flow {flow} is written by the source {}, but is a choice, is written by a cell, or \
             its texts do not hold the head and the works beneath as they are read back",
            driver::precheck::PRECHECK,
        ),
        F::PrecheckTwice { flow } => format!(
            "more than one block of the flow {flow} is written by the source {}",
            driver::precheck::PRECHECK
        ),
        F::LotTwice { flow } => format!(
            "more than one block of the flow {flow} is written by the source {}",
            driver::lot::LOT
        ),
        F::NoSuchFlow { work, flow } => format!("{work} runs on the flow {flow}, which was not given"),
        F::AccountInUseCannotRun { account, program } => format!(
            "the account in use, {account}, was added for {program}, which the settings give no table \
             [agents.programs.{program}]: no round would run under it; write the table in the settings"
        ),
        F::NotOneWork(item) => format!("the store holds {item} without exactly one work"),
        F::Outline { version, why } => format!("the outline kept of version {version} of a flow does not read: {why}"),
        F::NoSuchVersion { work, version } => {
            format!("{work} is on version {version} of its flow, which the store does not keep")
        }
        F::EarlierIds {
            flow,
            version,
            works,
            why,
        } => {
            let works: Vec<String> = works.iter().map(|work| work.to_string()).collect();
            let why = match &**why {
                driver::Misread::Rewritten => format!("it does not begin with the table of version {version}"),
                driver::Misread::TwoAsOne { cells, reads_as } => {
                    let cells: Vec<&str> = cells.iter().map(|cell| cell.as_str()).collect();
                    format!(
                        "it reads the cells {} of version {version} as the one cell {reads_as}",
                        cells.join(", ")
                    )
                }
                driver::Misread::Lost { cell, reads_as } => format!(
                    "it reads the cell {cell} of version {version} as {reads_as}, which the flow neither has nor took out"
                ),
            };
            format!(
                "the table of earlier ids of the flow {flow} would misread what the works {works} recorded: {why}; mend the \
                 table in the flow",
                works = works.join(", ")
            )
        }
        F::Numbered { asked, kept } => format!(
            "the store numbered an item a batch of acts added {kept_item} with its work {kept_work}, where the engine \
             had them as {asked_item} and {asked_work}: the store holds items or works the engine does not, and nothing \
             of the batch was kept",
            kept_item = kept.0,
            kept_work = kept.1,
            asked_item = asked.0,
            asked_work = asked.1
        ),
    }
}

/// Why the store failed, as a clause.
pub fn store_fault_words(fault: &store::Fault) -> String {
    fault.to_string()
}

/// A clause as a sentence: its first letter upper case, and a full stop at its end.
fn sentence(clause: &str) -> String {
    let mut chars = clause.chars();
    match chars.next() {
        Some(first) => format!("{}{}.", first.to_uppercase(), chars.as_str()),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    //! What the owner and the command line are told where something stopped or was refused: each reason says what it
    //! is about, so that whoever reads it knows which line, cell, question or version it speaks of.

    use std::collections::BTreeSet;

    use decide::CellId;
    use store::WorkNumber;

    use super::*;

    fn says(words: &str, parts: &[&str]) {
        for part in parts {
            assert!(words.contains(part), "{words:?} does not say {part:?}");
        }
    }

    #[test]
    fn each_reason_an_item_is_not_changed_or_reopened_is_said_with_the_item_and_what_it_is_about() {
        let item = ItemNumber(7);
        let on = ItemNumber(3);
        let n = |numbers: &[u64]| numbers.iter().map(|n| ItemNumber(*n)).collect::<Vec<_>>();
        let cases: [(Unchangeable, &[&str]); 18] = [
            (Unchangeable::Ended(End::Merged), &["#7 has merged", "takes no change"]),
            (
                Unchangeable::Ended(End::MergedOutside),
                &["#7 was ended as merged outside the engine", "takes no change"],
            ),
            (
                Unchangeable::MergeUnderWay,
                &[
                    "merge of the work of #7 is under way",
                    "counts if it lands",
                    "cancel again",
                ],
            ),
            (
                Unchangeable::MergeInDoubt,
                &[
                    "request to merge the work of #7",
                    "does not know whether it landed",
                    "asks GitHub what became of the request",
                    "close its pull request on GitHub first",
                ],
            ),
            (
                Unchangeable::Ended(End::Cancelled),
                &["#7 is cancelled", "reopen it first"],
            ),
            (
                Unchangeable::Merging(on),
                &["work of #7 is merging", "#7 cannot depend on #3", "has not ended"],
            ),
            (
                Unchangeable::Placed,
                &["work of #7 has made its branch", "the branch was made from it"],
            ),
            (Unchangeable::Circle(vec![item]), &["#7 cannot depend on itself"]),
            (
                Unchangeable::Circle(vec![on, item]),
                &[
                    "#7 cannot depend on #3, which depends on it already",
                    "#3 depends on #7",
                ],
            ),
            (Unchangeable::NotDependent(on), &["#7 does not depend on #3"]),
            (
                Unchangeable::MainNotDependent { on, reversed: true },
                &["#7 does not depend on #3; #3 depends on #7, so `main` is set on #3, to #7"],
            ),
            (
                Unchangeable::NotTagged("big".to_string()),
                &["#7 does not carry the tag big"],
            ),
            (
                Unchangeable::MergedDependants(n(&[4, 5])),
                &["#4 and #5 merged depending on #7"],
            ),
            (
                Unchangeable::MergingDependants(n(&[4])),
                &["#4 depends on #7", "its work is merging", "until it merges"],
            ),
            (
                Unchangeable::MergingDependants(n(&[4, 5])),
                &["#4 and #5 depend on #7", "their works are merging", "until they merge"],
            ),
            (
                Unchangeable::NotCancelled,
                &["#7 is not cancelled", "only a cancelled item is reopened"],
            ),
            (Unchangeable::LettingGo, &["cancel of #7 is still letting go"]),
            (
                Unchangeable::RootLevel("3".to_string()),
                &["#7 stands at a root", "level 3", "items.root_level", "no other level"],
            ),
        ];
        let mut all = BTreeSet::new();
        for (why, parts) in cases {
            let words = unchangeable_words(item, &why);
            says(&words, parts);
            all.insert(words);
        }
        assert_eq!(all.len(), 18, "two reasons are said alike: {all:?}");
        // Where neither item depends on the other, the refusal of a main dependency says no more than that.
        assert_eq!(
            unchangeable_words(item, &Unchangeable::MainNotDependent { on, reversed: false }),
            "#7 does not depend on #3"
        );
    }

    #[test]
    fn what_stopped_the_driver_on_a_flow_version_is_said_with_the_work_the_version_and_the_cells_it_misreads() {
        let flow = || "judged".to_string();
        let words = |fault: driver::Fault| Fault::Driver(fault).to_string();
        says(
            &words(driver::Fault::Outline {
                version: "v1".to_string(),
                why: "a field is lacking".to_string(),
            }),
            &["version v1", "does not read", "a field is lacking"],
        );
        says(
            &words(driver::Fault::NoSuchVersion {
                work: WorkNumber(7),
                version: "v1".to_string(),
            }),
            &["W7", "version v1", "does not keep"],
        );
        let earlier = |why| {
            words(driver::Fault::EarlierIds {
                flow: flow(),
                version: "v1".to_string(),
                works: vec![WorkNumber(3), WorkNumber(5)],
                why: Box::new(why),
            })
        };
        let rewritten = earlier(driver::Misread::Rewritten);
        says(
            &rewritten,
            &["judged", "works W3, W5", "does not begin with the table of version v1"],
        );
        let two = earlier(driver::Misread::TwoAsOne {
            cells: vec![CellId::from("A"), CellId::from("B")],
            reads_as: CellId::from("C"),
        });
        says(&two, &["cells A, B", "the one cell C"]);
        let lost = earlier(driver::Misread::Lost {
            cell: CellId::from("A"),
            reads_as: CellId::from("D"),
        });
        says(&lost, &["the cell A", "as D", "neither has nor took out"]);
        assert_eq!(
            BTreeSet::from([rewritten, two, lost]).len(),
            3,
            "two ways of misreading are said alike"
        );
    }

    #[test]
    fn a_store_that_refuses_a_save_says_where_the_work_given_differs_from_what_it_holds() {
        let words = |how, entry| {
            store_fault_words(&store::Fault::Diverged {
                table: "on_flow",
                entry,
                how,
            })
        };
        let changed = words(store::Divergence::Changed, store::Entry::At(decide::Seq(12)));
        says(
            &changed,
            &["holds something else", "place 12", "table on_flow", "nothing was saved"],
        );
        let lacking = words(store::Divergence::Missing, store::Entry::At(decide::Seq(12)));
        says(&lacking, &["lacks", "place 12"]);
        let round = words(
            store::Divergence::Changed,
            store::Entry::Round {
                run: decide::RunId(4),
                round: 2,
            },
        );
        says(&round, &["round 2 of run 4"]);
    }

    #[test]
    fn a_change_of_what_an_item_continues_is_refused_once_its_work_made_its_branch_and_says_so() {
        let refused = NotMade {
            at: 0,
            item: ItemNumber(3),
            why: driver::changes::Refused::Unchangeable(Unchangeable::Placed),
        };
        let failed = Failed::NotChanged {
            asked: 1,
            refused: vec![refused],
        };
        assert_eq!(
            failed_words(&failed),
            "the work of #3 has made its branch, and what an item continues changes only until its work's branch is \
             made: the branch was made from it"
        );
    }

    #[test]
    fn an_act_that_leaves_a_main_dependency_going_round_names_the_item_to_stand_under() {
        let detour = |of: u64, main: u64, through: u64| driver::Detour {
            of: ItemNumber(of),
            main: ItemNumber(main),
            through: ItemNumber(through),
        };
        assert_eq!(
            failed_words(&Failed::Detour(vec![detour(7, 9, 8)])),
            "#7 would stand under #9 by its main dependency, but #9 reaches #7 through #8, which depends on #7 too: \
             make the dependency of #8 on #7 the main one; so nothing was changed"
        );
        let two = failed_words(&Failed::Detour(vec![detour(7, 9, 8), detour(5, 6, 4)]));
        assert!(
            two.contains("#7 would stand under #9") && two.contains("; #5 would stand under #6"),
            "{two}"
        );
    }

    #[test]
    fn an_act_that_asks_for_a_main_dependency_it_does_not_leave_names_the_one_it_leaves() {
        let not = |of: u64, asked: u64, instead: Option<u64>| driver::NotMain {
            of: ItemNumber(of),
            asked: ItemNumber(asked),
            instead: instead.map(ItemNumber),
        };
        assert_eq!(
            failed_words(&Failed::NotMain(vec![not(7, 9, Some(4))])),
            "the dependency of #9 on #7 would not be its main one: #9 would no longer depend on #7; or #9 would be of \
             another project beside an item of #7's own that depends on it; or #9 would be cancelled beside an item of \
             #7's project that depends on it and is not; and the main one would be the dependency of #4 on it; so \
             nothing was changed"
        );
        let none = failed_words(&Failed::NotMain(vec![not(7, 9, None)]));
        assert!(
            none.contains("the main one would be none, as no item would depend on it"),
            "{none}"
        );
    }

    #[test]
    fn an_act_that_leaves_an_item_with_too_many_open_children_names_it_and_the_count() {
        let crowded = |item: Option<u64>, children: usize, limit: usize| Crowded {
            item: item.map(ItemNumber),
            children,
            limit,
        };
        // Refused, each item named, the one to be added as new, and the way out said.
        let refusal = Refusal::Failed(Failed::Crowded(vec![crowded(Some(4), 16, 15), crowded(None, 17, 15)]));
        assert_eq!(
            refusal.to_string(),
            "#4 would have 16 open children, more than 15 (items.children_max): group some of them under a deliver \
             item first; the new item would have 17 open children, more than 15 (items.children_max): group some of \
             them under a deliver item first; so nothing was changed."
        );
        // Done, and warned of.
        assert_eq!(
            crowded_words(&crowded(Some(4), 11, 10)),
            "#4 has 11 open children now, more than 10 (items.children_warn): group some of them under a deliver \
             item."
        );
    }

    #[test]
    fn an_act_that_leaves_an_item_at_a_root_names_it_and_what_to_do_in_the_same_change() {
        let orphan = |item: Option<u64>, unfinished: bool| driver::Orphan {
            item: item.map(ItemNumber),
            unfinished,
        };
        assert_eq!(
            failed_words(&Failed::Orphaned(vec![orphan(Some(623), true)])),
            "#623 would stand at a root of the tree, with no item of its own project that has not ended depending on \
             it: in the same change, make an item of its project depend on it (PARENT:depends-on=623); so nothing was \
             changed"
        );
        // One that has ended needs a parent too, which may have ended itself.
        let ended = failed_words(&Failed::Orphaned(vec![orphan(Some(620), false)]));
        assert!(
            ended.contains("#620 would stand at a root of the tree, with no item of its own project depending on it"),
            "{ended}"
        );
        // The item an act adds has no number yet, and is told where it was to be added.
        let added = failed_words(&Failed::Orphaned(vec![orphan(None, true)]));
        assert!(
            added.contains("the new item would stand at a root")
                && added.contains("an item of its own project that waits for it (--under)"),
            "{added}"
        );
    }

    #[test]
    fn an_act_refused_for_several_things_says_each_once_and_that_nothing_was_changed_once() {
        let detour = driver::Detour {
            of: ItemNumber(7),
            main: ItemNumber(9),
            through: ItemNumber(8),
        };
        let orphan = driver::Orphan {
            item: Some(ItemNumber(5)),
            unfinished: true,
        };
        let said = failed_words(&Failed::Several(vec![
            Failed::Detour(vec![detour]),
            Failed::Orphaned(vec![orphan]),
        ]));
        assert!(said.starts_with("#7 would stand under #9"), "{said}");
        assert!(said.contains("; #5 would stand at a root of the tree"), "{said}");
        assert_eq!(said.matches("so nothing was changed").count(), 1, "{said}");
    }

    #[test]
    fn an_item_added_with_no_place_or_a_wrong_one_is_told_how_to_say_where_it_stands() {
        let nowhere = failed_words(&Failed::NoPlace(Placing::Nowhere));
        assert!(
            nowhere.contains("--under") && nowhere.contains("--root") && nowhere.contains("has no root yet"),
            "{nowhere}"
        );
        let both = failed_words(&Failed::NoPlace(Placing::UnderAndRoot));
        assert!(both.contains("say only one"), "{both}");
        let works = failed_words(&Failed::NoPlace(Placing::NotARoot("engineer".to_string())));
        assert!(
            works.contains("root = architect or batch") && works.contains("flow engineer says no such thing"),
            "{works}"
        );
        let has = failed_words(&Failed::NoPlace(Placing::HasRoot {
            project: "wf".to_string(),
            root: ItemNumber(953),
        }));
        assert!(
            has.contains("project wf has its root already, #953")
                && has.contains("under the architect")
                && has.contains("--under"),
            "{has}"
        );
    }

    #[test]
    fn an_item_added_at_a_level_its_flow_does_not_hold_its_items_to_is_told_the_level() {
        let said = failed_words(&Failed::WrongLevel {
            flow: "architect".to_string(),
            asked: "2".to_string(),
            root_level: "3".to_string(),
        });
        assert!(
            said.contains("flow architect")
                && said.contains("is at level 3")
                && said.contains("items.root_level")
                && said.contains("level 2 is another"),
            "{said}"
        );
    }

    // Each reason a pull request is not taken as ending an item as merged outside the engine is said with the item and the
    // pull request; a host that could not answer for now says how long to wait and that nothing was checked, and one
    // asked among several changes is named by its place, with none of them made.
    #[test]
    fn each_reason_a_pull_request_is_not_taken_as_merged_is_said_with_the_item_and_the_pull_request() {
        let refused = |at: usize, why: PullNot| PullNotMerged {
            at,
            item: ItemNumber(7),
            pull: 559,
            why,
        };
        let one = |why: PullNot| Refusal::PullNotMerged {
            asked: 1,
            refused: vec![refused(0, why)],
        };
        let unasked = |why: &str, after: Option<u64>| {
            one(PullNot::Unasked {
                why: why.to_string(),
                after,
            })
        };
        // Each refusal is said and every part it must say that it does not is collected, so that all that is missing
        // shows at once.
        let cases: Vec<(Refusal, Vec<&str>)> = vec![
            (
                one(PullNot::NoProject),
                vec![
                    "#7 belongs to no project",
                    "pull request 559",
                    "not ended as merged outside the engine",
                ],
            ),
            (
                one(PullNot::NotMerged("pull request 559 is still open".to_string())),
                vec![
                    "Pull request 559 is not merged into the main of the project of #7",
                    "is still open",
                ],
            ),
            (
                unasked("HTTP 503", Some(90)),
                vec![
                    "was not checked",
                    "could not answer for now",
                    "HTTP 503",
                    "ask again in 90 seconds",
                ],
            ),
            (unasked("HTTP 401", None), vec!["could not be checked", "HTTP 401"]),
            (
                Refusal::PullNotMerged {
                    asked: 3,
                    refused: vec![
                        refused(1, PullNot::NoProject),
                        refused(2, PullNot::NotMerged("it is open".to_string())),
                    ],
                },
                vec![
                    "Change 2: #7 belongs",
                    "change 3: pull request 559",
                    "so none of the changes was made",
                ],
            ),
        ];
        let mut missing = Vec::new();
        for (refusal, parts) in &cases {
            let words = refusal.to_string();
            missing.extend(
                (parts.iter())
                    .filter(|part| !words.contains(**part))
                    .map(|part| format!("{part:?} is not in {words:?}")),
            );
        }
        // A host that could not be asked at all says nothing of asking again.
        let never = unasked("HTTP 401", None).to_string();
        if never.contains("ask again") {
            missing.push(format!("\"ask again\" is in {never:?}"));
        }
        assert_eq!(missing, Vec::<String>::new());
    }
}
