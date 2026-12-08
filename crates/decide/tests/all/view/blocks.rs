//! Every version of every block: who wrote it, its meaning, and its value.

use super::*;

#[test]
fn each_version_shows_who_wrote_it_a_person_the_outside_or_a_run() {
    let mut w = World::with_gate(vec![cell("check", &["main", "notes"], &["notes"])]);
    let main = w.outside_writes("main");
    let person = w.person_writes("notes");
    let at = w.run("check", &[("notes", Matters)]);
    let run = finished_by(&w, at);
    let blocks = seen(&w).blocks;
    assert_eq!(
        blocks[&BlockId::from("main")],
        vec![version(main, Writer::Outside, main, None)]
    );
    assert_eq!(
        blocks[&BlockId::from("notes")],
        vec![
            version(person, Writer::Person, person, None),
            version(at, Writer::Run(run), at, None)
        ]
    );
}

// A version shows whether it holds nothing as its write recorded it, which a test of content reads, so that whoever
// shows the work reads that as the walk does and decides it by no rule of its own. One that holds nothing where nothing
// was before it says nothing, and has no meaning; one that clears what was there has its own.
#[test]
fn a_version_that_holds_nothing_shows_so_as_its_write_recorded_it() {
    let mut w = World::with_gate(vec![cell("check", &["main", "notes"], &["notes"])]);
    w.outside_writes("main");
    let first = w.run("check", &[("notes", Nothing)]);
    let run = finished_by(&w, first);
    let nothing = |at, run, meaning| VersionView {
        meaning,
        empty: true,
        ruled: false,
        ..version(at, Writer::Run(run), at, None)
    };
    assert_eq!(
        seen(&w).blocks[&BlockId::from("notes")],
        vec![nothing(first, run, None)]
    );
    w.outside_writes("main");
    let written = w.run("check", &[("notes", Matters)]);
    w.outside_writes("main");
    let cleared = w.run("check", &[("notes", Nothing)]);
    let blocks = seen(&w).blocks;
    let meanings: Vec<(Seq, Option<Seq>, bool)> = (blocks[&BlockId::from("notes")].iter())
        .map(|v| (v.at, v.meaning, v.empty))
        .collect();
    assert_eq!(
        meanings,
        vec![
            (first, None, true),
            (written, Some(written), false),
            (cleared, Some(cleared), true)
        ]
    );
}

#[test]
fn a_choice_shows_its_value() {
    let mut w = World::with_gate(vec![cell("ask", &["brief"], &["more"])]);
    w.person_writes("brief");
    let at = w.run("ask", &[("more", Value("yes"))]);
    let run = finished_by(&w, at);
    let person = w.person_sets("more", "no");
    assert_eq!(
        seen(&w).blocks[&BlockId::from("more")],
        vec![
            version(at, Writer::Run(run), at, Some("yes")),
            version(person, Writer::Person, person, Some("no"))
        ]
    );
}

#[test]
fn a_row_of_writes_said_not_to_matter_keeps_the_meaning_of_the_first() {
    let mut w = planned();
    w.person_writes("background");
    let p1 = w.run("research", &[("plan", Matters)]);
    w.person_writes("background");
    let p2 = w.run("research", &[("plan", DoesNotMatter)]);
    w.person_writes("background");
    let p3 = w.run("research", &[("plan", DoesNotMatter)]);
    let meanings: Vec<(Seq, Option<Seq>)> = (seen(&w).blocks[&BlockId::from("plan")].iter())
        .map(|v| (v.at, v.meaning))
        .collect();
    assert_eq!(meanings, vec![(p1, Some(p1)), (p2, Some(p1)), (p3, Some(p1))]);
}

// A block whose first version is handed in as changing nothing in meaning has said nothing yet: that version shows no
// meaning, and the first that matters shows itself as the meaning.
#[test]
fn a_first_version_that_changes_nothing_in_meaning_shows_no_meaning_until_one_that_matters_comes() {
    let mut w = planned();
    w.person_writes("background");
    let p1 = w.run("research", &[("plan", DoesNotMatter)]);
    w.person_writes("background");
    let p2 = w.run("research", &[("plan", Matters)]);
    let meanings: Vec<(Seq, Option<Seq>)> = (seen(&w).blocks[&BlockId::from("plan")].iter())
        .map(|v| (v.at, v.meaning))
        .collect();
    assert_eq!(meanings, vec![(p1, None), (p2, Some(p2))]);
}

#[test]
fn a_block_no_cell_reads_is_still_listed_with_its_versions() {
    let mut w = planned();
    let at = w.person_writes("elsewhere");
    assert_eq!(
        seen(&w).blocks[&BlockId::from("elsewhere")],
        vec![version(at, Writer::Person, at, None)]
    );
}

