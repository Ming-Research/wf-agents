//! Works on the engineer's flow as the repository defines it (`flow/engineer`), each taken through `handle` step by step
//! to the situation it is about. What this module holds is what its tests share: the flow, compiled against what the
//! engine has, and the number the owner answers a question by.

mod asking;
mod dialogue_marks;
mod fyi;
mod groups;
mod landing;
mod merging;
mod sent_back;
mod single;
mod waiting;

use std::path::Path;

use decide::Records;
use decide::questions::Standing;
use flow::{Compiled, Has, Source, compile, read};

/// The number the owner answers the question's latest version by: its number among the versions of its cell's
/// questions, which each cell of the engineer's flow that is asked in has.
fn latest_number(flow: &Compiled, records: &Records, q: &Standing<'_>) -> u64 {
    let number = engine::asked::number_of(flow, records, &q.latest.cell, q.latest.at);
    number.expect("a version of its cell's questions")
}

/// The engineer's flow as the repository defines it, compiled against what the engine has.
fn engineer() -> Compiled {
    compiled(&engineer_source())
}

/// The files of the engineer's flow as the repository defines it.
fn engineer_source() -> Source {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow/engineer");
    read(&dir).expect("the engineer's flow is read")
}

/// The flow of these files, the engineer's or one made from it, compiled against what the engine has.
fn compiled(source: &Source) -> Compiled {
    let names = |names: &[&str]| names.iter().map(|n| n.to_string()).collect();
    let has = Has {
        sources: names(&[
            "completion_hold",
            "reach_declaration",
            "answer",
            "asked",
            "conversation",
            "words",
            "dependencies",
            "handed_in",
            "main",
            "start",
            "running",
            "head",
            "test_times",
            "expected_files",
            "protected_reasons",
            "ahead",
            "precheck",
            "lot",
            "merge_mode",
            "batch_return",
            "merge_first",
            "fork_runs",
            "test_runs",
            "tree",
        ]),
        acts: names(&[
            "start",
            "check",
            "mergeable",
            "enter",
            "reach",
            "ahead",
            "precheck",
            "landable",
            "merge",
            "prepare_completion",
            "check_completion",
            "complete_unchanged",
        ]),
        // The tools the flow names for its agent cells, the fields of a return its data are written through, and the
        // place the engine fills with what changed of the tree.
        tools: names(&["fork", "item_text", "query", "run_tests", "version", "conversation"]),
        ..Default::default()
    };
    compile(source, &has).expect("the engineer's flow compiles")
}
