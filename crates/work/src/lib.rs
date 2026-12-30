//! What is kept of a work: its records, and the content the records name. Nothing here is changed once it is
//! written, and nothing is kept that the records already say.
//!
//! The engine's loop adds to a [`Work`] and storage keeps it; both depend on this crate, which depends on the deciding
//! code alone (principle `dependencies-one-way`), so that storage does not depend on the loop.

#[cfg(test)]
#[macro_use]
extern crate test_support;

use std::collections::BTreeMap;
use std::sync::Arc;

use decide::run::{Failure, Limit, Unmet};
use decide::{BlockId, CellId, HaltId, Hindrance, List, Map, Records, RunId, Seq, Who};
use serde::{Deserialize, Serialize};

pub mod began_on;
pub mod check_recovery;
pub mod conflicts;
pub mod conversation;
pub mod end_asked;
pub mod filled;
pub mod flows;
pub mod fork_tree;
pub mod gave;
pub mod keyed;
pub mod made_again;
pub mod measure_cancelled;
pub mod measured;
pub mod observations;
pub mod queried;
pub mod remark;
pub mod restores;
pub mod sessions;
pub mod talk;
pub mod text;
pub mod time;
pub mod timed;

pub use began_on::BeganOn;
pub use conflicts::MainConflict;
pub use decide::{LotCheck, LotChecked, LotOutcome};
pub use end_asked::EndAsked;
pub use filled::{Fill, FillFault, Filled};
pub use flows::{OnFlow, Read, Version, version_of};
pub use gave::{FORK, FORK_RUNS, Gave, RUN_TESTS, TEST_RUNS, VERSION};
pub use keyed::Keyed;
pub use made_again::MadeAgain;
pub use measure_cancelled::MeasureCancelled;
pub use measured::{
    BesideKind, ForkBegan, ForkPaid, Forked, Measured, Measures, Pinged, RanAs, SpentBeside, unended_forks,
};
pub use observations::Observed;
pub use queried::{Queried, QueryOutcome};
pub use remark::Remark;
pub use restores::{Restore, RestoreFile, Restored};
pub use sessions::{Left, LeftBehind, Ran, RanOn, SaidSession, Session, Why};
pub use talk::Talked;
pub use text::{HELD_RESULT_BYTES, Text, TextKey, TextSource, Unreadable};
pub use time::{KeptTime, Stand, Stretch, TurnSpan, Went};
pub use timed::{Reading, Short, ShortHow, ShortOfTime, Source, Timed};

/// Everything kept of one work.
///
/// Each round, call, ping, release and fork the engine hands out is given a copy of the work, which it reads for as
/// long as it runs. The long texts, of the versions, the call results and the blocks handed in, most of a work's bytes,
/// are held only until they are saved and are then left in the store and read from it when wanted ([`Text`]); what is
/// held is shared by the copies. The whole work
/// behind one `Arc` would save nothing: the driver changes the work while a round holds its copy, and the next change
/// would copy it whole. A round given only what it reads would cost about as much and change every reader of a round's
/// work (research/work-copies-measured.md).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Work {
    /// What the deciding code reads.
    pub records: Records,
    /// The content of each version of each block; the version is named by the place of the entry that wrote it, read
    /// through [`Work::content`].
    pub contents: Map<(BlockId, Seq), Text>,
    /// What each round that began was given, by its run and its number in the run, the first being one, in the order
    /// the rounds began ([`Keyed`]). Rows a store kept before it kept that order come back in the order of their keys
    /// within each save that kept them.
    pub given: Keyed<(RunId, usize), Given>,
    /// Each time something was filled into the session of a try of a round, in order: what a session holds is read
    /// from here, and from what the rounds that ran in it handed in, never worked out again (design document
    /// `data-and-context`, 13). A try may be filled more than once, as when its session is begun anew under it.
    pub filled: List<Filled>,
    /// What came back at the end of each round that ended while its run was open, by its run and its number in the
    /// run, the first being one, in the order the rounds ended ([`Keyed`]); rows a store kept before it kept that order
    /// come back in the order of their keys within each save that kept them. A round that ended after its run was
    /// abandoned has none: what came back was dropped. Each is held once, and a copy of the work shares it.
    pub back: Keyed<(RunId, usize), Arc<Back>>,
    /// The engine's versions of questions made outside a round return, by their places. A test's question or a
    /// completion question's withdrawal keeps the words used at the time. What the engine asks as a round ends is
    /// kept with what came back from the round.
    pub asked_at_finish: Map<Seq, Question>,
    /// What each halt is, in the order the halts were made ([`Keyed`]). Rows a store kept before it kept that order
    /// come back in the order of their keys within each save that kept them.
    pub halts: Keyed<HaltId, Halt>,
    /// The result of each halt that has one, but of a call of a tool whose results are not kept once the work was read
    /// from the store again: the records keep no text of those, which is held here only from the call's answer on, for
    /// the rounds given it (module [`made_again`]); in the order the halts had their results ([`Keyed`]). Rows a store
    /// kept before it kept that order come back in the order of their keys within each save that kept them. Of a result
    /// a datum gives, it is where in the datum's version the text stands (module [`gave`]), so it is read through
    /// [`Work::result_text`].
    pub results: Keyed<HaltId, Text>,
    /// Each call that had its result and was made again, because the work did not hold its result, in order (module
    /// [`made_again`]).
    pub made_again: List<MadeAgain>,
    /// Each round asked to end, in order (module [`end_asked`]).
    pub end_asked: List<EndAsked>,
    /// Each measurement cancelled, in order (module [`measure_cancelled`]).
    pub measures_cancelled: List<MeasureCancelled>,
    /// What came of each answer to a `query` call that was taken, in order (module [`queried`]).
    pub query_outcomes: List<Queried>,
    /// Of each call of a tool judged as its return was taken, the call that first asked the same request among the
    /// calls of its cell's row and of its return: itself where the request is new. A call taken before this was judged
    /// has none, unless the records of new requests named it as new.
    pub first_asked: Keyed<HaltId, HaltId>,
    /// The calls whose results brought in what the records hold nowhere else, as a read of the project's host does: the
    /// records keep their text, whatever the files of their tools say of keeping results. Held in memory from the
    /// answer on, until the text is kept; a work read from the store again holds the text itself, and none of these.
    pub brought: Map<HaltId, ()>,
    /// What each round that ended took, by its run and its number in the run, the first being one, in the order the
    /// rounds ended ([`Keyed`]). Rows a store kept before it kept that order come back in the order of their keys
    /// within each save that kept them.
    pub spent: Keyed<(RunId, usize), Spent>,
    /// How long each round of an act that came back waited for the other works of the lot its work merges with and for
    /// the project's repository, in milliseconds, by its run and its number in the run, in the order the rounds ended ([`Keyed`]): the history of
    /// the act's time takes the round's time without it, as the round's limit did. A round that waited for none has no
    /// entry.
    pub waited: Keyed<(RunId, usize), u64>,
    /// When each thing that happened was taken, in order: the first place given to its entries, and the time.
    pub moments: List<Moment>,
    /// Each new session of a line that began, in order.
    pub sessions: List<Session>,
    /// Each try of an agent's round that began, with what it ran on, in order.
    pub ran: List<Ran>,
    /// The observations its runs kept as each finished, in the order they were kept (module [`observations`]).
    pub observed: observations::Observations,
    /// What the calls of each try of an agent's round to the model came to, where its carrier said, in order.
    pub measured: List<Measured>,
    /// Each try of an agent's round whose program left processes running as it ended, which were stopped, in order.
    pub left_behind: List<LeftBehind>,
    /// Each try of an agent's round whose program said the session it ran in by its own id, in order.
    pub said_sessions: List<SaidSession>,
    /// Each keep-warm ping of a line's session, in order.
    pub pinged: List<Pinged>,
    /// Each fork of a round's session asked a question, in order.
    pub forked: List<Forked>,
    /// Each fork this work asked of another work's round and paid for, in order.
    pub paid: List<ForkPaid>,
    /// Each fork of a round's session that began, before its program was started, in order ([`unended_forks`]).
    pub fork_began: List<ForkBegan>,
    /// The commit of the branch each round of a line that changes only the project's tests began on, in order (module
    /// [`began_on`]).
    pub began_on: List<BeganOn>,
    /// Each time main did not merge into the work's branch as a run started, in order (module [`conflicts`]).
    pub main_conflicts: List<MainConflict>,
    /// Each restore of files a round changed outside the project's tests that the engine is to make, and what came of
    /// each, in order (module [`restores`]).
    pub restores: List<Restore>,
    pub restored: List<Restored>,
    /// Requests to cancel a pushed workflow, and the answers known for certain, keyed by request and whether answered.
    pub workflow_cancellations: Keyed<(WorkflowCancelKey, bool), WorkflowCancellation>,
    /// Hosted workflow operations, indexed by check run and record position.
    pub check_ci: Keyed<(RunId, Seq), CheckCi>,
    /// Derived lookup positions rebuilt as hosted operations are loaded.
    pub check_recovery: check_recovery::CheckRecovery,
    /// What each run of the project's CI said of how long its tests and jobs took, in order (module [`timed`]).
    pub timed: List<Timed>,
    /// Each call of `run_tests` whose tests the budget of the fast workflow kept from their end, in order (module
    /// [`timed`]).
    pub short_of_time: List<ShortOfTime>,
    /// Each pull request the host of the work's repository found the work checked through, in order, where it is
    /// another than the one before: the latest is the work's.
    pub pulls: List<Pulled>,
    /// Each merge the engine made of the work's branch, with the commit the check judged and the commit the merge
    /// landed, in order.
    pub merges: List<Merged>,
    /// Why the work's item was cancelled, by the place of each cancel, as whoever cancelled it said; none for a cancel
    /// where nothing was said, as one kept before a cancel said why.
    pub why_cancelled: Map<Seq, String>,
    /// Why the work's item was reopened, by the place of each reopen, as whoever reopened it said.
    pub why_reopened: Map<Seq, String>,
    /// Each version of its flow the work was put on, in order (module [`flows`]).
    pub flows: List<OnFlow>,
    /// How whoever holds the work read what it recorded before each of its entries in `flows`, in order: no record, and
    /// none of a work as the store gives it.
    pub readings: List<Read>,
    /// What its time went to, kept each time it ended, in order (module [`time`]).
    pub kept_time: List<KeptTime>,
    /// Each message between two participants of its item's talk, in order (module [`talk`]).
    pub talked: List<Talked>,
    /// Each accepted answer to an item question, in order.
    pub item_answers: List<talk::ItemAnswer>,
    /// Each item question the architect took back, in order.
    pub item_withdrawals: List<talk::ItemWithdrawal>,
    /// The index made from the talk's questions and answers.
    pub talk_questions: talk::Questions,
    /// Each remark of the architect's on a question put to the owner, in order (module [`remark`]).
    pub remarks: List<Remark>,
    pub wait_wakes: List<remark::Wake>,
    pub pending_wakes: decide::SharedMap<remark::WaitMark, remark::WakeCause>,
    /// Positions of the latest explicit reservation decisions, indexed by question version.
    pub remark_reservations: decide::SharedMap<Seq, usize>,
    /// Positions of active waiting marks, indexed by question version.
    pub remark_marks: decide::SharedMap<Seq, usize>,
    /// Who did each thing a person did to the work, and why where they gave a reason of the thing's own, by the place
    /// its moment begins at ([`Moment::from`]): a thing the engine did has none, and so has one a person did before who
    /// did it was kept. Read an entry's by [`Work::acted_for`].
    pub acted: Map<Seq, Acted>,
}

