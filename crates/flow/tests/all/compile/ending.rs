//! Which cells end a work: an engine's cell whose act's file beside the flows says the act ends one (`ends_work =
//! true`), and no other, so that a flow none of whose acts says so has a work that never ends by a run. The flows of
//! the repository end as they did while every work ended at its last cell: at the merge, the conclusion and the
//! delivery. The architect's flow, whose work stays for as long as its project, ends at no cell.

use std::path::Path;

use decide::CellId;
use flow::{FaultKind, Has};

use crate::support::{at, compiled, faults, names, set, valid};

/// The cells of the compiled flow that end a work, by their ids.
fn ending(flow: &flow::Compiled) -> Vec<&str> {
    flow.flow.ending().iter().map(CellId::as_str).collect()
}

// The small flow's merge ends its work because the file of its act says so; its check, whose act's file is not among
// the flow's files, ends nothing, and neither does an agent's cell. Without the file, or with a file that says no, the
// merge ends nothing either, and a work on the flow never ends by a run; a file that says it in another way than true
// or false is at fault where it says it. Fails where the end is read from the last cell's place.
#[test]
fn a_cell_ends_the_work_only_where_the_file_of_its_act_says_the_act_ends_one() {
    let flow = compiled(&valid());
    assert_eq!(ending(&flow), ["merge"]);
    let place = |id: &str| flow.flow.place(&id.into()).expect("the cell");
    assert!(
        !flow.flow.cells()[place("check")].ends,
        "an act whose file says nothing ends nothing"
    );
    assert!(!flow.flow.cells()[place("plan")].ends, "an agent's cell ends nothing");
    let mut without = valid();
    without.files.remove(&flow::act_file("merge"));
    assert_eq!(ending(&compiled(&without)), Vec::<&str>::new());
    let no = set(valid(), &flow::act_file("merge"), "ends_work = false\n");
    assert_eq!(ending(&compiled(&no)), Vec::<&str>::new());
    let wrong = set(valid(), &flow::act_file("merge"), "ends_work = \"yes\"\n");
    let what = FaultKind::Unreadable {
        message: "`ends_work` takes true, false, or \"completed\", and is \"yes\"".to_string(),
    };
    assert_eq!(faults(&wrong), [at(&flow::act_file("merge"), "ends_work", what)]);
}

