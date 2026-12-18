//! What the view shows agrees with what the walk decides on the same records.

use super::*;

/// The work after a row of changes, taken at each step.
fn steps() -> Vec<World> {
    let mut out = Vec::new();
    let mut w = planned();
    out.push(planned());
    w.person_writes("background");
    w.run("research", &[("plan", Matters)]);
    w.start("implement");
    w.returns("implement");
    w.person_writes("background");
    let mut snapshot = planned();
    snapshot.records = w.records.clone();
    out.push(snapshot);
    out.push(w);
    out
}

#[test]
fn the_views_decision_is_what_the_walk_decides() {
    for w in steps() {
        assert_eq!(seen(&w).decision, w.decide());
    }
}

// The context manager reads the versions each datum is told by from the view, in place of reading them again: they are
// the versions as the walk reads them by the flow, with each point the owner ruled on marked.
#[test]
fn the_views_versions_are_those_as_the_walk_reads_them_by_the_flow() {
    for w in steps() {
        assert_eq!(seen(&w).blocks, decide::ruled_versions(&w.flow, &w.records));
    }
}

/// A review that judges the implementation in the dialogue `opinions`, whose two points the owner ruled on by setting
/// the verdict, the implementation having answered the first in a run whose code does not matter; then a note of the
/// owner's in the dialogue.
fn ruled() -> World {
    let mut review = cell("review", &["code", "opinions"], &["verdict", "opinions"]);
    review.verdicts = std::collections::BTreeMap::from([(
        "verdict".into(),
        decide::Verdict {
            fails: "no".to_string(),
            dialogue: "opinions".into(),
        },
    )]);
    let cells = vec![cell("implement", &["plan", "opinions"], &["code", "opinions"]), review];
    let mut w = World::with_gate(cells);
    w.person_writes("plan");
    w.run("implement", &[("code", Matters)]);
    w.run("review", &[("verdict", Value("no")), ("opinions", Matters)]);
    w.run("implement", &[("code", DoesNotMatter), ("opinions", Matters)]);
    w.run("review", &[("verdict", Value("no")), ("opinions", Matters)]);
    w.person_sets("verdict", "yes");
    w.person_writes("opinions");
    w
}

// A page that shows some of a work's blocks reads their versions alone, and they are what the reading of every block
// gives of them, by the flow, each point the owner ruled on marked, and with no flow alike: of each block alone, of all
// at once, and of a block with no version none. Fails where reading some blocks gives another version, meaning or
// ruling than reading them all, as a reading that marked no point ruled would.
#[test]
fn the_versions_of_some_blocks_are_what_the_reading_of_every_block_gives_of_them() {
    for w in steps().into_iter().chain([ruled()]) {
        let every = decide::ruled_versions(&w.flow, &w.records);
        let blocks: Vec<BlockId> = every.keys().cloned().collect();
        let with_no_flow = decide::versions(&w.records);
        for block in &blocks {
            let alone = decide::ruled_versions_of_blocks(&w.flow, &w.records, std::slice::from_ref(block));
            assert_eq!(alone.get(block), every.get(block), "{block:?}");
            let alone = decide::versions_of_blocks(&w.records, std::slice::from_ref(block));
            assert_eq!(alone.get(block), with_no_flow.get(block), "{block:?} with no flow");
        }
        assert_eq!(decide::ruled_versions_of_blocks(&w.flow, &w.records, &blocks), every);
        assert_eq!(decide::versions_of_blocks(&w.records, &blocks), with_no_flow);
        let none = BlockId::from("no_such_block");
        assert!(decide::ruled_versions_of_blocks(&w.flow, &w.records, std::slice::from_ref(&none)).is_empty());
    }
    let w = ruled();
    let opinions = BlockId::from("opinions");
    let read = decide::ruled_versions_of_blocks(&w.flow, &w.records, std::slice::from_ref(&opinions));
    assert!(
        read[&opinions].iter().any(|v| v.ruled),
        "a point the owner ruled on: {read:?}"
    );
}

#[test]
fn what_a_cell_needs_is_the_reasons_the_walk_gives_when_it_runs_that_cell() {
    let mut w = planned();
    let background = w.person_writes("background");
    w.run("research", &[("plan", Matters)]);
    w.run("implement", &[("code", Matters)]);
    w.person_writes("background");
    let Decision::Run { cell, because, .. } = w.decide() else {
        panic!("the walk runs nothing: {:?}", w.decide())
    };
    assert_eq!(cell.as_str(), "research");
    assert_eq!(cell_of(&w, "research").needs, because);
    assert_eq!(
        because,
        vec![Cause::Changed {
            block: "background".into(),
            was: Some(background),
            worked: Some(background),
            behind: false,
        }]
    );
}

