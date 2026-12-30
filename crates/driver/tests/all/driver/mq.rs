//! A small engineer's flow at its merge, with the project's real driver and store.
use super::lots::begun;
use super::*;
use driver::NewItem;
use driver::mq::{self, Admission, Member};
use flow::{Compiled, Source};
use store::DeclarationReading;

fn trial(definition: &str, blocks: &[(&str, &str)], cells: &[(&str, &str)]) -> Compiled {
    let mut has = has();
    has.sources.extend(
        [
            "queue",
            "withdrawn",
            "reservation",
            "departures",
            "whole",
            "merge_mode",
            "batch_return",
            "lot",
        ]
        .map(str::to_string),
    );
    has.acts
        .extend(["check", "enter", "gather", "land"].map(str::to_string));
    flow::compile(
        &Source {
            flow: format!("{definition}\n[limits]\nruns=4\nreturns=2\ncalls=4\nleaves=3"),
            cells: test_support::texts(cells),
            files: beside_with(blocks),
        },
        &has,
    )
    .unwrap()
}

const MODE: (&str, &str) = (
    "blocks/mode.toml",
    "from='merge_mode'\nvalues=['lots','batches']\ndefault='lots'",
);
fn engineer() -> Compiled {
    trial(
        "name='offer'\norder=['write','offer','check','merge']",
        &[
            RUNNING_BLOCK,
            MODE,
            ("lines/main.toml", ""),
            (
                "tests/asked.toml",
                "says='Asked to write'\nkind='any_content'\nreads=['request']",
            ),
            ("blocks/request.toml", "from='owner'"),
            ("blocks/text.toml", ""),
            ("blocks/returned.toml", "from='batch_return'"),
            START_BLOCK,
            (
                "blocks/lot.toml",
                "from='lot'\nstops_acts=true\nwrites={text='Together: {works}.',between=', '}",
            ),
            ("blocks/offered.toml", "values=['yes','no']\nshown=true"),
            ("blocks/pass.toml", "values=['yes','no']"),
            ("blocks/merged.toml", "shown=true"),
        ],
        &[
            (
                "write",
                "title='Write'\nkind='agent'\nline='main'\nwhen={test='asked'}\ntask='Write the change.'\nwatches=['request']\noutputs=['text']\n[kinds]\nrequest='latest'",
            ),
            (
                "offer",
                "title='Offer'\nkind='engine'\nact='enter'\nwhen={mode='batches'}\nrequires={running='running'}\nwatches=['start','mode','running','returned','text']\noutputs=['offered']",
            ),
            (
                "check",
                "title='Check'\nkind='engine'\nact='check'\nwhen={mode='lots'}\nwatches=['start','lot']\ntakes_turn=true\noutputs=['pass']",
            ),
            (
                "merge",
                "title='Merge'\nkind='engine'\nact='merge'\nrequires={mode='lots',pass='yes'}\nwatches=['pass']\ntakes_turn=true\noutputs=['merged']",
            ),
        ],
    )
}

pub(super) fn enable(h: &mut H) {
    set_batches(h, true);
}

fn set_batches(h: &mut H, enabled: bool) {
    let read = DeclarationReading {
        project: PROJECT.into(),
        commit: "aaaaaaa".into(),
        unusable: None,
        start: true,
        text: Some(format!(
            "{}\n[pull_request]\nmerge_method='merge'\ndelete_branch=true\nbatches={enabled}\n",
            include_str!("../../../../flow/tests/declaration/wf-agents.toml")
        )),
    };
    let now = h.now();
    h.dm().keep_declaration(now, super::test_times::ENGINE, &read).unwrap();
}

pub(super) fn add_root(h: &mut H, name: &str) -> WorkNumber {
    h.add(NewItem {
        root: true,
        ..new_item(name, &[], name)
    })
    .1
}

fn admit(h: &mut H, w: WorkNumber) -> Vec<Todo> {
    let kept = h.d().work(w).unwrap();
    let member = Member {
        work: w.0,
        item: kept.item.number.0,
        entry: "offered".into(),
        head: format!("head-{}", w.0),
    };
    let mut offered = handed("offered", Some("yes"));
    offered.content = mq::encode(&Admission {
        member,
        title: "Title".into(),
        item_title: "Item".into(),
        dependencies: vec![],
        about: "Change".into(),
        message: "Message".into(),
        merges: false,
    });
    h.returns(w, Came::hands_in(vec![offered]))
}

fn queue(h: &H, root: WorkNumber) -> Vec<u64> {
    let kept = h.d().work(root).unwrap();
    let b = "queue".into();
    if mq::latest(kept.work, &b).is_some_and(|at| kept.work.content(&b, at).unwrap().unwrap().is_empty()) {
        return vec![];
    }
    mq::read::<Vec<Member>>(kept.work, &b)
        .unwrap()
        .unwrap()
        .into_iter()
        .map(|m| m.work)
        .collect()
}

