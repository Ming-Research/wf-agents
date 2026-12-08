//! Who wrote a version of a block (`author_from`): of a version of a block of answers written from outside, the run
//! whose question stands unanswered before it, the owner where an answer came after the latest question, found by
//! halving the work's questions and answers.

use std::collections::BTreeMap;

use context::{Author, author_from};
use decide::{Answered, BlockId, Cause, Lists, Questioned, Records, RunId, Seq, Started, VersionView, Writer};

/// Run 1 of cell `a` asks question `q<n>` at its place.
fn ask(records: &mut Records, n: u64) -> Seq {
    let at = Seq(2 * n + 1);
    records.push_questions(Questioned {
        name: format!("q{n}"),
        cell: "a".into(),
        run: RunId(1),
        engine: false,
        waits: true,
        withdrawn: false,
        at,
    });
    at
}

/// Records of run 1 of cell `a`, started first, that asked this many questions, the owner answering each.
fn asked(questions: u64) -> Records {
    let mut records = Records::from(Lists {
        started: vec![Started {
            run: RunId(1),
            cell: "a".into(),
            at: Seq(0),
            because: vec![Cause::NoRecord],
            basis: BTreeMap::new(),
        }]
        .into(),
        ..Lists::default()
    });
    for n in 0..questions {
        let at = ask(&mut records, n);
        records.push_answers(Answered {
            question: format!("q{n}"),
            version: at,
            option: 1,
            why: None,
            at: Seq(at.0 + 1),
        });
    }
    records
}

/// Who wrote the version of the block of answers written from outside at this place, as `author_from` says, with how
/// many entries of the records it read through their index.
fn author_at(records: &Records, at: Seq) -> (Author, u64) {
    let from = |block: &BlockId| (block.as_str() == "answers").then(|| flow::ANSWER.to_string());
    let version = VersionView {
        at,
        by: Writer::Outside,
        meaning: Some(at),
        value: None,
        empty: false,
        ruled: false,
    };
    let before = decide::entries_read();
    let author = author_from(&from, records, &BlockId::from("answers"), &version);
    (author, decide::entries_read() - before)
}

// Who wrote one more version of answers, the asking run's version of its question, reads as many entries of records
// of a thousand questions as of ten: the question brought into the index, and the latest question and answer before
// the version, found by halving. Fails where `author_from` reads every question and answer before the version.
#[test]
fn who_wrote_one_more_version_of_answers_reads_as_many_entries_of_a_long_history_as_of_a_short_one() {
    let read = |questions: u64| {
        let mut records = asked(questions);
        // The index is built from every entry before the version is read.
        assert_eq!(
            author_at(&records, Seq(2)).0,
            Author::Run(RunId(1)),
            "the first question's version"
        );
        let asked = ask(&mut records, questions);
        let (author, read) = author_at(&records, Seq(asked.0 + 1));
        assert_eq!(author, Author::Run(RunId(1)), "the asking run's version");
        read
    };
    let short = read(10);
    assert_eq!(short, 3, "the question added, and the question and the answer found");
    assert_eq!(read(1_000), short);
}
