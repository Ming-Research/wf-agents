//! The loop of the engine, for one work.
//!
//! Everything kept of a work is its [`Work`]: the records the deciding code reads, and the content those records
//! name. It is defined in the crate `work`, beneath the engine and storage both, and its names are given again here.
//! The engine holds nothing else, so a stop of the engine loses nothing. [`handle`] takes one thing that happened to
//! the work, adds it to the records, asks the deciding code what follows until nothing more does, and gives back what
//! is to be done outside: a round to give an agent or to act out, a call to make, a call to withdraw, a round to stop,
//! and, once a work has ended and nothing of it is under way, what it holds outside the engine to let go.
//! Doing those, and saying when they are done, is the work of whatever drives the engine; [`pending`] gives again what
//! was to be done and is not yet known as done, for a driver that starts anew (principle `effects-known-as-done`).
//!
//! A pause of the work holds back only what would begin a round, and not the rounds of a run that answers the
//! owner's words to its cell: that run starts, and goes on to its end, while the work stays paused. A round may fail:
//! it ends as any round does, nothing having come back, and the engine handles it as the kind of its cause says. Where
//! that is to pause the work, the engine pauses it with the reason in the same step, so that the owner sees the cause
//! before the round is given again, of any run; a failure in passing has the run wait, as a call the engine makes and
//! the clock answers, before the round is tried again; one whose cause every work shares holds the agents' rounds of
//! every work, which whatever drives the engine works out from all their records and says by a [`Gate`]. Who paused a
//! work and why, and what it waits for, are in its records, and what is to be done is worked out from them alone,
//! after a stop as before it.
//!
//! The slots of a project and its turn to check and merge hold works back, and are the scheduler's: the loop is given
//! them as they stand ([`decide::Room`]), and begins no round that they hold back. A pause is in the records of the
//! work it holds, one of many that Pause all wrote in a batch as one of a work alone.
//!
//! - [`asked`]: the questions put to the owner, the owner's answers, and the block of how they stand.
//! - [`event`]: what happens to a work, and what is to be done for it.
//! - [`handed_in`]: the block that says a cell has handed its work in.
//! - [`handle`](mod@handle): the loop.
//! - [`held`](mod@held): what holds a work back, as the loop leaves it.
//! - [`remark`](mod@remark): the architect's remarks on the questions put to the owner.
//! - [`spoken`]: what the owner says to a work, the cell the engine chooses for it, and what its cells answer.

#[cfg(test)]
#[macro_use]
extern crate test_support;

pub mod asked;
pub mod event;
pub mod gathering;
pub mod handed_in;
pub mod handle;
pub mod held;
pub mod merge_check;
pub mod remark;
pub mod spoken;

/// The key, in the `writes` of a block of a source the engine writes, of the one text the engine writes into it whole.
pub const TEXT: &str = "text";
/// The key, in the `writes` of a block of a source the engine writes, of the text that joins the names it lists.
pub const BETWEEN: &str = "between";

/// The result the engine gives a run's call at its limit when it is let go on, by the owner or by a project's
/// architect: the words the run's next round is told it had, which no person writes.
pub const GO_ON: &str = "go on";

pub use event::{Came, Effect, Event, Gate, Hold, Refused};
pub use gathering::{gathered_until, gathered_until_of};
pub use handle::{
    answered_by, at_rest, carried, handle, handle_ended, handle_held, handle_in, handle_then, handle_with,
    handle_with_inputs, letting_go, letting_go_after, passing_before, pending, pending_after, replies_only,
    write_version,
};
pub use held::{held, sends_back};
pub use work::{
    Ask, Back, Fill, Filled, Given, Halt, Handed, LaunchId, Moment, Question, Ran, RanOn, Session, Spent, Taken, Time,
    Took, Way, Why, Work,
};
