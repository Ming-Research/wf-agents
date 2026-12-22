//! Changing items after they were added, several at once and all or none, each change saying why: an item's title,
//! level, tags and what it depends on until its work ends, each kept as the item's own record, after which the work's
//! dependencies block says what it now waits for; its cancel, which takes away no dependency on it, so that what
//! depends on it waits for it no more; and the reopening of a cancelled item, which makes its place again where it
//! runs, and which what depends on it waits for again. A change that would close a circle of dependencies, that its
//! work has gone too far for, or that would leave a work that merges as its last run finishes depending on an item that
//! has not ended, is refused and changes nothing, nor do the changes asked with it.

use driver::attention::Heed;
use driver::changes::Refused;
use driver::{Asked, MERGED, NotMade, Unchangeable, WAITING};
use store::{Change, ItemChange, Storage};

use super::*;

/// The changes kept of the item, as the driver holds it.
fn changes(h: &H, work: WorkNumber) -> Vec<Change> {
    h.d().work(work).expect("the work is there").item.changes().to_vec()
}

/// Why changes asked together, for a reason, are refused; the driver and the store are left as they were.
fn refused(h: &mut H, asked: Vec<(ItemNumber, Asked)>) -> Failed {
    h.refused(|driver, now| {
        driver
            .change(now, Some("why not"), &work::Actor::Owner, asked)
            .map(drop)
    })
}

/// The refusal of one change asked alone.
fn not_made(item: ItemNumber, why: Refused) -> Failed {
    Failed::NotChanged {
        asked: 1,
        refused: vec![NotMade { at: 0, item, why }],
    }
}

fn unchangeable(item: ItemNumber, why: Unchangeable) -> Failed {
    not_made(item, Refused::Unchangeable(why))
}

fn item(change: ItemChange) -> Asked {
    Asked::Item(change)
}

#[test]
fn an_item_not_begun_comes_to_wait_for_an_item_and_goes_on_once_that_one_no_longer_holds_it() {
    let mut h = H::new();
    let (a, _) = h.add(new_item("a", &[], "plain"));
    let (b, wb) = h.add(new_item("b", &[], "short"));
    h.let_on(wb);
    // c, added to wait for b, comes to wait for a as well.
    let (c, wc) = h.add(new_item("c", &[b], "short"));
    assert_eq!(h.change(c, ItemChange::DependsOn(a)), (true, vec![]));
    assert_eq!(h.dependencies(wc).as_deref(), Some(WAITING));
    assert_eq!(h.d().work(wc).unwrap().item.depends_on, [a, b]);
    h.let_on(wc);
    assert_eq!(h.decision(wc), waits_for_dependencies("draft"));
    // Taken away again, c waits only for b; and once b merges it begins.
    let (changed, todos) = h.change(c, ItemChange::NoLongerDependsOn(a));
    assert!(changed);
    assert_eq!(todos, vec![]);
    assert_eq!(h.d().work(wc).unwrap().item.depends_on, [b]);
    let todos = h.through(wb);
    assert_eq!(rounds(&todos), [(wc, "draft".to_string(), 1)]);
    let made: Vec<ItemChange> = changes(&h, wc).into_iter().map(|c| c.what).collect();
    assert_eq!(made, [ItemChange::DependsOn(a), ItemChange::NoLongerDependsOn(a)]);
    // Each change keeps the reason it was made for.
    assert!(
        (changes(&h, wc).iter()).all(|c| c.why.as_deref() == Some("the planner says why")),
        "a change was kept without its reason"
    );
}

#[test]
fn a_dependency_taken_away_lets_a_waiting_work_begin_in_that_very_call() {
    let mut h = H::new();
    let (a, _) = h.add(new_item("a", &[], "plain"));
    let (b, wb) = h.add(new_item("b", &[a], "short"));
    h.let_on(wb);
    assert_eq!(h.decision(wb), waits_for_dependencies("draft"));
    let (changed, todos) = h.change(b, ItemChange::NoLongerDependsOn(a));
    assert!(changed);
    assert_eq!(rounds(&todos), [(wb, "draft".to_string(), 1)]);
    assert_eq!(h.dependencies(wb).as_deref(), Some(MERGED));
}

#[test]
fn an_item_may_come_to_depend_on_one_added_after_it_but_never_in_a_circle() {
    let mut h = H::new();
    let (a, wa) = h.add(new_item("a", &[], "short"));
    let (b, _) = h.add(new_item("b", &[a], "short"));
    let (c, wc) = h.add(new_item("c", &[b], "short"));
    let (d, _) = h.add(new_item("d", &[], "short"));
    assert!(h.change(a, ItemChange::DependsOn(d)).0);
    let circle =
        |h: &mut H, item: ItemNumber, on: ItemNumber| refused(h, vec![(item, Asked::Item(ItemChange::DependsOn(on)))]);
    assert_eq!(
        circle(&mut h, a, c),
        unchangeable(a, Unchangeable::Circle(vec![c, b, a]))
    );
    assert_eq!(
        circle(&mut h, d, c),
        unchangeable(d, Unchangeable::Circle(vec![c, b, a, d]))
    );
    assert_eq!(circle(&mut h, c, c), unchangeable(c, Unchangeable::Circle(vec![c])));
    assert_eq!(
        circle(&mut h, c, ItemNumber(99)),
        not_made(c, Refused::NoSuchItem(ItemNumber(99)))
    );
    // What is changed is what the driver holds when it opens again.
    h.reopen();
    assert_eq!(h.d().work(wc).unwrap().item.depends_on, [b]);
    let first = h.d().work(wa).expect("a is there").item.clone();
    assert_eq!((first.number, first.depends_on.clone()), (a, vec![d]));
    assert_eq!(
        first.first.depends_on,
        Vec::<ItemNumber>::new(),
        "it was added depending on nothing"
    );
}

