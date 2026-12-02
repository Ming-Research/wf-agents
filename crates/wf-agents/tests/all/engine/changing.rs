//! The commands that change items after they were added, against a running engine: each change saying why, several at
//! once all or none, tags, a cancel that keeps the dependencies on the item, a reopen, and an end as merged outside the
//! engine; and the commands whoever plans the work reads the plan with: what changed since a mark, the candidates, a
//! search, a walk of dependencies, the tags and the text of an item in short.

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
    engine.says(&add("Greet the user", "request=Please."));
    engine.says(&add("Say goodbye", "request=Please."));
    assert_eq!(
        engine.says(&["set-title", "2", "Say goodbye by name", "--why", "Names matter."]),
        "#2 is titled \"Say goodbye by name\"; the title it had is kept in its history.\n"
    );
    assert_eq!(
        engine.says(&["add-dependency", "2", "1", "--why", "It greets first."]),
        "#2 depends on #1: its work waits for it to merge.\n"
    );
    assert_eq!(
        engine.refuses(&["add-dependency", "1", "2", "--why", "Turned round."]),
        "#1 cannot depend on #2, which depends on it already: #2 depends on #1.\n"
    );
    // A change says why: one that does not is not asked.
    assert!(!engine.command(&["set-title", "2", "Other"]).status.success());
    let list = engine.says(&["list"]);
    assert!(
        list.contains("\n#2 (project script) \"Say goodbye by name\" at level 1, W2 on trial, after #1: "),
        "{list}"
    );
    let shown = engine.says(&["show", "2"]);
    assert!(
        shown.contains("\nItem #2 was added as \"Say goodbye\" at level 1; changed since:\n"),
        "{shown}"
    );
    assert!(
        shown.contains(": titled \"Say goodbye by name\", because \"Names matter.\"\n"),
        "{shown}"
    );
    assert!(
        shown.contains(": came to depend on #1, because \"It greets first.\"\n"),
        "{shown}"
    );
    // The item 2 depends on is cancelled all the same: 2 keeps its dependency on it, and no longer waits for it.
    assert_eq!(
        engine.says(&["cancel", "1", "--why", "No longer wanted."]),
        "Work W1 is cancelled.\n"
    );
    let list = engine.says(&["list"]);
    assert!(
        list.contains("\n#2 (project script) \"Say goodbye by name\" at level 1, W2 on trial, after #1: "),
        "{list}"
    );
    // An item comes to depend on a cancelled one, and its work does not wait for it.
    engine.says(&add("Wave", "request=Please."));
    assert_eq!(
        engine.says(&["add-dependency", "3", "1", "--why", "It waves after the greeting."]),
        "#3 depends on #1, which is cancelled: its work does not wait for it.\n"
    );
    assert_eq!(
        engine.says(&["remove-dependency", "2", "1", "--why", "They are apart."]),
        "#2 no longer depends on #1.\n"
    );
    assert_eq!(
        engine.refuses(&["remove-dependency", "2", "1", "--why", "Again."]),
        "#2 does not depend on #1.\n"
    );
    assert_eq!(
        engine.says(&["cancel", "2", "--why", "Joined into item 1."]),
        "Work W2 is cancelled.\n"
    );
    // A cancel is said among what happened to the item, with why.
    let shown = engine.until(&["show", "2"], |line| line.contains(": cancelled, because "));
    assert!(
        shown.ends_with(": cancelled, because \"Joined into item 1.\""),
        "{shown}"
    );
    assert_eq!(
        engine.refuses(&["set-title", "2", "Other", "--why", "Clearer."]),
        "#2 is cancelled: an item that has ended takes no change, and is what it ended as; reopen it first.\n"
    );
    assert_eq!(
        engine.says(&["reopen", "2", "--why", "Not joined after all."]),
        "#2 is reopened, paused: let it on with `wf-agents resume 2`.\n"
    );
    let shown = engine.until(&["show", "2"], |line| line.contains(": reopened, because "));
    assert!(
        shown.ends_with(": reopened, because \"Not joined after all.\""),
        "{shown}"
    );
    // The item's history given alone, as `show` names it, holds everything that happened to it, in order.
    let history = engine.says(&["show", "2", "history", "--from", "1"]);
    assert!(
        history.starts_with("Work W2, what happened to its item, 1 to "),
        "{history}"
    );
    assert!(
        history.contains(": cancelled, because \"Joined into item 1.\"\n"),
        "{history}"
    );
    assert!(
        history.ends_with(": reopened, because \"Not joined after all.\"\n"),
        "{history}"
    );
    assert_eq!(
        engine.refuses(&["reopen", "2", "--why", "Again."]),
        "#2 is not cancelled: only a cancelled item is reopened.\n"
    );
}

