//! A work whose engine-sent merge request landed, taken through every order of what can happen to it, and the corners of
//! its end that one order at a time leaves out. What each test expects is taken from the design tree
//! (`design/decisions/engine/walk.md`, decisions a-landed-merge-ends-the-work-as-merged and
//! a-work-is-ended-only-when-no-round-of-it-is-under-way; `design/decisions/engine/items.md`, decision
//! a-cancel-meeting-a-merge-under-way-is-refused), never from the code.

use super::*;

use decide::{Decision, End};

const MERGED: Effect = Effect::Release { end: End::Merged };

/// The work with its merge's round under way, and the run of the merge.
fn merging() -> (W, RunId) {
    let (mut w, write, _) = W::requested();
    w.lets_merge();
    let judge = round(&w.returns(write, hands_in(&[("text", None)]))).0;
    let merge = round(&w.returns(judge, hands_in(&[("verdict", Some("yes"))]))).0;
    (w, merge)
}

fn sent() -> Event {
    Event::MergeSent {
        pull: 616,
        checked: "c0ffee".to_string(),
    }
}

fn settled(landed: bool) -> Event {
    Event::MergeSettled {
        pull: 616,
        checked: "c0ffee".to_string(),
        landed,
    }
}

fn failed(run: RunId, failure: decide::run::Failure) -> Event {
    Event::Failed {
        run,
        why: "HTTP 422: Validation Failed; This issue was closed by another request.".to_string(),
        failure,
        resets: None,
        hindrance: None,
        spent: spent(1),
    }
}

// The merge round fails first, pausing the work, and a later read of the pull request learns that the request landed
// after all (a request kept with no answer is answered when GitHub is asked again): the work ends as merged when the
// answer is kept, and the pause the failure gave, which is before it, does not keep what it holds from being let go.
// Fails where only an answer that comes before the failure ends the work.
#[test]
fn a_merge_found_to_have_landed_after_its_round_failed_ends_the_work_as_merged_at_once() {
    let (mut w, merge) = merging();
    w.on(sent());
    w.on(failed(merge, decide::run::Failure::Other));
    assert!(decide::pause(&w.work.records).is_some(), "the failure paused the work");
    assert!(
        !matches!(w.decision(), Decision::Ended(_)),
        "a request with no answer ends nothing"
    );
    // The owner lets it on, so that the merge is tried again and its round reads the pull request.
    let again = w.on(Event::Resumed);
    let retried = round(&again).0;
    assert_eq!(retried, merge, "the same run goes on");
    w.on(settled(true));
    // The round under way is the merge round: it returns, and nothing of the work is left.
    let effects = w.on(failed(retried, decide::run::Failure::Other));
    assert_eq!(effects, vec![MERGED]);
    assert_eq!(w.decision(), Decision::Ended(End::Merged));
    let pause = (w.work.records.pauses.iter().rev())
        .find(|p| p.paused)
        .expect("a pause");
    assert!(
        decide::ended_at(End::Merged, &w.work.records).expect("it ended") > pause.at,
        "the work ended after the last pause the failures gave"
    );
}

// The answer comes while the run rests, paused, after a failed round, with no round under way (as an answer a later
// check of the request would give): the run is abandoned and the work ends as merged, whoever paused it.
#[test]
fn a_landing_learned_while_the_run_rests_paused_by_a_person_ends_the_work_as_merged() {
    let (mut w, merge) = merging();
    w.on(sent());
    w.on(failed(merge, decide::run::Failure::Other));
    w.on(Event::Resumed);
    // A second merge round is under way; the owner pauses the work, which stops nothing under way; it fails, and rests.
    w.on(Event::Paused {
        by: Pauser::Person,
        why: None,
        waits_for: vec![],
        batch: None,
        waits_on_owner: false,
    });
    w.on(settled(true));
    let effects = w.on(failed(merge, decide::run::Failure::Other));
    assert_eq!(
        effects,
        vec![MERGED],
        "a pause by a person does not keep a landed merge from ending"
    );
    assert_eq!(w.decision(), Decision::Ended(End::Merged));
}

// What could not be let go of for a work whose merge landed pauses it as for any work that has ended, and letting it
// on tries again: the pause the failure of the release gave is after the end, so it is read as the failed release, and
// the failure of the merge round, which is before it, is not.
#[test]
fn what_could_not_be_let_go_of_a_work_whose_merge_landed_pauses_it_and_letting_it_on_tries_again() {
    let (mut w, merge) = merging();
    w.on(sent());
    w.on(settled(true));
    assert_eq!(w.on(failed(merge, decide::run::Failure::Other)), vec![MERGED]);
    assert_eq!(
        w.on(Event::NotReleased {
            why: "the worktree is locked".to_string()
        }),
        vec![]
    );
    assert_eq!(pending(&w.flow, &w.work), vec![], "it waits for the owner");
    assert_eq!(w.on(Event::Resumed), vec![MERGED], "let on, it is tried again");
    assert_eq!(w.on(Event::Released), vec![]);
    assert!(w.work.records.released().is_some());
    assert_eq!(
        pending(&w.flow, &w.work),
        vec![],
        "what was let go of is not let go of again"
    );
    // Nothing later gives it a second release or a new run: main moves, a person writes.
    let runs = w.work.records.started.len();
    assert_eq!(w.on(wrote("main", Outsider::Outside, true, None)), vec![]);
    assert_eq!(w.work.records.started.len(), runs);
    assert_eq!(w.decision(), Decision::Ended(End::Merged));
}

