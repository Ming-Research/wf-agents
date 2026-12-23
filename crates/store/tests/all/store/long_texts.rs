//! The long texts of works: left in the store once saved and read from their rows when used (decision
//! `a-long-text-is-held-only-until-it-is-saved`).

use std::sync::{Arc, Mutex};

use store::Storage;
use work::{Text, TextKey, TextSource};

use super::*;

/// The source of a store, with the reads counted, and every read failed once a test says so.
struct Watched {
    inner: Arc<dyn TextSource>,
    watch: Arc<Watch>,
}

#[derive(Default)]
struct Watch {
    reads: Mutex<usize>,
    failing: Mutex<bool>,
}

impl TextSource for Watched {
    fn read(&self, key: &TextKey) -> Result<Arc<str>, String> {
        *self.watch.reads.lock().expect("the reads") += 1;
        if *self.watch.failing.lock().expect("whether reads fail") {
            return Err("the test lost it".to_string());
        }
        self.inner.read(key)
    }
}

fn watched(mut store: Store) -> (Store, Arc<Watch>) {
    let watch = Arc::new(Watch::default());
    let kept = watch.clone();
    store.read_texts_through(|inner| Arc::new(Watched { inner, watch: kept }));
    (store, watch)
}

/// A result longer than the store holds.
fn long_result() -> String {
    "x".repeat(work::HELD_RESULT_BYTES + 1)
}

/// A work whose request a person wrote and whose writer asked for two calls, answered with a long and a short result,
/// and then handed in its text: the work, the long call and the short one.
fn with_long_texts() -> (Work, HaltId, HaltId) {
    let mut d = Driver::new();
    d.wrote("request", Outsider::Person, None);
    let effects = d.end(Came::asks(vec![tool("search"), tool("run_tests")]));
    let calls: Vec<HaltId> = (effects.iter())
        .filter_map(|e| match e {
            Effect::Halt { halt, .. } => Some(*halt),
            _ => None,
        })
        .collect();
    d.take(Event::Done {
        halt: calls[0],
        result: long_result(),
    });
    d.take(Event::Done {
        halt: calls[1],
        result: "short".to_string(),
    });
    d.end(hands_in(&[("text", None)]));
    (d.work, calls[0], calls[1])
}

/// Every version and handed text the work holds, and the long result.
fn long(work: &Work, call: HaltId) -> Vec<&Text> {
    let handed = work.back.values().flat_map(|back| back.texts());
    (work.contents.values())
        .chain(handed)
        .chain([&work.results[&call]])
        .collect()
}

fn read_all(texts: &[&Text]) -> Vec<String> {
    texts
        .iter()
        .map(|text| text.read().expect("the text is read").to_string())
        .collect()
}

// A work loaded from the store holds no version text, long result or handed text, and each read gives what was saved; a
// short result is held, and the length of any result is told without a read. Fails where a load brings a long text into
// memory, a read gives another text, or a length is read for.
#[test]
fn a_loaded_work_leaves_its_long_texts_in_the_store_and_reads_each_as_saved() {
    let (saved, long_call, short_call) = with_long_texts();
    let before = read_all(&long(&saved, long_call));
    assert!(saved.contents.len() > 1 && saved.back.values().any(|b| b.texts().count() > 0));
    let db = Db::new();
    let mut store = db.open();
    let work = first_work(&mut store);
    store.save(work, &saved).expect("the work is saved");
    let (store, watch) = watched(db.open());
    let loaded = store.load(work).expect("the work loads");
    assert!(long(&loaded, long_call).iter().all(|text| text.is_stored()));
    assert!(!loaded.results[&short_call].is_stored());
    assert_eq!(loaded.result_len(long_call), Some(work::HELD_RESULT_BYTES + 1));
    assert_eq!(loaded.result_len(short_call), Some("short".len()));
    assert_eq!(*watch.reads.lock().expect("the reads"), 0);
    assert_eq!(read_all(&long(&loaded, long_call)), before);
}

