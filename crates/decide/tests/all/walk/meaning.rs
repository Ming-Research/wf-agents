//! The meaning of a version: who says whether a write changed what a block says.

use super::*;

#[test]
fn a_row_of_writes_each_said_not_to_matter_keeps_the_first_meaning() {
    let (mut w, _, plan, code) = planned();
    for _ in 0..3 {
        w.person_writes("background");
        w.run("research", &[("plan", DoesNotMatter)]);
        assert_eq!(w.decide(), resting());
    }
    // A change that matters is a change from the meaning the implementation knows, the first plan.
    w.person_writes("background");
    let p = w.run("research", &[("plan", Matters)]);
    assert_eq!(
        w.decide(),
        runs(
            "implement",
            vec![changed("plan", Some(plan), false)],
            &[("plan", Some(p)), ("code", Some(code))]
        )
    );
}

#[test]
fn a_first_version_a_run_hands_in_as_changing_nothing_is_new_to_no_cell_and_one_that_matters_runs_the_cells_after() {
    // Design document `data-and-context`, 9: a version its writer hands in as changing nothing in meaning is kept, and
    // is new to no cell, whoever its writer.
    let mut w = World::with_gate(vec![
        cell("research", &["background"], &["plan"]),
        cell("implement", &["plan"], &[]),
    ]);
    w.person_writes("background");
    w.run("research", &[]);
    // No plan has a version, so nothing runs the implementation.
    assert_eq!(w.decide(), resting());
    w.person_writes("background");
    w.run("research", &[("plan", DoesNotMatter)]);
    assert_eq!(w.decide(), resting());
    w.person_writes("background");
    let plan = w.run("research", &[("plan", Matters)]);
    assert_eq!(
        w.decide(),
        runs("implement", vec![changed("plan", None, false)], &[("plan", Some(plan))])
    );
}

#[test]
fn a_first_version_the_outside_writes_as_changing_nothing_is_new_to_no_cell_and_neither_is_what_keeps_its_meaning() {
    // Design document `data-and-context`, 9: a version its writer hands in as changing nothing in meaning is kept, and
    // is new to no cell.
    let mut w = World::with_gate(vec![cell("answer", &["asked"], &["reply"])]);
    w.written_outside("asked", "answer");
    w.outside_writes_not_mattering("asked");
    assert_eq!(w.decide(), resting());
    w.outside_writes_not_mattering("asked");
    assert_eq!(w.decide(), resting());
    // A version that changes the meaning runs the cell, which consumed none before it.
    let changed_at = w.outside_writes("asked");
    assert_eq!(
        w.decide(),
        runs(
            "answer",
            vec![changed("asked", None, false)],
            &[("asked", Some(changed_at)), ("reply", None)]
        )
    );
}

// An empty text says nothing where no content stands before it, so that nothing is woken for it; over content of a block
// that replaces its versions it clears them, which is a change. Each write is a run that is woken and writes the notes.
#[test]
fn an_empty_text_written_where_nothing_stands_says_nothing_and_over_content_it_clears() {
    let mut w = World::with_gate(vec![cell("ask", &["topic"], &["notes"]), cell("use", &["notes"], &[])]);
    w.person_writes("topic");
    w.run("ask", &[("notes", Nothing)]);
    assert_eq!(w.decide(), resting());
    w.person_writes("topic");
    w.run("ask", &[("notes", Nothing)]);
    assert_eq!(w.decide(), resting());
    // Content is a change, and runs the reader, which consumed none before.
    w.person_writes("topic");
    let written = w.run("ask", &[("notes", Matters)]);
    assert_eq!(w.decide(), runs("use", first(&["notes"]), &[("notes", Some(written))]));
    w.run("use", &[]);
    assert_eq!(w.decide(), resting());
    // Written empty over that content, it is a clearing.
    w.person_writes("topic");
    let cleared = w.run("ask", &[("notes", Nothing)]);
    assert_eq!(
        w.decide(),
        runs(
            "use",
            vec![changed("notes", Some(written), false)],
            &[("notes", Some(cleared))]
        )
    );
}

// Reference: the owner's answer to an-empty-text-says-nothing: an empty text over an empty one has no meaning of its own,
// and over content it is a clearing, which is a change; so a clearing wakes the reader once, a second empty text after it
// wakes none, and content after that is a change again.
#[test]
fn an_empty_text_over_a_clearing_says_nothing_and_content_after_it_runs_the_reader_again() {
    let mut w = World::with_gate(vec![cell("ask", &["topic"], &["notes"]), cell("use", &["notes"], &[])]);
    w.person_writes("topic");
    w.run("ask", &[("notes", Matters)]);
    assert_eq!(reasons(&w.decide()).0, "use");
    w.run("use", &[]);
    assert_eq!(w.decide(), resting());
    // The clearing wakes the reader, which has consumed the content.
    w.person_writes("topic");
    w.run("ask", &[("notes", Nothing)]);
    assert_eq!(reasons(&w.decide()).0, "use");
    w.run("use", &[]);
    assert_eq!(w.decide(), resting());
    // Another empty text over the cleared one wakes nobody.
    w.person_writes("topic");
    w.run("ask", &[("notes", Nothing)]);
    assert_eq!(w.decide(), resting());
    // Content again is a change.
    w.person_writes("topic");
    w.run("ask", &[("notes", Matters)]);
    assert_eq!(reasons(&w.decide()).0, "use");
}

