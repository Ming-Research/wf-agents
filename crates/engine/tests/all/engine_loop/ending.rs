//! A work that has ended is given nothing more, whatever happens to it afterwards, but to let go of what it holds
//! outside the engine: once, as it ends with nothing of it under way, and again only where it is not said to be done.

use super::*;

const MERGED: Effect = Effect::Release {
    end: decide::End::Merged,
};
const CANCELLED: Effect = Effect::Release {
    end: decide::End::Cancelled,
};

fn merged() -> W {
    let (mut w, write, _) = W::requested();
    w.lets_merge();
    let judge = round(&w.returns(write, hands_in(&[("text", None)]))).0;
    let merge = round(&w.returns(judge, hands_in(&[("verdict", Some("yes"))]))).0;
    assert_eq!(w.returns(merge, hands_in(&[("merged", None)])), vec![MERGED]);
    w
}

#[test]
fn as_the_merge_finishes_what_the_work_holds_is_let_go_and_nothing_more_is_given() {
    let mut w = merged();
    assert_eq!(pending(&w.flow, &w.work), vec![MERGED]);
    // A person's block written to it is read by no cell, ever: it is refused.
    let merged = Refused::HasEnded(decide::End::Merged);
    assert_eq!(w.refused(wrote("request", Outsider::Person, true, None)), merged);
    assert_eq!(w.refused(wrote("opinions", Outsider::Person, true, None)), merged);
    assert_eq!(
        w.refused(Event::LetGo { cell: "write".into() }),
        Refused::NotAtItsLimit("write".into())
    );
    assert_eq!(w.on(Event::Look), vec![]);
    assert_eq!(
        pending(&w.flow, &w.work),
        vec![MERGED],
        "it is to be done until it is said done"
    );
    assert_eq!(w.on(Event::Released), vec![]);
    assert!(w.work.records.released().is_some());
    assert_eq!(pending(&w.flow, &w.work), vec![]);
}

#[test]
fn letting_go_said_twice_is_kept_once() {
    let mut w = merged();
    w.on(Event::Released);
    let before = w.work.clone();
    assert_eq!(w.on(Event::Released), vec![]);
    assert_eq!(w.work, before);
}

#[test]
fn a_work_that_has_not_ended_has_nothing_to_let_go() {
    let (mut w, ..) = W::requested();
    let before = w.work.clone();
    assert_eq!(
        handle(&w.flow, &mut w.work, Time(99).into(), Event::Released),
        Err(Refused::NotToRelease)
    );
    assert_eq!(w.work, before);
}

#[test]
fn what_could_not_be_let_go_pauses_the_ended_work_saying_why_and_letting_it_on_tries_again() {
    let mut w = merged();
    let why = "the worktree is locked".to_string();
    assert_eq!(w.on(Event::NotReleased { why: why.clone() }), vec![]);
    let pause = decide::pause(&w.work.records).expect("the work is paused");
    // Said in the words beside the flows, with what the act said after a colon.
    let said = format!("Letting go of what the work held failed. The cause: {why}.");
    assert_eq!((pause.by, pause.why.as_deref()), (Pauser::Engine, Some(said.as_str())));
    assert_eq!(pending(&w.flow, &w.work), vec![], "it waits for the owner");
    assert_eq!(w.on(Event::Look), vec![]);
    assert_eq!(w.on(Event::Resumed), vec![MERGED], "let on, it is tried again");
    assert_eq!(w.on(Event::Released), vec![]);
    assert!(w.work.records.released().is_some());
}

#[test]
fn a_work_paused_as_it_was_cancelled_lets_go_all_the_same() {
    let (mut w, write, _) = W::requested();
    w.on(Event::Paused {
        by: Pauser::Person,
        why: None,
        waits_for: Vec::new(),
        batch: None,
        waits_on_owner: false,
    });
    w.on(Event::Cancelled { why: None });
    assert_eq!(w.returns(write, hands_in(&[("text", None)])), vec![CANCELLED]);
}

#[test]
fn what_holds_back_nothing_of_a_work_whose_round_is_being_stopped_is_not_added_and_it_lets_go_once_the_round_ended() {
    let (mut w, write, _) = W::requested();
    assert_eq!(w.on(Event::Cancelled { why: None }), vec![Effect::Stop { run: write }]);
    let before = w.work.clone();
    // The engine's pause adds nothing, so that it is not read, once the work has ended, as its letting go failing.
    let engine = Event::Paused {
        by: Pauser::Engine,
        why: Some("A round failed.".to_string()),
        waits_for: Vec::new(),
        batch: None,
        waits_on_owner: false,
    };
    assert_eq!(w.on(engine), vec![]);
    assert_eq!(w.work, before);
    // The owner's pause of it is refused, as of a work that has ended.
    let owner = Event::Paused {
        by: Pauser::Person,
        why: None,
        waits_for: Vec::new(),
        batch: None,
        waits_on_owner: false,
    };
    assert_eq!(w.refused(owner), Refused::HasEnded(decide::End::Cancelled));
    assert_eq!(w.returns(write, hands_in(&[("text", None)])), vec![CANCELLED]);
    assert!(decide::pause(&w.work.records).is_none());
}

#[test]
fn a_cancel_after_the_merge_gives_nothing_and_the_work_has_merged() {
    let mut w = merged();
    assert_eq!(w.on(Event::Cancelled { why: None }), vec![]);
    assert_eq!(w.decision(), decide::Decision::Ended(decide::End::Merged));
}

