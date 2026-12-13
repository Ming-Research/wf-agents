use std::path::Path;

use flow::agents::{Ability, Agents};

use super::*;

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
    flow::agents::read(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow"))
        .expect("what is written beside the flows is read")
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

// A line that only reads is refused every tool that edits a file and every git command that changes the repository,
// and may still read with git; a line that writes is refused neither.

// A line that only reads is refused every tool that edits a file and every git command that changes the repository,
// and may still read with git; a line that writes is refused neither.
#[test]
fn a_line_that_only_reads_edits_nothing_and_changes_no_repository() {
    let refused = of(true).refused;
    for t in EDIT_TOOLS {
        assert!(refused.iter().any(|r| r == t), "{t}");
    }
    for g in GIT_CHANGES {
        assert!(refused.contains(&format!("Bash(git {g} *)")), "git {g}");
    }
    for g in ["show", "diff", "log", "fetch", "grep"] {
        assert!(!refused.contains(&format!("Bash(git {g} *)")), "git {g}");
    }
    let writes = of(false).refused;
    assert!(!writes.iter().any(|r| r == "Edit" || r == "Bash(git commit *)"));
}

// Every line is refused every heavy command and pushing whole, though the words let it run shell commands: the command
// line refuses what any rule refuses even where another allows it, so `Bash` allowed whole takes none of them back.
// Reference: the command line's own rule, that a refusal beats an allow.
#[test]
fn every_heavy_command_is_refused_whole_though_shell_commands_are_allowed() {
    for reads_only in [false, true] {
        let permissions = of(reads_only);
        assert!(
            permissions.allowed.iter().any(|r| r == "Bash"),
            "shell is allowed whole"
        );
        for command in REFUSED {
            assert!(
                permissions.refused.contains(&format!("Bash({command} *)")),
                "{command} on a line with reads_only {reads_only}"
            );
        }
        let given = permissions.arguments();
        let at = given.iter().position(|a| a == "--disallowedTools").expect("refused");
        assert_eq!(given[at + 1..], permissions.refused[..]);
    }
}

// The words of what agents may do are turned into what the program's own flags take: the tools it is given, the rules
// that allow them, and the directories it may reach. The real words give exactly what the installation gave before it
// was wf-agents' to give: the same tools and the same allow rules, none twice, and the engine's temporary directory
// with no trailing slash, as the rule and the flag write it. Reference: the installation's own former arguments.
#[test]
fn the_flows_words_are_turned_into_the_programs_tools_rules_and_directories() {
    let permissions = of(false);
    let mut tools = permissions.tools.clone();
    tools.sort();
    let mut wanted = strings(&[
        "Bash",
        "Read",
        "Edit",
        "Write",
        "Agent",
        "Grep",
        "Glob",
        "WebSearch",
        "WebFetch",
    ]);
    wanted.sort();
    assert_eq!(tools, wanted, "each tool once");
    let mut allowed = permissions.allowed.clone();
    allowed.sort();
    let mut wanted = strings(&[
        "Bash",
        "Grep",
        "Glob",
        "WebSearch",
        "WebFetch",
        "Edit(//x/W/**)",
        "Edit(//x/T/**)",
    ]);
    wanted.sort();
    assert_eq!(allowed, wanted, "each rule once");
    assert_eq!(permissions.directories, ["/x/W", "/x/T"]);
    // The same directories with or without their trailing slash give the same.
    let without = Permissions::of(
        false,
        &beside().allowed.may,
        Path::new("/x/W/"),
        Path::new("/x/T"),
        &commands(),
    );
    assert_eq!(without, permissions);
}

// Each word carries its own part and no other: `web` is the two web tools and no directory, `temp_files` is the
// directory and its edit rule, `shell` the shell, and a list of no word gives the program no tool and no rule.
#[test]
fn each_word_gives_its_own_tools_and_rules() {
    let only = |word| Permissions::of(false, &[word], Path::new(WORKTREE), Path::new(TEMP), &[]);
    let web = only(Ability::Web);
    assert_eq!(
        (web.tools, web.allowed),
        (strings(&["WebSearch", "WebFetch"]), strings(&["WebSearch", "WebFetch"]))
    );
    assert!(web.directories.is_empty());
    let temp = only(Ability::TempFiles);
    assert_eq!(temp.tools, ["Read", "Edit", "Write"]);
    assert_eq!(
        (temp.allowed, temp.directories),
        (strings(&["Edit(//x/T/**)"]), strings(&["/x/T"]))
    );
    let files = only(Ability::Files);
    assert_eq!(files.tools, ["Read", "Grep", "Glob", "Edit", "Write"]);
    assert_eq!(files.allowed, ["Grep", "Glob", "Edit(//x/W/**)"]);
    assert_eq!(files.directories, ["/x/W"]);
    let shell = only(Ability::Shell);
    assert_eq!((shell.tools, shell.allowed), (strings(&["Bash"]), strings(&["Bash"])));
    let subagents = only(Ability::Subagents);
    assert_eq!(subagents.tools, ["Agent"]);
    assert!(subagents.allowed.is_empty() && subagents.directories.is_empty());
    let none = Permissions::of(false, &[], Path::new(WORKTREE), Path::new(TEMP), &[]);
    assert_eq!(none.arguments(), ["--tools", ""], "no tool, no rule, no directory");
}

// The permissions reach the command line as its flags: the tools, then the allowed rules, then each directory, then
// the refused rules; a list of nothing is not given as an empty flag, but the tools always are, since none given
// would leave the program every tool it has.
#[test]
fn the_permissions_are_given_as_the_command_lines_flags() {
    let writes = of(false);
    let given = writes.arguments();
    let allowed = given.iter().position(|a| a == "--allowedTools").expect("allowed");
    let directory = given.iter().position(|a| a == "--add-dir").expect("a directory");
    let refused = given.iter().position(|a| a == "--disallowedTools").expect("refused");
    assert_eq!(given[0], "--tools");
    assert_eq!(given[1], writes.tools.join(","));
    assert!(allowed < directory && directory < refused);
    assert_eq!(given[allowed + 1..directory], writes.allowed[..]);
    // Each directory after a flag of its own, the worktree and then the temporary directory.
    assert_eq!(given[directory..refused], ["--add-dir", "/x/W", "--add-dir", "/x/T"]);
    assert_eq!(given[refused + 1..], writes.refused[..]);
    let nothing = Permissions::of(true, &[], Path::new(WORKTREE), Path::new(TEMP), &[]).arguments();
    assert!(
        !nothing.iter().any(|a| a == "--allowedTools" || a == "--add-dir"),
        "{nothing:?}"
    );
}

/// Every one of the five words, in the order the flow's file writes them.
const WORDS: [Ability; 5] = [
    Ability::Shell,
    Ability::Files,
    Ability::TempFiles,
    Ability::Web,
    Ability::Subagents,
];

/// The words of the set that bit `mask` of `0..32` picks.
fn picked(mask: usize) -> Vec<Ability> {
    WORDS
        .iter()
        .enumerate()
        .filter(|(i, _)| mask & (1 << i) != 0)
        .map(|(_, w)| *w)
        .collect()
}

/// The tool names the program's tools reference lists as built-in tools that the engine may name in `--tools`.
const DOCUMENTED_TOOLS: [&str; 9] = [
    "Agent",
    "Bash",
    "Edit",
    "Glob",
    "Grep",
    "Read",
    "WebFetch",
    "WebSearch",
    "Write",
];

// Whatever set of words the flow holds, the round's tools, rules and directories are what the program can read and what
// the words say, and nothing more: no tool, rule or directory twice; no empty or flag-like item that the program's
// variadic flags would end at; no allow rule for a tool the round is not given, which would be dead; a tool, rule or
// directory only for a word that gives it; and a refusal that no word takes back. Reference: the program's
// command-line reference (`--tools` names the tools the session has and its flags take lists that end at the next flag)
// and permission rules (a tool name, or a name with a pattern between parentheses; `//path` is an absolute path). All
// 32 sets of words on a line that writes and one that only reads, in microseconds.
#[test]
fn every_set_of_words_gives_tools_rules_and_directories_the_program_can_read_and_nothing_a_word_does_not_give() {
    let refused_whatever = of(false).refused;
    for mask in 0..32 {
        let may = picked(mask);
        let has = |w: Ability| may.contains(&w);
        for reads_only in [false, true] {
            let p = Permissions::of(reads_only, &may, Path::new("/x/W/"), Path::new("/x/T/"), &commands());
            let at = format!("{may:?} reads_only {reads_only}: {p:?}");
            for (name, list) in [
                ("tools", &p.tools),
                ("allowed", &p.allowed),
                ("directories", &p.directories),
            ] {
                let mut seen = list.clone();
                seen.sort();
                seen.dedup();
                assert_eq!(seen.len(), list.len(), "{name} holds an item twice: {at}");
                assert!(
                    list.iter()
                        .all(|i| !i.is_empty() && !i.starts_with('-') && !i.contains(',')),
                    "{name} holds an item the flags would misread: {at}"
                );
            }
            for rule in p.allowed.iter().chain(&p.refused) {
                let (name, pattern) = match rule.split_once('(') {
                    Some((name, rest)) => (
                        name,
                        Some(rest.strip_suffix(')').unwrap_or_else(|| panic!("{rule}: {at}"))),
                    ),
                    None => (rule.as_str(), None),
                };
                assert!(name.chars().all(|c| c.is_ascii_alphabetic()), "{rule}");
                assert!(pattern.is_none_or(|p| !p.contains(['(', ')'])), "{rule}");
            }
            for rule in &p.allowed {
                let name = rule.split('(').next().unwrap();
                assert!(
                    p.tools.iter().any(|t| t == name),
                    "the allowed {rule} is for a tool the round lacks: {at}"
                );
            }
            assert_eq!(has(Ability::Shell), p.tools.iter().any(|entry| entry == "Bash"), "{at}");
            assert_eq!(
                has(Ability::Shell),
                p.allowed.iter().any(|entry| entry == "Bash"),
                "{at}"
            );
            assert_eq!(
                has(Ability::Files),
                p.allowed.iter().any(|entry| entry == "Edit(//x/W/**)"),
                "{at}"
            );
            assert_eq!(
                has(Ability::Files),
                p.directories.iter().any(|entry| entry == "/x/W"),
                "{at}"
            );
            assert_eq!(
                has(Ability::Web),
                p.tools.iter().any(|entry| entry == "WebFetch"),
                "{at}"
            );
            assert_eq!(
                has(Ability::Web),
                p.tools.iter().any(|entry| entry == "WebSearch"),
                "{at}"
            );
            assert_eq!(has(Ability::Subagents), p.tools.iter().any(|t| t == "Agent"), "{at}");
            assert_eq!(
                has(Ability::TempFiles),
                p.directories.iter().any(|entry| entry == "/x/T"),
                "{at}"
            );
            assert_eq!(
                p.directories.len(),
                usize::from(has(Ability::Files)) + usize::from(has(Ability::TempFiles)),
                "{at}"
            );
            assert_eq!(
                has(Ability::TempFiles),
                p.allowed.iter().any(|entry| entry == "Edit(//x/T/**)"),
                "{at}"
            );
            let reads = p.tools.iter().any(|entry| entry == "Read");
            assert_eq!(reads, has(Ability::Files) || has(Ability::TempFiles), "{at}");
            // A refusal is the same whatever the words, so that no word takes one back.
            let wanted = of(reads_only).refused;
            assert_eq!(p.refused, wanted, "{at}");
            assert!(refused_whatever.iter().all(|r| p.refused.contains(r)), "{at}");
        }
    }
}

// The tools the round is given are tool names the program documents, in its tools reference, as the exact strings that
// `--tools` and permission rules take: a name it does not list is not known to name a tool, and a tool the program does
// not give would take away what a word lets the agents do (the subagent tool, which the reference names `Agent`).
// Reference: the program's tools reference (code.claude.com/docs/en/tools-reference), its `--tools` row. Microseconds.
#[test]
fn every_tool_a_round_is_given_is_a_name_the_programs_tools_reference_lists() {
    let all = Permissions::of(false, &WORDS, Path::new("/x/W"), Path::new("/x/T"), &[]);
    for tool in &all.tools {
        assert!(
            DOCUMENTED_TOOLS.contains(&tool.as_str()),
            "{tool} is no documented tool name"
        );
    }
}

// What the agents may edit is the worktree by its absolute path, not by a path relative to the directory the program
// is in: the agents' shell keeps a `cd` from one command to the next, the program takes the directory it moved to as
// its current one, and a write outside it, such as one to `.github/workflows/` from `compiler/src`, is then asked
// about, which in a print-mode run is refused. So no rule that allows edits is relative, and the worktree is written
// as the temporary directory is: an absolute rule and a directory of its own. Reference: the program's permission
// rules (`./path` is relative to the current directory, `//path` is absolute) and what W208, W236 and W246 showed.
#[test]
fn what_files_lets_the_agents_edit_does_not_move_with_the_shell() {
    for mask in 0..32 {
        let may = picked(mask);
        if !may.contains(&Ability::Files) {
            continue;
        }
        let p = Permissions::of(false, &may, Path::new("/x/W/"), Path::new("/x/T"), &[]);
        let edits: Vec<&String> = p.allowed.iter().filter(|r| r.starts_with("Edit(")).collect();
        assert!(!edits.is_empty(), "{may:?}: no rule allows edits");
        for rule in &edits {
            let path = rule
                .strip_prefix("Edit(")
                .and_then(|r| r.strip_suffix(')'))
                .expect("a rule");
            assert!(path.starts_with("//"), "{rule} is not an absolute path: {may:?}");
        }
        assert!(edits.iter().any(|r| *r == "Edit(//x/W/**)"), "{may:?}: {edits:?}");
        assert!(p.directories.iter().any(|entry| entry == "/x/W"), "{may:?}: {p:?}");
        // Written as the temporary directory is, with the rule and the directory of the same path.
        if may.contains(&Ability::TempFiles) {
            assert!(edits.iter().any(|r| *r == "Edit(//x/T/**)") && p.directories.iter().any(|entry| entry == "/x/T"));
        }
    }
}

// A worktree's path is written into the rule and the flag as it is spelled, whatever its trailing separators: the
// program's rules take a space and parentheses in a path literally (`Edit(./Finance (2024)/**)` matches the folder as
// spelled), and `//` followed by the path from the root is the absolute path. The rule allows edits under that
// directory alone: its path ends at the directory's own name and then `/**`, so a sibling whose name begins with the
// same letters is not under it. Reference: the program's permission rules (code.claude.com/docs/en/permissions, the
// path pattern table and its note on parentheses). Microseconds.
#[test]
fn a_worktree_with_a_space_and_parentheses_is_written_as_it_is_spelled_in_its_rule_and_directory() {
    for spelled in ["/x/My data (2024)/W", "/x/My data (2024)/W/", "/x/My data (2024)/W///"] {
        let p = Permissions::of(false, &[Ability::Files], Path::new(spelled), Path::new("/x/T"), &[]);
        assert_eq!(
            p.allowed,
            ["Grep", "Glob", "Edit(//x/My data (2024)/W/**)"],
            "{spelled}"
        );
        assert_eq!(p.directories, ["/x/My data (2024)/W"], "{spelled}");
        assert_eq!(
            p.arguments()
                .windows(2)
                .filter(|w| w[0] == "--add-dir")
                .map(|w| w[1].as_str())
                .collect::<Vec<_>>(),
            ["/x/My data (2024)/W"],
            "{spelled}"
        );
    }
}

// How many trailing separators a worktree's path is given does not change what the program is given, for any set of
// words and either kind of line: the rule, the directory and the flags are those of the path without them. Reference:
// the same function's own result for the path without the separators. Microseconds.
#[test]
fn the_same_worktree_gives_the_same_permissions_however_its_trailing_separator_is_written() {
    for mask in 0..32 {
        let may = picked(mask);
        for reads_only in [false, true] {
            let bare = Permissions::of(reads_only, &may, Path::new("/x/W"), Path::new("/x/T"), &commands());
            for spelled in ["/x/W/", "/x/W//"] {
                let other = Permissions::of(reads_only, &may, Path::new(spelled), Path::new("/x/T"), &commands());
                assert_eq!(other, bare, "{may:?} reads_only {reads_only} {spelled}");
                assert_eq!(
                    other.arguments(),
                    bare.arguments(),
                    "{may:?} reads_only {reads_only} {spelled}"
                );
            }
        }
    }
}
