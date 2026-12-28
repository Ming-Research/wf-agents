//! The records as they stood before a place: what was decided then is decided again from them, so they hold every
//! entry of every kind at an earlier place, and none at it or after.

use std::collections::BTreeSet;

use decide::{
    Answered, Cleared, Finished, Follow, FollowCause, Gathered, Halted, Heard, Held, Hurried, LetGo, Lists, LotCheck,
    LotChecked, LotOutcome, MergeSent, MergeSettled, Obstacle, OutsideMerge, Outsider, Pause, Questioned, Reach,
    ReadMark, Records, SlotHold, Started,
};

use super::*;

/// Records with an entry of every kind, each at a place of its own, from 1 to [`LAST`], as a work can have them: a run
/// that made a call, had its result, and in its next round was told of the owner's words, written while it was under
/// way, then finished naming what it dealt with; the outside's write; one run abandoned; a cell let go; a pause and a
/// letting on; a cancel; a question the finished run asked and the owner's answer to it; the release of what the work
/// held; a round told to hand in what it has; a call held until a wait of the engine's; a reopen; the end of the
/// work's item as merged outside the engine; an exchange release; a merge request and its answer; a cell's gathering
/// found long enough; and a slot given.
pub(super) fn every_kind() -> Records {
    let (a, b) = (RunId(1), RunId(2));
    let pair = decide::Exchange {
        sender: "architect".into(),
        recipient: "main".into(),
    };
    Records::from(Lists {
        started: vec![
            Started {
                run: a,
                cell: "a".into(),
                at: Seq(2),
                because: vec![Cause::NoRecord],
                basis: [("p".into(), Some(Seq(1)))].into(),
            },
            Started {
                run: b,
                cell: "b".into(),
                at: Seq(13),
                because: vec![Cause::NoRecord],
                basis: BTreeMap::new(),
            },
        ]
        .into(),
        rounds: vec![Round { run: a, at: Seq(3) }, Round { run: a, at: Seq(7) }].into(),
        returned: vec![
            Returned {
                run: a,
                at: Seq(4),
                ended: decide::Ending::CameBack,
                calls_line: None,
                failed: None,
            },
            Returned {
                run: a,
                at: Seq(10),
                ended: decide::Ending::CameBack,
                calls_line: None,
                failed: None,
            },
        ]
        .into(),
        halted: vec![
            Halted {
                halt: HaltId(3),
                run: a,
                on: None,
                at: Seq(5),
            },
            Halted {
                halt: HaltId(4),
                run: a,
                on: None,
                at: Seq(24),
            },
        ]
        .into(),
        held: vec![Held {
            halt: HaltId(3),
            wait: HaltId(4),
            at: Seq(25),
            obstacle: Obstacle::Limit,
        }]
        .into(),
        done: vec![Done {
            halt: HaltId(3),
            at: Seq(6),
        }]
        .into(),
        call_progress: Default::default(),
        lot_checks: vec![LotChecked {
            at: Seq(LAST - 9),
            check: LotCheck {
                run: RunId(1),
                works: vec![1, 2],
                commit: "0000".to_string(),
                judged: "1111".to_string(),
                outcome: LotOutcome::Passed,
                steps: 0,
            },
        }]
        .into(),
        slot_holds: vec![SlotHold {
            at: Seq(LAST - 8),
            holds: true,
        }]
        .into(),
        finished: vec![Finished {
            run: a,
            at: Seq(11),
            writes: vec![Write {
                block: "q".into(),
                meaning_unchanged: true,
                empty: false,
                value: None,
            }],
            dealt_with: Some(vec!["p".into(), "words".into()]),
            waits_for: None,
            waits_for_questions: None,
        }]
        .into(),
        abandoned: vec![Abandoned {
            run: b,
            at: Seq(14),
            guarded: false,
            why: None,
        }]
        .into(),
        put_in: vec![PutIn {
            adopted_main: false,
            run: a,
            block: "words".into(),
            version: Seq(8),
            at: Seq(9),
        }]
        .into(),
        written: vec![
            Written {
                block: "p".into(),
                by: Outsider::Person,
                matters: true,
                value: None,
                said_to: None,
                exchange: None,
                empty: false,
                at: Seq(1),
            },
            Written {
                block: "words".into(),
                by: Outsider::Person,
                matters: true,
                value: None,
                said_to: None,
                exchange: None,
                empty: false,
                at: Seq(8),
            },
            Written {
                block: "main".into(),
                by: Outsider::Outside,
                matters: true,
                value: None,
                said_to: None,
                exchange: Some(pair.clone()),
                empty: false,
                at: Seq(12),
            },
        ]
        .into(),
        exchange_releases: vec![decide::ExchangeRelease {
            at: Seq(26),
            wait: decide::ExchangeWait { pair, version: Seq(12) },
        }]
        .into(),
        let_go: vec![LetGo {
            cell: "b".into(),
            at: Seq(15),
        }]
        .into(),
        pauses: vec![
            Pause {
                paused: true,
                at: Seq(16),
                by: Pauser::Person,
                why: Some("Which part should we build?".to_string()),
                waits_for: Vec::new(),
                batch: None,
                waits_on_owner: true,
            },
            Pause {
                paused: false,
                at: Seq(18),
                by: Pauser::Person,
                why: None,
                waits_for: Vec::new(),
                batch: None,
                waits_on_owner: false,
            },
        ]
        .into(),
        owner_wait_withdrawals: vec![decide::records::OwnerWaitWithdrawal {
            at: Seq(17),
            pause: Seq(16),
            item_question: None,
        }]
        .into(),
        cancels: vec![Seq(19)].into(),
        questions: vec![Questioned {
            name: "way".to_string(),
            cell: "a".into(),
            run: a,
            engine: false,
            waits: false,
            withdrawn: false,
            at: Seq(20),
        }]
        .into(),
        answers: vec![Answered {
            question: "way".to_string(),
            version: Seq(20),
            option: 2,
            why: Some("The other way.".to_string()),
            at: Seq(21),
        }]
        .into(),
        releases: vec![Seq(22)].into(),
        hurried: vec![Hurried {
            run: a,
            block: "words".into(),
            version: Seq(8),
            at: Seq(23),
        }]
        .into(),
        follows: vec![Follow {
            at: Seq(LAST - 7),
            followed: true,
            cause: FollowCause::Added,
            baseline: None,
        }]
        .into(),
        clears: vec![Cleared {
            at: Seq(LAST - 6),
            upto: Seq(1),
            reach: Reach::Sections,
        }]
        .into(),
        read_marks: vec![ReadMark {
            at: Seq(LAST - 5),
            of: Heard::Talk { n: 1 },
            read: false,
        }]
        .into(),
        merge_sent: vec![MergeSent {
            at: Seq(LAST - 4),
            pull: 616,
            checked: "c0ffee".to_string(),
        }]
        .into(),
        merge_settled: vec![MergeSettled {
            at: Seq(LAST - 3),
            sent: Seq(LAST - 4),
            landed: false,
        }]
        .into(),
        reopens: vec![Seq(LAST - 2)].into(),
        outside_merges: vec![OutsideMerge {
            at: Seq(LAST - 1),
            pull: 559,
            why: Some("done in a session".to_string()),
        }]
        .into(),
        gathered: vec![Gathered {
            cell: "b".into(),
            at: Seq(LAST),
        }]
        .into(),
    })
}

