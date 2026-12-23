//! The commands that change items after they were added, against a running engine: each change saying why, several at
//! once all or none, tags, a cancel that keeps the dependencies on the item, a reopen, and an end as merged outside the
//! engine; a hold and a move among siblings; and the commands whoever plans the work reads the plan with: what changed
//! since a mark, a search, a walk of dependencies, the tags and the text of an item in short.

use crate::engine::{Engine, Place, SCRIPT, plain_line};

/// An item of the trial flow with this title, its request saying this.
fn add<'a>(title: &'a str, request: &'a str) -> Vec<&'a str> {
    vec![
        "add",
        "--title",
        title,
        "--flow",
        "trial",
        "--project",
        "script",
        "--write",
        request,
    ]
}

#[test]
fn an_item_not_begun_is_retitled_made_to_wait_cancelled_and_reopened_saying_why_from_the_command_line() {
    let place = Place::new(SCRIPT);
    let engine = Engine::start(&place);
    engine.add(&add("Greet the user", "request=Please."));
    engine.add(&add("Say goodbye", "request=Please."));
    assert_eq!(
        engine.says(&["set-title", "5", "Say goodbye by name", "--why", "Names matter."]),
        "#5 is titled \"Say goodbye by name\"; the title it had is kept in its history.\n"
    );
    assert_eq!(
        engine.says(&["add-dependency", "5", "3", "--why", "It greets first."]),
        "#5 depends on #3: its work waits for it to end.\n"
    );
    assert_eq!(
        engine.refuses(&["add-dependency", "3", "5", "--why", "Turned round."]),
        "#3 cannot depend on #5, which depends on it already: #5 depends on #3.\n"
    );
    // A change says why: one that does not is not asked.
    assert!(!engine.command(&["set-title", "5", "Other"]).status.success());
    let list = engine.says(&["list"]);
    assert!(
        list.contains("\n#5 (project script) \"Say goodbye by name\" at level 1, W5 on trial, after #3: "),
        "{list}"
    );
    let shown = engine.says(&["show", "5"]);
    assert!(
        shown.contains("\nItem #5 was added as \"Say goodbye\" at level 1, by the session architect; changed since:\n"),
        "{shown}"
    );
    assert!(
        shown.contains(": titled \"Say goodbye by name\", by the session architect, because \"Names matter.\"\n"),
        "{shown}"
    );
    assert!(
        shown.contains(": came to depend on #3, by the session architect, because \"It greets first.\"\n"),
        "{shown}"
    );
    // The item #5 depends on is cancelled all the same: #5 keeps its dependency on it, and no longer waits for it.
    assert_eq!(
        engine.says(&["cancel", "3", "--why", "No longer wanted."]),
        "Work W3 is cancelled.\n"
    );
    let list = engine.says(&["list"]);
    assert!(
        list.contains("\n#5 (project script) \"Say goodbye by name\" at level 1, W5 on trial, after #3: "),
        "{list}"
    );
    // An item comes to depend on a cancelled one, and its work does not wait for it.
    engine.add(&add("Wave", "request=Please."));
    assert_eq!(
        engine.says(&["add-dependency", "7", "3", "--why", "It waves after the greeting."]),
        "#7 depends on #3, which is cancelled: its work does not wait for it.\n"
    );
    assert_eq!(
        engine.says(&["remove-dependency", "5", "3", "--why", "They are apart."]),
        "#5 no longer depends on #3.\n"
    );
    assert_eq!(
        engine.refuses(&["remove-dependency", "5", "3", "--why", "Again."]),
        "#5 does not depend on #3.\n"
    );
    assert_eq!(
        engine.says(&["cancel", "5", "--why", "Joined into item 1."]),
        "Work W5 is cancelled.\n"
    );
    // A cancel is said among what happened to the item, with why.
    let shown = engine.until(&["show", "5"], |line| {
        line.contains(": cancelled, by the session architect, because ")
    });
    assert!(
        shown.ends_with(": cancelled, by the session architect, because \"Joined into item 1.\""),
        "{shown}"
    );
    assert_eq!(
        engine.refuses(&["set-title", "5", "Other", "--why", "Clearer."]),
        "#5 is cancelled: an item that has ended takes no change, and is what it ended as; reopen it first.\n"
    );
    assert_eq!(
        engine.says(&["reopen", "5", "--why", "Not joined after all."]),
        "#5 is reopened: it runs again while it is open or a running item of its project depends on it, and it is not on hold.\n"
    );
    let shown = engine.until(&["show", "5"], |line| {
        line.contains(": reopened, by the session architect, because ")
    });
    assert!(
        shown.ends_with(": reopened, by the session architect, because \"Not joined after all.\""),
        "{shown}"
    );
    // The item's history given alone, as `show` names it, holds everything that happened to it, in order, the latest
    // first read; and refuses to be given from a place counted from the first.
    let history = engine.says(&["show", "5", "history"]);
    assert!(
        history.starts_with("Work W5, what happened to its item, the latest "),
        "{history}"
    );
    assert!(
        engine
            .refuses(&["show", "5", "history", "--from", "1"])
            .contains("use `--before-time TIME`")
    );
    assert!(
        history.contains(": cancelled, by the session architect, because \"Joined into item 1.\"\n"),
        "{history}"
    );
    assert!(
        history.ends_with(": reopened, by the session architect, because \"Not joined after all.\"\n"),
        "{history}"
    );
    assert_eq!(
        engine.refuses(&["reopen", "5", "--why", "Again."]),
        "#5 is not cancelled: only a cancelled item is reopened.\n"
    );
}

