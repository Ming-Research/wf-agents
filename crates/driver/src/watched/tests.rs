//! What happened between two sets of what an architect watches ([`happened`]), case by case: each kind of thing, the
//! way it comes to be and the way it goes; the entry written of a thing whose parts the records do not give; and what
//! the cost of working the sets out comes to.

use std::sync::Arc;

use work::Work;

use super::*;

/// An item by its number.
fn item(n: u64) -> ItemNumber {
    ItemNumber(n)
}

/// A question of the item's work, under this name, asked at this place.
fn question(n: u64, name: &str, at: u64, split: bool) -> Question {
    Question {
        item: item(n),
        name: name.to_string(),
        at: Seq(at),
        split,
    }
}

/// A nightly workflow of this name, since this time.
fn workflow(name: &str, since: u64) -> (String, Time) {
    (name.to_string(), Time(since))
}

/// A set that holds one thing of each kind, which the cases change one thing of; main is not red in it.
fn one_of_each() -> Watched {
    Watched {
        main_red: false,
        nightly_failed: [workflow("nightly.yml", 10)].into(),
        nightly_unknown: [workflow("weekly.yml", 11)].into(),
        engine_observed: [12].into(),
        past_lines: [((item(10), RunId(1), 1), (true, false))].into(),
        ended: [(item(1), End::Merged)].into(),
        held: [(item(3), Seq(5))].into(),
        at_limit: [(item(8), "write".to_string(), 0)].into(),
        stuck: [(item(4), None)].into(),
        blocked: BTreeMap::new(),
        added: BTreeSet::new(),
        owner_waits: BTreeMap::new(),
        stood: BTreeSet::new(),
        awaiting: BTreeMap::new(),
        come: BTreeMap::new(),
        questions: [question(5, "scope", 6, false)].into(),
        observed: [(item(6), 1)].into(),
        cancelled_elsewhere: [(item(7), item(70))].into(),
        on_hold: true,
        review: Some(review(0, 1)),
    }
}

// Reopening restores only current unanswered marks. History must not become a batch candidate.
#[test]
fn reopening_restores_only_active_marks_on_current_unanswered_questions() {
    use work::remark::{Remark, Reservation, keep};

    let mut work = Work::default();
    for (name, at) in [
        ("answered", 1),
        ("reasked", 2),
        ("reserved", 3),
        ("active", 4),
        ("reasked", 10),
    ] {
        work.records.push_questions(decide::Questioned {
            name: name.to_string(),
            cell: "write".into(),
            run: RunId(1),
            engine: false,
            waits: true,
            withdrawn: false,
            at: Seq(at),
        });
    }
    for (name, version, at) in [
        ("answered", 1, 5),
        ("reasked", 2, 6),
        ("reserved", 3, 7),
        ("active", 4, 8),
    ] {
        keep(
            &mut work,
            Remark {
                at: Seq(at),
                question: name.to_string(),
                version: Seq(version),
                text: "Await the item.".to_string(),
                reservation: None,
                awaits: Some(Awaits::Item(12)),
            },
        );
    }
    keep(
        &mut work,
        Remark {
            at: Seq(9),
            question: "reserved".to_string(),
            version: Seq(3),
            text: "The owner decides.".to_string(),
            reservation: Some(Reservation::OwnerDecision),
            awaits: None,
        },
    );
    work.records.push_answers(decide::Answered {
        question: "answered".to_string(),
        version: Seq(1),
        option: 1,
        why: None,
        at: Seq(11),
    });

    let read = |work: &Work| {
        let before = decide::entries_read();
        let mut waits = BatchWaits::default();
        waits.reopened(item(1), work);
        let reads = decide::entries_read() - before;
        assert_eq!(waits.0, [((item(1), Seq(4)), Some((Seq(8), Awaits::Item(12))))].into(),);
        reads
    };
    read(&work); // Build the question index before counting reads of either history.
    let before = read(&work);
    for at in 12..76 {
        keep(
            &mut work,
            Remark {
                at: Seq(at),
                question: "answered".to_string(),
                version: Seq(1),
                text: "An older question's remark.".to_string(),
                reservation: None,
                awaits: None,
            },
        );
    }
    assert_eq!(read(&work), before, "extra history adds no reads on reopen");
}

/// The review of the holds that began `passed` reviews of four hours after the time `from`.
fn review(from: u64, passed: u64) -> Review {
    Review {
        from: Time(from),
        every: 4 * HOUR,
        passed,
    }
}

