//! The engine holds nothing between two things that happen: a work rebuilt from its parts goes on as the original.

use super::*;

/// A work built anew from the parts of this one.
fn rebuilt(work: &Work) -> Work {
    Work {
        records: work.records.clone(),
        contents: work.contents.clone(),
        given: work.given.clone(),
        filled: work.filled.clone(),
        back: work.back.clone(),
        asked_at_finish: work.asked_at_finish.clone(),
        halts: work.halts.clone(),
        results: work.results.clone(),
        made_again: work.made_again.clone(),
        end_asked: work.end_asked.clone(),
        measures_cancelled: work.measures_cancelled.clone(),
        query_outcomes: work.query_outcomes.clone(),
        first_asked: work.first_asked.clone(),
        brought: work.brought.clone(),
        spent: work.spent.clone(),
        waited: work.waited.clone(),
        moments: work.moments.clone(),
        sessions: work.sessions.clone(),
        ran: work.ran.clone(),
        said_sessions: work.said_sessions.clone(),
        observed: work.observed.clone(),
        measured: work.measured.clone(),
        left_behind: work.left_behind.clone(),
        pinged: work.pinged.clone(),
        forked: work.forked.clone(),
        paid: work.paid.clone(),
        fork_began: work.fork_began.clone(),
        began_on: work.began_on.clone(),
        main_conflicts: work.main_conflicts.clone(),
        restores: work.restores.clone(),
        restored: work.restored.clone(),
        workflow_cancellations: work.workflow_cancellations.clone(),
        check_ci: work.check_ci.clone(),
        check_recovery: work.check_recovery.clone(),
        pulls: work.pulls.clone(),
        merges: work.merges.clone(),
        why_cancelled: work.why_cancelled.clone(),
        why_reopened: work.why_reopened.clone(),
        flows: work.flows.clone(),
        readings: work.readings.clone(),
        kept_time: work.kept_time.clone(),
        timed: work.timed.clone(),
        short_of_time: work.short_of_time.clone(),
        talked: work.talked.clone(),
        item_answers: work.item_answers.clone(),
        item_withdrawals: work.item_withdrawals.clone(),
        talk_questions: work.talk_questions.clone(),
        remarks: work.remarks.clone(),
        wait_wakes: work.wait_wakes.clone(),
        pending_wakes: work.pending_wakes.clone(),
        remark_reservations: work.remark_reservations.clone(),
        remark_marks: work.remark_marks.clone(),
        acted: work.acted.clone(),
    }
}

#[test]
fn a_work_rebuilt_from_its_parts_goes_on_exactly_as_the_original() {
    let (mut w, write, _) = W::requested();
    let judge = round(&w.returns(write, hands_in(&[("text", None)]))).0;
    let calls = calls_of(&w.returns(judge, Came::asks(vec![tool("a"), tool("b")])));
    w.on(Event::WorkflowCancel {
        key: work::WorkflowCancelKey {
            call: calls[1].0,
            repository: "github.example/one/project".to_string(),
            run: 71,
        },
        state: work::WorkflowCancelState::Intent {
            time: work::Time(w.clock),
            limit_ms: 10_000,
            queued: None,
        },
    });
    w.done(calls[0].0);
    let mut copy = W {
        flow: judged(),
        work: rebuilt(&w.work),
        clock: w.clock,
    };
    assert_eq!(copy.work, w.work);
    let done = Event::Done {
        halt: calls[1].0,
        result: "yes".into(),
    };
    assert_eq!(copy.on(done.clone()), w.on(done));
    assert_eq!(copy.work, w.work);
    // The judge is entered again, given the results.
    let again = w.work.records.started.last().expect("a run").run;
    assert_ne!(again, judge);
    let events = [
        Event::Returned {
            run: again,
            came: hands_in(&[("opinions", None)]),
            spent: spent(7),
        },
        wrote("request", Outsider::Person, true, None),
        Event::Cancelled { why: None },
    ];
    for event in events {
        assert_eq!(copy.on(event.clone()), w.on(event));
        assert_eq!(copy.clock, w.clock);
        assert_eq!(copy.work, w.work);
        assert_eq!(pending(&copy.flow, &copy.work), pending(&w.flow, &w.work));
    }
}