// Once a save commits, the work saved holds none of the texts it wrote; in a scope still open each is held and can be
// read, also by the work loaded again in the scope, and both leave them to the store as the scope commits. Fails where a
// text is left before its row is committed, or held after.
#[test]
fn what_a_save_wrote_is_left_to_the_store_once_committed() {
    let (saved, long_call, short_call) = with_long_texts();
    let before = read_all(&long(&saved, long_call));
    let db = Db::new();
    let mut store = db.open();
    let work = first_work(&mut store);
    store.open_scope().expect("a scope opens");
    store.save(work, &saved).expect("the work is saved");
    let again = store.load(work).expect("the work loads in the scope");
    assert!(long(&saved, long_call).iter().all(|text| !text.is_stored()));
    assert_eq!(read_all(&long(&again, long_call)), before);
    store.commit_scope().expect("the scope commits");
    for held in [&saved, &again] {
        assert!(long(held, long_call).iter().all(|text| text.is_stored()));
        assert!(!held.results[&short_call].is_stored());
        assert_eq!(read_all(&long(held, long_call)), before);
    }
}

// A result the store does not keep is held after the save, long as it is, so that the round given it reads it; the one
// kept beside it is left to its row. Fails where an unkept result is left to a row that was never written.
#[test]
fn a_long_result_the_store_does_not_keep_is_held_after_the_save() {
    let mut d = Driver::new();
    d.wrote("request", Outsider::Person, None);
    let effects = d.end(Came::asks(vec![tool("query"), tool("run_tests")]));
    let calls: Vec<HaltId> = (effects.iter())
        .filter_map(|e| match e {
            Effect::Halt { halt, .. } => Some(*halt),
            _ => None,
        })
        .collect();
    for call in &calls {
        d.take(Event::Done {
            halt: *call,
            result: long_result(),
        });
    }
    let db = Db::new();
    let mut store = db.open().not_keeping_results_of(["query".to_string()].into());
    let work = first_work(&mut store);
    store.save(work, &d.work).expect("the work is saved");
    assert!(!d.work.results[&calls[0]].is_stored());
    assert!(d.work.results[&calls[1]].is_stored());
    let given = d.work.result_text(calls[0]).expect("the result is read");
    assert_eq!(given.as_deref(), Some(long_result().as_str()));
}

// A scope rolled back leaves nothing to the store: the work saved in it holds its texts still. Fails where a text is
// left to a row that was never committed.
#[test]
fn a_save_rolled_back_leaves_no_text_to_the_store() {
    let (saved, long_call, _) = with_long_texts();
    let before = read_all(&long(&saved, long_call));
    let db = Db::new();
    let mut store = db.open();
    let work = first_work(&mut store);
    store.open_scope().expect("a scope opens");
    store.save(work, &saved).expect("the work is saved");
    store.roll_back_scope().expect("the scope rolls back");
    assert!(long(&saved, long_call).iter().all(|text| !text.is_stored()));
    assert_eq!(read_all(&long(&saved, long_call)), before);
}

// A text that cannot be read is an error naming it, never an empty text. Fails where a failed read gives a text.
#[test]
fn a_text_that_cannot_be_read_is_an_error_naming_it() {
    let (saved, long_call, _) = with_long_texts();
    let db = Db::new();
    let mut store = db.open();
    let work = first_work(&mut store);
    store.save(work, &saved).expect("the work is saved");
    let (store, watch) = watched(db.open());
    let loaded = store.load(work).expect("the work loads");
    *watch.failing.lock().expect("whether reads fail") = true;
    let why = loaded.results[&long_call]
        .read()
        .expect_err("the read fails")
        .to_string();
    assert!(why.contains("call") && why.contains("the test lost it"), "{why}");
}

// SQLite's write-ahead log: readers and the writer do not block each other. Texts left in the store are read by whoever
// holds a copy of a work, on any thread, while the store saves and checkpoints, and each read gives what was saved.
// Fails where a read is refused as busy, or gives another text.
#[test]
fn texts_are_read_on_another_thread_while_the_store_saves() {
    let (mut saved, long_call, _) = with_long_texts();
    let before = read_all(&long(&saved, long_call));
    let db = Db::new();
    let mut store = db.open();
    let work = first_work(&mut store);
    store.save(work, &saved).expect("the work is saved");
    let loaded = store.load(work).expect("the work loads");
    let checkpoints = store::Checkpoints::open(&db.path).expect("the checkpoint opens");
    let done = std::sync::atomic::AtomicBool::new(false);
    std::thread::scope(|scope| {
        let reader = scope.spawn(|| {
            while !done.load(std::sync::atomic::Ordering::SeqCst) {
                assert_eq!(read_all(&long(&loaded, long_call)), before);
            }
        });
        for n in 0..8 {
            let at = saved.tick();
            saved
                .contents
                .insert(("text".into(), at), format!("{n} {}", "y".repeat(4096)).into());
            saved.records.push_written(decide::Written {
                block: "text".into(),
                by: Outsider::Outside,
                matters: true,
                value: None,
                empty: false,
                said_to: None,
                exchange: None,
                at,
            });
            store.save(work, &saved).expect("the work is saved while it is read");
            checkpoints.run().expect("the checkpoint runs beside the reads");
        }
        done.store(true, std::sync::atomic::Ordering::SeqCst);
        reader.join().expect("every read gave the text saved");
    });
}

