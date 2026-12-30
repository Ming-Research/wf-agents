use std::path::Path;

use super::*;

/// The commands a round of the project is refused where the installation names one program, whose command is
/// `program`.
fn refused_commands(beside: &Agents, declaration: &Declaration, program: &str) -> Vec<String> {
    super::refused_commands(beside, declaration, &[program.to_string()])
}

/// What is wrong with what every agent is refused where the installation names one program, `claude`, whose command is
/// `program`.
fn faults(beside: &Agents, program: &str) -> Vec<String> {
    super::faults(beside, &[("claude".to_string(), program.to_string())])
}

/// What the place `{your_line}` says, as the files beside the repository's flows write it.
fn words() -> YourLine {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow/agents/your_line.toml");
    toml::from_str(&std::fs::read_to_string(&path).expect("the file is read")).expect("it reads")
}

/// The commands a round of the tests' project is refused, as the files beside the flows and its declaration give them:
/// the heavy commands of a project on many toolchains, and pushing, which every agent is refused.
const REFUSED: [&str; 29] = [
    "cargo",
    "rustc",
    "rustup",
    "make",
    "cmake",
    "ninja",
    "bazel",
    "tsc",
    "npx",
    "pnpm",
    "yarn",
    "bun",
    "deno",
    "npm",
    "node --test",
    "vitest",
    "jest",
    "go build",
    "go test",
    "go run",
    "pytest",
    "python -m pytest",
    "mvn",
    "gradle",
    "swift build",
    "swift test",
    "xcodebuild",
    "hyperfine",
    "git push",
];

/// Those, as a round is given them.
fn commands() -> Vec<String> {
    REFUSED.map(str::to_string).to_vec()
}

/// The files beside the repository's flows.
fn beside() -> Agents {
    crate::beside()
}

/// The temporary directory the tests hand the program, as `$TMPDIR` writes it on some machines: with a trailing `/`.
const TEMP: &str = "/x/T/";

/// The worktree the tests hand the program, with no trailing slash.
const WORKTREE: &str = "/x/W";

/// The permissions of a line, for what every agent may do as the repository's flows say, in the test's worktree and
/// temporary directory.
fn of(reads_only: bool) -> Permissions {
    Permissions::of(
        reads_only,
        &beside().allowed.may,
        Path::new(WORKTREE),
        Path::new(TEMP),
        &commands(),
    )
}

fn strings(list: &[&str]) -> Vec<String> {
    list.iter().map(|a| a.to_string()).collect()
}

/// A project that protects these paths, and has a work say only why a change there is needed.
fn protecting(paths: &[&str]) -> Protected {
    Protected {
        paths: strings(paths),
        ..Protected::default()
    }
}

/// What a line whose work has a branch of its own is told first, of the current directory.
const BRANCH: &str = "It is the worktree of the work's own branch: never switch to another branch.";

// An agent is told what its line may do in the worktree that no rule says by itself: that it changes no file, or that
// it commits there. A read-only line gets the local branch command before it tries to list branches.
#[test]
fn an_agent_is_told_what_its_line_may_do() {
    assert_eq!(
        of(true).told(&words(), false, &protecting(&[]), None, &[]),
        format!("{BRANCH} Read only. List branches with `git for-each-ref refs/heads`.")
    );
    assert_eq!(
        of(false).told(&words(), false, &protecting(&[]), None, &[]),
        format!("{BRANCH} Where your task allows changes, make them there and commit them there.")
    );
}

// An agent is told first what the current directory is, as its line says: to a line whose work has a branch of its
// own, that it is the worktree of that branch, before what the line may do there, whether it writes or only reads; and
// to a line that follows main, that it holds main's head on no branch. A line that only reads is told the
// paths the project protects after that it changes no file, as it judges a change of them; a line that follows main
// reads main and judges no change, and is not told them. Each part reads as a sentence of its own.
#[test]
fn an_agent_is_told_first_what_the_current_directory_is() {
    let protected = protecting(&["AGENTS.md"]);
    assert_eq!(
        of(false).told(&words(), false, &protected, None, &[]),
        "It is the worktree of the work's own branch: never switch to another branch. Where your task allows changes, \
         make them there and commit them there. The project protects `AGENTS.md`: change what is there only where the \
         work needs it."
    );
    assert_eq!(
        of(true).told(&words(), false, &protected, None, &[]),
        "It is the worktree of the work's own branch: never switch to another branch. Read only. List branches with \
         `git for-each-ref refs/heads`. The project protects `AGENTS.md`: the work may change what is there only where \
         it needs to."
    );
    assert_eq!(
        of(true).told(&words(), true, &protected, None, &[]),
        "It holds the head of main as the engine knew it when it sent the message that began what you are working on \
         now, and is on no branch. Read only. List branches with `git for-each-ref refs/heads`."
    );
}

