//! Which works make the lot that has the turn of a project, as its works stand.

use super::*;

/// A work that holds the turn from this time, with the list written into it, where one was.
fn holds(number: u64, from: u64, list: Option<&[u64]>) -> Stands {
    Stands {
        number: WorkNumber(number),
        stood: Some(Stood::Holds { from: Time(from) }),
        list: list.map(numbers),
        anew: false,
        landed: false,
        listable: true,
        waits: false,
        put_first: false,
        leads_since: None,
    }
}

/// A work that has wanted the turn since this time, which its own pause passes over where `paused` says so.
fn wants(number: u64, since: u64, paused: bool) -> Stands {
    Stands {
        number: WorkNumber(number),
        stood: Some(Stood::Wants {
            since: Time(since),
            passed_over: paused,
        }),
        list: None,
        anew: false,
        landed: false,
        listable: true,
        waits: false,
        put_first: false,
        leads_since: None,
    }
}

fn numbers(list: &[u64]) -> Vec<WorkNumber> {
    list.iter().copied().map(WorkNumber).collect()
}

// With no work holding the turn, the works that have wanted it longest make the lot, as many as the project lets be in
// one, the lower number first where two began to want it at one time; with one a lot, that is the one work the turn went
// to before lots. Fails where the lot is longer than the most, takes a later wanter before an earlier one, or takes one
// that its own pause passes over.
#[test]
fn with_no_holder_the_works_that_have_wanted_the_turn_longest_make_the_lot() {
    let works = [
        wants(4, 300, false),
        wants(2, 100, false),
        wants(3, 100, false),
        wants(1, 50, true),
        wants(5, 200, false),
    ];
    assert_eq!(choose(&works, 3), Some(numbers(&[2, 3, 5])));
    assert_eq!(choose(&works, 1), Some(numbers(&[2])));
    assert_eq!(choose(&works, 9), Some(numbers(&[2, 3, 5, 4])));
    assert_eq!(choose(&[wants(1, 50, true)], 3), None);
    assert_eq!(choose(&[], 3), None);
}

// A lot whose works all hold the turn, have landed, or want it to begin their check stands as written, and a work that
// comes to want the turn meanwhile waits outside it, however long it has wanted it and however many the lot may hold.
// Fails where the newcomer is put into a lot that stands, which would begin its works' checks again.
#[test]
fn a_lot_that_stands_takes_in_no_work_that_comes_to_want_the_turn() {
    let lot: &[u64] = &[3, 1, 2];
    let mut landed = holds(1, 10, Some(lot));
    landed.stood = None;
    landed.landed = true;
    let mut to_begin = wants(2, 5, false);
    to_begin.list = Some(numbers(lot));
    let works = [holds(3, 10, Some(lot)), landed, to_begin, wants(9, 1, false)];
    assert_eq!(choose(&works, 5), Some(numbers(lot)));
    // A work that holds the turn alone, with no list written into it, as one that held it before lots, is a lot of one.
    assert_eq!(
        choose(&[holds(7, 10, None), wants(9, 1, false)], 3),
        Some(numbers(&[7]))
    );
}

// Where a work of the lot leaves it without landing (it was sent back or cancelled, as stands for none, or its own pause
// passes it over), the lot is made anew: the works of it that stay, in their order, then the works that have wanted the
// turn longest, up to the most. Fails where the work that left stays listed, the order of those that stay changes, or the
// lot is not filled up.
#[test]
fn a_lot_a_work_leaves_is_made_anew_of_those_that_stay_and_the_longest_waiting() {
    let lot: &[u64] = &[3, 1, 2];
    let mut left = holds(1, 10, Some(lot));
    left.stood = None;
    let works = [
        holds(3, 10, Some(lot)),
        left,
        holds(2, 10, Some(lot)),
        wants(8, 40, false),
        wants(9, 30, false),
    ];
    assert_eq!(choose(&works, 3), Some(numbers(&[3, 2, 9])));
    let mut paused = wants(1, 5, true);
    paused.list = Some(numbers(lot));
    let works = [
        holds(3, 10, Some(lot)),
        paused,
        holds(2, 10, Some(lot)),
        wants(8, 40, false),
    ];
    assert_eq!(choose(&works, 4), Some(numbers(&[3, 2, 8])));
}

