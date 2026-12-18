//! The commands that manage items, against a running engine.

use crate::engine::{Engine, Place, SCRIPT, home_left, home_waits, plain, plain_line, root_waits};

#[test]
fn an_item_is_added_let_on_answered_and_merged_from_the_command_line() {
    let place = Place::new(SCRIPT);
    let engine = Engine::start(&place);
    assert_eq!(
        plain(&engine.says(&["list"])),
        "Works go on; slots taken: script 0 of 2.\nNo items.\n"
    );
    // The item stands under a home, which is #2 under the root of the project, #1, so that it is #3 and its work W3.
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
        "Added item #3 with its work W3, paused: let it on with `wf-agents resume 3`.\n"
    );
    assert_eq!(
        plain(&engine.says(&["list"])),
        format!(
            "Works go on; slots taken: script 0 of 2.\nscript: 3 not ended (2 waiting for items, 1 not started).\n{}\n{}\n#3 (project script) \"Greet the user\" at level 1, \
             W3 on trial: not started, paused at plan by the session architect\n",
            root_waits(1),
            home_waits(3)
        )
    );
    assert_eq!(engine.says(&["resume", "3"]), "Work W3 goes on.\n");
    // Let on once, it is let on no more: the command says so and does not say that the work goes on.
    let again = engine.refuses(&["resume", "3"]);
    assert!(
        again.contains("The work is not paused, so letting it on changes nothing"),
        "{again}"
    );
    // `Now` says where it waits; the wait says why, and who can end it, once.
    let wait = engine.until(&["show", "3"], |line| line.starts_with("  limit: "));
    assert_eq!(
        wait,
        "  limit: The cell's run had 2 returns sent back, its limit. Waiting for the owner."
    );
    let shown = engine.says(&["show", "3"]);
    assert!(shown.contains("\nNow: waits at plan.\nPaused: no.\n"), "{shown}");
    assert!(
        shown.starts_with("Work W3 of item #3 \"Greet the user\" at level 1, project script, on the flow trial.\n"),
        "{shown}"
    );
    // The plan's run rests at the owner's call, which it made at its limit of returns.
    assert!(shown.contains("\n  plan: resting in run 1\n"), "{shown}");
    assert!(
        shown.contains("\n  request: 1 version, the latest 23 characters, by the session architect\n"),
        "{shown}"
    );
    assert!(shown.contains("\n  run 1 of plan: 3 rounds, halts 2, open"), "{shown}");

    assert_eq!(
        engine.says(&["let-go", "3", "--halt", "2"]),
        "The run of work W3 whose halt 2 was at its limit goes on.\n"
    );
    engine.until(&["list", "--all"], |line| {
        plain_line(line) == "#3 (project script) \"Greet the user\" at level 1, W3 on trial: merged"
    });
    // What ended is left out of a list unless all are asked for, and counted. The root and the home, paused, have not
    // ended.
    assert_eq!(
        plain(&engine.says(&["list"])),
        format!(
            "Works go on; slots taken: script 0 of 2.\nscript: 2 not ended (1 waiting for items, 1 not started).\n{}\n{}\nAnd 1 item that ended, merged or cancelled: \
             wf-agents list --all\n",
            root_waits(1),
            home_left(3)
        )
    );
    assert_eq!(
        engine.refuses(&["let-go", "3", "--halt", "2"]),
        "Halt 2 has its result already.\n"
    );
    // A work that merged is not cancelled, and is not said to be.
    assert_eq!(
        engine.refuses(&["cancel", "3", "--why", "No longer wanted."]),
        "Work W3 is not cancelled: it has merged.\n"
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
    // The refused item is not added: the root, #1, and the home, #2, are all there is.
    assert_eq!(
        plain(&engine.says(&["list"])),
        format!(
            "Works go on; slots taken: script 0 of 2.\nscript: 2 not ended (1 waiting for items, 1 not started).\n{}\n#2 \
             (project script) \"Home\" at level 1, W2 on deliver: not started, paused at V1 by the session architect: The home of an item a test \
             adds.\n",
            root_waits(1)
        )
    );
    engine.says(&add("1"));
    // Added with no request, nothing runs its first cell, and only the review makes the merge's precondition hold: no
    // round of the work has begun, and it waits at the first cell that lacks its input for the first version of that
    // input, the request, which the owner writes.
    assert_eq!(
        plain(&engine.says(&["list"])),
        format!(
            "Works go on; slots taken: script 0 of 2.\nscript: 3 not ended (2 waiting for items, 1 waiting).\n{}\n{}\n#3 (project script) \"Greet the user\" at level 1, W3 on trial: waits at plan for the owner: the first version of request\n",
            root_waits(1),
            home_waits(3)
        )
    );
    // An item is put at another level as it is added, and refused alike.
    assert_eq!(
        engine.says(&["set-level", "3", "1", "--why", "It is easy."]),
        "#3 was at level 1 already.\n"
    );
    assert_eq!(
        engine.refuses(&["set-level", "3", "2", "--why", "It is hard."]),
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
    // Each item stands under a home of its own: the greeting is #3 under #2, and the goodbye #5 under #4.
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
            "3",
            "--write",
            "request=Bye."
        ]),
        "Added item #5 with its work W5, paused: let it on with `wf-agents resume 5`.\n"
    );
    // A precondition holds the work before its cell whether or not it is paused, and the items it depends on, not the
    // owner, can make it hold: it waits for those that have not merged.
    let waits = "waits at plan for the items it depends on to merge: #3";
    let list = plain(&engine.says(&["list"]));
    assert!(
        list.ends_with(&format!(
            "#5 (project script) \"Say goodbye\" at level 1, W5 on trial, after #3: {waits}\n"
        )),
        "{list}"
    );
    assert_eq!(engine.says(&["resume", "5"]), "Work W5 goes on.\n");
    let shown = engine.says(&["show", "5"]);
    assert!(shown.contains(&format!("\nNow: {waits}.\nPaused: no.\n")), "{shown}");
    assert_eq!(engine.says(&["pause", "5"]), "Work W5 is paused.\n");
    assert_eq!(
        engine.says(&[
            "write",
            "5",
            "opinions",
            "--text",
            "Keep it short.",
            "--why",
            "The writer wants it short."
        ]),
        "Wrote opinions for work W5.\n"
    );
    // The session named architect cannot authorize a new round of agent messages.
    assert_eq!(
        engine.refuses(&["release-exchange", "5", "architect", "main", "41"]),
        "Only the owner or overseer can let an exchange continue.\n"
    );
    // The work waits for the items it depends on, at no cell past its limit: the let-go is refused, saying why.
    assert_eq!(
        engine.refuses(&["let-go", "5", "build"]),
        "The cell `build` is not at its limit: a cell is let go on only where the work waits at it for the owner past its \
         limit.\n"
    );
    assert_eq!(
        engine.says(&["cancel", "5", "--why", "No longer wanted."]),
        "Work W5 is cancelled.\n"
    );
    engine.until(&["list", "--all"], |line| {
        plain_line(line) == "#5 (project script) \"Say goodbye\" at level 1, W5 on trial, after #3: cancelled"
    });

    assert_eq!(
        engine.refuses(&["write", "5", "opinions"]),
        "Nothing is given to write: write takes --text, --file or --value.\n"
    );
    assert_eq!(engine.refuses(&["show", "9"]), "There is no work W9.\n");
    assert_eq!(
        engine.refuses(&["write", "5", "plan", "--text", "Mine.", "--why", "A plan of my own."]),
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
    assert!(works.contains("flow trial says no such thing"), "{works}");
    assert_eq!(
        plain(&engine.says(&["list"])),
        "Works go on; slots taken: script 0 of 2.\nNo items.\n"
    );

    // The first item, #3, stands under #2, its home, and the second, #5, under #4, which waits for it, and depends on the
    // first. The root of the project, #1, stands over the homes.
    engine.add(&item("Stable"));
    // A project has one root: a second item on the flow that stands at a root is refused, with the root the project
    // has and how to put the item under it, and nothing is added.
    let second_root = engine.refuses(&[
        "add",
        "--title",
        "Another home",
        "--flow",
        "home",
        "--project",
        "script",
        "--root",
        "--why",
        "A second root.",
    ]);
    assert!(
        second_root.contains("Project script has its root already, #1")
            && second_root.contains("add the item under #1")
            && second_root.contains("(--under)"),
        "{second_root}"
    );
    let second = engine.add(&[
        "add",
        "--title",
        "Total",
        "--flow",
        "trial",
        "--project",
        "script",
        "--depends-on",
        "3",
    ]);
    assert_eq!(
        second,
        "Added item #5 with its work W5, paused: let it on with `wf-agents resume 5`.\n"
    );
    // The home of the first lets go of it: the second stands over it, so it has a parent.
    assert_eq!(
        engine.says(&["remove-dependency", "2", "3", "--why", "The second is its parent now."]),
        "#2 no longer depends on #3.\n"
    );
    let refused = engine.refuses(&["change", "--why", "Apart.", "5:no-longer-depends-on=3"]);
    assert_eq!(
        refused,
        "#3 would stand at a root of the tree, with no item of its own project that has not ended depending on it: in \
         the same change, make an item of its project depend on it (PARENT:depends-on=3); so nothing was changed.\n"
    );
    assert!(
        engine.says(&["show", "3"]).contains("\nDepended on by: #5"),
        "the refused change was not made"
    );
    // Given another parent in the same change, it is made.
    assert_eq!(
        engine.says(&[
            "change",
            "--why",
            "Moved.",
            "5:no-longer-depends-on=3",
            "4:depends-on=3"
        ]),
        "#5 no longer depends on #3.\n#4 depends on #3: its work waits for it to merge.\n"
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
    // The item is #3 under its home, #2, which the owner does not follow, nor the root, #1, so that the list of what is
    // followed has the item alone.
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
    let shown = engine.says(&["show", "3"]);
    assert!(shown.contains("\nFollowed: yes, and nothing is new.\n"), "{shown}");
    assert_eq!(
        plain(&engine.says(&["list", "--followed"])),
        "Works go on; slots taken: script 0 of 2.\nscript: 1 not ended (1 not started).\n#3 (project script) \"Greet the user\" at level 1, \
         W3 on trial, followed: not started, paused at plan by the session architect\n"
    );
    // A clear up to a place the work has not reached is refused, and nothing is cleared.
    let refused = engine.refuses(&["clear", "3", "--upto", "99999"]);
    assert!(refused.contains("has not reached place 99999"), "{refused}");
    let cleared = engine.says(&["clear", "3"]);
    assert!(
        cleared.starts_with("Cleared what was new in the card of work W3 up to place ")
            && cleared.ends_with(": 0 sections were new.\n"),
        "{cleared}"
    );
    assert!(
        engine
            .says(&["show", "3"])
            .contains("\nFollowed: yes, and nothing is new.\n")
    );
    // Not followed, the item is not in the list of what is followed, and followed again it starts from where it is.
    assert_eq!(
        engine.says(&["unfollow", "3", "--why", "Nothing more to look at."]),
        "The item of work W3 is not followed any more.\n"
    );
    assert!(engine.says(&["show", "3"]).contains("\nFollowed: no.\n"));
    assert_eq!(
        plain(&engine.says(&["list", "--followed"])),
        "Works go on; slots taken: script 0 of 2.\nNo item that is followed.\n"
    );
    assert_eq!(engine.says(&["follow", "3"]), "The item of work W3 is followed.\n");
    assert!(
        engine
            .says(&["show", "3"])
            .contains("\nFollowed: yes, and nothing is new.\n")
    );
    // Ended, the item stays followed: a list of what is followed gives it, and a list of what is
    // not ended does not.
    engine.says(&["resume", "3"]);
    engine.until(&["show", "3"], |line| line.starts_with("Now: waits"));
    engine.says(&["let-go", "3", "--halt", "2"]);
    engine.until(&["list", "--followed"], |line| {
        plain_line(line) == "#3 (project script) \"Greet the user\" at level 1, W3 on trial, followed: merged"
    });
    assert_eq!(
        plain(&engine.says(&["list"])),
        format!(
            "Works go on; slots taken: script 0 of 2.\nscript: 2 not ended (1 waiting for items, 1 not started).\n{}\n{}\nAnd 1 item that ended, merged or cancelled: \
             wf-agents list --all\n",
            root_waits(1),
            home_left(3)
        )
    );
}
