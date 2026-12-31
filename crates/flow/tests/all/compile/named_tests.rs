//! The named tests: each a cell uses is declared, each declared is used and reads choices that offer the value it
//! looks for, or, of a test of content, any declared block and no value, and a cell uses none that reads what the cell
//! writes or what nothing before it writes.

use std::collections::BTreeMap;

use decide::{Answer, BlockId, CellId, TestName};
use flow::agents::AskOption;
use flow::{FaultKind::*, QuestionWords, Source, TestKind};

use super::watching::{answer_asks, compiled_all, has_all};
use crate::support::{at, compiled, edit, faults, faults_with, names, set, unreadable, valid};

const REQUIRES: &str = r#"requires = { test = "may_merge" }"#;

const MAY_MERGE_READS: &str = r#"reads = ["ci"]"#;

#[test]
fn every_test_a_cell_requires_is_declared() {
    let source = edit(
        valid(),
        "cells/merge.toml",
        REQUIRES,
        r#"requires = { test = "nobody" }"#,
    );
    let undeclared = UndeclaredTest {
        test: "nobody".to_string(),
    };
    // The test the merge named before is then used by no cell.
    let unused = UnusedTest {
        test: "may_merge".to_string(),
    };
    assert_eq!(
        faults(&source),
        [
            at("cells/merge.toml", "requires.test", undeclared),
            at("tests/may_merge.toml", "", unused),
        ]
    );
}