// A line that writes is told the paths the project protects, after what else it may do, and one that only reads is
// told them too, after that it changes no file, as it may judge a change of them.
#[test]
fn a_line_that_writes_is_told_the_paths_the_project_protects() {
    let protected = protecting(&["AGENTS.md", "flow/", ".github/workflows/"]);
    let writes = of(false).told(&words(), false, &protected, None, &[]);
    assert_eq!(
        writes,
        format!(
            "{BRANCH} Where your task allows changes, make them there and commit them there. The project protects `AGENTS.md`, `flow/` and \
             `.github/workflows/`: change what is there only where the work needs it."
        )
    );
    let one = of(false).told(&words(), false, &protecting(&["AGENTS.md"]), None, &[]);
    assert!(
        one.ends_with(" The project protects `AGENTS.md`: change what is there only where the work needs it."),
        "{one}"
    );
    assert_eq!(
        of(true).told(&words(), false, &protected, None, &[]),
        format!(
            "{BRANCH} Read only. List branches with `git for-each-ref refs/heads`. The project protects `AGENTS.md`, `flow/` and \
             `.github/workflows/`: the work may change what is there only where it needs to."
        )
    );
}

// A line that writes is told where the project's expected values are, before the paths it protects; one that only reads
// is not, as it learns the files of a change from the datum it judges them by; a project with none says nothing.
#[test]
fn a_line_that_writes_is_told_where_the_expected_values_are_and_one_that_reads_is_not() {
    let expected = strings(&["crates/a/tests/data/", "fixtures/"]);
    let protected = protecting(&["AGENTS.md"]);
    assert_eq!(
        of(false).told(&words(), false, &protected, None, &expected),
        format!(
            "{BRANCH} Where your task allows changes, make them there and commit them there. The project's expected values are \
             `crates/a/tests/data/` and `fixtures/`. The project protects `AGENTS.md`: change what is there only \
             where the work needs it."
        )
    );
    assert_eq!(
        of(true).told(&words(), false, &protected, None, &expected),
        of(true).told(&words(), false, &protected, None, &[])
    );
    assert_eq!(
        of(false).told(&words(), false, &protecting(&[]), None, &[]),
        format!("{BRANCH} Where your task allows changes, make them there and commit them there.")
    );
}

// A line that writes is told, after the paths the project protects, what the project has a work say of a change under
// each path that says it, in the order of the paths and not of the table's keys; a line that only reads changes nothing
// and is not told it.
#[test]
fn a_line_that_writes_is_told_what_to_say_of_a_change_under_each_path_that_asks_it() {
    let mut protected = protecting(&["flow/", "db.sql", "AGENTS.md"]);
    for (path, say) in [("AGENTS.md", "who reads {paths}"), ("flow/", "how it was tried")] {
        protected.say.insert(path.to_string(), say.to_string());
    }
    let writes = of(false).told(&words(), false, &protected, None, &[]);
    assert!(
        writes.ends_with(
            ": change what is there only where the work needs it. Of a change to `flow/`, say also how it was tried. \
             Of a change to `AGENTS.md`, say also who reads {paths}."
        ),
        "{writes}"
    );
    let reads = of(true).told(&words(), false, &protected, None, &[]);
    assert!(!reads.contains("say also"), "{reads}");
}

// A line that changes only the project's tests is told their paths, and the paths the project protects after them; one
// that only reads is told it changes no file, and the paths the project protects after that.
#[test]
fn a_line_that_changes_only_the_tests_is_told_their_paths() {
    let tests = strings(&[":(glob)crates/**/tests/**", ":(glob)client/**/*.test.ts"]);
    let protected = protecting(&["AGENTS.md"]);
    assert_eq!(
        of(false).told(&words(), false, &protected, Some(&tests[..]), &[]),
        format!(
            "{BRANCH} Where your task allows changes, make them there and commit them there. Change only the project's tests, the files that \
             `:(glob)crates/**/tests/**` or `:(glob)client/**/*.test.ts` match. If a test must go into another file, \
             say so in what you hand in. The project protects `AGENTS.md`: change what is there only where the work \
             needs it."
        )
    );
    assert_eq!(
        of(true).told(&words(), false, &protected, Some(&tests[..]), &[]),
        format!(
            "{BRANCH} Read only. List branches with `git for-each-ref refs/heads`. The project protects `AGENTS.md`: \
             the work may change what is there only where it needs to."
        )
    );
}

