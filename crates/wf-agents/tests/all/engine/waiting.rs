//! `wf-agents wait`: what needs whoever plans the work, waited for and said a line each, with the mark to give next:
//! what stands, whole, with no mark, and what a mark has not seen.

use crate::engine::{Engine, Place, SCRIPT};

/// The mark the answer says to give next, and the answer without that last line.
fn split(said: &str) -> (&str, &str) {
    let (lines, next) = said.trim_end().rsplit_once('\n').unwrap_or(("", said.trim_end()));
    let mark = next
        .strip_prefix("Next: wf-agents wait --since ")
        .unwrap_or_else(|| panic!("the answer does not end with the mark: {said:?}"));
    (lines, mark)
}

#[test]
fn wait_gives_what_stands_then_the_owners_call_once_the_plan_reaches_its_limit_then_nothing_from_its_mark_then_the_merge()
 {
    let place = Place::new(SCRIPT);
    let engine = Engine::start(&place);
    let said = engine.says(&["wait", "--for", "0"]);
    let (lines, start) = split(&said);
    assert_eq!(lines, "Nothing stands to be handled; what comes is given as it comes.");
    // The item stands under a home, #2, under the root of the project, #1, so that it is #3: it stands at no root, and
    // `wait` says none.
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
    // With no mark, what stands: nothing, as a work out of the running scope waits on no one; the scope is the owner's
    // to open, and an item that waits for one out of it is not said to wait for an item that does not go on.
    let said = engine.says(&["wait", "--for", "0"]);
    assert_eq!(
        split(&said).0,
        "Nothing stands to be handled; what comes is given as it comes.",
        "{said}"
    );
    engine.says(&["open", "3"]);
    // With no time to wait, it waits from the mark until the plan's run has reached its limit of returns.
    let said = engine.says(&["wait", "--since", start]);
    let (lines, mark) = split(&said);
    // The item's call, the home above it, which waits for an item that is not going on while the owner is asked, and the
    // root above the home, which waits in turn.
    let mut said_now = lines.lines();
    let call = said_now.next().unwrap_or_default();
    assert!(
        call.starts_with("Item #3 \"Greet the user\", work W3: waits for the owner at plan for ")
            && call.ends_with(": The cell's run had 2 returns sent back, its limit."),
        "{said}"
    );
    let above: Vec<&str> = said_now.collect();
    assert_eq!(above.len(), 2, "{said}");
    let home = "Item #2 \"Home\", work W2: waits at V1 for #3, which is not going on (#3 waiting for the owner), for ";
    let root = "Item #1 \"Home\", work W1: waits at V1 for #2, which is not going on (#2 waiting in turn for items none \
                of which is going on), for ";
    for expected in [home, root] {
        assert_eq!(
            above.iter().filter(|line| line.starts_with(expected)).count(),
            1,
            "{expected}: {said}"
        );
    }
    let said = engine.says(&["wait", "--since", mark, "--for", "0"]);
    assert_eq!(split(&said).0, "Nothing new since the mark.", "{said}");
    engine.says(&["let-go", "3", "--halt", "2"]);
    let said = engine.says(&["wait", "--since", mark]);
    let (lines, _) = split(&said);
    assert!(
        lines
            .lines()
            .any(|line| line.starts_with("Item #3 \"Greet the user\", work W3: merged, ") && line.ends_with(" ago.")),
        "{said}"
    );
}

#[test]
fn wait_refuses_a_mark_that_is_none_and_one_later_than_the_engines_clock() {
    let place = Place::new(SCRIPT);
    let engine = Engine::start(&place);
    assert_eq!(
        engine.refuses(&["wait", "--since", "soon"]),
        "\"soon\" is not a mark: a mark is the letter m, then one number or three numbers joined by dots, then any \
         keys of eight hex digits each after a dash, such as m1800000000000-0f3a29c1.\n"
    );
    assert!(
        engine
            .refuses(&["wait", "--since", "1800000000000.1800000300000.0"])
            .contains("is not a mark"),
        "a mark of the form before the letter m is read"
    );
    let later = "m99999999999999";
    let refused = engine.refuses(&["wait", "--since", later, "--for", "0"]);
    assert!(
        refused.starts_with("The mark is later than the engine's clock"),
        "{refused}"
    );
}

// The command reaches the engine's list of the questions left to the owner.
#[test]
fn reserved_says_that_no_question_waits_for_the_owner_and_refuses_a_place_that_is_none() {
    let place = Place::new(SCRIPT);
    let engine = Engine::start(&place);
    assert_eq!(
        engine.says(&["reserved"]),
        "No question left to the owner waits for an answer.\n"
    );
    assert!(
        engine
            .refuses(&["reserved", "--after", "soon"])
            .contains("is no place among the questions left to the owner")
    );
}