/// The work with one more version of the block `text`, saying this.
fn with_one_more(work: &mut Work, says: &str) -> (decide::BlockId, decide::Seq) {
    let at = work.tick();
    work.contents.insert(("text".into(), at), says.into());
    work.records.push_written(decide::Written {
        block: "text".into(),
        by: Outsider::Outside,
        matters: true,
        value: None,
        empty: false,
        said_to: None,
        exchange: None,
        at,
    });
    ("text".into(), at)
}

// A scope within another that is rolled back leaves what it wrote held, as no row holds it, and what the outer scope
// wrote is left to its rows once that commits. Fails where the rolled-back text is left to a row never committed, or
// the outer scope's texts stay held.
#[test]
fn a_rolled_back_inner_scope_keeps_its_texts_held_as_the_outer_one_commits() {
    let (mut saved, long_call, _) = with_long_texts();
    let outer: Vec<String> = read_all(&long(&saved, long_call));
    let db = Db::new();
    let mut store = db.open();
    let work = first_work(&mut store);
    store.open_scope().expect("a scope opens");
    store.save(work, &saved).expect("the work is saved");
    let kept = saved.clone();
    store.open_scope().expect("a scope opens within it");
    let added = with_one_more(&mut saved, "written in the inner scope");
    store.save(work, &saved).expect("the work is saved again");
    store.roll_back_scope().expect("the inner scope rolls back");
    store.commit_scope().expect("the outer scope commits");
    assert!(long(&kept, long_call).iter().all(|text| text.is_stored()));
    assert_eq!(read_all(&long(&kept, long_call)), outer);
    let lost = &saved.contents[&added];
    assert!(!lost.is_stored());
    assert_eq!(&*lost.read().expect("held"), "written in the inner scope");
    assert!(!store.load(work).expect("the work loads").contents.contains_key(&added));
}

// A flow move renames a block of what the work recorded (`Work::onto`), while its rows keep the name they were written
// under: a text left in the store reads as before under its new name, and the work moved is saved and loads with it.
// Fails where a stored text is looked for under the new name.
#[test]
fn a_stored_text_of_a_renamed_block_reads_as_before() {
    let (saved, ..) = with_long_texts();
    let db = Db::new();
    let mut store = db.open();
    store
        .keep_flow(&store::KeptFlow {
            version: "b".to_string(),
            name: "judged".to_string(),
            files: [(
                "flow.toml".to_string(),
                ("digest of two".to_string(), "two".to_string()),
            )]
            .into(),
            outline: "outline".to_string(),
        })
        .expect("the flow is kept");
    let work = first_work(&mut store);
    store.save(work, &saved).expect("the work is saved");
    let mut moved = store.load(work).expect("the work loads");
    let texts = |work: &Work, block: &str| -> Vec<String> {
        (work.contents.iter())
            .filter(|((name, _), _)| name.0 == block)
            .map(|(_, text)| text.read().expect("the text is read").to_string())
            .collect()
    };
    let before = texts(&moved, "text");
    assert!(!before.is_empty());
    let reading = decide::Reading {
        cells: Default::default(),
        blocks: [(decide::BlockId::from("text"), decide::BlockId::from("draft"))].into(),
    };
    moved.onto(Time(START + 60_000).into(), Some("b".to_string()), reading);
    assert_eq!(texts(&moved, "draft"), before);
    store.save(work, &moved).expect("the moved work is saved");
    let mut again = store.load(work).expect("the work loads again");
    again.read_as(&moved.readings);
    assert_eq!(texts(&again, "draft"), before);
}