#[test]
fn the_setting_without_a_batch_root_leaves_the_lot_alone() {
    let mut h = H::with(vec![engineer()]);
    enable(&mut h);
    let (_, w) = h.add(new_item("change", &[], "offer"));
    assert_eq!(begun(&h.let_on(w)), [(w, "check")]);
    assert_eq!(begun(&h.hands_in(w, &[("pass", Some("yes"))])), [(w, "merge")]);
}

#[test]
fn withdrawing_batches_before_adding_the_root_keeps_lots() {
    let mut h = H::with(vec![engineer(), batches()]);
    enable(&mut h);
    set_batches(&mut h, false);
    let root = add_root(&mut h, "batch");
    h.let_on(root);
    let (_, w) = h.add(new_item("change", &[], "offer"));
    assert_eq!(begun(&h.let_on(w)), [(w, "check")]);
    assert_eq!(begun(&h.hands_in(w, &[("pass", Some("yes"))])), [(w, "merge")]);
}

#[test]
fn withdrawing_batches_after_the_switch_keeps_the_queue_across_restart() {
    let mut h = H::with(vec![engineer(), batches()]);
    enable(&mut h);
    let root = add_root(&mut h, "batch");
    h.let_on(root);
    set_batches(&mut h, false);
    restart(&mut h);
    set_batches(&mut h, false);
    let (_, w) = h.add(new_item("change", &[], "offer"));
    assert_eq!(begun(&h.let_on(w)), [(w, "offer")]);
    assert_eq!(begun(&admit(&mut h, w)), [(root, "B1")]);
}

#[test]
fn the_open_lot_drains_then_the_queue_survives_a_restart_and_a_recall() {
    let mut h = H::with(vec![engineer(), batches()]);
    let root = add_root(&mut h, "batch");
    let (_, first) = h.add_let_on(new_item("first", &[], "offer"));
    enable(&mut h);
    let (item, next) = h.add_let_on(new_item("next", &[], "offer"));
    assert_eq!(begun(&h.hands_in(first, &[("pass", Some("yes"))])), [(first, "merge")]);
    let todos = h.hands_in(first, &[("merged", None)]);
    assert!(begun(&todos).contains(&(next, "offer")), "{:?}", begun(&todos));
    assert!(queue(&h, root).is_empty());
    admit(&mut h, next);
    assert_eq!(queue(&h, root), [next.0]);
    let now = h.now();
    h.dm().ask_to_stop(now, false, store::OnRestart::GoOn).unwrap();
    h.reopen_with_the_works_going_on();
    assert_eq!(queue(&h, root), [next.0]);
    h.close(item);
    assert!(queue(&h, root).is_empty());
    assert_eq!(begun(&h.open(item)), [(next, "offer")]);
    admit(&mut h, next);
    assert_eq!(begun(&h.let_on(root)), [(root, "B1")]);
}

fn batch_source() -> (Source, flow::Has) {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow/batch");
    let mut has = has();
    has.sources.extend(
        [
            "queue",
            "withdrawn",
            "reservation",
            "departures",
            "whole",
            "merge_mode",
            "head",
            "tree",
            "test_runs",
        ]
        .map(str::to_string),
    );
    has.acts.extend(["gather", "whole", "land"].map(str::to_string));
    has.tools
        .extend(["query", "version", "item_text", "run_tests"].map(str::to_string));
    (flow::read(&dir).unwrap(), has)
}

pub(super) fn batches() -> Compiled {
    let (source, has) = batch_source();
    flow::compile(&source, &has).unwrap()
}

#[test]
fn batch_roles_do_not_depend_on_watch_order() {
    let (mut source, has) = batch_source();
    let gather = source.cells.get_mut("B1").unwrap();
    *gather = gather.replace(
        "\"mend\", \"withdrawn\", \"main\", \"dispute\"",
        "\"dispute\", \"withdrawn\", \"main\", \"mend\"",
    );
    let flow = flow::compile(&source, &has).unwrap();
    let (mut h, root, m) = waiting_with(flow);
    gathered(&mut h, root, &m, "no");
    mend(&mut h, root, "fixed commit\nResolved.");
    at(&h, root, "B1");
    source.flow = source.flow.replace("action = \"mend\"", "action = \"dispute\"");
    assert!(flow::compile(&source, &has).is_err());
}

#[test]
fn an_empty_queue_runs_nothing() {
    let mut h = H::with(vec![engineer(), batches()]);
    enable(&mut h);
    let root = add_root(&mut h, "batch");
    assert!(begun(&h.let_on(root)).is_empty());
    assert!(queue(&h, root).is_empty());
    assert!(matches!(
        h.d().work(root).unwrap().decision(),
        decide::Decision::Wait { .. }
    ));
}

fn waiting() -> (H, WorkNumber, Member) {
    waiting_with(batches())
}

fn waiting_with(flow: Compiled) -> (H, WorkNumber, Member) {
    let mut h = H::with(vec![engineer(), flow]);
    enable(&mut h);
    let root = add_root(&mut h, "batch");
    h.let_on(root);
    let (i, w) = h.add_let_on(new_item("change", &[], "offer"));
    assert_eq!(begun(&admit(&mut h, w)), [(root, "B1")]);
    (
        h,
        root,
        Member {
            work: w.0,
            item: i.0,
            entry: "offered".into(),
            head: format!("head-{}", w.0),
        },
    )
}