// Each kind of thing, as it comes to be and as it goes: what `now` holds that `before` did not is one entry each, and
// what `before` held that `now` does not is none, but main, which is told as it goes red and as it is red no more. A
// question asked anew is a new version of it; an observation is told once for each the work kept past those counted
// before; a work that ended otherwise than before, as an item reopened and cancelled between two calls, is told again;
// a nightly workflow that fails again after it passed is told again. A review of the holds that begins, at its time or
// as a policy is adopted, is told while an item is on hold, and an item put on hold within a review is told at the
// next. Fails where a thing that came is not told, is told twice, or a thing that went is told.
#[test]
fn each_thing_that_came_to_be_is_one_entry_and_each_that_went_is_none() {
    let base = one_of_each();
    let with = |change: &dyn Fn(&mut Watched)| {
        let mut set = base.clone();
        change(&mut set);
        set
    };
    let cases: Vec<(&str, Watched, Vec<Happened>)> = vec![
        ("nothing changed", base.clone(), vec![]),
        ("main went red", with(&|w| w.main_red = true), vec![Happened::MainRed]),
        (
            "an item was added",
            with(&|w| {
                w.added.insert(item(20));
            }),
            vec![Happened::Added { item: item(20) }],
        ),
        (
            "a nightly workflow failed",
            with(&|w| {
                w.nightly_failed.insert(workflow("bench.yml", 12));
            }),
            vec![Happened::NightlyFailed {
                workflow: "bench.yml".to_string(),
            }],
        ),
        (
            "a nightly workflow failed again after it passed",
            with(&|w| w.nightly_failed = [workflow("nightly.yml", 20)].into()),
            vec![Happened::NightlyFailed {
                workflow: "nightly.yml".to_string(),
            }],
        ),
        (
            "a nightly workflow that failed passed",
            with(&|w| w.nightly_failed.clear()),
            vec![],
        ),
        (
            "a nightly workflow did not run as it usually does",
            with(&|w| {
                w.nightly_unknown.insert(workflow("bench.yml", 13));
            }),
            vec![Happened::NightlyUnknown {
                workflow: "bench.yml".to_string(),
            }],
        ),
        (
            "a nightly workflow that did not run ran",
            with(&|w| w.nightly_unknown.clear()),
            vec![],
        ),
        (
            "the engine added an observation",
            with(&|w| {
                w.engine_observed.insert(13);
            }),
            vec![Happened::EngineObserved { number: 13 }],
        ),
        (
            "a round ended past the line of its time",
            with(&|w| {
                w.past_lines.insert((item(10), RunId(2), 1), (false, true));
            }),
            vec![Happened::PastLines {
                item: item(10),
                run: RunId(2),
                number: 1,
                cost: false,
                time: true,
            }],
        ),
        (
            "an item merged",
            with(&|w| {
                w.ended.insert(item(8), End::Merged);
            }),
            vec![Happened::Ended {
                item: item(8),
                end: End::Merged,
            }],
        ),
        (
            "an item was cancelled",
            with(&|w| {
                w.ended.insert(item(8), End::Cancelled);
            }),
            vec![Happened::Ended {
                item: item(8),
                end: End::Cancelled,
            }],
        ),
        (
            "an item was ended as merged outside the engine",
            with(&|w| {
                w.ended.insert(item(8), End::MergedOutside);
            }),
            vec![Happened::Ended {
                item: item(8),
                end: End::MergedOutside,
            }],
        ),
        (
            "an item that merged ends otherwise",
            with(&|w| {
                w.ended.insert(item(1), End::Cancelled);
            }),
            vec![Happened::Ended {
                item: item(1),
                end: End::Cancelled,
            }],
        ),
        (
            "an item was reopened",
            with(&|w| {
                w.ended.clear();
            }),
            vec![],
        ),
        (
            "the engine paused a work",
            with(&|w| {
                w.held.insert((item(9), Seq(3)));
            }),
            vec![Happened::Held { item: item(9) }],
        ),
        (
            "a work the engine paused was let on",
            with(&|w| {
                w.held.clear();
            }),
            vec![],
        ),
        (
            "a work came to wait at a limit",
            with(&|w| {
                w.at_limit.insert((item(9), "write".to_string(), 0));
            }),
            vec![Happened::AtLimit {
                item: item(9),
                cell: "write".to_string(),
            }],
        ),
        (
            "a work waiting at a limit was let go on",
            with(&|w| {
                w.at_limit.clear();
            }),
            vec![],
        ),
        (
            "a work waiting at a limit was let go on and came to its limit again",
            with(&|w| {
                w.at_limit.clear();
                w.at_limit.insert((item(8), "write".to_string(), 1));
            }),
            vec![Happened::AtLimit {
                item: item(8),
                cell: "write".to_string(),
            }],
        ),
        (
            "a work came to be stuck",
            with(&|w| {
                w.stuck.insert(item(9), None);
            }),
            vec![Happened::Stuck {
                item: item(9),
                why: None,
            }],
        ),
        (
            "a work's records came to be refused",
            with(&|w| {
                w.stuck.insert(item(4), Some("the store refused".to_string()));
            }),
            vec![Happened::Stuck {
                item: item(4),
                why: Some("the store refused".to_string()),
            }],
        ),
        (
            "a stuck work goes on",
            with(&|w| {
                w.stuck.clear();
            }),
            vec![],
        ),
        (
            "a question was asked",
            with(&|w| {
                w.questions.insert(question(9, "scope", 3, false));
            }),
            vec![Happened::Asked(question(9, "scope", 3, false))],
        ),
        (
            "a question was asked anew",
            with(&|w| {
                w.questions = [question(5, "scope", 11, false)].into();
            }),
            vec![Happened::Asked(question(5, "scope", 11, false))],
        ),
        (
            "the question of how to split a work was asked",
            with(&|w| {
                w.questions.insert(question(9, "split", 3, true));
            }),
            vec![Happened::Asked(question(9, "split", 3, true))],
        ),
        (
            "a question was answered",
            with(&|w| {
                w.questions.clear();
            }),
            vec![],
        ),
        (
            "a work kept two more observations",
            with(&|w| {
                w.observed.insert(item(6), 3);
            }),
            vec![
                Happened::Observed { item: item(6), nth: 2 },
                Happened::Observed { item: item(6), nth: 3 },
            ],
        ),
        (
            "a work kept its first observation",
            with(&|w| {
                w.observed.insert(item(9), 1);
            }),
            vec![Happened::Observed { item: item(9), nth: 1 }],
        ),
        (
            "an item of another project that an item depends on was cancelled",
            with(&|w| {
                w.cancelled_elsewhere.insert((item(9), item(90)));
            }),
            vec![Happened::CancelledElsewhere {
                item: item(9),
                other: item(90),
            }],
        ),
        (
            "an item of another project that was cancelled was reopened",
            with(&|w| {
                w.cancelled_elsewhere.clear();
            }),
            vec![],
        ),
        (
            "the next review of the holds began",
            with(&|w| w.review = Some(review(0, 2))),
            vec![Happened::Holds],
        ),
        (
            "a policy was adopted",
            with(&|w| w.review = Some(review(5 * HOUR, 0))),
            vec![Happened::Holds],
        ),
        (
            "the next review began with no item on hold",
            with(&|w| {
                w.on_hold = false;
                w.review = Some(review(0, 2));
            }),
            vec![],
        ),
        ("the review lost its period", with(&|w| w.review = None), vec![]),
    ];
    for (case, now, wanted) in cases {
        assert_eq!(happened(&base, &now), wanted, "{case}");
    }
    let red = with(&|w| w.main_red = true);
    assert_eq!(happened(&red, &base), vec![Happened::MainGreen], "main is red no more");
    let unheld = with(&|w| w.on_hold = false);
    assert_eq!(
        happened(&unheld, &base),
        vec![],
        "an item came to be on hold within a review"
    );
}

// Several things that came to be in one call are each told, in the order the entries are written: main red, nightly
// workflows failed and not run, what ended, an item of another project cancelled, pauses of the engine, works waiting
// at a limit, works stuck, questions, observations of the works and of the engine, rounds past their lines, and the
// items on hold. Fails where one is left out or they come in another order.
#[test]
fn several_things_that_came_to_be_together_are_told_in_one_order() {
    let now = Watched {
        main_red: true,
        ..one_of_each()
    };
    let found = happened(&Watched::default(), &now);
    assert_eq!(
        found,
        vec![
            Happened::MainRed,
            Happened::NightlyFailed {
                workflow: "nightly.yml".to_string(),
            },
            Happened::NightlyUnknown {
                workflow: "weekly.yml".to_string(),
            },
            Happened::Ended {
                item: item(1),
                end: End::Merged,
            },
            Happened::CancelledElsewhere {
                item: item(7),
                other: item(70),
            },
            Happened::Held { item: item(3) },
            Happened::AtLimit {
                item: item(8),
                cell: "write".to_string(),
            },
            Happened::Stuck {
                item: item(4),
                why: None,
            },
            Happened::Asked(question(5, "scope", 6, false)),
            Happened::Observed { item: item(6), nth: 1 },
            Happened::EngineObserved { number: 12 },
            Happened::PastLines {
                item: item(10),
                run: RunId(1),
                number: 1,
                cost: true,
                time: false,
            },
            Happened::Holds,
        ]
    );
}

// The first words of a reason are its first line, cut at the characters an entry gives, on a character's edge. Fails
// where a second line is given, a long line is given whole, or a cut splits a character.
#[test]
fn a_reason_is_given_by_its_first_line_cut_short() {
    assert_eq!(first_words("  It waits.\nAnd more.  "), "It waits.");
    assert_eq!(first_words(""), "");
    let long = "é".repeat(REASON_CHARS + 5);
    let cut = first_words(&long);
    assert_eq!(cut.chars().count(), REASON_CHARS + 1, "the cut and its mark");
    assert!(cut.ends_with('…'));
}

/// The flow of a project's architect, as far as the measurement needs it: its items stand at a root, and its one
/// cell, an agent's, watches the record of what happened, defined by the repository's file of it.
fn keeper() -> flow::Compiled {
    let text = r#"
        name = "keeper"
        root = true
        order = ["keep"]
        data = ["happened"]
        [limits]
        runs = 3
        returns = 2
        calls = 3
        leaves = 3
    "#;
    let keep = r#"
        title = "Keep the items"
        kind = "agent"
        line = "main"
        task = "Keep the items."
        watches = ["happened"]
        outputs = ["kept"]

        [kinds]
        happened = { latest_entries = 20 }
    "#;
    let source = flow::Source {
        flow: text.to_string(),
        cells: [("keep".to_string(), keep.to_string())].into(),
        files: test_support::texts(&[
            ("lines/main.toml", ""),
            ("blocks/kept.toml", "shown = true\n"),
            (
                "../data/happened.toml",
                include_str!("../../../../flow/data/happened.toml"),
            ),
        ]),
    };
    let has = flow::Has {
        sources: [HAPPENED.to_string()].into(),
        texts: crate::texts(),
        ..flow::Has::default()
    };
    flow::compile(&source, &has).expect("the flow of the architect compiles")
}

