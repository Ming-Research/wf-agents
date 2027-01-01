//! The limit of ways round: one cell's sends back in a row, each a run of it that wrote what runs the cell, with no
//! run of it that passed between them.

use super::*;

/// The implementation, a review and an audit, which each write their own opinions for it; the implementation ran once.
/// The walk goes through the cells from the first, so that the implementation answers the review's opinions before the
/// audit judges.
fn audited(limit: u32) -> World {
    let cells = vec![
        with_limit(limit, cell("implement", &["plan", "opinions", "notes"], &["code"])),
        cell("review", &["code"], &["opinions"]),
        cell("audit", &["code"], &["notes"]),
    ];
    let mut w = World::with_gate(cells);
    w.person_writes("plan");
    w.run("implement", &[("code", Matters)]);
    w
}

#[test]
fn a_cell_that_sent_another_back_as_many_times_in_a_row_as_its_limit_makes_the_work_wait_for_the_owner() {
    let (mut w, ..) = judged();
    for _ in 0..2 {
        send_back(&mut w);
    }
    w.run("review", &[("opinions", Matters)]);
    at_limit(&w, 3);
    w.let_go("implement");
    assert_eq!(
        reasons(&w.decide()),
        ("implement".into(), vec![("opinions".into(), true)])
    );
}

// Decision every-way-round-has-a-limit: new content of the work's branch handed in by the cell sent back starts the
// count anew; an answer in words alone, a version that changes nothing in meaning, and content that another cell handed
// in or that came from outside do not.
#[test]
fn new_branch_content_of_the_cell_sent_back_starts_the_count_anew() {
    let (mut w, ..) = judged();
    w.branch_content("code");
    for _ in 0..4 {
        send_back(&mut w);
    }
    w.run("review", &[("opinions", Matters)]);
    assert_eq!(
        reasons(&w.decide()),
        ("implement".into(), vec![("opinions".into(), true)]),
        "each send back met new content"
    );
}

#[test]
fn branch_content_another_cell_handed_in_starts_no_count_anew() {
    let cells = vec![
        cell("implement", &["plan", "opinions"], &["code", "reply"]),
        cell("test", &["reply"], &["code"]),
        cell("review", &["code", "reply"], &["opinions"]),
    ];
    let mut w = World::with_gate(cells);
    w.branch_content("code");
    w.person_writes("plan");
    w.run("implement", &[("code", Matters), ("reply", Matters)]);
    w.run("test", &[("code", Matters)]);
    w.run("review", &[("opinions", Matters)]);
    for _ in 0..2 {
        w.run("implement", &[("reply", Matters)]);
        w.run("test", &[("code", Matters)]);
        w.run("review", &[("opinions", Matters)]);
    }
    at_limit(&w, 3);
}

#[test]
fn answers_that_change_no_content_of_the_branch_still_reach_the_limit() {
    let cells = vec![
        cell("implement", &["plan", "opinions"], &["code", "reply"]),
        cell("review", &["code", "reply"], &["opinions"]),
    ];
    let mut w = World::with_gate(cells);
    w.branch_content("code");
    w.person_writes("plan");
    w.run("implement", &[("code", Matters)]);
    w.run("review", &[("opinions", Matters)]);
    w.run("implement", &[("reply", Matters)]);
    w.run("review", &[("opinions", Matters)]);
    w.run("implement", &[("reply", Matters), ("code", DoesNotMatter)]);
    w.outside_writes("code");
    w.run("review", &[("opinions", Matters)]);
    at_limit(&w, 3);
}

#[test]
fn the_count_starts_at_the_latest_new_content_and_not_before() {
    let cells = vec![
        cell("implement", &["plan", "opinions"], &["code", "reply"]),
        cell("review", &["code", "reply"], &["opinions"]),
    ];
    let mut w = World::with_gate(cells);
    w.branch_content("code");
    w.person_writes("plan");
    w.run("implement", &[("code", Matters)]);
    w.run("review", &[("opinions", Matters)]);
    w.run("implement", &[("code", Matters)]);
    for _ in 0..2 {
        w.run("review", &[("opinions", Matters)]);
        w.run("implement", &[("reply", Matters)]);
    }
    w.run("review", &[("opinions", Matters)]);
    at_limit(&w, 3);
}