#[test]
fn a_requires_written_as_a_list_is_a_file_the_parser_refuses() {
    let source = edit(valid(), "cells/merge.toml", REQUIRES, r#"requires = ["may_merge"]"#);
    assert!(!unreadable(&source, "cells/merge.toml").is_empty());
}

#[test]
fn a_test_of_a_kind_there_is_no_function_for_is_a_file_the_parser_refuses() {
    let source = edit(valid(), "tests/may_merge.toml", "kind = \"none\"", "kind = \"most\"");
    assert!(unreadable(&source, "tests/may_merge.toml").contains("most"));
}

#[test]
fn every_declared_test_is_used_by_a_cell() {
    let extra = "says = \"Something else\"\nkind = \"all\"\nreads = [\"ci\"]\nis = \"green\"\n";
    let source = set(valid(), "tests/extra.toml", extra);
    let what = UnusedTest {
        test: "extra".to_string(),
    };
    assert_eq!(faults(&source), [at("tests/extra.toml", "", what)]);
}

#[test]
fn a_test_no_cell_uses_makes_nothing_it_reads_read() {
    let extra = "says = \"Spare\"\nkind = \"all\"\nreads = [\"spare\"]\nis = \"yes\"\n";
    let source = set(valid(), "tests/extra.toml", extra);
    let source = set(
        source,
        "blocks/spare.toml",
        "values = [\"yes\", \"no\"]\nfrom = \"owner\"\n",
    );
    let unread = NoReader {
        block: "spare".to_string(),
    };
    let unused = UnusedTest {
        test: "extra".to_string(),
    };
    assert_eq!(
        faults(&source),
        [at("blocks/spare.toml", "", unread), at("tests/extra.toml", "", unused),]
    );
}

/// The test the answer to comments runs by, made one of content reading the choice and the comments people write.
const HAS_COMMENT: &str = "kind = \"any\"\nreads = [\"commented\"]\nis = \"yes\"";
const OF_CONTENT: &str = "kind = \"any_content\"\nreads = [\"commented\", \"comments\"]";

#[test]
fn a_test_of_content_reads_any_declared_block_and_looks_for_no_value() {
    let source = edit(valid(), "tests/has_comment.toml", HAS_COMMENT, OF_CONTENT);
    let flow = compiled(&source);
    let test = &flow.flow.tests()[&TestName::from("has_comment")];
    assert_eq!(test.kind, TestKind::AnyContent);
    assert_eq!(test.reads, [BlockId::from("commented"), BlockId::from("comments")]);
    assert_eq!(test.is, None);
    // One that names a value is refused there, and so is one that reads a block the flow does not declare.
    let named = edit(
        source.clone(),
        "tests/has_comment.toml",
        OF_CONTENT,
        &format!("{OF_CONTENT}\nis = \"yes\""),
    );
    let what = ContentTestNamesValue {
        test: "has_comment".to_string(),
    };
    assert_eq!(faults(&named), [at("tests/has_comment.toml", "is", what)]);
    let ghost = edit(
        source,
        "tests/has_comment.toml",
        "\"comments\"]",
        "\"comments\", \"ghost\"]",
    );
    let what = NoSuchBlock {
        block: "ghost".to_string(),
    };
    assert_eq!(faults(&ghost), [at("tests/has_comment.toml", "reads[2]", what)]);
}

#[test]
fn a_test_of_all_content_reads_any_declared_block_and_looks_for_no_value_as_one_of_any_content_does() {
    let all = "kind = \"all_content\"\nreads = [\"commented\", \"comments\"]";
    let source = edit(valid(), "tests/has_comment.toml", HAS_COMMENT, all);
    let flow = compiled(&source);
    let test = &flow.flow.tests()[&TestName::from("has_comment")];
    assert_eq!(test.kind, TestKind::AllContent);
    assert_eq!(test.reads, [BlockId::from("commented"), BlockId::from("comments")]);
    assert_eq!(test.is, None);
    // One that names a value is refused, as is one of any content.
    let named = edit(source, "tests/has_comment.toml", all, &format!("{all}\nis = \"yes\""));
    let what = ContentTestNamesValue {
        test: "has_comment".to_string(),
    };
    assert_eq!(faults(&named), [at("tests/has_comment.toml", "is", what)]);
}

#[test]
fn a_test_of_a_value_names_the_value_it_looks_for() {
    let source = edit(
        valid(),
        "tests/may_merge.toml",
        "reads = [\"ci\"]\nis = \"red\"",
        "reads = [\"ci\"]",
    );
    let what = TestNamesNoValue {
        test: "may_merge".to_string(),
    };
    assert_eq!(faults(&source), [at("tests/may_merge.toml", "is", what)]);
}

#[test]
fn a_test_reads_at_least_one_block() {
    let source = edit(valid(), "tests/may_merge.toml", MAY_MERGE_READS, "reads = []");
    let what = ReadsEmpty {
        test: "may_merge".to_string(),
    };
    assert_eq!(faults(&source), [at("tests/may_merge.toml", "reads", what)]);
}

#[test]
fn a_test_reads_declared_choices_each_once_that_offer_the_value_it_looks_for() {
    let reads = r#"reads = ["ghost", "plan", "ci", "needs_design", "ci"]"#;
    let source = edit(valid(), "tests/may_merge.toml", MAY_MERGE_READS, reads);
    let field = |i: usize| format!("reads[{i}]");
    let not_a_value = NotAValue {
        block: "needs_design".into(),
        is: "red".into(),
    };
    assert_eq!(
        faults(&source),
        [
            at("tests/may_merge.toml", &field(0), NoSuchBlock { block: "ghost".into() }),
            at("tests/may_merge.toml", &field(1), NotAChoice { block: "plan".into() }),
            at("tests/may_merge.toml", &field(3), not_a_value),
            at("tests/may_merge.toml", &field(4), Twice { name: "ci".into() }),
        ]
    );
}

#[test]
fn a_cell_s_precondition_is_no_test_that_reads_what_the_cell_writes_and_its_condition_may_be_where_it_alone_writes() {
    let both = format!("kind = \"engine\"\nwhen = {{ test = \"may_merge\" }}\n{REQUIRES}");
    let source = edit(valid(), "cells/check.toml", "kind = \"engine\"", &both);
    let what = || TestOnOwnOutput {
        test: "may_merge".into(),
        block: "ci".into(),
    };
    assert_eq!(faults(&source), [at("cells/check.toml", "requires.test", what())]);
    let source = edit(
        source,
        "blocks/check/ci.toml",
        "values = [\"green\", \"red\"]",
        "values = [\"green\", \"red\"]\nfrom = \"owner\"",
    );
    assert_eq!(
        faults(&source),
        [
            at("cells/check.toml", "when.test", what()),
            at("cells/check.toml", "requires.test", what()),
        ]
    );
}

#[test]
fn a_cell_s_condition_or_precondition_is_no_test_that_reads_what_only_a_cell_after_it_writes() {
    let source = edit(
        valid(),
        "cells/plan.toml",
        "line = \"engineer\"",
        &format!("line = \"engineer\"\n{REQUIRES}"),
    );
    let source = edit(
        source,
        "cells/judge.toml",
        "line = \"review\"",
        "line = \"review\"\nwhen = { test = \"may_merge\" }",
    );
    let what = || TestNotWrittenBefore {
        test: "may_merge".into(),
        block: "ci".into(),
    };
    assert_eq!(
        faults(&source),
        [
            at("cells/plan.toml", "requires.test", what()),
            at("cells/judge.toml", "when.test", what()),
        ]
    );
}

#[test]
fn a_test_may_read_choices_people_or_the_outside_write_before_any_cell() {
    let checks = "values = [\"pass\", \"fail\"]\nfrom = \"main\"\n";
    let source = set(valid(), "blocks/checks.toml", checks);
    let checked = "says = \"The checks passed\"\nkind = \"all\"\nreads = [\"checks\"]\nis = \"pass\"\n";
    let source = set(source, "tests/checked.toml", checked);
    let source = edit(
        source,
        "cells/plan.toml",
        "line = \"engineer\"",
        "line = \"engineer\"\nrequires = { test = \"checked\" }",
    );
    // The answer still requires plan_confirmed.
    let compiled = compiled(&source);
    assert_eq!(compiled.flow.cells()[0].requires, ["checked".into()]);
    assert_eq!(compiled.blocks[&"checks".into()].readers.tests, ["checked".into()]);
}

#[test]
fn a_test_of_what_stands_reads_no_block_a_cell_after_its_cell_writes_and_another_kind_may() {
    // The judge, before the answer, writes needs_design; the check, after it, writes it too.
    let source = edit(
        valid(),
        "cells/check.toml",
        r#"outputs = ["ci"]"#,
        r#"outputs = ["ci", "needs_design"]"#,
    );
    let reads = r#"reads = ["confirmed", "needs_design"]"#;
    let source = edit(source, "tests/plan_confirmed.toml", r#"reads = ["confirmed"]"#, reads);
    // A test that every block has the value is held to the rule of a condition on a block: written before is enough.
    compiled(&source);
    let all = "kind = \"all\"\nreads = [\"confirmed\", \"needs_design\"]";
    let standing = "kind = \"none_standing\"\nreads = [\"confirmed\", \"needs_design\"]";
    let source = edit(source, "tests/plan_confirmed.toml", all, standing);
    let after = TestWrittenAfter {
        test: "plan_confirmed".into(),
        block: "needs_design".into(),
        cell: "check".into(),
    };
    let two = StandingWrittenByTwo {
        test: "plan_confirmed".into(),
        block: "needs_design".into(),
        cell: "check".into(),
    };
    // The judge's choice a test of what stands reads is its verdict, and it holds no dialogue to write its points in.
    let verdict = VerdictWithoutDialogue {
        verdict: "needs_design".into(),
    };
    assert_eq!(
        faults(&source),
        [
            at("cells/judge.toml", "outputs[0]", verdict),
            at("cells/answer.toml", "requires.test", after),
            at("tests/plan_confirmed.toml", "reads[1]", two),
        ]
    );
}

#[test]
fn a_test_of_what_stands_reads_only_blocks_one_cell_writes_and_people_or_the_outside_may_write_them_too() {
    let standing = "kind = \"none_standing\"\nreads = [\"ci\"]";
    let source = edit(
        valid(),
        "tests/may_merge.toml",
        "kind = \"none\"\nreads = [\"ci\"]",
        standing,
    );
    // The check alone writes ci, and people too.
    compiled(&source);
    let source = edit(
        source,
        "blocks/check/ci.toml",
        "values = [\"green\", \"red\"]",
        "values = [\"green\", \"red\"]\nfrom = \"owner\"",
    );
    compiled(&source);
    // The judge writes it too: a skipped judge's write could hide the other's word, and is refused.
    let source = edit(
        source,
        "cells/judge.toml",
        r#"outputs = ["needs_design", "opinions"]"#,
        r#"outputs = ["needs_design", "opinions", "ci"]"#,
    );
    let what = StandingWrittenByTwo {
        test: "may_merge".into(),
        block: "ci".into(),
        cell: "check".into(),
    };
    // Written by the judge, an agent's cell that holds no dialogue, ci is a verdict with nowhere for its points.
    let verdict = VerdictWithoutDialogue { verdict: "ci".into() };
    assert_eq!(
        faults(&source),
        [
            at("cells/judge.toml", "outputs[2]", verdict),
            at("tests/may_merge.toml", "reads[0]", what),
        ]
    );
}

#[test]
fn a_test_without_a_writer_before_or_after_its_cell_is_not_written_before_it() {
    let source = set(valid(), "blocks/never.toml", "values = [\"yes\", \"no\"]\n");
    let source = edit(
        source,
        "tests/plan_confirmed.toml",
        r#"reads = ["confirmed"]"#,
        r#"reads = ["confirmed", "never"]"#,
    );
    let not_written = NoWriter {
        block: "never".to_string(),
    };
    let not_before = TestNotWrittenBefore {
        test: "plan_confirmed".into(),
        block: "never".into(),
    };
    assert_eq!(
        faults(&source),
        [
            at("cells/answer.toml", "requires.test", not_before),
            at("blocks/never.toml", "", not_written),
        ]
    );
}

/// The question of [`FOLLOWED`], in an inline table: its name, the cell it is asked in, the option looked for and the
/// words the engine asks it in.
macro_rules! go {
    () => {
        "question = { name = \"go\", asked_in = \"answer\", option = 1, \
         ask = \"Is the work to go on with the reply?\", \
         options = [{ does = \"Go on\", follows = \"the work goes on.\" }, \
         { does = \"Stop\", follows = \"the work stops.\" }] }\n"
    };
}

/// A test that the owner answered the answering cell's question `go`, asked about its reply, with the first option.
const FOLLOWED: &str = concat!(
    "says = \"The owner said to go on with the reply\"\nkind = \"answered\"\nreads = [\"reply\"]\n",
    go!()
);

/// The question of [`FOLLOWED`].
const GO: &str = go!();

/// The small flow with its answering cell asking the owner, this test of an answer, and the check, which stands after
/// the answering cell, running only where it holds: its condition.
fn followed(test: &str) -> Source {
    let source = set(answer_asks(), "tests/followed.toml", test);
    edit(
        source,
        "cells/check.toml",
        "outputs = [\"ci\"]",
        "when = { test = \"followed\" }\noutputs = [\"ci\"]",
    )
}

/// The faults of the small flow with this test of an answer, which the check's condition names.
fn followed_faults(test: &str) -> Vec<flow::Fault> {
    faults_with(&followed(test), &has_all())
}

// Fails before the kind `answered`: the file of the test is one the parser refuses. Fails where the words of its
// question are not compiled for the engine to ask it in.
#[test]
fn a_test_of_an_answer_names_the_question_the_cell_it_is_asked_in_the_option_and_the_words_it_is_asked_in() {
    let flow = compiled_all(&followed(FOLLOWED));
    let name = TestName::from("followed");
    let test = &flow.flow.tests()[&name];
    assert_eq!(test.kind, TestKind::Answered);
    assert_eq!(test.reads, [BlockId::from("reply")]);
    assert_eq!(test.is, None);
    let answer = Answer {
        question: "go".to_string(),
        cell: CellId::from("answer"),
        questions: BlockId::from("answer_questions"),
        option: 1,
    };
    assert_eq!(test.answer, Some(answer));
    let option = |does: &str, follows: &str| AskOption {
        does: does.to_string(),
        follows: follows.to_string(),
    };
    let words = QuestionWords {
        ask: "Is the work to go on with the reply?".to_string(),
        options: vec![option("Go on", "the work goes on."), option("Stop", "the work stops.")],
    };
    assert_eq!(flow.question_words, BTreeMap::from([(name, words)]));
}

#[test]
fn a_test_of_an_answer_whose_question_is_asked_in_no_cell_of_the_order_with_questions_of_its_own_is_refused() {
    for cell in ["nobody", "judge"] {
        let named = FOLLOWED.replace("asked_in = \"answer\"", &format!("asked_in = \"{cell}\""));
        let what = NoCellToAskIn {
            test: "followed".to_string(),
            cell: cell.to_string(),
        };
        assert_eq!(
            followed_faults(&named),
            [at("tests/followed.toml", "question.asked_in", what)],
            "{cell}"
        );
    }
}

#[test]
fn a_test_of_an_answer_names_a_question_with_a_name_and_an_option_counted_from_one_and_no_value() {
    let test = || "followed".to_string();
    let none = FOLLOWED.replace(GO, "");
    assert_eq!(
        followed_faults(&none),
        [at(
            "tests/followed.toml",
            "question",
            AnswerNamesNoQuestion { test: test() }
        )]
    );
    let valued = format!("{FOLLOWED}is = \"yes\"\n");
    assert_eq!(
        followed_faults(&valued),
        [at("tests/followed.toml", "is", AnswerNamesValue { test: test() })]
    );
    let nameless = FOLLOWED
        .replace("name = \"go\"", "name = \" \"")
        .replace("option = 1", "option = 0");
    assert_eq!(
        followed_faults(&nameless),
        [
            at(
                "tests/followed.toml",
                "question.name",
                AnswerNamesNoQuestion { test: test() }
            ),
            at(
                "tests/followed.toml",
                "question.option",
                NoSuchOption {
                    test: test(),
                    option: 0
                }
            ),
        ]
    );
}

// The engine asks the question of a test of an answer in the words the test gives, so a test that leaves out what it
// asks or its options, or writes either or a part of an option empty, is refused, and so is one of fewer than two
// options, a question being a choice, said once even of none, and one that looks for an option beyond those it gives.
// Fails where a test of an answer compiles without the words the engine asks its question in.
#[test]
fn a_test_of_an_answer_gives_what_its_question_asks_and_two_options_or_more_one_of_which_it_looks_for() {
    let test = || "followed".to_string();
    let unworded = QuestionUnworded { test: test() };
    let no_ask = FOLLOWED.replace("ask = \"Is the work to go on with the reply?\", ", "");
    assert_eq!(
        followed_faults(&no_ask),
        [at("tests/followed.toml", "question.ask", unworded.clone())]
    );
    let options = "options = [{ does = \"Go on\", follows = \"the work goes on.\" }, \
                   { does = \"Stop\", follows = \"the work stops.\" }]";
    assert!(FOLLOWED.contains(options));
    let no_options = FOLLOWED.replace(&format!(", {options}"), "");
    assert_eq!(
        followed_faults(&no_options),
        [at("tests/followed.toml", "question.options", unworded.clone())]
    );
    // Words written and empty are words left out, of what it asks and of each part of an option alike.
    let blank_ask = FOLLOWED.replace("ask = \"Is the work to go on with the reply?\"", "ask = \" \"");
    assert_eq!(
        followed_faults(&blank_ask),
        [at("tests/followed.toml", "question.ask", unworded.clone())]
    );
    let blank_option = FOLLOWED
        .replace("does = \"Go on\"", "does = \"\"")
        .replace("follows = \"the work stops.\"", "follows = \"  \"");
    assert_eq!(
        followed_faults(&blank_option),
        [
            at("tests/followed.toml", "question.options[0].does", unworded.clone()),
            at("tests/followed.toml", "question.options[1].follows", unworded),
        ]
    );
    // No option at all is said once: the option looked for is none of them, which that says already.
    let empty = FOLLOWED.replace(options, "options = []");
    assert_eq!(
        followed_faults(&empty),
        [at(
            "tests/followed.toml",
            "question.options",
            TooFewOptions {
                test: test(),
                options: 0
            }
        )]
    );
    let one = FOLLOWED.replace(", { does = \"Stop\", follows = \"the work stops.\" }", "");
    assert_eq!(
        followed_faults(&one),
        [at(
            "tests/followed.toml",
            "question.options",
            TooFewOptions {
                test: test(),
                options: 1
            }
        )]
    );
    let beyond = FOLLOWED.replace("option = 1", "option = 3");
    assert_eq!(
        followed_faults(&beyond),
        [at(
            "tests/followed.toml",
            "question.option",
            NoSuchOption {
                test: test(),
                option: 3
            }
        )]
    );
}

// The engine asks the question as a run finishes having written a block the test reads, in the questions of the cell
// the test names: a block that cell does not write could be changed by no run the answer runs, and one a person or a
// source outside the work writes is written by no run, so that its question would not be asked. Fails where a test of
// an answer may read such a block.
#[test]
fn a_test_of_an_answer_reads_only_blocks_the_cell_it_is_asked_in_writes_and_no_person_or_source_outside() {
    let test = || "followed".to_string();
    let read = FOLLOWED.replace("reads = [\"reply\"]", "reads = [\"reply\", \"plan\", \"comments\"]");
    let not_the_askers = NotWrittenByCellAskedIn {
        test: test(),
        block: "plan".to_string(),
        cell: "answer".to_string(),
    };
    let outside = AnswerReadsOutside {
        test: test(),
        block: "comments".to_string(),
    };
    assert_eq!(
        followed_faults(&read),
        [
            at("tests/followed.toml", "reads[1]", not_the_askers),
            at("tests/followed.toml", "reads[2]", outside),
        ]
    );
}

// A question has one name in a work, whatever cell it is asked in: two tests of an answer that name one question are
// refused, at the later of them by name, and so is one that names the question the engine asks of a protected change.
// Fails where two questions of one name could be asked, each in the words of another test.
#[test]
fn a_test_of_an_answer_names_a_question_no_other_test_and_not_the_engine_s_question_of_a_protected_change_names() {
    // The merge ends no work here, so that it may run only where the second test holds.
    let mut twice = followed(FOLLOWED);
    twice.files.remove(&flow::act_file("merge"));
    let twice = set(twice, "tests/also.toml", FOLLOWED);
    let twice = edit(
        twice,
        "cells/merge.toml",
        REQUIRES,
        &format!("when = {{ test = \"also\" }}\n{REQUIRES}"),
    );
    let what = QuestionNamedTwice {
        test: "followed".to_string(),
        question: "go".to_string(),
        also: "also".to_string(),
    };
    assert_eq!(
        faults_with(&twice, &has_all()),
        [at("tests/followed.toml", "question.name", what)]
    );
    let asks = include_str!("../../../../../flow/agents/asks.toml");
    let protected = FOLLOWED.replace("name = \"go\"", "name = \"protected_files\"");
    let protected = set(followed(&protected), &flow::asks_file(), asks);
    let what = ProtectedQuestion {
        test: "followed".to_string(),
        question: "protected_files".to_string(),
    };
    assert_eq!(
        faults_with(&protected, &has_all()),
        [at("tests/followed.toml", "question.name", what)]
    );
    // Beside the flows, the file of the engine's own questions is read, and refuses no other name.
    compiled_all(&set(followed(FOLLOWED), &flow::asks_file(), asks));
}

// The file of the engine's own questions says which of them the owner alone answers (`owner_only`), and the compiled
// flow holds the names, so that the engine's code names no question: the repository's file names the hold before a
// merge, the hold before completion and the question of a text over its ceiling. An older file with neither mark names none. Fails where the names are not compiled in, or a question the
// file does not mark is named.
#[test]
fn the_questions_the_engine_asks_that_the_owner_alone_answers_are_compiled_into_the_flow() {
    let asks = include_str!("../../../../../flow/agents/asks.toml");
    let compiled = compiled_all(&set(followed(FOLLOWED), &flow::asks_file(), asks));
    assert_eq!(
        compiled.owner_only_questions,
        ["hold_before_merge", "hold_before_completion", "agent_texts"]
    );
    let (older, _) = asks
        .split_once("[completion_hold]")
        .expect("the completion hold is defined");
    let without = older.replace("owner_only = true\n", "");
    assert_ne!(asks, without, "the repository's file marks a question");
    let compiled = compiled_all(&set(followed(FOLLOWED), &flow::asks_file(), &without));
    assert_eq!(compiled.owner_only_questions, Vec::<String>::new());
}

// The question of a test of an answer does not wait for the answer, so the test is no precondition: it would hold the
// work while the question says the work goes on. Fails where a cell may require a test of an answer.
#[test]
fn a_test_of_an_answer_is_no_precondition() {
    let source = set(answer_asks(), "tests/followed.toml", FOLLOWED);
    let source = edit(
        source,
        "cells/check.toml",
        "outputs = [\"ci\"]",
        "requires = { test = \"followed\" }\noutputs = [\"ci\"]",
    );
    let what = AnswerRequired {
        test: "followed".to_string(),
    };
    assert_eq!(
        faults_with(&source, &has_all()),
        [at("cells/check.toml", "requires.test", what)]
    );
}

// The architect's test `followed` gives the words the engine asks the question `follow` in, in P1's questions: two
// options, the first of which, "Follow", P2's condition looks for. Fails where the repository's architect flow leaves
// its question to P1's agent.
#[test]
fn the_architects_test_of_an_answer_gives_the_words_the_engine_asks_follow_in() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow/architect");
    let source = flow::read(&dir).expect("the architect's flow is read");
    let has = flow::Has {
        sources: names(&[
            "answer",
            "answering",
            "architects",
            "happened",
            "owner_waits",
            "main",
            "session",
            "start",
            "running",
            "talks",
            "tree",
            "conversation",
        ]),
        acts: names(&["place", "adopt"]),
        tools: names(&["act", "item_text", "look", "query", "version", "conversation"]),
        ..Default::default()
    };
    let architect = flow::compile(&source, &has).unwrap_or_else(|faults| {
        panic!(
            "the architect's flow does not compile: {}",
            test_support::short(&faults)
        )
    });
    let name = TestName::from("followed");
    let answer = (architect.flow.tests()[&name].answer.as_ref()).expect("a test of an answer");
    assert_eq!(
        (answer.question.as_str(), answer.cell.as_str(), answer.option),
        ("follow", "P1", 1)
    );
    let words = &architect.question_words[&name];
    assert!(!words.ask.is_empty());
    let does: Vec<&str> = words.options.iter().map(|o| o.does.as_str()).collect();
    assert_eq!(does, ["Follow", "Do not follow"]);
}

#[test]
fn only_a_test_of_an_answer_names_a_question() {
    let source = edit(
        answer_asks(),
        "tests/may_merge.toml",
        "is = \"red\"",
        "is = \"red\"\nquestion = { name = \"go\", asked_in = \"answer\", option = 1 }",
    );
    let what = QuestionOfAnotherKind {
        test: "may_merge".to_string(),
    };
    assert_eq!(
        faults_with(&source, &has_all()),
        [at("tests/may_merge.toml", "question", what)]
    );
}

#[test]
fn a_cell_does_not_run_on_the_answer_to_its_own_question() {
    // The answering cell's condition becomes the owner's answer to its own question, about the reply it writes: the
    // cell would never run to change the reply once the owner answered otherwise. What the condition read before is
    // shown, so that it keeps a reader.
    let source = set(answer_asks(), "tests/has_comment.toml", FOLLOWED);
    let source = edit(
        source,
        "blocks/owner/commented.toml",
        "from = \"owner\"",
        "from = \"owner\"\nshown = true",
    );
    let own = TestOnOwnOutput {
        test: "has_comment".to_string(),
        block: "answer_questions".to_string(),
    };
    assert_eq!(
        faults_with(&source, &has_all()),
        [at("cells/answer.toml", "when.test", own)]
    );
}