#[test]
fn an_item_done_in_a_session_is_ended_as_merged_outside_the_engine_from_the_command_line() {
    let place = Place::new(SCRIPT);
    let engine = Engine::start(&place);
    engine.says(&add("Tune the page", "request=Please."));
    engine.says(&add("Use the page", "request=Please."));
    engine.says(&["add-dependency", "2", "1", "--why", "It uses what is tuned."]);
    // The pull request that merged it is named by its number: a change that names none, or something else, is refused
    // saying how, and the item is as it was.
    for wrong in ["1:merged-outside", "1:merged-outside=x"] {
        let parse = engine.refuses(&["change", "--why", "Tuned in a session.", wrong]);
        assert!(parse.contains("the number of the pull request"), "{wrong}: {parse}");
    }
    assert_eq!(
        engine.says(&["change", "--why", "Tuned in a session.", "1:merged-outside=559"]),
        "#1 is ended as merged by pull request 559, outside the engine.\n"
    );
    // It is said among what happened to the item, with why, as what it ended as; it is no cancel.
    let shown = engine.until(&["show", "1"], |line| {
        line.contains(": merged outside the engine, because ")
    });
    assert!(
        shown.ends_with(": merged outside the engine, because \"Tuned in a session.\""),
        "{shown}"
    );
    assert!(!shown.contains("cancelled"), "{shown}");
    // An item that has ended as that takes no change, no cancel and no reopen: a cancel is said as the work's page
    // reads the work, which has merged.
    assert_eq!(
        engine.refuses(&["set-title", "1", "Other", "--why", "Clearer."]),
        "#1 was ended as merged outside the engine: an item that has ended takes no change, and is what it ended as.\n"
    );
    assert_eq!(
        engine.refuses(&["cancel", "1", "--why", "Again."]),
        "Work W1 is not cancelled: it has merged.\n"
    );
    assert_eq!(
        engine.refuses(&["reopen", "1", "--why", "Again."]),
        "#1 is not cancelled: only a cancelled item is reopened.\n"
    );
}