// A work whose merge landed is the same work when it is built anew from its records: the decision and what is to be done
// are worked out from them alone (principle state-from-records).
#[test]
fn a_work_whose_merge_landed_read_again_from_its_records_ends_and_lets_go_the_same() {
    let (mut w, merge) = merging();
    w.on(sent());
    w.on(settled(true));
    w.on(failed(merge, decide::run::Failure::Passing));
    let mut again = W {
        flow: judged(),
        work: w.work.clone(),
        clock: w.clock,
    };
    assert_eq!(again.decision(), Decision::Ended(End::Merged));
    assert_eq!(pending(&again.flow, &again.work), pending(&w.flow, &w.work));
    assert_eq!(pending(&again.flow, &again.work), vec![MERGED]);
    // Every place in the history reads as the engine then read it: before the landing the work has not ended.
    let landing = w.work.records.merge_landed().expect("it landed");
    let before = w.work.records.before(landing);
    assert!(!matches!(decide::decide(&w.flow.flow, &before), Decision::Ended(_)));
    // The landing is a record of the work as any other: a work the engine took again from them lets go once.
    assert_eq!(again.on(Event::Released), vec![]);
    assert_eq!(pending(&again.flow, &again.work), vec![]);
}

/// What the events of the search may be, named for the failure they show.
#[derive(Clone, Copy, Debug)]
enum Step {
    Sent,
    Landed,
    NotLanded,
    FailsOther,
    FailsPassing,
    Returns,
    Resume,
    PersonPauses,
    MainMoves,
    Cancel,
    MergeOutside,
}

const STEPS: [Step; 11] = [
    Step::Sent,
    Step::Landed,
    Step::NotLanded,
    Step::FailsOther,
    Step::FailsPassing,
    Step::Returns,
    Step::Resume,
    Step::PersonPauses,
    Step::MainMoves,
    Step::Cancel,
    Step::MergeOutside,
];

/// The run whose round is under way and its cell, where there is one.
fn under_way(w: &W) -> Option<(RunId, String)> {
    (w.work.records.started.iter())
        .find(|s| w.work.run_under_way(&s.cell) == Some(s.run))
        .map(|s| (s.run, s.cell.as_str().to_string()))
}

/// The event of the step for the work as it is, none where nothing of the engine's or of a person's could cause it
/// then: the engine sends and settles a merge request only in a round of the merge, and the driver refuses a cancel and
/// a merge outside the engine while a merge request is in doubt or the merge's round is under way
/// (decision a-cancel-meeting-a-merge-under-way-is-refused).
fn event_of(w: &W, step: Step) -> Option<Event> {
    let round = under_way(w);
    let merge_round = round.clone().filter(|(_, cell)| cell == "merge");
    let in_merge = merge_round.is_some();
    match step {
        Step::Sent => in_merge.then(sent),
        Step::Landed => in_merge.then(|| settled(true)),
        Step::NotLanded => in_merge.then(|| settled(false)),
        Step::FailsOther => round.map(|(run, _)| failed(run, decide::run::Failure::Other)),
        Step::FailsPassing => round.map(|(run, _)| failed(run, decide::run::Failure::Passing)),
        Step::Returns => round.map(|(run, cell)| {
            let came = match cell.as_str() {
                "write" => hands_in(&[("text", None)]),
                "judge" => hands_in(&[("verdict", Some("yes"))]),
                _ => hands_in(&[("merged", None)]),
            };
            Event::Returned {
                run,
                came,
                spent: spent(1),
            }
        }),
        Step::Resume => Some(Event::Resumed),
        Step::PersonPauses => Some(Event::Paused {
            by: Pauser::Person,
            why: None,
            waits_for: vec![],
            batch: None,
            waits_on_owner: false,
        }),
        Step::MainMoves => Some(wrote("main", Outsider::Outside, true, None)),
        Step::Cancel => (!in_merge && !w.work.merge_may_have_landed()).then_some(Event::Cancelled { why: None }),
        Step::MergeOutside => {
            (!in_merge && !w.work.merge_may_have_landed()).then_some(Event::MergedOutside { pull: 616, why: None })
        }
    }
}

