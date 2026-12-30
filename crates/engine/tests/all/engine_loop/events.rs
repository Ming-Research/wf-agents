//! What each thing that happens does to the records, and what comes back to be done.

use work::{Forked, Took};

use super::*;

#[test]
fn a_persons_write_is_kept_with_its_content_and_the_first_cell_is_given_its_task() {
    let mut w = W::new();
    let effects = w.on(wrote("request", Outsider::Person, true, None));
    let at = w.last_written();
    let written = decide::Written {
        block: "request".into(),
        by: Outsider::Person,
        matters: true,
        value: None,
        said_to: None,
        exchange: None,
        empty: false,
        at,
    };
    assert_eq!(w.work.records.written, vec![written]);
    let content = BTreeMap::from([(
        ("request".into(), at),
        work::Text::from("request, as written by Person"),
    )]);
    assert_eq!(w.work.contents, content);
    let run = w.work.records.started[0].run;
    let start = started_with(
        vec![changed("request", None, false)],
        &[
            ("request", Some(at)),
            ("opinions", None),
            ("main", None),
            ("text", None),
        ],
    );
    assert_eq!(effects, vec![round_effect(run, "write", 1, Given::Task)]);
    assert_eq!(start_of(&w, run), start);
}

#[test]
fn a_write_from_outside_is_kept_as_the_outside_wrote_it() {
    let mut w = W::new();
    w.on(wrote("main", Outsider::Outside, false, None));
    let at = w.last_written();
    let written = decide::Written {
        block: "main".into(),
        by: Outsider::Outside,
        matters: false,
        value: None,
        said_to: None,
        exchange: None,
        empty: false,
        at,
    };
    assert_eq!(w.work.records.written, vec![written]);
    assert_eq!(
        w.work
            .contents
            .get(&("main".into(), at))
            .map(|c| c.read().expect("the text is held"))
            .as_deref(),
        Some("main, as written by Outside")
    );
}

#[test]
fn a_return_that_meets_everything_finishes_the_run_keeps_each_block_under_the_finish_and_gives_the_next_cell() {
    let (mut w, write, _) = W::requested();
    let effects = w.returns(write, hands_in(&[("text", None)]));
    let at = w.last_finished();
    let finished = decide::Finished {
        run: write,
        at,
        writes: vec![decide::Write {
            block: "text".into(),
            meaning_unchanged: false,
            empty: false,
            value: None,
        }],
        // A return that only hands in says nothing of what it dealt with: it dealt with everything that ran its round,
        // which the engine records.
        dealt_with: Some(vec!["request".into()]),
        waits_for: None,
        waits_for_questions: None,
    };
    assert_eq!(w.work.records.finished, vec![finished]);
    assert_eq!(
        w.work
            .contents
            .get(&("text".into(), at))
            .map(|c| c.read().expect("the text is held"))
            .as_deref(),
        Some("the text")
    );
    let judge = w.work.records.started[1].run;
    let start = started_with(
        vec![changed("text", None, false)],
        &[("text", Some(at)), ("opinions", None), ("verdict", None)],
    );
    assert_eq!(effects, vec![round_effect(judge, "judge", 1, Given::Task)]);
    assert_eq!(start_of(&w, judge), start);
}

#[test]
fn a_return_that_does_not_meet_what_is_required_is_sent_back_to_the_same_run_with_exactly_why() {
    let (mut w, write, _) = W::requested();
    let effects = w.returns(write, wanting());
    assert_eq!(
        effects,
        vec![round_effect(write, "write", 2, Given::SentBack(wanting_unmet()))]
    );
    assert_eq!(w.work.records.finished, vec![]);
    assert!(!w.work.contents.keys().any(|(b, _)| b.as_str() == "verdict"));
}

#[test]
fn a_return_that_deals_with_nothing_asks_for_nothing_and_writes_a_new_version_is_sent_back() {
    let (mut w, write, _) = W::requested();
    let effects = w.returns(write, Came::works(vec![], vec![handed("text", None)]));
    assert_eq!(
        effects,
        vec![round_effect(
            write,
            "write",
            2,
            Given::SentBack(vec![Unmet::DealtWithNothing])
        )]
    );
}

