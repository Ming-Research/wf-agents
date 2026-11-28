//! The commands that manage items, against a running engine.

use crate::{Engine, Place, SCRIPT, plain, plain_line, run_on, trial};

#[test]
fn an_item_is_added_let_on_answered_and_merged_from_the_command_line() {
    let place = Place::new(SCRIPT);
    let engine = Engine::start(&place);
    assert_eq!(engine.says(&["list"]), "Works go on; 0 of 2 slots taken.\nNo items.\n");
    assert_eq!(
        engine.says(&[
            "add",
            "--title",
            "Greet the user",
            "--flow",
            "trial",
            "--project",
            "script",
            "--write",
            "request=Greet the user, please."
        ]),
        "Added item #1 with its work W1, paused: let it on with `wf-agents resume 1`.\n"
    );
    assert_eq!(
        plain(&engine.says(&["list"])),
        "Works go on; 0 of 2 slots taken.\n#1 (project script) \"Greet the user\" at level 1, W1 on trial: paused at plan\n"
    );
    assert_eq!(engine.says(&["resume", "1"]), "Work W1 goes on.\n");
    let now = engine.until(&["show", "1"], |line| line.starts_with("Now: waits"));
    assert_eq!(
        now,
        "Now: waits at plan for the owner to answer call 2: its run reached its limit, 2 returns having been sent back."
    );
    let shown = engine.says(&["show", "1"]);
    assert!(
        shown.starts_with("Work W1 of item #1 \"Greet the user\" at level 1, project script, on the flow trial.\n"),
        "{shown}"
    );
    // The plan's run rests at the owner's call, which it made at its limit of returns.
    assert!(shown.contains("\n  plan: resting in run 1\n"), "{shown}");
    assert!(
        shown.contains("\n  request: 1 version, the latest 23 characters, by the owner\n"),
        "{shown}"
    );
    assert!(shown.contains("\n  run 1 of plan: 3 rounds, calls 2, open"), "{shown}");

    assert_eq!(
        engine.says(&["let-go", "1", "--call", "2"]),
        "The run of work W1 whose call 2 was at its limit goes on.\n"
    );
    engine.until(&["list", "--all"], |line| {
        plain_line(line) == "#1 (project script) \"Greet the user\" at level 1, W1 on trial: merged"
    });
    // What ended is left out of a list unless all are asked for, and counted.
    assert_eq!(
        engine.says(&["list"]),
        "Works go on; 0 of 2 slots taken.\nNo item that has not ended.\nAnd 1 item that ended, merged or cancelled: \
         wf-agents list --all\n"
    );
    assert_eq!(
        engine.refuses(&["let-go", "1", "--call", "2"]),
        "Call 2 has its result already.\n"
    );
    // A work that merged is not cancelled, and is not said to be.
    assert_eq!(
        engine.refuses(&["cancel", "1", "--why", "No longer wanted."]),
        "Work W1 is not cancelled: it has merged.\n"
    );
}

#[test]
fn an_item_is_added_at_the_level_it_is_given_and_one_the_engine_lacks_is_refused() {
    let place = Place::new(SCRIPT);
    let engine = Engine::start(&place);
    let add = |level: &'static str| {
        [
            "add",
            "--title",
            "Greet the user",
            "--flow",
            "trial",
            "--project",
            "script",
            "--level",
            level,
        ]
    };
    assert_eq!(
        engine.refuses(&add("2")),
        "The item's level: 2 is no level: the levels are 1.\n"
    );
    assert_eq!(engine.says(&["list"]), "Works go on; 0 of 2 slots taken.\nNo items.\n");
    engine.says(&add("1"));
    // Added with no request, nothing runs its first cell, and only the review makes the merge's precondition hold: the
    // work is stalled, and shown as the pause it was added with holds it.
    assert_eq!(
        plain(&engine.says(&["list"])),
        "Works go on; 0 of 2 slots taken.\n#1 (project script) \"Greet the user\" at level 1, W1 on trial: paused at merge\n"
    );
    // An item is put at another level as it is added, and refused alike.
    assert_eq!(
        engine.says(&["set-level", "1", "1", "--why", "It is easy."]),
        "#1 was at level 1 already.\n"
    );
    assert_eq!(
        engine.refuses(&["set-level", "1", "2", "--why", "It is hard."]),
        "The item's level: 2 is no level: the levels are 1.\n"
    );
    assert_eq!(
        engine.refuses(&["set-level", "7", "1", "--why", "It is easy."]),
        "There is no item #7.\n"
    );
}