/// The place of the last entry of [`every_kind`].
const LAST: u64 = 36;

/// The place of every entry of the records, with the list that holds it.
fn places(r: &Records) -> BTreeSet<(&'static str, Seq)> {
    fn of<T>(name: &'static str, list: &[T], at: impl Fn(&T) -> Seq) -> impl Iterator<Item = (&'static str, Seq)> {
        list.iter().map(move |e| (name, at(e)))
    }
    (of("started", &r.started, |e| e.at))
        .chain(of("rounds", &r.rounds, |e| e.at))
        .chain(of("returned", &r.returned, |e| e.at))
        .chain(of("halted", &r.halted, |e| e.at))
        .chain(of("done", &r.done, |e| e.at))
        .chain(of("held", &r.held, |e| e.at))
        .chain(of("finished", &r.finished, |e| e.at))
        .chain(of("abandoned", &r.abandoned, |e| e.at))
        .chain(of("put_in", &r.put_in, |e| e.at))
        .chain(of("hurried", &r.hurried, |e| e.at))
        .chain(of("written", &r.written, |e| e.at))
        .chain(of("questions", &r.questions, |e| e.at))
        .chain(of("answers", &r.answers, |e| e.at))
        .chain(of("exchange_releases", &r.exchange_releases, |e| e.at))
        .chain(of("let_go", &r.let_go, |e| e.at))
        .chain(of("pauses", &r.pauses, |e| e.at))
        .chain(of("owner_wait_withdrawals", &r.owner_wait_withdrawals, |e| e.at))
        .chain(of("cancels", &r.cancels, |at| *at))
        .chain(of("reopens", &r.reopens, |at| *at))
        .chain(of("outside_merges", &r.outside_merges, |e| e.at))
        .chain(of("releases", &r.releases, |at| *at))
        .chain(of("follows", &r.follows, |e| e.at))
        .chain(of("clears", &r.clears, |e| e.at))
        .chain(of("read_marks", &r.read_marks, |e| e.at))
        .chain(of("merge_sent", &r.merge_sent, |e| e.at))
        .chain(of("merge_settled", &r.merge_settled, |e| e.at))
        .chain(of("gathered", &r.gathered, |e| e.at))
        .chain(of("slot_holds", &r.slot_holds, |e| e.at))
        .chain(of("lot_checks", &r.lot_checks, |e| e.at))
        .collect()
}