#[test]
fn an_item_done_in_a_session_is_ended_as_merged_outside_the_engine_from_the_command_line() {
    // The project's host says the pull request numbered 559 is merged into main and 561 into another branch, and 12 is
    // open.
    let script = format!(
        "{SCRIPT}\n[[merged]]\nproject = \"script\"\nnumber = 559\n\n\
         [[merged]]\nproject = \"script\"\nnumber = 561\ninto = \"other\"\n\n\
         [[pulls]]\nproject = \"script\"\nnumber = 12\ntitle = \"Tune the page\"\nbranch = \"tune\"\nupdated = 0\n"
    );
    let place = Place::new(&script);
    let engine = Engine::start(&place);
    engine.add(&add("Tune the page", "request=Please."));
    engine.add(&add("Use the page", "request=Please."));
    engine.says(&["add-dependency", "5", "3", "--why", "It uses what is tuned."]);
    // The pull request that merged it is named by its number: a change that names none, or something else, is refused
    // saying how, and the item is as it was.
    for wrong in ["3:merged-outside", "3:merged-outside=x"] {
        let parse = engine.refuses(&["change", "--why", "Tuned in a session.", wrong]);
        assert!(parse.contains("the number of the pull request"), "{wrong}: {parse}");
    }
    // A pull request the project's host does not say is merged into main ends nothing, whether the host has none of that
    // number, says it is open, or says it merged into another branch: the refusal says which, and the item is as it was.
    // Each is asked of an item of its own, and all are compared at once, so that a pull request taken as merged shows
    // beside the others.
    let cases = [
        (7, "560", "the host has no pull request 560"),
        (9, "12", "pull request 12 is still open"),
        (11, "561", "it merged into other, not into main"),
    ];
    for (item, ..) in cases {
        engine.add(&add(&format!("Check {item}"), "request=Please."));
    }
    let mut said = Vec::new();
    for (item, wrong, why) in cases {
        let change = format!("{item}:merged-outside={wrong}");
        let out = engine.command(&["change", "--why", "Tuned in a session.", &change]);
        let refused = String::from_utf8_lossy(&out.stderr);
        let words = refused.contains(&format!(
            "Pull request {wrong} is not merged into the main of the project of #{item}"
        )) && refused.contains(why);
        let ended = engine
            .says(&["show", &item.to_string()])
            .contains("merged outside the engine");
        said.push((wrong, out.status.success(), words, ended));
    }
    assert_eq!(
        said,
        [
            ("560", false, true, false),
            ("12", false, true, false),
            ("561", false, true, false)
        ]
    );
    assert_eq!(
        engine.says(&["change", "--why", "Tuned in a session.", "3:merged-outside=559"]),
        "#3 is ended as merged by pull request 559, outside the engine.\n"
    );
    // It is said among what happened to the item, with why, as what it ended as; it is no cancel.
    let shown = engine.until(&["show", "3"], |line| {
        line.contains(": merged outside the engine, by the session architect, because ")
    });
    assert!(
        shown.ends_with(": merged outside the engine, by the session architect, because \"Tuned in a session.\""),
        "{shown}"
    );
    assert!(!shown.contains("cancelled"), "{shown}");
    // An item that has ended as that takes no change, no cancel and no reopen: a cancel is said as the work's page
    // reads the work, which has merged.
    assert_eq!(
        engine.refuses(&["set-title", "3", "Other", "--why", "Clearer."]),
        "#3 was ended as merged outside the engine: an item that has ended takes no change, and is what it ended as.\n"
    );
    assert_eq!(
        engine.refuses(&["cancel", "3", "--why", "Again."]),
        "Work W3 is not cancelled: it has merged.\n"
    );
    assert_eq!(
        engine.refuses(&["reopen", "3", "--why", "Again."]),
        "#3 is not cancelled: only a cancelled item is reopened.\n"
    );
}