/// A writer and the merge, the flow of the project's items.
fn plain() -> flow::Compiled {
    let text = r#"
        name = "plain"
        order = ["write", "merge"]
        [limits]
        runs = 2
        returns = 2
        calls = 3
        leaves = 3
    "#;
    let write = "title = \"Write\"\nkind = \"agent\"\nline = \"main\"\ntask = \"Write.\"\n\
                 watches = [\"request\"]\noutputs = [\"text\"]\n[kinds]\nrequest = \"last_and_latest\"\n";
    let merge = "title = \"Merge\"\nkind = \"engine\"\nact = \"merge\"\nwatches = [\"text\"]\noutputs = [\"merged\"]\n";
    let source = flow::Source {
        flow: text.to_string(),
        cells: [("write", write), ("merge", merge)]
            .iter()
            .map(|(id, text)| (id.to_string(), text.to_string()))
            .collect(),
        files: test_support::texts(&[
            (&flow::waits_file(), include_str!("../../../../flow/agents/waits.toml")),
            (
                &flow::act_file("merge"),
                include_str!("../../../../flow/agents/acts/merge.toml"),
            ),
            ("lines/main.toml", ""),
            ("blocks/request.toml", "from = \"owner\"\n"),
            ("blocks/text.toml", ""),
            ("blocks/merged.toml", "shown = true\n"),
        ]),
    };
    let has = flow::Has {
        acts: ["merge".to_string()].into(),
        ..flow::Has::default()
    };
    flow::compile(&source, &has).expect("the definition compiles")
}

/// The flow of the project's items with a block of main, which the engine tells each head of main it reads, so that
/// whether main is red is read from its works: a writer that reads main, and the merge.
fn told_main() -> flow::Compiled {
    let text = r#"
        name = "told_main"
        order = ["write", "merge"]
        [limits]
        runs = 2
        returns = 2
        calls = 3
        leaves = 3
    "#;
    let write = "title = \"Write\"\nkind = \"agent\"\nline = \"main\"\ntask = \"Write.\"\n\
                 watches = [\"request\", \"main\"]\noutputs = [\"text\"]\n[kinds]\nrequest = \"last_and_latest\"\n\
                 main = \"latest\"\n";
    let merge = "title = \"Merge\"\nkind = \"engine\"\nact = \"merge\"\nwatches = [\"text\"]\noutputs = [\"merged\"]\n";
    let source = flow::Source {
        flow: text.to_string(),
        cells: [("write", write), ("merge", merge)]
            .iter()
            .map(|(id, text)| (id.to_string(), text.to_string()))
            .collect(),
        files: test_support::texts(&[
            (&flow::waits_file(), include_str!("../../../../flow/agents/waits.toml")),
            (
                &flow::act_file("merge"),
                include_str!("../../../../flow/agents/acts/merge.toml"),
            ),
            ("lines/main.toml", ""),
            ("blocks/request.toml", "from = \"owner\"\n"),
            ("blocks/main.toml", "from = \"main\"\n"),
            ("blocks/text.toml", ""),
            ("blocks/merged.toml", "shown = true\n"),
        ]),
    };
    let has = flow::Has {
        acts: ["merge".to_string()].into(),
        sources: [crate::MAIN.to_string()].into(),
        ..flow::Has::default()
    };
    flow::compile(&source, &has).expect("the definition compiles")
}

/// A work as the driver holds it, of the item of this number on the flow, of the project, depending on these items,
/// with these records, held at this standing; nothing else of it is worked out.
fn held(
    flow: &(Arc<flow::Compiled>, crate::On),
    n: u64,
    depends_on: Vec<ItemNumber>,
    work: Work,
    end: Option<End>,
) -> Held {
    let head = store::WorkHead {
        number: WorkNumber(n),
        item: ItemNumber(n),
        flow: flow.0.name.clone(),
        added: Time(n),
    };
    let first = store::First {
        title: format!("Item {n}"),
        level: Some("1".to_string()),
        project: Some("one".to_string()),
        depends_on,
        tags: Vec::new(),
        continues: None,
    };
    let item = store::Item::new(ItemNumber(n), Time(n), first, Vec::new());
    let mut held = Held::bare(head, item, flow.0.clone(), flow.1.clone(), Vec::new(), work, None);
    if let Some(end) = end {
        held.standing = Standing::Ended(end);
    }
    held.revision = crate::next_revision();
    held
}

#[test]
fn an_earlier_limit_name_must_identify_one_cell_on_the_installed_flow() {
    let plain = Arc::new(plain());
    let old = CellId::from("earlier");
    let middle = CellId::from("middle");
    let current = CellId::from("write");
    let mut now = flow::Outline::of(&plain);
    let mut before = now.clone();
    before.cells[0].id = old.clone();
    let mut between = before.clone();
    between.cells[0].id = middle.clone();
    between.earlier_ids.push(flow::Renumbering {
        ids: [(old.clone(), middle.clone())].into(),
        taken_out: Vec::new(),
    });
    now.earlier_ids.clone_from(&between.earlier_ids);
    now.earlier_ids.push(flow::Renumbering {
        ids: [(middle, current.clone())].into(),
        taken_out: Vec::new(),
    });
    let mut work = Work::default();
    work.added_on("before".to_string());
    let taken = work::Taken {
        at: Time(1),
        launch: None,
        applied: None,
        round: None,
    };
    work.onto(taken, Some("between".to_string()), flow::reading(&between, 0));
    work.onto(taken, Some("installed".to_string()), flow::reading(&now, 1));
    let mut sample = held(
        &(
            plain.clone(),
            crate::On::Installed {
                version: "installed".to_string(),
                outline: Arc::new(now.clone()),
            },
        ),
        1,
        Vec::new(),
        work,
        None,
    );
    sample.passed.extend([Arc::new(before), Arc::new(between)]);
    sample.wait_names = WaitNames::of(&sample.on, &sample.passed, &sample.work);
    let reference = WaitKey::CellLimit(old.clone(), 0);
    assert_eq!(reference.clone().on(&sample), Some(WaitKey::CellLimit(current, 0)));

    // The same spelling now belongs to a different cell, so the original reference is ambiguous.
    now.cells[1].id = old;
    sample.on = crate::On::Installed {
        version: "installed".to_string(),
        outline: Arc::new(now),
    };
    sample.wait_names = WaitNames::of(&sample.on, &sample.passed, &sample.work);
    assert_eq!(reference.on(&sample), None);
}

#[test]
fn an_unreadable_work_cannot_confirm_a_recognized_wait() {
    let plain = Arc::new(plain());
    let on = crate::On::installed_flow(&plain);
    let sample = held(&(plain, on), 1, Vec::new(), Work::default(), None);
    let decision = decide::Decision::Fault(decide::RecordFault::PlaceTwice(Seq(1)));
    let status = check::status(
        &sample,
        &decision,
        None,
        owner::Shared::default(),
        WaitKey::Paused(Seq(1)),
        "#1/pause/1",
    );
    assert!(matches!(status, OwnerWaitStatus::Undetermined(UncheckedWait::NoState)));
}