/// What the search counts.
#[derive(Default)]
struct Seen {
    states: usize,
    ended_as_merged: usize,
    ended_otherwise: usize,
}

/// Every order of up to `depth` more steps from the work as it is. Each state reached is held to what the design says:
///
/// - the work reads as ended as merged only where a merge request landed or its last cell's run finished;
/// - where a merge request landed and no round of the work is under way, it has ended as merged, and not otherwise;
/// - what has ended stays ended in the same way, and starts no run;
/// - the engine lets go of what it holds once, and only for a work that has ended.
fn search(w: &mut W, depth: usize, trail: &mut Vec<Step>, released: usize, ended: Option<End>, seen: &mut Seen) {
    if depth == 0 {
        return;
    }
    for step in STEPS {
        let Some(event) = event_of(w, step) else {
            continue;
        };
        let saved = (w.work.clone(), w.clock);
        let started = w.work.records.started.len();
        let now = w.tick();
        let Ok(effects) = engine::handle(&w.flow, &mut w.work, now.into(), event) else {
            (w.work, w.clock) = saved;
            continue;
        };
        trail.push(step);
        let r = &w.work.records;
        let landed = r.merge_landed().is_some();
        let last_finished = r
            .started
            .iter()
            .any(|s| s.cell.as_str() == "merge" && r.finished.iter().any(|f| f.run == s.run));
        let decision = w.decision();
        seen.states += 1;
        let now_ended = match &decision {
            Decision::Ended(end) => Some(*end),
            _ => None,
        };
        if now_ended == Some(End::Merged) {
            assert!(
                landed || last_finished,
                "{trail:?}: ended as merged with no merge landed"
            );
        }
        if landed && under_way(w).is_none() {
            assert_eq!(
                now_ended,
                Some(End::Merged),
                "{trail:?}: a landed merge with no round under way has not ended"
            );
        }
        if landed && let Some(end) = now_ended {
            assert_eq!(
                end,
                End::Merged,
                "{trail:?}: a work whose merge landed ended as {end:?}"
            );
        }
        if let Some(was) = ended {
            assert_eq!(now_ended, Some(was), "{trail:?}: what ended did not stay ended");
            assert_eq!(
                w.work.records.started.len(),
                started,
                "{trail:?}: an ended work started a run"
            );
        }
        let releases = effects.iter().filter(|e| matches!(e, Effect::Release { .. })).count();
        let all = released + releases;
        assert!(all <= 1, "{trail:?}: the work was let go of {all} times: {effects:?}");
        if releases == 1 {
            assert!(now_ended.is_some(), "{trail:?}: let go of a work that has not ended");
        }
        if now_ended.is_some() && under_way(w).is_none() {
            let to_do = pending(&w.flow, &w.work);
            let wanted = to_do.iter().filter(|e| matches!(e, Effect::Release { .. })).count();
            // A call of the work that has no result is withdrawn first, and what the work holds is let go of once it has
            // one; with none open the release is given as the work ends, and stays to be done until it is said done.
            let withdrawing = to_do
                .iter()
                .any(|e| matches!(e, Effect::Withdraw { .. } | Effect::Halt { .. } | Effect::Stop { .. }));
            let expected = usize::from(!withdrawing);
            assert_eq!(
                wanted, expected,
                "{trail:?}: the release to be done of a work that ended: {to_do:?}"
            );
            assert_eq!(
                all, expected,
                "{trail:?}: the releases given of a work that ended: {to_do:?}"
            );
        }
        if now_ended.is_some() {
            seen.ended_as_merged += usize::from(now_ended == Some(End::Merged));
            seen.ended_otherwise += usize::from(now_ended != Some(End::Merged));
        }
        search(w, depth - 1, trail, all, now_ended, seen);
        trail.pop();
        (w.work, w.clock) = saved;
    }
}

// Every order of what can happen to a work from its merge round under way, to four steps: the merge request sent and
// answered either way, the round returning or failing either way, the owner letting on, pausing, cancelling or ending
// the item as merged outside, and main moving. An order may reach every state the work can be in; no state ends the work
// wrongly, lets go twice, or lets a work whose merge landed end otherwise. Fails where one ordering is wrong: the trail
// names it. It takes the milliseconds of some tens of thousands of steps of the loop in memory, and catches what the
// engineer's single orderings cannot: an order nobody thought of.
#[test]
fn no_order_of_what_happens_to_a_work_whose_merge_is_being_made_ends_it_wrongly_or_lets_it_go_twice() {
    let (mut w, _) = merging();
    let mut seen = Seen::default();
    search(&mut w, 4, &mut Vec::new(), 0, None, &mut seen);
    assert!(seen.states > 1000, "the search reached {} states", seen.states);
    assert!(seen.ended_as_merged > 0, "no order ended the work as merged");
    assert!(
        seen.ended_otherwise > 0,
        "no order ended the work otherwise: the search does not reach a cancel"
    );
}