#[test]
fn the_engine_pausing_the_owner_letting_on_and_cancelling_are_each_recorded() {
    let mut w = W::new();
    w.on(Event::Paused {
        by: Pauser::Engine,
        why: None,
        waits_for: Vec::new(),
        batch: None,
    });
    w.on(Event::Resumed);
    w.on(Event::Cancelled { why: None });
    let r = &w.work.records;
    assert_eq!(r.pauses.iter().map(|p| p.paused).collect::<Vec<_>>(), vec![true, false]);
    assert!(r.cancelled().is_some());
}

#[test]
fn a_paused_work_is_given_nothing_and_when_let_on_is_given_its_next_round() {
    let mut w = W::new();
    assert_eq!(
        w.on(Event::Paused {
            by: Pauser::Engine,
            why: None,
            waits_for: Vec::new(),
            batch: None,
        }),
        vec![]
    );
    let (effects, request) = w.person_writes("request");
    assert_eq!(effects, vec![]);
    let effects = w.on(Event::Resumed);
    let run = w.work.records.started[0].run;
    let start = started_with(
        vec![changed("request", None, false)],
        &[
            ("request", Some(request)),
            ("opinions", None),
            ("main", None),
            ("text", None),
        ],
    );
    assert_eq!(effects, vec![round_effect(run, "write", 1, Given::Task)]);
    assert_eq!(start_of(&w, run), start);
}

#[test]
fn a_write_while_a_round_is_under_way_gives_nothing_until_the_round_ends() {
    let (mut w, ..) = W::requested();
    assert_eq!(w.on(wrote("opinions", Outsider::Person, true, None)), vec![]);
}

#[test]
fn an_engine_cell_goes_through_the_same_mechanism() {
    let (mut w, write, _) = W::requested();
    w.lets_merge();
    let judge_effects = w.returns(write, hands_in(&[("text", None)]));
    let text = w.last_finished();
    let (judge, ..) = round(&judge_effects);
    let effects = w.returns(judge, hands_in(&[("verdict", Some("yes"))]));
    let verdict = w.last_finished();
    let merge = w.work.records.started[2].run;
    let start = started_with(
        vec![changed("text", None, false), changed("verdict", None, false)],
        &[("text", Some(text)), ("verdict", Some(verdict)), ("merged", None)],
    );
    assert_eq!(effects, vec![round_effect(merge, "merge", 1, Given::Task)]);
    assert_eq!(start_of(&w, merge), start);
    assert_eq!(
        w.returns(merge, hands_in(&[("merged", None)])),
        vec![Effect::Release {
            end: decide::End::Merged
        }]
    );
    let merged = w.last_finished();
    assert_eq!(
        w.work
            .contents
            .get(&("merged".into(), merged))
            .map(|c| c.read().expect("the text is held"))
            .as_deref(),
        Some("the merged")
    );
    assert_eq!(w.decision(), decide::Decision::Ended(decide::End::Merged));
}

#[test]
fn a_write_from_outside_said_not_to_matter_runs_nothing() {
    let (mut w, write, _) = W::requested();
    let judge = round(&w.returns(write, hands_in(&[("text", None)]))).0;
    w.returns(judge, hands_in(&[]));
    let first = w.on(wrote("main", Outsider::Outside, true, None));
    let (again, ..) = round(&first);
    w.returns(again, hands_in(&[]));
    assert_eq!(w.on(wrote("main", Outsider::Outside, false, None)), vec![]);
}

/// What the outside says of main for the writer's round, as a carrier does for what it read of main itself.
fn main_for(run: RunId, content: &str) -> Event {
    Event::WroteForRound {
        value: None,
        run,
        block: "main".into(),
        content: content.to_string(),
    }
}

