//! Whether the items of a flow stand at a root of their project's tree: only where its `flow.toml` says `root = true`.

use crate::support::{compiled, edit, valid};

// A flow says that its items stand at a root by its key `root`, which the compile carries to the engine and to the
// outline kept with each version; a flow that says nothing has no item at a root. Fails where the key is refused, or
// read as true where it is not written.
#[test]
fn a_flow_s_items_stand_at_a_root_only_where_its_flow_toml_says_so() {
    assert!(!compiled(&valid()).root);
    let rooted = edit(
        valid(),
        "flow.toml",
        "name = \"small\"",
        "name = \"small\"\nroot = true",
    );
    let flow = compiled(&rooted);
    assert!(flow.root);
    assert!(flow::Outline::of(&flow).root, "the outline keeps it");
    let said_no = edit(
        valid(),
        "flow.toml",
        "name = \"small\"",
        "name = \"small\"\nroot = false",
    );
    assert!(!compiled(&said_no).root);
}