#[test]
fn a_pass_of_a_cell_starts_its_count_anew_and_the_cells_counts_are_apart() {
    let mut w = audited(2);
    // The review says no; the implementation answers; the review passes and the audit says no; the implementation
    // answers; the review says no again: its row is one, since it passed between, and the audit has not said no twice.
    w.run("review", &[("opinions", Matters)]);
    w.run("implement", &[("code", Matters)]);
    w.run("review", &[]);
    w.run("audit", &[("notes", Matters)]);
    w.run("implement", &[("code", Matters)]);
    w.run("review", &[("opinions", Matters)]);
    w.run("implement", &[("code", Matters)]);
    // The audit says no a second time in a row, of the two runs it has had: the work waits, naming it.
    w.run("review", &[]);
    w.run("audit", &[("notes", Matters)]);
    assert_eq!(
        w.decide(),
        wait(
            "implement",
            vec![Waited::Limit {
                runs: 2,
                by: "audit".into()
            }]
        )
    );
}

/// The implementation, skipped, while an audit and a review each say no, in every one of these rounds, to the code a
/// person writes, the audit missing the round named; then the implementation applies again with both their opinions
/// new. The audit comes first of the two in the flow.
fn said_no_while_skipped(rounds: usize, audit_misses: Option<usize>) -> World {
    let cells = vec![
        with_limit(
            3,
            on_test(
                "implementing",
                cell("implement", &["brief", "opinions", "notes"], &["code"]),
            ),
        ),
        on_test("auditing", cell("audit", &["code"], &["notes"])),
        cell("review", &["code"], &["opinions"]),
    ];
    let mut w = World::with_gate(cells);
    w.person_writes("brief");
    w.run("implement", &[("code", Matters)]);
    w.says("implementing", false);
    for round in 0..rounds {
        let audits = audit_misses != Some(round);
        w.says("auditing", audits);
        w.person_writes("code");
        if audits {
            w.run("audit", &[("notes", Matters)]);
        }
        w.run("review", &[("opinions", Matters)]);
    }
    w.says("implementing", true);
    w
}

#[test]
fn of_several_cells_at_the_limit_the_one_with_the_longest_row_is_named_and_the_earlier_one_where_they_tie() {
    // Three rounds each: both rows are as long as the limit, and the audit is the first in the flow.
    let tie = wait(
        "implement",
        vec![Waited::Limit {
            runs: 3,
            by: "audit".into(),
        }],
    );
    assert_eq!(said_no_while_skipped(3, None).decide(), tie);
    // Four rounds, the audit missing one: the review's row is four and the audit's three, and the review is named.
    let longest = wait(
        "implement",
        vec![Waited::Limit {
            runs: 4,
            by: "review".into(),
        }],
    );
    assert_eq!(said_no_while_skipped(4, Some(2)).decide(), longest);
}

#[test]
fn a_run_of_the_sender_that_dealt_with_nothing_is_passed_over() {
    let (mut w, ..) = judged();
    w.run("review", &[("opinions", Matters)]);
    w.run("implement", &[("code", Matters)]);
    w.start("review");
    w.finish_dealing("review", &[], &[]);
    w.run("review", &[("opinions", Matters)]);
    w.run("implement", &[("code", Matters)]);
    w.run("review", &[("opinions", Matters)]);
    at_limit(&w, 3);
}

#[test]
fn letting_a_cell_go_on_starts_its_count_anew() {
    let (mut w, ..) = judged();
    for _ in 0..2 {
        send_back(&mut w);
    }
    w.run("review", &[("opinions", Matters)]);
    w.let_go("implement");
    w.run("implement", &[("code", Matters)]);
    for _ in 0..2 {
        send_back(&mut w);
    }
    w.run("review", &[("opinions", Matters)]);
    at_limit(&w, 3);
}

#[test]
fn a_run_with_a_reason_a_person_wrote_starts_the_count_anew() {
    let (mut w, ..) = judged();
    for _ in 0..2 {
        send_back(&mut w);
    }
    w.run("review", &[("opinions", Matters)]);
    at_limit(&w, 3);
    w.person_writes("plan");
    assert_eq!(
        reasons(&w.decide()),
        (
            "implement".into(),
            vec![("plan".into(), false), ("opinions".into(), true)]
        )
    );
    w.run("implement", &[("code", Matters)]);
    for _ in 0..2 {
        send_back(&mut w);
    }
    w.run("review", &[("opinions", Matters)]);
    at_limit(&w, 3);
}