#[test]
fn a_dependency_is_made_the_main_one_from_the_command_line_and_show_and_graph_say_which_one_is() {
    let place = Place::new(SCRIPT);
    let engine = Engine::start(&place);
    engine.add(&add("Greet the user", "request=Please."));
    engine.add(&add("Say goodbye", "request=Please."));
    engine.add(&add("Wave", "request=Please."));
    engine.says(&["add-dependency", "5", "3", "--why", "It greets first."]);
    assert_eq!(
        engine.says(&[
            "add-dependency",
            "7",
            "3",
            "--main",
            "--why",
            "It stands under the wave."
        ]),
        "#7 depends on #3: its work waits for it to end.\n#7 depends on #3 by its main dependency: the page draws #3 \
         whole under #7.\n#3 is now drawn under #7, not under #2.\n"
    );
    assert_eq!(
        engine.says(&["set-main", "7", "3", "--why", "Again."]),
        "#7 depended on #3 by its main dependency already.\n"
    );
    assert_eq!(
        engine.refuses(&["set-main", "3", "5", "--why", "Turned round."]),
        "#3 does not depend on #5; #5 depends on #3, so `main` is set on #5, to #3.\n"
    );
    let shown = engine.says(&["show", "3"]);
    assert!(
        shown.contains("\nDepends on: none.\nDepended on by: #2, #5, #7 (by the main dependency).\n"),
        "{shown}"
    );
    let shown = engine.says(&["show", "7"]);
    assert!(
        shown.contains("\nDepends on: #3 (by the main dependency).\n"),
        "{shown}"
    );
    assert!(
        shown.contains(": its dependency on #3 made the main one, by the session architect, because \"It stands under the wave.\"\n"),
        "{shown}"
    );
    assert_eq!(
        engine.says(&["graph", "3", "--down"]),
        "#3 (project script) \"Greet the user\" at level 1, out of scope\nWhat depends on it:\n  #2 (project script) \
         \"Home\" at level 1, going on\n    #1 (project script) \"Home\" at level 1, going on, by the main \
         dependency\n  #5 (project script) \"Say goodbye\" at level 1, going on\n    #4 (project script) \"Home\" at \
         level 1, going on, by the main dependency\n      #1 (project script) \"Home\" at level 1, going on, by the \
         main dependency, shown above\n  #7 (project script) \"Wave\" at level 1, going on, by the main dependency\n    \
         #6 (project script) \"Home\" at level 1, going on, by the main dependency\n      #1 (project script) \
         \"Home\" at level 1, going on, by the main dependency, shown above\n"
    );
    // Its item cancelled, the main one goes to the earliest made of those left, and `change` makes it the main one
    // again once the item is reopened.
    engine.says(&["cancel", "7", "--why", "Joined into item 3."]);
    let shown = engine.says(&["show", "3"]);
    assert!(
        shown.contains("\nDepended on by: #2 (by the main dependency), #5, #7.\n"),
        "{shown}"
    );
    engine.says(&["reopen", "7", "--why", "Not joined after all."]);
    assert_eq!(
        engine.says(&["change", "--why", "It stands under the wave.", "7:main=3"]),
        "#7 depends on #3 by its main dependency: the page draws #3 whole under #7.\n#3 is now drawn under #7, not under \
         #2.\n"
    );
    let shown = engine.says(&["show", "3"]);
    assert!(
        shown.contains("\nDepended on by: #2, #5, #7 (by the main dependency).\n"),
        "{shown}"
    );
    // #7 is the main dependency of #3: coming to depend on #5, which depends on #3, it would reach #3 through #5. The
    // write did not ask for it to stay the main one, so the engine moves the main dependency of #3 to the earliest made
    // of those that reach no other, and asking for #7 again is refused.
    assert_eq!(
        engine.says(&["add-dependency", "7", "5", "--why", "It uses the greeting."]),
        "#7 depends on #5: its work waits for it to end.\n#3 is now drawn under #2, not under #7.\n"
    );
    let shown = engine.says(&["show", "3"]);
    assert!(
        shown.contains("\nDepended on by: #2 (by the main dependency), #5, #7.\n"),
        "{shown}"
    );
    assert_eq!(
        engine.refuses(&["set-main", "7", "3", "--why", "Back under the wave."]),
        "#3 would stand under #7 by its main dependency, but #7 reaches #3 through #5, which depends on #3 too: make \
         the dependency of #5 on #3 the main one; so nothing was changed.\n"
    );
}

