//! The works that ended: the driver holds their records only while they are read (decision
//! `an-ended-works-records-are-held-only-while-read`), and what it says of all the works, or does to one, is the same
//! whether their records are held or not. Beside what is tested here, the harness lets go of the records of every
//! settled work before each change it makes ([`H::dm`]), so that every checked history of these tests reads them again.

use std::collections::BTreeMap;

use decide::Heard;
use decide::run::Failure;
use driver::attention::Line;
use driver::history::Sample;
use driver::judged::Judged;
use driver::timed::Tested;
use driver::{Asked, Limit, Listed, Outage};
use store::{Continues, ItemChange, Storage};
use work::talk::Who as Side;
use work::timed::{MachineName, NamedTest, Reading, Source, Test};

use super::happened::{before_messages, under};
use super::judged::{ends, policy};
use super::outage::{agents_rounds, fails, week};
use super::test_times::reading;
use super::*;

/// Every load of the store's works fails from here.
const NO_LOAD: Plan = Plan::Fail {
    op: Some(Op::Load),
    n: 1,
    on: true,
};

/// A work of the plain flow whose writer took `ms`, and which merged.
fn merged(h: &mut H, title: &str, ms: u64) -> (ItemNumber, WorkNumber) {
    let (item, work) = h.add_let_on(new_item(title, &[], "plain"));
    ends(h, work, ms, ms, hands_in(&[("text", None)]));
    let todos = h.hands_in(work, &[("merged", None)]);
    h.released(todos);
    assert_eq!(h.decision(work), Decision::Ended(End::Merged));
    (item, work)
}

/// A work of the plain flow cancelled while its writer's round was under way, which has let go of what it held.
fn cancelled(h: &mut H, title: &str) -> (ItemNumber, WorkNumber) {
    let (item, work) = h.add_let_on(new_item(title, &[], "plain"));
    h.changes(vec![(item, Asked::Cancel)]).expect("the item is cancelled");
    let todos = h.stops(work);
    h.released(todos);
    assert_eq!(h.decision(work), Decision::Ended(End::Cancelled));
    (item, work)
}

/// Keeps in the store this many works more, each with the records of this one, which ended, as `alter` changes them,
/// and opens the driver over them, so that a test that needs many ended works plays one: in the order they were added.
fn copied(h: &mut H, of: WorkNumber, count: usize, alter: impl Fn(usize, &mut work::Work)) -> Vec<WorkNumber> {
    let work = h.reader.load(of).expect("the work is read");
    h.driver = None;
    let mut store = h.db.open();
    let first = store::First {
        title: "a copy".to_string(),
        level: Some("1".to_string()),
        project: Some(PROJECT.to_string()),
        depends_on: Vec::new(),
        tags: Vec::new(),
        continues: None,
    };
    store.open_scope().expect("the scope opens");
    let copies = (0..count)
        .map(|n| {
            let mut copy = work.clone();
            alter(n, &mut copy);
            (store.add(&first, "plain", Time(h.clock), &copy, Default::default()))
                .expect("the copy is added")
                .1
        })
        .collect();
    store.commit_scope().expect("the scope is kept");
    drop(store);
    h.driver = Some(anew(h, policy()));
    copies
}

/// A driver opened anew on what the store holds.
fn anew(h: &mut H, policy: driver::Policy) -> driver::Driver {
    let (flows, slots, now) = (h.flows.clone(), h.slots.clone(), Time(h.clock + 1000));
    let (opened, calls) = open_with_policy(&h.db, Plan::Never, flows, slots, Some(policy), now);
    h.calls = calls;
    opened.expect("the driver opens").0
}

/// Lets go of the records of every settled work, as an engine that has gone on for long has.
fn let_go(h: &mut H) {
    h.driver.as_mut().expect("the driver is open").rest_with(0);
    assert_eq!(h.d().settled_whole(), 0, "the records of a settled work are still held");
}

/// What the driver says of all the works at once.
#[derive(Debug, PartialEq)]
struct OfAll {
    ends: Vec<(WorkNumber, Option<End>)>,
    judged: Judged,
    tested: Vec<Tested>,
    attention: Vec<Line>,
    outage: Option<Outage>,
    limits: BTreeMap<String, Limit>,
    unfinished: Vec<driver::WorkUse>,
    texts: driver::TextsLeft,
    working: BTreeMap<String, driver::Slots>,
    ended_at: Vec<(WorkNumber, Time)>,
}

