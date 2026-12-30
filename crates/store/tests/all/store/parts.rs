//! A work read part by part, by places: each part holds the entries at its places, and the parts read one after
//! another make up the work read whole.

use super::*;

/// The place of each entry of every list the part holds that keeps its place, and of each version of a block, each
/// moment and each message of the item's talk: what must lie at the part's places.
fn places_held(part: &Work) -> Vec<Seq> {
    let r = &part.records;
    let mut places: Vec<Seq> = Vec::new();
    places.extend(r.started.iter().map(|e| e.at));
    places.extend(r.rounds.iter().map(|e| e.at));
    places.extend(r.returned.iter().map(|e| e.at));
    places.extend(r.halted.iter().map(|e| e.at));
    places.extend(r.done.iter().map(|e| e.at));
    places.extend(r.held.iter().map(|e| e.at));
    places.extend(r.finished.iter().map(|e| e.at));
    places.extend(r.abandoned.iter().map(|e| e.at));
    places.extend(r.put_in.iter().map(|e| e.at));
    places.extend(r.hurried.iter().map(|e| e.at));
    places.extend(r.written.iter().map(|e| e.at));
    places.extend(r.questions.iter().map(|e| e.at));
    places.extend(r.answers.iter().map(|e| e.at));
    places.extend(r.let_go.iter().map(|e| e.at));
    places.extend(r.exchange_releases.iter().map(|e| e.at));
    places.extend(r.pauses.iter().map(|e| e.at));
    places.extend(r.owner_wait_withdrawals.iter().map(|e| e.at));
    places.extend(r.outside_merges.iter().map(|e| e.at));
    places.extend(r.follows.iter().map(|e| e.at));
    places.extend(r.clears.iter().map(|e| e.at));
    places.extend(r.read_marks.iter().map(|e| e.at));
    places.extend(r.merge_sent.iter().map(|e| e.at));
    places.extend(r.merge_settled.iter().map(|e| e.at));
    places.extend(r.gathered.iter().map(|e| e.at));
    places.extend(r.call_progress.iter().map(|e| e.at));
    places.extend(r.slot_holds.iter().map(|e| e.at));
    places.extend(r.lot_checks.iter().map(|e| e.at));
    places.extend(r.cancels.iter().chain(&r.reopens).chain(&r.releases).copied());
    places.extend(part.contents.keys().map(|(_, at)| *at));
    places.extend(part.asked_at_finish.keys().copied());
    places.extend(part.why_cancelled.keys().chain(part.why_reopened.keys()).copied());
    places.extend(part.acted.keys().copied());
    places.extend(part.filled.iter().map(|e| e.at));
    places.extend(part.made_again.iter().map(|e| e.at));
    places.extend(part.end_asked.iter().map(|e| e.at));
    places.extend(part.measures_cancelled.iter().map(|e| e.at));
    places.extend(part.query_outcomes.iter().map(|e| e.at));
    places.extend(part.moments.iter().map(|m| m.from));
    places.extend(part.sessions.iter().map(|e| e.at));
    places.extend(part.ran.iter().map(|e| e.at));
    places.extend(part.measured.iter().map(|e| e.at));
    places.extend(part.left_behind.iter().map(|e| e.at));
    places.extend(part.said_sessions.iter().map(|e| e.at));
    places.extend(part.pinged.iter().map(|e| e.at));
    places.extend(part.forked.iter().map(|e| e.at));
    places.extend(part.paid.iter().map(|e| e.at));
    places.extend(part.fork_began.iter().map(|e| e.at));
    places.extend(part.began_on.iter().map(|e| e.at));
    places.extend(part.main_conflicts.iter().map(|e| e.at));
    places.extend(part.restores.iter().map(|e| e.at));
    places.extend(part.restored.iter().map(|e| e.at));
    places.extend(part.timed.iter().map(|e| e.at));
    places.extend(part.short_of_time.iter().map(|e| e.at));
    places.extend(part.pulls.iter().map(|e| e.at));
    places.extend(part.merges.iter().map(|e| e.at));
    places.extend(part.workflow_cancellations.in_order().map(|(_, e)| e.at));
    places.extend(part.check_ci.in_order().map(|(_, entry)| entry.at));
    places.extend(part.flows.iter().map(|e| e.at));
    places.extend(part.kept_time.iter().map(|e| e.at));
    places.extend(part.talked.iter().map(|e| e.at));
    places.extend(part.item_withdrawals.iter().map(|e| e.at));
    places.extend(part.remarks.iter().map(|e| e.at));
    places.extend(part.wait_wakes.iter().map(|e| e.at));
    places
}