#[test]
fn a_started_work_takes_a_dependency_gives_it_up_and_takes_another_title_level_and_tags() {
    let mut h = H::new();
    let (a, wa) = h.add(new_item("a", &[], "short"));
    let (b, wb) = h.add(new_item("b", &[], "short"));
    h.let_on(wa);
    h.round(wa);
    // The item it comes to depend on comes into the running scope with it, and begins.
    let (made, todos) = h.change(a, ItemChange::DependsOn(b));
    assert!(made);
    assert_eq!(rounds(&todos), [(wb, "draft".to_string(), 1)]);
    assert_eq!(h.dependencies(wa).as_deref(), Some(WAITING));
    assert_eq!(h.change(a, ItemChange::NoLongerDependsOn(b)), (true, vec![]));
    assert_eq!(h.dependencies(wa).as_deref(), Some(MERGED));
    assert_eq!(
        h.change(a, ItemChange::Title("what is left of a".into())),
        (true, vec![])
    );
    assert_eq!(
        h.change(a, ItemChange::Title("what is left of a".into())),
        (false, vec![])
    );
    assert_eq!(h.change(a, ItemChange::Level("3".into())), (true, vec![]));
    assert_eq!(h.change(a, ItemChange::Tagged("parser".into())), (true, vec![]));
    assert_eq!(h.change(a, ItemChange::Tagged("parser".into())), (false, vec![]));
    let kept = h.d().work(wa).unwrap().item.clone();
    assert_eq!(
        (kept.title.as_str(), kept.level.as_deref(), kept.tags.as_slice()),
        ("what is left of a", Some("3"), ["parser".to_string()].as_slice())
    );
    assert_eq!(kept.first.title, "a");
    assert_eq!(kept.changes().len(), 5, "a change that changed nothing was kept");
    // A circle is refused for a started work as for any.
    let (c, _) = h.add(new_item("c", &[a], "short"));
    assert_eq!(
        refused(&mut h, vec![(a, item(ItemChange::DependsOn(c)))]),
        unchangeable(a, Unchangeable::Circle(vec![c, a]))
    );
}

#[test]
fn a_work_whose_merge_is_under_way_takes_no_dependency_on_an_item_that_has_not_ended() {
    let mut h = H::new();
    let (a, wa) = h.add(new_item("a", &[], "short"));
    let (b, _) = h.add(new_item("b", &[], "short"));
    let (c, wc) = h.add(new_item("c", &[], "short"));
    h.let_on(wa);
    h.hands_in(wa, &[("plan", None)]);
    assert_eq!(h.round(wa).1, "merge");
    assert_eq!(
        refused(&mut h, vec![(a, item(ItemChange::DependsOn(b)))]),
        unchangeable(a, Unchangeable::Merging(b))
    );
    // An item that has ended holds nothing, and giving a dependency up is always let through.
    let (_, todos) = h.changes(vec![(c, Asked::Cancel)]).expect("c is cancelled");
    h.released(todos);
    assert_eq!(h.decision(wc), Decision::Ended(End::Cancelled));
    assert_eq!(h.change(a, ItemChange::DependsOn(c)), (true, vec![]));
    assert_eq!(h.change(a, ItemChange::NoLongerDependsOn(c)), (true, vec![]));
}

#[test]
fn a_cancel_asked_while_the_merge_round_is_under_way_is_refused_and_the_merge_then_counts() {
    let mut h = H::new();
    let (a, wa) = h.add(new_item("a", &[], "short"));
    h.let_on(wa);
    h.hands_in(wa, &[("plan", None)]);
    assert_eq!(h.round(wa).1, "merge");
    let before = h.d().pending();
    assert_eq!(
        refused(&mut h, vec![(a, Asked::Cancel)]),
        unchangeable(a, Unchangeable::MergeUnderWay)
    );
    // Nothing was kept of the cancel, and the round under way was not told to stop.
    let kept = h.d().work(wa).unwrap();
    assert!(kept.work.records.cancelled().is_none());
    assert_eq!(h.d().pending(), before);
    // The merge lands: the work has merged, and a cancel after it says so.
    h.through(wa);
    assert_eq!(h.decision(wa), Decision::Ended(End::Merged));
    assert_eq!(
        refused(&mut h, vec![(a, Asked::Cancel)]),
        unchangeable(a, Unchangeable::Ended(End::Merged))
    );
}

#[test]
fn a_cancel_asked_once_the_merge_round_has_failed_is_taken() {
    let mut h = H::new();
    let (a, wa) = h.add(new_item("a", &[], "short"));
    h.let_on(wa);
    h.hands_in(wa, &[("plan", None)]);
    let (run, cell, ..) = h.round(wa);
    assert_eq!(cell, "merge");
    let spent = h.spent();
    h.on(
        wa,
        Event::Failed {
            run,
            why: "the head of main moved".to_string(),
            failure: decide::run::Failure::Other,
            resets: None,
            hindrance: None,
            outside: Vec::new(),
            spent,
            stopped_after_ms: None,
        },
    );
    // The run of the merge is open and at rest, the work paused: nothing of the merge is under way.
    let (changed, todos) = h.changes(vec![(a, Asked::Cancel)]).expect("the cancel is taken");
    assert_eq!(changed, [true]);
    h.released(todos);
    assert_eq!(h.decision(wa), Decision::Ended(End::Cancelled));
}

/// The merge round of the work fails, having sent a request to merge the work's pull request which has the answers
/// given: the work's run of the merge is open and at rest, nothing of it under way.
fn merge_round_failed_after_sending(h: &mut H, work: WorkNumber, answered: Option<bool>) {
    let (run, cell, ..) = h.round(work);
    assert_eq!(cell, "merge");
    h.on(
        work,
        Event::MergeSent {
            pull: 7,
            checked: "c0ffee".to_string(),
        },
    );
    if let Some(landed) = answered {
        h.on(
            work,
            Event::MergeSettled {
                pull: 7,
                checked: "c0ffee".to_string(),
                landed,
            },
        );
    }
    let spent = h.spent();
    h.on(
        work,
        Event::Failed {
            run,
            why: "GitHub did not answer".to_string(),
            failure: decide::run::Failure::Passing,
            resets: None,
            hindrance: None,
            outside: Vec::new(),
            spent,
            stopped_after_ms: None,
        },
    );
}

/// The merge round of the work fails before it sent any request: the work's run of the merge is open and at rest.
fn merge_round_failed_before_sending(h: &mut H, work: WorkNumber) {
    let (run, cell, ..) = h.round(work);
    assert_eq!(cell, "merge");
    let spent = h.spent();
    h.on(
        work,
        Event::Failed {
            run,
            why: "the head of main moved".to_string(),
            failure: decide::run::Failure::Other,
            resets: None,
            hindrance: None,
            outside: Vec::new(),
            spent,
            stopped_after_ms: None,
        },
    );
}

// The merge request was sent and the round that sent it failed before it heard: no round is under way, and the merge may
// be on main, so a cancel is refused, and kept nowhere; once the request is answered as not landed, the cancel is taken.
// Fails where a cancel is taken while the request has no answer, which records the work as cancelled with the merge on
// main.
#[test]
fn a_cancel_asked_while_the_merge_request_has_no_answer_is_refused_and_taken_once_it_is_answered_as_not_landed() {
    let mut h = H::new();
    let (a, wa) = h.add(new_item("a", &[], "short"));
    h.let_on(wa);
    h.hands_in(wa, &[("plan", None)]);
    merge_round_failed_after_sending(&mut h, wa, None);
    assert_eq!(
        refused(&mut h, vec![(a, Asked::Cancel)]),
        unchangeable(a, Unchangeable::MergeInDoubt)
    );
    assert!(h.d().work(wa).unwrap().work.records.cancelled().is_none());
    h.on(wa, Event::MergesNotLanded { pull: 7 });
    let (changed, todos) = h.changes(vec![(a, Asked::Cancel)]).expect("the cancel is taken");
    assert_eq!(changed, [true]);
    h.released(todos);
    assert_eq!(h.decision(wa), Decision::Ended(End::Cancelled));
}