// A work whose check left its lot, as it does not merge onto the works before it, waits for a list of its own: it is
// put in no lot while any work of the list it left holds the turn, and once none does it is listed by how long it has
// wanted the turn. Fails where it is put back with the works it did not merge onto, or never listed again.
#[test]
fn a_work_that_left_its_lot_is_listed_only_once_no_work_of_that_list_holds_the_turn() {
    let lot: &[u64] = &[1, 2, 3];
    let mut anew = wants(2, 5, false);
    anew.list = Some(numbers(lot));
    anew.anew = true;
    let works = [
        holds(1, 10, Some(lot)),
        anew.clone(),
        holds(3, 10, Some(lot)),
        wants(9, 50, false),
    ];
    assert_eq!(choose(&works, 3), Some(numbers(&[1, 3, 9])));
    // The work before it was sent back, and the one after it landed: none of its list holds the turn.
    let mut landed = holds(3, 10, Some(lot));
    landed.stood = None;
    landed.landed = true;
    let works = [anew, landed, wants(9, 50, false)];
    assert_eq!(choose(&works, 3), Some(numbers(&[2, 9])));
}

// Works that hold the turn and are not in the list of the first of them to hold it, as after a list was kept from them
// by a pause of the driver, are kept in the lot made anew, after those of the list, so that no work holds the turn
// outside the lot. Fails where a holder is left out of the lot.
#[test]
fn every_work_that_holds_the_turn_is_in_the_lot() {
    let works = [holds(1, 10, Some(&[1])), holds(2, 20, None), wants(3, 5, false)];
    assert_eq!(choose(&works, 3), Some(numbers(&[1, 2, 3])));
    assert_eq!(choose(&works, 1), Some(numbers(&[1, 2])));
}

// A work whose flow has no block of the lot cannot be listed with others, and takes the turn alone: where it has waited
// longest the lot is it alone, however many the project lets be in one; where another has waited longer, the lot is
// filled up to it and stops there, so that it keeps its place, and the works that came after it wait for it. Fails where
// it is put in a lot with others, whose checks would wait for a commit it never makes, or is passed over by later works.
#[test]
fn a_work_that_cannot_be_listed_takes_the_turn_alone_and_keeps_its_place() {
    let alone = |stands: Stands| Stands {
        listable: false,
        ..stands
    };
    let first = [alone(wants(1, 100, false)), wants(2, 200, false), wants(3, 300, false)];
    assert_eq!(choose(&first, 3), Some(numbers(&[1])));
    let between = [wants(1, 100, false), alone(wants(2, 200, false)), wants(3, 300, false)];
    assert_eq!(choose(&between, 3), Some(numbers(&[1])));
    // Once the work before it has landed, it holds the turn alone, and no other is put in with it.
    let holding = [alone(holds(2, 400, None)), wants(3, 300, false), wants(4, 500, false)];
    assert_eq!(choose(&holding, 3), Some(numbers(&[2])));
}

// The works before a lot's first failing one merge while that one and the work after it are in the lot still. As the
// failing one leaves, the list stands until the merges have ended, then lists the work after alone: a list written
// meanwhile names works that give its check no round (decision a-lot-is-a-datum-the-engine-writes). A work that leaves
// with an unanswered merge request of its own, as one the engine pauses, is listed out at once, so that the merge of
// those left does not wait for it (decision a-project-checks-and-merges-a-lot-at-a-time).
#[test]
fn a_list_stands_while_works_of_it_merge_unless_the_one_that_leaves_has_a_merge_request_of_its_own() {
    let lot: &[u64] = &[1, 2, 3, 4];
    let merging = |number| Stands {
        listable: false,
        ..holds(number, 10, Some(lot))
    };
    let left = |number| Stands {
        list: Some(numbers(lot)),
        ..wants(number, 5, true)
    };
    let after = holds(4, 10, Some(lot));
    let works = [merging(1), merging(2), left(3), after.clone()];
    assert_eq!(choose(&works, 4), Some(numbers(lot)));
    let landed = |number| Stands {
        stood: None,
        landed: true,
        ..holds(number, 10, Some(lot))
    };
    let works = [landed(1), landed(2), left(3), after];
    assert_eq!(choose(&works, 4), Some(numbers(&[4])));
    let paused = Stands {
        listable: false,
        ..left(2)
    };
    assert_eq!(choose(&[merging(1), paused], 4), Some(numbers(&[1])));
}

/// The same work, its item put first in the queue.
fn put_first(stands: Stands) -> Stands {
    Stands {
        put_first: true,
        ..stands
    }
}

