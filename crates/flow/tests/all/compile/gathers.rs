//! What a cell gathers before it runs (decision a-cell-may-gather-what-runs-it): its file's `[gathers]` names data it
//! watches, how long the earliest new version of them waits at most and how many new versions run it at once. The walk
//! reads the data and the count, the engine the time. A datum it does not watch, one by which the owner turns to the
//! cell, no datum at all, a time that is none, a count below one and a cell that takes the project's turn are refused,
//! each at its key.

use std::num::NonZeroU32;

use decide::{BlockId, Gathers};
use flow::FaultKind::*;
use flow::{GatherWait, Source};

use crate::support::{at, compiled, edit, faults, unknown_key, valid};

/// The small flow, its planner watching the outside's `main` as well and gathering as this `[gathers]` writes it. The
/// planner's other data, `request` and `opinions`, are written by people, which a cell cannot gather.
fn gathering(table: &str) -> Source {
    let source = edit(
        valid(),
        "cells/plan.toml",
        "watches = [\"request\", \"opinions\"]",
        "watches = [\"request\", \"opinions\", \"main\"]",
    );
    edit(
        source,
        "cells/plan.toml",
        "opinions = \"last_and_latest\"",
        &format!("opinions = \"last_and_latest\"\nmain = \"last_and_latest\"\n\n[gathers]\n{table}"),
    )
}

/// What the compiled cell of this id gathers, as the walk reads it and as the engine reads how long.
fn gathers(flow: &flow::Compiled, id: &str) -> (Option<Gathers>, Option<GatherWait>) {
    let place = flow.flow.place(&id.into()).expect("the cell");
    (
        flow.flow.cells()[place].gathers.clone(),
        flow.cells[place].gathers_for.clone(),
    )
}

// A cell that gathers is compiled to the data it gathers and its count, for the walk, and to how long it waits, as
// written and in milliseconds, for the engine and the page; a cell that says nothing gathers nothing. Fails where a part
// is lost, or where a cell that says nothing is read as gathering.
#[test]
fn a_cell_that_gathers_is_compiled_to_its_data_its_count_and_its_wait() {
    let flow = compiled(&gathering("data = [\"main\"]\nwait = \"10m\"\nversions = 20\n"));
    let walk = Gathers {
        blocks: vec![BlockId::from("main")],
        versions: NonZeroU32::new(20).expect("twenty"),
    };
    let wait = GatherWait {
        written: "10m".to_string(),
        ms: 600_000,
    };
    assert_eq!(gathers(&flow, "plan"), (Some(walk), Some(wait)));
    assert_eq!(gathers(&flow, "judge"), (None, None));
    assert_eq!(gathers(&compiled(&valid()), "plan"), (None, None));
}

// Each fault is said at its key, all in one pass: a datum the cell does not watch, a note, by which the owner turns to
// the cell, a time of none and a count of none. Fails where one is let through, or said at another key.
#[test]
fn what_a_cell_cannot_gather_and_a_time_or_count_of_none_are_refused_at_their_keys() {
    let source = gathering("data = [\"plan\", \"opinions\"]\nwait = \"0m\"\nversions = 0\n");
    let source = edit(
        source,
        "blocks/judging/opinions.toml",
        "from = \"owner\"",
        "from = \"owner\"\nnote = true",
    );
    let mut found = faults(&source);
    found.sort_by(|a, b| a.field.cmp(&b.field));
    let file = "cells/plan.toml";
    let block = |name: &str| name.to_string();
    assert_eq!(
        found,
        [
            at(file, "gathers.data[0]", GatheredNotWatched { block: block("plan") }),
            at(
                file,
                "gathers.data[1]",
                GatheredFromTheOwner {
                    block: block("opinions")
                }
            ),
            at(file, "gathers.versions", LimitOutOfRange { value: 0 }),
            at(file, "gathers.wait", NoTime { text: "0m".to_string() }),
        ]
    );
    let source = gathering("data = [\"main\"]\nwait = \"ten\"\nversions = 20\n");
    assert_eq!(
        faults(&source),
        [at(
            file,
            "gathers.wait",
            NoTime {
                text: "ten".to_string()
            }
        )]
    );
}

// A key `[gathers]` does not have is named, as every unknown key of a flow's files is. Fails where it is passed over.
#[test]
fn an_unknown_key_of_what_a_cell_gathers_is_named() {
    let source = gathering("data = [\"main\"]\nwait = \"10m\"\nversions = 20\nmost = 3\n");
    unknown_key(&source, "cells/plan.toml", "most");
}

// A cell that gathers no datum would gather nothing and never wait, which its file does not say: it is refused at
// `gathers.data`. Fails where an empty list is let through, or is said at another key.
#[test]
fn a_cell_that_gathers_no_datum_is_refused_at_its_data() {
    let source = gathering("data = []\nwait = \"10m\"\nversions = 20\n");
    assert_eq!(
        faults(&source),
        [at("cells/plan.toml", "gathers.data", NothingGathered)]
    );
}

// A cell that takes the turn of its project does not gather, as a work holding the turn lets it go while it waits to
// gather: refused at `gathers`. Fails where such a cell is let through, or the fault is said at another key.
#[test]
fn a_cell_that_takes_the_turn_of_its_project_cannot_gather() {
    let source = edit(
        gathering("data = [\"main\"]\nwait = \"10m\"\nversions = 20\n"),
        "cells/plan.toml",
        "outputs = [\"plan\"]",
        "outputs = [\"plan\"]\ntakes_turn = true",
    );
    assert_eq!(
        faults(&source),
        [at("cells/plan.toml", "gathers", GatheringTakesTheTurn)]
    );
}

// A block people write turns the owner to the cell whether or not it is a note: what the owner chooses or says there
// must run the cell at once, so it is refused as the owner's. Fails where only a note is.
#[test]
fn a_block_people_write_cannot_be_gathered_note_or_not() {
    let source = gathering("data = [\"opinions\"]\nwait = \"10m\"\nversions = 20\n");
    assert_eq!(
        faults(&source),
        [at(
            "cells/plan.toml",
            "gathers.data[0]",
            GatheredFromTheOwner {
                block: "opinions".to_string()
            }
        )]
    );
}