// A request with no answer stays in doubt where a later request of the pull request was answered as not landed, as one
// GitHub refused is: the first may still land, and a cancel is refused until it is answered too. Fails where the later
// answer ends the doubt, which records the work as cancelled with the merge on main.
#[test]
fn a_cancel_is_refused_while_an_earlier_merge_request_has_no_answer_whatever_a_later_one_was_answered() {
    let mut h = H::new();
    let (a, wa) = h.add(new_item("a", &[], "short"));
    h.let_on(wa);
    h.hands_in(wa, &[("plan", None)]);
    merge_round_failed_after_sending(&mut h, wa, None);
    // A second request, which GitHub refused: answered as not landed.
    h.on(
        wa,
        Event::MergeSent {
            pull: 7,
            checked: "c0ffee".to_string(),
        },
    );
    h.on(
        wa,
        Event::MergeSettled {
            pull: 7,
            checked: "c0ffee".to_string(),
            landed: false,
        },
    );
    assert_eq!(
        refused(&mut h, vec![(a, Asked::Cancel)]),
        unchangeable(a, Unchangeable::MergeInDoubt)
    );
    assert!(h.d().work(wa).unwrap().work.records.cancelled().is_none());
    // GitHub says no request of the pull request landed or can: the doubt ends.
    h.on(wa, Event::MergesNotLanded { pull: 7 });
    let (changed, todos) = h.changes(vec![(a, Asked::Cancel)]).expect("the cancel is taken");
    assert_eq!(changed, [true]);
    h.released(todos);
    assert_eq!(h.decision(wa), Decision::Ended(End::Cancelled));
}

// The request landed and the round failed after it, in the deletion of the branch or the read of main: the work has
// ended as merged, whatever became of its round. A cancel is refused, and so is the owner's word that it merged outside
// the engine, which would end it as something it is not: both as a work that has merged. Fails where the work stays
// open with its run of the merge, or where either is taken.
#[test]
fn a_cancel_and_a_merge_outside_the_engine_are_refused_once_the_merge_request_landed_and_the_round_failed_after() {
    let mut h = H::new();
    let (a, wa) = h.add(new_item("a", &[], "short"));
    h.let_on(wa);
    h.hands_in(wa, &[("plan", None)]);
    merge_round_failed_after_sending(&mut h, wa, Some(true));
    assert_eq!(h.decision(wa), Decision::Ended(End::Merged));
    assert_eq!(
        refused(&mut h, vec![(a, Asked::Cancel)]),
        unchangeable(a, Unchangeable::Ended(End::Merged))
    );
    assert_eq!(
        refused(&mut h, vec![(a, Asked::MergedOutside(9))]),
        unchangeable(a, Unchangeable::Ended(End::Merged))
    );
    assert!(h.d().work(wa).unwrap().work.records.cancelled().is_none());
}

// The request landed and the round failed after it in a way that pauses the work, as work 683's did: the work has ended as
// merged all the same, holding the pause the failure gave, and the planner has it as one that ended, not as one that
// is paused or that waits for a person. Fails where the pause keeps the work from ending or from being read so.
#[test]
fn a_work_whose_merge_landed_and_whose_round_failed_for_good_after_it_is_read_as_ended_and_not_as_waiting() {
    let mut h = H::new();
    let (_, wa) = h.add(new_item("a", &[], "short"));
    h.let_on(wa);
    h.hands_in(wa, &[("plan", None)]);
    let (run, cell, ..) = h.round(wa);
    assert_eq!(cell, "merge");
    for event in [
        Event::MergeSent {
            pull: 7,
            checked: "c0ffee".to_string(),
        },
        Event::MergeSettled {
            pull: 7,
            checked: "c0ffee".to_string(),
            landed: true,
        },
    ] {
        h.on(wa, event);
    }
    let spent = h.spent();
    h.on(
        wa,
        Event::Failed {
            run,
            why: "HTTP 422: This issue was closed by another request.".to_string(),
            failure: decide::run::Failure::Other,
            resets: None,
            hindrance: None,
            outside: Vec::new(),
            spent,
            stopped_after_ms: None,
        },
    );
    assert_eq!(h.decision(wa), Decision::Ended(End::Merged));
    assert!(
        decide::pause(&h.d().work(wa).unwrap().work.records).is_some(),
        "the failure paused the work"
    );
    let heeds: Vec<Heed> = (h.d().attention().expect("the driver answers").into_iter())
        .map(|line| line.heed)
        .collect();
    assert!(heeds.contains(&Heed::Ended {
        work: wa,
        end: End::Merged
    }));
    let of_work = |heed: &Heed| match heed {
        Heed::ForAPerson { work } | Heed::Stalled { work } | Heed::ItemsNotGoingOn { work, .. } => *work == wa,
        _ => false,
    };
    assert!(!heeds.iter().any(of_work), "{heeds:?}");
}

// A merge round that failed before it sent any request leaves nothing on main: the work, paused or waiting to try again,
// takes the cancel as any work does. Fails where a cancel is refused for the run of the merge being open alone.
#[test]
fn a_cancel_asked_after_a_merge_round_failed_before_it_sent_any_request_is_taken() {
    let mut h = H::new();
    let (a, wa) = h.add(new_item("a", &[], "short"));
    h.let_on(wa);
    h.hands_in(wa, &[("plan", None)]);
    merge_round_failed_before_sending(&mut h, wa);
    assert!(
        h.d().work(wa).unwrap().work.records.merge_sent.is_empty(),
        "no request was sent"
    );
    let (changed, todos) = h.changes(vec![(a, Asked::Cancel)]).expect("the cancel is taken");
    assert_eq!(changed, [true]);
    h.released(todos);
    assert_eq!(h.decision(wa), Decision::Ended(End::Cancelled));
}

// A request answered as not landed is no doubt: the work, its merge failed, takes the cancel as any work does.
#[test]
fn a_cancel_asked_once_the_merge_request_was_answered_as_not_landed_is_taken() {
    let mut h = H::new();
    let (a, wa) = h.add(new_item("a", &[], "short"));
    h.let_on(wa);
    h.hands_in(wa, &[("plan", None)]);
    merge_round_failed_after_sending(&mut h, wa, Some(false));
    let (changed, todos) = h.changes(vec![(a, Asked::Cancel)]).expect("the cancel is taken");
    assert_eq!(changed, [true]);
    h.released(todos);
    assert_eq!(h.decision(wa), Decision::Ended(End::Cancelled));
}