/// A work built by hand with an entry of every list the store keeps: the work of the new form ([`of_the_new_form`]),
/// two runs whose calls are answered, then, each at a place of its own after it, an entry of every other list. Built
/// in milliseconds, with no engine.
fn every_list() -> Work {
    let mut w = of_the_new_form();
    let run = w.records.started[0].run;
    let call = w.records.halted[0].halt;
    let at = |w: &Work| w.tick();
    w.keep_check_ci(work::CheckCi {
        at: at(&w),
        run,
        round: 1,
        operation: work::CheckCiOperation::Dispatch {
            workflow: "ci.yml".to_string(),
            call: "merge-check".to_string(),
            commit: None,
            discovery_ms: None,
            runner: None,
            evidence: None,
            prefix_completion: None,
        },
    });
    let asked = at(&w);
    w.records.push_questions(decide::Questioned {
        name: "way".to_string(),
        cell: "judge".into(),
        run,
        engine: false,
        waits: true,
        withdrawn: false,
        at: asked,
    });
    w.asked_at_finish.insert(
        asked,
        work::Question::Withdrawn {
            name: "way".to_string(),
            why: "The request settles it.".to_string(),
        },
    );
    let answered = at(&w);
    w.records.push_answers(decide::Answered {
        question: "way".to_string(),
        version: asked,
        option: 1,
        why: None,
        at: answered,
    });
    let place = at(&w);
    work::remark::keep(
        &mut w,
        work::Remark {
            reservation: None,
            awaits: Some(work::remark::Awaits::Overseer),
            at: place,
            question: "way".to_string(),
            version: asked,
            text: "Take the first.".to_string(),
        },
    );
    let mark = work::remark::WaitMark {
        item: 1,
        version: asked,
        remark: place,
    };
    for change in [
        work::remark::WakeChange::Arrived(work::remark::WakeCause::Message(work::remark::Awaits::Overseer)),
        work::remark::WakeChange::Queued,
        work::remark::WakeChange::Arrived(work::remark::WakeCause::ItemEnded(1, decide::Seq(2))),
    ] {
        let at = at(&w);
        work::remark::keep_wake(&mut w, work::remark::Wake { at, mark, change });
    }
    let place = at(&w);
    w.records.push_held(decide::Held {
        halt: call,
        wait: call,
        at: place,
        obstacle: decide::Obstacle::Network,
    });
    let abandoned = RunId(w.name());
    let place = at(&w);
    w.records.push_started(Started {
        run: abandoned,
        cell: "judge".into(),
        at: place,
        because: Vec::new(),
        basis: BTreeMap::new(),
    });
    let place = at(&w);
    w.records.push_abandoned(decide::Abandoned {
        run: abandoned,
        at: place,
        guarded: false,
        why: Some("The completion result was discarded because main changed during the final check.".to_string()),
    });
    let place = at(&w);
    w.records.push_let_go(decide::LetGo {
        cell: "judge".into(),
        at: place,
    });
    let pair = decide::Exchange {
        sender: "architect".into(),
        recipient: "main".into(),
    };
    let input = at(&w);
    w.records.push_written(Written {
        at: input,
        block: "main_agent_messages".into(),
        by: Outsider::Outside,
        matters: true,
        value: None,
        empty: false,
        said_to: None,
        exchange: Some(pair.clone()),
    });
    let release = at(&w);
    w.records.push_exchange_releases(decide::ExchangeRelease {
        at: release,
        wait: decide::ExchangeWait { pair, version: input },
    });
    w.moments.push(Moment {
        from: release,
        at: Time(START),
        launch: None,
        applied: None,
    });
    w.acted.insert(release, work::Acted::by(work::Actor::Owner));
    // A marked pause, the withdrawal of its request, and the later letting on.
    for paused in [true, false] {
        let place = at(&w);
        w.records.push_pauses(decide::Pause {
            paused,
            at: place,
            by: Pauser::Person,
            why: paused.then(|| "wait".to_string()),
            waits_for: if paused { vec![7] } else { Vec::new() },
            batch: None,
            // The pause that waits on the owner is kept as one, and a letting on is not.
            waits_on_owner: paused,
        });
        w.acted.insert(
            place,
            work::Acted {
                by: work::Actor::Owner,
                why: Some("by hand".to_string()),
            },
        );
        if paused {
            let withdrawal = at(&w);
            w.records
                .push_owner_wait_withdrawals(decide::records::OwnerWaitWithdrawal {
                    at: withdrawal,
                    pause: place,
                    item_question: None,
                });
        }
    }
    let place = at(&w);
    w.records.push_cancels(place);
    w.why_cancelled.insert(place, "joined".to_string());
    let place = at(&w);
    w.records.push_reopens(place);
    w.why_reopened.insert(place, "split again".to_string());
    let place = at(&w);
    w.records.push_releases(place);
    let place = at(&w);
    w.records.push_outside_merges(decide::OutsideMerge {
        at: place,
        pull: 41,
        why: Some("merged by hand".to_string()),
    });
    let place = at(&w);
    w.records.push_follows(decide::Follow {
        at: place,
        followed: true,
        cause: decide::FollowCause::Added,
        baseline: None,
    });
    let place = at(&w);
    w.records.push_clears(decide::Cleared {
        at: place,
        upto: place,
        reach: decide::Reach::Everything,
    });
    let place = at(&w);
    w.records.push_read_marks(decide::ReadMark {
        at: place,
        of: decide::Heard::Talk { n: 1 },
        read: true,
    });
    let sent = at(&w);
    w.records.push_merge_sent(decide::MergeSent {
        at: sent,
        pull: 41,
        checked: "c0ffee".to_string(),
    });
    let place = at(&w);
    w.records.push_merge_settled(decide::MergeSettled {
        at: place,
        sent,
        landed: true,
    });
    let key = work::WorkflowCancelKey {
        call,
        repository: "github.example/one/project".to_string(),
        run: 51,
    };
    let place = at(&w);
    w.workflow_cancellations.insert(
        (key.clone(), false),
        work::WorkflowCancellation {
            at: place,
            state: work::WorkflowCancelState::Intent {
                time: Time(START),
                limit_ms: 10_000,
                queued: None,
            },
        },
    );
    let place = at(&w);
    w.workflow_cancellations.insert(
        (key, true),
        work::WorkflowCancellation {
            at: place,
            state: work::WorkflowCancelState::Conflict,
        },
    );
    let place = at(&w);
    w.records.push_gathered(decide::Gathered {
        cell: "judge".into(),
        at: place,
    });
    let tracked = at(&w);
    w.records.push_call_progress(decide::records::CallProgress {
        at: tracked,
        evidence: decide::records::CallEvidence::Track {
            run,
            block: "owner_waits".into(),
            from: None,
            through: tracked,
        },
    });
    let disposed = at(&w);
    w.records.push_call_progress(decide::records::CallProgress {
        at: disposed,
        evidence: decide::records::CallEvidence::Disposed {
            halt: call,
            waits: vec![decide::records::WaitDisposition {
                work: 7,
                reference: "#3/question/9".to_string(),
            }],
        },
    });
    let anew = at(&w);
    w.records.push_call_progress(decide::records::CallProgress {
        at: anew,
        evidence: decide::records::CallEvidence::NewRequests { run, halts: vec![call] },
    });
    let place = at(&w);
    w.records.push_slot_holds(decide::SlotHold { at: place, holds: true });
    let place = at(&w);
    w.merges.push(work::Merged {
        at: place,
        checked: "c0ffee".to_string(),
        commit: "beef".to_string(),
    });
    let place = at(&w);
    w.records.push_lot_checks(work::LotChecked {
        at: place,
        check: work::LotCheck {
            run,
            works: vec![1, 2],
            commit: "c0ffee".to_string(),
            judged: "beef".to_string(),
            outcome: work::LotOutcome::Passed,
            steps: 0,
        },
    });
    let place = at(&w);
    w.pulls.push(work::Pulled {
        at: place,
        number: 41,
        url: "https://github.com/o/r/pull/41".to_string(),
    });
    let place = at(&w);
    w.made_again.push(work::MadeAgain { at: place, halt: call });
    let place = at(&w);
    w.end_asked.push(work::EndAsked {
        at: place,
        run,
        round: 1,
    });
    let place = at(&w);
    w.measures_cancelled.push(work::MeasureCancelled {
        at: place,
        call,
        place: 1,
    });
    w.first_asked.insert(call, call);
    let place = at(&w);
    w.query_outcomes.push(work::Queried {
        at: place,
        halt: call,
        outcome: work::QueryOutcome {
            failed: false,
            reads: "{}".to_string(),
        },
    });
    let place = at(&w);
    w.ran.push(work::Ran {
        at: place,
        run,
        round: 1,
        attempt: 1,
        on: work::RanOn {
            program: "claude".to_string(),
            level: "1".to_string(),
            model: "opus".to_string(),
            effort: None,
            directory: None,
            account: None,
        },
    });
    let place = at(&w);
    w.measured.push(work::Measured {
        at: place,
        run,
        round: 1,
        attempt: 1,
        measures: work::Measures::default(),
    });
    let place = at(&w);
    w.said_sessions.push(work::SaidSession {
        at: place,
        run,
        round: 1,
        attempt: 1,
        id: "s-1".to_string(),
    });
    let place = at(&w);
    w.left_behind.push(work::LeftBehind {
        at: place,
        of: work::Left::Try {
            run,
            round: 1,
            attempt: 1,
        },
        processes: 1,
    });
    let place = at(&w);
    w.pinged.push(work::Pinged {
        at: place,
        line: "main".to_string(),
        session: 1,
        spent: Spent::NOTHING,
        failed: None,
        on: None,
    });
    let place = at(&w);
    w.fork_began.push(work::ForkBegan {
        payer: None,
        reading: None,
        at: place,
        run,
        round: 1,
        n: 1,
    });
    let place = at(&w);
    w.forked.push(work::Forked {
        payer: None,
        reading: None,
        at: place,
        run,
        round: 1,
        took: Took::NOTHING,
        on: None,
    });
    let place = at(&w);
    w.paid.push(work::ForkPaid {
        at: place,
        of: 1,
        run,
        round: 1,
        took: Took {
            uncounted: true,
            ..Took::NOTHING
        },
        on: None,
    });
    let place = at(&w);
    w.began_on.push(work::BeganOn {
        at: place,
        run,
        round: 1,
        head: Some("c0ffee".to_string()),
    });
    let place = at(&w);
    w.main_conflicts.push(work::MainConflict {
        at: place,
        run,
        main: "decade".to_string(),
        files: vec!["src/lib.rs".to_string(), "README.md".to_string()],
    });
    let kept = at(&w);
    w.restores.push(work::Restore {
        at: kept,
        run,
        round: 1,
        began: Some("c0ffee".to_string()),
        agents: Some("decade".to_string()),
        files: vec![work::RestoreFile {
            path: "src/lib.rs".to_string(),
            from: Some("c0ffee".to_string()),
            refused: None,
        }],
    });
    let place = at(&w);
    w.restored.push(work::Restored {
        at: place,
        of: kept,
        outcome: work::restores::Outcome::Nothing,
    });
    let place = at(&w);
    w.timed.push(work::Timed {
        at: place,
        reading: work::Reading {
            asking: "run/1/round/1".to_string(),
            source: work::Source::Full,
            commit: "c0ffee".to_string(),
            workflow: "ci.yml".to_string(),
            again: 0,
            measure: String::new(),
            slice: 0,
            jobs: vec![work::timed::Job {
                name: "test".to_string(),
                millis: Some(60_000),
                queued_millis: Some(1_000),
                passed: Some(true),
                named_check: true,
                machine: Some("m1".to_string()),
                runner: Some("r1".to_string()),
                created_at: Some(1_800_000_000_000),
                failed_step: None,
                cut_off: false,
                stopped_step: None,
            }],
            tests: vec![work::timed::Test {
                test: work::timed::NamedTest::of("store", "parts"),
                passed: true,
                millis: Some(12),
                over_line: false,
                machine: Some(work::timed::MachineName::of("m1")),
            }],
            base: Some(work::timed::Base {
                commit: "cafe".to_string(),
                time: 1_800_000_000_000,
                work: None,
            }),
            steps: vec![work::timed::Step {
                command: "test".to_string(),
                step: "build".to_string(),
                unit: "store".to_string(),
                machine: Some("m1".to_string()),
                millis: 30_000,
                job: None,
                job_passed: None,
                status: None,
            }],
            run: None,
            picked: Some(work::timed::Picked {
                machine: "m1".to_string(),
                why: "first".to_string(),
            }),
            measured_slice: None,
        },
    });
    let place = at(&w);
    w.short_of_time.push(work::ShortOfTime {
        at: place,
        call,
        budget: 60_000,
        tests: vec![work::Short {
            name: "parts".to_string(),
            how: work::ShortHow::Stopped,
            millis: Some(59_000),
        }],
    });
    let place = at(&w);
    w.kept_time.push(work::KeptTime {
        at: place,
        stretches: Vec::new(),
        turn: None,
        separated: false,
    });
    let place = at(&w);
    w.flows.push(work::OnFlow {
        at: place,
        version: None,
    });
    let place = at(&w);
    w.talked.push(work::Talked {
        at: place,
        n: 1,
        to: work::talk::Who::Architect,
        who: store::Who::Owner,
        after: 0,
        text: "Why?".to_string(),
        question: None,
    });
    let place = at(&w);
    work::talk::keep_withdrawal(
        &mut w,
        work::talk::ItemWithdrawal {
            at: place,
            message: 1,
            reason: "Settled elsewhere.".to_string(),
        },
    );
    // What came back of the first round of the first run, which its observation belongs to.
    w.back.insert(
        (run, 1),
        work::Back::Returned {
            dealt_with: Vec::new(),
            handed: Vec::new(),
            asks: Vec::new(),
            found: Vec::new(),
            said: Box::new(work::Said {
                observations: vec!["An observation of the first round.".into()],
                ..work::Said::default()
            }),
            engine: Vec::new(),
            waits_for: None,
            read: Vec::new(),
            seen: Vec::new(),
            expected: Default::default(),
            protected_reasons: Default::default(),
            branch_tree: None,
        }
        .into(),
    );
    w.waited.insert((run, 1), 1_234);
    work::observations::keep(&mut w, run);
    w
}