#[test]
fn after_a_cancel_nothing_more_is_given_but_letting_go_once_the_stopped_round_ended() {
    let (mut w, write, _) = W::requested();
    // The round under way may be working in the worktree: nothing is let go before it has ended.
    assert_eq!(w.on(Event::Cancelled { why: None }), vec![Effect::Stop { run: write }]);
    assert_eq!(w.returns(write, hands_in(&[("text", None)])), vec![CANCELLED]);
    assert_eq!(w.work.records.finished, vec![]);
    assert_eq!(w.on(wrote("request", Outsider::Person, true, None)), vec![]);
    assert_eq!(w.on(Event::Look), vec![]);
    assert_eq!(pending(&w.flow, &w.work), vec![CANCELLED]);
}

#[test]
fn a_cancelled_work_lets_go_once_its_calls_are_withdrawn() {
    let (mut w, write, _) = W::requested();
    let call = calls_of(&w.returns(write, Came::asks(vec![tool("a")])))[0].0;
    // A tool may be working in the worktree until its call has its result.
    assert_eq!(
        w.on(Event::Cancelled { why: None }),
        vec![Effect::Withdraw { halt: call }]
    );
    assert_eq!(w.done(call), vec![CANCELLED]);
}

/// The records of a work the owner wrote two requests to, and paused and let on this many times, then cancelled, whose
/// letting go failed, and which the owner let on; then let go, reopened, paused and let on by the owner, cancelled
/// again, and whose letting go failed again: each entry at a place of its own, in the order of their places.
fn let_go_after(pauses: u64) -> decide::Records {
    let mut r = decide::Records::default();
    let mut at = 0;
    let mut next = || {
        at += 1;
        Seq(at)
    };
    let pause = |paused: bool, by: Pauser, at: Seq| decide::Pause {
        paused,
        at,
        by,
        why: None,
        waits_for: Vec::new(),
        batch: None,
        waits_on_owner: false,
    };
    for _ in 0..2 {
        r.push_written(decide::Written {
            block: "request".into(),
            by: Outsider::Person,
            matters: true,
            value: None,
            said_to: None,
            exchange: None,
            empty: false,
            at: next(),
        });
    }
    for _ in 0..pauses {
        r.push_pauses(pause(true, Pauser::Person, next()));
        r.push_pauses(pause(false, Pauser::Person, next()));
    }
    r.push_cancels(next());
    r.push_pauses(pause(true, Pauser::Engine, next()));
    r.push_pauses(pause(false, Pauser::Person, next()));
    r.push_releases(next());
    r.push_reopens(next());
    r.push_pauses(pause(true, Pauser::Person, next()));
    r.push_pauses(pause(false, Pauser::Person, next()));
    r.push_cancels(next());
    r.push_pauses(pause(true, Pauser::Engine, next()));
    r
}

/// Whether what the work on these records holds is let go, the work having ended where the walk reads that it has, with
/// how many entries the engine read to say so, once the index kept of the records has been brought up to them.
fn lets_go(records: &decide::Records) -> (bool, u64) {
    let end = decide::ended(&[], records);
    let work = Work {
        records: records.clone(),
        ..Work::default()
    };
    engine::letting_go_after(end, &work);
    let before = decide::entries_read();
    let lets = engine::letting_go_after(end, &work);
    (lets, decide::entries_read() - before)
}

// Whether the work lets go, read as its records stood before each place, is what the same entries give with the
// person's two writes listed in the other order, which the engine reads of every pause, cancel, reopen and release, as
// it reads records not in the order of their places: it lets go once cancelled, not while its failure to let go waits
// for the owner, again once let on, not once let go until it ends again, and not once its second failure waits. Fails
// where the pauses after the end alone, or the last release and reopen, give another answer than every one of them.
#[test]
fn whether_an_ended_work_lets_go_is_read_of_its_last_entries_as_of_every_entry_at_every_place() {
    let full = let_go_after(2);
    assert!(full.orderly(), "the records went on in order");
    let mut lets = Vec::new();
    for place in 0..=full.next_place().0 {
        let r = full.before(Seq(place));
        let mut whole = r.clone();
        whole.change_in_place(|lists| lists.written.reverse());
        assert_eq!(place < 3, whole.orderly(), "read of every entry from place 3 on");
        let (read, _) = lets_go(&r);
        assert_eq!(read, lets_go(&whole).0, "whether it lets go before place {place}");
        lets.push(read);
    }
    // Not before the first cancel; let go after each cancel, and again once let on after the first failure.
    let expected = [false; 8]
        .into_iter()
        .chain([true, false, true, false, false, false, false, true, false]);
    assert_eq!(lets, expected.collect::<Vec<_>>());
}

/// How many entries the engine reads to say whether the work lets go ([`lets_go`]), of the records of a work paused and
/// let on this many times before it ended ([`let_go_after`]): as they stand, and once the owner lets it on after its
/// second failure.
fn read_to_let_go(pauses: u64) -> [(bool, u64); 2] {
    let mut r = let_go_after(pauses);
    let failed = lets_go(&r);
    let at = r.next_place();
    r.push_pauses(decide::Pause {
        paused: false,
        at,
        by: Pauser::Person,
        why: None,
        waits_for: Vec::new(),
        batch: None,
        waits_on_owner: false,
    });
    [failed, lets_go(&r)]
}

// Whether a work lets go reads as many entries after twenty pauses before its end as after ten, whether its failure to
// let go waits for the owner or the owner let it on. Fails where the pauses are read back past the end, or the cancels,
// reopens or releases read whole.
#[test]
fn whether_an_ended_work_lets_go_reads_as_many_entries_after_twenty_pauses_as_after_ten() {
    let short = read_to_let_go(10);
    let long = read_to_let_go(20);
    assert_eq!(
        short.map(|(lets, _)| lets),
        [false, true],
        "it waits for the owner, then lets go"
    );
    assert!(short.iter().all(|(_, read)| *read > 0), "the engine read nothing");
    assert_eq!(long, short, "entries read after twenty pauses and after ten");
}