// A work whose merge failed and waits for the owner, or for a retry, is ended as merged outside the engine when the
// owner says so, whether or not a request was sent and has no answer. Fails where the run of the merge being open
// refuses it.
#[test]
fn a_work_whose_merge_round_failed_is_ended_as_merged_outside_the_engine() {
    for sent in [false, true] {
        let mut h = H::new();
        let (a, wa) = h.add(new_item("a", &[], "short"));
        h.let_on(wa);
        h.hands_in(wa, &[("plan", None)]);
        if sent {
            merge_round_failed_after_sending(&mut h, wa, None);
        } else {
            merge_round_failed_before_sending(&mut h, wa);
        }
        let (changed, todos) = h
            .changes(vec![(a, Asked::MergedOutside(9))])
            .expect("it is ended as merged outside");
        assert_eq!(changed, [true]);
        h.released(todos);
        assert_eq!(
            h.decision(wa),
            Decision::Ended(End::MergedOutside),
            "request sent: {sent}"
        );
    }
}

// The record of a merge request that has no answer outlives the process: the work opened again from the store still
// has the request in doubt, and a cancel is refused, with the doubt, or with the merge under way where the retry of the
// failed round was given at once. What the store keeps of each answer is read back by `store::round_trip`; what this
// shows is that the driver judges from the work as the store gives it. Reference: the item's own words, "from the merge
// request being sent to a certain answer, the engine knows it". Fails where the request is not read back.
#[test]
fn a_merge_request_with_no_answer_still_refuses_a_cancel_once_the_engine_has_restarted() {
    let mut h = H::new();
    let (a, wa) = h.add(new_item("a", &[], "short"));
    h.let_on(wa);
    h.hands_in(wa, &[("plan", None)]);
    merge_round_failed_after_sending(&mut h, wa, None);
    h.restart();
    let kept = &h.d().work(wa).expect("the work").work;
    assert!(kept.merge_may_have_landed(), "the request is read back with no answer");
    let got = refused(&mut h, vec![(a, Asked::Cancel)]);
    let doubt = unchangeable(a, Unchangeable::MergeInDoubt);
    let under_way = unchangeable(a, Unchangeable::MergeUnderWay);
    assert!(got == doubt || got == under_way, "refused with {got:?}");
    assert!(h.d().work(wa).unwrap().work.records.cancelled().is_none());
}

// A work whose merge request has no answer is held in doubt by the request, not by where the walk happens to stand: the
// owner writes the request again, which the first cell reads, while the merge's run waits to be tried again, and a
// cancel is still refused, for the merge may be on main. Reference: decision
// `a-cancel-meeting-a-merge-under-way-is-refused`, "or the merge request the engine sent has no answer".
#[test]
fn a_cancel_is_still_refused_where_the_owner_wrote_the_request_again_while_the_merge_request_has_no_answer() {
    let mut h = H::new();
    let (a, wa) = h.add(new_item("a", &[], "short"));
    h.let_on(wa);
    h.hands_in(wa, &[("plan", None)]);
    merge_round_failed_after_sending(&mut h, wa, None);
    h.on(wa, wrote("request", Outsider::Person, None));
    let got = refused(&mut h, vec![(a, Asked::Cancel)]);
    assert_eq!(
        got,
        unchangeable(a, Unchangeable::MergeInDoubt),
        "the work stands at {:?}",
        h.decision(wa)
    );
    assert!(h.d().work(wa).unwrap().work.records.cancelled().is_none());
}

/// As `plain`, where a new version of the request stops the merge's round under way, as a new list of a lot does.
fn stopping() -> flow::compile::Compiled {
    let flow = r#"
        name = "stopping"
        order = ["write", "merge"]
        [limits]
        runs = 2
        returns = 2
        calls = 3
        leaves = 3
    "#;
    let parts = [
        ("lines/main.toml", ""),
        ("blocks/request.toml", "from = \"main\"\nstops_acts = true\n"),
        ("blocks/text.toml", ""),
        ("blocks/merged.toml", "shown = true\n"),
        START_BLOCK,
        RUNNING_BLOCK,
    ];
    let write = r#"
        title = "Write"
        kind = "agent"
        line = "main"
        task = "Write the text the request asks for."
        watches = ["start", "request"]
        outputs = ["text"]

        [kinds]
        start = "last_and_latest"
        request = "last_and_latest"
    "#;
    let merge = r#"
        title = "Merge"
        kind = "engine"
        act = "merge"
        watches = ["text", "request"]
        outputs = ["merged"]
    "#;
    compiled(flow, &parts, &[("write", write), ("merge", merge)])
}

// The merge round sent its request and was stopped by a new version of what it watches, so that its run is abandoned: the request has no answer and may still land, and a cancel is refused. Reference: decision
// `a-cancel-meeting-a-merge-under-way-is-refused`, "or the merge request the engine sent has no answer". Fails where the
// doubt is held by the open run and not by the request.
#[test]
fn a_cancel_is_refused_while_the_request_of_an_abandoned_merge_run_has_no_answer() {
    let mut h = H::with(vec![stopping()]);
    let (a, wa) = h.add(new_item("a", &[], "stopping"));
    h.let_on(wa);
    h.hands_in(wa, &[("text", None)]);
    let (run, cell, ..) = h.round(wa);
    assert_eq!(cell, "merge");
    h.on(
        wa,
        Event::MergeSent {
            pull: 7,
            checked: "c0ffee".to_string(),
        },
    );
    h.on(wa, wrote("request", Outsider::Outside, None));
    let spent = h.spent();
    h.on(
        wa,
        Event::Returned {
            run,
            came: Came::default(),
            spent,
        },
    );
    let kept = &h.d().work(wa).expect("the work").work;
    assert!(
        kept.records.abandoned.iter().any(|a| a.run == run),
        "the run of the merge was abandoned: {:?}",
        h.decision(wa)
    );
    assert_eq!(
        refused(&mut h, vec![(a, Asked::Cancel)]),
        unchangeable(a, Unchangeable::MergeInDoubt)
    );
    // The request answered as not landed, as the check answers one main moved past, the doubt is gone with no run of
    // the merge ever open again.
    h.on(
        wa,
        Event::MergeSettled {
            pull: 7,
            checked: "c0ffee".to_string(),
            landed: false,
        },
    );
    let (changed, _) = h.changes(vec![(a, Asked::Cancel)]).expect("the cancel is taken");
    assert_eq!(changed, [true]);
}

#[test]
fn a_cancel_asked_before_the_merge_has_a_round_is_taken_as_ever() {
    let mut h = H::new();
    let (a, wa) = h.add(new_item("a", &[], "short"));
    h.let_on(wa);
    assert_eq!(h.round(wa).1, "draft");
    let (changed, _) = h.changes(vec![(a, Asked::Cancel)]).expect("the cancel is taken");
    assert_eq!(changed, [true]);
    // The round of the first cell is stopped, and the work has ended once it has come back.
    let stopped = h.stops(wa);
    h.released(stopped);
    assert_eq!(h.decision(wa), Decision::Ended(End::Cancelled));
}

