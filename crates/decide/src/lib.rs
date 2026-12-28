//! What a work does next.
//!
//! This crate is the deciding code of the engine (principle `decide-purely`). A work's state is its data, each with
//! versions; a cell names the blocks that run it and those it writes, and runs when one that runs it has a version new
//! to it, which a run of it consumes by saying, as its return is taken, that it dealt with it (design document
//! `data-and-context`). Given the flow, with the named tests its cells' conditions and preconditions are, and a work's
//! records, the crate says which cell runs and because of what, which run goes on or is abandoned, or what the work
//! waits for and who can give it. It reads no database, clock or network and changes nothing, and it depends on no
//! other part of the engine (principle `dependencies-one-way`).
//!
//! - [`flow`]: the cells in their order, the blocks that run each and those it writes, and the named tests.
//! - [`records`]: what ran and what was written, each list only added to.
//! - [`reading`]: how what was recorded on one version of the flow reads on a later one.
//! - [`questions`]: the questions put to the owner and the answers, as they stand.
//! - [`walk`]: the decision: which cell runs, which run goes on.
//! - [`run`]: what a run that goes on does next.
//! - [`room`]: what the engine as a whole leaves a work room for: the slots and the turn of a project.
//! - [`view`](mod@view): a work as it is now, for whoever shows it.
//!
//! The walk and the view read the records through their index (`index`), which says where each entry is, so that what
//! they read of a work grows with what is not settled in it rather than with its history. The index is kept with the
//! records between readings ([`KeptIndex`]), and each reading brings it up by the entries added since. Through the same
//! index the records are read as they stood before a place, as what a run was told is read as the run began
//! ([`told_before`], [`seen_by`]), and with the finish of a run supposed, as a return is tried ([`stuck_blocks`]),
//! with no copy of them.

pub mod flow;
mod index;
mod list;
pub mod lots;
mod meaning;
pub mod questions;
pub mod reading;
pub mod records;
pub mod room;
pub mod run;
pub mod shared;
pub mod view;
pub mod walk;

pub use flow::{
    Answer, BlockId, Cell, CellId, Condition, Flow, FlowFault, Gathers, Outsiders, Test, TestKind, TestName, Verdict,
};
#[cfg(debug_assertions)]
pub use index::uncounted;
pub use index::{KeptIndex, alike_but_nothing, entries_read, indexes_built};
pub use list::{List, Map, count_read};
pub use lots::{LotCheck, LotChecked, LotOutcome};
pub use reading::Reading;
pub use records::{
    Abandoned, Answered, Bearing, CallsLine, Cause, Cleared, Done, Ending, Exchange, ExchangeRelease, ExchangeWait,
    FailedAs, Finished, Follow, FollowCause, Gathered, HaltId, Halted, Heard, Held, Hindrance, Hurried, LetGo, Lists,
    MergeSent, MergeSettled, Obstacle, OutsideMerge, Outsider, Pause, Pauser, PutIn, Questioned, Reach, ReadMark,
    RecordFault, Records, Retry, Returned, Round, RunId, Seq, SlotHold, Started, Who, Write, Written, holds_nothing,
};
pub use room::{
    Holder, Room, TurnWait, begun, checks_a_lot, comes_to_turn, comes_to_turn_before, keeps_turn, keeps_turn_before,
    keeps_wanting, keeps_wanting_before, taking_slot, waits_anew,
};
pub use shared::{SharedMap, SharedVec, entries_copied};
pub use view::{
    CellView, InputView, OpenRun, PagedVersion, Seen, VersionPage, VersionView, View, Writer, first_version_number,
    latest_by_cell, latest_holding, latest_ruled, latest_version, latest_written, ruled_versions,
    ruled_versions_of_blocks, run_versions, runs_on, seen_by, version_at_place, version_count, version_from_end,
    version_number, version_page, version_places, version_view, version_writer, versions, versions_from,
    versions_of_blocks, view, view_in, written_version,
};
pub use walk::{
    Abandoning, AsTaken, CompletionInvalidated, Decision, End, Judge, Maker, Stalling, Streak, Unrun, Waited, applies,
    asked_in_call_row, began_while_held_back, calls_line, calls_line_before, check_completion_finish, decide,
    decide_and_count, decide_before, decide_in, decide_indexed_before, ended, ended_at, ended_at_before, ended_with,
    engine_hold, engine_hold_before, first_let_go_on, held_back_since, hold, hold_in, hold_keeps,
    input_is_new_indexed_at, judges, keeping, keeping_before, keeping_indexed_before, latest_letting_on, latest_pause,
    latest_pause_before, lettings_on, new_to, owed, pause, pause_before, paused, queued_as_stopped, reached,
    retired_pause_before, skipped, standing_waits, stop_value, stop_value_before, stop_value_since, stopped_before,
    stopping, stops_at, streaks, streaks_after, stuck_blocks, told, told_and_count, told_before, trees_in_call_row,
};