fn gathered(h: &mut H, root: WorkNumber, member: &Member, verdict: &str) -> Vec<Todo> {
    assemble(h, root, member, verdict, 1, mq::Parts::default())
}

fn assemble(h: &mut H, root: WorkNumber, member: &Member, verdict: &str, number: u64, parts: mq::Parts) -> Vec<Todo> {
    let batch = mq::Batch {
        number,
        base: "base".into(),
        works: if parts.steps.is_empty() {
            vec![member.clone()]
        } else {
            parts.steps.iter().map(|s| s.member.clone()).collect()
        },
    };
    let mut data = handed("batch", None);
    data.content = mq::encode(&batch);
    h.returns(
        root,
        Came::hands_in(vec![
            data,
            handed("assembled", Some(verdict)),
            work::Handed {
                content: mq::encode(&parts),
                ..handed("parts", None)
            },
            handed("works", None),
        ]),
    )
}

fn close_batch(h: &mut H, root: WorkNumber) {
    h.returns(root, Came::hands_in(vec![handed("closed", None)]));
}

fn at(h: &H, w: WorkNumber, cell: &str) {
    assert_eq!(h.round(w).1, cell);
}

#[test]
fn one_clean_work_needs_no_agent() {
    let (mut h, root, m) = waiting();
    gathered(&mut h, root, &m, "complete");
    at(&h, root, "B2");
    assert!(queue(&h, root).is_empty());
    h.hands_in(root, &[("whole", Some("yes"))]);
    at(&h, root, "B5");
}

#[test]
fn successive_conflicts_a_failed_check_a_point_and_an_answer() {
    let (mut h, root, m) = waiting();
    for _ in 0..2 {
        gathered(&mut h, root, &m, "no");
        at(&h, root, "B3");
        h.returns(
            root,
            Came::hands_in(vec![work::Handed {
                content: "fixed commit\nMended.".into(),
                ..handed("mend", None)
            }]),
        );
        at(&h, root, "B1");
    }
    gathered(&mut h, root, &m, "complete");
    at(&h, root, "B2");
    h.hands_in(root, &[("whole", Some("no"))]);
    at(&h, root, "B3");
    h.returns(
        root,
        Came::hands_in(vec![work::Handed {
            content: "fixed commit\nMended.".into(),
            ..handed("mend", None)
        }]),
    );
    at(&h, root, "B1");
    gathered(&mut h, root, &m, "complete");
    at(&h, root, "B2");
    h.hands_in(root, &[("whole", Some("review"))]);
    at(&h, root, "B4");
    h.hands_in(root, &[("mend_ok", Some("no")), ("mend_talk", None)]);
    at(&h, root, "B3");
    h.hands_in(root, &[("mend_talk", None)]);
    at(&h, root, "B4");
    h.hands_in(root, &[("mend_ok", Some("yes"))]);
    at(&h, root, "B5");
}
fn mend(h: &mut H, root: WorkNumber, text: &str) {
    h.returns(
        root,
        Came::hands_in(vec![work::Handed {
            content: text.into(),
            ..handed("mend", None)
        }]),
    );
    at(h, root, "B1");
}
#[test]
fn left_out_twice_waits_for_a_decision() {
    let (mut h, root, m) = waiting();
    let w = WorkNumber(m.work);
    for n in 1..=2 {
        assemble(&mut h, root, &m, "no", n, Default::default());
        mend(&mut h, root, &format!("leave W{}\nContradicts main.", m.work));
        let mut p = mq::Parts::default();
        p.omitted.insert(m.work, "Contradicts main.".into());
        assemble(&mut h, root, &m, "yes", n, p);
        at(&h, root, "B5");
        let left = movement(&h, root).left;
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].outcome, mq::Outcome::SentBack);
        assert_eq!(left[0].next, if n == 1 { mq::Next::Engineer } else { mq::Next::Owner });
        close_batch(&mut h, root);
        assert_eq!(decide::paused(&h.d().work(w).unwrap().work.records), n == 2);
        if n == 1 {
            at(&h, w, "offer");
            admit(&mut h, w);
            at(&h, root, "B1");
        }
    }
}
#[test]
fn the_third_point_leaves_the_work_waiting_without_counting_an_omission() {
    let (mut h, root, m) = waiting();
    gathered(&mut h, root, &m, "complete");
    h.hands_in(root, &[("whole", Some("review"))]);
    for i in 0..3 {
        at(&h, root, "B4");
        h.returns(
            root,
            Came::hands_in(vec![
                handed("mend_ok", Some("no")),
                work::Handed {
                    content: format!("W{} bad fix", m.work),
                    ..handed("mend_talk", None)
                },
            ]),
        );
        if i < 2 {
            at(&h, root, "B3");
            h.hands_in(root, &[("mend_talk", None)]);
        }
    }
    at(&h, root, "B1");
    let mut p = mq::Parts::default();
    p.omitted.insert(m.work, "Dispute.".into());
    p.disputed.push(m.work);
    assemble(&mut h, root, &m, "yes", 1, p);
    at(&h, root, "B5");
    assert!(decide::paused(&h.d().work(WorkNumber(m.work)).unwrap().work.records));
}
#[test]
fn after_four_failed_mends_giving_up_requeues_once_and_holds_the_batch() {
    let (mut h, root, m) = waiting();
    let mut p = mq::Parts::default();
    for i in 0..=4 {
        p.failures = i;
        assemble(&mut h, root, &m, "complete", 1, p.clone());
        h.hands_in(root, &[("whole", Some("no"))]);
        at(&h, root, "B3");
        mend(
            &mut h,
            root,
            if i == 4 {
                "give_up\nCannot isolate."
            } else {
                "fixed commit\nFix."
            },
        );
    }
    assert!(p.bounded());
    p.gave_up = Some("Cannot isolate.".into());
    assemble(&mut h, root, &m, "yes", 1, p);
    at(&h, root, "B5");
    close_batch(&mut h, root);
    let work = h.d().work(root).unwrap().work;
    assert!(decide::paused(&work.records));
    assert_eq!(work.sessions.iter().filter(|s| s.why == work::Why::Batch).count(), 2);
    assert_eq!(queue(&h, root), [m.work]);
    let left = movement(&h, root).left;
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].outcome, mq::Outcome::Requeued);
    assert_eq!(left[0].next, mq::Next::Overseer);
    h.let_on(root);
    at(&h, root, "B1");
}

