//! Who writes a block from outside the cells: a block no source writes says nobody changes what a source writes.

use flow::FaultKind::*;

use crate::support::{at, edit, faults, valid};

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
    assert_eq!(faults(&source), [at("blocks/owner/confirmed.toml", "changed_by", what)]);
}