#[test]
fn a_work_is_paused_written_and_cancelled_and_a_cell_not_at_its_limit_is_not_let_go_from_the_command_line() {
    let place = Place::new(SCRIPT);
    let engine = Engine::start(&place);
    let request = place.dir.path().join("request.md");
    std::fs::write(&request, "Greet the user, please.").expect("the request is written");
    let from_file = format!("request={}", request.display());
    engine.says(&[
        "add",
        "--title",
        "Greet the user",
        "--flow",
        "trial",
        "--project",
        "script",
        "--write-file",
        &from_file,
    ]);
    assert_eq!(
        engine.says(&[
            "add",
            "--title",
            "Say goodbye",
            "--flow",
            "trial",
            "--project",
            "script",
            "--depends-on",
            "1",
            "--write",
            "request=Bye."
        ]),
        "Added item #2 with its work W2, paused: let it on with `wf-agents resume 2`.\n"
    );
    // A precondition holds the work before its cell whether or not it is paused, and the items it depends on, not the
    // owner, can make it hold: it waits for those that have not merged.
    let waits = "waits at plan for the items it depends on to merge: #1";
    let list = plain(&engine.says(&["list"]));
    assert!(
        list.ends_with(&format!(
            "#2 (project script) \"Say goodbye\" at level 1, W2 on trial, after #1: {waits}\n"
        )),
        "{list}"
    );
    assert_eq!(engine.says(&["resume", "2"]), "Work W2 goes on.\n");
    let shown = engine.says(&["show", "2"]);
    assert!(shown.contains(&format!("\nNow: {waits}.\nPaused: no.\n")), "{shown}");
    assert_eq!(engine.says(&["pause", "2"]), "Work W2 is paused.\n");
    assert_eq!(
        engine.says(&["write", "2", "opinions", "--text", "Keep it short."]),
        "Wrote opinions for work W2.\n"
    );
    // The work waits for the items it depends on, at no cell past its limit: the let-go is refused, saying why.
    assert_eq!(
        engine.refuses(&["let-go", "2", "build"]),
        "The cell build is not at its limit: a cell is let go on only where the work waits at it for the owner past its \
         limit.\n"
    );
    assert_eq!(
        engine.says(&["cancel", "2", "--why", "No longer wanted."]),
        "Work W2 is cancelled.\n"
    );
    engine.until(&["list", "--all"], |line| {
        plain_line(line) == "#2 (project script) \"Say goodbye\" at level 1, W2 on trial, after #1: cancelled"
    });

    assert_eq!(
        engine.refuses(&["write", "2", "opinions"]),
        "Nothing is given to write: write takes --text, --file or --value.\n"
    );
    assert_eq!(engine.refuses(&["show", "9"]), "There is no work W9.\n");
    assert_eq!(
        engine.refuses(&["write", "2", "plan", "--text", "Mine."]),
        "People do not write the block plan.\n"
    );
    assert_eq!(
        engine.refuses(&[
            "add",
            "--title",
            "Other",
            "--flow",
            "trial",
            "--project",
            "script",
            "--write",
            "request"
        ]),
        "--write takes BLOCK=WHAT, and was given \"request\"\n"
    );
}

// An item added from the command line is followed, the text it was added with new to the owner, and follow, unfollow and
// clear are commands of their own: a clear lowers what is new, an unfollow leaves nothing followed, and an item that
// merged stays followed in the list of what is followed, its merge no area. The trial flow's card shows nothing, so the
// flow here is a copy of it whose card shows the request.
#[test]
fn an_item_added_from_the_command_line_is_followed_until_it_is_not_and_a_clear_lowers_what_is_new() {
    let place = Place::new(SCRIPT);
    let flow = place.dir.path().join("flow");
    std::fs::create_dir(&flow).unwrap();
    for entry in std::fs::read_dir(trial()).unwrap() {
        let path = entry.unwrap().path();
        std::fs::copy(&path, flow.join(path.file_name().unwrap())).unwrap();
    }
    let flow_file = flow.join("flow.toml");
    let text = std::fs::read_to_string(&flow_file).unwrap();
    let carded = text.replacen("order = [", "card = [\"request\"]\norder = [", 1);
    assert_ne!(text, carded, "the card was not put in");
    std::fs::write(&flow_file, carded).unwrap();
    let engine = Engine::start_with(run_on(&place.data(), &flow, &place.script(), 0));
    engine.says(&[
        "add",
        "--title",
        "Greet the user",
        "--flow",
        "trial",
        "--project",
        "script",
        "--write",
        "request=Greet the user, please.",
    ]);
    let shown = engine.says(&["show", "1"]);
    assert!(
        shown.contains("\nFollowed: yes, and 1 area is new (clear with `wf-agents clear 1`):\n  section request\n"),
        "{shown}"
    );
    assert_eq!(
        plain(&engine.says(&["list", "--followed"])),
        "Works go on; 0 of 2 slots taken.\n#1 (project script) \"Greet the user\" at level 1, W1 on trial, followed \
         with 1 new: paused at plan\n"
    );
    // A clear up to a place the work has not reached is refused, and nothing is cleared.
    let refused = engine.refuses(&["clear", "1", "--upto", "99999"]);
    assert!(refused.contains("has not reached place 99999"), "{refused}");
    let cleared = engine.says(&["clear", "1"]);
    assert!(
        cleared.starts_with("Cleared what was new in work W1 up to place ") && cleared.ends_with(": 1 area was new.\n"),
        "{cleared}"
    );
    assert!(
        engine
            .says(&["show", "1"])
            .contains("\nFollowed: yes, and nothing is new.\n")
    );
    // Not followed, the item is not in the list of what is followed, and followed again it starts from where it is.
    assert_eq!(
        engine.says(&["unfollow", "1", "--why", "Nothing more to look at."]),
        "The item of work W1 is not followed any more.\n"
    );
    assert!(engine.says(&["show", "1"]).contains("\nFollowed: no.\n"));
    assert_eq!(
        engine.says(&["list", "--followed"]),
        "Works go on; 0 of 2 slots taken.\nNo item that is followed.\n"
    );
    assert_eq!(engine.says(&["follow", "1"]), "The item of work W1 is followed.\n");
    assert!(
        engine
            .says(&["show", "1"])
            .contains("\nFollowed: yes, and nothing is new.\n")
    );
    // Ended, the item stays followed, and its merge is no area: a list of what is followed gives it, and a list of what is
    // not ended does not.
    engine.says(&["resume", "1"]);
    engine.until(&["show", "1"], |line| line.starts_with("Now: waits"));
    engine.says(&["let-go", "1", "--call", "2"]);
    engine.until(&["list", "--followed"], |line| {
        plain_line(line) == "#1 (project script) \"Greet the user\" at level 1, W1 on trial, followed: merged"
    });
    assert_eq!(
        engine.says(&["list"]),
        "Works go on; 0 of 2 slots taken.\nNo item that has not ended.\nAnd 1 item that ended, merged or cancelled: \
         wf-agents list --all\n"
    );
}