#[test]
fn an_item_whose_work_ended_takes_no_change_until_it_is_reopened() {
    let mut h = H::new();
    let (a, wa) = h.add(new_item("a", &[], "plain"));
    let (b, wb) = h.add(new_item("b", &[], "plain"));
    h.let_on(wa);
    h.through(wa);
    let (changed, todos) = (h.changes(vec![(b, Asked::Cancel)])).expect("b is cancelled");
    assert_eq!(changed, [true]);
    h.released(todos);
    let kept = h.d().work(wb).unwrap();
    assert_eq!(
        kept.work.why_cancelled.values().collect::<Vec<_>>(),
        ["the planner says why"]
    );
    for (item, end) in [(a, End::Merged), (b, End::Cancelled)] {
        for change in [ItemChange::Title("other".into()), ItemChange::Level("1".into())] {
            assert_eq!(
                refused(&mut h, vec![(item, Asked::Item(change))]),
                unchangeable(item, Unchangeable::Ended(end))
            );
        }
        assert_eq!(
            refused(&mut h, vec![(item, Asked::Cancel)]),
            unchangeable(item, Unchangeable::Ended(end))
        );
    }
    assert_eq!(
        refused(&mut h, vec![(a, Asked::Reopen)]),
        unchangeable(a, Unchangeable::NotCancelled)
    );
    assert_eq!(
        refused(&mut h, vec![(ItemNumber(7), item(ItemChange::Title("x".into())))]),
        not_made(ItemNumber(7), Refused::NoSuchItem(ItemNumber(7)))
    );
    // Reopened, and retitled in the same breath.
    let asked = vec![(b, Asked::Reopen), (b, item(ItemChange::Title("b, again".into())))];
    assert_eq!(h.changes(asked).map(|(changed, _)| changed), Ok(vec![true, true]));
    assert_eq!(h.d().work(wb).unwrap().item.title, "b, again");
}

#[test]
fn an_item_merged_outside_the_engine_ends_as_that_and_those_that_depend_on_it_wait_for_it_no_more() {
    let mut h = H::new();
    let (a, wa) = h.add(new_item("a", &[], "short"));
    // On hold, it begins nothing though the item that depends on it runs.
    assert!(h.change(a, ItemChange::Hold(Some("Merged elsewhere.".to_string()))).0);
    let (_, wb) = h.add(new_item("b", &[a], "short"));
    h.let_on(wb);
    assert_eq!(h.decision(wb), waits_for_dependencies("draft"));
    let (changed, todos) = h.changes(vec![(a, Asked::MergedOutside(559))]).expect("a is ended");
    assert_eq!(changed, [true]);
    // b, which waits for a, begins in the same call, as it does for a merge or a cancel.
    let todos = h.released(todos);
    assert_eq!(rounds(&todos), [(wb, "draft".to_string(), 1)]);
    assert_eq!(h.decision(wa), Decision::Ended(End::MergedOutside));
    assert_eq!(h.dependencies(wb).as_deref(), Some(MERGED));
    let merges = h
        .d()
        .work(wa)
        .expect("the work is there")
        .work
        .records
        .outside_merges
        .clone();
    assert_eq!(merges.len(), 1);
    assert_eq!(
        (merges[0].pull, merges[0].why.as_deref()),
        (559, Some("the planner says why"))
    );
    // It is no merge of the engine's and no cancel: nothing of it was merged, and nothing took the item away.
    assert!(
        h.d()
            .work(wa)
            .expect("the work is there")
            .work
            .records
            .cancelled()
            .is_none()
    );
}

#[test]
fn an_item_merged_outside_the_engine_takes_no_other_change_no_cancel_and_no_reopen() {
    let mut h = H::new();
    let (a, _) = h.add(new_item("a", &[], "short"));
    let (_, todos) = h.changes(vec![(a, Asked::MergedOutside(559))]).expect("a is ended");
    h.released(todos);
    let ended = Unchangeable::Ended(End::MergedOutside);
    for asked in [
        item(ItemChange::Title("other".into())),
        Asked::Cancel,
        Asked::MergedOutside(560),
    ] {
        assert_eq!(refused(&mut h, vec![(a, asked)]), unchangeable(a, ended.clone()));
    }
    // Only a cancelled item is reopened, and a merge is never undone.
    assert_eq!(
        refused(&mut h, vec![(a, Asked::Reopen)]),
        unchangeable(a, Unchangeable::NotCancelled)
    );
}

#[test]
fn a_cancelled_item_and_a_pull_request_that_is_no_pull_request_are_not_merged_outside_the_engine() {
    let mut h = H::new();
    let (a, _) = h.add(new_item("a", &[], "short"));
    let (b, _) = h.add(new_item("b", &[], "short"));
    assert_eq!(
        refused(&mut h, vec![(a, Asked::MergedOutside(0))]),
        not_made(a, Refused::BadPull)
    );
    let (_, todos) = h.changes(vec![(b, Asked::Cancel)]).expect("b is cancelled");
    h.released(todos);
    assert_eq!(
        refused(&mut h, vec![(b, Asked::MergedOutside(559))]),
        unchangeable(b, Unchangeable::Ended(End::Cancelled))
    );
}

#[test]
fn an_item_whose_work_has_begun_is_merged_outside_the_engine_once_what_it_had_under_way_has_ended() {
    let mut h = H::new();
    let (a, wa) = h.add(new_item("a", &[], "plain"));
    h.let_on(wa);
    let (run, ..) = h.round(wa);
    let (_, todos) = h.changes(vec![(a, Asked::MergedOutside(559))]).expect("a is ended");
    assert_eq!(
        todos,
        vec![Todo {
            work: wa,
            effect: Effect::Stop { run }
        }]
    );
    let spent = h.spent();
    let todos = h.on(
        wa,
        Event::Returned {
            run,
            came: Came::default(),
            spent,
        },
    );
    // What the work held is let go as for a cancel: its own pull request, if it has one, is closed.
    assert!(
        (todos.iter()).any(|t| matches!(
            t.effect,
            Effect::Release {
                end: End::MergedOutside
            }
        )),
        "{todos:?}"
    );
    assert_eq!(h.decision(wa), Decision::Ended(End::MergedOutside));
    h.released(todos);
}

