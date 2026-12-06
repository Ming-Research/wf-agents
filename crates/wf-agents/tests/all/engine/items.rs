//! The commands that manage items, against a running engine.

use crate::engine::{Engine, Place, SCRIPT, home_left, home_waits, plain, plain_line};

#[test]
fn an_item_is_added_let_on_answered_and_merged_from_the_command_line() {
    let place = Place::new(SCRIPT);
    let engine = Engine::start(&place);
    assert_eq!(
        plain(&engine.says(&["list"])),
        "Works go on; slots taken: script 0 of 2.\nNo items.\n"
    );
    // The item stands under a home, which is #1, so that it is #2 and its work W2.
    let home = engine.home();
    assert_eq!(
        engine.says(&[
            "add",
            "--title",
            "Greet the user",
            "--flow",
            "trial",
            "--project",
            "script",
            "--under",
            &home,
            "--write",
            "request=Greet the user, please."
        ]),
        "Added item #2 with its work W2, paused: let it on with `wf-agents resume 2`.\n"
    );
    assert_eq!(
        plain(&engine.says(&["list"])),
        format!(
            "Works go on; slots taken: script 0 of 2.\nscript: 2 not ended (1 waiting for items, 1 not started).\n{}\n#2 (project script) \"Greet the user\" at level 1, \
             W2 on trial: not started, paused at plan\n",
            home_waits(2)
        )
    );
    assert_eq!(engine.says(&["resume", "2"]), "Work W2 goes on.\n");
    // Let on once, it is let on no more: the command says so and does not say that the work goes on.
    let again = engine.refuses(&["resume", "2"]);
    assert!(
        again.contains("The work is not paused, so letting it on changes nothing"),
        "{again}"
    );
    let now = engine.until(&["show", "2"], |line| line.starts_with("Now: waits"));
    assert_eq!(
        now,
        "Now: waits at plan for the owner to answer halt 2: its run reached its limit, 2 returns having been sent back."
    );
    let shown = engine.says(&["show", "2"]);
    assert!(
        shown.starts_with("Work W2 of item #2 \"Greet the user\" at level 1, project script, on the flow trial.\n"),
        "{shown}"
    );
    // The plan's run rests at the owner's call, which it made at its limit of returns.
    assert!(shown.contains("\n  plan: resting in run 1\n"), "{shown}");
    assert!(
        shown.contains("\n  request: 1 version, the latest 23 characters, by the owner\n"),
        "{shown}"
    );
    assert!(shown.contains("\n  run 1 of plan: 3 rounds, halts 2, open"), "{shown}");

    assert_eq!(
        engine.says(&["let-go", "2", "--halt", "2"]),
        "The run of work W2 whose halt 2 was at its limit goes on.\n"
    );
    engine.until(&["list", "--all"], |line| {
        plain_line(line) == "#2 (project script) \"Greet the user\" at level 1, W2 on trial: merged"
    });
    // What ended is left out of a list unless all are asked for, and counted. The home, paused, has not ended.
    assert_eq!(
        plain(&engine.says(&["list"])),
        format!(
            "Works go on; slots taken: script 0 of 2.\nscript: 1 not ended (1 not started).\n{}\nAnd 1 item that ended, merged or cancelled: \
             wf-agents list --all\n",
            home_left(2)
        )
    );
    assert_eq!(
        engine.refuses(&["let-go", "2", "--halt", "2"]),
        "Halt 2 has its result already.\n"
    );
    // A work that merged is not cancelled, and is not said to be.
    assert_eq!(
        engine.refuses(&["cancel", "2", "--why", "No longer wanted."]),
        "Work W2 is not cancelled: it has merged.\n"
    );
}

