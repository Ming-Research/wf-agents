//! What the engine says of a work that refused what happened to it, in the words beside the flows
//! (`flow/agents/waits.toml`): the reason of the pause it gives a work that is going on, and the title and text of the
//! observation it adds, of its own project, for a work that had ended or is being stopped, which has no pause to say
//! it. What was refused is said by where it came from ([`Source`]) and why it was refused, the clause of the refusal
//! ([`clause`]), which is also what a person is told whose request the work refuses; what the engine handed out for the
//! work that the work lacks is said by what it was and what the work lacks ([`Lacks`]).

use decide::{BlockId, CellId, Decision, End, HaltId, Outsider, RecordFault, RunId};
use engine::remark::NoRemark;
use engine::spoken::NoOne;
use engine::{Effect, Event, Refused};
use flow::agents::{Waits, fill, sentence};
use store::WorkNumber;

use crate::{FaultCause, FaultHold};

/// Where what a work refused came from: the engine's own look at the work or its writes, or what a carrier gave of
/// what it carried out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// The engine's look at the work.
    Look,
    /// The engine's write of what the work's item depends on.
    Dependencies,
    /// The engine's look at the work as it gave out the turn to check and merge, or a slot.
    Slot,
    /// The engine's write of whether the work's item runs: in the running scope and not on hold.
    Running,
    /// The engine's reading of the work's records as it started.
    Start,
    /// The write of what a source outside the works says, to this block.
    OutsideWrite { block: BlockId },
    /// What a carrier gave of a round of this run.
    Round { run: RunId },
    /// What a carrier gave of the result of this call.
    Call { call: HaltId },
    /// What a carrier gave of a fork of this round of this run.
    Fork { run: RunId, round: usize },
    /// What a carrier gave of a keep-warm ping of this line.
    Ping { line: String },
    /// What the host of the project's repository said of a run's times or of a pull request.
    Host,
    /// What a carrier gave, of none of these kinds.
    Carrier,
}

impl Source {
    /// Where what a carrier gave in this event came from.
    pub fn of_carrier(event: &Event) -> Source {
        match event {
            Event::Returned { run, .. }
            | Event::Failed { run, .. }
            | Event::Ran { run, .. }
            | Event::Filled { run, .. }
            | Event::Measured { run, .. }
            | Event::SaidToRound { run, .. }
            | Event::SaidSession { run, .. }
            | Event::BeganOn { run, .. }
            | Event::MainConflicted { run, .. }
            | Event::RestoreKept { run, .. }
            | Event::WroteForRound { run, .. }
            | Event::AdoptedMain { run, .. } => Source::Round { run: *run },
            Event::Done { halt: call, .. }
            | Event::Brought { halt: call, .. }
            | Event::Queried { halt: call, .. }
            | Event::Verified { halt: call, .. }
            | Event::Held { halt: call, .. }
            | Event::ShortOfTime { call, .. } => Source::Call { call: *call },
            Event::WorkflowCancel { key, .. } => Source::Call { call: key.call },
            Event::CheckCi { run, .. } => Source::Round { run: *run },
            Event::ForkBegan { run, round, .. }
            | Event::Forked { run, round, .. }
            | Event::ForkRead { run, round, .. } => Source::Fork {
                run: *run,
                round: *round,
            },
            Event::Pinged { line, .. } => Source::Ping { line: line.clone() },
            Event::Pulled { .. }
            | Event::Merged { .. }
            | Event::LotChecked { .. }
            | Event::MergeSent { .. }
            | Event::MergeSettled { .. }
            | Event::MergesNotLanded { .. }
            | Event::Timed { .. } => Source::Host,
            _ => Source::Carrier,
        }
    }

    /// Where it came from, in the flow's words.
    fn said(&self, waits: &Waits) -> String {
        let from = &waits.refused_from;
        match self {
            Source::Look => from.look.clone(),
            Source::Dependencies => from.dependencies.clone(),
            Source::Slot => from.slot.clone(),
            Source::Running => from.running.clone(),
            Source::Start => from.start.clone(),
            Source::OutsideWrite { block } => fill(&from.outside_write, &[("block", &block.to_string())]),
            Source::Round { run } => fill(&from.round, &[("run", &run.0.to_string())]),
            Source::Call { call } => fill(&from.call, &[("call", &call.0.to_string())]),
            Source::Fork { run, round } => fill(
                &from.fork,
                &[("run", &run.0.to_string()), ("round", &round.to_string())],
            ),
            Source::Ping { line } => fill(&from.ping, &[("line", line)]),
            Source::Host => from.host.clone(),
            Source::Carrier => from.carrier.clone(),
        }
    }
}