#[test]
fn withdrawal_at_every_cell_closes_the_empty_batch() {
    for cell in 1..=5 {
        let (mut h, root, m) = waiting();
        if cell > 1 {
            gathered(&mut h, root, &m, if cell == 3 { "no" } else { "complete" });
        }
        if cell > 3 {
            h.hands_in(root, &[("whole", Some(if cell == 4 { "review" } else { "yes" }))]);
        }
        at(&h, root, &format!("B{cell}"));
        h.close(ItemNumber(m.item));
        if cell == 1 {
            gathered(&mut h, root, &m, "complete");
        }
        let q = h.d().work(root).unwrap();
        let withdrawal = mq::read::<mq::Withdrawn>(q.work, &"withdrawn".into()).unwrap().unwrap();
        assert!(withdrawal.reasons.contains_key(&m.work));
        if h.d()
            .pending()
            .iter()
            .any(|t| t.work == root && matches!(t.effect, Effect::Stop { .. }))
        {
            h.stops(root);
        } else if cell == 3 {
            h.returns(
                root,
                Came::hands_in(vec![work::Handed {
                    content: "fixed commit\nFix.".into(),
                    ..handed("mend", None)
                }]),
            );
        } else if cell == 4 {
            h.hands_in(root, &[("mend_ok", Some("yes"))]);
        }
        at(&h, root, "B1");
        gathered(&mut h, root, &m, "yes");
        at(&h, root, "B5");
        close_batch(&mut h, root);
        assert!(queue(&h, root).is_empty());
    }
}

#[test]
fn a_new_arrival_does_not_change_the_open_batch_but_moving_main_does() {
    let (mut h, root, m) = waiting();
    gathered(&mut h, root, &m, "complete");
    let old = h.round(root).0;
    let (_, new) = h.add_let_on(new_item("next", &[], "offer"));
    admit(&mut h, new);
    assert_eq!(queue(&h, root), [new.0]);
    assert_eq!(h.round(root).0, old);
    h.outside("main", "Another head");
    h.hands_in(root, &[("whole", Some("yes"))]);
    at(&h, root, "B1");
}

#[test]
fn omissions_follow_transitive_item_dependencies() {
    let mut p = mq::Parts::default();
    let works: Vec<_> = (1..=4)
        .map(|n| Admission {
            member: Member {
                work: n,
                item: n + 10,
                head: "commit".into(),
                entry: "entry".into(),
            },
            title: "Name".into(),
            item_title: "Title".into(),
            about: "Details".into(),
            message: "Message".into(),
            merges: false,
            dependencies: if n == 4 { vec![] } else { vec![n + 9] },
        })
        .collect();
    p.failures = 4;
    p.leave(&works, "W1", "Contradiction", false).unwrap();
    assert!(p.bounded(), "leaving a work out is not a pass");
    assert_eq!(p.omitted.keys().copied().collect::<Vec<_>>(), [1, 2, 3]);
}

