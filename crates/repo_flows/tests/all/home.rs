//! The flows of the crate against what compiling the repository's files gives.

use std::path::Path;

use flow::{Compiled, Has, compile, read};

/// What the flow's files give when compiled with the name line of `flow.toml` replaced by `name` and `root = true`, as
/// a flow of the repository whose items stand at a root would be written.
fn compiled_as_a_root(name: &str) -> Compiled {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow/deliver");
    let mut source = read(&dir).expect("the deliver flow is read");
    let named = "name = \"deliver\"";
    assert!(source.flow.contains(named), "the deliver flow names itself so");
    source.flow = source
        .flow
        .replacen(named, &format!("name = \"{name}\"\nroot = true"), 1);
    let has = Has {
        sources: ["dependencies".to_string(), "running".to_string()].into(),
        acts: ["deliver".to_string()].into(),
        ..Has::default()
    };
    compile(&source, &has).expect("the flow compiles")
}

// What `home` gives is the name and the root and nothing else of the flow, so that what the tests of the other
// crates take from it is what compiling the files again under that name would give. Fails where a derived flow differs
// in anything from that compile: a name not set, a root not set, or a part of the compiled flow that comes from the
// name or the root and is not changed.
#[test]
fn home_is_what_compiling_the_deliver_files_under_the_home_name_gives() {
    assert_eq!(repo_flows::home(), compiled_as_a_root(repo_flows::HOME));
}

// A process compiles the flow once, however many flows it takes from it. Fails where a call compiles it again.
#[test]
fn the_deliver_flow_is_compiled_once_for_a_process() {
    drop(repo_flows::deliver());
    drop(repo_flows::home());
    drop(repo_flows::deliver());
    assert_eq!(repo_flows::compiles(), 1);
}

// What `beside` gives is what the engine's own read of the files beside the repository's flows gives, and a process reads
// them once, however many copies it is given and however one of them is changed. Fails where it gives other than the
// read gives, reads them again for a call, or gives a copy whose change reaches the next one.
#[test]
fn what_is_beside_the_flows_is_read_once_for_a_process_and_is_what_the_engine_reads() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow");
    let read = flow::agents::read(&root).expect("what is written beside the flows is read");
    let mut first = repo_flows::beside();
    assert_eq!(format!("{first:?}"), format!("{read:?}"));
    first.halts.withdrawn = "changed".to_string();
    let second = repo_flows::beside();
    assert_eq!(second.halts.withdrawn, read.halts.withdrawn);
    assert_eq!(repo_flows::reads(), 1);
}