#[test]
fn an_item_is_not_reopened_under_an_item_that_was_merged_outside_the_engine() {
    let mut h = H::new();
    let (a, _) = h.add(new_item("a", &[], "short"));
    let (b, wb) = h.add(new_item("b", &[a], "short"));
    let (_, todos) = h.changes(vec![(a, Asked::Cancel)]).expect("a is cancelled");
    h.released(todos);
    let (_, todos) = h.changes(vec![(b, Asked::MergedOutside(559))]).expect("b is ended");
    h.released(todos);
    assert_eq!(h.decision(wb), Decision::Ended(End::MergedOutside));
    assert_eq!(
        refused(&mut h, vec![(a, Asked::Reopen)]),
        unchangeable(a, Unchangeable::MergedDependants(vec![b]))
    );
}

#[test]
fn an_item_is_cancelled_under_the_items_that_depend_on_it_and_they_keep_their_dependency_and_wait_no_more() {
    let mut h = H::new();
    let (a, wa) = h.add(new_item("a", &[], "short"));
    // On hold, it begins nothing though the item that depends on it runs.
    assert!(h.change(a, ItemChange::Hold(Some("Not needed.".to_string()))).0);
    let (b, wb) = h.add(new_item("b", &[a], "short"));
    let (_, wc) = h.add(new_item("c", &[b], "short"));
    h.let_on(wb);
    assert_eq!(h.decision(wb), waits_for_dependencies("draft"));
    // a is cancelled though b, which has not ended, depends on it: b begins in the same call.
    let (changed, todos) = h.changes(vec![(a, Asked::Cancel)]).expect("a is cancelled");
    assert_eq!(changed, [true]);
    let todos = h.released(todos);
    assert_eq!(rounds(&todos), [(wb, "draft".to_string(), 1)]);
    assert_eq!(h.decision(wa), Decision::Ended(End::Cancelled));
    assert_eq!(h.dependencies(wb).as_deref(), Some(MERGED));
    // b keeps its dependency on a; c still waits for b.
    assert_eq!(h.d().work(wb).unwrap().item.depends_on, [a]);
    assert_eq!(h.dependencies(wc).as_deref(), Some(WAITING));
    // An item may come to depend on a cancelled one, as it is added or after: it waits for nothing.
    let (_, wd) = h.add(new_item("d", &[a], "short"));
    assert_eq!(h.dependencies(wd).as_deref(), Some(MERGED));
    let (e, we) = h.add(new_item("e", &[], "short"));
    assert_eq!(h.change(e, ItemChange::DependsOn(a)), (true, vec![]));
    assert_eq!(h.d().work(we).unwrap().item.depends_on, [a]);
    assert_eq!(h.dependencies(we).as_deref(), Some(MERGED));
}

#[test]
fn changes_asked_together_are_made_all_or_none_and_every_refusal_is_said() {
    let mut h = H::new();
    let (a, wa) = h.add(new_item("a", &[], "short"));
    let (b, _) = h.add(new_item("b", &[a], "short"));
    let (c, wc) = h.add(new_item("c", &[], "short"));
    let asked = vec![
        (c, item(ItemChange::Title("c, narrowed".into()))),
        (a, Asked::Cancel),
        (c, item(ItemChange::Tagged("two words".into()))),
        (c, item(ItemChange::DependsOn(b))),
    ];
    assert_eq!(
        refused(&mut h, asked),
        Failed::NotChanged {
            asked: 4,
            refused: vec![NotMade {
                at: 2,
                item: c,
                why: Refused::BadTag("two words".into()),
            }],
        }
    );
    // Neither the title nor the cancel was made.
    assert_eq!(h.d().work(wc).unwrap().item.title, "c");
    assert_eq!(h.dependencies(wc).as_deref(), Some(MERGED));
    assert_ne!(h.decision(wa), Decision::Ended(End::Cancelled));
}

// Changes asked together are kept in one transaction (the document of `Driver::change`). Where the store fails at it,
// none is kept, and the driver stops saying so; opened anew, the changes asked again are made. Where the process stops
// right after it, every change is kept, the driver says so, and opened anew it brings the block of the work that waited
// for the cancelled item to agree. Fails where the driver says otherwise of what was kept than the store holds, or where
// the store keeps the changes in part.
#[test]
fn changes_asked_together_that_a_stop_cuts_short_are_kept_all_or_none_as_the_driver_says() {
    for dies in [false, true] {
        let mut h = H::new();
        let (a, wa) = h.add(new_item("a", &[], "short"));
        let (b, wb) = h.add(new_item("b", &[a], "short"));
        h.let_on(wa);
        assert_eq!(h.dependencies(wb).as_deref(), Some(WAITING));
        let asked = vec![(b, item(ItemChange::Title("b, narrowed".into()))), (a, Asked::Cancel)];
        h.arm(if dies {
            Plan::DieAfter { n: 1 }
        } else {
            Plan::Fail {
                op: Some(Op::Change),
                n: 1,
                on: false,
            }
        });
        let now = h.now();
        // The cancel leaves its round to be stopped, which is not a call of the store, so the change is the driver's
        // only call. A process that stops right after it is not seen by the driver, which has nothing more to ask.
        let kept = match (
            dies,
            h.dm().change(now, Some("why"), &work::Actor::Owner, asked.clone()),
        ) {
            (false, Err(Failed::Stopped { kept, .. })) => kept,
            (true, Ok(_)) => true,
            (_, other) => panic!("the driver did not do as the plan of the store said: {other:?}"),
        };
        assert_eq!(
            h.ops().first(),
            Some(&Op::Change),
            "the store was first asked otherwise"
        );
        assert_eq!(
            kept, dies,
            "the driver says kept: {kept}, the process having stopped: {dies}"
        );
        // What the store holds: the title changed and the cancel, both or neither.
        let held = |h: &H| {
            let titled = (h.reader.items().expect("the items are read").iter())
                .any(|i| i.number == b && !i.changes().is_empty());
            let cancelled = (h.reader.load(wa).expect("the work loads").records.cancelled()).is_some();
            (titled, cancelled)
        };
        assert_eq!(held(&h), (dies, dies), "the process having stopped: {dies}");
        h.restart();
        if !dies {
            h.changes(asked).expect("the changes are made");
        }
        assert_eq!(held(&h), (true, true));
        // The cancelled work has not ended while its round is being stopped, and the work waiting for it goes on once
        // the round has come back.
        assert!(matches!(h.decision(wa), Decision::Busy { .. }), "{:?}", h.decision(wa));
        assert_eq!(h.dependencies(wb).as_deref(), Some(WAITING));
        h.stops(wa);
        assert_eq!(h.decision(wa), Decision::Ended(End::Cancelled));
        assert_eq!(h.dependencies(wb).as_deref(), Some(MERGED));
    }
}