// A version is numbered among the versions of its datum alone, counted from one in the order they were written,
// whatever else the work wrote between them, and is found again by its number; a group a cell takes as one is numbered
// as one datum, each place that wrote any of its blocks one version of it (decision
// a-version-is-numbered-within-its-datum).
#[test]
fn a_version_is_numbered_among_its_datum_s_versions_and_found_again_by_its_number() {
    let mut w = planned();
    let b1 = w.person_writes("background");
    let p1 = w.run("research", &[("plan", Matters)]);
    let c1 = w.run("implement", &[("code", Matters)]);
    let b2 = w.person_writes("background");
    let p2 = w.run("research", &[("plan", Matters)]);
    assert!(p2.0 > p1.0 + 2, "other entries stand between the plan's two versions");
    let r = &w.records;
    let plan = BlockId::from("plan");
    assert_eq!((r.number([&plan], p1), r.number([&plan], p2)), (Some(1), Some(2)));
    assert_eq!(r.number([&plan], b2), None, "no version of the plan was written there");
    assert_eq!(
        (
            r.place([&plan], 1),
            r.place([&plan], 2),
            r.place([&plan], 3),
            r.place([&plan], 0)
        ),
        (Some(p1), Some(p2), None, None)
    );
    assert_eq!(r.next_number([&plan]), 3);
    let both = [BlockId::from("background"), plan.clone()];
    let numbers: Vec<Option<u64>> = [b1, p1, c1, b2, p2].iter().map(|at| r.number(&both, *at)).collect();
    assert_eq!(numbers, [Some(1), Some(2), None, Some(3), Some(4)]);
}

/// Records that put entries at the next place each.
struct Placed {
    records: decide::Records,
    place: u64,
}

impl Placed {
    fn new() -> Placed {
        Placed {
            records: decide::Records::default(),
            place: 0,
        }
    }

    fn next(&mut self) -> Seq {
        self.place += 1;
        Seq(self.place)
    }

    fn start(&mut self, run: u64, cell: &str) {
        let at = self.next();
        self.records.started.push(decide::Started {
            run: RunId(run),
            cell: cell.into(),
            at,
            because: vec![Cause::NoRecord],
            basis: std::collections::BTreeMap::new(),
        });
    }

    /// The run's agent asks a question, or the engine asks it as the run where `engine` says: a question of the cell the
    /// run started as.
    fn asks(&mut self, run: u64, name: &str, engine: bool) -> Seq {
        let at = self.next();
        let cell = (self.records.started.iter().find(|s| s.run == RunId(run))).map(|s| s.cell.clone());
        self.records.questions.push(decide::Questioned {
            name: name.to_string(),
            cell: cell.expect("the run started"),
            run: RunId(run),
            engine,
            waits: true,
            withdrawn: false,
            at,
        });
        at
    }

    fn answers(&mut self, name: &str, version: Seq) {
        let at = self.next();
        self.records.answers.push(decide::Answered {
            question: name.to_string(),
            version,
            option: 1,
            why: None,
            at,
        });
    }

    fn writes(&mut self, block: &str, by: decide::Outsider) -> Seq {
        let at = self.next();
        self.written(block, by, at);
        at
    }

    fn written(&mut self, block: &str, by: decide::Outsider, at: Seq) {
        self.records.written.push(decide::Written {
            block: block.into(),
            by,
            matters: true,
            value: None,
            empty: false,
            said_to: None,
            at,
        });
    }
}

/// The run a version of a block of answers written from outside at this place is, as the one rule of who wrote a
/// version says (`context::author_from`): the run whose own question is the latest before it, where no answer came
/// after that question and before it.
fn asking_run(records: &decide::Records, at: Seq) -> Option<RunId> {
    let asked = (records.questions.iter()).filter(|q| q.at < at).max_by_key(|q| q.at)?;
    let answered = (records.answers.iter()).filter(|a| a.at < at).map(|a| a.at).max();
    (answered.is_none_or(|a| a < asked.at) && !asked.engine).then_some(asked.run)
}