// What the outside says for a round where the block says it already, as the check says the head of main it takes in
// after the watch of main wrote that head, is no new version: the round is told of the version that says it, once,
// and its run consumes it, so that its cell is not run again for it.
#[test]
fn a_write_for_a_round_of_what_the_block_says_already_puts_that_version_in_and_writes_nothing() {
    let (mut w, write, _) = W::requested();
    let (_, moved) = w.on_and_place(wrote("main", Outsider::Outside, true, None));
    let written = w.work.records.written.len();
    w.on(main_for(write, "main, as written by Outside"));
    w.on(main_for(write, "main, as written by Outside"));
    assert_eq!(w.work.records.written.len(), written, "nothing is written again");
    let put: Vec<(RunId, &str, Seq)> = (w.work.records.put_in.iter())
        .map(|p| (p.run, p.block.as_str(), p.version))
        .collect();
    assert_eq!(put, [(write, "main", moved)]);
    let (_, cell, ..) = round(&w.returns(write, hands_in(&[("text", None)])));
    assert_eq!(cell, "judge", "the writer consumed main as it was told of it");
}

// A run abandoned while its round is under way consumes nothing: what the outside says for its round is the outside's
// word all the same, written and put into no round.
#[test]
fn a_write_for_the_round_of_a_run_abandoned_is_written_and_put_in_nowhere() {
    let (mut w, write, _) = W::requested();
    w.on(Event::Cancelled { why: None });
    w.on(main_for(write, "Main is at c0ffee."));
    let main = w.last_written();
    assert_eq!(
        w.work
            .contents
            .get(&("main".into(), main))
            .map(|c| c.read().expect("the text is held"))
            .as_deref(),
        Some("Main is at c0ffee.")
    );
    assert_eq!(w.work.records.put_in, Vec::new());
}

// What the host says of the pull request each check finds again is kept once for each pull request, at a place of its
// own and a moment of its own, and runs no cell.
#[test]
fn a_pull_request_the_host_found_is_kept_once_for_each_and_starts_nothing() {
    let (mut w, ..) = W::requested();
    let pulled = |number: u64| Event::Pulled {
        number,
        url: format!("https://github.com/o/r/pull/{number}"),
    };
    let started = w.work.records.started.len();
    let moments = w.work.moments.len();
    assert_eq!(w.on(pulled(7)), vec![]);
    let first = w.work.tick().0 - 1;
    assert_eq!(w.work.moments.len(), moments + 1, "kept as a moment of its own");
    let before = w.work.clone();
    assert_eq!(w.on(pulled(7)), vec![]);
    assert_eq!(w.work, before, "found again, it is kept once");
    w.on(pulled(8));
    let kept: Vec<(u64, u64, &str)> = (w.work.pulls.iter())
        .map(|p| (p.at.0, p.number, p.url.as_str()))
        .collect();
    let second = w.work.tick().0 - 1;
    assert_eq!(
        kept,
        [
            (first, 7, "https://github.com/o/r/pull/7"),
            (second, 8, "https://github.com/o/r/pull/8")
        ]
    );
    assert_eq!(w.work.records.started.len(), started, "no cell runs for it");
}

// A pull request the host finds again is dropped only while it is the latest one kept, so that the work's latest pull
// request is the one the host found last: found again after another was kept, it is kept anew, and the same number at
// another address is another pull request. Fails where a pull request is dropped for being kept before, or for its
// number alone.
#[test]
fn a_pull_request_found_again_after_another_is_kept_anew_and_the_same_number_at_another_address_is_another() {
    let (mut w, ..) = W::requested();
    let url = |host: &str, number: u64| format!("https://{host}/o/r/pull/{number}");
    for (host, number) in [
        ("github.com", 7),
        ("github.com", 8),
        ("github.com", 7),
        ("github.example", 7),
    ] {
        let url = url(host, number);
        w.on(Event::Pulled { number, url });
    }
    let kept: Vec<(u64, &str)> = (w.work.pulls.iter()).map(|p| (p.number, p.url.as_str())).collect();
    assert_eq!(
        kept,
        [
            (7, url("github.com", 7).as_str()),
            (8, url("github.com", 8).as_str()),
            (7, url("github.com", 7).as_str()),
            (7, url("github.example", 7).as_str()),
        ]
    );
}