/// Who does a thing to a work that a person does: the owner, on the owner's page; a session, such as the assistant's, by
/// the name it gave itself to the command line; or an agent whose issuing run the engine knows. The store keeps
/// the actor as JSON, including the project for an architect and the line name for an item's own agent.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Actor {
    Owner,
    /// A message of an item's own line. A send names its call, an answer its accepted return.
    /// No name supplied on a request can construct this actor.
    Line {
        line: String,
        work: u64,
        run: RunId,
        call: Option<HaltId>,
    },
    Session(String),
    /// The architect of a project, which is the work of the project's root item, with the run of that work and the call
    /// of its round that asked for the thing. The engine names it from the call it carries out; no request can
    /// ([`Actor::named`]).
    Architect {
        /// The project, by the name the installation's settings give it.
        project: String,
        /// The number of the work of the project's root item.
        work: u64,
        run: RunId,
        call: HaltId,
    },
}

/// The names a session may not give itself: `owner`, which says the owner's page, and the engine's own.
const NOT_A_SESSION: [&str; 2] = ["owner", "engine"];

/// The name a project's architect tells the overseer something by, with the act `tell`, in place of the name of the
/// project whose architect it tells: the overseer is the session outside the engine that does for the projects'
/// architects what they cannot. The installation's settings name no project so, so that the name has one meaning.
pub const OVERSEER: &str = "overseer";

impl Actor {
    /// Whether the actor is this project's architect, including its earlier runs and calls.
    pub fn is_architect_of(&self, project: &str) -> bool {
        matches!(self, Self::Architect { project: maker, .. } if maker == project)
    }

    /// Only these actors can release a stopped exchange.
    pub fn is_owner_or_overseer(&self) -> bool {
        matches!(self, Self::Owner) || matches!(self, Self::Session(name) if name == OVERSEER)
    }

    /// The actor a request names: `owner`, or `session:<name>`. A name that is `owner` or the engine's, that is empty,
    /// or that holds a space or a control character, is refused, with why. No request names the architect of a project.
    pub fn named(text: &str) -> Result<Actor, String> {
        if text == "owner" {
            return Ok(Actor::Owner);
        }
        let Some(name) = text.strip_prefix("session:") else {
            return Err(format!(
                "`{text}` names neither the owner (`owner`) nor a session (`session:NAME`)"
            ));
        };
        if name.is_empty() || name.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return Err(format!(
                "the session's name `{name}` is empty or holds a space or a control character"
            ));
        }
        if NOT_A_SESSION.iter().any(|not| name.eq_ignore_ascii_case(not)) {
            return Err(format!("`{name}` is not a name a session may give itself"));
        }
        Ok(Actor::Session(name.to_string()))
    }
}

/// Who did a thing to a work that a person did, and why where the thing has no reason of its own among the work's
/// records: a text written to a block and a letting on carry the reason given for them here, and every other thing
/// keeps its own.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Acted {
    pub by: Actor,
    pub why: Option<String>,
}

impl Acted {
    /// A thing done by this actor, with no reason of its own to keep here.
    pub fn by(by: Actor) -> Acted {
        Acted { by, why: None }
    }
}

/// How much of each of a work's lists a reading of all of them reads: the whole list, or its last entry alone.
#[derive(Clone, Copy)]
enum Extent {
    Whole,
    Last,
}

impl Extent {
    /// The entries of the list this reading reads, each counted as read.
    fn of<T>(self, list: &List<T>) -> &[T] {
        match self {
            Extent::Whole => list.after(0),
            Extent::Last => list.after(list.len().saturating_sub(1)),
        }
    }
}

/// The work's own lists, those beside its records, in the order they are read: `$then!` is given `$args`, then a
/// semicolon, then each of them, so that every reading of all of them is written from this one list.
macro_rules! own_lists {
    ($w:expr, $then:ident, $($args:tt)*) => {
        $then!(
            $($args)*;
            $w.sessions,
            $w.filled,
            $w.ran,
            $w.measured,
            $w.left_behind,
            $w.said_sessions,
            $w.pinged,
            $w.forked,
            $w.paid,
            $w.fork_began,
            $w.began_on,
            $w.main_conflicts,
            $w.restores,
            $w.restored,
            $w.timed,
            $w.short_of_time,
            $w.pulls,
            $w.merges,
            $w.flows,
            $w.kept_time,
            $w.talked,
            $w.item_answers,
            $w.item_withdrawals,
            $w.remarks,
            $w.wait_wakes,
            $w.made_again,
            $w.end_asked,
            $w.measures_cancelled,
            $w.query_outcomes
        )
    };
}

/// The place of each entry of the lists, each list read as far as `$read` says, one list after another.
macro_rules! chained_places {
    ($read:expr; $first:expr $(, $rest:expr)*) => {
        ($read.of(&$first).iter().map(|e| e.at)) $(.chain($read.of(&$rest).iter().map(|e| e.at)))*
    };
}

/// The latest place of every entry of the lists, each list read whole in turn: the latest over all of a list's entries,
/// not its last entry alone, an empty list passed by its length. A loop for each list, with no iterator chained over
/// them, as a chain passes each entry up through every list after it, which a build with debug assertions pays for at
/// every step.
#[cfg(debug_assertions)]
macro_rules! latest_of_every_entry {
    (; $($list:expr),*) => {{
        let mut latest: Option<Seq> = None;
        $(
            if !$list.is_empty() {
                for entry in $list.after(0) {
                    latest = latest.max(Some(entry.at));
                }
            }
        )*
        latest
    }};
}

impl Work {
    pub fn keep_check_ci(&mut self, entry: CheckCi) {
        self.check_recovery.keep(&entry, &self.check_ci);
        self.check_ci.insert((entry.run, entry.at), entry);
    }

    /// The hosted operations of one check run, in the order they were kept across its rounds.
    pub fn check_ci_of(&self, run: RunId) -> impl Iterator<Item = &CheckCi> {
        self.check_ci
            .range((run, Seq(0))..=(run, Seq(u64::MAX)))
            .map(|(_, entry)| entry)
    }

    /// What is kept of this work, with these records in the place of its own: for reading the work as its records
    /// stood at an earlier place. Each field is named, so that a field added to [`Work`] is a compile error here until
    /// it is carried over; the work's own records are not copied, for they are not the ones asked for.
    pub fn on_records(&self, records: Records) -> Work {
        let Work {
            records: _,
            contents,
            given,
            filled,
            back,
            asked_at_finish,
            halts,
            results,
            made_again,
            end_asked,
            measures_cancelled,
            query_outcomes,
            first_asked,
            brought,
            spent,
            waited,
            moments,
            sessions,
            ran,
            observed,
            measured,
            left_behind,
            said_sessions,
            pinged,
            forked,
            paid,
            fork_began,
            began_on,
            main_conflicts,
            restores,
            restored,
            workflow_cancellations,
            check_ci,
            check_recovery,
            timed,
            short_of_time,
            pulls,
            merges,
            why_cancelled,
            why_reopened,
            flows,
            readings,
            kept_time,
            talked,
            item_answers,
            item_withdrawals,
            talk_questions,
            remarks,
            wait_wakes,
            pending_wakes,
            remark_reservations,
            remark_marks,
            acted,
        } = self;
        Work {
            records,
            contents: contents.clone(),
            given: given.clone(),
            filled: filled.clone(),
            back: back.clone(),
            asked_at_finish: asked_at_finish.clone(),
            halts: halts.clone(),
            results: results.clone(),
            made_again: made_again.clone(),
            end_asked: end_asked.clone(),
            measures_cancelled: measures_cancelled.clone(),
            query_outcomes: query_outcomes.clone(),
            first_asked: first_asked.clone(),
            brought: brought.clone(),
            spent: spent.clone(),
            waited: waited.clone(),
            moments: moments.clone(),
            sessions: sessions.clone(),
            ran: ran.clone(),
            observed: observed.clone(),
            measured: measured.clone(),
            left_behind: left_behind.clone(),
            said_sessions: said_sessions.clone(),
            pinged: pinged.clone(),
            forked: forked.clone(),
            paid: paid.clone(),
            fork_began: fork_began.clone(),
            began_on: began_on.clone(),
            main_conflicts: main_conflicts.clone(),
            restores: restores.clone(),
            restored: restored.clone(),
            workflow_cancellations: workflow_cancellations.clone(),
            check_ci: check_ci.clone(),
            check_recovery: check_recovery.clone(),
            timed: timed.clone(),
            short_of_time: short_of_time.clone(),
            pulls: pulls.clone(),
            merges: merges.clone(),
            why_cancelled: why_cancelled.clone(),
            why_reopened: why_reopened.clone(),
            flows: flows.clone(),
            readings: readings.clone(),
            kept_time: kept_time.clone(),
            talked: talked.clone(),
            item_answers: item_answers.clone(),
            item_withdrawals: item_withdrawals.clone(),
            talk_questions: talk_questions.clone(),
            remarks: remarks.clone(),
            wait_wakes: wait_wakes.clone(),
            pending_wakes: pending_wakes.clone(),
            remark_reservations: remark_reservations.clone(),
            remark_marks: remark_marks.clone(),
            acted: acted.clone(),
        }
    }

