//! The repository's flows, and the files beside them, as the tests of the other crates use them.
//!
//! [`deliver`] is the flow of a deliverable item as `flow/deliver` defines it, read and compiled once for a process: what
//! a test is given is a copy of it, which it may change. [`home`] is that flow named [`HOME`] and as one whose items
//! stand at a root of their project (`root = true`), the flow of the homes the items of a test stand under. A flow's
//! name and its `root` are all that differ between the two as compiled, in the fields that hold them and in the text of
//! the flow's own file that the flow is kept as, so [`home`] is a copy of the compiled flow with those set, which is
//! what compiling the files under that name gives (a test of this crate holds it so). [`beside`] is what is written
//! beside the flows (`flow/agents/`), read once for a process, which a test is given a copy of as well.

use std::path::Path;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

use flow::agents::Agents;
use flow::{Compiled, FLOW_FILE, Has, compile, read};

/// The name of the flow the homes of a test's items are on: the flow whose items stand at the root of a project.
pub const HOME: &str = "home";

/// The line of the flow's own file that says its name.
const NAMED: &str = "name = \"deliver\"";

/// The flow as it is compiled, once for the process.
static DELIVER: OnceLock<Compiled> = OnceLock::new();

/// How many times the process has compiled the flow.
static COMPILES: AtomicUsize = AtomicUsize::new(0);

/// What is written beside the flows, once for the process.
static BESIDE: OnceLock<Agents> = OnceLock::new();

/// How many times the process has read what is written beside the flows.
static READS: AtomicUsize = AtomicUsize::new(0);

/// The flow of a deliverable item as the repository defines it (`flow/deliver`), compiled against what the engine has
/// for it: the driver's sources of the dependencies and of whether the item runs, and the act `deliver`.
pub fn deliver() -> Compiled {
    DELIVER
        .get_or_init(|| {
            COMPILES.fetch_add(1, Ordering::SeqCst);
            let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow/deliver");
            let source = read(&dir).expect("the deliver flow is read");
            let has = Has {
                sources: ["dependencies".to_string(), "running".to_string()].into(),
                acts: ["deliver".to_string()].into(),
                ..Has::default()
            };
            compile(&source, &has).expect("the deliver flow compiles")
        })
        .clone()
}

/// The flow of the homes the items of a test stand under: the deliver flow named [`HOME`], as one whose items stand at a
/// root of their project (`root = true`). A home only delivers what stands under it, where the repository's flow whose
/// items stand at a root, the architect's, runs agents and never ends.
pub fn home() -> Compiled {
    let mut home = deliver();
    home.name = HOME.to_string();
    home.root = Some(flow::Root::Architect);
    // The files a flow is kept as are its definition's text, which says the name and the root as the flow's own file does.
    let (_, text) = (home.files.iter_mut())
        .find(|(path, _)| path == FLOW_FILE)
        .expect("the flow's own file is among its files");
    assert!(text.contains(NAMED), "the deliver flow names itself so");
    *text = text.replacen(NAMED, &format!("name = \"{HOME}\"\nroot = true"), 1);
    home
}

/// How many times this process has compiled the deliver flow.
pub fn compiles() -> usize {
    COMPILES.load(Ordering::SeqCst)
}

/// What is written beside the repository's flows (`flow/agents/`), as the engine reads it all: read once for the
/// process, as no test changes those files, and given as a copy that a test may change.
pub fn beside() -> Agents {
    BESIDE
        .get_or_init(|| {
            READS.fetch_add(1, Ordering::SeqCst);
            let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow");
            flow::agents::read(&root).expect("what is written beside the repository's flows is read")
        })
        .clone()
}

/// How many times this process has read what is written beside the repository's flows.
pub fn reads() -> usize {
    READS.load(Ordering::SeqCst)
}
