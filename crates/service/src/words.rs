//! What stops the loop, and why something asked of it was refused, in plain words for the owner's interface and the
//! command line alike, so that both say a thing the same way.

use std::fmt;

use decide::{End, Outsider, RecordFault};
use driver::{Crowded, Failed, NotMade, Unchangeable};
use engine::Refused;
use engine::remark::NoRemark;
use engine::spoken::NoOne;
use store::{Continues, ItemNumber};

use crate::{Fault, Missing, Refusal};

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
            Fault::Stray { todo, missing } => {
                let what = match missing {
                    Missing::Work => "a work it does not hold".to_string(),
                    Missing::Flow(flow) => format!("the flow {flow}, which it was not given"),
                    Missing::Cell(cell) => format!("the cell {cell}, which its flow does not have"),
                    Missing::Run(run) => format!("run {}, which never started", run.0),
                    Missing::Given(run) => format!("a round under way of run {} that was given nothing", run.0),
                    Missing::Call(call) => format!("call {}, which was never made", call.0),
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
            Refusal::NotAPersonsCall(call) => {
                write!(
                    f,
                    "Call {call} is a tool's: the tool gives its result, not a person.",
                    call = call.0
                )
            }
            Refusal::AtItsLimit(call) => {
                write!(
                    f,
                    "Call {call} is a run at its limit: it is let go on and takes no words, and words are said to its cell.",
                    call = call.0
                )
            }
            Refusal::NotAtItsLimit(call) => {
                write!(
                    f,
                    "Call {call} is no run at its limit, which is all that is let go on.",
                    call = call.0
                )
            }
            Refusal::NotKept(why) => f.write_str(&sentence(&format!("no account was added: {why}"))),
            Refusal::Closed(why) => f.write_str(&sentence(&format!("no account can be added or taken: {why}"))),
            Refusal::AtFault(work) => write!(
                f,
                "{work} is held at fault: nothing more is decided of it, and what was asked was not kept."
            ),
            Refusal::Gone => f.write_str("The engine is not running."),
        }
    }
}

/// Why the driver did not do what it was asked, as a clause.
fn failed_words(failed: &Failed) -> String {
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
        Failed::Crowded(crowded) => {
            let said: Vec<String> = (crowded.iter())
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
                .collect();
            format!("{}; so nothing was changed", said.join("; "))
        }
        Failed::Detour(detours) => {
            let said: Vec<String> = (detours.iter())
                .map(|detour| {
                    format!(
                        "{of} would stand under {main} by its main dependency, but {main} reaches {of} through \
                         {through}, which depends on {of} too: make the dependency of {through} on {of} the main one",
                        of = detour.of,
                        main = detour.main,
                        through = detour.through
                    )
                })
                .collect();
            format!("{}; so nothing was changed", said.join("; "))
        }
        Failed::NotMain(not_main) => {
            let said: Vec<String> = (not_main.iter())
                .map(|not| {
                    let instead = match not.instead {
                        Some(instead) => format!("the dependency of {instead} on it"),
                        None => "none, as no item would depend on it".to_string(),
                    };
                    format!(
                        "the dependency of {asked} on {of} would not be its main one: {asked} would be cancelled \
                         beside an item that depends on {of} and is not, or would no longer depend on {of}, and the \
                         main one would be {instead}",
                        of = not.of,
                        asked = not.asked,
                    )
                })
                .collect();
            format!("{}; so nothing was changed", said.join("; "))
        }
        Failed::BlankTitle => blank_title().to_string(),
        Failed::WaitsForItself(item) => {
            format!("a pause cannot wait for item {item} of its own work, which would wait for ever")
        }
        Failed::BadTag(tag) => bad_tag(tag),
        Failed::BadContinues(continues) => bad_continues(continues),
        Failed::NoStart(flow) => no_start(flow),
        Failed::NoSuchWork(work) => format!("there is no work {work}"),
        Failed::NoSuchFlow(flow) => format!("there is no flow named {flow}"),
        Failed::Refused(refused) => refused_words(refused),
        Failed::Stopped { fault, .. } => format!("the engine stopped: {}", driver_fault(fault)),
        Failed::AccountName(why) => why.clone(),
        Failed::NameInUse(name) => format!("an account named {name} is added already: give the new one another name"),
        Failed::NoSuchAccount(name) => format!("there is no account named {name}"),
        Failed::RemovingInUse(name) => {
            format!("the agents run under {name}: take another account first, then remove it")
        }
    }
}

/// The key of the installation's settings that holds how many open children an act may leave an item with.
const CHILDREN_MAX: &str = "items.children_max";