#[test]
fn a_dependency_is_made_the_main_one_from_the_command_line_and_show_and_graph_say_which_one_is() {
    let place = Place::new(SCRIPT);
    let engine = Engine::start(&place);
    engine.says(&add("Greet the user", "request=Please."));
    engine.says(&add("Say goodbye", "request=Please."));
    engine.says(&add("Wave", "request=Please."));
    engine.says(&["add-dependency", "2", "1", "--why", "It greets first."]);
    assert_eq!(
        engine.says(&[
            "add-dependency",
            "3",
            "1",
            "--main",
            "--why",
            "It stands under the wave."
        ]),
        "#3 depends on #1: its work waits for it to merge.\n#3 depends on #1 by its main dependency: the page draws #1 \
         whole under #3.\n"
    );
    assert_eq!(
        engine.says(&["set-main", "3", "1", "--why", "Again."]),
        "#3 depended on #1 by its main dependency already.\n"
    );
    assert_eq!(
        engine.refuses(&["set-main", "1", "2", "--why", "Turned round."]),
        "#1 does not depend on #2.\n"
    );
    // #3 is the main dependency of #1: coming to depend on #2, which depends on #1, it would reach #1 through #2.
    assert_eq!(
        engine.refuses(&["add-dependency", "3", "2", "--why", "It uses the greeting."]),
        "#1 would stand under #3 by its main dependency, but #3 reaches #1 through #2, which depends on #1 too: make \
         the dependency of #2 on #1 the main one; so nothing was changed.\n"
    );
    let shown = engine.says(&["show", "1"]);
    assert!(
        shown.contains("\nDepends on: none.\nDepended on by: #2, #3 (by the main dependency).\n"),
        "{shown}"
    );
    let shown = engine.says(&["show", "3"]);
    assert!(
        shown.contains("\nDepends on: #1 (by the main dependency).\n"),
        "{shown}"
    );
    assert!(
        shown.contains(": its dependency on #1 made the main one, because \"It stands under the wave.\"\n"),
        "{shown}"
    );
    assert_eq!(
        engine.says(&["graph", "1", "--down"]),
        "#1 (project script) \"Greet the user\" at level 1, paused\nWhat depends on it:\n  #2 (project script) \"Say \
         goodbye\" at level 1, paused\n  #3 (project script) \"Wave\" at level 1, paused, by the main dependency\n"
    );
    // Its item cancelled, the main one goes to the earliest made of those left, and `change` makes it the main one
    // again once the item is reopened.
    engine.says(&["cancel", "3", "--why", "Joined into item 2."]);
    let shown = engine.says(&["show", "1"]);
    assert!(
        shown.contains("\nDepended on by: #2 (by the main dependency), #3.\n"),
        "{shown}"
    );
    engine.says(&["reopen", "3", "--why", "Not joined after all."]);
    assert_eq!(
        engine.says(&["change", "--why", "It stands under the wave.", "3:main=1"]),
        "#3 depends on #1 by its main dependency: the page draws #1 whole under #3.\n"
    );
    let shown = engine.says(&["show", "1"]);
    assert!(
        shown.contains("\nDepended on by: #2, #3 (by the main dependency).\n"),
        "{shown}"
    );
}

#[test]
fn a_work_that_has_begun_waits_for_an_item_it_comes_to_depend_on_and_goes_on_when_it_no_longer_does() {
    let place = Place::new(SCRIPT);
    let engine = Engine::start(&place);
    engine.says(&add("Greet the user", "request=Please."));
    engine.says(&add("Say goodbye", "request=Please."));
    // The first work begins, and its plan's run rests at the owner's call, which it made at its limit of returns.
    assert_eq!(engine.says(&["resume", "1"]), "Work W1 goes on.\n");
    engine.until(&["show", "1"], |line| {
        line.starts_with("Now: waits at plan for the owner to answer call 2")
    });
    // It comes to depend on an item whose work never begins, and is said to wait for it, in the list and as shown.
    assert_eq!(
        engine.says(&["add-dependency", "1", "2", "--why", "The greeting needs the goodbye."]),
        "#1 depends on #2: its work waits for it to merge.\n"
    );
    let waits = "the items it depends on to merge: #2";
    engine.until(&["list"], |line| {
        line.contains("\"Greet the user\"") && line.contains(waits)
    });
    engine.until(&["show", "1"], |line| {
        line.starts_with("Now: waits at plan") && line.contains(waits)
    });
    // The owner lets the run go on: no round of it begins while the item has not merged, and the work waits where it
    // stands for the item alone.
    assert_eq!(
        engine.says(&["let-go", "1", "--call", "2"]),
        "The run of work W1 whose call 2 was at its limit goes on.\n"
    );
    engine.until(&["show", "1"], |line| {
        line == format!("Now: waits at plan for {waits}.")
    });
    // It goes on by itself once it no longer depends on the item, and merges.
    assert_eq!(
        engine.says(&["remove-dependency", "1", "2", "--why", "They are apart after all."]),
        "#1 no longer depends on #2.\n"
    );
    engine.until(&["list", "--all"], |line| {
        plain_line(line) == "#1 (project script) \"Greet the user\" at level 1, W1 on trial: merged"
    });
}

