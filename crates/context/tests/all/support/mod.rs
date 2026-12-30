//! What the tests of the context manager share: a small flow and the engineer's flow, their works taken through the
//! engine's own loop, and the words beside the repository's flows.
//!
//! The flow: `plan` and `build` on the line `engineer`, `review` on the line `reviewer`, and `close`, which nothing
//! runs, so that a work never ends. People write `request` and `notes`, and the plan, the opinions and the verdict
//! as well as the cells that write them, so that a return may write over a version it never saw. `plan` is run by the request and by
//! the review's opinions, and given the request, the notes, the opinions and its own plan; `build` is run by the plan
//! and given it, the request and its own code, and takes main in; `review` is run by the code and given it, the plan
//! and the notes, and hands in its verdict every time, which `close` is given. Each kind of datum is given by some
//! cell: `latest`, `last_and_latest` and `all`. People write `tree` too, which stands for the design tree: `plan` and
//! `build` are given it, and what changed in it the carrier says, as git would say the files that changed.

#![allow(dead_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use context::{Entered, Piece};
use decide::BlockId;
use flow::agents::Agents;
use flow::{Compiled, Has, Source};

const FLOW: &str = r#"
name = "sessions"
order = ["plan", "build", "review", "close"]

[limits]
runs = 1000
returns = 1000
calls = 1000
leaves = 1000

"#;

/// The small flow's lines and blocks, each in a file of its own.
const PARTS: [(&str, &str); 10] = [
    ("lines/engineer.toml", ""),
    ("lines/reviewer.toml", ""),
    ("blocks/request.toml", "from = \"owner\"\n"),
    ("blocks/notes.toml", "from = \"owner\"\n"),
    ("blocks/finish.toml", "from = \"owner\"\n"),
    ("blocks/tree.toml", "from = \"owner\"\n"),
    ("blocks/plan.toml", "from = \"owner\"\n"),
    ("blocks/code.toml", ""),
    ("blocks/opinions.toml", "from = \"owner\"\n"),
    ("blocks/verdict.toml", "values = [\"yes\", \"no\"]\nfrom = \"owner\"\n"),
];

const CELLS: [(&str, &str); 4] = [
    (
        "plan",
        r#"
title = "Plan"
kind = "agent"
line = "engineer"
task = "Write the plan for the request."
watches = ["request", "opinions"]
reads = ["notes", "plan", "tree"]
outputs = ["plan"]
tools = ["query"]

[kinds]
tree = "last_and_latest"
request = "latest"
notes = "all"
opinions = "last_and_latest"
plan = "latest"
"#,
    ),
    (
        "build",
        r#"
title = "Build"
kind = "agent"
line = "engineer"
task = "Build what the plan says."
takes_main = true
watches = ["plan"]
reads = ["request", "code", "tree"]
outputs = ["code"]
tools = ["query"]

[kinds]
tree = "last_and_latest"
plan = "last_and_latest"
request = "latest"
code = "latest"
"#,
    ),
    (
        "review",
        r#"
title = "Review"
kind = "agent"
line = "reviewer"
task = "Review the code."
watches = ["code"]
reads = ["plan", "notes"]
outputs = ["opinions", "verdict"]
must_write = ["verdict"]
tools = ["query"]

[kinds]
code = "last_and_latest"
plan = "latest"
notes = "all"
"#,
    ),
    (
        "close",
        r#"
title = "Close"
kind = "agent"
line = "engineer"
task = "Close the work."
watches = ["finish"]
reads = ["verdict"]
outputs = []
tools = ["query"]

[kinds]
finish = "latest"
verdict = "latest"
"#,
    ),
];

/// The tool every agent's cell of the small flow may ask the engine for.
pub const TOOL: &str = "query";

/// The small flow, compiled.
pub fn flow() -> Compiled {
    compiled(FLOW)
}