#[test]
fn a_persons_opinion_starts_the_count_anew() {
    let (mut w, ..) = judged();
    for _ in 0..2 {
        send_back(&mut w);
    }
    w.run("review", &[("opinions", Matters)]);
    w.person_writes("opinions");
    assert_eq!(
        reasons(&w.decide()),
        ("implement".into(), vec![("opinions".into(), false)])
    );
    w.run("implement", &[("code", Matters)]);
    for _ in 0..2 {
        send_back(&mut w);
    }
    w.run("review", &[("opinions", Matters)]);
    at_limit(&w, 3);
}

#[test]
fn a_run_with_a_reason_from_outside_through_a_cell_before_it_is_no_way_round_even_beside_one_from_after_it() {
    let cells = vec![
        cell("research", &["main"], &["plan"]),
        cell("implement", &["plan", "opinions"], &["code"]),
        cell("review", &["code"], &["opinions"]),
    ];
    let mut w = World::with_gate(cells);
    w.outside_writes("main");
    w.run("research", &[("plan", Matters)]);
    w.run("implement", &[("code", Matters)]);
    for _ in 0..2 {
        send_back(&mut w);
    }
    w.run("review", &[("opinions", Matters)]);
    at_limit(&w, 3);
    // The research, before the implementation, changes the plan: the implementation's next run has a reason from
    // before it beside the opinion from after it, and is no way round.
    w.outside_writes("main");
    w.run("research", &[("plan", Matters)]);
    assert_eq!(
        reasons(&w.decide()),
        (
            "implement".into(),
            vec![("plan".into(), false), ("opinions".into(), true)]
        )
    );
    w.run("implement", &[("code", Matters)]);
    for _ in 0..2 {
        send_back(&mut w);
    }
    w.run("review", &[("opinions", Matters)]);
    at_limit(&w, 3);
}

#[test]
fn two_cells_in_a_circle_are_bounded_by_the_earlier_ones_limit() {
    let mut w = World::with_gate(vec![
        with_limit(2, cell("a", &["brief", "y"], &["x"])),
        cell("b", &["x"], &["y"]),
    ]);
    let brief = w.person_writes("brief");
    let x1 = w.run("a", &[("x", Matters)]);
    let y1 = w.run("b", &[("y", Matters)]);
    assert_eq!(
        w.decide(),
        runs(
            "a",
            vec![changed("y", None, true)],
            &[("brief", Some(brief)), ("y", Some(y1)), ("x", Some(x1))]
        )
    );
    let x2 = w.run("a", &[("x", Matters)]);
    // The later cell's every run has a reason from a cell before it.
    assert_eq!(
        w.decide(),
        runs(
            "b",
            vec![changed("x", Some(x1), false)],
            &[("x", Some(x2)), ("y", Some(y1))]
        )
    );
    w.run("b", &[("y", Matters)]);
    assert_eq!(
        w.decide(),
        wait(
            "a",
            vec![Waited::Limit {
                runs: 2,
                by: "b".into()
            }]
        )
    );
}

#[test]
fn an_abandoned_run_of_the_sender_does_not_end_its_row() {
    let cells = vec![
        with_limit(2, cell("implement", &["brief", "opinions"], &["code"])),
        on_test("reviewing", cell("review", &["code"], &["opinions"])),
    ];
    let mut w = World::with_gate(cells);
    w.person_writes("brief");
    w.run("implement", &[("code", Matters)]);
    w.run("review", &[("opinions", Matters)]);
    w.run("implement", &[("code", Matters)]);
    // The review's second run starts and is abandoned when its cell is skipped; the run after it is its second send.
    let run = w.start("review");
    w.returns("review");
    w.says("reviewing", false);
    assert_eq!(w.decide(), abandon("review", run, Abandoning::NoLongerApplies));
    w.abandon();
    w.says("reviewing", true);
    w.run("review", &[("opinions", Matters)]);
    assert_eq!(
        w.decide(),
        wait(
            "implement",
            vec![Waited::Limit {
                runs: 2,
                by: "review".into()
            }]
        )
    );
}