/// The page a reading of every version gives of a block's versions that hold something: the latest `count` numbered
/// below `below`, each with its number and the number of the first version at the place of its meaning, how many that
/// hold something come before them, and how many the block has.
fn page_cut(all: &[VersionView], below: Option<u64>, count: usize) -> decide::VersionPage {
    let holding: Vec<(usize, &VersionView)> = (all.iter().enumerate())
        .filter(|(i, v)| below.is_none_or(|below| (*i as u64) + 1 < below) && !v.empty)
        .collect();
    let from = holding.len().saturating_sub(count);
    let first_at = |at: Seq| all.iter().position(|v| v.at == at).map(|i| i as u64 + 1);
    decide::VersionPage {
        versions: (holding[from..].iter())
            .map(|(i, v)| decide::PagedVersion {
                number: *i as u64 + 1,
                version: (*v).clone(),
                meaning: v.meaning.and_then(first_at),
            })
            .collect(),
        earlier: from as u64,
        count: all.len() as u64,
    }
}

/// A check of a work that never ends whose notes are written by its runs as nothing, as not mattering and as mattering,
/// by a person, and from outside at the place a run's finish of the notes stands at, as no engine writes but records
/// may hold.
fn noted() -> World {
    let mut w = World::unending(vec![cell("check", &["main", "notes"], &["notes"])]);
    w.outside_writes("main");
    w.run("check", &[("notes", Nothing)]);
    w.person_writes("notes");
    w.run("check", &[("notes", DoesNotMatter)]);
    w.person_writes("notes");
    w.run("check", &[("notes", Nothing)]);
    w.outside_writes("main");
    let shared = w.run("check", &[("notes", Matters)]);
    // Last, as the walk refuses records with two entries at one place.
    w.records.push_written(decide::Written {
        block: "notes".into(),
        by: decide::Outsider::Outside,
        matters: true,
        value: None,
        empty: false,
        said_to: None,
        exchange: None,
        at: shared,
    });
    w
}

// A page of a block's versions read through the index is the page cut from every version, by the flow and with no flow
// alike, for every number below and size of page: of works with versions that hold nothing, that change nothing in
// meaning, points the owner ruled on, and a write from outside at a run's finish's place, which comes first there. And
// the version a write wrote, read by its write, is the version among every version a write from outside or a person's
// is at its place. Fails where a page counts or skips a version that holds nothing wrongly, numbers a version or its
// meaning otherwise, or where a write is taken for the run's finish at its place.
#[test]
fn a_page_of_a_blocks_versions_is_the_page_cut_from_every_version() {
    for w in steps().into_iter().chain([ruled(), noted()]) {
        let every = decide::ruled_versions(&w.flow, &w.records);
        let alone = decide::versions(&w.records);
        for (block, all) in &every {
            let n = all.len() as u64;
            for below in std::iter::once(None).chain((1..=n + 1).map(Some)) {
                for count in [1, 2, 3, all.len().max(1)] {
                    let page = decide::version_page(Some(&w.flow), &w.records, block, below, count);
                    assert_eq!(
                        page,
                        Some(page_cut(all, below, count)),
                        "{block:?} below {below:?}, {count}"
                    );
                    let page = decide::version_page(None, &w.records, block, below, count);
                    assert_eq!(page, Some(page_cut(&alone[block], below, count)), "{block:?}, no flow");
                }
            }
        }
        for (i, written) in w.records.written.iter().enumerate() {
            let all = &every[&written.block];
            let first = all.iter().find(|v| v.at == written.at).cloned();
            assert_eq!(
                decide::written_version(Some(&w.flow), &w.records, i),
                first,
                "write {i}"
            );
        }
        let none = BlockId::from("no_such_block");
        assert_eq!(decide::version_page(Some(&w.flow), &w.records, &none, None, 3), None);
    }
    let w = noted();
    let notes = &decide::ruled_versions(&w.flow, &w.records)[&BlockId::from("notes")];
    assert!(notes.iter().any(|v| v.empty), "a version that holds nothing");
    let shared = notes.windows(2).any(|pair| pair[0].at == pair[1].at);
    assert!(shared, "a write from outside at a finish's place: {notes:?}");
}

/// Records of this many versions of `p`, each written by a person, every third holding nothing.
fn written_p(versions: u64) -> decide::Records {
    let mut records = decide::Records::default();
    for n in 0..versions {
        records.push_written(decide::Written {
            block: "p".into(),
            by: decide::Outsider::Person,
            matters: true,
            value: None,
            empty: n % 3 == 0,
            said_to: None,
            exchange: None,
            at: Seq(n + 1),
        });
    }
    records
}