// A block the owner and a cell add entries to replaces none of them: an empty entry has no meaning, whatever stands
// before it.
#[test]
fn an_empty_entry_of_a_dialogue_says_nothing_whatever_stands_before_it() {
    let mut w = World::with_gate(vec![
        cell("ask", &["topic", "spoken"], &["spoken"]),
        cell("use", &["spoken"], &[]),
    ]);
    w.dialogue("spoken");
    w.person_writes("topic");
    w.outside_writes("spoken");
    w.run("ask", &[("spoken", Matters)]);
    w.run("use", &[]);
    assert_eq!(w.decide(), resting());
    w.person_writes("topic");
    w.run("ask", &[("spoken", Nothing)]);
    assert_eq!(w.decide(), resting());
    // An entry with something in it runs the reader.
    w.person_writes("topic");
    w.run("ask", &[("spoken", Matters)]);
    assert_eq!(reasons(&w.decide()).0, "use");
}

#[test]
fn a_persons_confirmation_that_leaves_a_choice_as_it_was_runs_nobody_and_a_changed_choice_runs_its_readers() {
    let (mut w, choice) = chosen();
    let yes = w.person_confirms("choice", "yes");
    assert_eq!(w.decide(), resting());
    let no = w.person_sets("choice", "no");
    assert_eq!(
        w.decide(),
        runs(
            "use",
            vec![changed("choice", Some(choice), false)],
            &[("choice", Some(no))]
        )
    );
    let new_input = |at| decide::input_is_new_indexed_at(&w.flow, &w.records, &"use".into(), &"choice".into(), at);
    assert_eq!(new_input(yes), Some(false));
    assert_eq!(new_input(no), Some(true));
    assert_eq!(
        w.records.next_meaning_candidate(&"choice".into(), Some(choice)),
        Some(no)
    );
    let block = "choice".into();
    w.person_confirms("choice", "no");
    assert_eq!(
        w.records.person_value_change_bounds(&block, "no", Some(choice)),
        Some((no, no))
    );
    assert_eq!(w.records.person_value_change_bounds(&block, "yes", Some(choice)), None);
    w.person_sets("choice", "yes");
    let no_again = w.person_sets("choice", "no");
    assert_eq!(
        w.records.person_value_change_bounds(&block, "no", Some(choice)),
        Some((no, no_again))
    );
    assert_eq!(
        w.records.person_value_change_bounds(&block, "no", Some(no)),
        Some((no_again, no_again))
    );
    let outside = w.outside_sets("choice", "yes");
    assert_eq!(w.records.next_value_change(&block, "yes", no_again), Some(outside));
    assert_eq!(w.records.next_person_value_change(&block, "yes", Some(no_again)), None);
}

// The block the engine writes from outside as a choice with a text beside its value, as a work's block of what it depends
// on: a text that lists one more item under the value it already has changes no meaning, and a value that changes does.
#[test]
fn the_outside_writing_a_choice_again_with_the_value_it_has_runs_nobody_and_another_value_runs_its_readers() {
    let (mut w, choice) = chosen();
    w.outside_sets("choice", "yes");
    assert_eq!(w.decide(), resting());
    let no = w.outside_sets("choice", "no");
    assert_eq!(
        w.decide(),
        runs(
            "use",
            vec![changed("choice", Some(choice), false)],
            &[("choice", Some(no))]
        )
    );
}

#[test]
fn a_cell_writing_a_choice_again_with_the_same_value_changes_no_meaning() {
    let (mut w, _) = chosen();
    w.person_writes("topic");
    w.run("ask", &[("choice", Value("yes"))]);
    assert_eq!(w.decide(), resting());
}

#[test]
fn a_write_said_not_to_matter_by_a_run_that_did_not_see_what_it_wrote_over_is_not_taken_at_its_word() {
    let (mut w, _, known, code) = planned();
    w.person_writes("background");
    w.start("research");
    // A person rewrites the plan while the research's round is under way: the research never saw it.
    w.person_writes("plan");
    let plan = w.finish("research", &[("plan", DoesNotMatter)]);
    assert_eq!(
        w.decide(),
        runs(
            "implement",
            vec![changed("plan", Some(known), false)],
            &[("plan", Some(plan)), ("code", Some(code))]
        )
    );
}

