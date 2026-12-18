//! What the engine says of a work that refused what happened to it, in the words beside the flows
//! (`flow/agents/waits.toml`): the reason of the pause it gives a work that is going on, and the title and text of the
//! observation it adds, of its own project, for a work that had ended or is being stopped, which has no pause to say
//! it. What was refused is said by where it came from ([`Source`]) and why it was refused, the clause of the refusal
//! ([`clause`]), which is also what a person is told whose request the work refuses; what the engine handed out for the
//! work that the work lacks is said by what it was and what the work lacks ([`Lacks`]).

use decide::{BlockId, CellId, End, HaltId, Outsider, RunId};
use engine::remark::NoRemark;
use engine::spoken::NoOne;
use engine::{Effect, Event, Refused};
use flow::agents::{Waits, fill, sentence};
use store::WorkNumber;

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
    /// The engine's pause or letting on of every work going on, together.
    Together,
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
            | Event::WroteForRound { run, .. } => Source::Round { run: *run },
            Event::Done { halt: call, .. }
            | Event::Brought { halt: call, .. }
            | Event::Verified { halt: call, .. }
            | Event::Held { halt: call, .. }
            | Event::ShortOfTime { call, .. } => Source::Call { call: *call },
            Event::WorkflowCancel { key, .. } => Source::Call { call: key.call },
            Event::ForkBegan { run, round, .. } | Event::Forked { run, round, .. } => Source::Fork {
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
            Source::Together => from.together.clone(),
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
    let owner_wait = |text: &Option<String>, key: &str| match text {
        Some(text) => text.clone(),
        None => format!("the flow has no refusal wording for {key}"),
    };
    match refused {
        Refused::WithoutEnd(decision) => fill(&w.without_end, &[("decision", &format!("{decision:?}"))]),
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
        Refused::OwnerWaitChanged => owner_wait(&w.owner_wait_changed, "owner_wait_changed"),
        Refused::CannotWithdrawOwnerWait => owner_wait(&w.cannot_withdraw_owner_wait, "cannot_withdraw_owner_wait"),
        Refused::CannotReleaseOwnerPause => owner_wait(&w.cannot_release_owner_pause, "cannot_release_owner_pause"),
        Refused::NoReasonForTheOwner => w.no_reason_for_the_owner.clone(),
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