    /// Holds the work's records, and each of its lists and maps kept by the place of their entries, from the place on
    /// ([`decide::List::hold_from`], [`decide::Map::hold_from`]): what lies before is not held, but each list's last
    /// entry, and the moment that covers the place, so that the time of every entry held is read. A map kept by the
    /// places of a list's entries is held from the first entry its list holds where that comes before the place, so
    /// that what is kept of every entry held is read. What the work keeps by a run, a call or a block, and the
    /// observations, kept by none, are held whole. Whether the work was held: it is kept whole where its records are
    /// ([`decide::Records::hold_from`]).
    #[must_use]
    pub fn hold_from(&mut self, place: Seq) -> bool {
        /// Holds the list from its first entry at or after the place, each entry's place as `at` gives it, read without
        /// counting.
        fn hold<T>(list: &mut List<T>, place: Seq, at: impl Fn(&T) -> Seq) {
            let position = list.partition_point_held(|entry| at(entry) < place);
            list.hold_from(position);
        }
        if !self.records.hold_from(place) {
            return false;
        }
        // The key a map kept by the places of a list's entries is held from: the first entry the list holds where that
        // comes before the place, as a list holds its last entry whatever it drops, and else the place.
        // default: a list that holds no entry has no key of its own to keep, so its map is held from the place.
        let key = |first: Option<Seq>| first.map_or(place, |at| at.min(place));
        // The moment that covers the place is the latest that began at it or before.
        let covering = self.moments.partition_point_held(|m| m.from <= place).saturating_sub(1);
        self.moments.hold_from(covering);
        hold(&mut self.filled, place, |e| e.at);
        hold(&mut self.made_again, place, |e| e.at);
        hold(&mut self.end_asked, place, |e| e.at);
        hold(&mut self.measures_cancelled, place, |e| e.at);
        hold(&mut self.query_outcomes, place, |e| e.at);
        hold(&mut self.sessions, place, |e| e.at);
        hold(&mut self.ran, place, |e| e.at);
        hold(&mut self.measured, place, |e| e.at);
        hold(&mut self.left_behind, place, |e| e.at);
        hold(&mut self.said_sessions, place, |e| e.at);
        hold(&mut self.pinged, place, |e| e.at);
        hold(&mut self.forked, place, |e| e.at);
        hold(&mut self.paid, place, |e| e.at);
        hold(&mut self.fork_began, place, |e| e.at);
        hold(&mut self.began_on, place, |e| e.at);
        hold(&mut self.main_conflicts, place, |e| e.at);
        hold(&mut self.restores, place, |e| e.at);
        hold(&mut self.restored, place, |e| e.at);
        hold(&mut self.timed, place, |e| e.at);
        hold(&mut self.short_of_time, place, |e| e.at);
        hold(&mut self.pulls, place, |e| e.at);
        hold(&mut self.merges, place, |e| e.at);
        hold(&mut self.flows, place, |e| e.at);
        hold(&mut self.readings, place, |e| e.at);
        hold(&mut self.kept_time, place, |e| e.at);
        hold(&mut self.talked, place, |e| e.at);
        hold(&mut self.item_answers, place, |e| e.at);
        hold(&mut self.item_withdrawals, place, |e| e.at);
        hold(&mut self.remarks, place, |e| e.at);
        hold(&mut self.wait_wakes, place, |e| e.at);
        let r = &self.records;
        self.asked_at_finish
            .hold_from(key(r.questions.first_held().map(|q| q.at)));
        self.why_cancelled.hold_from(key(r.cancels.first_held().copied()));
        self.why_reopened.hold_from(key(r.reopens.first_held().copied()));
        self.acted.hold_from(key(self.moments.first_held().map(|m| m.from)));
        true
    }

    /// Whether the work holds every entry of its records and of its lists and maps kept by place, none held from a place
    /// on ([`Work::hold_from`]).
    pub fn holds_every_entry(&self) -> bool {
        // Each list and map in turn, with no array gathered first, as an unoptimised build pays for every step of one.
        self.records.holds_every_entry()
            && self.moments.held_from() == 0
            && self.filled.held_from() == 0
            && self.made_again.held_from() == 0
            && self.end_asked.held_from() == 0
            && self.measures_cancelled.held_from() == 0
            && self.query_outcomes.held_from() == 0
            && self.sessions.held_from() == 0
            && self.ran.held_from() == 0
            && self.measured.held_from() == 0
            && self.left_behind.held_from() == 0
            && self.said_sessions.held_from() == 0
            && self.pinged.held_from() == 0
            && self.forked.held_from() == 0
            && self.paid.held_from() == 0
            && self.fork_began.held_from() == 0
            && self.began_on.held_from() == 0
            && self.main_conflicts.held_from() == 0
            && self.restores.held_from() == 0
            && self.restored.held_from() == 0
            && self.timed.held_from() == 0
            && self.short_of_time.held_from() == 0
            && self.pulls.held_from() == 0
            && self.merges.held_from() == 0
            && self.flows.held_from() == 0
            && self.readings.held_from() == 0
            && self.kept_time.held_from() == 0
            && self.talked.held_from() == 0
            && self.item_answers.held_from() == 0
            && self.item_withdrawals.held_from() == 0
            && self.remarks.held_from() == 0
            && self.wait_wakes.held_from() == 0
            && self.asked_at_finish.held_from().is_none()
            && self.why_cancelled.held_from().is_none()
            && self.why_reopened.held_from().is_none()
            && self.acted.held_from().is_none()
    }

    /// Who did the thing the entry at this place belongs to, and why where a reason was kept with it: none for a thing
    /// the engine did, and for one a person did before who did it was kept.
    pub fn acted_for(&self, place: Seq) -> Option<&Acted> {
        let after = self.moments.partition_point(|m| m.from <= place);
        let moment = &self.moments[after.checked_sub(1)?];
        self.acted.get(&moment.from)
    }

    /// The next place in the order of what happened to the work: one after the latest entry of its records. Whoever
    /// adds an entry to the records asks for it, and gives the entry this place. The engine adds each entry at the
    /// next place, at the end of its list, so the latest entry is the last of one of the lists: the last entry of each
    /// list is read alone, and a build with debug assertions holds the place to the one after the latest of every entry,
    /// read without counting it: of the records' lists, the latest the index kept of them read and the entries added
    /// since ([`decide::Records::latest_place`]), and of the work's own lists, every entry of each, read whole in turn.
    pub fn tick(&self) -> Seq {
        // default: a work with no entry has none to follow, so its next place is the first.
        let next = Seq(self.places(Extent::Last).map(|at| at.0).max().unwrap_or(0) + 1);
        // Of records that hold their lists from a place on, the entries before are not there to hold the place to.
        #[cfg(debug_assertions)]
        {
            if self.holds_every_entry() {
                let latest = decide::uncounted(|| {
                    let own = own_lists!(self, latest_of_every_entry,);
                    let cancellations = self.workflow_cancellations.in_order().map(|(_, entry)| entry.at).max();
                    let check_ci = self.check_ci.in_order().map(|(_, entry)| entry.at).max();
                    self.records.latest_place().max(own).max(cancellations).max(check_ci)
                });
                // default: as above, a work with no entry has the first place next.
                let whole = Seq(latest.map_or(0, |at| at.0) + 1);
                assert!(
                    whole == next,
                    "the latest entry of the work is the last of one of its lists, and the next place is {}",
                    next.0
                );
            }
        }
        next
    }

    /// The place of the earliest entry of the work that no moment covers, so that [`Work::time_of`] has no time for it:
    /// none where every entry has a time, as every work the engine writes does. The entry at place 0, which puts the
    /// work on its flow as it is added ([`Work::added_on`]), comes before every moment and is no entry that lacks one.
    pub fn untimed(&self) -> Option<Seq> {
        self.places(Extent::Whole)
            .filter(|at| at.0 > 0)
            .min()
            .filter(|at| self.time_of(*at).is_none())
    }

