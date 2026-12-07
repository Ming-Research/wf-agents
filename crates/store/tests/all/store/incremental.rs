//! Saving a work after each thing that happens keeps what saving it once at the end keeps; saving it again keeps
//! nothing more.

use super::*;

#[test]
fn a_work_saved_after_each_thing_that_happens_is_kept_as_one_saved_once_at_the_end() {
    let mut each = Driver::saved();
    history(&mut each);
    let mut once = Driver::new();
    history(&mut once);
    assert_eq!(once.work, each.work);

    let db = Db::new();
    let mut store = db.open();
    let work = first_work(&mut store);
    store.save(work, &once.work).expect("the work is saved");
    let saving = each.saving.as_ref().expect("saved after each event");
    assert_eq!(dump(&db.path), dump(&saving.db.path));
    assert_eq!(db.open().load(work), Ok(once.work.clone()));
}

#[test]
fn saving_a_work_the_store_holds_whole_keeps_nothing() {
    let mut d = Driver::new();
    history(&mut d);
    let db = Db::new();
    let mut store = db.open();
    let work = first_work(&mut store);
    store.save(work, &d.work).expect("the work is saved");
    let before = dump(&db.path);
    store.save(work, &d.work).expect("the work is saved again");
    assert_eq!(dump(&db.path), before);
}

#[test]
fn two_works_are_kept_apart() {
    let mut d = Driver::new();
    history(&mut d);
    let mut store = Store::in_memory().expect("the store opens");
    let earlier = first_work(&mut store);
    let (_, second) = store
        .add(
            &first("another", "2", &[]),
            "judged",
            Time(START),
            &Work::default(),
            Dependents::default(),
        )
        .expect("the item is added");
    store.save(earlier, &d.work).expect("the work is saved");
    assert_eq!(store.load(second), Ok(Work::default()));
    let mut short = Driver::new();
    short.wrote("request", Outsider::Person, None);
    store.save(second, &short.work).expect("the other work is saved");
    assert_eq!(store.load(earlier), Ok(d.work.clone()));
    assert_eq!(store.load(second), Ok(short.work.clone()));
}

// Keys that come out of their order across saves are each kept, the work being saved after each thing that happens and
// loaded back each time: the round of a run abandoned ends after the first round of a later run, so that what it took
// comes after a greater key, and two calls are answered in the reverse of the order they were made. A save writes what
// came after the key the store kept last, in the order the keys came. Fails where a save takes what comes after the
// greatest key the store holds, which leaves out a key that came after a greater one.
#[test]
fn keys_that_come_out_of_their_order_across_saves_are_each_kept() {
    let mut d = Driver::saved();
    d.wrote("request", Outsider::Person, None);
    let (abandoned, _) = d.under_way();
    d.on(Event::Cancelled { why: None });
    d.on(Event::Reopened {
        why: "wanted after all".into(),
    });
    d.on(Event::Resumed);
    let (later, _) = d.under_way();
    assert!(later > abandoned, "a later run is under way");
    d.end(hands_in(&[("text", None)]));
    // The stopped round of the run abandoned ends only now.
    let spent = d.spent();
    let came = hands_in(&[("text", None)]);
    d.on(Event::Returned {
        run: abandoned,
        came,
        spent,
    });
    let rounds: Vec<(RunId, usize)> = d.work.spent.in_order().map(|(round, _)| *round).collect();
    assert_eq!(
        rounds,
        [(later, 1), (abandoned, 1)],
        "what the rounds took, in the order it came"
    );

    // The judge asks for two calls, which are answered the last first.
    d.end(Came::asks(vec![tool("a"), tool("b")]));
    let calls: Vec<HaltId> = (pending(&d.flow, &d.work).into_iter())
        .filter_map(|e| match e {
            Effect::Halt { halt, .. } => Some(halt),
            _ => None,
        })
        .collect();
    assert_eq!(calls.len(), 2, "both calls are made");
    for call in calls.iter().rev() {
        let result = format!("the result of {}", call.0);
        d.on(Event::Done { halt: *call, result });
    }
    let answered: Vec<HaltId> = d.work.results.in_order().map(|(call, _)| *call).collect();
    assert_eq!(answered, [calls[1], calls[0]], "the results, in the order they came");
    let saving = d.saving.as_ref().expect("saved after each event");
    assert_eq!(saving.db.open().load(saving.work), Ok(d.work.clone()));
}