#[test]
fn only_a_flow_that_completes_without_a_merge_needs_the_discard_explanations() {
    let file = flow::waits_file();
    let mut ordinary = valid();
    ordinary.files.remove(&file);
    assert_eq!(ending(&compiled(&ordinary)), ["merge"]);

    let completing = set(ordinary, &flow::act_file("merge"), "ends_work = \"completed\"\n");
    let missing = faults(&completing);
    assert_eq!(missing.len(), 3);
    assert!(missing.iter().all(|fault| fault.file == file));
    let words = include_str!("../../../../../flow/agents/waits.toml");
    // Blanked where it stands: a line appended to the file would fall into whatever table comes last.
    let blank = words
        .lines()
        .map(|line| {
            if line.starts_with("completion_input_changed =") {
                "completion_input_changed = \"   \""
            } else {
                line
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    let faults = faults(&set(completing, &file, &blank));
    assert_eq!(faults.len(), 1);
    assert_eq!(faults[0].file, file);
    assert_eq!(faults[0].field, "abandoned.completion_input_changed");
}

/// A flow of the repository, compiled against what the engine has for it.
fn repository(name: &str, has: Has) -> flow::Compiled {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow").join(name);
    let source = flow::read(&dir).expect("the flow is read");
    flow::compile(&source, &has).unwrap_or_else(|faults| panic!("{name} does not compile: {faults:?}"))
}

fn engineer() -> flow::Compiled {
    repository(
        "engineer",
        Has {
            sources: names(&[
                "completion_hold",
                "reach_declaration",
                "answer",
                "asked",
                "dependencies",
                "handed_in",
                "main",
                "ahead",
                "precheck",
                "lot",
                "merge_mode",
                "batch_return",
                "merge_first",
                "start",
                "running",
                "head",
                "test_times",
                "expected_files",
                "protected_reasons",
                "fork_runs",
                "test_runs",
                "tree",
                "conversation",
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
            tools: names(&["fork", "item_text", "query", "run_tests", "version", "conversation"]),
            ..Default::default()
        },
    )
}

#[test]
fn the_engineer_flow_can_end_an_accepted_work_without_merging() {
    let engineer = engineer();
    assert!(
        engineer
            .cells
            .iter()
            .any(|cell| { engineer.flow.ending().contains(&cell.id) && cell.act.as_deref() != Some("merge") }),
        "an accepted work with nothing to merge needs an ending of its own, as in #1529"
    );
}

// The engineer's work ends at its merge, the study's at its conclusion and a deliverable item's at its delivery, each
// the last cell of its flow, as the acts' files say: the same cells that ended them while every work ended at its last
// cell. None of the three stands at a root. Fails where any of them would end at another cell, or at none.
#[test]
fn the_flows_of_the_repository_end_at_their_merge_conclusion_and_delivery_as_before() {
    let tools = names(&["fork", "item_text", "query", "run_tests", "version", "conversation"]);
    let engineer = engineer();
    let study = repository(
        "study",
        Has {
            sources: names(&[
                "completion_hold",
                "answer",
                "asked",
                "dependencies",
                "handed_in",
                "running",
                "start",
                "tree",
                "conversation",
            ]),
            acts: names(&["start", "conclude"]),
            tools,
            ..Default::default()
        },
    );
    assert_eq!(ending(&study), ["C1"]);
    let deliver = repository(
        "deliver",
        Has {
            sources: names(&["completion_hold", "dependencies", "running"]),
            acts: names(&["deliver"]),
            ..Default::default()
        },
    );
    assert_eq!(ending(&deliver), ["V1"]);
    assert_eq!(ending(&engineer), ["M2", "M7"]);
    assert_eq!(engineer.flow.completing(), [CellId::from("M2")]);
    for (flow, end) in [(&engineer, "M7"), (&study, "C1"), (&deliver, "V1")] {
        let last = flow.flow.cells().last().expect("a cell");
        assert_eq!(last.id.as_str(), end, "{} ends at its last cell", flow.name);
        assert!(flow.root.is_none(), "{} stands at no root", flow.name);
    }
}

// An outside item's work ends at either of its two cells, which carry out the act `complete`: the one that waits for the
// owner stands first and the one that waits for the overseer second, and neither stands at a root. Fails where the
// flow does not compile against the overseer's source and the act `complete`, where either cell ends nothing, or where
// the cell that waits for the owner is not the first.
#[test]
fn an_outside_items_work_ends_at_the_cell_that_waits_for_the_owner_or_at_the_one_that_waits_for_the_overseer() {
    let outside = repository(
        "outside",
        Has {
            sources: names(&["completion_hold", "dependencies", "overseer", "running"]),
            acts: names(&["complete"]),
            ..Default::default()
        },
    );
    assert_eq!(ending(&outside), ["D1", "D2"]);
    assert!(outside.root.is_none(), "an outside item stands at no root");
}

// The architect's work, the work of a project's root item, ends at no cell: neither of its acts, `place` and `adopt`,
// says in its file that it ends a work, so the work ends only by a cancel. Its items stand at a root. Fails where any
// cell of it would end the work, or where its items would need an item over them.
#[test]
fn the_architects_work_ends_at_no_cell_and_its_items_stand_at_a_root() {
    let architect = architect();
    assert_eq!(ending(&architect), Vec::<&str>::new());
    assert_eq!(architect.root, Some(flow::Root::Architect));
}

/// The repository's architect flow, compiled against what the engine has for it.
pub(super) fn architect() -> flow::Compiled {
    repository(
        "architect",
        Has {
            sources: names(&[
                "completion_hold",
                "answer",
                "answering",
                "architects",
                "happened",
                "owner_waits",
                "main",
                "session",
                "start",
                "running",
                "talks",
                "tree",
                "conversation",
            ]),
            acts: names(&["place", "adopt"]),
            tools: names(&["act", "item_text", "look", "query", "version", "conversation"]),
            ..Default::default()
        },
    )
}