#[test]
fn a_driver_hold_cannot_confirm_a_recognized_wait() {
    let plain = Arc::new(plain());
    let on = crate::On::installed_flow(&plain);
    let mut sample = held(&(plain, on), 1, Vec::new(), Work::default(), None);
    engine::handle(
        &sample.brief.flow,
        &mut sample.work,
        Time(2).into(),
        engine::Event::Paused {
            by: decide::Pauser::Engine,
            why: Some("The last round failed.".to_string()),
            waits_for: Vec::new(),
            batch: None,
        },
    )
    .unwrap();
    let pause = decide::pause(&sample.work.records).unwrap().at;
    let status = |sample: &Held| {
        let decision = decide::decide(&sample.flow.flow, &sample.work.records);
        check::status(
            sample,
            &decision,
            None,
            owner::Shared::default(),
            WaitKey::Paused(pause),
            &format!("#1/pause/{}", pause.0),
        )
    };
    assert!(matches!(status(&sample), OwnerWaitStatus::Waiting(_)));
    sample.hold_at_fault(sample.work.clone(), None, Time(3), None);
    assert!(matches!(
        status(&sample),
        OwnerWaitStatus::Undetermined(UncheckedWait::HeldAtFault)
    ));
}

#[test]
fn a_write_recheck_says_when_the_history_limit_leaves_candidates_unchecked() {
    let mut flow = plain();
    let request = BlockId::from("request");
    let approval = BlockId::from("approval");
    let consent = BlockId::from("consent");
    let name = decide::TestName::from("may_write");
    for block in [&approval, &consent] {
        let mut declared = flow.blocks[&request].clone();
        declared.file = format!("blocks/{block}.toml");
        declared.values = Some(vec!["yes".to_string(), "no".to_string()]);
        flow.blocks.insert(block.clone(), declared);
    }
    flow.tests
        .insert(name.clone(), "The owner approved and consented".to_string());
    let mut cells = flow.flow.cells().to_vec();
    cells[0].requires.push(decide::Condition::Test(name.clone()));
    let test = decide::Test {
        kind: decide::TestKind::All,
        reads: vec![approval.clone(), consent.clone()],
        is: Some("yes".to_string()),
        answer: None,
    };
    let outsiders = [&request, &approval, &consent]
        .into_iter()
        .map(|block| {
            (
                block.clone(),
                decide::Outsiders {
                    people: true,
                    ..Default::default()
                },
            )
        })
        .collect();
    flow.flow = decide::Flow::new(cells, [(name, test)].into(), outsiders).expect("the flow has the approval gate");
    let flow = Arc::new(flow);
    let on = crate::On::installed_flow(&flow);
    let recheck = |attempts| {
        let mut work = Work::default();
        let mut at = 0;
        let mut write = |block: &BlockId, value: Option<&str>| {
            at += 1;
            work.records.push_written(decide::Written {
                block: block.clone(),
                by: decide::Outsider::Person,
                matters: true,
                value: value.map(str::to_string),
                empty: false,
                said_to: None,
                exchange: None,
                at: Seq(at),
            });
        };
        write(&request, None);
        for _ in 0..attempts {
            write(&approval, Some("no"));
            write(&consent, Some("yes"));
            write(&consent, Some("no"));
            write(&approval, Some("yes"));
        }
        let sample = held(&(flow.clone(), on.clone()), 1, Vec::new(), work, None);
        let decision = sample.kept().decision();
        assert!(matches!(decision, decide::Decision::Wait { .. }));
        check::status(
            &sample,
            &decision,
            None,
            owner::Shared::default(),
            WaitKey::Write(approval.clone(), None),
            "#1/write/approval",
        )
    };
    assert!(matches!(
        recheck(32),
        OwnerWaitStatus::Undetermined(UncheckedWait::NoEvidence)
    ));
    assert!(
        matches!(
            recheck(33),
            OwnerWaitStatus::Undetermined(UncheckedWait::WriteCheckLimit)
        ),
        "a write at a place left unchecked has its own reason"
    );
}

#[test]
fn a_write_wait_with_unordered_history_does_not_copy_the_work() {
    let mut flow = plain();
    let request = BlockId::from("request");
    let mut cells = flow.flow.cells().to_vec();
    cells[0].requires.push(decide::Condition::Is {
        block: request.clone(),
        value: "yes".to_string(),
    });
    cells[0].outputs.push(request.clone());
    let writer = flow
        .flow
        .outsiders(&request)
        .expect("a person writes the request")
        .clone();
    flow.flow = decide::Flow::new(cells, BTreeMap::new(), [(request.clone(), writer)].into())
        .expect("the flow has the request gate");
    let flow = Arc::new(flow);
    let on = crate::On::installed_flow(&flow);

    let mut work = ran_once();
    work.records.change_in_place(|lists| lists.returned[0].at = Seq(4));
    work.records.push_finished(decide::Finished {
        run: RunId(1),
        at: Seq(3),
        writes: Vec::new(),
        dealt_with: None,
        waits_for: None,
        waits_for_questions: None,
    });
    let mut by_cell = work.clone();
    by_cell.records.change_in_place(|lists| {
        lists.finished[0].writes.push(decide::Write {
            block: request.clone(),
            meaning_unchanged: false,
            value: Some("yes".to_string()),
            empty: false,
        });
    });
    work.records.push_written(decide::Written {
        block: request.clone(),
        by: decide::Outsider::Person,
        matters: true,
        value: Some("yes".to_string()),
        empty: false,
        said_to: None,
        exchange: None,
        at: Seq(5),
    });
    let check = |work| {
        let sample = held(&(flow.clone(), on.clone()), 1, Vec::new(), work, None);
        assert!(!sample.work.records.orderly());
        let decision = sample.kept().decision();
        assert!(!matches!(decision, decide::Decision::Fault(_)));
        let built = decide::indexes_built();
        let status = check::status(
            &sample,
            &decision,
            None,
            owner::Shared::default(),
            WaitKey::Write(request.clone(), None),
            "#1/write/request",
        );
        assert_eq!(decide::indexes_built(), built, "no index built from a copy of the work");
        status
    };
    assert!(matches!(
        check(work),
        OwnerWaitStatus::Undetermined(UncheckedWait::NoHistory)
    ));
    assert!(matches!(
        check(by_cell),
        OwnerWaitStatus::Undetermined(UncheckedWait::NoEvidence)
    ));
}

/// A work's records with a pause a person made, waiting for these items: kept from before the item's hold, it holds
/// nothing.
fn paused(waits_for: Vec<u64>) -> Work {
    let mut work = Work::default();
    work.records.push_pauses(decide::Pause {
        paused: true,
        at: Seq(1),
        by: Pauser::Person,
        why: Some("It waits.".to_string()),
        waits_for,
        batch: None,
        waits_on_owner: false,
    });
    work
}

/// A driver opened on a store of its own, in this directory, with the flows of the architect and of the project's
/// items, with and without a block of main, the project `one` having three slots.
fn opened(dir: &tempfile::TempDir, now: Time) -> Driver {
    let store = store::Store::open(dir.path().join("store.db")).expect("the store opens");
    let (driver, _) = Driver::open(
        Box::new(store),
        vec![keeper(), plain(), told_main()],
        [("one".to_string(), 3)].into(),
        None,
        now,
        crate::Launch::new("test", &["claude"]),
    )
    .expect("the driver opens");
    driver
}

/// The flow installed of this name, and the version a work on it is on.
fn installed(driver: &Driver, name: &str) -> (Arc<flow::Compiled>, crate::On) {
    let flow = driver.flows[name].flow.clone();
    let on = crate::On::installed_flow(&flow);
    (flow, on)
}