fn landing_trial() -> (H, WorkNumber, Vec<Member>) {
    let (mut h, root, first) = waiting();
    let (_, second) = h.add_let_on(new_item("another", &[], "offer"));
    admit(&mut h, second);
    let members = mq::read::<Vec<Member>>(h.d().work(root).unwrap().work, &"queue".into())
        .unwrap()
        .unwrap();
    assert_eq!(members.len(), 2);
    let steps = members
        .iter()
        .map(|m| mq::Step {
            member: m.clone(),
            commit: format!("commit-{}", m.work),
        })
        .collect();
    let p = mq::Parts {
        steps,
        tip: "checked".into(),
        ..Default::default()
    };
    assemble(&mut h, root, &first, "complete", 1, p);
    at(&h, root, "B2");
    h.hands_in(root, &[("whole", Some("yes"))]);
    at(&h, root, "B5");
    (h, root, members)
}

fn record(h: &mut H, root: WorkNumber, action: mq::Landing) -> bool {
    let run = h.round(root).0;
    let now = h.now();
    let (ok, todos) = h.dm().batch_landing(now, root, run, "checked", action).unwrap();
    h.given(&todos);
    ok
}
fn restart(h: &mut H) {
    let now = h.now();
    h.dm().ask_to_stop(now, false, store::OnRestart::GoOn).unwrap();
    h.reopen_with_the_works_going_on();
}

#[test]
fn restart_in_each_cell_keeps_the_batch_and_its_place() {
    let (mut h, root, member) = waiting();
    let resume = |h: &mut H, cell| {
        at(h, root, cell);
        restart(h);
        at(h, root, cell);
    };
    resume(&mut h, "B1");
    gathered(&mut h, root, &member, "no");
    resume(&mut h, "B3");
    mend(&mut h, root, "fixed commit\nResolved both sides.");
    resume(&mut h, "B1");
    gathered(&mut h, root, &member, "complete");
    resume(&mut h, "B2");
    h.hands_in(root, &[("whole", Some("review"))]);
    resume(&mut h, "B4");
    h.hands_in(root, &[("mend_ok", Some("yes"))]);
    resume(&mut h, "B5");
    let kept = h.d().work(root).unwrap();
    let batch = mq::open(kept.flow, kept.work).unwrap().unwrap();
    assert_eq!(batch.number, 1);
    assert_eq!(batch.works, [member]);
    assert!(queue(&h, root).is_empty());
}

#[test]
fn after_draining_and_retiring_the_batch_item_a_restart_allows_lots_again() {
    let (mut h, root, _) = landing_trial();
    assert!(record(&mut h, root, mq::Landing::Reserve));
    assert!(record(&mut h, root, mq::Landing::Landed));
    close_batch(&mut h, root);
    assert!(queue(&h, root).is_empty());
    set_batches(&mut h, false);
    let item = h.d().work(root).unwrap().item.number;
    let (_, todos) = h.changes(vec![(item, driver::Asked::Cancel)]).unwrap();
    h.released(todos);
    restart(&mut h);
    set_batches(&mut h, false);
    let (_, next) = h.add(new_item("next", &[], "offer"));
    assert_eq!(begun(&h.let_on(next)), [(next, "check")]);
    assert_eq!(begun(&h.hands_in(next, &[("pass", Some("yes"))])), [(next, "merge")]);
}

#[test]
fn restart_keeps_reservations_and_settles_each_member_once() {
    let (mut h, root, members) = landing_trial();
    for n in 0..2 {
        restart(&mut h);
        at(&h, root, "B5");
        assert!(record(&mut h, root, mq::Landing::Reserve));
        for m in &members {
            let w = h.d().work(WorkNumber(m.work)).unwrap().work;
            assert!(w.merge_may_have_landed());
            assert_eq!(w.records.merge_sent.len(), 1);
            if n == 0 {
                let refusal = h.refused(|d, now| {
                    d.change(
                        now,
                        Some("reason"),
                        &work::Actor::Owner,
                        vec![(ItemNumber(m.item), driver::Asked::Cancel)],
                    )
                    .map(drop)
                });
                assert!(format!("{refusal:?}").contains("MergeInDoubt"));
            }
        }
    }
    for _ in 0..2 {
        assert!(record(&mut h, root, mq::Landing::Landed));
        restart(&mut h);
        for m in &members {
            let w = h.d().work(WorkNumber(m.work)).unwrap().work;
            assert_eq!(w.records.merge_settled.len(), 1);
            assert_eq!(w.merges.len(), 1);
        }
    }
    close_batch(&mut h, root);
    assert!(queue(&h, root).is_empty());
    assert!(matches!(
        h.d().work(root).unwrap().decision(),
        decide::Decision::Wait { .. }
    ));
}

#[test]
fn refused_push_releases_every_work_and_allows_a_new_attempt() {
    let (mut h, root, members) = landing_trial();
    assert!(record(&mut h, root, mq::Landing::Reserve));
    assert!(record(&mut h, root, mq::Landing::Released));
    for m in &members {
        assert!(!h.d().work(WorkNumber(m.work)).unwrap().work.merge_may_have_landed());
    }
    assert!(record(&mut h, root, mq::Landing::Reserve));
    assert!(record(&mut h, root, mq::Landing::Landed));
}