    /// The place of each entry of the work, kind by kind, each list read as far as `read` says: whole, or its last
    /// entry alone.
    fn places(&self, read: Extent) -> impl Iterator<Item = Seq> + '_ {
        self.record_places(read).chain(self.own_places(read))
    }

    /// The place of each entry of the work's records, kind by kind, each list read as far as `read` says.
    fn record_places(&self, read: Extent) -> impl Iterator<Item = Seq> + '_ {
        let r = &self.records;
        (read.of(&r.started).iter().map(|e| e.at))
            .chain(read.of(&r.rounds).iter().map(|e| e.at))
            .chain(read.of(&r.returned).iter().map(|e| e.at))
            .chain(read.of(&r.halted).iter().map(|e| e.at))
            .chain(read.of(&r.done).iter().map(|e| e.at))
            .chain(read.of(&r.held).iter().map(|e| e.at))
            .chain(read.of(&r.finished).iter().map(|e| e.at))
            .chain(read.of(&r.abandoned).iter().map(|e| e.at))
            .chain(read.of(&r.put_in).iter().map(|e| e.at))
            .chain(read.of(&r.hurried).iter().map(|e| e.at))
            .chain(read.of(&r.written).iter().map(|e| e.at))
            .chain(read.of(&r.questions).iter().map(|e| e.at))
            .chain(read.of(&r.answers).iter().map(|e| e.at))
            .chain(read.of(&r.let_go).iter().map(|e| e.at))
            .chain(read.of(&r.exchange_releases).iter().map(|e| e.at))
            .chain(read.of(&r.pauses).iter().map(|e| e.at))
            .chain(read.of(&r.owner_wait_withdrawals).iter().map(|e| e.at))
            .chain(read.of(&r.cancels).iter().copied())
            .chain(read.of(&r.reopens).iter().copied())
            .chain(read.of(&r.outside_merges).iter().map(|e| e.at))
            .chain(read.of(&r.releases).iter().copied())
            .chain(read.of(&r.follows).iter().map(|e| e.at))
            .chain(read.of(&r.clears).iter().map(|e| e.at))
            .chain(read.of(&r.read_marks).iter().map(|e| e.at))
            .chain(read.of(&r.merge_sent).iter().map(|e| e.at))
            .chain(read.of(&r.merge_settled).iter().map(|e| e.at))
            .chain(read.of(&r.gathered).iter().map(|e| e.at))
            .chain(read.of(&r.call_progress).iter().map(|e| e.at))
            .chain(read.of(&r.slot_holds).iter().map(|e| e.at))
            .chain(read.of(&r.lot_checks).iter().map(|e| e.at))
    }

    /// The place of each entry the work keeps beside its records, kind by kind, read as far as `read` says.
    fn own_places(&self, read: Extent) -> impl Iterator<Item = Seq> + '_ {
        fn keyed_places<K: Ord + Clone, V>(
            read: Extent,
            kept: &Keyed<K, V>,
            place: impl Fn(&V) -> Seq,
        ) -> impl Iterator<Item = Seq> {
            let (last, take) = match read {
                Extent::Whole => (None, usize::MAX),
                Extent::Last => (kept.last_came(), 0),
            };
            last.into_iter()
                .chain(kept.in_order().take(take))
                .map(move |(_, entry)| place(entry))
        }
        own_lists!(self, chained_places, read)
            .chain(keyed_places(read, &self.workflow_cancellations, |entry| entry.at))
            .chain(keyed_places(read, &self.check_ci, |entry| entry.at))
    }

    /// When the entry at this place was added: the time of the thing that happened it belongs to. A place after the
    /// last entry gives the time of the last thing that happened, and a place before the first gives none. Every entry
    /// of a work the store gives has a time: the store refuses one that does not ([`Work::untimed`]).
    pub fn time_of(&self, place: Seq) -> Option<Time> {
        self.time_of_with_probes(place, || {})
    }

    /// Looks up the time as [`Work::time_of`] does and calls `probe` for each moment compared during the search.
    #[doc(hidden)]
    pub fn time_of_with_probes(&self, place: Seq, mut probe: impl FnMut()) -> Option<Time> {
        // The moments are in the order of their places: the latest at or before this place is found by halving.
        let after = self.moments.partition_point(|m| {
            probe();
            m.from <= place
        });
        after.checked_sub(1).map(|i| self.moments[i].at)
    }

    /// The launch of the engine that took the entry at this place: that of the thing that happened it belongs to, found as
    /// [`Work::time_of`] finds its time. None where the place is before the first thing taken, and where the thing was
    /// taken before launches were kept.
    pub fn launch_of(&self, place: Seq) -> Option<LaunchId> {
        let after = self.moments.partition_point(|m| m.from <= place);
        after.checked_sub(1).and_then(|i| self.moments[i].launch)
    }

    /// The application of settings the engine ran with as it took the entry at this place, found as [`Work::launch_of`]
    /// finds the launch, by its number in `settings_applied`. None where the entry was taken on the settings its launch
    /// began with, and where the place is before the first thing taken.
    pub fn applied_of(&self, place: Seq) -> Option<u64> {
        let after = self.moments.partition_point(|m| m.from <= place);
        after.checked_sub(1).and_then(|i| self.moments[i].applied)
    }

    /// A time a thing is taken at, not before the latest moment the work keeps. A step of the work decides, and keeps its
    /// moment, on this time, so that the moments keep the order of their times however the clock the time came from was
    /// set: a reading of a stretch of the work's time finds its place by halving the moments, which needs them in that
    /// order, and a work whose moments once broke it is read whole for the rest of its life. A time set back repeats
    /// the latest moment's time; the launch is the one given.
    pub fn not_before_last(&self, taken: Taken) -> Taken {
        // default: a work with no moment yet has none to follow.
        let at = self.moments.last().map_or(taken.at, |last| taken.at.max(last.at));
        Taken { at, ..taken }
    }

    /// What the work's calls beside its rounds took, in the order of what happened to it: each keep-warm ping and each
    /// fork it pays for. What a work spent in all is its rounds' and these.
    pub fn spent_beside_rounds(&self) -> Vec<SpentBeside> {
        self.spent_beside_after(0, 0, 0)
    }

    /// The calls beside the rounds after the first `pings` keep-warm pings, the first `forks` forks of its rounds and
    /// the first `paid` forks it asked of other works, as
    /// [`Work::spent_beside_rounds`] gives them: what a reading that read those reads of what was added since. A count
    /// past a list's end reads none of it.
    pub fn spent_beside_after(&self, pings: usize, forks: usize, paid: usize) -> Vec<SpentBeside> {
        // A count past a list's end leaves none of it to read, as documented.
        let pinged = self.pinged.after(pings);
        let forked = self.forked.after(forks);
        let paid = self.paid.after(paid);
        let pings = pinged.iter().map(|p| SpentBeside {
            at: p.at,
            kind: BesideKind::Ping,
            spent: p.spent,
        });
        let beside = |at, took| SpentBeside {
            at,
            kind: BesideKind::Fork,
            spent: Spent { took, ..Spent::NOTHING },
        };
        // A fork of a round of this work that another work pays for is that work's spend.
        let forks = forked
            .iter()
            .filter(|f| f.payer.is_none())
            .map(|f| beside(f.at, f.took));
        let asked = paid.iter().map(|p| beside(p.at, p.took));
        let mut all: Vec<SpentBeside> = pings.chain(forks).chain(asked).collect();
        all.sort_by_key(|b| b.at);
        all
    }

    /// A name no run and no halt of the work has yet: one after the latest. Whoever starts a run or makes a halt asks
    /// for it, and names the run or the halt so. The engine names each one after the latest, at the end of its list, so
    /// the latest name is that of the last start or of the last halt: those two are read alone, and a build with debug
    /// assertions holds the name to the one after the largest of every start and halt, read without counting them.
    pub fn name(&self) -> u64 {
        let r = &self.records;
        let latest = (r.started.last().map(|s| s.run.0)).max(r.halted.last().map(|c| c.halt.0));
        // default: a work with no run or call has no name taken, so the first name is one.
        let next = latest.unwrap_or(0) + 1;
        // Of records that hold their lists from a place on, the starts and halts before are not there to hold it to.
        #[cfg(debug_assertions)]
        {
            if self.holds_every_entry() {
                let whole = decide::uncounted(|| {
                    let names = (r.started.iter().map(|s| s.run.0)).chain(r.halted.iter().map(|c| c.halt.0));
                    // default: as above, a work with no run or call has the first name next.
                    names.max().unwrap_or(0) + 1
                });
                assert!(
                    whole == next,
                    "the latest name of the work is that of its last start or its last halt, and the next is {next}"
                );
            }
        }
        next
    }

    /// The content of the version of the block written at this place, read; none where the work keeps no such version.
    pub fn content(&self, block: &BlockId, at: Seq) -> Result<Option<Arc<str>>, Unreadable> {
        self.contents.get(&(block.clone(), at)).map(Text::read).transpose()
    }

    /// The run of the cell whose round is under way, where one is: a run that has neither finished nor been abandoned
    /// and has begun more rounds than have ended, as the index kept of the records finds it among the runs whose rounds
    /// are under way.
    pub fn run_under_way(&self, cell: &CellId) -> Option<RunId> {
        self.records.run_under_way(cell)
    }

    /// Whether a merge request the engine sent for the work may be on main: some request has no answer yet, or the answer
    /// of one is that it landed. A request answered as not landed is no longer in doubt, and a work that sent none has
    /// none. Every request counts, not the latest alone: a request left with no answer stays in doubt however a later
    /// one was answered, until the host says what became of it.
    pub fn merge_may_have_landed(&self) -> bool {
        let r = &self.records;
        r.merge_sent.iter().any(|sent| {
            r.merge_settled
                .iter()
                .find(|s| s.sent == sent.at)
                .is_none_or(|s| s.landed)
        })
    }

    /// Whether a round of the work or a tool run for it is under way: a round began and has not ended, whatever became
    /// of its run, or a call of a tool was made and has no result. Either may change what the work's branch and
    /// worktree hold at any moment.
    pub fn under_way(&self) -> bool {
        let tool = |call: &HaltId| matches!(self.halts.get(call), Some(Halt::Asked(Ask::Tool { .. })));
        self.records.any_round_unended() || (self.records.open_halts().iter()).any(|c| tool(&c.halt))
    }
}

/// A cancellation targets one run from a work's trial push. Its original attempt is always attempt 1.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct WorkflowCancelKey {
    pub call: HaltId,
    pub repository: String,
    pub run: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkflowCancellation {
    pub at: Seq,
    pub state: WorkflowCancelState,
}

