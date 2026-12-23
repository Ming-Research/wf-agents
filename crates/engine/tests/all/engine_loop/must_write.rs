//! The blocks a cell must write: a hand-in that lacks one is sent back in the same run, an agent's and an engine act's
//! alike, and counts against the limit of returns like every other sent back.

use super::*;

/// The judged flow, its judge bound to give its verdict and its merge to write what it merged each time.
fn bound() -> W {
    let mut source = judged_source();
    for (cell, outputs, must_write) in [
        (
            "judge",
            r#"outputs = ["opinions", "verdict"]"#,
            r#"must_write = ["verdict"]"#,
        ),
        ("merge", r#"outputs = ["merged"]"#, r#"must_write = ["merged"]"#),
    ] {
        let text = source.cells.get_mut(cell).expect("the judged flow has the cell");
        assert!(text.contains(outputs), "{cell} has no {outputs:?}");
        *text = text.replacen(outputs, &format!("{outputs}\n{must_write}"), 1);
    }
    W {
        flow: compile(&source, &has(&["main"])).expect("the definition compiles"),
        work: Work::default(),
        clock: START,
    }
}

/// A work on the bound flow whose judge has its first round under way: the work and the judge's run.
fn judging() -> (W, RunId) {
    let mut w = bound();
    let (effects, _) = w.person_writes("request");
    let (write, ..) = round(&effects);
    let (judge, cell, ..) = round(&w.returns(write, hands_in(&[("text", None)])));
    assert_eq!(cell, "judge");
    (w, judge)
}

fn no_verdict() -> Vec<Unmet> {
    vec![Unmet::NotHandedIn {
        block: "verdict".into(),
    }]
}

/// Whether the run finished.
fn finished(w: &W, run: RunId) -> bool {
    w.work.records.finished.iter().any(|f| f.run == run)
}

#[test]
fn a_hand_in_that_lacks_a_block_its_cell_must_write_is_sent_back_in_the_same_run_naming_the_block() {
    let (mut w, judge) = judging();
    assert_eq!(
        w.returns(judge, hands_in(&[("opinions", None)])),
        vec![round_effect(judge, "judge", 2, Given::SentBack(no_verdict()))]
    );
    assert!(
        !finished(&w, judge),
        "a hand-in that lacks the verdict finished the run"
    );
    // A hand-in of nothing at all lacks it too.
    assert_eq!(
        w.returns(judge, hands_in(&[])),
        vec![round_effect(judge, "judge", 3, Given::SentBack(no_verdict()))]
    );
}

// What the return handed in and was not told was wrong stands, so the next gives only what was lacking, and the run
// finishes with the blocks of both, each with the content of the return that handed it in.
#[test]
fn a_hand_in_sent_back_for_what_it_lacks_is_completed_by_the_next_that_gives_only_that() {
    let (mut w, judge) = judging();
    w.returns(judge, hands_in(&[("opinions", None)]));
    // The judge gives only its verdict: its opinions stand, and the writer has them to run for.
    let effects = w.returns(judge, hands_in(&[("verdict", Some("no"))]));
    assert_eq!(round(&effects).1, "write");
    let finished = (w.work.records.finished.iter())
        .find(|f| f.run == judge)
        .expect("the judge's run finished");
    let written: Vec<_> = (finished.writes.iter())
        .map(|write| (write.block.clone(), write.value.clone()))
        .collect();
    let expected = vec![("opinions".into(), None), ("verdict".into(), Some("no".to_string()))];
    assert_eq!(written, expected);
    for block in ["opinions", "verdict"] {
        let content = w
            .work
            .contents
            .get(&(block.into(), finished.at))
            .map(|c| c.read().expect("the text is held").to_string());
        assert_eq!(content, Some(format!("the {block}")), "{block}");
    }
}

#[test]
fn the_observations_of_each_return_of_a_run_are_kept_once() {
    let (mut w, judge) = judging();
    let saying = |texts: &[&str], came: Came| Came {
        said: Box::new(work::Said {
            observations: texts.iter().map(|&text| text.into()).collect(),
            ..Default::default()
        }),
        ..came
    };
    let first = "The file reader accepts invalid input.\nA truncated file passes.";
    let second = "The file reader accepts invalid input.\nAn empty file passes.";
    let prefix = "Too much is read while checking the file. ".repeat(5);
    let third = format!("{prefix}The read also takes a write lock.");
    let fourth = format!("{prefix}The read also misses the last record.");
    let rounds = [(judge, 1, vec![first, first, second]), (judge, 2, vec![first, &third])];
    w.returns(judge, saying(&rounds[0].2, hands_in(&[("opinions", None)])));
    let effects = w.returns(judge, saying(&rounds[1].2, hands_in(&[("verdict", Some("no"))])));
    let (writer, cell, ..) = round(&effects);
    assert_eq!(cell, "write");
    let later = [first, third.as_str(), fourth.as_str()];
    w.returns(writer, saying(&later, hands_in(&[("text", None)])));
    assert_eq!(
        w.work
            .observed
            .positions()
            .iter()
            .map(|o| (o.run, o.round, o.n))
            .collect::<Vec<_>>(),
        [(judge, 1, 1), (judge, 1, 3), (judge, 2, 2), (writer, 1, 3)]
    );
    for (run, round, texts) in rounds.into_iter().chain([(writer, 1, later.to_vec())]) {
        let work::Back::Returned { said, .. } = &*w.work.back[&(run, round)] else {
            panic!("round {round} did not keep its return");
        };
        assert_eq!(
            said.observations.iter().map(AsRef::as_ref).collect::<Vec<&str>>(),
            texts
        );
    }
}

#[test]
fn hand_ins_sent_back_for_what_they_lack_reach_the_limit_of_returns_and_the_run_rests_for_the_owner() {
    let (mut w, judge) = judging();
    w.returns(judge, hands_in(&[("opinions", None)]));
    w.returns(judge, hands_in(&[]));
    let effects = w.returns(judge, hands_in(&[("opinions", None)]));
    let limit = Halt::AtLimit(Limit::Returns { sent_back: 2 });
    match effects.as_slice() {
        [Effect::Halt { run, what, .. }] if *run == judge && *what == limit => {}
        other => panic!("not the owner's call at the limit of returns: {other:?}"),
    }
    assert_eq!(w.work.records.halted.last().expect("a call").on, Some(Who::Owner));
    assert!(!finished(&w, judge));
}

#[test]
fn a_return_that_asks_for_calls_is_no_hand_in_and_its_calls_are_made() {
    let (mut w, judge) = judging();
    let made = calls_of(&w.returns(judge, Came::asks(vec![tool("lint")])));
    assert_eq!(
        made.into_iter().map(|(_, run, what)| (run, what)).collect::<Vec<_>>(),
        vec![(judge, Halt::Asked(tool("lint")))]
    );
}

#[test]
fn an_engine_act_s_hand_in_is_held_to_what_its_cell_must_write() {
    let (mut w, judge) = judging();
    w.lets_merge();
    let (merge, cell, ..) = round(&w.returns(judge, hands_in(&[("verdict", Some("yes"))])));
    assert_eq!(cell, "merge");
    let unmet = vec![Unmet::NotHandedIn { block: "merged".into() }];
    assert_eq!(
        w.returns(merge, hands_in(&[])),
        vec![round_effect(merge, "merge", 2, Given::SentBack(unmet))]
    );
    assert!(!finished(&w, merge));
    assert_eq!(
        w.returns(merge, hands_in(&[("merged", None)])),
        vec![Effect::Release {
            end: decide::End::Merged
        }]
    );
    assert_eq!(w.decision(), decide::Decision::Ended(decide::End::Merged));
}

#[test]
fn a_version_put_in_so_that_a_round_does_not_write_over_it_runs_nothing_and_the_round_must_still_write() {
    let (mut w, judge) = judging();
    // A person gives a verdict while the judge's round is under way; the judge's, given over it unseen, is sent back.
    w.on(wrote("verdict", Outsider::Person, true, Some("no")));
    let verdict = w.last_written();
    let unmet = vec![Unmet::WrittenOver {
        block: "verdict".into(),
        version: verdict,
    }];
    assert_eq!(
        w.returns(judge, hands_in(&[("verdict", Some("yes"))])),
        vec![round_effect(judge, "judge", 2, Given::SentBack(unmet))]
    );
    // The verdict put in to the next round ran nothing: a return that deals with the text it was run by is held to
    // the verdict the judge must write.
    assert_eq!(
        w.returns(judge, Came::works(vec!["text".into()], vec![])),
        vec![round_effect(judge, "judge", 3, Given::SentBack(no_verdict()))]
    );
    assert!(!finished(&w, judge));
}