#[test]
fn a_changed_head_on_the_last_work_reserves_none() {
    let (mut h, root, members) = landing_trial();
    assert!(!record(
        &mut h,
        root,
        mq::Landing::Recall(WorkNumber(members[1].work), "Head changed.".into())
    ));
    for m in &members {
        assert!(
            h.d()
                .work(WorkNumber(m.work))
                .unwrap()
                .work
                .records
                .merge_sent
                .is_empty()
        );
    }
}

#[test]
fn the_work_and_the_batch_show_the_same_phase() {
    let (mut h, root, m) = waiting();
    let w = WorkNumber(m.work);
    assert_eq!(h.d().mq_position(w), Some(mq::Position::Queue { before: 0 }));
    gathered(&mut h, root, &m, "no");
    let expected = Some(mq::Position::Batch {
        number: 1,
        phase: mq::Phase::Mending,
        works: vec![m.work],
    });
    assert_eq!(h.d().mq_position(w), expected);
    assert_eq!(h.d().mq_position(root), expected);
    h.close(ItemNumber(m.item));
    assert_eq!(h.d().mq_position(w), None);
}

#[test]
fn thirteen_works_need_no_fourteenth_arrival() {
    let mut h = H::with(vec![engineer(), batches()]);
    enable(&mut h);
    let root = add_root(&mut h, "batch");
    for _ in 0..13 {
        let (_, w) = h.add_let_on(new_item("change", &[], "offer"));
        admit(&mut h, w);
    }
    let all = mq::read::<Vec<Member>>(h.d().work(root).unwrap().work, &"queue".into())
        .unwrap()
        .unwrap();
    assert_eq!(all.len(), 13);
    h.let_on(root);
    let steps = all[..12]
        .iter()
        .map(|m| mq::Step {
            member: m.clone(),
            commit: format!("commit-{}", m.work),
        })
        .collect();
    assemble(
        &mut h,
        root,
        &all[0],
        "complete",
        1,
        mq::Parts {
            steps,
            tip: "checked".into(),
            ..Default::default()
        },
    );
    let version = mq::latest(h.d().work(root).unwrap().work, &"queue".into());
    h.hands_in(root, &[("whole", Some("yes"))]);
    assert!(record(&mut h, root, mq::Landing::Reserve));
    assert!(record(&mut h, root, mq::Landing::Landed));
    close_batch(&mut h, root);
    at(&h, root, "B1");
    assert_eq!(queue(&h, root), [all[12].work]);
    assert_eq!(mq::latest(h.d().work(root).unwrap().work, &"queue".into()), version);
}

#[test]
fn a_batch_counts_one_whole_check_and_each_merge_once() {
    let (mut h, root, members) = landing_trial();
    let mut reading = super::test_times::reading("run/2/round/1");
    reading.commit = "checked".into();
    reading.source = work::Source::Full;
    h.on(root, engine::Event::Timed { reading });
    assert!(record(&mut h, root, mq::Landing::Reserve));
    assert!(h.d().tested().is_empty());
    assert!(record(&mut h, root, mq::Landing::Landed));
    for _ in 0..2 {
        assert_eq!(h.d().tested()[0].checks, 1);
        for m in &members {
            assert_eq!(h.d().work(WorkNumber(m.work)).unwrap().work.merges.len(), 1);
        }
        restart(&mut h);
    }
}

#[test]
fn a_reservation_refuses_messages_holds_manual_merges_and_cancelling_the_root() {
    let (mut h, root, members) = landing_trial();
    assert!(record(&mut h, root, mq::Landing::Reserve));
    for m in members {
        let kept = h.d().work(WorkNumber(m.work)).unwrap();
        assert!(matches!(
            engine::spoken::receiving(kept.flow, kept.work),
            Err(engine::spoken::NoOne::MergeInDoubt)
        ));
        for action in [
            driver::Asked::Item(store::ItemChange::Hold(Some("stop".into()))),
            driver::Asked::Item(store::ItemChange::HoldsBeforeMerge(true)),
            driver::Asked::MergedOutside(1),
        ] {
            assert!(h.changes(vec![(ItemNumber(m.item), action)]).is_err());
        }
    }
    let item = h.d().work(root).unwrap().item.number;
    assert!(h.changes(vec![(item, driver::Asked::Cancel)]).is_err());
    assert!(record(&mut h, root, mq::Landing::Landed));
}

fn movement(h: &H, root: WorkNumber) -> mq::Movement {
    mq::read(h.d().work(root).unwrap().work, &"departures".into())
        .unwrap()
        .unwrap()
}