#[test]
fn a_work_that_has_begun_waits_for_an_item_it_comes_to_depend_on_and_goes_on_when_it_no_longer_does() {
    let place = Place::new(SCRIPT);
    let engine = Engine::start(&place);
    engine.add(&add("Greet the user", "request=Please."));
    engine.add(&add("Say goodbye", "request=Please."));
    // The first work begins, and its plan's run rests at the owner's call, which it made at its limit of returns.
    engine.says(&["open", "3"]);
    engine.until(&["show", "3"], |line| line.starts_with("  limit: "));
    // It comes to depend on an item whose work never begins, and is said to wait for it, in the list and as shown.
    assert_eq!(
        engine.says(&["add-dependency", "3", "5", "--why", "The greeting needs the goodbye."]),
        "#3 depends on #5: its work waits for it to end.\n"
    );
    let waits = "the items it depends on to end: #5";
    engine.until(&["list"], |line| {
        line.contains("\"Greet the user\"") && line.contains(waits)
    });
    engine.until(&["show", "3"], |line| {
        line.starts_with("Now: waits at plan") && line.contains(waits)
    });
    // The owner lets the run go on: no round of it begins while the item has not merged, and the work waits where it
    // stands for the item alone.
    assert_eq!(
        engine.says(&["let-go", "3", "--halt", "2"]),
        "The run of work W3 whose halt 2 was at its limit goes on.\n"
    );
    engine.until(&["show", "3"], |line| {
        line == format!("Now: waits at plan for {waits}.")
    });
    // It goes on by itself once it no longer depends on the item, and merges.
    assert_eq!(
        engine.says(&["remove-dependency", "3", "5", "--why", "They are apart after all."]),
        "#3 no longer depends on #5.\n"
    );
    engine.until(&["list", "--all"], |line| {
        plain_line(line) == "#3 (project script) \"Greet the user\" at level 1, W3 on trial: merged"
    });
}

