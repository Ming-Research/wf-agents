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

/// The first line of an answer that gives what stands whole.
const WHOLE: &str = "Everything that stands to be handled, most pressing first:";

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
    // With no mark, what stands: the session architect paused the item with no reason, and the work's state follows it.
    let said = engine.says(&["wait"]);
    let (lines, _) = split(&said);
    let mut stands = lines.lines();
    assert_eq!(stands.next(), Some(WHOLE), "{said}");
    let stands: Vec<&str> = stands.collect();
    assert!(
        stands.iter().any(|line| line
            .starts_with("Item #3 \"Greet the user\", work W3: the session architect paused it ")
            && line.contains(" ago and said no reason; now not started, paused at plan.")),
        "{said}"
    );
    assert!(
        !stands.iter().any(|line| line.contains("stand at a root")),
        "no item stands at a root: {said}"
    );
    engine.says(&["resume", "3"]);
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
fn show_finds_the_marked_wait_under_an_ordinary_pause_and_the_cli_withdraws_it() {
    let place = Place::new(SCRIPT);
    let engine = Engine::start(&place);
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
    engine.says(&["pause", "3", "--why", "Choose the wording.", "--waits-on-owner"]);
    engine.says(&["pause", "3", "--why", "Keep it paused until the draft is ready."]);
    let shown = engine.says(&["show", "3"]);
    let reference = shown
        .split_whitespace()
        .find_map(|word| {
            word.strip_prefix('(')?
                .strip_suffix("):")
                .filter(|value| value.starts_with("#3/decide/"))
        })
        .expect("show gives the current wait reference");
    assert!(
        engine
            .says(&["withdraw-owner-wait", "3", reference])
            .contains("Work W3 stays paused.")
    );
    let after = engine.says(&["show", "3"]);
    assert!(after.contains("Keep it paused until the draft is ready."), "{after}");
    assert!(after.contains("withdrew the owner wait"), "{after}");
    assert!(!engine.says(&["wait", "--for", "0"]).contains("Choose the wording."));
    let refusal = engine.refuses(&["resume", "3"]);
    assert!(
        refusal
            .to_ascii_lowercase()
            .contains("owner or the overseer can release this pause"),
        "{refusal:?}"
    );
    assert!(
        engine
            .says(&["show", "3"])
            .contains("Keep it paused until the draft is ready.")
    );
}

// A pause that waits for an item says why and for what; its work is none of the items to let on while the item has not
// ended; when the item has merged, `wait` says so, the work stays paused until the owner lets it on, and letting it on
// takes the line away.
#[test]
fn a_pause_that_waits_for_an_item_is_said_with_its_reason_and_wait_says_that_the_item_has_merged() {
    let place = Place::new(SCRIPT);
    let engine = Engine::start(&place);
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
    engine.add(&[
        "add",
        "--title",
        "Say goodbye",
        "--flow",
        "trial",
        "--project",
        "script",
        "--write",
        "request=Bye.",
        "--why",
        "After the greeting.",
        "--waits-for",
        "3",
    ]);
    let shown = engine.says(&["show", "5"]);
    assert!(
        shown.contains(
            "\nNow: not started, paused at plan until #3 merges or is cancelled: After the greeting.\nPaused: by the session architect.\n"
        ),
        "{shown}"
    );
    let candidates = engine.says(&["candidates"]);
    assert!(
        candidates.contains("1 item could be let on now")
            && candidates.contains("wf-agents resume 3")
            && !candidates.contains("wf-agents resume 5")
            && candidates.contains("1 paused item is not among them: its pause waits for items"),
        "{candidates}"
    );
    assert!(
        engine
            .refuses(&["pause", "3", "--waits-for", "3"])
            .contains("A pause cannot wait for item #3 of its own work"),
    );
    assert!(
        engine
            .refuses(&["pause", "5", "--waits-for", "9"])
            .contains("There is no item #9")
    );

    engine.says(&["resume", "3"]);
    engine.until(&["show", "3"], |line| line.starts_with("  limit: "));
    engine.says(&["let-go", "3", "--halt", "2"]);
    let line = engine.until(&["wait", "--for", "0"], |line| {
        line.starts_with("Item #5 ") && line.contains("its pause waited for")
    });
    assert!(
        line.starts_with(
            "Item #5 \"Say goodbye\", work W5: its pause waited for #3, which has merged or been cancelled, "
        ) && line.ends_with(
            ": it is paused still, and only `wf-agents resume 5` lets it on; its reason: After the greeting."
        ),
        "{line}"
    );
    let shown = engine.says(&["show", "5"]);
    assert!(
        shown.contains(
            "paused at plan, and what it waited for is over: #3 merged or was cancelled: After the greeting.\nPaused: by the session architect.\n"
        ),
        "{shown}"
    );
    let candidates = engine.says(&["candidates"]);
    assert!(
        candidates.contains("wf-agents resume 5") && !candidates.contains("paused item"),
        "{candidates}"
    );

    engine.says(&["resume", "5"]);
    let said = engine.says(&["wait", "--for", "0"]);
    assert!(!said.contains("its pause waited for"), "{said}");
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