/// Puts these works into what the driver holds, behind its back.
fn hold(driver: &mut Driver, works: Vec<Held>) {
    for one in works {
        driver.of_item.insert(one.item.number, one.head.number);
        driver.works.insert(one.head.number, one);
    }
}

// A thing that happened whose parts the records do not give is told all the same, the words for what was not found
// standing in each such part: an observation of a work whose runs kept none, a question whose entry is not in the
// work's records, and an item of another project the driver does not hold. Fails where the entry is dropped, as it was where a lookup failed, or a part is left empty.
#[test]
fn a_thing_whose_parts_the_records_do_not_give_is_told_all_the_same() {
    let dir = tempfile::tempdir().expect("a directory for the store");
    let mut driver = opened(&dir, Time(1_800_000_000_000));
    let (keeping, items) = (installed(&driver, "keeper"), installed(&driver, "plain"));
    let works = vec![
        held(&keeping, 1, Vec::new(), Work::default(), None),
        held(&items, 2, Vec::new(), Work::default(), None),
    ];
    hold(&mut driver, works);
    let not_found = "(not found in the records)";
    let two = format!("{} \"Item 2\"", item(2));
    let cases = [
        (
            Happened::Observed { item: item(2), nth: 1 },
            format!("{not_found} of {two} reported an observation: {not_found}"),
        ),
        (
            Happened::Asked(question(2, "scope", 3, false)),
            format!("{not_found} of {two} asked the owner the question scope, version {not_found}."),
        ),
        (
            Happened::CancelledElsewhere {
                item: item(2),
                other: item(99),
            },
            format!(
                "{} of the project {not_found}, which {two} depends on, was cancelled by {not_found}.",
                item(99)
            ),
        ),
        (
            Happened::EngineObserved { number: 7 },
            format!("The engine added the observation O7: {not_found}"),
        ),
    ];
    for (happened, wanted) in cases {
        let entry = driver.entry(WorkNumber(1), &happened);
        let (_, text) = entry.unwrap_or_else(|| panic!("no entry is written of {happened:?}"));
        assert_eq!(text, wanted, "{happened:?}");
    }
}

/// A driver whose project's main is red by the full workflow `gate.yml` alone, found in the run of this number, where
/// there is one.
fn red_by_a_workflow(found_in: Option<u64>) -> (tempfile::TempDir, Driver) {
    let dir = tempfile::tempdir().expect("a directory for the store");
    let mut driver = opened(&dir, Time(1_800_000_000_000));
    let (keeping, items) = (installed(&driver, "keeper"), installed(&driver, "told_main"));
    let (commit, head) = ("c".repeat(40), "a".repeat(40));
    let mut work = Work::default();
    work.moments.push(work::Moment {
        from: Seq(1),
        at: Time(100),
        launch: None,
        applied: None,
    });
    let told = (decide::BlockId(crate::MAIN.to_string()), Seq(1));
    work.contents.insert(told, format!("Main is at {head}.").into());
    let asking = "run/2/round/1";
    let mut on_main = checked(asking, true, &head);
    on_main.source = work::timed::Source::MainFull;
    on_main.workflow = "gate.yml".to_string();
    on_main.tests = Vec::new();
    on_main.run = found_in;
    on_main.jobs = vec![work::timed::Job {
        name: "gate".to_string(),
        millis: Some(1_000),
        queued_millis: None,
        passed: Some(false),
        named_check: false,
        machine: None,
        runner: None,
        created_at: None,
        failed_step: None,
        cut_off: false,
        stopped_step: None,
    }];
    for (at, reading) in [checked(asking, true, &commit), on_main].into_iter().enumerate() {
        let at = Seq(2 + at as u64);
        work.timed.push(work::timed::Timed { at, reading });
    }
    let works = vec![
        held(&keeping, 1, vec![ItemNumber(2)], Work::default(), None),
        held(&items, 2, Vec::new(), work, None),
    ];
    hold(&mut driver, works);
    (dir, driver)
}

// Main red by a full workflow alone, which the check before a merge ran on main's head (`main_full`) with no test or
// check failing there, is told to the architect by the workflow's name. Fails where the entry names only the tests and
// checks that fail, as it said that what failed was not found.
#[test]
fn main_red_by_a_full_workflow_alone_is_told_by_the_workflows_name() {
    let (_dir, driver) = red_by_a_workflow(None);
    let (_, text) = (driver.entry(WorkNumber(1), &Happened::MainRed)).expect("an entry is written");
    assert_eq!(text, "Main of the project went red: gate.yml failed on its head.");
}

// Such a red main whose failure a run of CI found is told with that run, at its address where the project's runs have
// one. Fails where the run is left out.
#[test]
fn main_red_is_told_with_the_run_that_found_the_failure() {
    let (_dir, mut driver) = red_by_a_workflow(Some(7));
    driver.hold_run_pages([("one".to_string(), "https://github.example/runs/".to_string())].into());
    let (_, text) = (driver.entry(WorkNumber(1), &Happened::MainRed)).expect("an entry is written");
    assert_eq!(
        text,
        "Main of the project went red: gate.yml failed, in the run https://github.example/runs/7 on its head."
    );
}

// Two rounds of one cell of one item that went past their lines are told apart, each by its run and its round. Fails
// where an entry names neither, so that the two read alike.
#[test]
fn two_rounds_past_their_lines_are_each_told_with_its_run_and_round() {
    let dir = tempfile::tempdir().expect("a directory for the store");
    let mut driver = opened(&dir, Time(1_800_000_000_000));
    let (keeping, items) = (installed(&driver, "keeper"), installed(&driver, "plain"));
    let mut ran = ran_once();
    ran.spent.insert(
        (RunId(1), 1),
        work::Spent {
            took: work::Took {
                usd_micros: 2_500_000,
                unpriced: true,
                ..work::Took::NOTHING
            },
            ..work::Spent::NOTHING
        },
    );
    ran.measured.push(work::Measured {
        at: Seq(4),
        run: RunId(1),
        round: 1,
        attempt: 1,
        measures: work::Measures {
            model_calls: 41,
            ..work::Measures::default()
        },
    });
    // A second try of the round made more calls.
    ran.measured.push(work::Measured {
        at: Seq(5),
        run: RunId(1),
        round: 1,
        attempt: 2,
        measures: work::Measures {
            model_calls: 2,
            ..work::Measures::default()
        },
    });
    let works = vec![
        held(&keeping, 1, Vec::new(), Work::default(), None),
        held(&items, 2, Vec::new(), ran, None),
    ];
    hold(&mut driver, works);
    let told = |number: usize| {
        let happened = Happened::PastLines {
            item: item(2),
            run: RunId(1),
            number,
            cost: false,
            time: true,
        };
        driver.entry(WorkNumber(1), &happened).expect("an entry is written").1
    };
    let wanted = |number: usize, took: &str| {
        format!(
            "Round {number} of run 1 of write of {} \"Item 2\" went past the line the engine draws from past rounds, \
             in how long it took. It made {took}.",
            item(2)
        )
    };
    let unknown = "(not found in the records) calls to the model and cost (not found in the records)";
    assert_eq!(
        [told(1), told(2)],
        [
            wanted(
                1,
                "43 calls to the model and cost at least $2.50, as some of it is not known"
            ),
            wanted(2, unknown)
        ]
    );
}

