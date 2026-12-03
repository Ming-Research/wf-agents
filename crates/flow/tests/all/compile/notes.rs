//! Notes: a block people write may be a note, their words to the cells that read it, which a paused work still
//! answers; a block people do not write is none, and nor is a choice.

use flow::FaultKind::*;

use crate::support::{at, compiled, edit, faults, set, valid};

#[test]
fn a_block_people_write_may_be_a_note_and_the_deciding_code_knows_it() {
    let source = edit(
        valid(),
        "blocks/judging/opinions.toml",
        "from = \"owner\"",
        "from = \"owner\"\nnote = true",
    );
    let c = compiled(&source);
    assert!(c.blocks[&"opinions".into()].writers.note);
    assert!(!c.blocks[&"comments".into()].writers.note);
    assert!(c.flow.is_note(&"opinions".into()));
    assert!(!c.flow.is_note(&"comments".into()));
}

#[test]
fn a_choice_is_no_note() {
    let source = edit(
        valid(),
        "blocks/owner/confirmed.toml",
        "from = \"owner\"",
        "from = \"owner\"\nnote = true",
    );
    let what = NoteIsAChoice {
        block: "confirmed".to_string(),
    };
    assert_eq!(faults(&source), [at("blocks/owner/confirmed.toml", "note", what)]);
}

#[test]
fn a_block_people_do_not_write_is_no_note() {
    let source = set(valid(), "blocks/plan.toml", "note = true");
    let what = NoteNotByPeople {
        block: "plan".to_string(),
    };
    assert_eq!(faults(&source), [at("blocks/plan.toml", "note", what)]);
}

#[test]
fn a_block_no_source_writes_says_nobody_changes_what_a_source_writes() {
    let source = edit(
        valid(),
        "blocks/owner/confirmed.toml",
        "from = \"owner\"",
        "from = \"owner\"\nchanged_by = \"owner\"",
    );
    let what = ChangedByWithoutSource {
        block: "confirmed".to_string(),
    };
    assert_eq!(
        faults(&source),
        [at("blocks/owner/confirmed.toml", "changed_by", what)]
    );
}