#[test]
fn several_changes_are_made_at_once_or_none_and_tags_classify_items() {
    let place = Place::new(SCRIPT);
    let engine = Engine::start(&place);
    engine.add(&add("A", "request=Please."));
    engine.add(&add("B", "request=Please."));
    engine.add(&add("C", "request=Please."));
    assert_eq!(
        engine.says(&[
            "change",
            "--why",
            "Split the work",
            "7:depends-on=3",
            "7:tag=parser",
            "5:tag=page",
            "5:title=B, the page",
        ]),
        "#7 depends on #3: its work waits for it to end.\n#7 is tagged parser.\n#5 is tagged page.\n#5 is \
         titled \"B, the page\"; the title it had is kept in its history.\n"
    );
    assert_eq!(
        engine.refuses(&[
            "change",
            "--why",
            "Tidy",
            "5:title=B again",
            "3:cancel",
            "7:tag=two words"
        ]),
        "Change 3: \"two words\" is no tag: a tag is a name of 1 to 40 characters with no space and no comma; so none \
         of the changes was made.\n"
    );
    let list = engine.says(&["list"]);
    assert!(
        list.contains("\n#5 (project script) \"B, the page\" at level 1, W5 on trial, tagged page: "),
        "{list}"
    );
    let parse = engine.refuses(&["change", "--why", "Tidy", "7:frob"]);
    assert!(
        parse.starts_with("\"7:frob\" is no change: its kind is none of these."),
        "{parse}"
    );
    let tagged = engine.says(&["list", "--tag", "parser"]);
    assert!(
        tagged.contains("\n#7 (project script) \"C\" at level 1, W7 on trial, after #3, tagged parser: "),
        "{tagged}"
    );
    assert!(!tagged.lines().any(|line| line.starts_with("#3 ")), "{tagged}");
    assert_eq!(engine.says(&["tags"]), "page: 1 open of 1\nparser: 1 open of 1\n");
    assert_eq!(
        engine.says(&["untag", "7", "parser", "--why", "Not the parser's."]),
        "#7 is no longer tagged parser.\n"
    );
    assert_eq!(engine.says(&["tags"]), "page: 1 open of 1\n");
    assert_eq!(
        engine.says(&["tag", "7", "page", "--why", "The page's too."]),
        "#7 is tagged page.\n"
    );
}

#[test]
fn the_plan_is_read_by_what_changed_a_search_a_walk_and_the_text_of_an_item() {
    let place = Place::new(SCRIPT);
    let engine = Engine::start(&place);
    engine.add(&add(
        "Base",
        "request=# Header\nThe header parser drops a byte.\n\nMore about it.",
    ));
    engine.add(&[
        "add",
        "--title",
        "On base",
        "--flow",
        "trial",
        "--project",
        "script",
        "--depends-on",
        "3",
    ]);
    engine.add(&add("Lone", "request=Please."));
    // The text around a mention is cut to about 80 characters, each run of white space one space.
    assert_eq!(
        engine.says(&["search", "HEADER"]),
        "#3 (project script) \"Base\", request: # «Header» The header parser drops a byte. Mor… (1 more there)\n"
    );
    assert_eq!(engine.says(&["search", "nowhere"]), "Nothing mentions \"nowhere\".\n");
    assert_eq!(
        engine.says(&["graph", "3"]),
        "#3 (project script) \"Base\" at level 1, out of scope\nIt depends on no item.\nWhat depends on it:\n  #2 \
         (project script) \"Home\" at level 1, going on, by the main dependency\n    #1 (project script) \"Home\" at \
         level 1, going on, by the main dependency\n  #5 (project script) \"On base\" at level 1, going on\n    #4 \
         (project script) \"Home\" at level 1, going on, by the main dependency\n      #1 (project script) \"Home\" at \
         level 1, going on, by the main dependency, shown above\n"
    );
    assert_eq!(
        engine.says(&["graph", "5", "--down"]),
        "#5 (project script) \"On base\" at level 1, going on\nWhat depends on it:\n  #4 (project script) \"Home\" \
         at level 1, going on, by the main dependency\n    #1 (project script) \"Home\" at level 1, going on, by the \
         main dependency\n"
    );
    assert_eq!(
        engine.says(&["graph", "5", "--up"]),
        "#5 (project script) \"On base\" at level 1, going on\nIt depends on:\n  #3 (project script) \"Base\" at level \
         1, out of scope\n"
    );
    let text = engine.says(&["text", "3"]);
    assert!(
        text.starts_with(
            "#3 \"Base\":\nrequest (56 characters):\n  # Header\n  The header parser drops a byte.\n  (in short; \
             whole: wf-agents text 3 request --whole)\nIts other blocks: "
        ),
        "{text}"
    );
    assert_eq!(
        engine.says(&["text", "3", "request", "--whole"]),
        "#3 \"Base\":\nrequest:\n# Header\nThe header parser drops a byte.\n\nMore about it.\n"
    );
    assert!(
        engine
            .refuses(&["text", "3", "nothing"])
            .starts_with("#3 has no version of nothing")
    );
    // An item that is not there is said so, as the item's graph says it: the list of every item is not read for one.
    let none = engine.refuses(&["text", "9"]);
    assert!(none.contains("There is no item #9."), "{none}");
    // What changed: each item added with its home, which comes to depend on it, and the home under the root of the
    // project, which comes to depend on the home, then nothing more, then a change, with why.
    let first = engine.says(&["changes"]);
    assert!(
        first.contains("#5 (project script) added as \"On base\" at level 1, after #3"),
        "{first}"
    );
    assert!(
        first.ends_with("Next: wf-agents changes --since 7,1.3.0,2.1.0,4.1.0,6.1.0\n"),
        "{first}"
    );
    assert_eq!(
        engine.says(&["changes", "--since", "7,1.3.0,2.1.0,4.1.0,6.1.0"]),
        "Nothing changed in the plan since the mark.\nNext: wf-agents changes --since 7,1.3.0,2.1.0,4.1.0,6.1.0\n"
    );
    engine.says(&["set-title", "7", "Alone", "--why", "Clearer."]);
    let since = engine.says(&["changes", "--since", "7,1.3.0,2.1.0,4.1.0,6.1.0"]);
    assert!(
        since.contains(": #7 (project script) titled \"Alone\", by the session architect, because \"Clearer.\".\n"),
        "{since}"
    );
    assert!(
        since.ends_with("Next: wf-agents changes --since 7,1.3.0,2.1.0,4.1.0,6.1.0,7.1.0\n"),
        "{since}"
    );
}