// Main red by a test that failed on its head and by one that passed there and took longer than the project's limit for one
// test is told to the architect by what each came to: the one failed, the other took longer than the limit the
// declaration writes, with what it took. Fails where a test red only for its time is said to have failed.
#[test]
fn main_red_by_a_test_only_over_the_limit_is_told_as_taking_longer_and_not_as_failing() {
    let dir = tempfile::tempdir().expect("a directory for the store");
    let mut driver = opened(&dir, Time(1_800_000_000_000));
    let (keeping, items) = (installed(&driver, "keeper"), installed(&driver, "told_main"));
    let (commit, head) = ("c".repeat(40), "a".repeat(40));
    let mut work = Work::default();
    work.moments.push(work::Moment {
        from: Seq(1),
        at: Time(100),
        launch: None,
        applied: None,
    });
    let told = (decide::BlockId(crate::MAIN.to_string()), Seq(1));
    work.contents.insert(told, format!("Main is at {head}.").into());
    let asking = "run/2/round/1";
    let mut on_main = checked(asking, false, &head);
    on_main.tests = vec![
        work::timed::Test {
            test: work::timed::NamedTest::of("unit", "broken"),
            passed: false,
            millis: Some(10),
            over_line: false,
            machine: None,
        },
        work::timed::Test {
            test: work::timed::NamedTest::of("unit", "slow"),
            passed: true,
            millis: Some(535),
            over_line: true,
            machine: None,
        },
    ];
    for (at, reading) in [checked(asking, true, &commit), on_main].into_iter().enumerate() {
        let at = Seq(2 + at as u64);
        work.timed.push(work::timed::Timed { at, reading });
    }
    let works = vec![
        held(&keeping, 1, vec![ItemNumber(2)], Work::default(), None),
        held(&items, 2, Vec::new(), work, None),
    ];
    hold(&mut driver, works);
    let entry = |driver: &Driver| {
        (driver.entry(WorkNumber(1), &Happened::MainRed))
            .expect("an entry is written")
            .1
    };
    assert_eq!(
        entry(&driver),
        "Main of the project went red: broken failed, slow took longer than the project's limit for one test (535 ms) \
         on its head."
    );
    let project = (driver.works.every())
        .find_map(|held| held.item.project.clone())
        .expect("the works' project");
    driver.test_limit.insert(project, Some(200));
    assert_eq!(
        entry(&driver),
        "Main of the project went red: broken failed, slow took longer than the limit of 200 ms (535 ms) on its head."
    );
}

/// A reading of a run of the check before a merge, of fifty tests that passed, on this commit, by the full workflows
/// or the fast one.
fn checked(asking: &str, full: bool, commit: &str) -> work::timed::Reading {
    let source = match full {
        true => work::timed::Source::Full,
        false => work::timed::Source::Fast,
    };
    work::timed::Reading {
        asking: asking.to_string(),
        source,
        commit: commit.to_string(),
        workflow: "ci.yml".to_string(),
        again: 0,
        slice: 0,
        measure: String::new(),
        base: None,
        steps: Vec::new(),
        run: None,
        picked: None,
        jobs: Vec::new(),
        tests: (0..50)
            .map(|n| work::timed::Test {
                test: work::timed::NamedTest::of("unit", &format!("test_{n}")),
                passed: true,
                millis: Some(10),
                over_line: false,
                machine: None,
            })
            .collect(),
        measured_slice: None,
    }
}

// What working out what an architect watches costs in each call of the driver, on a project of a root and two hundred
// works, of which a hundred and seventy have ended and thirty are paused, a third of those waiting for an item that has
// not ended and having run the check before a merge, its readings of fifty tests on its commit and on the head of main.
// What it holds is counted, and the counts do not grow with the works, so fewer works hold it as well as a project the
// size of a real one, whose thousand works took 0.15 to 0.25 s in two full runs of 8 December 2026. In each call one
// work changed, as one thing happened to it: only that work is worked out again, whether main is red is not, nothing is
// told, as nothing came to be, and the set is worked out of the thirty works going on alone, the ends having been told
// by the first call. Then a work merges, which whether main is red is read from: it is worked out again once. The time
// a call takes, and the time of the call in which whether main is red is worked out again, are printed (run the test
// with `--no-capture` to read them); no time fails it, as a shared machine's time says nothing of the code, and a cost
// that grows with the works shows as more than the one work worked out again. Measured in CI on 2026-12-06, before main
// and the rounds past their lines were watched, of a thousand works: 2.3 ms a call on average. Ten calls, each changing
// another of the last ten works, hold that as well as more would: the hundred calls the test made at first took about
// 230 ms at that rate (worked out, not measured), past the limit for one test run before every merge (`test_too_long`
// of the declaration, 200 ms). Fails where more than the one work that changed is worked out again in a call, or
// whether main is red is worked out again where nothing it is read from changed, or not once where something did, or
// where the set is worked out of a work whose end was told.
#[test]
fn working_out_what_an_architect_watches_reads_again_only_the_work_that_changed() {
    let dir = tempfile::tempdir().expect("a directory for the store");
    let now = Time(1_800_000_000_000);
    let mut driver = opened(&dir, now);
    let (keeping, items) = (installed(&driver, "keeper"), installed(&driver, "plain"));
    const WORKS: u64 = 200;
    const ENDED: u64 = 170;
    let mut all = vec![held(
        &keeping,
        1,
        (2..=WORKS + 1).map(ItemNumber).collect(),
        Work::default(),
        None,
    )];
    for n in 2..=WORKS + 1 {
        let work = match n {
            n if n <= ENDED + 1 => held(&items, n, Vec::new(), Work::default(), Some(End::Merged)),
            n if n % 3 == 0 => {
                let mut work = paused(vec![n - 1]);
                let asking = format!("run/{n}/round/1");
                let (commit, head) = (format!("{n:040x}"), format!("{:040x}", n + WORKS));
                for (at, reading) in [
                    checked(&asking, true, &commit),
                    checked(&asking, false, &commit),
                    checked(&asking, false, &head),
                ]
                .into_iter()
                .enumerate()
                {
                    let at = Seq(2 + at as u64);
                    work.timed.push(work::timed::Timed { at, reading });
                }
                held(&items, n, Vec::new(), work, None)
            }
            n => held(&items, n, Vec::new(), paused(Vec::new()), None),
        };
        all.push(work);
    }
    hold(&mut driver, all);
    let mut todos = Vec::new();
    driver
        .notice(now, &mut todos)
        .expect("the first call works the set out");
    assert_eq!(driver.watched["one"].ended.len(), ENDED as usize);
    const CALLS: u64 = 10;
    let (mut longest, mut total) = (std::time::Duration::ZERO, std::time::Duration::ZERO);
    for call in 0..CALLS {
        let changed = WorkNumber(WORKS + 1 - call);
        driver.works.get_mut(&changed).expect("the work is held").held.revision = crate::next_revision();
        WORKED_OUT.with(|worked_out| worked_out.set(0));
        RED_WORKED_OUT.with(|worked_out| worked_out.set(0));
        SET_READ.with(|read| read.set(0));
        let began = std::time::Instant::now();
        driver.notice(now, &mut todos).expect("the call works the set out");
        let took = began.elapsed();
        (longest, total) = (longest.max(took), total + took);
        assert_eq!(
            WORKED_OUT.with(|worked_out| worked_out.get()),
            1,
            "only the work that changed"
        );
        assert_eq!(
            RED_WORKED_OUT.with(|worked_out| worked_out.get()),
            0,
            "whether main is red, where nothing it is read from changed"
        );
        assert_eq!(
            SET_READ.with(|read| read.get()),
            (WORKS - ENDED) as usize,
            "the works going on, and none whose end was told"
        );
    }
    assert_eq!(todos, Vec::new(), "nothing came to be, and nothing is told");
    let merged = WorkNumber(WORKS + 1);
    let change = driver.works.get_mut(&merged).expect("the work is held");
    change.held.work.merges.push(work::Merged {
        at: Seq(9),
        checked: format!("{:040x}", 1),
        commit: format!("{:040x}", 2),
    });
    change.held.revision = crate::next_revision();
    drop(change);
    RED_WORKED_OUT.with(|worked_out| worked_out.set(0));
    let began = std::time::Instant::now();
    driver.notice(now, &mut todos).expect("the call works the set out");
    let red_took = began.elapsed();
    assert_eq!(
        RED_WORKED_OUT.with(|worked_out| worked_out.get()),
        1,
        "whether main is red, once a merge it is read from was kept"
    );
    println!(
        "working out what the architect watches of {WORKS} works: {:?} a call on average, {longest:?} at most; \
         {red_took:?} in the call that works out again whether main is red",
        total / CALLS as u32
    );
}