#[test]
fn a_cancelled_item_is_reopened_and_where_it_runs_makes_its_place_again() {
    let mut h = H::new();
    let (a, wa) = h.add(new_item("a", &[], "plain"));
    let starts = |h: &H| {
        let kept = h.d().work(wa).expect("the work is there");
        let block = (kept.flow.blocks.iter()).find(|(_, b)| b.writers.outside.as_deref() == Some(driver::START));
        let block = block.map(|(name, _)| name.clone()).expect("the flow has a start block");
        (kept.work.records.written.iter()).filter(|w| w.block == block).count()
    };
    h.let_on(wa);
    assert_eq!(starts(&h), 1);
    let (run, ..) = h.round(wa);
    let (_, todos) = h.changes(vec![(a, Asked::Cancel)]).expect("a is cancelled");
    assert_eq!(
        todos,
        vec![Todo {
            work: wa,
            effect: Effect::Stop { run }
        }]
    );
    // While what its cancel let go is still being let go, it is not reopened.
    let spent = h.spent();
    let todos = h.on(
        wa,
        Event::Returned {
            run,
            came: Came::default(),
            spent,
        },
    );
    assert!(
        (todos.iter()).any(|t| matches!(t.effect, Effect::Release { .. })),
        "the cancelled work lets go of what it held"
    );
    assert_eq!(
        refused(&mut h, vec![(a, Asked::Reopen)]),
        unchangeable(a, Unchangeable::LettingGo)
    );
    h.released(todos);
    // Reopened with its item in the running scope, as an item added is, the start is written again, and the first cell
    // runs again, in the place made again.
    let (changed, todos) = h.changes(vec![(a, Asked::Reopen)]).expect("a is reopened");
    assert_eq!(changed, vec![true]);
    assert_eq!(rounds(&todos), [(wa, "write".to_string(), 1)]);
    let kept = h.d().work(wa).expect("the work is there");
    assert_eq!(kept.work.records.reopens.len(), 1);
    assert_eq!(
        kept.work.why_reopened.values().collect::<Vec<_>>(),
        ["the planner says why"]
    );
    assert_eq!(starts(&h), 2);
    // Cancelled again, it lets go again.
    let (run, ..) = h.round(wa);
    h.changes(vec![(a, Asked::Cancel)]).expect("a is cancelled again");
    let spent = h.spent();
    let todos = h.on(
        wa,
        Event::Returned {
            run,
            came: Came::default(),
            spent,
        },
    );
    assert!((todos.iter()).any(|t| matches!(t.effect, Effect::Release { .. })));
    h.released(todos);
    assert_eq!(h.d().work(wa).unwrap().work.records.releases.len(), 2);
}

// The cancel of an item withdraws a call its work's run asked for and that has no result: the letting go the cancel
// begins is not done while the call is under way, and the item is not reopened meanwhile, as the call would be asked
// for again though it was withdrawn.
#[test]
fn a_cancelled_item_is_not_reopened_while_a_call_withdrawn_for_its_cancel_has_no_result() {
    let mut h = H::new();
    let (a, wa) = h.add(new_item("a", &[], "plain"));
    h.let_on(wa);
    let todos = h.returns(wa, Came::asks(vec![tool("tool 0")]));
    let calls: Vec<HaltId> = (todos.iter())
        .filter_map(|todo| match &todo.effect {
            Effect::Halt { halt: call, .. } => Some(*call),
            _ => None,
        })
        .collect();
    let [call] = calls[..] else {
        panic!("one call is asked for: {todos:?}")
    };
    let (_, todos) = h.changes(vec![(a, Asked::Cancel)]).expect("a is cancelled");
    assert_eq!(
        todos,
        vec![Todo {
            work: wa,
            effect: Effect::Withdraw { halt: call }
        }]
    );
    assert_eq!(
        refused(&mut h, vec![(a, Asked::Reopen)]),
        unchangeable(a, Unchangeable::LettingGo)
    );
    // The call has its result: the work lets go of what it held, and the item is reopened once that is done.
    let todos = h.answer(wa, call);
    assert!(
        (todos.iter()).any(|t| matches!(t.effect, Effect::Release { .. })),
        "the cancelled work lets go of what it held: {todos:?}"
    );
    assert_eq!(
        refused(&mut h, vec![(a, Asked::Reopen)]),
        unchangeable(a, Unchangeable::LettingGo)
    );
    h.released(todos);
    h.changes(vec![(a, Asked::Reopen)]).expect("a is reopened");
}

#[test]
fn an_item_reopened_is_waited_for_again_by_those_that_depend_on_it_and_have_not_started() {
    let mut h = H::new();
    let (a, wa) = h.add(new_item("a", &[], "short"));
    let (_, wb) = h.add(new_item("b", &[a], "short"));
    let (_, todos) = h.changes(vec![(a, Asked::Cancel)]).expect("a is cancelled");
    h.released(todos);
    assert_eq!(h.dependencies(wb).as_deref(), Some(MERGED));
    // Reopened outside the running scope, a begins nothing; it is waited for again, in the words the block says it
    // with, and b let on waits for it, while a, which opening b brought into the running scope, begins.
    let (changed, todos) = h.changes(vec![(a, Asked::Reopen)]).expect("a is reopened");
    assert_eq!((changed, todos), (vec![true], vec![]));
    let kept = h.d().work(wa).expect("the work is there");
    assert_eq!(
        decide::stop_value(&kept.flow.flow, &kept.work.records).as_deref(),
        Some(driver::OUT)
    );
    assert_eq!(h.dependencies(wb).as_deref(), Some(WAITING));
    let kept = h.d().work(wb).expect("the work is there");
    assert_eq!(
        dependencies_text(kept.flow, kept.work).as_deref(),
        Some("Waits for the items below that are open.\n#3 \"a\": open")
    );
    assert_eq!(rounds(&h.let_on(wb)), [(wa, "draft".to_string(), 1)]);
    assert_eq!(h.decision(wb), waits_for_dependencies("draft"));
    // a merges: b begins.
    let todos = h.through(wa);
    assert_eq!(rounds(&todos), [(wb, "draft".to_string(), 1)]);
}

#[test]
fn an_item_is_reopened_under_a_started_work_which_waits_for_it_where_it_stands() {
    let mut h = H::new();
    let (a, wa) = h.add(new_item("a", &[], "short"));
    let (_, wb) = h.add(new_item("b", &[a], "short"));
    let (_, todos) = h.changes(vec![(a, Asked::Cancel)]).expect("a is cancelled");
    h.released(todos);
    // b begins past a, cancelled, and a is reopened under it: a, in the running scope by b, begins at once, and b
    // waits for a again, once its round has ended.
    let todos = h.let_on(wb);
    assert_eq!(rounds(&todos), [(wb, "draft".to_string(), 1)]);
    let (changed, todos) = h.changes(vec![(a, Asked::Reopen)]).expect("a is reopened");
    assert_eq!(changed, vec![true]);
    assert_eq!(rounds(&todos), [(wa, "draft".to_string(), 1)]);
    assert_eq!(h.dependencies(wb).as_deref(), Some(WAITING));
    let kept = h.d().work(wb).expect("the work is there");
    let came = proper(kept.flow, "draft");
    assert_eq!(h.returns(wb, came), vec![]);
    assert_eq!(h.decision(wb), waits_for_dependencies("merge"));
    // a merges: b goes on at its merge, with nothing before it run again.
    let todos = h.through(wa);
    assert_eq!(rounds(&todos), [(wb, "merge".to_string(), 1)]);
    assert_eq!(h.dependencies(wb).as_deref(), Some(MERGED));
}