/// A hosted operation belonging to a merge check, ordered with the work's round records.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckCi {
    pub at: Seq,
    pub run: RunId,
    pub round: usize,
    pub operation: CheckCiOperation,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CheckCiOperation {
    /// The commits a formal lot checked before it asked the host to judge them.
    Basis(CheckCiBasis),
    /// The original basis and dispatch records a replacement formal check took over.
    Adopt {
        basis: CheckCiPlace,
        operations: Vec<CheckCiPlace>,
    },
    /// The immediately preceding formal check whose dispatches can be matched on demand.
    Handoff {
        basis: CheckCiPlace,
        predecessor: RunId,
    },
    /// The current check matched a recovered operation's effective inputs and can act on it.
    Claim {
        workflow: String,
        call: String,
    },
    Retire {
        workflow: String,
        call: String,
    },
    Dispatch {
        workflow: String,
        call: String,
        /// The commit the workflow checks, which may differ from the dispatch branch head.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        commit: Option<String>,
        /// How long the check waits to discover this dispatch, in milliseconds.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        discovery_ms: Option<u64>,
        /// The runner sent with the dispatch.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        runner: Option<String>,
        /// The effective inputs and dispatch destination, kept before the request is sent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        evidence: Option<CheckCiDispatch>,
        /// The lot that reserved this prefix for early completion.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        prefix_completion: Option<PrefixCompletion>,
    },
    Listed {
        workflow: String,
        call: String,
        #[serde(default)]
        ids: Vec<u64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        confirmed: Option<CheckCiRun>,
    },
    DispatchReceipt {
        workflow: String,
        call: String,
        run: CheckCiRun,
    },
    DispatchRefused {
        workflow: String,
        call: String,
    },
    Rerun {
        id: u64,
        attempt: u64,
    },
    /// GitHub acknowledged the job rerun for this attempt. A preceding intent alone does not prove acceptance.
    RerunAccepted {
        id: u64,
        attempt: u64,
    },
    RerunRefused {
        id: u64,
        attempt: u64,
    },
    Cancel {
        workflow: String,
        call: String,
        repository: String,
        id: u64,
        attempt: u64,
    },
    /// GitHub reported the bound attempt finished.
    Ended {
        id: u64,
        attempt: u64,
    },
    CancelReply {
        repository: String,
        id: u64,
        attempt: u64,
        error: Option<String>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckCiRun {
    pub repository: String,
    pub id: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckCiDispatch {
    pub repository: String,
    pub reference: String,
    pub input_digest: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request: Option<CheckCiRequest>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckCiRequest {
    pub source: String,
    /// The logical request before its effective input map gives it a dispatch call.
    pub call: String,
    pub role: timed::Source,
    pub again: u32,
    /// Digest of effective inputs with the wire call's value blanked for comparison across checks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inputs_without_call: Option<String>,
}

/// A record belonging to the same work as the check that refers to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckCiPlace {
    pub run: RunId,
    pub at: Seq,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckCiBasis {
    pub main: String,
    pub members: Vec<CheckCiMember>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckCiMember {
    pub work: u64,
    pub run: RunId,
    pub date_run: RunId,
    pub head: String,
    pub commit: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrefixCompletion {
    pub tail_work: u64,
    pub tail_run: RunId,
    pub works: Vec<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WorkflowCancelState {
    Intent {
        time: Time,
        limit_ms: u64,
        queued: Option<Vec<String>>,
    },
    Accepted {
        time: Time,
    },
    Conflict,
    Refused {
        why: String,
        /// The limit's end, where GitHub refused the request because of a rate limit.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        retry_at: Option<Time>,
    },
}

impl WorkflowCancelState {
    pub fn answered(&self) -> bool {
        !matches!(self, Self::Intent { .. })
    }
}

/// The digest of a text that tells it apart from another and keeps nothing of it: its SHA-1, in hexadecimal (principle
/// `stored-content-is-kept-small`).
pub fn digest(text: &str) -> String {
    digest_bytes(text.as_bytes())
}

/// The digest of bytes, as [`digest`] gives a text's.
pub fn digest_bytes(bytes: &[u8]) -> String {
    sha1_smol::Sha1::from(bytes).digest().to_string()
}

/// A pull request the host of the work's repository found the work checked through, opening it where the work had
/// none, at a place of its own in the order of what happened to the work: its number on the host, and its address.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pulled {
    /// The place of the entry in the order of what happened to the work.
    pub at: Seq,
    pub number: u64,
    pub url: String,
}

/// A merge the engine made of the work's branch on the host of the project's repository, at a place of its own in the
/// order of what happened to the work: the commit the check before the merge judged, and the commit the merge landed on
/// main. It is kept only where the two have the same tree, so that what the check found of the first holds of the
/// second.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Merged {
    /// The place of the entry in the order of what happened to the work.
    pub at: Seq,
    /// The commit the check judged, whole.
    pub checked: String,
    /// The commit the merge landed on main, whole.
    pub commit: String,
}

/// A time, as whatever drives the engine reads its clock: milliseconds since the start of 1970. The engine reads no
/// clock itself (principle `outside-behind-interfaces`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Time(pub u64);

/// The number the store gave a launch of the engine: one run of the engine's program, from its start to its end, counted
/// from one in the order of the starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct LaunchId(pub u64);

/// When a thing that happened to a work was taken, and by which launch of the engine. A time alone, as what is tested
/// or simulated has, is taken by no launch ([`From<Time>`]), which a site says by converting the time; the engine's own
/// driver always gives the launch it runs on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Taken {
    pub at: Time,
    /// None only where no launch of the engine took the thing: the work is simulated or tested.
    pub launch: Option<LaunchId>,
    /// The application of settings in force as the thing was taken, by its number in `settings_applied`; none where
    /// the settings the launch read are in force, as every launch begins, or where no launch took the thing.
    pub applied: Option<u64>,
    /// Where the thing is a carrier's report on a round, the application of settings the round was given under, as
    /// `applied` says it (`Some(None)`: the settings the launch read); none for every other thing, and where the round's
    /// application is not known. What the report adds is taken under it, in place of `applied` ([`Taken::own`]).
    pub round: Option<Option<u64>>,
}

impl Taken {
    /// The thing as the entries of a round's own report are taken: under the application the round was given under,
    /// where that is known, and as the thing itself is where it is not.
    pub fn own(self) -> Taken {
        Taken {
            // default: a round whose application is not known is taken under the application in force, as every other
            // thing is.
            applied: self.round.unwrap_or(self.applied),
            round: None,
            ..self
        }
    }

    /// The thing as what follows from a round's report is taken: under the application in force, as every thing is.
    pub fn in_force(self) -> Taken {
        Taken { round: None, ..self }
    }
}

impl From<Time> for Taken {
    fn from(at: Time) -> Taken {
        Taken {
            at,
            launch: None,
            applied: None,
            round: None,
        }
    }
}

/// A thing that happened to the work was taken at this time, by this launch of the engine, and its entries begin at
/// this place.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Moment {
    pub from: Seq,
    pub at: Time,
    /// The launch of the engine that took the thing; none in a moment kept before launches were kept, which says only
    /// that it is not known.
    #[serde(default)]
    pub launch: Option<LaunchId>,
    /// The application of settings in force as the thing was taken, by its number in `settings_applied`; none where the
    /// settings the launch read are in force. The settings a thing was taken under are read through its moment, by
    /// place, never by matching times.
    #[serde(default)]
    pub applied: Option<u64>,
}

impl Moment {
    /// The moment of a thing taken as this says, whose entries begin at this place.
    pub fn of(from: Seq, taken: Taken) -> Moment {
        Moment {
            from,
            at: taken.at,
            launch: taken.launch,
            applied: taken.applied,
        }
    }
}

/// What a call to the model took: its cost and the tokens it sent and got back, as whatever ran it reports (principle
/// `measure-speed-and-cost`). What a round, a keep-warm ping and a fork each took has these, so that a kind of token
/// is added here once. A call of the engine's own takes none of these: it is [`Took::NOTHING`]. What a program that may
/// have run took and was not read is [`Took::not_known`]: the type has no default, so that a spend not read cannot be
/// written as nothing (principle `nothing-passes-for-normal`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Took {
    /// Its cost, in millionths of a dollar: what the agents' program reported, and what the calls it reported no cost
    /// of came to at their model's prices, as earlier reports of the model tell them ([`unpriced`](Took::unpriced)).
    pub usd_micros: u64,
    /// Whether some of its cost is not known: calls of it that the agents' program reported no cost of, of a model no
    /// earlier report prices, of which `usd_micros` holds nothing. It cost more than `usd_micros`, by how much is not
    /// known, and it is never taken as having cost nothing more.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unpriced: bool,
    /// Whether some count of its tokens is not known: each count of tokens here is then at least what it took, and
    /// none of them teaches a price. It says nothing of the cost, which the program may have told ([`unpriced`](Took::unpriced)).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub uncounted: bool,
    /// The tokens sent that were not read from the cache: those sent fresh and those written to it.
    pub uncached_tokens: u64,
    /// Of `uncached_tokens`, those written to the cache. None where what the call took was kept before the
    /// written ones were kept apart: they are then among `uncached_tokens` and not told from the tokens sent fresh.
    #[serde(default)]
    pub cache_written_tokens: Option<u64>,
    /// Of `cache_written_tokens`, those written to be kept an hour; the others are kept five minutes. None where how
    /// long they are kept is not known: the program did not say, or what the call took was kept before this was.
    #[serde(default)]
    pub cache_written_long_tokens: Option<u64>,
    /// The tokens sent that were read from the cache.
    pub cached_tokens: u64,
    /// The tokens that came back.
    pub output_tokens: u64,
}

impl Took {
    /// What was taken where no program ran: the start of a sum, and the round of an act of the engine's own.
    pub const NOTHING: Took = Took {
        usd_micros: 0,
        unpriced: false,
        uncounted: false,
        uncached_tokens: 0,
        cache_written_tokens: None,
        cache_written_long_tokens: None,
        cached_tokens: 0,
        output_tokens: 0,
    };

    /// What was taken where a program may have run and what it took was not read: its cost is not known, and counts
    /// as nothing more in `usd_micros` (decision `a-cost-not-reported-is-priced-from-reports-or-not-known`).
    pub const fn not_known() -> Took {
        Took {
            unpriced: true,
            uncounted: true,
            ..Took::NOTHING
        }
    }
}

/// What a round took, as whatever ran it reports: what a call took ([`Took`]), and what the session held and how often
/// the program compacted it, which a fork keeps none of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Spent {
    #[serde(flatten)]
    pub took: Took,
    /// The context the round ended with, in tokens: what its last call to the model was sent, read from the cache or
    /// not. None where it is not known, and for an act of the engine's own.
    #[serde(default)]
    pub context_tokens: Option<u64>,
    /// How often the agents' program compacted the session during the round.
    #[serde(default)]
    pub compactions: u32,
}

impl Spent {
    /// What was taken where no program ran: the start of a sum, and the round of an act of the engine's own.
    pub const NOTHING: Spent = Spent {
        took: Took::NOTHING,
        context_tokens: None,
        compactions: 0,
    };

    /// What was taken where a program may have run and what it took was not read ([`Took::not_known`]).
    pub const fn not_known() -> Spent {
        Spent {
            took: Took::not_known(),
            ..Spent::NOTHING
        }
    }
}

/// What a round is given.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Given {
    /// The first round: the cell's task. Why the cell runs and the version of each block it starts from are the
    /// run's `Started` entry of the records, read there by whoever needs them.
    Task,
    /// The results of calls: of those the earlier runs of the cell asked for, given to the first round of the run
    /// entered for them; or, in works kept before a return that asks ended its run, of those the round before asked
    /// for.
    Results(Vec<HaltId>),
    /// Why what the round before handed in was sent back.
    SentBack(Vec<Unmet>),
}

/// Why the work changes a file of the project's expected values, with the file's change as the engine told it when the
/// reason was given, so that the reason is known to hold for that change and for no other.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Explained {
    /// The reason, as the return that gave it wrote it.
    pub why: String,
    /// What tells the file's change from any other, in the engine's own form: the engine reads it back and nothing else
    /// does.
    pub told: String,
    /// The same of the change as the worktree held it, where the round ended with more or other of the file there than
    /// its branch held: the reason holds for either. Reasons kept before it was kept have none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worktree: Option<String>,
}

/// A file the work changes under the protected paths as a look at it found it: the file's change as the engine told it,
/// and why the work said it is needed, none where nothing said so. A reason holds for the change it was given for alone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reasoned {
    pub why: Option<String>,
    /// As [`Explained::told`].
    pub told: String,
    /// As [`Explained::worktree`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worktree: Option<String>,
}

/// What came back at the end of a round.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Back {
    /// Calls were asked for, by a return of the form before a return said what it dealt with. The calls made for them
    /// are in the records: those of the run made after this round ended and before its next began.
    Asked(Vec<Ask>),
    /// These blocks were handed in, by a return of the form before a return said what it dealt with: it dealt with
    /// everything that ran its round.
    HandedIn(Vec<Handed<Text>>),
    /// A return: which of what ran the round it dealt with, in the order it named them, the blocks it writes, and the
    /// calls it asks for (design document `data-and-context`, 9, 27, 30). Taken, the calls are made as its run
    /// finishes, before the finish. What was found wrong with it as it was read, which only its reading could see, is
    /// kept with it, so that the run is decided again from the records alone; and so is what it says beside its work.
    /// Returns kept before a return was read so have neither, and read as having none. Beside it is what the engine
    /// itself asks the owner from what it found of the work as the round ended, which no word of the agent's is;
    /// returns kept before the engine asked anything have none. And what the carrier read of the work's branch as the
    /// round ended, which the run writes as it finishes, as what the round committed; returns kept before the branch
    /// was read so have none.
    Returned {
        dealt_with: Vec<BlockId>,
        handed: Vec<Handed<Text>>,
        asks: Vec<Ask>,
        #[serde(default)]
        found: Vec<Unmet>,
        /// Boxed, so that the variant is not much larger than the others (the lint `large_enum_variant`).
        #[serde(default)]
        said: Box<Said>,
        #[serde(default)]
        engine: Vec<Question>,
        /// A block a source outside the work writes, a new version of which what it writes waits for, where the
        /// engine's own act says so; returns kept before an act said it have none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        waits_for: Option<BlockId>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        read: Vec<Handed<Text>>,
        /// What the carrier saw the branch hold new, and did not read, as the round ended, because another cell that
        /// may change the work waited for the results of calls: it answers the act the return dealt with, and is
        /// written as no version. Returns kept before it was kept have none.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        seen: Vec<Handed<Text>>,
        /// Each file of the project's expected values that the work's branch changed as the round ended, and of which
        /// the return, or an earlier return of the work for the file's change as it then was, says why: kept, so that a
        /// later return need not say it again while the file's change is the same. Returns kept before it was kept have
        /// none.
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        expected: BTreeMap<String, Explained>,
        /// Each protected file that something said why of, or that no return and no question of the engine's had held a
        /// change of before, with its change: kept, so that a corrected reason reaches the review. Returns kept before it
        /// was kept have none.
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        protected_reasons: Box<BTreeMap<String, Reasoned>>,
        /// The git tree of the work's branch as the round ended, of a round of a cell that may change the work whose
        /// return asks for calls, which the limit of calls judges progress by; none otherwise, where the branch was not
        /// read, and in returns kept before it was kept.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        branch_tree: Option<String>,
    },
    /// Nothing came back: the round failed, for this reason, as whatever carried it out says, with the kind of cause
    /// it told apart. The run's next round is given what this one was given, as the kind's handling lets it (crate
    /// `decide`, module `run`). Records kept before kinds were told apart hold none, and read as a failure that
    /// paused the work, as each did.
    Failed {
        why: String,
        #[serde(default)]
        failure: Failure,
        /// When the account's usage limit resets, where the failure is that limit and its report says when; none
        /// otherwise.
        #[serde(default)]
        resets: Option<Time>,
        /// What kept the host from running the engine's act for now, and when it may be asked again where the host
        /// says, where the failure is [`Failure::Held`]; none otherwise. Records kept before the kind was told hold
        /// none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        hindrance: Option<Hindrance>,
        /// Of a round of a line that changes only the project's tests that failed after its program started, the files
        /// its run changed outside the tests as it failed.
        /// Only failures kept before the engine took such files back name any.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        outside: Vec<String>,
    },
}