#[test]
fn a_hold_records_one_exit_and_a_rewrite_takes_a_slot_again() {
    let (mut h, root, m) = waiting();
    let w = WorkNumber(m.work);
    let i = ItemNumber(m.item);
    gathered(&mut h, root, &m, "complete");
    let gathered = movement(&h, root);
    assert_eq!(gathered.left.len(), 1);
    assert_eq!(gathered.left[0].next, mq::Next::Batch);
    h.change(i, store::ItemChange::Hold(Some("Wait for me.".into())));
    let held = movement(&h, root);
    assert_eq!(held.left.len(), 1);
    assert_eq!(held.left[0].batch, Some(1));
    assert!(held.left[0].reason.contains("Wait for me."));
    assert_eq!(held.left[0].next, mq::Next::Owner);
    h.change(i, store::ItemChange::Hold(None));
    at(&h, w, "offer");
    admit(&mut h, w);
    assert_eq!(queue(&h, root), [m.work]);
    let has_slot = |h: &H| {
        h.d()
            .work(w)
            .unwrap()
            .work
            .records
            .slot_holds
            .last()
            .is_some_and(|s| s.holds)
    };
    assert!(!has_slot(&h));
    h.on(w, support::wrote("request", decide::Outsider::Person, None));
    at(&h, w, "write");
    assert!(has_slot(&h));
    let rewriting = movement(&h, root);
    assert_eq!(rewriting.left.len(), 1);
    assert_eq!(rewriting.left[0].batch, None);
    assert_eq!(rewriting.left[0].next, mq::Next::Engineer);
    h.hands_in(w, &[("text", None)]);
    admit(&mut h, w);
    assert!(!has_slot(&h));
}

#[test]
fn a_reserved_dependant_prevents_reopening() {
    let (mut h, root, members) = landing_trial();
    let (dep, _) = h.add(new_item("earlier", &[], "offer"));
    let (_, todos) = h.changes(vec![(dep, driver::Asked::Cancel)]).unwrap();
    h.released(todos);
    h.change(ItemNumber(members[0].item), store::ItemChange::DependsOn(dep));
    assert!(record(&mut h, root, mq::Landing::Reserve));
    let refusal = h.changes(vec![(dep, driver::Asked::Reopen)]).unwrap_err();
    assert!(format!("{refusal:?}").contains("MergingDependants"), "{refusal:?}");
}

#[test]
fn only_the_architect_speaks_for_the_project_and_can_help_the_batch() {
    use driver::batch::{BatchAct, Changing, Named};
    let mut h = H::with(vec![engineer(), batches(), super::acting::keeper()]);
    enable(&mut h);
    h.set_architect_answers(true);
    let (_, keeper) = super::acting::root(&mut h);
    let root = add_root(&mut h, "batch");
    let item = h.d().work(root).unwrap().item.number;
    let help = |n| {
        h.d()
            .architect_for_wait(h.d().work(n).unwrap(), &driver::owner::Ends::Resume)
    };
    assert_eq!(help(root), Some(PROJECT));
    assert_eq!(help(keeper), None);
    let call = super::acting::asks_many(&mut h, keeper, 1)[0];
    let result = h.act_batch(
        keeper,
        call,
        "Hold the batch.",
        vec![BatchAct::Change {
            item: Named::Item(item),
            change: Changing::HoldsBeforeMerge(true),
        }],
    );
    assert!(result.made(), "{result:?}");
    assert!(h.d().work(root).unwrap().item.holds_before_merge);
    let (mut h, root, m) = waiting();
    gathered(&mut h, root, &m, "no");
    h.returns(
        root,
        Came::asks(vec![engine::Ask::Tool {
            name: driver::entries::CONVERSATION.into(),
            input: "{}".into(),
        }]),
    );
    let call = h.d().work(root).unwrap().work.records.halted.last().unwrap().halt;
    assert!(matches!(h.d().message_sender(root,call),Some(work::Actor::Line{line,..}) if line=="mender"));
}

#[test]
fn only_a_failure_calls_the_mender() {
    let (mut h, root, m) = waiting();
    gathered(&mut h, root, &m, "complete");
    for status in ["incomplete", "fault"] {
        let run = h.round(root).0;
        h.on(
            root,
            engine::Event::WroteForRound {
                run,
                block: "whole".into(),
                content: status.into(),
                value: Some(status.into()),
            },
        );
        assert_eq!(
            mq::value(h.d().work(root).unwrap().work, &"whole".into()).as_deref(),
            Some(status)
        );
        at(&h, root, "B2");
        let todos = super::outage::fails(&mut h, root, decide::run::Failure::Passing, None);
        let halt = todos
            .iter()
            .find_map(|t| match t.effect {
                Effect::Halt { halt, .. } if t.work == root => Some(halt),
                _ => None,
            })
            .expect("wait to retry");
        h.answer(root, halt);
        at(&h, root, "B2");
    }
    h.hands_in(root, &[("whole", Some("no"))]);
    at(&h, root, "B3");
}

#[test]
fn a_forbidden_mend_found_at_landing_goes_back_without_withdrawing_any_work() {
    let (mut h, root, members) = landing_trial();
    h.on(root, support::wrote("whole", decide::Outsider::Outside, Some("no")));
    h.hands_in(root, &[]);
    at(&h, root, "B3");
    assert_eq!(movement(&h, root).inside, members);
}