/// The work held as the driver holds it, now at this standing, as a step of it would leave it: a new revision.
fn stands(driver: &mut Driver, work: WorkNumber, standing: Standing) {
    let change = driver.works.get_mut(&work).expect("the work is held");
    change.held.standing = standing;
    change.held.revision = crate::next_revision();
}

/// What a call of the driver tells the architect of the project `one`, the work 1, as [`Driver::notice`] works it out
/// ([`Driver::told_now`]), the entries not written, since the works are held behind the store's back.
fn call(driver: &mut Driver, now: Time) -> Vec<Happened> {
    (driver
        .told_now(now, &super::Handoff::None)
        .expect("the watch is read")
        .into_iter())
    .find(|(work, _)| *work == WorkNumber(1))
    .map(|(_, found)| found.happened)
    .unwrap_or_default()
}

// A work whose end was told is kept apart from the works the sets are worked out of, and is read for whether it ended
// alone: its records changing while it ends as it did, as by words in its talk, tells nothing; reopened and ended
// again, it is told again, and what was told of it before, its observation, is not; while it is kept apart, an item of
// another project that depends on it reads it as cancelled. Fails where an end is told twice with no reopening
// between, is not told after a reopening, an observation told before is told again, an end kept apart is not read as
// an end, or a change of its records that the sets do not read works it out again.
#[test]
fn a_work_whose_end_was_told_is_kept_apart_and_told_again_only_once_it_ended_again() {
    let dir = tempfile::tempdir().expect("a directory for the store");
    let now = Time(1_800_000_000_000);
    let mut driver = opened(&dir, now);
    let (keeping, items) = (installed(&driver, "keeper"), installed(&driver, "plain"));
    let observing = Work {
        observed: work::observations::Observations::for_part(
            [work::Observed {
                run: RunId(1),
                round: 1,
                n: 1,
            }]
            .into(),
        ),
        ..Work::default()
    };
    let mut elsewhere = held(&items, 4, vec![ItemNumber(2)], paused(Vec::new()), None);
    elsewhere.item.project = Some("two".to_string());
    let works = vec![
        held(&keeping, 1, vec![ItemNumber(2), ItemNumber(3)], Work::default(), None),
        held(&items, 2, Vec::new(), observing, None),
        held(&items, 3, Vec::new(), paused(vec![2]), None),
        elsewhere,
    ];
    hold(&mut driver, works);
    assert_eq!(call(&mut driver, now), [], "a project watched for the first time");
    stands(&mut driver, WorkNumber(2), Standing::Ended(End::Cancelled));
    let cancel = vec![Happened::Ended {
        item: item(2),
        end: End::Cancelled,
    }];
    assert_eq!(call(&mut driver, now), cancel);
    assert!(driver.beside_watched.told_ended.contains_key(&WorkNumber(2)));
    assert!(
        !driver.of_works.contains_key(&WorkNumber(2)),
        "the sets are worked out without it"
    );
    assert!(
        ended_in(
            &driver.of_item,
            &driver.of_works,
            &driver.beside_watched.told_ended,
            &item(2)
        )
        .is_some(),
        "kept apart, it is read as ended"
    );
    let of = driver.of_works.clone();
    let (two, _) = driver.watched_of("two", &BTreeSet::new(), &of);
    assert_eq!(
        two.cancelled_elsewhere,
        BTreeSet::from([(item(4), item(2))]),
        "an item of another project reads it as cancelled"
    );
    // Its records change, as by words in its talk, and it ends as it did: nothing is new, and nothing of it is worked
    // out again.
    stands(&mut driver, WorkNumber(2), Standing::Ended(End::Cancelled));
    WORKED_OUT.with(|worked_out| worked_out.set(0));
    assert_eq!(call(&mut driver, now), [], "nothing new");
    assert_eq!(
        WORKED_OUT.with(|worked_out| worked_out.get()),
        0,
        "a change the sets do not read"
    );
    // Reopened, it comes back, its observation told before; ended again, it is told again.
    stands(&mut driver, WorkNumber(2), Standing::Going);
    assert_eq!(
        call(&mut driver, now),
        [],
        "a reopening is no entry, and the observation was told"
    );
    stands(&mut driver, WorkNumber(2), Standing::Ended(End::Cancelled));
    assert_eq!(call(&mut driver, now), cancel, "told again, as the first time");
}

// A work kept apart as an end told that takes a reading of the checks after its end, as one can come in just after a
// cancel, comes back for the call: whether main is red is worked out again, as the readings of every work are read
// for it, and nothing is told of its end again; then it is kept apart again, and a call with nothing changed works out
// nothing. Fails where a reading of an ended work leaves whether main is red as it was, where the work's end is told
// again, or where it is not kept apart again.
#[test]
fn a_reading_taken_by_a_work_kept_apart_works_out_again_whether_main_is_red() {
    let dir = tempfile::tempdir().expect("a directory for the store");
    let now = Time(1_800_000_000_000);
    let mut driver = opened(&dir, now);
    let (keeping, items) = (installed(&driver, "keeper"), installed(&driver, "plain"));
    let works = vec![
        held(&keeping, 1, vec![ItemNumber(2)], Work::default(), None),
        held(&items, 2, Vec::new(), Work::default(), None),
    ];
    hold(&mut driver, works);
    assert_eq!(call(&mut driver, now), []);
    stands(&mut driver, WorkNumber(2), Standing::Ended(End::Cancelled));
    let told = call(&mut driver, now);
    assert!(
        told.contains(&Happened::Ended {
            item: item(2),
            end: End::Cancelled
        }),
        "{told:?}"
    );
    assert!(driver.beside_watched.told_ended.contains_key(&WorkNumber(2)));
    let change = driver.works.get_mut(&WorkNumber(2)).expect("the work is held");
    let reading = checked("run/2/round/1", true, &format!("{:040x}", 2));
    change.held.work.timed.push(work::timed::Timed { at: Seq(9), reading });
    change.held.revision = crate::next_revision();
    drop(change);
    RED_WORKED_OUT.with(|worked_out| worked_out.set(0));
    assert_eq!(call(&mut driver, now), [], "its end is not told again");
    assert_eq!(
        RED_WORKED_OUT.with(|worked_out| worked_out.get()),
        1,
        "whether main is red, once"
    );
    assert!(
        driver.beside_watched.told_ended.contains_key(&WorkNumber(2)),
        "kept apart again"
    );
    RED_WORKED_OUT.with(|worked_out| worked_out.set(0));
    WORKED_OUT.with(|worked_out| worked_out.set(0));
    assert_eq!(call(&mut driver, now), []);
    assert_eq!(
        RED_WORKED_OUT.with(|worked_out| worked_out.get()),
        0,
        "nothing changed since"
    );
    assert_eq!(
        WORKED_OUT.with(|worked_out| worked_out.get()),
        0,
        "nothing changed since"
    );
}