#[test]
fn an_item_is_added_at_the_level_it_is_given_and_one_the_engine_lacks_is_refused() {
    let place = Place::new(SCRIPT);
    let engine = Engine::start(&place);
    let home = engine.home();
    let add = |level: &'static str| {
        [
            "add",
            "--title",
            "Greet the user",
            "--flow",
            "trial",
            "--project",
            "script",
            "--under",
            &home,
            "--level",
            level,
        ]
    };
    assert_eq!(
        engine.refuses(&add("2")),
        "The item's level: 2 is no level: the levels are 1.\n"
    );
    // The refused item is not added: the home, #1, is all there is.
    assert_eq!(
        plain(&engine.says(&["list"])),
        "Works go on; slots taken: script 0 of 2.\nscript: 1 not ended (1 not started).\n#1 (project script) \"Home\" at level 1, W1 on deliver: \
         not started, paused at V1: The home of an item a test adds.\n"
    );
    engine.says(&add("1"));
    // Added with no request, nothing runs its first cell, and only the review makes the merge's precondition hold: the
    // work is stalled, and shown as the pause it was added with holds it: no round of it has begun, so it is not started.
    assert_eq!(
        plain(&engine.says(&["list"])),
        format!(
            "Works go on; slots taken: script 0 of 2.\nscript: 2 not ended (1 waiting for items, 1 not started).\n{}\n#2 (project script) \"Greet the user\" at level 1, W2 on trial: not started, paused at merge\n",
            home_waits(2)
        )
    );
    // An item is put at another level as it is added, and refused alike.
    assert_eq!(
        engine.says(&["set-level", "2", "1", "--why", "It is easy."]),
        "#2 was at level 1 already.\n"
    );
    assert_eq!(
        engine.refuses(&["set-level", "2", "2", "--why", "It is hard."]),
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
    // Each item stands under a home of its own: the greeting is #2 under #1, and the goodbye #4 under #3.
    engine.add(&[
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
        engine.add(&[
            "add",
            "--title",
            "Say goodbye",
            "--flow",
            "trial",
            "--project",
            "script",
            "--depends-on",
            "2",
            "--write",
            "request=Bye."
        ]),
        "Added item #4 with its work W4, paused: let it on with `wf-agents resume 4`.\n"
    );
    // A precondition holds the work before its cell whether or not it is paused, and the items it depends on, not the
    // owner, can make it hold: it waits for those that have not merged.
    let waits = "waits at plan for the items it depends on to merge: #2";
    let list = plain(&engine.says(&["list"]));
    assert!(
        list.ends_with(&format!(
            "#4 (project script) \"Say goodbye\" at level 1, W4 on trial, after #2: {waits}\n"
        )),
        "{list}"
    );
    assert_eq!(engine.says(&["resume", "4"]), "Work W4 goes on.\n");
    let shown = engine.says(&["show", "4"]);
    assert!(shown.contains(&format!("\nNow: {waits}.\nPaused: no.\n")), "{shown}");
    assert_eq!(engine.says(&["pause", "4"]), "Work W4 is paused.\n");
    assert_eq!(
        engine.says(&[
            "write",
            "4",
            "opinions",
            "--text",
            "Keep it short.",
            "--why",
            "The writer wants it short."
        ]),
        "Wrote opinions for work W4.\n"
    );
    // The work waits for the items it depends on, at no cell past its limit: the let-go is refused, saying why.
    assert_eq!(
        engine.refuses(&["let-go", "4", "build"]),
        "The cell `build` is not at its limit: a cell is let go on only where the work waits at it for the owner past its \
         limit.\n"
    );
    assert_eq!(
        engine.says(&["cancel", "4", "--why", "No longer wanted."]),
        "Work W4 is cancelled.\n"
    );
    engine.until(&["list", "--all"], |line| {
        plain_line(line) == "#4 (project script) \"Say goodbye\" at level 1, W4 on trial, after #2: cancelled"
    });

    assert_eq!(
        engine.refuses(&["write", "4", "opinions"]),
        "Nothing is given to write: write takes --text, --file or --value.\n"
    );
    assert_eq!(engine.refuses(&["show", "9"]), "There is no work W9.\n");
    assert_eq!(
        engine.refuses(&["write", "4", "plan", "--text", "Mine.", "--why", "A plan of my own."]),
        "People do not write the block `plan`.\n"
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
            "--under",
            "1",
            "--write",
            "request"
        ]),
        "--write takes BLOCK=WHAT, and was given \"request\"\n"
    );
}