#[test]
fn an_item_is_not_reopened_under_a_work_that_merged_or_whose_merge_is_under_way() {
    let mut h = H::new();
    let (a, _) = h.add(new_item("a", &[], "short"));
    let (_, wb) = h.add(new_item("b", &[a], "short"));
    let (_, todos) = h.changes(vec![(a, Asked::Cancel)]).expect("a is cancelled");
    h.released(todos);
    h.let_on(wb);
    let asked = vec![(a, Asked::Reopen)];
    // b's merge under way: it merges as the round ends, and would be merged on an item that has not ended.
    h.hands_in(wb, &[("plan", None)]);
    assert_eq!(h.round(wb).1, "merge");
    assert_eq!(
        refused(&mut h, asked.clone()),
        unchangeable(a, Unchangeable::MergingDependants(vec![b_item(&h, wb)]))
    );
    // Merged, b keeps a cancelled as well.
    h.through(wb);
    assert_eq!(h.decision(wb), Decision::Ended(End::Merged));
    assert_eq!(
        refused(&mut h, asked),
        unchangeable(a, Unchangeable::MergedDependants(vec![b_item(&h, wb)]))
    );
}

/// The number of the work's item.
fn b_item(h: &H, work: WorkNumber) -> ItemNumber {
    h.d().work(work).expect("the work is there").item.number
}

#[test]
fn an_item_is_added_with_tags_and_a_tag_that_is_no_name_is_refused() {
    let mut h = H::new();
    let mut tagged = new_item("a", &[], "short");
    tagged.tags = vec!["page".into(), "engine".into(), "page".into()];
    let (_, wa) = h.add(tagged);
    assert_eq!(h.d().work(wa).unwrap().item.tags, ["engine", "page"]);
    let mut bad = new_item("b", &[], "short");
    bad.tags = vec!["a,b".into()];
    let refused = h.refused(|driver, now| driver.add(now, bad, &work::Actor::Owner).map(drop));
    assert_eq!(refused, Failed::BadTag("a,b".into()));
}

// The root of a project is put on hold as any item is: every item of the project is then on hold with it, its
// architect's work among them, and letting the root go on lets them go on with it. Fails where the root's hold is
// refused, an item under the root does not stand on hold from it, or stays on hold once the root is let go on.
#[test]
fn the_root_of_a_project_is_put_on_hold_as_any_item_and_holds_every_item_of_the_project() {
    let mut h = H::new();
    let (a, _) = h.add(new_item("a", &[], "short"));
    let root = h.d().root_of(PROJECT).expect("the project's root");
    let hold_of = |h: &H, item: ItemNumber| match h.d().standing_of(item) {
        Some(store::standing::ItemStanding::OnHold(hold)) => Some(hold.from),
        _ => None,
    };
    let hold = item(ItemChange::Hold(Some("Not now.".to_string())));
    let (made, _) = h.changes(vec![(root, hold)]).expect("the root's hold is taken");
    assert_eq!(made, [true]);
    assert_eq!((hold_of(&h, root), hold_of(&h, a)), (Some(root), Some(root)));
    let (made, _) = h
        .changes(vec![(root, item(ItemChange::Hold(None)))])
        .expect("the root is let go on");
    assert_eq!(made, [true]);
    assert_eq!((hold_of(&h, root), hold_of(&h, a)), (None, None));
}

// The layer of an item, what it depends on that has not ended, is put in an order the driver is given: the moves that
// make it are made together, each kept as a change of the item with the reason, none where it stands so already, and
// an order that is not the layer's is refused, naming what is wrong, with nothing changed. Fails where an item that stood
// right is moved, a move is made for a layer that stands in its order, or a refused order changes anything.
#[test]
fn a_layer_is_put_in_order_by_the_fewest_moves_and_an_order_that_is_not_its_own_is_refused() {
    let mut h = H::new();
    let ids: Vec<(ItemNumber, WorkNumber)> = ["a", "b", "c", "d"]
        .iter()
        .map(|title| h.add(new_item(title, &[], "plain")))
        .collect();
    let [a, b, c, d] = [ids[0].0, ids[1].0, ids[2].0, ids[3].0];
    let (top, top_work) = h.add(new_item("top", &[a, b, c, d], "plain"));
    // Stood so already: no move, and nothing kept.
    assert_eq!(h.order_layer(top, &[a, b, c, d]), Ok((vec![], vec![])));
    assert!(changes(&h, top_work).is_empty());
    // One item out of place is one move.
    let (changed, _) = h.order_layer(top, &[d, a, b, c]).expect("the order is the layer's");
    assert_eq!(changed, [true]);
    assert_eq!(h.d().work(top_work).unwrap().item.order, [d, a, b, c]);
    let made = changes(&h, top_work);
    assert_eq!(
        made.iter().map(|c| c.what.clone()).collect::<Vec<_>>(),
        [ItemChange::Order {
            item: d,
            to: store::Place::Before(a)
        }]
    );
    assert_eq!(made[0].why.as_deref(), Some("the planner says why"));
    // A reversed layer is as many moves as it takes, each of an item that has to move.
    let (changed, _) = h.order_layer(top, &[c, b, a, d]).expect("the order is the layer's");
    assert_eq!(changed.len(), 3);
    assert_eq!(h.d().work(top_work).unwrap().item.order, [c, b, a, d]);
    // An order that is not the layer's is refused whole.
    let order = h.d().work(top_work).unwrap().item.order.clone();
    let why = h.refused(|driver, now| {
        driver
            .order_layer(now, Some("why not"), &work::Actor::Owner, top, &[a, b, c])
            .map(drop)
    });
    assert_eq!(
        why,
        unchangeable(
            top,
            Unchangeable::NotTheLayer {
                missing: vec![d],
                extra: vec![],
                twice: vec![]
            }
        )
    );
    assert_eq!(h.d().work(top_work).unwrap().item.order, order);
    // An item that is not there is refused, as an item to put in order is.
    let why = h.refused(|driver, now| {
        driver
            .order_layer(now, Some("why not"), &work::Actor::Owner, ItemNumber(999), &[a])
            .map(drop)
    });
    assert_eq!(why, not_made(ItemNumber(999), Refused::NoSuchItem(ItemNumber(999))));
}