/// Why what happened cannot have happened to the work, as the flow's words say it, as a clause: the pause's reason, the
/// observation's text, and the answer to a person whose request the work refused say each refusal alike.
pub fn clause(waits: &Waits, refused: &Refused) -> String {
    let w = &waits.refused_why;
    let block = |block: &BlockId| block.to_string();
    match refused {
        Refused::WithoutEnd(decision) => fill(&w.without_end, &[("decision", &format!("{decision:?}"))]),
        Refused::Unreadable(why) => why.clone(),
        Refused::NoSuchBlock(b) => fill(&w.no_such_block, &[("block", &block(b))]),
        Refused::NotTheirs {
            block: b,
            by: Outsider::Person,
        } => fill(&w.not_theirs_person, &[("block", &block(b))]),
        Refused::NotTheirs {
            block: b,
            by: Outsider::Outside,
        } => fill(&w.not_theirs_outside, &[("block", &block(b))]),
        Refused::NoValue { block: b } => fill(&w.no_value, &[("block", &block(b))]),
        Refused::NotAValue { block: b, value } => fill(&w.not_a_value, &[("block", &block(b)), ("value", value)]),
        Refused::NotAChoice { block: b } => fill(&w.not_a_choice, &[("block", &block(b))]),
        Refused::NoSuchCell(cell) => fill(&w.no_such_cell, &[("cell", &cell.to_string())]),
        Refused::NotAtExchange => w.not_at_exchange.clone(),
        Refused::CannotReleaseExchange => w.cannot_release_exchange.clone(),
        Refused::NotAtItsLimit(cell) => fill(&w.not_at_its_limit, &[("cell", &cell.to_string())]),
        Refused::NoRoundUnderWay(run) => fill(&w.no_round_under_way, &[("run", &run.0.to_string())]),
        Refused::NoSuchRound { run, round } => fill(
            &w.no_such_round,
            &[("run", &run.0.to_string()), ("round", &round.to_string())],
        ),
        Refused::NoSuchHalt(halt) => fill(&w.no_such_halt, &[("halt", &halt.0.to_string())]),
        Refused::AlreadyDone(halt) => fill(&w.already_done, &[("halt", &halt.0.to_string())]),
        Refused::NoSuchLine(line) => fill(&w.no_such_line, &[("line", line)]),
        Refused::NotToRelease => w.not_to_release.clone(),
        Refused::NotPaused => w.not_paused.clone(),
        Refused::HasEnded(End::Completed) => w.has_ended_completed.clone(),
        Refused::HasEnded(End::Cancelled) => w.has_ended_cancelled.clone(),
        Refused::HasEnded(End::Merged | End::MergedOutside) => w.has_ended_merged.clone(),
        Refused::NoSuchQuestion(question) => fill(&w.no_such_question, &[("question", question)]),
        Refused::NotTheLatest {
            question,
            version,
            latest: Some(latest),
        } => fill(
            &w.not_the_latest,
            &[
                ("question", question),
                ("version", &version.to_string()),
                ("latest", &latest.to_string()),
            ],
        ),
        Refused::NotTheLatest {
            question,
            version,
            latest: None,
        } => fill(
            &w.not_the_latest_withdrawn,
            &[("question", question), ("version", &version.to_string())],
        ),
        Refused::AlreadyAnswered { question, option } => fill(
            &w.already_answered,
            &[("question", question), ("option", &option.to_string())],
        ),
        Refused::NoSuchVersion { question, version } => fill(
            &w.no_such_version,
            &[("question", question), ("version", &version.to_string())],
        ),
        Refused::NotAnOption { question, option } => fill(
            &w.not_an_option,
            &[("question", question), ("option", &option.to_string())],
        ),
        Refused::NoSuchPlace { upto } => fill(&w.no_such_place, &[("place", &upto.to_string())]),
        Refused::NotFollowed => w.not_followed.clone(),
        Refused::NoSuchMessage => w.no_such_message.clone(),
        Refused::SameRole => w.same_role.clone(),
        Refused::NoFyi => w.no_fyi.clone(),
        Refused::SaysNothing => w.says_nothing.clone(),
        Refused::ReadTooFar { after, latest } => fill(
            &w.read_too_far,
            &[("after", &after.to_string()), ("latest", &latest.to_string())],
        ),
        Refused::NotCancelled => w.not_cancelled.clone(),
        Refused::AlreadyStopped => w.already_stopped.clone(),
        Refused::NoOneSpokenTo(why) => no_one_clause(waits, why),
        Refused::NoRemark(why) => no_remark_clause(waits, why),
        Refused::RunLacks { run, what } => fill(&w.run_lacks, &[("run", &run.0.to_string()), ("lack", *what)]),
        Refused::NotInstalled => w.not_installed.clone(),
    }
}