fn compiled(flow: &str) -> Compiled {
    let source = Source {
        flow: flow.to_string(),
        cells: (CELLS.iter())
            .map(|(id, text)| (id.to_string(), text.to_string()))
            .collect::<BTreeMap<_, _>>(),
        files: test_support::texts(&PARTS),
    };
    let has = Has {
        tools: [TOOL.to_string()].into(),
        ..Has::default()
    };
    flow::compile(&source, &has).expect("the small flow compiles")
}

/// What is written beside the repository's flows. No test changes those files, so a process keeps the one copy
/// `repo_flows` reads, from its first use.
pub fn beside() -> &'static Agents {
    static ONCE: std::sync::OnceLock<Agents> = std::sync::OnceLock::new();
    ONCE.get_or_init(repo_flows::beside)
}

/// A copy of what is written beside the repository's flows, to give a work.
pub fn words() -> Agents {
    beside().clone()
}

/// The source outside the work that writes what the branch holds for the plan.
pub const BRANCH: &str = "branch";

/// The small flow with `branch`, written from outside, which the plan reads, given its latest.
pub fn branched() -> Compiled {
    let mut files = test_support::texts(&PARTS);
    files.insert("blocks/branch.toml".to_string(), format!("from = \"{BRANCH}\"\n"));
    let cells = (CELLS.iter()).map(|(id, text)| {
        let text = match *id {
            "plan" => text
                .replace(
                    "reads = [\"notes\", \"plan\", \"tree\"]",
                    "reads = [\"notes\", \"plan\", \"tree\", \"branch\"]",
                )
                .replace("[kinds]\n", "[kinds]\nbranch = \"latest\"\n"),
            _ => text.to_string(),
        };
        (id.to_string(), text)
    });
    let source = Source {
        flow: FLOW.to_string(),
        cells: cells.collect::<BTreeMap<_, _>>(),
        files,
    };
    let has = Has {
        sources: [BRANCH.to_string()].into(),
        tools: [TOOL.to_string()].into(),
        ..Has::default()
    };
    flow::compile(&source, &has).expect("the small flow with what the branch holds compiles")
}

/// The small flow with the review run by the group `change`, of the code and the plan, in place of the code alone: the
/// line of why the review runs names the group and then each of its blocks that ran the round, by that block's numbers.
pub fn grouped() -> Compiled {
    let flow = format!("{FLOW}\n[groups]\nchange = [\"code\", \"plan\"]\n");
    let cells = (CELLS.iter()).map(|(id, text)| {
        let text = match *id {
            "review" => text
                .replace("watches = [\"code\"]", "watches = [\"change\"]")
                .replace("reads = [\"plan\", \"notes\"]", "reads = [\"notes\"]"),
            _ => text.to_string(),
        };
        (id.to_string(), text)
    });
    let source = Source {
        flow,
        cells: cells.collect::<BTreeMap<_, _>>(),
        files: test_support::texts(&PARTS),
    };
    let has = Has {
        tools: [TOOL.to_string()].into(),
        ..Has::default()
    };
    flow::compile(&source, &has).expect("the small flow with the review run by a group compiles")
}

// Each test binary uses some of these.
#[allow(unused_imports)]
pub use context::sim::{FOR, Given, Sim, changed};

/// A work of the small flow, the blocks the carrier compares itself being the tree.
pub fn small() -> Sim {
    sim_of(flow(), words())
}

/// A work of this flow, with these words beside it, the blocks the carrier compares itself being the tree.
pub fn sim_of(flow: Compiled, words: Agents) -> Sim {
    let mut sim = Sim::of(flow, words);
    sim.compared = compared();
    sim
}

/// The blocks whose versions the carrier compares itself: the tree.
pub fn compared() -> BTreeSet<BlockId> {
    BTreeSet::from([BlockId::from("tree")])
}