// The merge the engine made is kept once for each pair of the commit the check judged and the commit the merge landed, at
// a place of its own and a moment of its own, and runs no cell: said again where the merge is found made already, it is
// not kept twice; a merge of another pair is another merge.
#[test]
fn a_merge_the_engine_made_is_kept_once_for_each_pair_of_commits_and_starts_nothing() {
    let (mut w, ..) = W::requested();
    let merged = |checked: &str, commit: &str| Event::Merged {
        checked: checked.to_string(),
        commit: commit.to_string(),
    };
    let started = w.work.records.started.len();
    let moments = w.work.moments.len();
    assert_eq!(w.on(merged("c0ffee", "beef")), vec![]);
    let first = w.work.tick().0 - 1;
    assert_eq!(w.work.moments.len(), moments + 1, "kept as a moment of its own");
    let before = w.work.clone();
    assert_eq!(w.on(merged("c0ffee", "beef")), vec![]);
    assert_eq!(w.work, before, "said again, it is kept once");
    w.on(merged("c0ffee", "cafe"));
    let kept: Vec<(u64, &str, &str)> = (w.work.merges.iter())
        .map(|m| (m.at.0, m.checked.as_str(), m.commit.as_str()))
        .collect();
    let second = w.work.tick().0 - 1;
    assert_eq!(kept, [(first, "c0ffee", "beef"), (second, "c0ffee", "cafe")]);
    assert_eq!(w.work.records.started.len(), started, "no cell runs for it");
}

// The answer that a request landed keeps the merge with it, the commit asked for being the one that landed; the round
// saying the same merge afterwards adds none. An answer of not landed, and an answer of no request, keep none. Fails
// where the answer keeps no merge, keeps one for a request that did not land, or keeps it twice.
#[test]
fn a_request_answered_as_landed_keeps_its_merge_once_and_one_that_did_not_land_keeps_none() {
    let (mut w, ..) = W::requested();
    let sent = Event::MergeSent {
        pull: 7,
        checked: "c0ffee".to_string(),
    };
    let settled = |landed: bool| Event::MergeSettled {
        pull: 7,
        checked: "c0ffee".to_string(),
        landed,
    };
    w.on(settled(true));
    w.on(sent.clone());
    w.on(settled(false));
    assert!(w.work.merges.is_empty(), "{:?}", w.work.merges);
    w.on(sent);
    w.on(settled(true));
    let kept = |w: &W| -> Vec<(String, String)> {
        (w.work.merges.iter())
            .map(|m| (m.checked.clone(), m.commit.clone()))
            .collect()
    };
    let once = [("c0ffee".to_string(), "c0ffee".to_string())];
    assert_eq!(kept(&w), once, "kept with the answer");
    w.on(Event::Merged {
        checked: "c0ffee".to_string(),
        commit: "c0ffee".to_string(),
    });
    assert_eq!(kept(&w), once, "said again, it is kept once");
}