/// Why no cell can take the owner's words, as a clause: the words go to no other cell.
pub fn no_one_clause(waits: &Waits, why: &NoOne) -> String {
    let w = &waits.refused_why;
    match why {
        NoOne::Ended => w.no_one_ended.clone(),
        NoOne::Ending => w.no_one_ending.clone(),
        NoOne::MergeInDoubt => w.no_one_merge_in_doubt.clone(),
        NoOne::NoSuchLine(line) => fill(&w.no_such_line, &[("line", line)]),
        NoOne::NoSuchCell(cell) => fill(&w.no_such_cell, &[("cell", &cell.to_string())]),
        NoOne::NotReady(line) => fill(&w.no_one_not_ready, &[("line", line)]),
        NoOne::NoneOfTheLine(line) => fill(&w.no_one_none_of_the_line, &[("line", line)]),
        NoOne::NotSpokenTo(cell) => fill(&w.no_one_not_spoken_to, &[("cell", &cell.to_string())]),
        NoOne::Skipped(cell) => fill(&w.no_one_skipped, &[("cell", &cell.to_string())]),
    }
}

/// Why the architect's remark on a question is not taken, as a clause. A question the work has not is said as the flow
/// says it of any other act.
fn no_remark_clause(waits: &Waits, why: &NoRemark) -> String {
    let w = &waits.refused_why;
    match why {
        NoRemark::Ended => w.no_remark_ended.clone(),
        NoRemark::Empty => w.no_remark_empty.clone(),
        NoRemark::NotReserved(question) => fill(&w.no_remark_not_reserved, &[("question", question)]),
        NoRemark::NoSuchQuestion(question) => fill(&w.no_such_question, &[("question", question)]),
        NoRemark::Withdrawn(question) => fill(&w.no_remark_withdrawn, &[("question", question)]),
        NoRemark::NotTheLatest {
            question,
            version,
            latest: Some(latest),
        } => fill(
            &w.no_remark_not_the_latest,
            &[
                ("question", question),
                ("version", &version.to_string()),
                ("latest", &latest.to_string()),
            ],
        ),
        NoRemark::NotTheLatest {
            question,
            version,
            latest: None,
        } => fill(
            &w.no_remark_no_latest,
            &[("question", question), ("version", &version.to_string())],
        ),
        NoRemark::Answered { question, option } => fill(
            &w.no_remark_answered,
            &[("question", question), ("option", &option.to_string())],
        ),
    }
}

/// The reason of the pause the engine gives a work that is going on and refused what happened to it, from where it
/// came and why it was refused; none for a refusal that is none, a decision that goes round without end.
pub(crate) fn refused_reason(waits: &Waits, from: &Source, refused: &Refused) -> Option<String> {
    if matches!(refused, Refused::WithoutEnd(_)) {
        return None;
    }
    let cause = sentence(&clause(waits, refused));
    Some(fill(
        &waits.paused.refused,
        &[("what", &from.said(waits)), ("why", &cause)],
    ))
}

/// The reason of the pause the engine gives a work whose save the store refused as the work the engine held, with
/// this cause, in the words of the store.
pub(crate) fn unsaved_reason(waits: &Waits, cause: &str) -> String {
    fill(&waits.paused.unsaved, &[("why", &sentence(cause))])
}

/// What a work that takes no pause is, as the observations say it in the flow's words: that it had ended or,
/// `stopping`, that a round of it is being stopped.
pub(crate) fn state_said(waits: &Waits, stopping: bool) -> &str {
    match stopping {
        true => &waits.observed.stopping,
        false => &waits.observed.ended,
    }
}

/// The title and the text of the observation the engine adds for a work that takes no pause, in this `state`
/// ([`state_said`]), and refused what happened to it, which has no pause to say it. None for a refusal that is none.
pub(crate) fn observed(
    waits: &Waits,
    work: WorkNumber,
    state: &str,
    from: &Source,
    refused: &Refused,
) -> Option<(String, String)> {
    if matches!(refused, Refused::WithoutEnd(_)) {
        return None;
    }
    let cause = sentence(&clause(waits, refused));
    let work = work.to_string();
    let text = fill(
        &waits.observed.text,
        &[
            ("work", &work),
            ("state", state),
            ("what", &from.said(waits)),
            ("why", &cause),
        ],
    );
    let title = fill(&waits.observed.title, &[("state", state)]);
    Some((title, text))
}