/// The key of the installation's settings past which an act that leaves an item with more open children is warned of.
const CHILDREN_WARN: &str = "items.children_warn";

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
        driver::changes::Refused::Unchangeable(why) => unchangeable_words(refused.item, why),
    }
}

/// Why an item may not be changed so, as a clause.
fn unchangeable_words(item: ItemNumber, why: &Unchangeable) -> String {
    match why {
        Unchangeable::Ended(End::Merged) => {
            format!("{item} has merged: an item that has ended takes no change, and is what it ended as")
        }
        Unchangeable::Ended(End::Cancelled) => format!(
            "{item} is cancelled: an item that has ended takes no change, and is what it ended as; reopen it first"
        ),
        Unchangeable::Ended(End::MergedOutside) => format!(
            "{item} was ended as merged outside the engine: an item that has ended takes no change, and is what it \
             ended as"
        ),
        Unchangeable::MergingItself => format!(
            "the work of {item} is merging, and a merge outside the engine would end it twice: wait until it has merged"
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
        Unchangeable::NotDependent(on) => format!("{item} does not depend on {on}"),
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
    }
}

/// Why what happened cannot have happened to the work, as a clause.
pub fn refused_words(refused: &Refused) -> String {
    match refused {
        Refused::NoSuchBlock(block) => format!("the flow has no block {block}"),
        Refused::NotTheirs {
            block,
            by: Outsider::Person,
        } => format!("people do not write the block {block}"),
        Refused::NotTheirs {
            block,
            by: Outsider::Outside,
        } => format!("nothing outside the work writes the block {block}"),
        Refused::NoValue { block } => format!("the block {block} is a choice, and is written with no value"),
        Refused::NotAValue { block, value } => format!("{value} is not one of the values of the block {block}"),
        Refused::NotAChoice { block } => format!("the block {block} is no choice, and is written with a value"),
        Refused::NoSuchCell(cell) => format!("the flow has no cell {cell}"),
        Refused::NotAtItsLimit(cell) => format!(
            "the cell {cell} is not at its limit: a cell is let go on only where the work waits at it for the owner \
             past its limit"
        ),
        Refused::NoRoundUnderWay(run) => format!("no round of run {} is under way", run.0),
        Refused::NoSuchRound { run, round } => format!("run {} has no round {round} that began", run.0),
        Refused::NoSuchCall(call) => format!("the work has no call {}", call.0),
        Refused::AlreadyDone(call) => format!("call {} has its result already", call.0),
        Refused::NoSuchLine(line) => format!("the flow has no cell on the line {line}"),
        Refused::NotToRelease => {
            "the work has not ended, or something of it is under way: it has nothing to let go".to_string()
        }
        Refused::NotPaused => "the work is not paused, so letting it on changes nothing".to_string(),
        Refused::HasEnded(End::Cancelled) => {
            "the work is cancelled, so a pause or a letting on of it changes nothing: reopening it pauses it again"
                .to_string()
        }
        Refused::HasEnded(End::Merged | End::MergedOutside) => {
            "the work has merged, so what is asked of it changes nothing: no pause holds it back, and no cell reads \
             a block written to it"
                .to_string()
        }
        Refused::NoSuchQuestion(question) => format!("the work has no question {question}"),
        Refused::NotTheLatest {
            question,
            version,
            latest: Some(latest),
        } => format!(
            "version {version} of the question {question} is not its latest, which is version {latest}: answer that"
        ),
        Refused::NotTheLatest {
            question,
            version,
            latest: None,
        } => format!("version {version} of the question {question} is not its latest: it was withdrawn since"),
        Refused::AlreadyAnswered { question, option } => {
            format!("the question {question} is answered with option {option} already, which changes nothing")
        }
        Refused::NoSuchVersion { question, version } => {
            format!("the question {question} has no version {version} that asks it")
        }
        Refused::NotAnOption { question, option } => {
            format!("the version of the question {question} answered has no option {option}")
        }
        Refused::WithoutEnd(decision) => {
            format!("what is decided on the work's records leads to deciding again without end, last {decision:?}")
        }
        Refused::NoSuchPlace { upto } => {
            format!("the work has not reached place {upto}, so nothing can be cleared up to it")
        }
        Refused::SaysNothing => "a message of the talk says something: give it words".to_string(),
        Refused::ReadTooFar { after, latest } => {
            format!("the message says it read the talk up to message {after}, and the talk holds {latest}")
        }
        Refused::NotCancelled => "the work's item is not cancelled: there is no cancel to reopen".to_string(),
        Refused::AlreadyStopped => {
            "the work is stopped already, by a cancel or by a merge outside the engine, or has ended".to_string()
        }
        Refused::NoOneSpokenTo(why) => no_one_words(why),
        Refused::NoRemark(why) => no_remark_words(why),
        Refused::RunLacks { run, what } => {
            format!(
                "the work's records of run {} lack {what}, so the run cannot be carried on",
                run.0
            )
        }
        Refused::NotInstalled => {
            "the work ended on a version of its flow that is not installed, which decides nothing more of it"
                .to_string()
        }
    }
}

/// Why the architect's remark on a question is not taken, as a clause.
fn no_remark_words(why: &NoRemark) -> String {
    match why {
        NoRemark::Ended => "the work has ended: no question of it waits for the owner".to_string(),
        NoRemark::Empty => "a remark says something: give it words".to_string(),
        NoRemark::NoSuchQuestion(question) => format!("the work has no question {question}"),
        NoRemark::Withdrawn(question) => format!("the question {question} was withdrawn: it takes no remark"),
        NoRemark::NotTheLatest {
            question,
            version,
            latest: Some(latest),
        } => format!(
            "version {version} of the question {question} is not its latest, which is version {latest}: remark on that"
        ),
        NoRemark::NotTheLatest {
            question,
            version,
            latest: None,
        } => format!(
            "version {version} of the question {question} is not its latest, which is no version of its cell's \
             questions and takes no remark"
        ),
        NoRemark::Answered { question, option } => {
            format!("the question {question} is answered already, with option {option}: it takes no remark")
        }
    }
}

/// Why no cell can take the owner's words, in words: the words go to no other cell.
pub fn no_one_words(why: &NoOne) -> String {
    match why {
        NoOne::Ended => "the work has ended: no cell of it takes words now".to_string(),
        NoOne::NoSuchLine(line) => format!("the flow has no cell on the line {line}"),
        NoOne::NoSuchCell(cell) => format!("the flow has no cell {cell}"),
        NoOne::NoneOfTheLine(line) => format!("no cell of the line {line} has words of its own"),
        NoOne::NotReached(line) => {
            format!("no cell of the line {line} that has words of its own has run, and the work stands at none of them")
        }
        NoOne::NotSpokenTo(cell) => format!("the words would reach {cell}, which has no words of its own"),
        NoOne::Skipped(cell) => format!("the words would reach {cell}, which does not apply now"),
    }
}

/// What is wrong with records that cannot be those of a work, as a clause.
pub fn record_fault_words(fault: &RecordFault) -> String {
    match fault {
        RecordFault::RunTwice(run) => format!("two runs started as run {}", run.0),
        RecordFault::UnknownRun(run) => format!("an entry names run {}, which never started", run.0),
        RecordFault::UnknownCall(call) => format!("a result names call {}, which was never made", call.0),
        RecordFault::FinishedTwice(run) => format!("run {} finished twice", run.0),
        RecordFault::WroteTwice(run) => format!("run {} wrote one block twice as it finished", run.0),
        RecordFault::DoneTwice(call) => format!("call {} has two results", call.0),
        RecordFault::FinishedAndAbandoned(run) => format!("run {} both finished and was abandoned", run.0),
        RecordFault::ReturnedWithoutRound(run) => format!("more rounds of run {} ended than began", run.0),
        RecordFault::PlaceTwice(at) => format!("two entries are at place {}", at.0),
        RecordFault::PutInNoVersion(at) => format!("what was put in at place {} is no version of its block", at.0),
        RecordFault::PutInBeforeWritten(at) => {
            format!(
                "what was put in at place {} was written at that place or after it",
                at.0
            )
        }
        RecordFault::PutInNoRound(at) => format!(
            "what was put in at place {} went to a run with no round under way",
            at.0
        ),
        RecordFault::DealtWithUnknown(run) => {
            format!(
                "run {} says it dealt with a block that neither ran it nor was put in to it",
                run.0
            )
        }
        RecordFault::DealtWithTwice(run) => format!("run {} names one block twice as dealt with", run.0),
        RecordFault::CalledAfterEnd(call) => format!("call {} was made after its run had ended", call.0),
        RecordFault::AnswerNoVersion(at) => format!(
            "the answer at place {} names no version of its question that asks it, written before it",
            at.0
        ),
        RecordFault::WithoutEnd => {
            "what is decided on the work's records leads to deciding again without end, and the \
                                    engine decides nothing more of it"
                .to_string()
        }
        RecordFault::ReopenedNotCancelled(at) => {
            format!("the work was reopened at place {} with no cancel to reopen", at.0)
        }
    }
}

/// What stopped the driver, as a clause.
fn driver_fault(fault: &driver::Fault) -> String {
    use driver::Fault as F;
    match fault {
        F::Store(fault) => format!("the store failed: {}", store_fault_words(fault)),
        F::FlowTwice(flow) => format!("two of the flows are named {flow}"),
        F::NotDependencies { flow, block } => format!(
            "the block {block} of the flow {flow} is written by the source {}, but is no choice of {} and {} that neither people nor a cell write",
            driver::DEPENDENCIES,
            driver::WAITING,
            driver::MERGED,
        ),
        F::DependenciesTwice { flow } => format!(
            "more than one block of the flow {flow} is written by the source {}",
            driver::DEPENDENCIES
        ),
        F::NoSuchFlow { work, flow } => format!("{work} runs on the flow {flow}, which was not given"),
        F::NotOneWork(item) => format!("the store holds {item} without exactly one work"),
        F::Refused { work, refused } => format!(
            "what the driver itself gave the engine's loop for {work} was refused: {}",
            refused_words(refused)
        ),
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
    }
}

/// Why the store failed, as a clause.
pub fn store_fault_words(fault: &store::Fault) -> String {
    use store::Fault as F;
    match fault {
        F::Database(words) => format!("the database failed: {words}"),
        F::Schema {
            found: Some(found),
            expected,
        } => format!(
            "the database was made with version {found} of the schema, and this program keeps version {expected}"
        ),
        F::Schema { found: None, expected } => {
            format!("the database has tables but no version of the schema, and this program keeps version {expected}")
        }
        F::NoSuchWork(work) => format!("it has no work {work}"),
        F::NoSuchDependency(item) => format!("an item was to depend on {item}, which it does not have"),
        F::NoSuchItem(item) => format!("it has no item {item}"),
        F::Diverged { table, entry, how } => {
            let how = match how {
                store::Divergence::Changed => "holds something else",
                store::Divergence::Missing => "lacks",
            };
            let entry = match entry {
                store::Entry::At(at) => format!("place {}", at.0),
                store::Entry::Version { block, at } => format!("the version of {block} at place {}", at.0),
                store::Entry::Round { run, round } => format!("round {round} of run {}", run.0),
                store::Entry::Call(call) => format!("call {}", call.0),
            };
            format!("the work given to be saved {how} {entry} in the table {table}, and nothing was saved")
        }
        F::Value { table, message } => format!("a value of the table {table} could not be read or written: {message}"),
    }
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
    fn each_reason_no_cell_takes_the_owner_s_words_is_said_with_what_it_is_about() {
        let cell = || CellId::from("R1");
        let line = || "planner".to_string();
        let cases: [(NoOne, &[&str]); 7] = [
            (NoOne::Ended, &["ended"]),
            (NoOne::NoSuchLine(line()), &["no cell on the line planner"]),
            (NoOne::NoSuchCell(cell()), &["no cell R1"]),
            (NoOne::NoneOfTheLine(line()), &["planner", "words of its own"]),
            (NoOne::NotReached(line()), &["planner", "has run"]),
            (NoOne::NotSpokenTo(cell()), &["R1", "no words of its own"]),
            (NoOne::Skipped(cell()), &["R1", "does not apply"]),
        ];
        let mut all = BTreeSet::new();
        for (why, parts) in cases {
            let words = no_one_words(&why);
            says(&words, parts);
            // The refusal of the loop says it as its own reason says it.
            assert_eq!(refused_words(&Refused::NoOneSpokenTo(why)), words);
            all.insert(words);
        }
        assert_eq!(all.len(), 7, "two reasons are said alike: {all:?}");
    }

    // Each reason a remark is not taken is said with what it is about, the question and the version to remark on among
    // it, and the loop's refusal says it as its own reason says it. Fails where one is said in other words.
    #[test]
    fn each_reason_a_remark_is_not_taken_is_said_with_what_it_is_about() {
        let question = || "scope".to_string();
        let not_the_latest = |latest| NoRemark::NotTheLatest {
            question: question(),
            version: 2,
            latest,
        };
        let answered = NoRemark::Answered {
            question: question(),
            option: 3,
        };
        let cases: [(NoRemark, &str); 7] = [
            (
                NoRemark::Ended,
                "the work has ended: no question of it waits for the owner",
            ),
            (NoRemark::Empty, "a remark says something: give it words"),
            (NoRemark::NoSuchQuestion(question()), "the work has no question scope"),
            (
                NoRemark::Withdrawn(question()),
                "the question scope was withdrawn: it takes no remark",
            ),
            (
                not_the_latest(Some(5)),
                "version 2 of the question scope is not its latest, which is version 5: remark on that",
            ),
            (
                not_the_latest(None),
                "version 2 of the question scope is not its latest, which is no version of its cell's questions and \
                 takes no remark",
            ),
            (
                answered,
                "the question scope is answered already, with option 3: it takes no remark",
            ),
        ];
        for (why, words) in cases {
            assert_eq!(no_remark_words(&why), words);
            assert_eq!(refused_words(&Refused::NoRemark(why)), words);
        }
    }

    #[test]
    fn a_question_a_version_or_an_option_the_work_has_not_is_refused_naming_which_and_where_the_reopen_and_the_install_say_why()
     {
        let question = || "check".to_string();
        let cases: [(Refused, &[&str]); 20] = [
            (Refused::NoSuchQuestion(question()), &["no question check"]),
            (
                Refused::NoSuchVersion {
                    question: question(),
                    version: 3,
                },
                &["question check", "no version 3"],
            ),
            (
                Refused::NotAnOption {
                    question: question(),
                    option: 4,
                },
                &["question check", "no option 4"],
            ),
            (Refused::NoSuchLine("planner".to_string()), &["line planner"]),
            (Refused::NoSuchCell(CellId::from("R9")), &["no cell R9"]),
            (
                Refused::NotAtItsLimit(CellId::from("R9")),
                &["cell R9 is not at its limit", "waits at it for the owner"],
            ),
            (Refused::NotCancelled, &["not cancelled", "no cancel to reopen"]),
            (
                Refused::AlreadyStopped,
                &["stopped already", "merge outside the engine"],
            ),
            (Refused::NotInstalled, &["not installed"]),
            (
                Refused::RunLacks {
                    run: decide::RunId(2),
                    what: "its start",
                },
                &["lack its start", "cannot be carried on"],
            ),
            (Refused::NotToRelease, &["has not ended"]),
            (Refused::NoSuchPlace { upto: 9 }, &["place 9", "cleared up to it"]),
            (Refused::SaysNothing, &["says something", "give it words"]),
            (
                Refused::ReadTooFar { after: 4, latest: 2 },
                &["up to message 4", "holds 2"],
            ),
            (Refused::NotPaused, &["not paused", "changes nothing"]),
            (
                Refused::HasEnded(End::Cancelled),
                &["cancelled", "reopening it pauses it again"],
            ),
            (Refused::HasEnded(End::Merged), &["has merged", "no cell reads"]),
            (
                Refused::NotTheLatest {
                    question: question(),
                    version: 1,
                    latest: Some(2),
                },
                &["version 1 of the question check", "latest, which is version 2"],
            ),
            (
                Refused::NotTheLatest {
                    question: question(),
                    version: 1,
                    latest: None,
                },
                &["version 1 of the question check", "withdrawn"],
            ),
            (
                Refused::AlreadyAnswered {
                    question: question(),
                    option: 2,
                },
                &["question check", "option 2 already"],
            ),
        ];
        let mut all = BTreeSet::new();
        for (refused, parts) in cases {
            let words = refused_words(&refused);
            says(&words, parts);
            all.insert(words);
        }
        assert_eq!(all.len(), 20, "two refusals are said alike: {all:?}");
    }

    #[test]
    fn each_reason_an_item_is_not_changed_or_reopened_is_said_with_the_item_and_what_it_is_about() {
        let item = ItemNumber(7);
        let on = ItemNumber(3);
        let n = |numbers: &[u64]| numbers.iter().map(|n| ItemNumber(*n)).collect::<Vec<_>>();
        let cases: [(Unchangeable, &[&str]); 15] = [
            (Unchangeable::Ended(End::Merged), &["#7 has merged", "takes no change"]),
            (
                Unchangeable::Ended(End::MergedOutside),
                &["#7 was ended as merged outside the engine", "takes no change"],
            ),
            (
                Unchangeable::MergingItself,
                &["work of #7 is merging", "merge outside the engine would end it twice"],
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
        ];
        let mut all = BTreeSet::new();
        for (why, parts) in cases {
            let words = unchangeable_words(item, &why);
            says(&words, parts);
            all.insert(words);
        }
        assert_eq!(all.len(), 15, "two reasons are said alike: {all:?}");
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
            "the dependency of #9 on #7 would not be its main one: #9 would be cancelled beside an item that depends \
             on #7 and is not, or would no longer depend on #7, and the main one would be the dependency of #4 on it; \
             so nothing was changed"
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
}