/// Carries the round out once, in the session as it stands, as the carrier does: its try fills what its message fills,
/// and it hands these blocks in. Gives what it was sent.
pub fn carry(sim: &mut Sim, blocks: &[(&str, &str, Option<&str>)]) -> Entered {
    let round = sim.round().expect("a round is given");
    let entered = sim.enter(&round, sim.begins(&round));
    sim.tries(&round, 1, entered.fills.clone());
    sim.hands_in(&round, blocks);
    entered
}

/// The directory that holds the repository's flows.
pub fn root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow")
}

/// The engineer's flow, compiled against what the engine has for it, as `wf-agents` compiles it.
pub fn engineer() -> Compiled {
    defined("engineer")
}

/// Every flow the repository defines, each a directory beside the files every agent is sent that holds a `flow.toml`,
/// compiled as [`defined`] compiles it, in the order of their names.
pub fn flows() -> Vec<Compiled> {
    let mut names: Vec<String> = (std::fs::read_dir(root()).expect("the flows' directory is read"))
        .map(|entry| entry.expect("an entry of the flows' directory is read").path())
        .filter(|dir| dir.join("flow.toml").is_file())
        .filter_map(|dir| Some(dir.file_name()?.to_str()?.to_string()))
        .collect();
    names.sort();
    names.iter().map(|name| defined(name)).collect()
}

/// The flow of this directory of the repository's, compiled against what the engine has for it, as `wf-agents`
/// compiles it.
pub fn defined(name: &str) -> Compiled {
    let source = flow::read(&root().join(name)).unwrap_or_else(|e| panic!("the flow {name} is read: {e}"));
    compiled_as(name, &source)
}

/// The flow of these files, named so, compiled against what the engine has for the repository's flows, as `wf-agents`
/// compiles them.
pub fn compiled_as(name: &str, source: &flow::Source) -> Compiled {
    let names = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<BTreeSet<_>>();
    let has = Has {
        sources: names(&[
            "answer",
            "answering",
            "architects",
            "asked",
            "completion_hold",
            "reach_declaration",
            "dependencies",
            "handed_in",
            "happened",
            "owner_waits",
            "main",
            "session",
            "start",
            "running",
            "head",
            "overseer",
            "talks",
            "test_times",
            "expected_files",
            "protected_reasons",
            "ahead",
            "precheck",
            "lot",
            "merge_mode",
            "batch_return",
            "queue",
            "reservation",
            "departures",
            "whole",
            "withdrawn",
            "merge_first",
            "fork_runs",
            "test_runs",
            "tree",
            "conversation",
            "words",
        ]),
        acts: names(&[
            "start",
            "check",
            "mergeable",
            "enter",
            "gather",
            "whole",
            "land",
            "reach",
            "ahead",
            "precheck",
            "landable",
            "merge",
            "deliver",
            "conclude",
            "complete",
            "prepare_completion",
            "check_completion",
            "complete_unchanged",
            "adopt",
            "place",
        ]),
        tools: names(&[
            "act",
            "fork",
            "item_text",
            "look",
            "query",
            "run_tests",
            "version",
            "conversation",
        ]),
        system: flow::system::reserved(beside()).into_iter().collect(),
        ..Default::default()
    };
    flow::compile(source, &has).unwrap_or_else(|e| panic!("the flow {name} compiles: {e:?}"))
}

/// Whether the text is the pieces with each place filled by some text: a place, and the places right after it, stand
/// for what comes before a place where the text after them is found.
pub fn fits(pieces: &[Piece], text: &str) -> bool {
    match pieces.split_first() {
        None => text.is_empty(),
        Some((Piece::Text { text: t }, rest)) => text.strip_prefix(t.as_str()).is_some_and(|after| fits(rest, after)),
        Some((Piece::Slot { .. }, rest)) => match rest.iter().position(|p| matches!(p, Piece::Text { .. })) {
            None => true,
            Some(next) => {
                let Piece::Text { text: t } = &rest[next] else {
                    return false;
                };
                text.match_indices(t.as_str())
                    .any(|(at, _)| fits(&rest[next..], &text[at..]))
            }
        },
    }
}