// A run's own versions, read through the index by their writes and the windows of its own questions, are those the
// one rule of who wrote a version gives it among every version: its questions written from outside while each stood
// unanswered, two in one window, and not the version of a question the engine asked as it, nor the owner's answer kept
// as a write from outside, nor a person's write in a window; and the version its finish wrote, though a person wrote
// the same block at the same place, which the index puts first and which is the first version at that place. Read
// from the records alone and as the walk of a flow reads them, each as every version is read so. Fails where a version
// is found by its place alone, where a window runs past an answer or another question, or where the engine's question
// is taken for the run's.
#[test]
fn a_runs_own_versions_are_those_the_rule_of_who_wrote_a_version_gives_it() {
    use decide::Outsider::{Outside, Person};
    let mut p = Placed::new();
    p.start(1, "a");
    p.start(2, "b");
    let scope = p.asks(1, "scope", false);
    let first = p.writes("asks", Outside);
    p.asks(1, "engine's", true);
    p.writes("asks", Outside);
    p.answers("scope", scope);
    p.writes("asks", Outside);
    p.writes("asks", Person);
    p.asks(1, "name", false);
    let (second, third) = (p.writes("asks", Outside), p.writes("asks", Outside));
    p.asks(2, "tone", false);
    let other = p.writes("asks", Outside);
    let finish = p.next();
    p.records.finished.push(decide::Finished {
        run: RunId(1),
        at: finish,
        writes: vec![decide::Write {
            block: "notes".into(),
            meaning_unchanged: false,
            value: None,
            empty: false,
        }],
        dealt_with: None,
        waits_for: None,
    });
    p.written("notes", Person, finish);
    p.answers("tone", other);
    p.writes("asks", Outside);
    let records = &p.records;
    let answers = [BlockId::from("asks")];
    let mut w = World::new(vec![cell("a", &["main"], &["notes"]), cell("b", &["main"], &["other"])]);
    w.answering("asks");
    let flow = w.flow.clone();
    for (flow, all) in [
        (None, decide::versions(records)),
        (Some(&flow), decide::ruled_versions(&flow, records)),
    ] {
        for run in [RunId(1), RunId(2)] {
            let expected: std::collections::BTreeMap<BlockId, Vec<VersionView>> = (all.iter())
                .filter_map(|(block, versions)| {
                    let own: Vec<VersionView> = (versions.iter())
                        .filter(|v| match v.by {
                            Writer::Run(by) => by == run,
                            Writer::Outside => answers.contains(block) && asking_run(records, v.at) == Some(run),
                            Writer::Person => false,
                        })
                        .cloned()
                        .collect();
                    (!own.is_empty()).then(|| (block.clone(), own))
                })
                .collect();
            assert_eq!(
                decide::run_versions(flow, records, run, &answers),
                expected,
                "{run:?}, by a flow: {}",
                flow.is_some()
            );
        }
    }
    let notes = BlockId::from("notes");
    assert_eq!(
        decide::first_version_number(records, &notes, finish),
        Some(1),
        "the person's version first at the finish's place"
    );
    let places = |run: u64, block: &str| -> Vec<Seq> {
        let wrote = decide::run_versions(None, records, RunId(run), &answers);
        // default: a block the run wrote nothing of has no places.
        (wrote.get(&BlockId::from(block))).map_or_else(Vec::new, |vs| vs.iter().map(|v| v.at).collect())
    };
    assert_eq!(places(1, "asks"), [first, second, third]);
    assert_eq!(places(1, "notes"), [finish]);
    assert_eq!(places(2, "asks"), [other]);
}

/// How many entries reading the versions of the last of these many runs, each of which asked a question written from
/// outside and answered, read, once its own question and its version come after the records were read.
fn read_for_one_more_run(runs: u64) -> u64 {
    use decide::Outsider::Outside;
    let mut p = Placed::new();
    for run in 1..=runs {
        p.start(run, "a");
        let asked = p.asks(run, &format!("q{run}"), false);
        p.writes("asks", Outside);
        p.answers(&format!("q{run}"), asked);
        p.writes("asks", Outside);
    }
    let answers = [BlockId::from("asks")];
    assert!(p.records.orderly(), "the records' index is built");
    let run = runs + 1;
    p.start(run, "a");
    p.asks(run, &format!("q{run}"), false);
    let asked = p.writes("asks", Outside);
    let before = decide::entries_read();
    let wrote = decide::run_versions(None, &p.records, RunId(run), &answers);
    let read = decide::entries_read() - before;
    let places: Vec<Seq> = wrote[&answers[0]].iter().map(|v| v.at).collect();
    assert_eq!(places, [asked]);
    read
}

// The versions of one more run that asked a question read as many entries of records of a thousand such runs as of
// ten: the entries added, brought into the index, the run's question, the next question and answer, and the block's
// versions in its window, each found by halving. Fails where a run's versions are looked for among every version of
// the blocks it can have written, or every question.
#[test]
fn one_more_runs_versions_read_as_many_entries_of_a_long_history_as_of_a_short_one() {
    assert_eq!(read_for_one_more_run(1_000), read_for_one_more_run(10));
}