// A list counts the items of each project by state, from the state the engine gives, and is asked of one project alone;
// a project the installation does not name is refused with the names it knows. A work added and not let on has begun no
// round: it is not started, and out of the running scope until it is opened or a running item of its project depends on it.
#[test]
fn a_list_counts_each_project_by_state_is_asked_by_project_and_refuses_an_unknown_one() {
    let place = Place::new(SCRIPT);
    let engine = Engine::start(&place);
    engine.add(&add("A", "request=Please."));
    engine.add(&add("B", "request=Please."));
    let list = engine.says(&["list"]);
    assert!(
        list.lines()
            .any(|line| line == "script: 5 not ended (3 waiting for items, 2 out of scope)."),
        "{list}"
    );
    let by = engine.says(&["list", "--project", "script"]);
    assert!(
        by.contains("\nscript: 5 not ended (3 waiting for items, 2 out of scope).\n"),
        "{by}"
    );
    assert!(by.contains("\n#3 (project script) \"A\""), "{by}");
    let unknown = engine.refuses(&["list", "--project", "nowhere"]);
    assert!(
        unknown.starts_with("There is no project nowhere; the projects are: ") && unknown.contains("script"),
        "{unknown}"
    );
    // What a work out of the scope with no round says is the same in the other commands that say what it does now.
    let shown = engine.says(&["show", "3"]);
    assert!(shown.contains("\nNow: not started, out of scope at "), "{shown}");
}

// An item is put on hold and taken off it, and moved among what its parent depends on, from the command line, each
// saying what it did, and the walk of the plan says the hold; a project's root is put on hold and taken off it as any
// item, and a move under an item that is not the parent is refused. Fails where a command is sent as another change
// than it names, or says another.
#[test]
fn an_item_is_put_on_hold_taken_off_it_and_moved_among_its_siblings_from_the_command_line() {
    let place = Place::new(SCRIPT);
    let engine = Engine::start(&place);
    engine.add(&add("Greet the user", "request=Please."));
    engine.add(&add("Say goodbye", "request=Please."));
    assert_eq!(
        engine.says(&["hold", "3", "--why", "Not yet."]),
        "#3 is put on hold: its work begins no round until it is taken off hold.\n"
    );
    let walked = engine.says(&["graph", "2", "--up"]);
    assert!(
        walked.contains("\n  #3 (project script) \"Greet the user\" at level 1, on hold"),
        "{walked}"
    );
    assert_eq!(
        engine.says(&["hold", "3", "--why", "Not yet."]),
        "#3 was on hold for that reason already.\n"
    );
    assert_eq!(
        engine.says(&["unhold", "3", "--why", "Its turn came."]),
        "#3 is taken off hold: its work runs while it is open or a running item of its project depends on it, and no other hold stops it.\n"
    );
    assert!(!engine.refuses(&["unhold", "3", "--why", "Again."]).is_empty());
    assert_eq!(
        engine.says(&["hold", "1", "--why", "The root."]),
        "#1 is put on hold: its work begins no round until it is taken off hold.\n"
    );
    assert_eq!(
        engine.says(&["unhold", "1", "--why", "The root goes on."]),
        "#1 is taken off hold: its work runs while it is open or a running item of its project depends on it, and no other hold stops it.\n"
    );
    // The homes, #2 and #4, stand under the root, #1, in the order they were added.
    assert_eq!(
        engine.says(&["order", "4", "--under", "1", "--first", "--why", "Goodbye first."]),
        "#4 is moved first among what #1 depends on.\n"
    );
    assert_eq!(
        engine.says(&["order", "4", "--under", "1", "--before", "2", "--why", "Goodbye first."]),
        "#4 stood there among what #1 depends on already.\n"
    );
    assert_eq!(
        engine.says(&["order", "4", "--under", "1", "--last", "--why", "Greeting first."]),
        "#4 is moved last among what #1 depends on.\n"
    );
    assert!(
        !engine
            .refuses(&["order", "3", "--under", "1", "--first", "--why", "Not its parent."])
            .is_empty()
    );
}

