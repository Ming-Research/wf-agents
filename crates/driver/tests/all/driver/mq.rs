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
                "title='Offer'\nkind='engine'\nact='enter'\nwhen={mode='batches'}\nrequires={running='running'}\nwatches=['start','mode','text']\noutputs=['offered']",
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
        name: "Item".into(),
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
    assert_eq!(begun(&h.open(item)), []);
    assert_eq!(queue(&h, root), [next.0]);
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
            "answer",
            "conversation",
        ]
        .map(str::to_string),
    );
    has.acts.extend(["gather", "whole", "land"].map(str::to_string));
    has.tools
        .extend(["query", "version", "item_text", "run_tests", "conversation"].map(str::to_string));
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
    *gather = gather.replace("\"mend\", \"withdrawn\", \"main\"", "\"main\", \"withdrawn\", \"mend\"");
    let flow = flow::compile(&source, &has).unwrap();
    let (mut h, root, m) = waiting_with(flow);
    gathered(&mut h, root, &m, "no");
    mend(&mut h, root, "commit\nResolved.");
    at(&h, root, "B1");
    source.flow = source.flow.replace("action = \"mend\"", "action = \"mend_ok\"");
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
    let mut works: Vec<_> = parts.steps.iter().map(|s| s.member.clone()).collect();
    works.sort_by_key(|m| m.work);
    if works.is_empty() {
        works.push(member.clone());
    }
    let batch = mq::Batch {
        number,
        base: "base".into(),
        works,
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
    h.returns(root, Came::hands_in(vec![handed("closed", Some("done"))]));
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
                content: "commit\nMended.".into(),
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
            content: "commit\nMended.".into(),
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
/// The mender's own question or word to the architect, with what else it hands in.
fn asking(waits: bool, writes: Vec<work::Handed>) -> Came {
    let mut came = Came::hands_in(writes);
    came.said.questions = vec![work::Question::Asked {
        name: "way".into(),
        waits,
        recommends: Some(1),
        ask: "Which stands?".into(),
        options: ["This.", "That."]
            .map(|does| work::Way {
                does: does.into(),
                follows: "It follows.".into(),
            })
            .to_vec(),
        about: None,
        reasons: Default::default(),
    }];
    came
}

fn done() -> work::Handed {
    work::Handed {
        content: "commit\nFix.".into(),
        ..handed("mend", None)
    }
}

#[test]
fn a_point_refused_twice_goes_to_the_architect_as_a_question() {
    let (mut h, root, m) = waiting();
    gathered(&mut h, root, &m, "complete");
    h.hands_in(root, &[("whole", Some("review"))]);
    for _ in 0..2 {
        at(&h, root, "B4");
        h.hands_in(root, &[("mend_ok", Some("no")), ("mend_talk", None)]);
        at(&h, root, "B3");
        h.hands_in(root, &[("mend_talk", None)]);
    }
    at(&h, root, "B4");
    let again = || vec![handed("mend_ok", Some("no")), handed("mend_talk", None)];
    h.returns(root, Came::hands_in(again()));
    at(&h, root, "B4");
    assert!(h.d().work(root).unwrap().work.records.questions.is_empty());
    h.returns(root, asking(true, again()));
    assert_eq!(h.d().work(root).unwrap().work.records.questions.len(), 1);
}

// The commits handed in beside an open question are gathered, and nothing checks them before the mender acts on the
// answer. A work that leaves meanwhile does not open the check either.
#[test]
fn a_mend_beside_an_open_question_is_gathered_and_checked_after_the_answer() {
    let (mut h, root, m) = waiting();
    gathered(&mut h, root, &m, "no");
    h.returns(root, asking(true, vec![done()]));
    let waits = mq::Parts {
        asked: true,
        ..Default::default()
    };
    let nothing_runs = |h: &H| assert!(h.d().pending().iter().all(|t| t.work != root), "{:?}", h.d().pending());
    // The mender knows what it handed in.
    let batch = mq::Batch {
        number: 1,
        base: "base".into(),
        works: vec![m.clone()],
    };
    let with = |block, content| work::Handed {
        content,
        ..handed(block, None)
    };
    let taken = vec![
        with("batch", mq::encode(&batch)),
        handed("assembled", Some("no")),
        with("parts", mq::encode(&waits)),
        work::Handed {
            matters: false,
            ..handed("works", None)
        },
    ];
    at(&h, root, "B1");
    h.returns(root, Came::hands_in(taken));
    nothing_runs(&h);
    // A work that left may settle the question, so the mender looks at it.
    let mut left = support::wrote("withdrawn", decide::Outsider::Outside, None);
    if let engine::Event::Wrote { content, .. } = &mut left {
        *content = mq::encode(&mq::Withdrawn {
            number: 1,
            reasons: [(m.work + 1, "Stopped".to_string())].into(),
        });
    }
    h.on(root, left);
    at(&h, root, "B1");
    assemble(&mut h, root, &m, "no", 1, waits);
    at(&h, root, "B3");
    h.returns(root, Came::hands_in(vec![]));
    nothing_runs(&h);
    let answer = engine::Event::Answer {
        question: "way".into(),
        version: 1,
        option: 1,
        why: None,
    };
    h.on(root, answer);
    at(&h, root, "B3");
    let round = h.round(root).0;
    h.returns(root, Came::hands_in(vec![]));
    assert_eq!(h.round(root).0, round, "an answer is acted on with a mend");
    mend(&mut h, root, "commit\nNothing is left to do.");
    gathered(&mut h, root, &m, "complete");
    at(&h, root, "B2");
}

#[test]
fn the_fourth_failed_check_in_a_row_is_told_to_the_architect_before_another_mend() {
    let (mut h, root, m) = waiting();
    let mut p = mq::Parts {
        failures: mq::UNTOLD - 1,
        ..Default::default()
    };
    assemble(&mut h, root, &m, "complete", 1, p.clone());
    h.hands_in(root, &[("whole", Some("no"))]);
    mend(&mut h, root, "commit\nFix.");
    p.failures = mq::UNTOLD;
    assemble(&mut h, root, &m, "complete", 1, p);
    h.hands_in(root, &[("whole", Some("no"))]);
    h.returns(root, Came::hands_in(vec![done()]));
    at(&h, root, "B3");
    h.on(
        root,
        engine::Event::Talked {
            who: work::talk::Who::Line("mender".into()),
            to: work::talk::Who::Architect,
            after: 0,
            text: "Stuck.".into(),
        },
    );
    mend(&mut h, root, "commit\nFix.");
}

#[test]
fn a_failure_a_repeat_does_not_show_is_checked_again_once() {
    let (mut h, root, m) = waiting();
    let again = work::Handed {
        content: format!("{} call 1 passed.", mq::AGAIN),
        ..handed("mend", None)
    };
    let mut p = mq::Parts {
        tip: "tip".into(),
        ..Default::default()
    };
    let red = |h: &mut H, p: &mq::Parts| {
        assemble(h, root, &m, "complete", 1, p.clone());
        h.returns(
            root,
            Came::hands_in(vec![work::Handed {
                content: "tip\n1 failed.\n- test-a".into(),
                ..handed("whole", Some("no"))
            }]),
        );
    };
    let passes = |h: &mut H, test: &str| {
        let mut reading = super::test_times::reading(&format!("call/{test}"));
        reading.tests[0].test = work::timed::NamedTest::of("unit", test);
        reading.commit = "tip".into();
        reading.jobs = vec![work::timed::Job {
            name: "direct".into(),
            millis: None,
            queued_millis: None,
            passed: Some(true),
            named_check: false,
            machine: None,
            runner: None,
            created_at: None,
            failed_step: None,
            cut_off: false,
            stopped_step: None,
        }];
        h.on(root, engine::Event::Timed { reading });
    };
    red(&mut h, &p);
    h.returns(root, Came::hands_in(vec![again.clone()]));
    at(&h, root, "B3");
    passes(&mut h, "test-b");
    h.returns(root, Came::hands_in(vec![again.clone()]));
    at(&h, root, "B3");
    passes(&mut h, "test-a");
    h.returns(root, Came::hands_in(vec![again.clone()]));
    at(&h, root, "B1");
    // One that no call can run needs no pass.
    let unrun = format!("windows{}", mq::UNRUN);
    assemble(&mut h, root, &m, "complete", 1, p.clone());
    let content = format!("tip\n1 failed.\n- {unrun}");
    let failed = work::Handed {
        content,
        ..handed("whole", Some("no"))
    };
    h.returns(root, Came::hands_in(vec![failed]));
    h.returns(root, Came::hands_in(vec![again.clone()]));
    at(&h, root, "B1");
    // Gather keeps what was checked again.
    p.repeated = vec!["test-a".into()];
    red(&mut h, &p);
    passes(&mut h, "test-a");
    h.returns(root, Came::hands_in(vec![again]));
    at(&h, root, "B3");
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
                    content: "commit\nFix.".into(),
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

fn landing_trial() -> (H, WorkNumber, Vec<Member>) {
    let (mut h, root, first) = waiting();
    let (_, second) = h.add_let_on(new_item("another", &[], "offer"));
    admit(&mut h, second);
    let members = mq::read::<Vec<Member>>(h.d().work(root).unwrap().work, &"queue".into())
        .unwrap()
        .unwrap();
    assert_eq!(members.len(), 2);
    // A work the mender merged lands after the works that merged cleanly.
    let steps = members
        .iter()
        .rev()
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
    mend(&mut h, root, "commit\nResolved both sides.");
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
    // What it was handed over with still holds, so it waits again as it is.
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
    let (under, keeper) = super::acting::root(&mut h);
    let (_, root) = h.add(NewItem {
        under: vec![under],
        ..new_item("batch", &[], "batch")
    });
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
    mend(&mut h, root, "commit\nResolved.");
    gathered(&mut h, root, &m, "complete");
    h.hands_in(root, &[("whole", Some("no"))]);
    h.hands_in(root, &[("mend_talk", None)]);
    at(&h, root, "B3");
    mend(&mut h, root, "commit\nCorrected.");
}

fn answering_a_point() -> (H, WorkNumber, Member) {
    let (mut h, root, m) = waiting();
    gathered(&mut h, root, &m, "no");
    mend(&mut h, root, "first\nResolved.");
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
                content: "second\nCorrected.".into(),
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

// The batch item has no opening of its own: it runs, stops and goes on with the architect's root it stands under, and
// an open batch goes on where it was.
#[test]
fn the_batch_item_runs_stops_and_goes_on_with_the_architects_root() {
    let mut h = H::with(vec![engineer(), batches(), super::acting::keeper()]);
    enable(&mut h);
    let (home, _) = h.add(NewItem {
        root: true,
        ..new_item("Keep the project", &[], "keeper")
    });
    let under = |name: &str, flow: &str| NewItem {
        under: vec![home],
        ..new_item(name, &[], flow)
    };
    let (_, root) = h.add(under("batch", "batch"));
    let (item, change) = h.add(under("change", "offer"));
    h.open(home);
    assert_eq!(begun(&admit(&mut h, change)), [(root, "B1")]);
    let member = Member {
        work: change.0,
        item: item.0,
        entry: "offered".into(),
        head: format!("head-{}", change.0),
    };
    assert_eq!(begun(&gathered(&mut h, root, &member, "complete")), [(root, "B2")]);
    h.close(home);
    assert!(h.d().running_items().is_empty());
    // The open batch goes on with its check, not gathered anew.
    h.open(home);
    assert!(h.d().running_items().contains(&h.d().work(root).unwrap().item.number));
    assert_eq!(h.round(root).1, "B2");
    assert_eq!(begun(&h.hands_in(root, &[("whole", Some("yes"))])), [(root, "B5")]);
}