/// What a return says beside the blocks it hands in: its questions, which it writes in the block the engine keeps as
/// them and which are data of their own once its run finishes (design document `data-and-context`, 26), and its
/// observations. Its answer to what the owner said to its cell is a block it hands in, its cell's own words; a return
/// kept before that held it here, and is read without it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Said {
    /// What it asks the owner, each question by its name, in the order it wrote them.
    #[serde(default)]
    pub questions: Vec<Question>,
    /// What its agent came across beyond the work, each a text.
    #[serde(default)]
    pub observations: Vec<Arc<str>>,
    /// The questions it says its cell waits for, by their names; none where it left them out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waits_for_questions: Option<Vec<Arc<str>>>,
}

impl Said {
    /// Whether a question it asks waits for the owner's answer: the work stops at its cell until the answer comes.
    pub fn waits(&self) -> bool {
        self.waiting() > 0
    }

    /// How many of the questions it asks wait for the owner's answer.
    pub fn waiting(&self) -> usize {
        (self.questions.iter())
            .filter(|q| matches!(q, Question::Asked { waits: true, .. }))
            .count()
    }
}

impl Question {
    /// Its name.
    pub fn name(&self) -> &str {
        match self {
            Question::Asked { name, .. } | Question::Withdrawn { name, .. } => name,
        }
    }
}

impl Work {
    /// What the work keeps of its rounds' returns, the one that came back last first. Runs return in turns, so their
    /// numbers do not give that order: the records of the returns do.
    pub fn returns_latest_first(&self) -> impl Iterator<Item = &Back> {
        let records = &self.records;
        let returned = &records.returned;
        (returned.held_from()..returned.len())
            .rev()
            .filter_map(|i| returned.get(i))
            .filter_map(|ended| {
                let number = records.returns_before(ended.run, ended.at) + 1;
                self.back.get(&(ended.run, number)).map(|back| &**back)
            })
    }

    /// Whether the engine's pause that holds the work now was written as a round the provider's safety check refused
    /// failed: the last round to end before the pause, and after the owner last let the work on, failed so
    /// ([`decide::run::refused_for_safety`]). A pause of a person or of a batch, and one written for another cause, is
    /// not one. Read from the records alone, since the pause keeps only the words it was said in.
    pub fn paused_for_safety(&self) -> bool {
        let records = &self.records;
        let Some(pause) = decide::engine_hold(records) else {
            return false;
        };
        let returned = &records.returned;
        // The round that failed is among the last to end before the pause; a round that ends under the pause is later.
        let ended = (returned.held_from()..returned.len())
            .rev()
            .filter_map(|i| returned.get(i))
            .find(|ended| ended.at < pause.at);
        let Some(ended) = ended.filter(|ended| records.resumed_at().is_none_or(|resumed| ended.at > resumed)) else {
            return false;
        };
        let number = records.returns_before(ended.run, ended.at) + 1;
        matches!(
            self.back.get(&(ended.run, number)).map(|back| &**back),
            Some(Back::Failed { failure, why, .. }) if decide::run::refused_for_safety(*failure, why)
        )
    }

    /// What the version of a question asks and its options, or why it was withdrawn: of a version the engine kept on
    /// its own, as it was recorded then ([`Work::asked_at_finish`]); of what it asked otherwise, beside the return of
    /// the last round of its run to end before the version was written; of what the agent said, as the latest return
    /// of the run up to that round that wrote it ([`Work::asked_by`]), since a return completes the one sent back
    /// before it. None where nothing holds a question of the name.
    pub fn question(&self, version: &decide::Questioned) -> Option<&Question> {
        // The rounds of its run that ended before it, read of the run's own returns.
        let returns = self.records.returns_of_run(version.run);
        let round = returns.iter().filter(|e| e.at < version.at).count();
        if !version.engine {
            return self.asked_by(version.run, round, &version.name);
        }
        if let Some(asked) = self.asked_at_finish.get(&version.at) {
            return Some(asked);
        }
        match &**self.back.get(&(version.run, round))? {
            Back::Returned { engine, .. } => engine.iter().rev().find(|q| q.name() == version.name),
            _ => None,
        }
    }

    /// The question of this name as the latest return of the run up to this round that asked it, asked it anew or
    /// withdrew it wrote it: what a return sent back wrote of it, and the returns completing it did not write again,
    /// stands.
    pub fn asked_by(&self, run: RunId, round: usize, name: &str) -> Option<&Question> {
        (1..=round).rev().find_map(|n| match &**self.back.get(&(run, n))? {
            Back::Returned { said, .. } => said.questions.iter().rev().find(|q| q.name() == name),
            _ => None,
        })
    }

    /// The version of the question of this name from which it has asked what it asks now, in the same words and with
    /// the same options, no version since having been answered or withdrawn ([`decide::questions::asked_alike_since`]):
    /// where it was first asked as it is asked now. None where it was never asked.
    pub fn asked_alike_since(&self, name: &str) -> Option<&decide::Questioned> {
        let asks = |version: &decide::Questioned| match self.question(version) {
            Some(Question::Asked { ask, options, .. }) => Some((ask, options)),
            _ => None,
        };
        decide::questions::asked_alike_since(&self.records, name, |one, other| {
            asks(one).is_some_and(|asked| asks(other) == Some(asked))
        })
    }
}

/// A question a return asks the owner, or withdraws, under its name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Question {
    /// The question asked, or asked anew: whether its cell waits for the answer, the option it recommends, counted from
    /// one, where it recommends one, what it asks, and its options; and, of a question of the engine's, what it found
    /// that the question is of, told apart from what any other version is of, and why the work's agents said each part
    /// of it is needed, by the part's name: of a change of the paths the project protects, each file's reason by its
    /// path, which a later version asks with again where the file is as it was. A question kept while questions said
    /// whether the option taken goes into the design tree holds that mark beside (`tree`), which is read as nothing.
    Asked {
        name: String,
        waits: bool,
        recommends: Option<u64>,
        ask: String,
        options: Vec<Way>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        about: Option<String>,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        reasons: BTreeMap<String, String>,
    },
    /// The question withdrawn, for this reason.
    Withdrawn { name: String, why: String },
}

/// An option of a question, one of the ways that each would do: what the work does by it, and what follows from it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Way {
    pub does: String,
    pub follows: String,
}

/// A block as a run hands it in. What came back of a round keeps its content as a [`Text`] (`Handed<Text>`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Handed<C = String> {
    pub block: BlockId,
    pub content: C,
    /// Whether the change matters to the cells the block runs: one that does not is handed in as changing nothing in
    /// meaning, and runs no cell.
    pub matters: bool,
    /// The block's value, where it is a choice.
    pub value: Option<String>,
}

impl Handed {
    /// The block with its content held as a text of the work, as what came back of a round keeps it.
    pub fn held(self) -> Handed<Text> {
        Handed {
            block: self.block,
            content: self.content.into(),
            matters: self.matters,
            value: self.value,
        }
    }

    /// Each of the blocks with its content held as a text of the work.
    pub fn all_held(handed: Vec<Handed>) -> Vec<Handed<Text>> {
        handed.into_iter().map(Handed::held).collect()
    }
}

impl Handed<Text> {
    /// The block with its content read.
    pub fn read(&self) -> Result<Handed, Unreadable> {
        Ok(Handed {
            block: self.block.clone(),
            content: self.content.read()?.to_string(),
            matters: self.matters,
            value: self.value.clone(),
        })
    }
}

impl Back {
    /// The long texts of what came back, those handed in, then those read, then those seen: the order by which a stored
    /// one is named ([`TextKey::Handed`]).
    pub fn texts(&self) -> impl Iterator<Item = &Text> {
        let [handed, read, seen]: [&[Handed<Text>]; 3] = match self {
            Back::HandedIn(handed) => [handed, &[], &[]],
            Back::Returned { handed, read, seen, .. } => [handed, read, seen],
            Back::Asked(_) | Back::Failed { .. } => [&[], &[], &[]],
        };
        handed.iter().chain(read).chain(seen).map(|h| &h.content)
    }
}

/// A halt of a run: what the run rests at until it has its result.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Halt {
    /// What the run's agent asked for.
    Asked(Ask),
    /// The run reached a limit: the owner lets it go on or cancels the work.
    AtLimit(Limit),
    /// The engine waits until this time before the run's last round, which failed in passing or which the host only
    /// kept from running for now, the `failed`th time in a row of its kind, is tried again. Its result comes from the
    /// clock, once the time has come.
    Wait { until: Time, failed: u32 },
}

/// What an agent asks for at the end of a round.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Ask {
    /// A tool the engine runs, with what it is run on.
    Tool { name: String, input: String },
    /// A question for a person. No return that asks one is taken (the engine fails its round); the variant stays so
    /// that a call recorded as one is read as it was recorded.
    Person { who: Who, question: String },
}