/// Puts the part after what was made of the parts before it: each list's entries after those already there, and each
/// map's entries not already there, as a run whose rounds lie in several parts comes with each.
fn put(made: &mut Work, part: Work) {
    let Work {
        records,
        contents,
        given,
        filled,
        back,
        asked_at_finish,
        halts,
        results,
        made_again,
        end_asked,
        measures_cancelled,
        query_outcomes,
        first_asked,
        brought,
        spent,
        moments,
        sessions,
        ran,
        observed,
        measured,
        left_behind,
        said_sessions,
        pinged,
        forked,
        paid,
        fork_began,
        began_on,
        main_conflicts,
        restores,
        restored,
        timed,
        short_of_time,
        pulls,
        merges,
        workflow_cancellations,
        check_ci,
        check_recovery: _,
        waited,
        why_cancelled,
        why_reopened,
        flows,
        readings,
        kept_time,
        talked,
        item_answers,
        item_withdrawals,
        talk_questions: _,
        remarks,
        wait_wakes,
        pending_wakes: _,
        remark_reservations: _,
        remark_marks: _,
        acted,
    } = part;
    // The part's lists, copied out of its records, which are read as their lists and cannot be taken apart.
    let decide::Lists {
        started,
        rounds,
        returned,
        halted,
        done,
        held,
        finished,
        abandoned,
        put_in,
        hurried,
        written,
        questions,
        answers,
        let_go,
        exchange_releases,
        pauses,
        owner_wait_withdrawals,
        cancels,
        reopens,
        outside_merges,
        releases,
        follows,
        clears,
        read_marks,
        merge_sent,
        merge_settled,
        gathered,
        call_progress,
        slot_holds,
        lot_checks,
    } = (*records).clone();
    let r = &mut made.records;
    r.extend_started(started);
    r.extend_rounds(rounds);
    r.extend_returned(returned);
    r.extend_halted(halted);
    r.extend_done(done);
    r.extend_held(held);
    r.extend_finished(finished);
    r.extend_abandoned(abandoned);
    r.extend_put_in(put_in);
    r.extend_hurried(hurried);
    r.extend_written(written);
    r.extend_questions(questions);
    r.extend_answers(answers);
    r.extend_let_go(let_go);
    r.extend_exchange_releases(exchange_releases);
    r.extend_pauses(pauses);
    r.extend_owner_wait_withdrawals(owner_wait_withdrawals);
    r.extend_cancels(cancels);
    r.extend_reopens(reopens);
    r.extend_outside_merges(outside_merges);
    r.extend_releases(releases);
    r.extend_follows(follows);
    r.extend_clears(clears);
    r.extend_read_marks(read_marks);
    r.extend_merge_sent(merge_sent);
    r.extend_merge_settled(merge_settled);
    r.extend_gathered(gathered);
    r.extend_call_progress(call_progress);
    r.extend_slot_holds(slot_holds);
    r.extend_lot_checks(lot_checks);
    made.contents.extend(contents);
    for (key, value) in given.in_order() {
        if !made.given.contains_key(key) {
            made.given.insert(*key, value.clone());
        }
    }
    made.filled.extend(filled);
    for (key, value) in back.in_order() {
        if !made.back.contains_key(key) {
            made.back.insert(*key, value.clone());
        }
    }
    made.asked_at_finish.extend(asked_at_finish);
    for (key, value) in halts.in_order() {
        made.halts.insert(*key, value.clone());
    }
    for (key, value) in results.in_order() {
        made.results.insert(*key, value.clone());
    }
    made.made_again.extend(made_again);
    made.end_asked.extend(end_asked);
    made.measures_cancelled.extend(measures_cancelled);
    made.query_outcomes.extend(query_outcomes);
    for (key, value) in first_asked.in_order() {
        made.first_asked.insert(*key, *value);
    }
    made.brought.extend(brought);
    for (key, value) in spent.in_order() {
        if !made.spent.contains_key(key) {
            made.spent.insert(*key, *value);
        }
    }
    made.moments.extend(moments);
    made.sessions.extend(sessions);
    made.ran.extend(ran);
    let positions = made
        .observed
        .positions()
        .iter()
        .chain(observed.positions())
        .copied()
        .collect();
    made.observed = work::observations::Observations::for_part(positions);
    made.measured.extend(measured);
    made.left_behind.extend(left_behind);
    made.said_sessions.extend(said_sessions);
    made.pinged.extend(pinged);
    made.forked.extend(forked);
    made.paid.extend(paid);
    made.fork_began.extend(fork_began);
    made.began_on.extend(began_on);
    made.main_conflicts.extend(main_conflicts);
    made.restores.extend(restores);
    made.restored.extend(restored);
    made.timed.extend(timed);
    made.short_of_time.extend(short_of_time);
    made.pulls.extend(pulls);
    made.merges.extend(merges);
    for (key, entry) in workflow_cancellations.in_order() {
        made.workflow_cancellations.insert(key.clone(), entry.clone());
    }
    for (_, entry) in check_ci.in_order() {
        made.keep_check_ci(entry.clone());
    }
    for (key, value) in waited.in_order() {
        if !made.waited.contains_key(key) {
            made.waited.insert(*key, *value);
        }
    }
    made.why_cancelled.extend(why_cancelled);
    made.why_reopened.extend(why_reopened);
    made.flows.extend(flows);
    made.readings.extend(readings);
    made.kept_time.extend(kept_time);
    for message in talked {
        work::talk::keep_message(made, message);
    }
    for answer in item_answers {
        work::talk::keep_answer(made, answer);
    }
    for withdrawal in item_withdrawals {
        work::talk::keep_withdrawal(made, withdrawal);
    }
    for remark in remarks {
        work::remark::keep(made, remark);
    }
    for wake in wait_wakes {
        work::remark::keep_wake(made, wake);
    }
    made.acted.extend(acted);
}

