//! Whether the items of a flow stand at a root of their project's tree: only where its `flow.toml` says `root = true`.

use crate::support::{compiled, edit, valid};

// A flow says that its items stand at a root by its key `root`, which the compile carries to the engine and to the
// outline kept with each version; a flow that says nothing has no item at a root. Fails where the key is refused, or
// read as true where it is not written.
#[test]
fn a_flow_s_items_stand_at_a_root_only_where_its_flow_toml_says_so() {
    assert!(compiled(&valid()).root.is_none());
    let rooted = edit(
        valid(),
        "flow.toml",
        "name = \"small\"",
        "name = \"small\"\nroot = true",
    );
    let flow = compiled(&rooted);
    assert_eq!(flow.root, Some(flow::Root::Architect));
    assert_eq!(flow::Outline::of(&flow).root, flow.root);
    let said_no = edit(
        valid(),
        "flow.toml",
        "name = \"small\"",
        "name = \"small\"\nroot = false",
    );
    assert!(compiled(&said_no).root.is_none());
}

#[test]
fn the_batch_role_survives_in_the_outline() {
    let source = edit(
        valid(),
        "flow.toml",
        "name = \"small\"",
        "name = \"small\"\nroot = 'batch'",
    );
    assert_eq!(flow::Outline::of(&compiled(&source)).root, Some(flow::Root::Batch));
}