// The works put first are let in ahead of those that have wanted the turn longer, among themselves in the order they
// came to want it, and the others fill the lot after them; one the engine paused is passed over though put first.
// Fails where the mark changes nothing, or a marked work keeps the others out of the lot.
#[test]
fn a_work_put_first_leads_the_lot_and_the_others_fill_it() {
    let works = [
        wants(1, 100, false),
        wants(2, 200, false),
        put_first(wants(3, 400, false)),
        put_first(wants(4, 300, false)),
        put_first(wants(5, 50, true)),
    ];
    assert_eq!(choose(&works, 3), Some(numbers(&[4, 3, 1])));
    assert_eq!(choose(&works, 1), Some(numbers(&[4])));
}

// A lot that holds the turn stands as written, whatever is put first meanwhile; made anew, it has the works put first
// ahead of those that stay. Fails where a mark rewrites a lot under its check, or the marked work goes last in the new
// list, to fail with a work before it.
#[test]
fn a_work_put_first_waits_for_the_lot_that_holds_the_turn_and_leads_the_next_list() {
    let standing = [
        holds(1, 10, Some(&[1, 2])),
        holds(2, 10, Some(&[1, 2])),
        put_first(wants(3, 300, false)),
    ];
    assert_eq!(choose(&standing, 3), Some(numbers(&[1, 2])));
    // The second left the lot, so that the list is made anew.
    let anew = [holds(1, 10, Some(&[1, 2])), put_first(wants(3, 300, false))];
    assert_eq!(choose(&anew, 3), Some(numbers(&[3, 1])));
    // A lot already as long as the project lets it be keeps its works, and the marked one leads the next.
    assert_eq!(choose(&anew, 1), Some(numbers(&[1])));
    assert_eq!(following(&standing, &numbers(&[1, 2]), 3), numbers(&[3]));
}

/// The same work, which reached the count that makes it lead at this time.
fn leads(reached: u64, stands: Stands) -> Stands {
    Stands {
        leads_since: Some(Time(reached)),
        ..stands
    }
}

// A work that leads is listed ahead of those that have wanted the turn longer, and the others fill the lot behind it up
// to the project's size. While it does not want the turn, or its own pause passes it over, it keeps no work from a lot.
// Fails where the lot holds it alone, or waits for it.
#[test]
fn a_work_that_leads_heads_the_lot_and_the_others_fill_it() {
    let leading = leads(50, wants(8, 400, false));
    let works = [wants(1, 100, false), wants(2, 200, false), leading.clone()];
    assert_eq!(choose(&works, 3), Some(numbers(&[8, 1, 2])));
    assert_eq!(choose(&works, 2), Some(numbers(&[8, 1])));
    let not_wanting = Stands {
        stood: None,
        ..leading.clone()
    };
    let paused = leads(50, wants(8, 400, true));
    for unfit in [not_wanting, paused] {
        let works = [wants(1, 100, false), wants(2, 200, false), unfit];
        assert_eq!(choose(&works, 3), Some(numbers(&[1, 2])));
    }
}

// A work put first by hand is listed ahead of one that leads, and of two that lead the one that reached the count first
// is listed first, whichever has waited longer. Fails where the order is by the time wanted, or the hand's mark does
// not come first.
#[test]
fn put_first_goes_ahead_of_leading_and_the_work_that_reached_the_count_first_ahead_of_the_other() {
    let works = [
        leads(90, wants(1, 100, false)),
        leads(80, wants(2, 300, false)),
        put_first(wants(3, 400, false)),
        wants(4, 50, false),
    ];
    assert_eq!(choose(&works, 4), Some(numbers(&[3, 2, 1, 4])));
}

// A lot that holds the turn stands as written though a work that leads arrives; that work heads the next, and a list
// made anew has it ahead of the works that stay. Fails where the lot under its check is rewritten, or the leading work
// is put behind them.
#[test]
fn a_work_that_leads_waits_for_the_lot_that_holds_the_turn_and_heads_the_next_list() {
    let lot: &[u64] = &[1, 2];
    let standing = [
        holds(1, 10, Some(lot)),
        holds(2, 10, Some(lot)),
        leads(50, wants(3, 300, false)),
        wants(4, 100, false),
    ];
    assert_eq!(choose(&standing, 3), Some(numbers(lot)));
    assert_eq!(following(&standing, &numbers(lot), 3), numbers(&[3, 4]));
    // The second left the lot, so that the list is made anew.
    let anew = [holds(1, 10, Some(lot)), leads(50, wants(3, 300, false))];
    assert_eq!(choose(&anew, 3), Some(numbers(&[3, 1])));
}