#[test]
fn a_point_the_owner_ruled_on_is_no_send_back_and_ends_the_judges_row() {
    // The review is a judge: its points are in the dialogue `opinions`, and the owner may rule by writing `verdict`.
    let mut review = cell("review", &["code", "opinions", "rules"], &["verdict", "opinions"]);
    review.verdicts = BTreeMap::from([(
        "verdict".into(),
        decide::Verdict {
            fails: "no".to_string(),
            dialogue: "opinions".into(),
        },
    )]);
    let cells = vec![
        with_limit(3, cell("implement", &["plan", "opinions"], &["code"])),
        review,
    ];
    let mut w = World::with_gate(cells);
    w.person_writes("plan");
    w.person_writes("rules");
    w.run("implement", &[("code", Matters)]);
    for _ in 0..2 {
        w.run("review", &[("verdict", Value("no")), ("opinions", Matters)]);
        w.run("implement", &[("code", Matters)]);
    }
    w.run("review", &[("verdict", Value("no")), ("opinions", Matters)]);
    at_limit(&w, 3);
    // The owner rules that the work passes: the three points run nothing any more. The review then runs for a new rule
    // and writes a point of its own, the fourth of its sends in a row; the owner's ruling ended the row, so the
    // implementation runs for it.
    w.person_sets("verdict", "yes");
    assert_eq!(w.decide(), resting());
    w.person_writes("rules");
    w.run("review", &[("verdict", Value("no")), ("opinions", Matters)]);
    assert_eq!(
        reasons(&w.decide()),
        ("implement".into(), vec![("opinions".into(), true)])
    );
}

#[test]
fn a_limit_of_zero_is_refused() {
    let cells = vec![with_limit(0, cell("a", &[], &[])), gate()];
    assert_eq!(
        Flow::new(cells, BTreeMap::new(), BTreeMap::new()),
        Err(FlowFault::NoLimit("a".into()))
    );
}

#[test]
fn a_persons_confirmation_of_a_choice_a_later_cell_made_does_not_lift_the_limit() {
    let cells = vec![
        with_limit(2, cell("implement", &["brief", "verdict"], &["code"])),
        cell("review", &["code"], &["verdict"]),
    ];
    let mut w = World::with_gate(cells);
    w.person_writes("brief");
    w.run("implement", &[("code", Matters)]);
    w.run("review", &[("verdict", Value("no"))]);
    w.run("implement", &[("code", Matters)]);
    w.run("review", &[("verdict", Value("yes"))]);
    let limit = wait(
        "implement",
        vec![Waited::Limit {
            runs: 2,
            by: "review".into(),
        }],
    );
    assert_eq!(w.decide(), limit);
    // The confirmation is the latest version, but the meaning is still the one the review gave.
    w.person_confirms("verdict", "yes");
    assert_eq!(w.decide(), limit);
}

#[test]
fn a_persons_change_is_no_way_round_though_a_later_cell_rewrote_it_as_not_mattering() {
    let cells = vec![
        with_limit(
            2,
            on_test("implementing", cell("implement", &["brief", "opinions"], &["code"])),
        ),
        cell("review", &["code", "rules"], &["opinions"]),
    ];
    let mut w = World::with_gate(cells);
    let brief = w.person_writes("brief");
    w.person_writes("rules");
    w.run("implement", &[("code", Matters)]);
    let o1 = w.run("review", &[("opinions", Matters)]);
    let code = w.run("implement", &[("code", Matters)]);
    w.run("review", &[]);
    assert_eq!(w.decide(), resting());
    // While the implementation is skipped, the owner writes an opinion for it, and the review, run again for its
    // rules, rewrites the opinions saying its change does not matter.
    w.says("implementing", false);
    w.person_writes("opinions");
    w.person_writes("rules");
    let rewritten = w.run("review", &[("opinions", DoesNotMatter)]);
    w.says("implementing", true);
    // The meaning the opinions have now is the owner's: the implementation's next run is no way round.
    assert_eq!(
        w.decide(),
        runs(
            "implement",
            vec![changed("opinions", Some(o1), false)],
            &[
                ("brief", Some(brief)),
                ("opinions", Some(rewritten)),
                ("code", Some(code))
            ]
        )
    );
}

#[test]
fn letting_a_cell_go_on_before_its_limit_forgets_the_sends_back_so_far() {
    let (mut w, ..) = judged();
    send_back(&mut w);
    w.run("review", &[("opinions", Matters)]);
    // The owner lets the implementation go on before it has reached its limit: the two sends back are forgotten.
    w.let_go("implement");
    w.run("implement", &[("code", Matters)]);
    w.run("review", &[("opinions", Matters)]);
    let next = w.decide();
    assert!(
        matches!(&next, decide::Decision::Run { cell, .. } if cell.as_str() == "implement"),
        "the implementation runs again: {next:?}"
    );
}