// A merge request the engine is about to send is kept at a place and a moment of its own for each request, and runs no
// cell; its answer is kept for the latest request of the pull request that has none and asked to merge the commit
// named, and for none where there is no such request: said again, it is not kept twice.
#[test]
fn a_merge_request_and_its_answer_are_kept_each_at_a_place_of_its_own_and_an_answer_with_no_request_is_kept_for_none() {
    let (mut w, ..) = W::requested();
    let sent = |pull: u64, checked: &str| Event::MergeSent {
        pull,
        checked: checked.to_string(),
    };
    let settled = |pull: u64, checked: &str, landed: bool| Event::MergeSettled {
        pull,
        checked: checked.to_string(),
        landed,
    };
    let started = w.work.records.started.len();
    let moments = w.work.moments.len();
    // An answer with no request is kept for none.
    let before = w.work.clone();
    assert_eq!(w.on(settled(7, "c0ffee", false)), vec![]);
    assert!(w.work.records.merge_settled.is_empty());
    assert_eq!(w.work.records.merge_sent, before.records.merge_sent);
    assert_eq!(w.on(sent(7, "c0ffee")), vec![]);
    let first = w.work.tick().0 - 1;
    assert_eq!(w.work.moments.len(), moments + 1, "kept as a moment of its own");
    assert!(w.work.merge_may_have_landed(), "the request has no answer");
    // An answer for another commit, or another pull request, is the answer of no request.
    w.on(settled(7, "beef", true));
    w.on(settled(8, "c0ffee", true));
    assert!(w.work.records.merge_settled.is_empty());
    // An answer for the commit the request asked for answers it, once.
    w.on(settled(7, "c0ffee", false));
    let answered = w.work.tick().0 - 1;
    w.on(settled(7, "c0ffee", true));
    assert_eq!(w.work.tick().0 - 1, answered, "answered once");
    let kept: Vec<(u64, u64, bool)> = (w.work.records.merge_settled.iter())
        .map(|s| (s.at.0, s.sent.0, s.landed))
        .collect();
    assert_eq!(kept, [(answered, first, false)]);
    assert!(!w.work.merge_may_have_landed(), "answered as not landed");
    // A second request is another request, and its answer says it landed.
    w.on(sent(7, "c0ffee"));
    w.on(settled(7, "c0ffee", true));
    assert!(w.work.records.merge_landed().is_some());
    assert_eq!(w.work.records.started.len(), started, "no cell runs for it");
}

// What the GitHub host says as it finds out what became of requests whose answers were cut off, in the order it says it,
// leaves each request with the answer GitHub's account gives it, and a work holds the merge in doubt until every
// request is answered. `MergesNotLanded` answers each request of the pull request that has no answer, one entry each, and
// none of another pull request's; said where none waits, it keeps nothing. Fails where a request is left unanswered
// or answered the other way, or where an answer is kept for the wrong request.
#[test]
fn what_the_host_says_of_requests_with_cut_answers_leaves_each_request_with_its_own_answer() {
    let (mut w, ..) = W::requested();
    let sent = |pull: u64| Event::MergeSent {
        pull,
        checked: "c0ffee".to_string(),
    };
    let settled = |landed: bool| Event::MergeSettled {
        pull: 7,
        checked: "c0ffee".to_string(),
        landed,
    };
    let answers = |w: &W| -> Vec<(u64, bool)> {
        (w.work.records.merge_settled.iter())
            .map(|s| (s.sent.0, s.landed))
            .collect()
    };
    // Said where no request waits, nothing is kept.
    let before = w.work.clone();
    assert_eq!(w.on(Event::MergesNotLanded { pull: 7 }), vec![]);
    assert_eq!(w.work, before);
    // The first request's answer was cut off; the next round sent a second, which GitHub answered with the pending
    // first: the second is not taken, and the first merged the pull request.
    w.on(sent(7));
    let first = w.work.tick().0 - 1;
    w.on(sent(7));
    let second = w.work.tick().0 - 1;
    w.on(sent(8));
    let other = w.work.tick().0 - 1;
    w.on(settled(false));
    assert_eq!(
        answers(&w),
        [(second, false)],
        "the latest request with no answer is the second"
    );
    assert!(w.work.merge_may_have_landed());
    w.on(settled(true));
    assert_eq!(answers(&w), [(second, false), (first, true)], "then the first");
    assert!(w.work.records.merge_landed().is_some());
    // A pull request merges once: no other request of it landed, and a request of another pull request is its own.
    w.on(sent(7));
    let third = w.work.tick().0 - 1;
    w.on(Event::MergesNotLanded { pull: 7 });
    assert_eq!(
        answers(&w),
        [(second, false), (first, true), (third, false)],
        "one entry for each request that had none, and none for the other pull request's"
    );
    assert!(w.work.records.merge_sent.iter().any(|m| m.at.0 == other));
    assert_eq!(w.on(Event::MergesNotLanded { pull: 7 }), vec![]);
    assert_eq!(answers(&w).len(), 3, "said again, it keeps nothing");
}