/// The same records with every list, and the writes of every finished run, in the other order: the same entries at
/// the same places, as a store may give them back. Every field is named, so that a list added to the records is
/// reversed here too.
pub(super) fn reversed(r: &Records) -> Records {
    let mut r = r.clone();
    // Every entry is moved in place, through the one way to change an entry once added, which empties the index kept
    // of the records read before: they are read anew.
    r.change_in_place(|lists| {
        let Lists {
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
            exchange_releases,
            let_go,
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
        } = lists;
        started.reverse();
        rounds.reverse();
        returned.reverse();
        halted.reverse();
        done.reverse();
        held.reverse();
        finished.reverse();
        for f in finished.iter_mut() {
            f.writes.reverse();
        }
        abandoned.reverse();
        put_in.reverse();
        hurried.reverse();
        written.reverse();
        questions.reverse();
        answers.reverse();
        exchange_releases.reverse();
        let_go.reverse();
        pauses.reverse();
        owner_wait_withdrawals.reverse();
        cancels.reverse();
        reopens.reverse();
        outside_merges.reverse();
        releases.reverse();
        follows.reverse();
        clears.reverse();
        read_marks.reverse();
        merge_sent.reverse();
        merge_settled.reverse();
        gathered.reverse();
        call_progress.reverse();
        slot_holds.reverse();
        lot_checks.reverse();
    });
    r
}

#[test]
fn the_same_entries_listed_in_another_order_give_the_same_decision_at_every_place() {
    // A work whose lists each hold several entries: a writer and its judge going round once, the brief written again
    // while a round is under way, a pause and its letting on, a question asked twice and answered twice, and the
    // owner's word at the merge written no and then yes. The decision is a function of the entries and their places,
    // never of the order a list holds them in (principle decide-purely).
    let mut w = World::with_gate(vec![
        cell("a", &["brief", "opinions"], &["plan"]),
        cell("b", &["plan"], &["opinions"]),
    ]);
    w.person_writes("brief");
    w.run("a", &[("plan", Matters)]);
    w.run("b", &[("opinions", Matters)]);
    w.run("a", &[("plan", Matters)]);
    w.run("b", &[]);
    w.person_writes("brief");
    w.pause();
    w.resume();
    w.start("a");
    w.person_writes("brief");
    w.finish("a", &[("plan", DoesNotMatter)]);
    w.run("a", &[("plan", Matters)]);
    w.run("b", &[]);
    let first = w.questions("b", "why", true);
    w.answers("why", first, 1);
    let second = w.questions("b", "why", true);
    w.answers("why", second, 2);
    w.says("the merge may go", false);
    w.says("the merge may go", true);
    w.run("merge", &[]);
    assert_eq!(w.decide(), Decision::Ended(End::Merged));
    let last = w.tick().0;
    for place in 1..=last {
        let r = w.records.before(Seq(place));
        assert_eq!(
            decide::decide(&w.flow, &reversed(&r)),
            decide::decide(&w.flow, &r),
            "the records before place {place}, listed in the other order"
        );
    }
}

#[test]
fn the_records_before_a_place_hold_every_entry_of_every_kind_at_an_earlier_place_and_none_at_it_or_after() {
    let r = every_kind();
    // They are records a work can have.
    let mut w = World::with_gate(vec![cell("a", &["p", "words"], &["q"]), cell("b", &[], &[])]);
    w.records = r.clone();
    assert!(!matches!(w.decide(), Decision::Fault(_)), "{:?}", w.decide());
    let all = places(&r);
    assert_eq!(
        all.iter().map(|(_, at)| at.0).collect::<BTreeSet<_>>(),
        (1..=LAST).collect(),
        "each place holds one entry"
    );
    // Before the first place nothing was recorded; after the last, everything was, as it is.
    assert_eq!(r.before(Seq(1)), Records::default());
    assert_eq!(r.before(Seq(LAST + 1)), r);
    for place in 1..=LAST + 1 {
        let before = r.before(Seq(place));
        let expected: BTreeSet<_> = all.iter().filter(|(_, at)| at.0 < place).copied().collect();
        assert_eq!(places(&before), expected, "before place {place}");
        // What is kept of an entry is the entry as it was recorded.
        assert!(before.finished.iter().all(|f| r.finished.contains(f)));
        assert!(before.put_in.iter().all(|d| r.put_in.contains(d)));
    }
}