impl Ask {
    /// Whether the two are the same request of a tool: the same tool, and a request that is the same text or that reads
    /// as the same JSON, whatever the order of its keys and its white space. A request of a tool that cannot be read as
    /// JSON is the same only as the same text.
    pub fn same_request(&self, other: &Ask) -> bool {
        let (
            Ask::Tool { name, input },
            Ask::Tool {
                name: other_name,
                input: other_input,
            },
        ) = (self, other)
        else {
            return false;
        };
        if name != other_name {
            return false;
        }
        if input == other_input {
            return true;
        }
        match (
            serde_json::from_str::<serde_json::Value>(input),
            serde_json::from_str::<serde_json::Value>(other_input),
        ) {
            (Ok(a), Ok(b)) => a == b,
            // default: a request that is not JSON is the same request only as the same text, which was tried above.
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(name: &str, input: &str) -> Ask {
        Ask::Tool {
            name: name.to_string(),
            input: input.to_string(),
        }
    }

    #[test]
    fn a_request_is_the_same_where_its_text_or_its_json_is_the_same_and_its_tool_is() {
        let query = request("query", r#"{"sql": "select 1", "rows": 3}"#);
        assert!(query.same_request(&request("query", r#"{"sql": "select 1", "rows": 3}"#)));
        assert!(query.same_request(&request("query", r#"{"rows":3,"sql":"select 1"}"#)));
        assert!(!query.same_request(&request("query", r#"{"sql": "select 1", "rows": 4}"#)));
        assert!(!query.same_request(&request("version", r#"{"sql": "select 1", "rows": 3}"#)));
        assert!(!query.same_request(&Ask::Person {
            who: Who::Owner,
            question: "select 1".to_string(),
        }));
    }

    #[test]
    fn a_request_that_is_not_json_is_the_same_only_as_the_same_text() {
        let text = request("look", "the items");
        assert!(text.same_request(&request("look", "the items")));
        assert!(!text.same_request(&request("look", "the  items")));
        assert!(!request("look", "{").same_request(&request("look", "{ ")));
    }

    fn took(usd_micros: u64) -> Took {
        Took {
            usd_micros,
            unpriced: false,
            uncounted: false,
            uncached_tokens: 1,
            cache_written_tokens: Some(1),
            cache_written_long_tokens: None,
            cached_tokens: 2,
            output_tokens: 3,
        }
    }

    fn cost(usd_micros: u64) -> Spent {
        Spent {
            took: took(usd_micros),
            context_tokens: Some(9),
            compactions: 1,
        }
    }

    // What a round took is written with its cost and tokens beside its context and compactions, not under a name of their
    // own, and is read back whole, so that a kind of token added to `Took` changes no form of `Spent`. Fails where the
    // shared part is written nested.
    #[test]
    fn what_a_round_took_is_written_flat() {
        let spent = cost(7);
        let json = serde_json::to_value(spent).expect("a spend is written");
        assert_eq!(
            json,
            serde_json::json!({
                "usd_micros": 7,
                "uncached_tokens": 1,
                "cache_written_tokens": 1,
                "cache_written_long_tokens": null,
                "cached_tokens": 2,
                "output_tokens": 3,
                "context_tokens": 9,
                "compactions": 1,
            })
        );
        let back: Spent = serde_json::from_value(json).expect("a spend is read");
        assert_eq!(back, spent);
    }

    // What a work spent beside its rounds is its keep-warm pings' and its forks', each at its place, in the order of
    // what happened, whichever table keeps it; a fork's has only what a fork keeps. Microseconds.
    #[test]
    fn what_a_work_spent_beside_its_rounds_gives_pings_and_forks_in_the_order_of_their_places() {
        let mut work = Work::default();
        let ping = |at, usd| Pinged {
            at: Seq(at),
            line: "engineer".to_string(),
            session: 0,
            spent: cost(usd),
            failed: None,
            on: None,
        };
        let fork = |at, usd| Forked {
            payer: None,
            reading: None,
            at: Seq(at),
            run: RunId(1),
            round: 1,
            took: took(usd),
            on: None,
        };
        work.pinged = vec![ping(2, 10), ping(6, 30)].into();
        work.forked = vec![fork(4, 20), fork(8, 40)].into();
        let beside = work.spent_beside_rounds();
        let seen: Vec<(u64, BesideKind, u64)> = beside
            .iter()
            .map(|b| (b.at.0, b.kind, b.spent.took.usd_micros))
            .collect();
        assert_eq!(
            seen,
            [
                (2, BesideKind::Ping, 10),
                (4, BesideKind::Fork, 20),
                (6, BesideKind::Ping, 30),
                (8, BesideKind::Fork, 40)
            ]
        );
        // A ping keeps what its session held and how often it compacted; a fork's spend has none of them.
        assert_eq!(beside[0].spent, cost(10));
        assert_eq!(
            beside[1].spent,
            Spent {
                context_tokens: None,
                compactions: 0,
                ..cost(20)
            }
        );
        assert_eq!(work.tick(), Seq(9), "a fork's place is one the next entry follows");
        // A fork another work pays for is left out, and one this work paid for is in; a reading that goes on from
        // what it read before reads only what was added since.
        work.forked.push(Forked {
            payer: Some(2),
            ..fork(9, 50)
        });
        work.paid.push(ForkPaid {
            at: Seq(10),
            of: 3,
            run: RunId(1),
            round: 1,
            took: took(60),
            on: None,
        });
        let read = |forks, paid| {
            (work.spent_beside_after(2, forks, paid).iter())
                .map(|b| (b.at.0, b.spent.took.usd_micros))
                .collect::<Vec<_>>()
        };
        assert_eq!(read(2, 0), [(10, 60)]);
        assert_eq!(read(2, 1), []);
    }

    // A merge request the engine sent may be on main until it is answered as not landed: unanswered, or answered as
    // landed; a request answered as not landed is no doubt. Every request counts, not the latest alone: an earlier one
    // with no answer stays in doubt where a later one was answered as not landed.
    #[test]
    fn a_merge_request_may_have_landed_until_it_is_answered_as_not_landed() {
        let sent = |at, pull| decide::MergeSent {
            at: Seq(at),
            pull,
            checked: "abc".to_string(),
        };
        let settled = |at, sent, landed| decide::MergeSettled {
            at: Seq(at),
            sent: Seq(sent),
            landed,
        };
        let mut work = Work::default();
        assert!(!work.merge_may_have_landed(), "no request was sent");
        assert!(work.records.merge_landed().is_none());
        work.records.push_merge_sent(sent(3, 7));
        assert!(work.merge_may_have_landed(), "no answer");
        assert!(work.records.merge_landed().is_none(), "no answer is no landing known");
        work.records.push_merge_settled(settled(4, 3, false));
        assert!(!work.merge_may_have_landed(), "answered as not landed");
        // A second request is unanswered: the answer to the first does not count for it.
        work.records.push_merge_sent(sent(5, 7));
        assert!(work.merge_may_have_landed());
        work.records.push_merge_settled(settled(6, 5, true));
        assert!(work.merge_may_have_landed(), "answered as landed");
        assert!(work.records.merge_landed().is_some());
        // An earlier request with no answer is in doubt where a later one was answered as not landed, and where it was
        // answered as landed too.
        let mut work = Work::default();
        work.records.push_merge_sent(sent(3, 7));
        work.records.push_merge_sent(sent(5, 7));
        work.records.push_merge_settled(settled(6, 5, false));
        assert!(work.merge_may_have_landed(), "the first has no answer");
        assert!(work.records.merge_landed().is_none());
        work.records.push_merge_settled(settled(7, 3, true));
        assert!(
            work.records.merge_landed().is_some(),
            "the first landed, though the later one is the latest"
        );
        let mut work = Work::default();
        work.records.push_merge_sent(sent(3, 7));
        work.records.push_merge_settled(settled(4, 3, false));
        work.records.push_merge_sent(sent(5, 7));
        work.records.push_merge_settled(settled(6, 5, false));
        assert!(!work.merge_may_have_landed(), "every request is answered as not landed");
        assert!(work.records.merge_landed().is_none());
        let mut work = Work::default();
        work.records.push_merge_sent(sent(3, 7));
        work.records.push_merge_sent(sent(5, 7));
        work.records.push_merge_settled(settled(6, 5, true));
        work.records.push_merge_settled(settled(7, 3, true));
        assert_eq!(
            work.tick(),
            Seq(8),
            "a request and its answer are places as any other entry is"
        );
    }

    // A fork that began is unended until a fork of its run and round is kept after it, which ends the earliest begun
    // fork of the round still unended; a fork kept before beginnings were kept, with none begun before it, ends none, and
    // a fork of another round ends none of this one's. Each begun fork has the one entry that ends it: where the engine
    // ended with two begun and the first is recorded as ended as it starts, the second is the one left.
    #[test]
    fn a_fork_that_began_is_unended_until_a_fork_of_its_round_is_kept_after_it() {
        let mut work = Work::default();
        let began = |at, run, round, n| ForkBegan {
            payer: None,
            reading: None,
            at: Seq(at),
            run: RunId(run),
            round,
            n,
        };
        let ended = |at, run, round| Forked {
            payer: None,
            reading: None,
            at: Seq(at),
            run: RunId(run),
            round,
            took: Took {
                usd_micros: 1,
                unpriced: false,
                uncounted: false,
                uncached_tokens: 1,
                cache_written_tokens: Some(1),
                cache_written_long_tokens: None,
                cached_tokens: 1,
                output_tokens: 1,
            },
            on: None,
        };
        let open = |work: &Work| -> Vec<(u64, usize)> { unended_forks(work).iter().map(|f| (f.run.0, f.n)).collect() };
        assert_eq!(open(&work), Vec::<(u64, usize)>::new(), "no fork began");
        // Kept before beginnings were kept: it ends nothing, begun after it.
        work.forked = vec![ended(2, 1, 1)].into();
        work.fork_began = vec![began(4, 1, 1, 1), began(6, 1, 1, 2), began(8, 2, 1, 1)].into();
        assert_eq!(open(&work), [(1, 1), (1, 2), (2, 1)], "none ended after its beginning");
        // One of the round ends the earliest still open of it, and none of another round.
        work.forked.push(ended(10, 1, 1));
        assert_eq!(open(&work), [(1, 2), (2, 1)]);
        work.forked.push(ended(12, 1, 1));
        assert_eq!(open(&work), [(2, 1)]);
        work.forked.push(ended(14, 3, 1));
        assert_eq!(open(&work), [(2, 1)], "a fork of a round none began of ends none");
        work.forked.push(ended(16, 2, 1));
        assert_eq!(open(&work), Vec::<(u64, usize)>::new());
    }

    // A follow and a clear are places in the order of what happened as any other entry is: the next entry follows each.
    #[test]
    fn a_follow_and_a_clear_are_places_the_next_entry_follows() {
        use decide::{Cleared, Follow, FollowCause, Reach};
        let mut work = Work::default();
        assert_eq!(work.tick(), Seq(1), "a work with no entry");
        work.records.push_follows(Follow {
            at: Seq(4),
            followed: true,
            cause: FollowCause::Added,
            baseline: None,
        });
        assert_eq!(work.tick(), Seq(5), "a follow's place");
        work.records.push_clears(Cleared {
            at: Seq(9),
            upto: Seq(8),
            reach: Reach::Everything,
        });
        assert_eq!(work.tick(), Seq(10), "a clear's place");
    }

    // A message of the item's talk is a place in the order of what happened as any other entry is, so that a clear up to
    // the latest place covers it, and its number is the talk's own, counting from one.
    #[test]
    fn a_message_of_the_talk_is_a_place_the_next_entry_follows() {
        let mut work = Work::default();
        assert_eq!(talk::latest(&work), 0, "a talk with no message");
        work.talked.push(Talked {
            at: Seq(6),
            n: 1,
            to: talk::Who::Owner,
            who: talk::Who::Architect,
            after: 0,
            text: "Which goes first?".into(),
            question: None,
        });
        assert_eq!(work.tick(), Seq(7), "a message's place");
        assert_eq!(talk::latest(&work), 1);
        assert_eq!(work.talked[0].to, talk::Who::Owner);
    }

    // A build with debug assertions holds the next place, read from the last entry of each list, to the one after the
    // latest of every entry: it refuses a work whose own list holds an entry after its last, every entry of the list
    // being read and not its last alone. Fails where the check reads a list's last entry only.
    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "the latest entry of the work is the last of one of its lists")]
    fn the_next_place_is_refused_where_an_own_list_holds_an_entry_after_its_last() {
        let mut work = Work::default();
        for at in [9, 4] {
            work.talked.push(Talked {
                at: Seq(at),
                n: 1,
                to: talk::Who::Owner,
                who: talk::Who::Architect,
                after: 0,
                text: "Which goes first?".into(),
                question: None,
            });
        }
        work.tick();
    }

    // As above, of the records: an entry added after the index kept of them read them, at a place before the latest
    // they read, leaves the latest entry where no list ends. Fails where the check of the records reads the entries
    // added since the index read them and not the latest it read.
    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "the latest entry of the work is the last of one of its lists")]
    fn the_next_place_is_refused_where_the_records_gained_an_entry_before_the_latest_their_index_read() {
        use decide::{Follow, FollowCause};
        let follow = |at| Follow {
            at: Seq(at),
            followed: true,
            cause: FollowCause::Added,
            baseline: None,
        };
        let mut work = Work::default();
        work.records.push_follows(follow(8));
        // A reading of the records keeps their index, which has then read the follow at 8.
        work.records.open_runs();
        work.records.push_follows(follow(3));
        work.tick();
    }

    // Who did a thing is kept as JSON. The owner and a session are written as rows were written before the architect of
    // a project was kept, and such rows read as they did; the architect is written with its project, its work, and the
    // run and call that asked, and reads back the same. Fails where an old row no longer reads or reads as another
    // maker, where the owner or a session is written in a new form, or where the architect loses a part of itself.
    #[test]
    fn an_old_row_of_who_did_a_thing_reads_unchanged_and_the_architect_reads_back_whole() {
        let old = [
            (r#""Owner""#, Actor::Owner),
            (r#"{"Session":"assistant"}"#, Actor::Session("assistant".to_string())),
        ];
        for (row, actor) in old {
            assert_eq!(serde_json::from_str::<Actor>(row).expect("an old row reads"), actor);
            assert_eq!(serde_json::to_string(&actor).expect("the actor is written"), row);
        }
        let architect = Actor::Architect {
            project: "wf-agents".to_string(),
            work: 7,
            run: RunId(12),
            call: HaltId(30),
        };
        let row = serde_json::to_string(&architect).expect("the architect is written");
        assert_eq!(
            row,
            r#"{"Architect":{"project":"wf-agents","work":7,"run":12,"call":30}}"#
        );
        assert_eq!(
            serde_json::from_str::<Actor>(&row).expect("the architect reads"),
            architect
        );
        // A request cannot name the architect: it names the owner or a session alone.
        assert!(Actor::named("architect").is_err());
        assert_eq!(
            Actor::named("session:architect"),
            Ok(Actor::Session("architect".to_string()))
        );
    }

    // A remark is a place in the order of what happened as any other entry is; the last on a version stands for it, and
    // the last on the question, of whichever version, is its latest. Fails where an earlier remark on a version stands,
    // where one on another version or another question is taken for it, or where a remark takes no place.
    #[test]
    fn a_remark_is_a_place_the_next_entry_follows_and_the_last_on_a_version_stands() {
        let made = |at: u64, question: &str, version: u64, text: &str| Remark {
            at: Seq(at),
            question: question.into(),
            version: Seq(version),
            text: text.into(),
            reservation: None,
            awaits: None,
        };
        let mut work = Work::default();
        assert_eq!(remark::latest(&work, "which"), None, "a question with no remark");
        work.remarks = vec![
            made(6, "which", 4, "Take 1."),
            made(7, "scope", 5, "Take 3."),
            made(8, "which", 4, "Take 2."),
        ]
        .into();
        assert_eq!(work.tick(), Seq(9), "a remark's place");
        assert_eq!(remark::on_version(&work, Seq(4)), Some(&work.remarks[2]));
        assert_eq!(remark::on_version(&work, Seq(5)), Some(&work.remarks[1]));
        assert_eq!(remark::latest(&work, "which"), Some(&work.remarks[2]));
        // Asked anew, the new version has none of its own, and the latest is still the one on the version before.
        assert_eq!(remark::on_version(&work, Seq(9)), None);
        assert_eq!(remark::latest(&work, "which").map(|r| r.version), Some(Seq(4)));
    }

    // A round under way, of an open run or one abandoned, and a tool's call with no result may each change what the
    // work's worktree holds; a call that waits for a person or for the clock changes nothing there.
    #[test]
    fn a_work_is_under_way_while_a_round_of_it_or_a_tool_run_for_it_has_not_ended() {
        use decide::{Done, Halted, Returned, Round};
        let mut work = Work::default();
        assert!(!work.under_way(), "nothing began");
        let round = |run, at| Round {
            run: RunId(run),
            at: Seq(at),
        };
        let returned = |run, at| Returned {
            run: RunId(run),
            at: Seq(at),
            ended: decide::Ending::CameBack,
            calls_line: None,
            failed: None,
        };
        work.records.extend_rounds([round(1, 1), round(2, 2)]);
        work.records.extend_returned([returned(2, 3)]);
        assert!(work.under_way(), "the round of run 1 has not ended");
        work.records.push_rounds(round(2, 4));
        work.records.push_returned(returned(1, 5));
        assert!(work.under_way(), "the second round of run 2 has not ended");
        work.records.push_returned(returned(2, 6));
        assert!(!work.under_way(), "every round ended");
        let call = |call, at| Halted {
            halt: HaltId(call),
            run: RunId(2),
            on: None,
            at: Seq(at),
        };
        let tool = Halt::Asked(Ask::Tool {
            name: "run_tests".to_string(),
            input: String::new(),
        });
        let wait = Halt::Wait {
            until: Time(10),
            failed: 1,
        };
        work.halts = BTreeMap::from([(HaltId(3), wait), (HaltId(4), tool)]).into();
        work.records.extend_halted([call(3, 7)]);
        assert!(!work.under_way(), "a wait for the clock changes nothing");
        work.records.push_halted(call(4, 8));
        assert!(work.under_way(), "the tool has no result");
        work.records.push_done(Done {
            halt: HaltId(4),
            at: Seq(9),
        });
        assert!(!work.under_way(), "the tool has its result");
    }

    // A work whose records hold their lists from a place on gives the same next place and the same next name as it gave
    // holding every entry: each list holds its last entry, which both are read from. Fails where a list held so drops
    // its last entry, and a place or a name is given twice.
    #[test]
    fn the_next_place_and_name_of_a_work_whose_records_are_held_from_a_place_are_those_it_gave_before() {
        let mut work = Work::default();
        for n in 0..4u64 {
            work.records.push_started(decide::Started {
                run: RunId(2 * n + 1),
                cell: CellId::from("write"),
                at: Seq(3 * n),
                because: Vec::new(),
                basis: BTreeMap::new(),
            });
            work.records.push_halted(decide::Halted {
                halt: HaltId(2 * n + 2),
                run: RunId(2 * n + 1),
                on: None,
                at: Seq(3 * n + 1),
            });
        }
        work.records.push_pauses(decide::Pause {
            paused: true,
            at: Seq(12),
            by: decide::Pauser::Person,
            why: None,
            waits_for: Vec::new(),
            batch: None,
            waits_on_owner: false,
        });
        let (place, name) = (work.tick(), work.name());
        assert!(work.records.hold_from(Seq(100)), "the records are in order and sound");
        assert!(!work.records.holds_every_entry());
        assert_eq!((work.tick(), work.name()), (place, name));
        assert_eq!((place, name), (Seq(13), 9));
    }

    // A work held from a place reads the time of each entry it holds as before, and what was said of a cancel it holds,
    // the moment that covers the place being held with what came after; and refuses what was said of a cancel before.
    // Fails where the moment that covers the place goes, and an entry held has no time, or where a reason before the
    // place is taken for none.
    #[test]
    fn a_work_held_from_a_place_reads_the_time_and_the_reasons_of_what_it_holds() {
        let mut work = Work::default();
        for n in 0..4u64 {
            work.records.push_cancels(Seq(3 * n));
            work.why_cancelled.insert(Seq(3 * n), format!("reason {n}"));
            work.records.push_reopens(Seq(3 * n + 1));
            work.moments.push(Moment {
                from: Seq(3 * n),
                at: Time(1_000 * n),
                launch: None,
                applied: None,
            });
        }
        work.acted.insert(Seq(6), Acted::by(Actor::Owner));
        let before = (work.time_of(Seq(7)), work.time_of(Seq(10)));
        assert!(work.hold_from(Seq(7)), "the records are in order and sound");
        assert!(!work.holds_every_entry());
        assert_eq!((work.time_of(Seq(7)), work.time_of(Seq(10))), before);
        assert!(
            work.acted_for(Seq(7)).is_some(),
            "who acted at the moment that covers the place is held"
        );
        assert_eq!(work.why_cancelled.get(&Seq(9)).map(String::as_str), Some("reason 3"));
        let refused = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            work.why_cancelled.get(&Seq(3)).is_some()
        }));
        assert!(refused.is_err(), "a reason before the place is refused");
        // Held past every cancel, the work keeps the reason of the last, which its list holds.
        assert!(work.hold_from(Seq(1_000)));
        assert_eq!(work.why_cancelled.get(&Seq(9)).map(String::as_str), Some("reason 3"));
    }

    // The run of a cell whose round is under way is found for a run that is open with a round begun and not ended, and
    // for no other: not one at rest, finished or abandoned, and not one of another cell.
    #[test]
    fn the_run_of_a_cell_with_a_round_under_way_is_found_only_while_the_run_is_open() {
        let cell = |name: &str| CellId::from(name);
        let mut work = Work::default();
        for (run, name) in [(1, "write"), (2, "merge")] {
            work.records.push_started(decide::Started {
                run: RunId(run),
                cell: cell(name),
                at: Seq(run),
                because: Vec::new(),
                basis: BTreeMap::new(),
            });
        }
        assert_eq!(work.run_under_way(&cell("merge")), None, "no round has begun");
        work.records.push_rounds(decide::Round {
            run: RunId(2),
            at: Seq(3),
        });
        assert_eq!(work.run_under_way(&cell("merge")), Some(RunId(2)));
        assert_eq!(work.run_under_way(&cell("write")), None, "not this cell's");
        work.records.push_returned(decide::Returned {
            run: RunId(2),
            at: Seq(4),
            ended: decide::Ending::CameBack,
            calls_line: None,
            failed: None,
        });
        assert_eq!(work.run_under_way(&cell("merge")), None, "the round has ended");
        // A second round begun is under way again, until its run is abandoned or finished.
        work.records.push_rounds(decide::Round {
            run: RunId(2),
            at: Seq(5),
        });
        assert_eq!(work.run_under_way(&cell("merge")), Some(RunId(2)));
        work.records.push_abandoned(decide::Abandoned {
            run: RunId(2),
            at: Seq(6),
            guarded: false,
            why: None,
        });
        assert_eq!(work.run_under_way(&cell("merge")), None, "its run was abandoned");
    }

    // A copy of a work holds each text of its versions, returns and call results where the work holds it: the copy
    // shares the texts and copies none (research/work-copies-measured.md). Fails where a copy copies a text.
    #[test]
    fn a_copy_of_a_work_shares_each_of_its_texts() {
        let (version, round, call) = ((BlockId::from("plan"), Seq(1)), (RunId(1), 1), HaltId(1));
        let mut work = Work::default();
        work.contents.insert(version.clone(), "The plan.".into());
        work.back.insert(round, Back::HandedIn(Vec::new()).into());
        work.results.insert(call, "rows".into());
        let copy = work.clone();
        let held = |work: &Work| work.contents[&version].read().expect("a held text");
        assert!(Arc::ptr_eq(&held(&work), &held(&copy)));
        assert!(Arc::ptr_eq(&work.back[&round], &copy.back[&round]));
        let result = |work: &Work| work.results[&call].read().expect("a held text");
        assert!(Arc::ptr_eq(&result(&work), &result(&copy)));
    }

    #[test]
    fn a_work_copy_reads_as_many_round_inputs_with_results_as_without() {
        let copy = |input: Given| {
            let mut work = Work::default();
            for round in 1..=64 {
                work.given.insert((RunId(1), round), input.clone());
            }
            let before = decide::entries_read();
            let snapshot = work.clone();
            let reads = decide::entries_read() - before;
            assert_eq!(snapshot.given.len(), 64);
            reads
        };
        assert_eq!(copy(Given::Results(vec![HaltId(1)])), copy(Given::Task));
    }
}