#[test]
fn several_changes_are_made_at_once_or_none_and_tags_classify_items() {
    let place = Place::new(SCRIPT);
    let engine = Engine::start(&place);
    engine.says(&add("A", "request=Please."));
    engine.says(&add("B", "request=Please."));
    engine.says(&add("C", "request=Please."));
    assert_eq!(
        engine.says(&[
            "change",
            "--why",
            "Split the work",
            "3:depends-on=1",
            "3:tag=parser",
            "2:tag=page",
            "2:title=B, the page",
        ]),
        "#3 depends on #1: its work waits for it to merge.\n#3 is tagged parser.\n#2 is tagged page.\n#2 is \
         titled \"B, the page\"; the title it had is kept in its history.\n"
    );
    assert_eq!(
        engine.refuses(&[
            "change",
            "--why",
            "Tidy",
            "2:title=B again",
            "1:cancel",
            "3:tag=two words"
        ]),
        "Change 3: \"two words\" is no tag: a tag is a name of 1 to 40 characters with no space and no comma; so none \
         of the changes was made.\n"
    );
    let list = engine.says(&["list"]);
    assert!(
        list.contains("\n#2 (project script) \"B, the page\" at level 1, W2 on trial, tagged page: "),
        "{list}"
    );
    let parse = engine.refuses(&["change", "--why", "Tidy", "3:frob"]);
    assert!(
        parse.starts_with("\"3:frob\" is no change: its kind is none of these."),
        "{parse}"
    );
    let tagged = engine.says(&["list", "--tag", "parser"]);
    assert!(
        tagged.contains("\n#3 (project script) \"C\" at level 1, W3 on trial, after #1, tagged parser: "),
        "{tagged}"
    );
    assert!(!tagged.lines().any(|line| line.starts_with("#1 ")), "{tagged}");
    assert_eq!(engine.says(&["tags"]), "page: 1 open of 1\nparser: 1 open of 1\n");
    assert_eq!(
        engine.says(&["untag", "3", "parser", "--why", "Not the parser's."]),
        "#3 is no longer tagged parser.\n"
    );
    assert_eq!(engine.says(&["tags"]), "page: 1 open of 1\n");
    assert_eq!(
        engine.says(&["tag", "3", "page", "--why", "The page's too."]),
        "#3 is tagged page.\n"
    );
}

#[test]
fn the_plan_is_read_by_what_changed_the_candidates_a_search_a_walk_and_the_text_of_an_item() {
    let place = Place::new(SCRIPT);
    let engine = Engine::start(&place);
    engine.says(&add(
        "Base",
        "request=# Header\nThe header parser drops a byte.\n\nMore about it.",
    ));
    engine.says(&[
        "add",
        "--title",
        "On base",
        "--flow",
        "trial",
        "--project",
        "script",
        "--depends-on",
        "1",
    ]);
    engine.says(&add("Lone", "request=Please."));
    assert_eq!(
        engine.says(&["candidates"]),
        "0 of 2 slots taken; 2 items could be let on now, those more items wait for first:\n  #1 (project script) \
         \"Base\" at level 1, paused; 1 open item waits for it; let on, it begins: wf-agents resume 1\n  #3 (project \
         script) \"Lone\" at level 1, paused; nothing waits for it; let on, it begins: wf-agents resume 3\n"
    );
    // The text around a mention is cut to about 80 characters, each run of white space one space.
    assert_eq!(
        engine.says(&["search", "HEADER"]),
        "#1 (project script) \"Base\", request: # «Header» The header parser drops a byte. Mor… (1 more there)\n"
    );
    assert_eq!(engine.says(&["search", "nowhere"]), "Nothing mentions \"nowhere\".\n");
    assert_eq!(
        engine.says(&["graph", "1"]),
        "#1 (project script) \"Base\" at level 1, paused\nIt depends on no item.\nWhat depends on it:\n  #2 (project \
         script) \"On base\" at level 1, paused, by the main dependency\n"
    );
    assert_eq!(
        engine.says(&["graph", "2", "--down"]),
        "#2 (project script) \"On base\" at level 1, paused\nNo item depends on it.\n"
    );
    assert_eq!(
        engine.says(&["graph", "2", "--up"]),
        "#2 (project script) \"On base\" at level 1, paused\nIt depends on:\n  #1 (project script) \"Base\" at level 1, \
         paused, by the main dependency\n"
    );
    let text = engine.says(&["text", "1"]);
    assert!(
        text.starts_with(
            "#1 \"Base\":\nrequest (56 characters):\n  # Header\n  The header parser drops a byte.\n  (in short; \
             whole: wf-agents text 1 request --whole)\nIts other blocks: "
        ),
        "{text}"
    );
    assert_eq!(
        engine.says(&["text", "1", "request", "--whole"]),
        "#1 \"Base\":\nrequest:\n# Header\nThe header parser drops a byte.\n\nMore about it.\n"
    );
    assert!(
        engine
            .refuses(&["text", "1", "nothing"])
            .starts_with("#1 has no version of nothing")
    );
    // What changed: each item added, then nothing more, then a change, with why.
    let first = engine.says(&["changes"]);
    assert!(
        first.contains("#2 (project script) added as \"On base\" at level 1, after #1"),
        "{first}"
    );
    assert!(first.ends_with("Next: wf-agents changes --since 3\n"), "{first}");
    assert_eq!(
        engine.says(&["changes", "--since", "3"]),
        "Nothing changed in the plan since the mark.\nNext: wf-agents changes --since 3\n"
    );
    engine.says(&["set-title", "3", "Alone", "--why", "Clearer."]);
    let since = engine.says(&["changes", "--since", "3"]);
    assert!(
        since.contains(": #3 (project script) titled \"Alone\", because \"Clearer.\".\n"),
        "{since}"
    );
    assert!(since.ends_with("Next: wf-agents changes --since 3,3.1.0\n"), "{since}");
}