impl OfAll {
    /// What it says at this time, which a round under way is judged as having gone on until.
    fn of(h: &H, now: Time) -> OfAll {
        let d = h.d();
        OfAll {
            ends: d
                .works()
                .map(|listed: Listed<'_>| (listed.head.number, listed.end))
                .collect(),
            judged: d.judged(None, now),
            tested: d.tested(),
            attention: d.attention().expect("the attention is read"),
            outage: d.outage(),
            limits: d.limits(),
            unfinished: d.unfinished(),
            texts: d.texts_left(),
            working: d.slots(),
            ended_at: d.settled_ended_since(Time(0)),
        }
    }
}

// Opening a store of works that ended, merged and cancelled, in a project whose architect watches what happens in it,
// so that the opening writes in one scope: each work is read from the store once, no more than one that ended is held
// at a time, and none once the driver has opened. None is read while the scope is open, in which the store holds the
// long texts of what it reads until the scope closes. Fails where the works are first all read and then let go of,
// where the opening reads an ended work again for what it says of all of them or reads one within its scope, or where
// one is still held.
#[test]
fn opening_reads_each_ended_work_once_and_holds_one_at_a_time_and_none_after() {
    let (mut h, top, _) = before_messages();
    h.checking = false;
    for n in 0..2 {
        let (item, work) = h.add(under(top, &format!("the item {n}"), "plain"));
        h.let_on(work);
        if n % 2 == 0 {
            h.through(work);
        } else {
            h.changes(vec![(item, Asked::Cancel)]).expect("the item is cancelled");
            let todos = h.stops(work);
            h.released(todos);
        }
    }
    let works = h.reader.works().expect("the works are read").len();
    h.driver = None;
    let (opened, calls) = open_with_policy(
        &h.db,
        Plan::Never,
        h.flows.clone(),
        h.slots.clone(),
        None,
        Time(h.clock + 1000),
    );
    let (driver, _) = opened.expect("the driver opens");
    let loads = |calls: &Calls| calls.ops.iter().filter(|op| **op == Op::Load).count();
    assert_eq!(
        loads(&calls.lock().expect("the calls")),
        works,
        "each work is read once"
    );
    {
        let calls = calls.lock().expect("the calls");
        assert!(calls.scopes.0 > 0, "the opening wrote in no scope");
        assert_eq!(calls.loaded_in_scope, 0, "a work was read while the scope was open");
    }
    assert_eq!(driver.works_loaded(), works as u64);
    assert_eq!(driver.most_settled_whole(), 1, "ended works were held together");
    assert_eq!(driver.settled_whole(), 0);
    assert_eq!(driver.works().filter(|listed| listed.end.is_some()).count(), 2);
    assert_eq!(
        loads(&calls.lock().expect("the calls")),
        works,
        "listing the works read one"
    );
}

// The records of the ended works read last are held up to the runs asked for, the latest whatever its size, and one
// that is held is not read from the store again. Each work here has two runs. Fails where nothing is let go of, where
// the ones read longest ago stay, or where the one just read is let go of.
#[test]
fn the_ended_works_read_last_are_held_up_to_the_runs_asked_for_and_the_latest_whatever_its_size() {
    let mut h = H::with_policy(vec![plain()], SLOTS, Some(policy));
    h.checking = false;
    let (_, first) = merged(&mut h, "the item", 10_000);
    let mut works = vec![first];
    works.extend(copied(&mut h, first, 3, |_, _| {}));
    let_go(&mut h);
    let held_after = |h: &mut H, runs: usize| {
        for work in &works {
            assert_eq!(
                h.d().work(*work).expect("the work is read").work.records.started.len(),
                2
            );
        }
        h.driver.as_mut().expect("the driver is open").rest_with(runs);
        let held = (h.d().settled_whole(), h.d().settled_runs());
        // The works held are those a read of which reads the store no more.
        let before = h.d().works_loaded();
        let again: Vec<bool> = (works.iter().rev())
            .take(held.0)
            .map(|work| h.d().work(*work).is_some() && h.d().works_loaded() == before)
            .collect();
        let_go(h);
        (held, again)
    };
    assert_eq!(held_after(&mut h, 5), ((2, 4), vec![true, true]));
    assert_eq!(held_after(&mut h, 4), ((2, 4), vec![true, true]));
    assert_eq!(
        held_after(&mut h, 1),
        ((1, 2), vec![true]),
        "the latest is held whatever its size"
    );
    assert_eq!(held_after(&mut h, 2_000), ((4, 8), vec![true; 4]));
    // What the engine asks for after each thing it takes holds them all here, far under its bound.
    for work in &works {
        h.d().work(*work).expect("the work is read");
    }
    h.driver.as_mut().expect("the driver is open").rest();
    assert_eq!(h.d().settled_whole(), 4);
}

// What the driver says of all the works, and what changes that concern no ended work do, read no ended work from the
// store and come out as while the records of all were held: here a work merged, one that goes on and one whose round
// failed at a usage limit and was then cancelled, whose failure still holds the agents' rounds of every work. Fails
// where a pass over the works asks for the records of one, or leaves one out whose records are not held.
#[test]
fn what_is_said_of_all_the_works_is_the_same_with_the_ended_ones_let_go_and_reads_none_of_them() {
    let mut h = H::with_policy(vec![plain()], SLOTS, Some(policy));
    h.checking = false;
    merged(&mut h, "one", 10_000);
    h.add_account("first");
    h.add_account("second");
    h.add_account_for("other", "codex");
    h.take_account("first");
    let (_, going) = h.add_let_on(new_item("two", &[], "plain"));
    let (item, limited) = h.add_let_on(new_item("three", &[], "plain"));
    h.ran_under(limited, "first");
    let resets = Time(h.clock + 3_600_000);
    fails(&mut h, limited, Failure::UsageLimit, Some(resets));
    let (_, todos) = h.changes(vec![(item, Asked::Cancel)]).expect("the item is cancelled");
    h.released(todos);
    assert_eq!(h.decision(limited), Decision::Ended(End::Cancelled));
    let at = Time(h.clock);
    let held = OfAll::of(&h, at);
    assert_eq!(held.outage.as_ref().expect("the wait stands").work, limited);
    assert!(!held.judged.rounds.is_empty() && !held.limits.is_empty());
    let_go(&mut h);
    let loaded = h.d().works_loaded();
    let reads = |h: &H, after: &str| {
        assert_eq!(h.d().works_loaded(), loaded, "an ended work was read {after}");
    };
    assert_eq!(OfAll::of(&h, at), held);
    reads(&h, "for what is said of all the works");
    // The work that goes on is refused a save and read from the store again, after which the shared wait is worked out
    // anew: the ended work's failure still stands.
    h.arm(Plan::Diverge { n: 1 });
    let now = h.now();
    let event = wrote("request", Outsider::Person, None);
    let refused = h
        .driver
        .as_mut()
        .expect("the driver is open")
        .happened(now, going, event);
    assert!(refused.is_err(), "the save is refused: {refused:?}");
    h.arm(Plan::Never);
    let outage = h.d().outage().expect("the wait stands after the refused save");
    assert_eq!((outage.work, outage.failure), (limited, Failure::UsageLimit));
    let_go(&mut h);
    reads(&h, "as a save of another work was refused");
    // The settings, the slots, the switches, and the accounts, one of another program among them.
    let now = h.now();
    let applied = driver::Applied {
        text: "second".to_string(),
        policy: Some(policy()),
        slots: slots_of(SLOTS + 1),
        children: None,
        root_level: None,
        run_pages: Default::default(),
    };
    (h.driver.as_mut().expect("the driver is open"))
        .apply_settings(now, applied)
        .expect("the settings are put in force");
    let_go(&mut h);
    reads(&h, "as the settings were put in force");
    h.set_slots(SLOTS);
    h.set_moving_on(false);
    h.set_moving_on(true);
    reads(&h, "as the owner changed the slots and a switch");
    for account in ["second", "other", "first"] {
        h.take_account(account);
        let_go(&mut h);
        OfAll::of(&h, at);
        reads(&h, "as another account was taken");
    }
    assert_eq!(
        OfAll::of(&h, at).judged,
        held.judged,
        "the judgments changed with the accounts and back"
    );
    // A ceiling set below what the account in use has used, which holds its rounds and looks for what may begin.
    let now = h.now();
    let driver = h.driver.as_mut().expect("the driver is open");
    let used = week(0.97, false, Time(now.0 + 3_600_000));
    (driver.observe_usage(now, "first", &[(now, used)])).expect("the reading is taken");
    let todos = (driver.set_usage_ceiling(now, "first", "seven_day", Some(95.0))).expect("the ceiling is set");
    assert_eq!(agents_rounds(&todos), vec![]);
    let hold = h.d().ceiling_hold("first").expect("the ceiling holds the account");
    assert_eq!((hold.reason.percent.as_str(), hold.since), ("95", now));
    reads(&h, "as a usage ceiling was set");
    // Worked out of every work's records, which this reads.
    assert!(h.d().outages_are_afresh());
}

// The history of a flow gives a round the same lines whether the records of the works that ended are held or not, and
// takes in what a work adds that is reopened and ends after its records were let go. The reference is the history made
// whole of the records themselves ([`Driver::history`]). Fails where a work let go leaves the history, or is counted
// twice as it is read again and changed.
#[test]
fn the_history_of_a_flow_keeps_the_rounds_of_the_works_let_go_once_each() {
    let mut h = H::with_policy(vec![plain()], SLOTS, Some(policy));
    h.checking = false;
    let flow = plain();
    let write = (flow.cells.iter().find(|cell| cell.id.as_str() == "write")).expect("the writer");
    let lines = |h: &H, work: WorkNumber| format!("{:?}", h.d().lines(work, write));
    let took = |samples: &[Sample]| samples.len();
    // Two rounds of it are sent back, and it is cancelled in the next.
    let (item, work) = h.add_let_on(new_item("the item", &[], "plain"));
    for ms in [10_000, 20_000] {
        ends(&mut h, work, ms, ms, writes_unasked("text"));
    }
    h.changes(vec![(item, Asked::Cancel)]).expect("the item is cancelled");
    let todos = h.stops(work);
    h.released(todos);
    let held = (lines(&h, work), took(&h.d().history("plain")));
    let_go(&mut h);
    let loaded = h.d().works_loaded();
    assert_eq!(lines(&h, work), held.0);
    assert_eq!(h.d().works_loaded(), loaded, "the lines of a round read an ended work");
    assert_eq!(took(&h.d().history("plain")), held.1);
    // It is reopened after it was let go, and ends again: each round is in the history once.
    let (changed, _) = h.changes(vec![(item, Asked::Reopen)]).expect("the item is reopened");
    assert_eq!(changed, [true]);
    ends(&mut h, work, 80_000, 80_000, hands_in(&[("text", None)]));
    let todos = h.hands_in(work, &[("merged", None)]);
    h.released(todos);
    let_go(&mut h);
    let after = lines(&h, work);
    assert_ne!(after, held.0);
    h.driver = Some(anew(&mut h, policy()));
    assert_eq!(lines(&h, work), after, "the history kept is not the one made whole");
}

/// A run of the full workflow in which one test took `ms` on the machine `m`.
fn full_run(asking: u64, ms: u64) -> Reading {
    Reading {
        source: Source::Full,
        workflow: "ci.yml".to_string(),
        tests: vec![Test {
            test: NamedTest::of("driver", "a"),
            passed: true,
            millis: Some(ms),
            over_line: false,
            machine: Some(MachineName::of("m")),
        }],
        ..reading(&format!("run/{asking}/round/1"))
    }
}

/// The policy of [`policy`], judging by as many values as need the times of the latest 23 checks of a machine.
fn by_more() -> driver::Policy {
    driver::Policy {
        samples: 21,
        ..policy()
    }
}

// The history of the merged checks once a check of an old and of a recent merged work was replaced by a later one, and
// once more values are judged by, has each check once, and the driver reads from the store for it the works named and
// those whose tests' times are wanted again alone. What it then says is held to a history made whole beside it
// (`a_history_with_a_check_taken_out_or_replaced_or_judged_by_more_is_the_one_made_whole`). Here of 24 merged works
// the times of the latest 21 are kept, and 21 values want two more. Fails where a check replaced counts twice, where a
// check that is compared again has no times, or where the history is made of every work again.
#[test]
fn the_merged_checks_replaced_or_judged_by_more_read_only_the_works_they_want() {
    let mut h = H::with_policy(vec![plain()], SLOTS, Some(policy));
    h.checking = false;
    let (_, work) = h.add_let_on(new_item("the item", &[], "plain"));
    ends(&mut h, work, 10_000, 10_000, hands_in(&[("text", None)]));
    let reading = full_run(1, 1_000);
    h.on(work, Event::Timed { reading });
    let todos = h.hands_in(work, &[("merged", None)]);
    h.released(todos);
    let mut works = vec![work];
    works.extend(copied(&mut h, work, 23, |n, copy| {
        let at = copy.timed.last().expect("the work has a reading").at;
        copy.timed = Default::default();
        let reading = full_run(1, 1_010 + 10 * n as u64);
        copy.timed.push(work::Timed { at, reading });
    }));
    let_go(&mut h);
    let loaded = h.d().works_loaded();
    let before = h.d().tested();
    assert_eq!(before.iter().map(|tested| tested.checks).collect::<Vec<_>>(), [24]);
    for (n, work) in [(31, works[0]), (32, works[20])] {
        let reading = full_run(n, 9_000);
        h.on(work, Event::Timed { reading });
    }
    let replaced = h.d().tested();
    assert_ne!(replaced, before);
    assert_eq!(replaced[0].checks, 24, "a check replaced is counted twice");
    let_go(&mut h);
    assert_eq!(h.d().works_loaded(), loaded + 2, "a work that is not named was read");
    let now = h.now();
    let applied = driver::Applied {
        text: "more".to_string(),
        policy: Some(by_more()),
        slots: slots_of(SLOTS),
        children: None,
        root_level: None,
        run_pages: Default::default(),
    };
    (h.driver.as_mut().expect("the driver is open"))
        .apply_settings(now, applied)
        .expect("the settings are put in force");
    let more = h.d().tested();
    assert_eq!(
        h.d().works_loaded(),
        loaded + 4,
        "not the two works whose times are wanted again"
    );
    assert_eq!(h.d().tested(), more);
    assert_eq!(h.d().works_loaded(), loaded + 4, "a second ask read a work again");
    assert_eq!(more[0].checks, 24);
}

// Works let go are read again to be changed: one cancelled is reopened, one merged is followed, talked in and marked
// read and unread, and each change is there after the driver opens again. Fails where a change is made to what is left
// of the work alone, or is not saved.
#[test]
fn a_work_let_go_is_reopened_followed_talked_in_and_marked_and_keeps_it() {
    let mut h = H::new();
    h.checking = false;
    let (_, done) = merged(&mut h, "merged", 10_000);
    let (item, over) = cancelled(&mut h, "cancelled");
    let_go(&mut h);
    let (changed, todos) = h.changes(vec![(item, Asked::Reopen)]).expect("the item is reopened");
    assert_eq!(changed, [true]);
    assert_eq!(rounds(&todos), [(over, "write".to_string(), 1)]);
    let followed = Event::Followed {
        added: false,
        why: Some("I want to watch it.".to_string()),
    };
    let talked = |who: Side, after: u64, text: &str| Event::Talked {
        to: match who {
            Side::Owner => Side::Architect,
            _ => Side::Owner,
        },
        who,
        after,
        text: text.to_string(),
    };
    let marked = |read: bool| Event::Marked {
        of: Heard::Talk { n: 2 },
        read,
    };
    for event in [
        followed,
        talked(Side::Owner, 0, "Why did it merge?"),
        talked(Side::Architect, 1, "Its checks passed."),
        marked(true),
        marked(false),
    ] {
        let_go(&mut h);
        h.on(done, event);
    }
    let said = |h: &H| {
        let kept = h.d().work(done).expect("the work is read").work;
        let talk: Vec<String> = kept.talked.iter().map(|talk| talk.text.clone()).collect();
        (talk, kept.records.follows.len(), kept.records.read_marks.len())
    };
    let before = said(&h);
    assert_eq!(before.0, ["Why did it merge?", "Its checks passed."]);
    assert_eq!((before.1, before.2), (1, 2));
    h.reopen();
    assert_eq!(said(&h), before);
    assert_eq!(
        h.d().work(over).expect("the work is read").work.records.reopens.len(),
        1
    );
}

// What an item continues is refused to change once its work's branch was made, also where the work was cancelled since
// and its records let go, and the item is reopened by the same act. Fails where a work whose records are not held is
// taken for one that made no branch.
#[test]
fn what_an_item_continues_is_judged_of_a_work_let_go_as_of_one_held() {
    let mut h = H::with(vec![placing()]);
    h.checking = false;
    let (item, work) = h.add_let_on(new_item("a", &[], "placing"));
    let todos = h.hands_in(work, &[("place", None)]);
    assert_eq!(rounds(&todos), [(work, "merge".to_string(), 1)]);
    // The merge fails before it asked anything of the host, so that the item can be cancelled.
    fails(&mut h, work, Failure::Other, None);
    let (_, todos) = h.changes(vec![(item, Asked::Cancel)]).expect("the item is cancelled");
    h.released(todos);
    assert_eq!(h.decision(work), Decision::Ended(End::Cancelled));
    let_go(&mut h);
    let now = h.now();
    let to = ItemChange::Continues(Some(Continues::Pull(7)));
    let asked = vec![(item, Asked::Reopen), (item, Asked::Item(to))];
    let refused = (h.driver.as_mut().expect("the driver is open"))
        .change(now, Some("the planner says why"), &work::Actor::Owner, asked)
        .map(drop);
    let Err(Failed::NotChanged { refused, .. }) = refused else {
        panic!("the change is refused: {refused:?}");
    };
    assert!(format!("{refused:?}").contains("Placed"), "{refused:?}");
}

// A work that ended and whose records can no longer be read from the store is said to be unreadable, with why, to
// whoever reads it or changes it, and nothing else stops: the other works go on, what is said of all the works is as
// it was, and the work is read again once the store gives it. Fails where it is taken for a work that did nothing or
// for no work, where what could not be read before a read is charged to it, or where the driver stops.
#[test]
fn an_ended_work_that_cannot_be_read_again_is_said_to_be_so_and_everything_else_goes_on() {
    let mut h = H::with_policy(vec![plain()], SLOTS, Some(policy));
    h.checking = false;
    let (item, lost) = cancelled(&mut h, "lost");
    let (_, going) = h.add_let_on(new_item("going", &[], "plain"));
    let at = Time(h.clock);
    let held = OfAll::of(&h, at);
    let_go(&mut h);
    assert!(h.d().take_unread().is_empty());
    h.arm(NO_LOAD);
    assert!(h.d().work(lost).is_none());
    // A read after it is not charged with it, and a read that asks for it is.
    let read = |work| h.d().reading(|| h.d().work(work).is_some());
    assert_eq!(
        read(going),
        Ok(true),
        "a read was refused for a work it did not ask for"
    );
    let fault = Fault::Store(failure());
    assert_eq!(read(lost), Err(Failed::Unreadable { work: lost, fault }));
    let unread = h.d().take_unread();
    assert_eq!(
        unread.into_iter().collect::<Vec<_>>(),
        [(lost, Fault::Store(failure()))]
    );
    assert!(h.d().take_unread().is_empty(), "it is said once for each read");
    // It is still listed, by its brief.
    let listed = h.d().work_listed(lost).expect("the work is listed");
    assert_eq!((listed.item.number, listed.end), (item, Some(End::Cancelled)));
    assert_eq!(OfAll::of(&h, at), held);
    let now = h.now();
    let event = Event::Followed {
        added: false,
        why: None,
    };
    let before = dump(&h.db.path);
    let refused = h
        .driver
        .as_mut()
        .expect("the driver is open")
        .happened(now, lost, event);
    let Err(Failed::Unreadable { work, fault }) = refused else {
        panic!("the change is refused as the work cannot be read: {refused:?}");
    };
    assert_eq!((work, fault), (lost, Fault::Store(failure())));
    let asked = vec![(item, Asked::Reopen)];
    let refused = (h.driver.as_mut().expect("the driver is open"))
        .change(now, Some("the planner says why"), &work::Actor::Owner, asked)
        .map(drop);
    assert!(
        matches!(&refused, Err(Failed::Unreadable { work, .. }) if *work == lost),
        "{refused:?}"
    );
    assert_eq!(dump(&h.db.path), before, "a refused change was kept");
    // The other work goes on to its end.
    h.hands_in(going, &[("text", None)]);
    let todos = h.hands_in(going, &[("merged", None)]);
    h.released(todos);
    assert_eq!(h.d().fault(), None);
    h.arm(Plan::Never);
    assert!(h.d().work(lost).is_some(), "the work is read once the store gives it");
    let (changed, _) = h.changes(vec![(item, Asked::Reopen)]).expect("the item is reopened");
    assert_eq!(changed, [true]);
}
