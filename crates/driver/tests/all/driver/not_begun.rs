//! A work no cell of which has run, whose cells have nothing to run on, waits for the first version of what runs its
//! first cell, and waits on the owner for nothing: the owner is asked for a ruling only where a verdict can stand.

use driver::owner::Waiting;
use flow::Compiled;

use super::*;

/// A writer that a request and the owner's start run, a judge that writes the verdict, and the merge, which waits
/// while the verdict is not yes: a block the owner may write too, as a ruling. The verdict has no default, so that the
/// merge's precondition does not hold before the judge has said anything.
fn reviewed() -> Compiled {
    let flow = r#"
        name = "reviewed"
        order = ["write", "judge", "merge"]
        [limits]
        runs = 3
        returns = 2
        calls = 3
        leaves = 3
    "#;
    let parts = [
        ("lines/main.toml", ""),
        ("lines/other.toml", ""),
        ("blocks/request.toml", "from = \"owner\"\n"),
        ("blocks/text.toml", ""),
        ("blocks/verdict.toml", "values = [\"yes\", \"no\"]\nfrom = \"owner\"\n"),
        ("blocks/merged.toml", "shown = true\n"),
        START_BLOCK,
    ];
    let write = r#"
        title = "Write"
        kind = "agent"
        effort = "high"
        line = "main"
        task = "Write the text the request asks for."
        watches = ["start", "request"]
        outputs = ["text"]

        [kinds]
        start = "last_and_latest"
        request = "last_and_latest"
    "#;
    let judge = r#"
        title = "Judge"
        kind = "agent"
        effort = "high"
        line = "other"
        task = "Judge the text, and give a verdict."
        watches = ["text"]
        outputs = ["verdict"]

        [kinds]
        text = "last_and_latest"
    "#;
    let merge = r#"
        title = "Merge"
        kind = "engine"
        act = "merge"
        requires = { verdict = "yes" }
        watches = ["text", "verdict"]
        outputs = ["merged"]
    "#;
    compiled(flow, &parts, &[("write", write), ("judge", judge), ("merge", merge)])
}

fn harness() -> H {
    let mut flows = flows();
    flows.push(reviewed());
    H::with(flows)
}

/// What the work waits for at its cell: the cell and each thing.
fn waited(h: &H, work: WorkNumber) -> (String, Vec<Waited>) {
    match h.decision(work) {
        Decision::Wait { at, on } => (at.to_string(), on),
        other => panic!("the work does not wait: {other:?}"),
    }
}

/// What the work waits on the owner for.
fn owner_waits(h: &H, work: WorkNumber) -> Vec<Waiting> {
    let at_once = h.d().at_once();
    let view = h.d().view(work).expect("the work is shown");
    let held = h.d().held(work);
    h.d().waits_on_owner_at(work, &view, held, &at_once)
}

/// A work added and not let on has not begun: it waits for the first version of what runs its first cell, and the owner
/// is asked for no ruling on a verdict nobody wrote.
// Fails where it waits at the merge for the owner and the judge to write the verdict, and so for the owner.
#[test]
fn a_work_that_has_not_begun_waits_for_the_first_version_of_what_runs_its_first_cell_and_no_ruling_is_asked_of_the_owner()
 {
    let mut h = harness();
    let (_, w) = h.add(new_item("a", &[], "reviewed"));
    let (at, on) = waited(&h, w);
    assert_eq!(at, "write");
    assert!(
        !on.is_empty() && on.iter().all(|waited| matches!(waited, Waited::First { .. })),
        "{on:?}"
    );
    assert_eq!(owner_waits(&h, w), vec![]);
    // It is no limit the work waits at, so the architect has nothing to let it go on past.
    let kept = h.d().work(w).expect("the work is there");
    assert_eq!(driver::owner::limit_ends(kept.work, &h.decision(w)), vec![]);
}