// The agents' program is the installation's, not the flow's: the file beside the flows holds a slot for it, filled
// with what the settings name, so that no program is assumed. `claude` is refused where it is named, `codex` where that
// is, and a path as it is written; one program is never refused for another. A program that is blank or holds a `*` or
// a parenthesis would make a rule that matches more than it names, and is a fault naming the setting. Reference: the
// file beside the flows, which names `git push` and the slot.
#[test]
fn the_agents_program_the_installation_names_is_refused_and_no_other() {
    let beside = beside();
    let declaration = declaration(&beside);
    for (program, other) in [("claude", "codex"), ("codex", "claude"), ("/opt/ai/claude", "claude")] {
        let refused = refused_commands(&beside, &declaration, program);
        assert!(refused.iter().any(|c| c == "git push"), "{program}");
        assert!(refused.iter().any(|c| c == program), "{program}: {refused:?}");
        assert!(
            !refused.iter().any(|c| c == other),
            "{program} is not {other}: {refused:?}"
        );
        assert!(
            refused.iter().any(|c| c == "cargo"),
            "the project's heavy commands follow"
        );
        assert_eq!(faults(&beside, program), Vec::<String>::new(), "{program}");
    }
    for program in ["co*dex", " ", "co(dex", ""] {
        let faults = faults(&beside, program);
        assert_eq!(faults.len(), 1, "{program:?}: {faults:?}");
        assert!(faults[0].starts_with("agents.programs.claude.command: "), "{faults:?}");
    }
    // Where the installation names two programs, each one's command is refused, in the place of the one entry.
    let refused = super::refused_commands(&beside, &declaration, &["claude".to_string(), "codex".to_string()]);
    let at = |command: &str| refused.iter().position(|c| c == command);
    assert_eq!(
        (at("git push"), at("claude"), at("codex")),
        (Some(0), Some(1), Some(2)),
        "{refused:?}"
    );
}

/// The declaration of the repository, read against the files beside its flows.
fn declaration(beside: &Agents) -> Declaration {
    let text = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../wf-agents.toml"))
        .expect("the declaration is read");
    Declaration::read(&text, "wf-agents.toml", beside).expect("it is a declaration")
}

// What every agent is refused, beside the flows, and a project's heavy commands, in its declaration, are each held to
// the shape of a command: one that names nothing, or holds a `*` or a parenthesis, is said with where it is written.
// The repository's own files hold none of these.
#[test]
fn what_is_refused_is_held_to_the_shape_of_a_command() {
    let mut beside = beside();
    let mut declaration = declaration(&beside);
    assert_eq!(faults(&beside, "claude"), Vec::<String>::new());
    assert_eq!(heavy_faults(&declaration), Vec::<String>::new());
    declaration.heavy.commands.push("uv*".to_string());
    declaration.heavy.commands.push(" ".to_string());
    assert_eq!(
        heavy_faults(&declaration),
        [
            "wf-agents.toml [heavy]: each entry names a command".to_string(),
            "wf-agents.toml [heavy]: \"uv*\" holds a `*` or a parenthesis".to_string(),
        ]
    );
    beside.refused.commands.push(" ".to_string());
    assert_eq!(
        faults(&beside, "claude"),
        ["flow/agents/refused.toml: each entry names a command"]
    );
}

// What a round of this repository's project is refused is what the files that ship say: pushing, the heavy commands of
// `wf-agents.toml` and the agents' programs, each with its reason, to a line that writes and to one that only reads, and
// to the latter the git commands that change the repository besides. Fails where what a round is given leaves one out,
// which in a round of `codex` nothing else refuses. Reference: `agents/refused.toml` and the declaration. Milliseconds.
#[test]
fn a_rounds_hook_refuses_what_the_files_that_ship_say_each_with_its_reason() {
    let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../wf-agents.toml"))
        .expect("the declaration is read");
    let declaration = Declaration::read(&text, flow::agents::DECLARATION, &beside()).expect("it reads");
    assert!(!declaration.heavy.commands.is_empty());
    let programs = ["claude".to_string(), "codex".to_string()];
    for reads_only in [false, true] {
        let guard = guard(&beside(), &declaration, &programs, reads_only, "/engine");
        let rules = guard.rules(&[]);
        let why = |line: &str| {
            let input = serde_json::json!({ "tool_name": "Bash", "tool_input": { "command": line } });
            program::refuse::judge(&rules, &input)
        };
        let refused = |line: String, reason: &str| {
            let said = why(&line).unwrap_or_else(|| panic!("{line:?} is let be"));
            assert!(said.contains(reason), "{line:?}: {said}");
        };
        refused("git push origin x".to_string(), "only the engine pushes");
        for command in &declaration.heavy.commands {
            refused(format!("{command} x"), "it is heavy work for the host");
        }
        for command in &programs {
            refused(format!("{command} -p x"), "no agent starts an agents' program");
        }
        if reads_only {
            refused("git commit -m x".to_string(), "this line only reads the repository");
            refused("git branch x".to_string(), "git for-each-ref");
        } else {
            assert_eq!(why("git commit -m x"), None);
            assert_eq!(why("git branch x"), None);
        }
    }
}