// What happened to an item is given a hundred entries at a time, the latest first, with how many came before them and
// the command that gives those: an item tagged a hundred and twenty times in three batches, of twenty, fifty and fifty,
// gives the latest hundred, then the twenty-one before them, the first batch and the request written as it was added,
// its adding said by `show` alone. A page also takes what was made at the time of its oldest entry, so the hundred end
// where a batch begins. Fails where `show history` gives
// more than a hundred at once, loses or repeats an entry between two answers, or says a command that does not give the
// rest.
#[test]
fn what_happened_to_an_item_is_given_a_hundred_entries_at_a_time_the_latest_first() {
    let place = Place::new(SCRIPT);
    let engine = Engine::start(&place);
    engine.add(&add("A", "request=Please."));
    for batch in [0..20, 20..70, 70..120] {
        let tags: Vec<String> = batch.map(|n| format!("3:tag=t{n}")).collect();
        let mut args = vec!["change", "--why", "Tagged"];
        args.extend(tags.iter().map(String::as_str));
        engine.says(&args);
    }
    let latest = engine.says(&["show", "3", "history"]);
    let lines: Vec<&str> = latest.lines().collect();
    assert_eq!(
        lines[0], "Work W3, what happened to its item, the latest 100:",
        "{latest}"
    );
    assert_eq!(lines.len(), 102, "{latest}");
    let more = (lines[1].strip_prefix("  And 21 earlier: wf-agents "))
        .unwrap_or_else(|| panic!("no command gives the earlier: {latest}"));
    let args: Vec<&str> = more.split_whitespace().collect();
    let earlier = engine.says(&args);
    let head = earlier.lines().next().unwrap_or_default();
    assert!(
        head.starts_with("Work W3, what happened to its item before ") && head.ends_with(", the latest 21:"),
        "{earlier}"
    );
    assert_eq!(earlier.lines().count(), 22, "{earlier}");
    // Every tagging is said once across the two answers.
    let mut tagged: Vec<&str> = (latest.lines().chain(earlier.lines()))
        .filter_map(|line| line.split_once(": tagged ").map(|(_, rest)| rest))
        .collect();
    tagged.sort_unstable();
    tagged.dedup();
    assert_eq!(tagged.len(), 120);
}

// A cancel of a work whose round takes long to stop is taken: the command succeeds and says the work ends once what is
// under way stops. Fails where it answers that the work is not cancelled.
#[test]
fn a_cancel_while_a_round_is_under_way_is_taken_and_says_the_work_ends_once_it_stops() {
    let script = "[[flows.trial.rounds]]\ncell = \"plan\"\ntook = { ms = 600000 }\nstops_ms = 600000\n";
    let place = Place::new(script);
    let engine = Engine::start(&place);
    engine.add(&add("Greet the user", "request=Please."));
    engine.says(&["open", "3"]);
    engine.until(&["show", "3"], |line| line.contains("run 1 of plan"));
    let said = engine.says(&["cancel", "3", "--why", "Not wanted now."]);
    assert!(
        said.contains("The cancel of work W3 is taken: it ends once what is under way of it stops. Now: "),
        "{said}"
    );
}