// A request whose answer was cut off and one lost before GitHub, then a request that merges: the work is in doubt till
// the merging request says the earlier ones did not land, and then holds the merge as landed. The same events, with
// the earlier request that landed shown merged late: the failed request is answered by its own failure, the earlier
// one by the read. Fails where the earlier request is left unanswered or taken for not landed where it landed.
#[test]
fn a_request_that_merges_answers_the_earlier_requests_of_the_pull_request_as_not_landed() {
    let (mut w, ..) = W::requested();
    let sent = Event::MergeSent {
        pull: 7,
        checked: "c0ffee".to_string(),
    };
    let settled = |landed: bool| Event::MergeSettled {
        pull: 7,
        checked: "c0ffee".to_string(),
        landed,
    };
    w.on(sent.clone());
    w.on(sent.clone());
    assert!(w.work.merge_may_have_landed());
    w.on(settled(true));
    w.on(Event::MergesNotLanded { pull: 7 });
    let kept: Vec<(bool, u64)> = (w.work.records.merge_settled.iter())
        .map(|s| (s.landed, s.sent.0))
        .collect();
    let (first, second) = (w.work.records.merge_sent[0].at.0, w.work.records.merge_sent[1].at.0);
    assert_eq!(kept, [(true, second), (false, first)]);
    // Late shown: the request that failed is answered not landed, then the earlier one landed.
    let (mut w, ..) = W::requested();
    w.on(sent.clone());
    w.on(sent);
    w.on(settled(false));
    w.on(settled(true));
    w.on(Event::MergesNotLanded { pull: 7 });
    let kept: Vec<(bool, u64)> = (w.work.records.merge_settled.iter())
        .map(|s| (s.landed, s.sent.0))
        .collect();
    let (first, second) = (w.work.records.merge_sent[0].at.0, w.work.records.merge_sent[1].at.0);
    assert_eq!(kept, [(false, second), (true, first)]);
}

// A fork of a round's session that ended is kept with the run and the round it was asked of and what it took, at a place
// and a moment of its own, and runs no cell: for a work under way and for one that has ended, whose fork cost as much.
// A fork of a round that never began, or of no run, is refused and changes nothing.
#[test]
fn a_fork_of_a_round_is_kept_with_what_it_took_for_a_work_under_way_and_for_one_that_has_ended() {
    let (mut w, write, _) = W::requested();
    let took = Took {
        usd_micros: 400_000,
        unpriced: true,
        uncounted: false,
        uncached_tokens: 120,
        cache_written_tokens: Some(100),
        cache_written_long_tokens: None,
        cached_tokens: 18_100,
        output_tokens: 30,
    };
    let fork = |run: RunId, round: usize| Event::Forked {
        payer: None,
        run,
        round,
        took,
        on: None,
    };
    let started = w.work.records.started.len();
    let moments = w.work.moments.len();
    assert_eq!(w.on(fork(write, 1)), vec![]);
    let first = w.work.tick().0 - 1;
    assert_eq!(w.work.moments.len(), moments + 1, "kept as a moment of its own");
    assert_eq!(w.work.records.started.len(), started, "no cell runs for it");
    // What is kept of what it took is its cost, whether some of it is not known, and its counts of tokens: the rest of
    // what a round keeps is not a fork's.
    assert_eq!(
        w.work.forked,
        [Forked {
            payer: None,
            reading: None,
            at: Seq(first),
            run: write,
            round: 1,
            took,
            on: None,
        }]
    );

    let before = w.work.clone();
    assert_eq!(w.refused(fork(write, 2)), Refused::NoSuchRound { run: write, round: 2 });
    assert_eq!(
        w.refused(fork(RunId(99), 1)),
        Refused::NoSuchRound {
            run: RunId(99),
            round: 1
        }
    );
    assert_eq!(w.work, before);

    w.on(Event::Cancelled { why: None });
    w.on(fork(write, 1));
    let kept = &w.work.forked;
    assert_eq!(kept.len(), 2, "kept for a work that has ended too");
    assert!(kept[1].at > kept[0].at, "at a place after the first's");
    assert_eq!(kept[1].run, write);
    assert_eq!(kept[1].took.usd_micros, 400_000);
}