/// How many entries reading a page of ten of `p` read, the latest and the one below this number, once the index of the
/// records was read.
fn read_pages(records: &decide::Records, below: u64) -> [u64; 2] {
    let block = BlockId::from("p");
    assert!(records.orderly(), "the records' index is built");
    let read = |below: Option<u64>| {
        let before = decide::entries_read();
        let page = decide::version_page(None, records, &block, below, 10).expect("the block has versions");
        assert_eq!(page.versions.len(), 10);
        decide::entries_read() - before
    };
    [read(None), read(Some(below))]
}

// A page of ten of a block's versions reads as many entries of a block of 5,000 versions as of one of 50, the latest
// page and one in the middle alike: those that hold nothing are counted by halving the list of them, and the page is
// walked back from the number asked over its own versions and the few that hold nothing among them. Fails where a page
// reads the block's versions before the page, or counts those that hold something one by one.
#[test]
fn a_page_of_a_blocks_versions_reads_as_many_entries_of_a_long_block_as_of_a_short_one() {
    assert_eq!(read_pages(&written_p(50), 26), read_pages(&written_p(5_000), 2_501));
}

// The version a write wrote, read by the write, reads as many entries of a block of 5,000 versions as of one of 50: the
// block's versions at its place, found by halving. Fails where the write's version is looked for among every version.
#[test]
fn the_version_a_write_wrote_reads_as_many_entries_of_a_long_block_as_of_a_short_one() {
    let read = |records: &decide::Records| {
        assert!(records.orderly(), "the records' index is built");
        let last = records.written.len() - 1;
        let before = decide::entries_read();
        let version = decide::written_version(None, records, last).expect("the write's version");
        assert_eq!(version.at, records.written[last].at);
        decide::entries_read() - before
    };
    assert_eq!(read(&written_p(50)), read(&written_p(5_000)));
}

/// Records of `p` written by a person: ten versions that hold something, then this many that hold nothing.
fn emptied_p(empty: u64) -> decide::Records {
    let mut records = decide::Records::default();
    for n in 0..10 + empty {
        records.push_written(decide::Written {
            block: "p".into(),
            by: decide::Outsider::Person,
            matters: true,
            value: None,
            empty: n >= 10,
            said_to: None,
            exchange: None,
            at: Seq(n + 1),
        });
    }
    records
}

// The latest page of a block whose latest versions hold nothing passes them at once: it reads as many entries where
// 4,990 versions that hold nothing follow its ten as where 40 do, but for the few more doublings and halvings of the
// longer run, the run's first found along the positions of those that hold nothing. Fails where the page walks back
// over each version that holds nothing.
#[test]
fn a_page_passes_a_long_run_of_versions_that_hold_nothing_at_once() {
    let block = BlockId::from("p");
    let read = |records: &decide::Records| {
        assert!(records.orderly(), "the records' index is built");
        let before = decide::entries_read();
        let page = decide::version_page(None, records, &block, None, 10).expect("the block has versions");
        let numbers: Vec<u64> = page.versions.iter().map(|v| v.number).collect();
        assert_eq!(numbers, (1..=10).collect::<Vec<u64>>());
        assert_eq!(page.earlier, 0);
        decide::entries_read() - before
    };
    let (short, long) = (read(&emptied_p(40)), read(&emptied_p(4_990)));
    assert!(long <= short + 30, "{long} read past 4,990 against {short} past 40");
}

// A page is the page cut from every version where versions that hold nothing come in runs of many lengths: a run at the
// block's start, a long run in its middle after an earlier one, so that the doubling back stops on a larger step, and
// two runs one version apart; for every number below and size of page. Fails where a run's first is found wrong, so
// that a page holds a version that holds nothing, skips one that holds something, or counts those before it wrongly.
#[test]
fn a_page_is_the_page_cut_where_versions_that_hold_nothing_come_in_runs_of_many_lengths() {
    let empty = |n: u64| n < 4 || (7..14).contains(&n) || (15..17).contains(&n) || (18..20).contains(&n);
    let mut records = decide::Records::default();
    for n in 0..26 {
        records.push_written(decide::Written {
            block: "p".into(),
            by: decide::Outsider::Person,
            matters: true,
            value: None,
            empty: empty(n),
            said_to: None,
            exchange: None,
            at: Seq(n + 1),
        });
    }
    let block = BlockId::from("p");
    let all = &decide::versions(&records)[&block];
    for below in std::iter::once(None).chain((0..=27).map(Some)) {
        for count in [1, 2, 3, 5, 26] {
            let page = decide::version_page(None, &records, &block, below, count);
            assert_eq!(page, Some(page_cut(all, below, count)), "below {below:?}, {count}");
        }
    }
}
