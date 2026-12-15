//! The tools whose request new to a cell's row of calls is progress toward the limit of calls are the engine's to say
//! from the tools' own files, and every flow of the repository carries them (decision
//! the-limit-of-calls-is-the-line-of-the-cells-history).

use std::path::Path;

use super::has_of;

#[test]
fn the_flows_of_the_repository_carry_the_tools_whose_files_say_a_new_request_is_progress() {
    for name in ["architect", "engineer", "study"] {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow").join(name);
        let source = flow::read(&dir).expect("the flow is read");
        let has = has_of(&dir, &source);
        let compiled = flow::compile(&source, &has).expect("the flow compiles");
        let progress: Vec<&str> = compiled.progress_tools.iter().map(String::as_str).collect();
        assert_eq!(progress, ["act", "look", "query", "version"], "{name}");
    }
}