// The head a round began on is kept with the round under way, at a place and a moment of its own, and runs no cell; said
// again for the same round it is kept once; a round that is none under way, of a run or not, is refused and changes
// nothing, as is one of a run whose rounds have ended.
#[test]
fn the_head_a_round_began_on_is_kept_once_for_the_round_under_way_and_for_no_other() {
    let (mut w, write, _) = W::requested();
    let began = |run: RunId, round: usize, head: Option<&str>| Event::BeganOn {
        run,
        round,
        head: head.map(str::to_string),
    };
    let started = w.work.records.started.len();
    let moments = w.work.moments.len();
    assert_eq!(w.on(began(write, 1, Some("0123abc"))), vec![]);
    let first = w.work.tick().0 - 1;
    assert_eq!(w.work.moments.len(), moments + 1, "kept as a moment of its own");
    assert_eq!(w.work.records.started.len(), started, "no cell runs for it");
    assert_eq!(
        w.work.began_on,
        [work::BeganOn {
            at: Seq(first),
            run: write,
            round: 1,
            head: Some("0123abc".to_string())
        }]
    );

    let kept = w.work.began_on.clone();
    assert_eq!(w.on(began(write, 1, Some("4567def"))), vec![]);
    assert_eq!(w.work.began_on, kept, "said again, it is kept once, as it was");

    let before = w.work.clone();
    assert_eq!(
        w.refused(began(write, 2, None)),
        Refused::NoSuchRound { run: write, round: 2 }
    );
    assert_eq!(
        w.refused(began(RunId(99), 1, None)),
        Refused::NoSuchRound {
            run: RunId(99),
            round: 1
        }
    );
    assert_eq!(w.work, before);

    w.returns(write, hands_in(&[("text", None)]));
    assert_eq!(w.refused(began(write, 1, None)), Refused::NoRoundUnderWay(write));
}

// A fork of a round's session that began is kept with the run, the round and its number, at a place and a moment of its
// own, before anything of what it took is, and runs no cell: for a work under way and for one that has ended. A fork of a
// round that never began, or of no run, is refused and changes nothing.
#[test]
fn a_fork_that_began_is_kept_with_its_round_and_number_for_a_work_under_way_and_for_one_that_has_ended() {
    let (mut w, write, _) = W::requested();
    let began = |run: RunId, round: usize, n: usize| Event::ForkBegan {
        payer: None,
        reading: None,
        run,
        round,
        n,
    };
    let started = w.work.records.started.len();
    let moments = w.work.moments.len();
    assert_eq!(w.on(began(write, 1, 1)), vec![]);
    let first = w.work.tick().0 - 1;
    assert_eq!(w.work.moments.len(), moments + 1, "kept as a moment of its own");
    assert_eq!(w.work.records.started.len(), started, "no cell runs for it");
    assert_eq!(
        w.work.fork_began,
        [work::ForkBegan {
            payer: None,
            reading: None,
            at: Seq(first),
            run: write,
            round: 1,
            n: 1
        }]
    );
    assert!(
        w.work.forked.is_empty(),
        "nothing is kept of what it took before it ends"
    );
    assert_eq!(work::unended_forks(&w.work).len(), 1);

    let before = w.work.clone();
    assert_eq!(
        w.refused(began(write, 2, 2)),
        Refused::NoSuchRound { run: write, round: 2 }
    );
    assert_eq!(
        w.refused(began(RunId(99), 1, 1)),
        Refused::NoSuchRound {
            run: RunId(99),
            round: 1
        }
    );
    assert_eq!(w.work, before);

    w.on(Event::Cancelled { why: None });
    w.on(began(write, 1, 2));
    assert_eq!(w.work.fork_began.len(), 2, "kept for a work that has ended too");
    assert_eq!(w.work.fork_began[1].n, 2);
}