// A run that began with no version of the block, and wrote it as changing nothing over one the outside wrote as
// changing nothing, did not see a meaning to keep: its write stands as a change, which is new to the cell that reads it.
#[test]
fn a_write_said_not_to_matter_by_a_run_told_of_no_version_changes_the_meaning_over_one_that_changes_nothing() {
    let mut w = World::with_gate(vec![
        cell("research", &["background"], &["plan"]),
        cell("implement", &["plan"], &["code"]),
    ]);
    w.person_writes("background");
    w.start("research");
    w.outside_writes_not_mattering("plan");
    w.finish("research", &[("plan", DoesNotMatter)]);
    let decision = w.decide();
    assert!(
        matches!(decision, Decision::Run { ref cell, .. } if cell.as_str() == "implement"),
        "{decision:?}"
    );
}

// A round told of the version a person wrote while it was under way, which is put in to it, saw the meaning it writes
// over: its write said not to matter keeps that meaning, as it does where the round began with it.
#[test]
fn a_write_said_not_to_matter_by_a_run_told_of_what_it_wrote_over_after_its_round_began_keeps_that_meaning() {
    let (mut w, _, known, _) = planned();
    w.person_writes("background");
    let run = w.start("research");
    let rewritten = w.person_writes("plan");
    let at = w.tick();
    w.records.push_put_in(PutIn {
        adopted_main: false,
        run,
        block: "plan".into(),
        version: rewritten,
        at,
    });
    let wrote = w.finish("research", &[("plan", DoesNotMatter)]);
    let all = decide::versions(&w.records);
    let versions = &all[&BlockId::from("plan")];
    let meaning = |at: Seq| versions.iter().find(|v| v.at == at).map(|v| v.meaning);
    assert_eq!(meaning(known), Some(Some(known)));
    assert_eq!(meaning(rewritten), Some(Some(rewritten)));
    assert_eq!(meaning(wrote), Some(Some(rewritten)));
}

#[test]
fn of_two_cells_that_write_one_block_the_latest_write_is_current_whoever_wrote_it() {
    let cells = vec![
        cell("first", &["x"], &["plan"]),
        cell("second", &["y"], &["plan"]),
        cell("reader", &["plan"], &[]),
    ];
    let mut w = World::with_gate(cells);
    let x1 = w.person_writes("x");
    w.person_writes("y");
    w.run("first", &[("plan", Matters)]);
    let p2 = w.run("second", &[("plan", Matters)]);
    assert_eq!(w.decide(), runs("reader", first(&["plan"]), &[("plan", Some(p2))]));
    w.run("reader", &[]);
    let x2 = w.person_writes("x");
    assert_eq!(
        w.decide(),
        runs(
            "first",
            vec![changed("x", Some(x1), false)],
            &[("x", Some(x2)), ("plan", Some(p2))]
        )
    );
    let p3 = w.run("first", &[("plan", Matters)]);
    assert_eq!(
        w.decide(),
        runs("reader", vec![changed("plan", Some(p2), false)], &[("plan", Some(p3))])
    );
}

#[test]
fn a_choice_rewritten_without_a_value_has_changed_its_meaning_whatever_its_writer_says() {
    let cells = vec![
        cell("ask", &["topic"], &["choice"]),
        when("choice", "yes", cell("extra", &["topic"], &[])),
        cell("use", &["choice"], &[]),
    ];
    let mut w = World::with_gate(cells);
    w.person_writes("topic");
    let yes = w.run("ask", &[("choice", Value("yes"))]);
    w.run("extra", &[]);
    w.run("use", &[]);
    assert_eq!(w.decide(), resting());
    w.person_writes("topic");
    // The ask writes the choice again with no value and says it does not matter: the extra is skipped now, and the
    // reader of the choice runs.
    let none = w.run("ask", &[("choice", DoesNotMatter)]);
    assert_eq!(
        w.decide(),
        runs(
            "use",
            vec![changed("choice", Some(yes), false)],
            &[("choice", Some(none))]
        )
    );
}

#[test]
fn a_run_at_rest_whose_output_a_cell_before_it_rewrote_as_not_mattering_goes_on_and_is_taken_at_its_word() {
    // Both cells may write the plan; the reader comes after both.
    let cells = vec![
        cell("draft", &["brief"], &["plan"]),
        cell("refine", &["notes"], &["plan"]),
        cell("reader", &["plan"], &[]),
    ];
    let mut w = World::with_gate(cells);
    w.person_writes("brief");
    w.person_writes("notes");
    w.run("draft", &[("plan", Matters)]);
    w.run("refine", &[("plan", Matters)]);
    w.run("reader", &[]);
    w.person_writes("notes");
    let refine = w.start("refine");
    w.returns("refine");
    // The draft, before it, rewrites the plan as not mattering: what the refinement started from keeps its meaning.
    w.person_writes("brief");
    w.run("draft", &[("plan", DoesNotMatter)]);
    assert_eq!(w.decide(), go_on("refine", refine));
    w.go_on("refine");
    // The refinement says its plan does not matter. The version it writes over was written after its run started,
    // but has the meaning of the one it started from: it saw that meaning, and the reader is not run.
    w.finish("refine", &[("plan", DoesNotMatter)]);
    assert_eq!(w.decide(), resting());
}
