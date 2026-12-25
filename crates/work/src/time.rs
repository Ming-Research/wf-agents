//! What a work's time went to, as the engine keeps it as the work ends, while the version of its flow it ended on is
//! installed: once that version is not, nothing can work it out again, and the work's time bar is drawn from what was
//! kept (decision `a-work-keeps-what-its-time-went-to`).

use decide::Seq;
use serde::{Deserialize, Serialize};

use crate::Time;

/// What a stretch of a work's time went to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Went {
    /// A round of an agent's cell: a model ran.
    Model,
    /// A round of an engine's cell, or a call of a tool from when it was made to when it was done.
    Tools,
    /// The work waited for the owner, as the one definition of what waits on the owner read it then.
    Owner,
    /// A pause held the work: its own, or one written with those of every work going on, or the retired pause of
    /// everything, which the engine kept as one record of the installation before pauses were written for each work.
    Paused,
    /// A stop of the engine held the work, from when it was asked for to when the engine started again; the bar draws
    /// it as a pause.
    Stopping,
    /// The work's item was on hold, by its own hold or by the holds of every item of its project that depended on
    /// it.
    OnHold,
    /// The work's item was outside the running scope: not open, and no running item of its project depended on it.
    OutOfScope,
    /// The work waited for the items its item depends on.
    Items,
    /// The work waited for its turn to check and merge: another work of its project held the turn.
    Turn,
    /// The work would begin a round that takes a slot, and no round of it began: the engine had no slot free for it.
    /// The walk, asked in a room with every slot free, says the round would begin; that it did not is the slots'.
    Slot,
    /// The work would begin a round under an account that had met its usage limit.
    #[serde(rename = "account_usage_limit")]
    UsageLimit,
    /// The cause could not be attributed, including older usage-limit stretches that did not distinguish accounts.
    #[serde(alias = "usage_limit")]
    UnknownWait,
    /// The work would begin a round and no network held the rounds of the service it would begin it with: the agents',
    /// or the acts' host.
    Offline,
    /// The work would begin a round of an agent and the agents' service did not serve: it failed, was overloaded,
    /// throttled the account's requests or did not answer in time.
    Unavailable,
    /// The engine held a call of a tool, or a round of an act, until GitHub's limit on its requests passed.
    HostLimit,
    /// The engine held a call of a tool, or a round of an act, until a fault of GitHub's own passed.
    HostFault,
    /// The engine held a call of a tool, or a round of an act, until a machine of the project's CI took the run asked for.
    NoRunner,
    /// Anything else, a stalled work among it. In what was kept before `Slot` was told apart ([`KeptTime::separated`]) a
    /// wait for a slot is here too, and in what was kept before the waits on the outside were told apart each of them
    /// is.
    Other,
}

/// A stretch of a work's time, from a time up to another, and what it went to. Stretches of what ran may overlap one
/// another; stretches of what the work waited for lie between them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stretch {
    pub from: Time,
    pub until: Time,
    pub went: Went,
}

/// A stretch of time in which a work stood one way as to the turn of its project, from a time up to another: none while
/// it stands so. The stretches of a work do not overlap.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnSpan {
    pub from: Time,
    pub until: Option<Time>,
    /// How it stood. What was kept before a stretch of wanting was kept has none, and is read as holding: the only
    /// stretches then kept.
    #[serde(default)]
    pub stand: Stand,
    /// Whether the work merged first of its project then and held the others back, as the rule before did: no new
    /// record says it. What was kept before a work could has none.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub first: bool,
    /// Since when it had reached the count that makes it lead, where it led then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leads_since: Option<Time>,
}

/// How a work stands as to the turn of its project.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stand {
    /// The work holds the turn.
    #[default]
    Holds,
    /// The work wants the turn and does not hold it. Its own pause does not end the stretch, for the work keeps its
    /// place and the time it has wanted it, and it is the stretch where the pause holds it that is `passed_over`: the
    /// turn is not given to it then, though the walk may still make it wait for it (the owner's words written to its cell).
    Wants {
        /// Since when the work has wanted the turn without a break, its own pause not breaking it.
        since: Time,
        /// Whether the work's own pause holds it, so that another work has the turn before it.
        passed_over: bool,
    },
    /// The work neither holds the turn nor wants it: a stretch of this is read only for a time under the rule before,
    /// when a work that merged first kept the turn from the others of its project all the same.
    Out,
}

/// What a work's time went to from its first round to its last, kept as it ended, at a place of its own in the order of
/// what happened to it, with each stretch it held or wanted the turn of its project, which the time of the project's
/// works that waited for the turn is read by. A work reopened and ended again keeps it again; the latest is the work's.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeptTime {
    pub at: Seq,
    pub stretches: Vec<Stretch>,
    /// Each stretch the work held or wanted the turn, in order, as the flow it ended on decided it. None for a work that
    /// kept its time before the turn was worked out from records: it is read as one that never held it. A work that
    /// kept it before the wanting was kept has only the stretches it held, so that the bars of the works that waited
    /// behind it before it held the turn draw that wait as they did before wanting was kept: not as a wait for the turn.
    pub turn: Option<Vec<TurnSpan>>,
    /// Whether the stretches tell a wait for a slot apart from the other waits ([`Went::Slot`]): what was kept before
    /// that was told apart has such waits among its `Other`, and they cannot be told again, the version it ended on no
    /// longer being compiled.
    pub separated: bool,
}