/// The title and the text of the observation the engine adds for a work whose records were refused as the engine
/// started, and which it holds at fault, so that there is no pause to say it.
pub(crate) fn held_observed(waits: &Waits, work: WorkNumber, from: &Source, refused: &Refused) -> (String, String) {
    let work = work.to_string();
    let text = fill(
        &waits.observed.held_text,
        &[
            ("work", &work),
            ("what", &from.said(waits)),
            ("why", &sentence(&clause(waits, refused))),
        ],
    );
    (waits.observed.held_title.clone(), text)
}

/// The title and the text of the observation the engine adds for a work that takes no pause, in this `state`
/// ([`state_said`]), and lacks what the engine handed out for it, which has no pause to say it.
pub(crate) fn stray_observed(
    waits: &Waits,
    work: WorkNumber,
    state: &str,
    todo: &Effect,
    lacks: &Lacks,
) -> (String, String) {
    let work = work.to_string();
    let text = fill(
        &waits.observed.stray_text,
        &[
            ("work", &work),
            ("state", state),
            ("todo", &todo_said(waits, todo)),
            ("why", &sentence(&lacks_said(waits, lacks))),
        ],
    );
    let title = fill(&waits.observed.stray_title, &[("state", state)]);
    (title, text)
}

/// The title and the text of the observation the engine adds for a work that takes no pause, in this `state`
/// ([`state_said`]), and was not taken by the store as the engine held it, with this cause, in the words of the store,
/// which has no pause to say it.
pub(crate) fn unsaved_observed(waits: &Waits, work: WorkNumber, state: &str, cause: &str) -> (String, String) {
    let work = work.to_string();
    let text = fill(
        &waits.observed.unsaved_text,
        &[("work", &work), ("state", state), ("why", &sentence(cause))],
    );
    let title = fill(&waits.observed.unsaved_title, &[("state", state)]);
    (title, text)
}

/// What the work lacks of what the engine handed out for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lacks {
    /// The flow of this name, which the work runs on, is none the service was given.
    Flow(String),
    /// The flow has no such cell.
    Cell(CellId),
    /// The work has no such run.
    Run(RunId),
    /// The work holds nothing that the round under way of this run was given.
    Given(RunId),
    /// The work has no such halt.
    Halt(HaltId),
    /// Its records cannot be read, for this reason, a clause.
    Records(String),
}

/// What the engine handed out for a work, in the flow's words.
fn todo_said(waits: &Waits, effect: &Effect) -> String {
    let t = &waits.stray_todo;
    match effect {
        Effect::Round { run, .. } => fill(&t.a_round, &[("run", &run.0.to_string())]),
        Effect::Halt { halt: call, .. } => fill(&t.a_halt, &[("halt", &call.0.to_string())]),
        Effect::Withdraw { halt: call } => fill(&t.a_withdrawing, &[("halt", &call.0.to_string())]),
        Effect::Tell { run, .. } => fill(&t.a_telling, &[("run", &run.0.to_string())]),
        Effect::Stop { run } => fill(&t.a_stopping, &[("run", &run.0.to_string())]),
        Effect::Release { .. } => t.a_letting_go.clone(),
        Effect::Ping { line, .. } => fill(&t.a_ping, &[("line", line)]),
    }
}

/// Why the work lacks what the engine handed out for it, in the flow's words.
fn lacks_said(waits: &Waits, lacks: &Lacks) -> String {
    let w = &waits.stray_why;
    match lacks {
        Lacks::Flow(flow) => fill(&w.no_flow, &[("flow", flow)]),
        Lacks::Cell(cell) => fill(&w.no_cell, &[("cell", &cell.to_string())]),
        Lacks::Run(run) => fill(&w.no_run, &[("run", &run.0.to_string())]),
        Lacks::Given(run) => fill(&w.no_given, &[("run", &run.0.to_string())]),
        Lacks::Halt(halt) => fill(&w.no_halt, &[("halt", &halt.0.to_string())]),
        Lacks::Records(why) => why.clone(),
    }
}