// A work with an entry of every list the store keeps, built by hand and saved whole, read in parts of three places one
// after another, and in one part of every place: each part holds only what lies at its places, and the parts make up
// the work read whole, each list and the maps kept by a call in the order the work kept them. The maps kept by a round
// come a run at a time, and are held to the work's as maps. Fails where a table's rows are taken at places other than
// the part's, or are left out of every part, or a call's result comes apart from its answer.
#[test]
fn the_parts_of_a_work_read_by_places_make_up_the_work_read_whole() {
    let db = Db::new();
    let mut store = db.open();
    let work = first_work(&mut store);
    let built = every_list();
    store.save(work, &built).expect("the work is saved");
    let whole = store.load(work).expect("the work loads");
    let r = &whole.records;
    let lists = [
        r.held.len(),
        r.abandoned.len(),
        r.let_go.len(),
        r.exchange_releases.len(),
        r.questions.len(),
        r.answers.len(),
        r.owner_wait_withdrawals.len(),
        r.outside_merges.len(),
        r.follows.len(),
        r.clears.len(),
        r.read_marks.len(),
        r.merge_settled.len(),
        r.gathered.len(),
        r.call_progress.len(),
        r.slot_holds.len(),
        whole.asked_at_finish.len(),
        whole.made_again.len(),
        whole.query_outcomes.len(),
        whole.first_asked.len(),
        whole.measured.len(),
        whole.left_behind.len(),
        whole.said_sessions.len(),
        whole.pinged.len(),
        whole.forked.len(),
        whole.paid.len(),
        whole.fork_began.len(),
        whole.began_on.len(),
        whole.main_conflicts.len(),
        whole.restores.len(),
        whole.restored.len(),
        whole.timed.len(),
        whole.timed.iter().map(|t| t.reading.jobs.len()).sum::<usize>(),
        whole.timed.iter().map(|t| t.reading.tests.len()).sum::<usize>(),
        whole.timed.iter().map(|t| t.reading.steps.len()).sum::<usize>(),
        whole.timed.iter().filter(|t| t.reading.base.is_some()).count(),
        whole.timed.iter().filter(|t| t.reading.picked.is_some()).count(),
        whole.short_of_time.len(),
        whole.short_of_time.iter().map(|s| s.tests.len()).sum::<usize>(),
        whole.pulls.len(),
        whole.merges.len(),
        whole.workflow_cancellations.len(),
        r.lot_checks.len(),
        whole.waited.len(),
        whole.kept_time.len(),
        whole.talked.len(),
        whole.item_withdrawals.len(),
        whole.remarks.len(),
        whole.wait_wakes.len(),
        whole.observed.positions().len(),
        whole.acted.len(),
    ];
    assert!(lists.iter().all(|n| *n > 0), "every list holds an entry: {lists:?}");
    let withdrawal = built.records.owner_wait_withdrawals[0];
    assert_eq!(r.owner_wait_withdrawals.as_slice(), [withdrawal]);
    let before = store
        .part(work, withdrawal.pause, withdrawal.at)
        .expect("the part before withdrawal");
    assert!(before.records.owner_wait_withdrawals.is_empty());
    let after = store
        .part(work, withdrawal.at, Seq(withdrawal.at.0 + 1))
        .expect("the part at withdrawal");
    assert_eq!(after.records.owner_wait_withdrawals.as_slice(), [withdrawal]);
    // One after the latest place of anything held, a moment or a message of the talk among them.
    let end = (places_held(&whole).into_iter().map(|at| at.0 + 1)).fold(whole.tick().0, u64::max);
    for width in [3, end] {
        let mut made = Work::default();
        let mut from = 0;
        while from < end {
            let to = (from + width).min(end);
            let part = store.part(work, Seq(from), Seq(to)).expect("the part is read");
            let outside: Vec<Seq> = (places_held(&part).into_iter())
                .filter(|at| at.0 < from || at.0 >= to)
                .collect();
            assert_eq!(outside, [], "the part from {from} to {to} holds what lies outside it");
            let expected = if (from..to).contains(&withdrawal.at.0) {
                &[withdrawal][..]
            } else {
                &[]
            };
            assert_eq!(
                part.records.owner_wait_withdrawals.as_slice(),
                expected,
                "withdrawals in {from}..{to}"
            );
            let answered: Vec<HaltId> = part.records.done.iter().map(|d| d.halt).collect();
            assert!(
                part.results.keys().all(|call| answered.contains(call)),
                "each result of the part from {from} to {to} comes with its answer"
            );
            put(&mut made, part);
            from = to;
        }
        assert_eq!(made, whole, "the parts of {width} places make up the work");
        let in_order = |w: &Work| {
            (
                w.halts.in_order().map(|(k, _)| *k).collect::<Vec<_>>(),
                w.results.in_order().map(|(k, _)| *k).collect::<Vec<_>>(),
            )
        };
        assert_eq!(
            in_order(&made),
            in_order(&whole),
            "the calls and results in their order"
        );
    }
}