#[test]
fn an_arrival_during_a_push_waits_and_the_landing_records_each_departure_once() {
    let (mut h, root, members) = landing_trial();
    assert!(record(&mut h, root, mq::Landing::Reserve));
    let (_, next) = h.add_let_on(new_item("later", &[], "offer"));
    admit(&mut h, next);
    assert_eq!(queue(&h, root), [next.0]);
    assert!(record(&mut h, root, mq::Landing::Landed));
    let landed = movement(&h, root);
    assert!(landed.inside.is_empty());
    assert_eq!(landed.left.len(), members.len());
    for (exit, m) in landed.left.iter().zip(members) {
        assert_eq!(exit.member, m);
        assert_eq!(exit.outcome, mq::Outcome::Landed);
        assert_eq!(exit.next, mq::Next::Nobody);
        assert!(exit.reason.contains("checked"));
    }
    let at_landing = mq::latest(h.d().work(root).unwrap().work, &"departures".into());
    restart(&mut h);
    assert!(record(&mut h, root, mq::Landing::Landed));
    assert_eq!(
        mq::latest(h.d().work(root).unwrap().work, &"departures".into()),
        at_landing
    );
    close_batch(&mut h, root);
    at(&h, root, "B1");
}

#[test]
fn another_red_check_needs_another_action() {
    let (mut h, root, m) = waiting();
    gathered(&mut h, root, &m, "no");
    mend(&mut h, root, "fixed commit\nResolved.");
    gathered(&mut h, root, &m, "complete");
    h.hands_in(root, &[("whole", Some("no"))]);
    h.hands_in(root, &[("mend_talk", None)]);
    at(&h, root, "B3");
    mend(&mut h, root, "fixed commit\nCorrected.");
}

#[test]
fn an_omission_cannot_name_a_work_that_already_left() {
    for dispute in [false, true] {
        left_out_already(dispute);
    }
}

fn left_out_already(dispute: bool) {
    let (mut h, root, m) = waiting();
    let (_, other) = h.add_let_on(new_item("another", &[], "offer"));
    admit(&mut h, other);
    let members = mq::read::<Vec<Member>>(h.d().work(root).unwrap().work, &"queue".into())
        .unwrap()
        .unwrap();
    let mut p = mq::Parts {
        steps: members
            .iter()
            .map(|member| mq::Step {
                member: member.clone(),
                commit: "commit".into(),
            })
            .collect(),
        ..Default::default()
    };
    assemble(&mut h, root, &m, "no", 1, p.clone());
    let leave = format!("leave {}\nCannot combine.", WorkNumber(m.work));
    mend(&mut h, root, &leave);
    p.omitted.insert(m.work, "Cannot combine.".into());
    if dispute {
        assemble(&mut h, root, &m, "complete", 1, p);
        h.hands_in(root, &[("whole", Some("review"))]);
        for i in 0..3 {
            at(&h, root, "B4");
            h.returns(
                root,
                Came::hands_in(vec![
                    handed("mend_ok", Some("no")),
                    work::Handed {
                        content: format!("W{}: bad fix", m.work),
                        ..handed("mend_talk", None)
                    },
                ]),
            );
            if i < 2 {
                at(&h, root, "B3");
                h.hands_in(root, &[("mend_talk", None)]);
            }
        }
        at(&h, root, "B4");
        return;
    }
    assemble(&mut h, root, &m, "no", 1, p);
    h.returns(
        root,
        Came::hands_in(vec![work::Handed {
            content: leave,
            ..handed("mend", None)
        }]),
    );
    at(&h, root, "B3");
    mend(&mut h, root, &format!("leave {other}\nCannot combine."));
}

fn answering_a_point() -> (H, WorkNumber, Member) {
    let (mut h, root, m) = waiting();
    gathered(&mut h, root, &m, "no");
    mend(&mut h, root, "fixed first\nResolved.");
    gathered(&mut h, root, &m, "complete");
    h.hands_in(root, &[("whole", Some("review"))]);
    h.hands_in(root, &[("mend_ok", Some("no")), ("mend_talk", None)]);
    at(&h, root, "B3");
    (h, root, m)
}

#[test]
fn a_new_mend_always_runs_gather_even_when_marked_unchanged() {
    let (mut h, root, m) = answering_a_point();
    h.returns(
        root,
        Came::hands_in(vec![
            work::Handed {
                content: "fixed second\nCorrected.".into(),
                matters: false,
                ..handed("mend", None)
            },
            handed("mend_talk", None),
        ]),
    );
    at(&h, root, "B1");
    gathered(&mut h, root, &m, "complete");
    at(&h, root, "B2");
}

#[test]
fn dialogue_after_a_rejected_omission_keeps_no_instruction_for_gather() {
    let (mut h, root, _) = answering_a_point();
    h.returns(
        root,
        Came::hands_in(vec![work::Handed {
            content: "leave W999\nWrong work.".into(),
            ..handed("mend", None)
        }]),
    );
    at(&h, root, "B3");
    h.hands_in(root, &[("mend_talk", None)]);
    at(&h, root, "B4");
    assert_eq!(
        mq::text(h.d().work(root).unwrap().work, &"mend".into()).unwrap(),
        "fixed first\nResolved."
    );
}
