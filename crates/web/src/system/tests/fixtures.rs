//! What the tests of the parts of the view and of its span build alike.

use super::WaitReason;
use super::part::{Cause, Part, Spans, WaitSpan, latest_of, spans_reached, stops_reached};

/// A part holding only what the waits and the slots are counted from.
pub(super) fn part(stops: Option<Vec<WaitSpan>>, taking: Spans, running: Spans) -> Part {
    let (stops_reach, taking_reach, running_reach) = (
        stops_reached(stops.as_deref()),
        spans_reached(taking.as_deref()),
        spans_reached(running.as_deref()),
    );
    let mut part = Part {
        work: 1,
        item: 1,
        project: None,
        flow: "trial".to_string(),
        added: 0,
        work_added: 0,
        beside: Vec::new(),
        left_behind: Vec::new(),
        short_of_time: Vec::new(),
        runs: Vec::new(),
        ending: None,
        pull: None,
        landed: None,
        merged_outside: None,
        stops,
        live: false,
        cuts: Vec::new(),
        decided: Default::default(),
        ci: Vec::new(),
        queued: Vec::new(),
        queued_runs: Default::default(),
        taking,
        running,
        read: Default::default(),
        placed: Default::default(),
        askings: Default::default(),
        by_time: Default::default(),
        stops_reach,
        taking_reach,
        running_reach,
        latest: 0,
    };
    part.latest = latest_of(&part);
    part
}

pub(super) fn stop(from: u64, until: u64, cause: Cause, open: bool) -> WaitSpan {
    WaitSpan {
        from,
        until,
        cause,
        open,
    }
}

pub(super) const OWNER: Cause = Cause::Wait(WaitReason::Owner);

pub(super) const SLOT: Cause = Cause::Wait(WaitReason::Slot);

pub(super) const TURN: Cause = Cause::Wait(WaitReason::Turn);