/// The reason of the pause the engine gives a work that lacks what it handed out for it.
pub(crate) fn stray_reason(waits: &Waits, todo: &Effect, lacks: &Lacks) -> String {
    fill(
        &waits.paused.stray,
        &[
            ("todo", &todo_said(waits, todo)),
            ("why", &sentence(&lacks_said(waits, lacks))),
        ],
    )
}

/// Why the driver holds a work at fault, as the flow's words say it where they do, as a clause: the page and the
/// architect's record say it alike.
pub fn hold_words(waits: &Waits, hold: &FaultHold) -> String {
    match &hold.cause {
        Some(FaultCause::Refused(Refused::WithoutEnd(_))) => waits.fault.decision_bound.clone(),
        Some(FaultCause::Refused(refused)) => clause(waits, refused),
        Some(FaultCause::Unsaved(fault)) => fault.to_string(),
        None => waits.fault.unknown.clone(),
    }
}

/// Why a work is at fault, as a clause: the cause the driver stopped it for ([`hold_words`]), or the fault the walk of
/// its records finds.
pub(crate) fn fault_words(waits: &Waits, hold: Option<&FaultHold>, walk: impl FnOnce() -> Decision) -> String {
    match hold {
        Some(hold) => hold_words(waits, hold),
        None => match walk() {
            Decision::Fault(fault) => record_fault_words(&fault),
            _ => waits.fault.unknown.clone(),
        },
    }
}

/// What is wrong with records that cannot be those of a work, as a clause.
pub fn record_fault_words(fault: &RecordFault) -> String {
    match fault {
        RecordFault::RunTwice(run) => format!("two runs started as run {}", run.0),
        RecordFault::UnknownRun(run) => format!("an entry names run {}, which never started", run.0),
        RecordFault::UnknownHalt(halt) => format!("a result names halt {}, which was never made", halt.0),
        RecordFault::FinishedTwice(run) => format!("run {} finished twice", run.0),
        RecordFault::WroteTwice(run) => format!("run {} wrote one block twice as it finished", run.0),
        RecordFault::DoneTwice(halt) => format!("halt {} has two results", halt.0),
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
        RecordFault::HaltedAfterEnd(halt) => format!("halt {} was made after its run had ended", halt.0),
        RecordFault::AnswerNoVersion(at) => format!(
            "the answer at place {} names no version of its question that asks it, written before it",
            at.0
        ),
        RecordFault::ReopenedNotCancelled(at) => {
            format!("the work was reopened at place {} with no cancel to reopen", at.0)
        }
        RecordFault::BasisAfterStart(run) => format!("run {} started from a version written after it", run.0),
        RecordFault::BeforeStart(run) => format!("an entry of run {} is before its start", run.0),
        RecordFault::ReturnedBeforeRound(run) => format!("a round of run {} ended before it began", run.0),
    }
}

#[cfg(test)]
mod tests {
    use decide::{Decision, End, RecordFault, RunId};
    use engine::Refused;
    use work::Time;

    use super::fault_words;
    use crate::{FaultCause, FaultHold};

    // Each cause of a work that cannot go on is named apart from the others: the decision limit, a refusal, a save the
    // store did not take, records that cannot be those of a work, and a cause not known. Expectations from the flow's
    // words and the causes' own. Fails where two causes are said alike or one is said as another.
    #[test]
    fn each_cause_of_a_work_at_fault_is_named_apart_from_the_others() {
        let waits = repo_flows::home().waits;
        let hold = |cause| FaultHold { since: Time(0), cause };
        let walk_on = || Decision::Ended(End::Completed);
        let said = |held: &FaultHold| fault_words(&waits, Some(held), walk_on);

        let ran_out = hold(Some(FaultCause::Refused(Refused::WithoutEnd(walk_on()))));
        assert_eq!(said(&ran_out), waits.fault.decision_bound);

        let refused = Refused::NoSuchBlock("text".into());
        let refusal = super::clause(&waits, &refused);
        assert_eq!(said(&hold(Some(FaultCause::Refused(refused)))), refusal);

        let unsaved = store::Fault::Database("the disk is full".to_string());
        let unsaved_words = unsaved.to_string();
        assert_eq!(said(&hold(Some(FaultCause::Unsaved(unsaved)))), unsaved_words);

        let records = || Decision::Fault(RecordFault::RunTwice(RunId(1)));
        assert_eq!(fault_words(&waits, None, records), "two runs started as run 1");

        assert_eq!(said(&hold(None)), waits.fault.unknown);
        assert_eq!(fault_words(&waits, None, walk_on), waits.fault.unknown);
        assert_ne!(waits.fault.decision_bound, waits.fault.unknown);
    }
}