// A list counts the items of each project by state, from the state the engine gives, and is asked of one project alone;
// a project the installation does not name is refused with the names it knows. A work added and not let on has begun no
// round: it is not started, as the page says it.
#[test]
fn a_list_counts_each_project_by_state_is_asked_by_project_and_refuses_an_unknown_one() {
    let place = Place::new(SCRIPT);
    let engine = Engine::start(&place);
    engine.says(&add("A", "request=Please."));
    engine.says(&add("B", "request=Please."));
    let list = engine.says(&["list"]);
    assert!(
        list.lines().any(|line| line == "script: 2 not ended (2 not started)."),
        "{list}"
    );
    let by = engine.says(&["list", "--project", "script"]);
    assert!(by.contains("\nscript: 2 not ended (2 not started).\n"), "{by}");
    assert!(by.contains("\n#1 (project script) \"A\""), "{by}");
    let unknown = engine.refuses(&["list", "--project", "nowhere"]);
    assert!(
        unknown.starts_with("There is no project nowhere; the projects are: ") && unknown.contains("script"),
        "{unknown}"
    );
    // What a paused work with no round says is the same in the other commands that say what it does now.
    let shown = engine.says(&["show", "1"]);
    assert!(shown.contains("\nNow: not started, paused at "), "{shown}");
}

// The reason of a pause that is 5,001 characters long is cut to its first line in `list`, which says where more is; `show`
// gives 2,000 characters of it and says how many it left out and the command that gives the whole; and `show --whole`
// gives the whole, which a part of the work does not take.
#[test]
fn show_gives_a_long_reason_within_a_bound_and_whole_where_asked_for_it() {
    let place = Place::new(SCRIPT);
    let engine = Engine::start(&place);
    engine.says(&add("A", "request=Please."));
    let why = format!("{}\n{}", "a".repeat(300), "b".repeat(4_700));
    let mut waiting = add("B", "request=Please.");
    waiting.extend(["--why", &why, "--waits-for", "1"]);
    engine.says(&waiting);
    let list = engine.says(&["list"]);
    assert!(list.contains("(cut; more in `wf-agents show 2`)"), "{list}");
    assert!(!list.contains(&"b".repeat(10)), "{list}");
    let shown = engine.says(&["show", "2"]);
    assert!(
        shown.contains("(cut: 2000 of 5001 characters; the whole: `wf-agents show 2 --whole`)"),
        "{shown}"
    );
    assert!(
        shown.contains(&"b".repeat(1_699)) && !shown.contains(&"b".repeat(1_700)),
        "{shown}"
    );
    let whole = engine.says(&["show", "2", "--whole"]);
    assert!(whole.contains(&why) && !whole.contains("(cut"), "{whole}");
    assert!(!engine.refuses(&["show", "2", "history", "--whole"]).is_empty());
}