// What was told of a work kept apart is put into the set the call compares with as it comes back: its end, its count of
// observations and its rounds past their lines, so that none of it is new. Fails where any of them is left out.
#[test]
fn what_was_told_of_a_work_kept_apart_is_put_into_the_set_it_comes_back_to() {
    let dir = tempfile::tempdir().expect("a directory for the store");
    let mut driver = opened(&dir, Time(1_800_000_000_000));
    driver.watched.insert("one".to_string(), Watched::default());
    let told = ToldEnd {
        revision: 1,
        item: item(2),
        project: Some("one".to_string()),
        end: End::Merged,
        main: (0, 0, None, true),
        rounds_ended: 2,
        observed: 3,
        past: vec![(RunId(4), 2, true, false)],
    };
    driver.told_before(&told);
    let set = &driver.watched["one"];
    assert_eq!(set.ended, BTreeMap::from([(item(2), End::Merged)]));
    assert_eq!(set.observed, BTreeMap::from([(item(2), 3)]));
    assert_eq!(
        set.past_lines,
        BTreeMap::from([((item(2), RunId(4), 2), (true, false))])
    );
}

/// A work's records with one run of the writer that started and whose one round ended.
fn ran_once() -> Work {
    let mut work = Work::default();
    let run = RunId(1);
    work.records.push_started(decide::Started {
        run,
        cell: "write".into(),
        at: Seq(1),
        because: Vec::new(),
        basis: Default::default(),
    });
    work.records.push_rounds(decide::Round { run, at: Seq(2) });
    work.records.push_returned(decide::Returned {
        run,
        at: Seq(3),
        ended: decide::Ending::CameBack,
        calls_line: None,
        failed: None,
    });
    work
}

/// The policy by which a line is worked out from this many values.
fn judging_by(samples: usize) -> crate::Policy {
    crate::Policy {
        samples,
        program: Some("claude".to_string()),
        model_of: Box::new(|_, model| model.to_string()),
        new_session_at: Box::new(|_, _, _| None),
        model: Box::new(|_, _, _| Some("opus".to_string())),
        changed: None,
        warm: Default::default(),
    }
}

/// A driver of the architect's flow and the plain one that judges rounds by this many values.
fn opened_judging(dir: &tempfile::TempDir, now: Time, samples: usize) -> Driver {
    let store = store::Store::open(dir.path().join("store.db")).expect("the store opens");
    let (driver, _) = Driver::open(
        Box::new(crate::accounts::with_account_in_use(store, "claude")),
        vec![keeper(), plain()],
        [("one".to_string(), 3)].into(),
        Some(judging_by(samples)),
        now,
        crate::Launch::new("test", &["claude"]),
    )
    .expect("the driver opens");
    driver
}

// A work with many old rounds, none of them judged since the judgments were made anew as lines were to be worked out
// from more values, has them judged by going through the history once: each value leaves the lists and joins them
// again at most once, however many the rounds are. What is found past a line is what judging every round at once
// finds. Fails where each old round takes out and puts back what ended since it began, which held the engine's loop for
// over a minute.
#[test]
fn the_old_rounds_of_a_work_not_judged_before_are_judged_going_through_the_history_once() {
    const ROUNDS: u64 = 40;
    let dir = tempfile::tempdir().expect("a directory for the store");
    let now = Time(1_800_000_000_000);
    let mut driver = opened_judging(&dir, now, 2);
    let items = installed(&driver, "plain");
    let (old, other) = (WorkNumber(2), WorkNumber(3));
    let works = [old, other].map(|number| {
        let mut part = judged::Part::default();
        for run in 1..=ROUNDS {
            // The rounds of the two works by turns, one of each work far longer than the others.
            let ms = if run == ROUNDS / 2 { 900 } else { 10 };
            judged::kept::tests::took(&mut part, number, run, false, 1_000 * run + 5 * number.0, ms);
        }
        let mut held = held(&items, number.0, Vec::new(), Work::default(), None);
        held.part = Arc::new(part).into();
        held
    });
    hold(&mut driver, works.into());
    driver.past_lines(&[old, other].into(), now);
    driver.policy = Some(judging_by(3));
    driver.past_lines(&[other].into(), now);
    let read = driver.history_values_read();
    let past = driver.past_lines(&[old].into(), now);
    let read = driver.history_values_read() - read;
    let values = 2 * ROUNDS as usize;
    assert!(
        read <= 2 * values,
        "{read} values read of a history of {values} to judge {ROUNDS} rounds"
    );
    let at_once: Vec<Past> = (driver.judged(Some(old), now).rounds.into_iter())
        .map(|((_, run, number), round)| {
            let past = |against: Option<judged::Against>| against.is_some_and(|against| against.past());
            (run, number, past(round.cost), past(round.time))
        })
        .filter(|(_, _, cost, time)| *cost || *time)
        .collect();
    assert_eq!(at_once, [(RunId(ROUNDS / 2), 1, false, true)]);
    assert_eq!(past, BTreeMap::from([(old, at_once)]));
}

// Where the architect watches a work whose round ended, the rounds past their lines are judged of the works of that
// work's flow alone: what the architect's own work adds to the judgments, on a flow of its own, is not worked out,
// though it grew. Fails where every work held has its part worked out, which read every round and call of the
// architect's work at nearly every step, an engineer's round ending at each.
#[test]
fn the_rounds_past_their_lines_are_judged_of_the_works_of_the_flow_watched_alone() {
    let dir = tempfile::tempdir().expect("a directory for the store");
    let now = Time(1_800_000_000_000);
    let mut driver = opened_judging(&dir, now, 2);
    let (keeping, items) = (installed(&driver, "keeper"), installed(&driver, "plain"));
    let works = vec![
        held(&keeping, 1, vec![ItemNumber(2)], ran_once(), None),
        held(&items, 2, Vec::new(), ran_once(), None),
    ];
    hold(&mut driver, works);
    crate::judged::WORKED_OUT.with(|worked_out| worked_out.set(0));
    let mut todos = Vec::new();
    driver.notice(now, &mut todos).expect("the call works the set out");
    assert_eq!(
        crate::judged::WORKED_OUT.with(|worked_out| worked_out.get()),
        1,
        "the part of the work watched alone, and not the architect's"
    );
}

// A pause a person made for the owner to decide, kept from before the item's hold held works back, holds nothing and
// is no wait the architect is told of. Fails where such a pause is still told as a wait on the owner.
#[test]
fn a_pause_a_person_made_for_the_owner_is_no_wait() {
    let dir = tempfile::tempdir().expect("a directory for the store");
    let driver = opened(&dir, Time(1_800_000_000_000));
    let items = installed(&driver, "plain");
    let mut work = Work::default();
    work.records.push_pauses(decide::Pause {
        paused: true,
        at: Seq(1),
        by: Pauser::Person,
        why: Some("Which account runs the cold build?".to_string()),
        waits_for: Vec::new(),
        batch: None,
        waits_on_owner: true,
    });
    let work = held(&items, 2, Vec::new(), work, None);
    let waits = current_waits(&work, decide::Room::FREE).expect("the work is decided");
    let references: Vec<String> = waits.iter().map(|(key, _)| key.reference(item(2))).collect();
    assert_eq!(references, Vec::<String>::new());
}