// An item is added where it stands: under the item that waits for it, or as a root of the owner's naming, which only a
// flow that does no work of an agent's may be. The first of the architect's changes that left an item at a root (an
// item stood over by one alone, and that one's dependency taken away) is refused, saying which item and how to mend it,
// and is made where the same change gives the item another parent.
#[test]
fn an_item_is_added_where_it_stands_and_a_change_that_leaves_an_item_at_a_root_is_refused_with_how_to_mend_it() {
    let place = Place::new(SCRIPT);
    let engine = Engine::start(&place);
    let item = |title: &'static str| ["add", "--title", title, "--flow", "trial", "--project", "script"];
    let nowhere = engine.refuses(&item("Greet the user"));
    assert!(nowhere.contains("--under") && nowhere.contains("--root"), "{nowhere}");
    let mut as_root = item("Greet the user").to_vec();
    as_root.push("--root");
    let works = engine.refuses(&as_root);
    assert!(works.contains("flow trial has a cell of an agent's"), "{works}");
    assert_eq!(
        plain(&engine.says(&["list"])),
        "Works go on; slots taken: script 0 of 2.\nNo items.\n"
    );

    // The first item stands under #1, the second under #3, which waits for it, and depends on the first.
    engine.add(&item("Stable"));
    let second = engine.add(&[
        "add",
        "--title",
        "Total",
        "--flow",
        "trial",
        "--project",
        "script",
        "--depends-on",
        "2",
    ]);
    assert_eq!(
        second,
        "Added item #4 with its work W4, paused: let it on with `wf-agents resume 4`.\n"
    );
    // The home of the first lets go of it: the second stands over it, so it has a parent.
    assert_eq!(
        engine.says(&["remove-dependency", "1", "2", "--why", "The second is its parent now."]),
        "#1 no longer depends on #2.\n"
    );
    let refused = engine.refuses(&["change", "--why", "Apart.", "4:no-longer-depends-on=2"]);
    assert_eq!(
        refused,
        "#2 would stand at a root of the tree, with no item of its own project that has not ended depending on it: in \
         the same change, make an item of its project depend on it (PARENT:depends-on=2); so nothing was changed.\n"
    );
    assert!(
        engine.says(&["show", "2"]).contains("\nDepended on by: #4"),
        "the refused change was not made"
    );
    // Given another parent in the same change, it is made.
    assert_eq!(
        engine.says(&[
            "change",
            "--why",
            "Moved.",
            "4:no-longer-depends-on=2",
            "3:depends-on=2"
        ]),
        "#4 no longer depends on #2.\n#3 depends on #2: its work waits for it to merge.\n"
    );
}

// An item added from the command line is followed, and follow, unfollow and clear are commands of their own: a clear
// of an item with nothing new says so, an unfollow leaves nothing followed, and an item that merged stays followed in
// the list of what is followed. What is new in an item and how `show` words it are held by the engine's and the command
// line's unit tests: the trial flow's card shows nothing, so nothing here is new.
#[test]
fn an_item_added_from_the_command_line_is_followed_until_it_is_not_and_stays_so_when_it_ends() {
    let place = Place::new(SCRIPT);
    let engine = Engine::start(&place);
    // The item is #2 under its home, #1, which the owner does not follow, so that the list of what is followed has the
    // item alone.
    engine.add(&[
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
    let shown = engine.says(&["show", "2"]);
    assert!(shown.contains("\nFollowed: yes, and nothing is new.\n"), "{shown}");
    assert_eq!(
        plain(&engine.says(&["list", "--followed"])),
        "Works go on; slots taken: script 0 of 2.\nscript: 1 not ended (1 not started).\n#2 (project script) \"Greet the user\" at level 1, \
         W2 on trial, followed: not started, paused at plan\n"
    );
    // A clear up to a place the work has not reached is refused, and nothing is cleared.
    let refused = engine.refuses(&["clear", "2", "--upto", "99999"]);
    assert!(refused.contains("has not reached place 99999"), "{refused}");
    let cleared = engine.says(&["clear", "2"]);
    assert!(
        cleared.starts_with("Cleared what was new in the card of work W2 up to place ")
            && cleared.ends_with(": 0 sections were new.\n"),
        "{cleared}"
    );
    assert!(
        engine
            .says(&["show", "2"])
            .contains("\nFollowed: yes, and nothing is new.\n")
    );
    // Not followed, the item is not in the list of what is followed, and followed again it starts from where it is.
    assert_eq!(
        engine.says(&["unfollow", "2", "--why", "Nothing more to look at."]),
        "The item of work W2 is not followed any more.\n"
    );
    assert!(engine.says(&["show", "2"]).contains("\nFollowed: no.\n"));
    assert_eq!(
        plain(&engine.says(&["list", "--followed"])),
        "Works go on; slots taken: script 0 of 2.\nNo item that is followed.\n"
    );
    assert_eq!(engine.says(&["follow", "2"]), "The item of work W2 is followed.\n");
    assert!(
        engine
            .says(&["show", "2"])
            .contains("\nFollowed: yes, and nothing is new.\n")
    );
    // Ended, the item stays followed: a list of what is followed gives it, and a list of what is
    // not ended does not.
    engine.says(&["resume", "2"]);
    engine.until(&["show", "2"], |line| line.starts_with("Now: waits"));
    engine.says(&["let-go", "2", "--halt", "2"]);
    engine.until(&["list", "--followed"], |line| {
        plain_line(line) == "#2 (project script) \"Greet the user\" at level 1, W2 on trial, followed: merged"
    });
    assert_eq!(
        plain(&engine.says(&["list"])),
        format!(
            "Works go on; slots taken: script 0 of 2.\nscript: 1 not ended (1 not started).\n{}\nAnd 1 item that ended, merged or cancelled: \
             wf-agents list --all\n",
            home_left(2)
        )
    );
}
