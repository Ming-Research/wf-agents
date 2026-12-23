//! What the hook before a use of a tool refuses.
//!
//! The reference is how the same refusals are carried out for Claude Code, one of the programs behind the same
//! permissions (`program::Permissions`, which the file beside the flows gives every program alike, decision
//! the-flow-says-what-agents-may-do): the crate `claude` gives each refused command as a rule `Bash(<command> *)`, and
//! Claude Code's documentation of its permissions (code.claude.com/docs/en/permissions) says that a deny rule applies
//! when any subcommand matches it, the commands being split at `&&`, `||`, `;`, `|`, `|&`, `&` and newlines ("Compound
//! commands"), past leading assignments and the wrappers that run their argument as the command ("Wrappers"), and to a
//! command nested in a subshell, a substitution or a control-flow body. The split of a quoted text is where a shell
//! differs from a search for words: the reference there is the shell's quoting rules (POSIX, "Quoting").

use std::io::Write;
use std::process::{Command, Stdio};

use program::refuse::{Guard, Kind, Rules, command, denial, judge};
use serde_json::{Value, json};

/// The refusals of a line that writes, or with `reads` of one that only reads.
fn rules(reads: bool) -> Rules {
    let kind = |why: &str, refused: &[&str]| Kind {
        why: why.to_string(),
        refused: refused.iter().map(|c| c.to_string()).collect(),
    };
    let mut commands = vec![kind("pushes", &["git push"]), kind("heavy", &["cargo build"])];
    if reads {
        commands.push(kind("reads", &["git commit", "git add"]));
    }
    Rules {
        said: "refused `{command}`: {why}".to_string(),
        commands,
        tools: Kind {
            why: "edits".to_string(),
            refused: if reads {
                vec!["apply_patch".to_string()]
            } else {
                Vec::new()
            },
        },
    }
}

/// Why the line's running of the command is refused.
fn why(reads: bool, line: &str) -> Option<String> {
    judge(
        &rules(reads),
        &json!({ "tool_name": "Bash", "tool_input": { "command": line } }),
    )
}

fn refused(line: &str) -> bool {
    why(false, line).is_some()
}

// A refused command is refused where it is run after another in one command line, as agents often do after a `cd`, and
// a line that only reads is refused a commit made so. A command line none of whose commands is refused is let be. Fails
// where only how the whole command line begins is matched, which lets `cd x && cargo build` run the heavy work on the
// host.
#[test]
fn a_refused_command_run_after_another_is_refused() {
    for chained in [
        "cargo build --release",
        "cd crates/codex && cargo build --release",
        "ls; cargo build --release",
        "test -d target || cargo build --release",
        "cd crates/codex\ncargo build --release",
        "ls & cargo build",
        "ls |& cargo build",
    ] {
        assert!(refused(chained), "{chained:?}");
        assert!(why(true, chained).is_some(), "{chained:?}");
    }
    let commit = "git add -A && git commit -m 'a change'";
    assert_eq!(why(false, commit), None, "a line that writes commits");
    assert!(why(true, commit).is_some(), "a line that only reads does not");
    for let_be in ["cd crates/codex && ls", "ls; cat Cargo.toml", "git pushy"] {
        assert!(!refused(let_be), "{let_be:?}");
    }
}

// A refused command is refused under a wrapper that runs its argument, after an assignment (a substitution its value
// too), in a subshell, a substitution, a loop or a branch of a `case`. A wrapper around another command, and the words
// given to `echo` as text, are let be. Fails where only a command that begins the line or follows a separator is
// matched, which lets `timeout 600 cargo build` run on the host.
#[test]
fn a_refused_command_under_a_wrapper_an_assignment_or_a_subshell_is_refused() {
    for wrapped in [
        "timeout 600 cargo build --release",
        "timeout -s TERM 10m cargo build",
        "time cargo build --release",
        "nice cargo build --release",
        "nohup cargo build --release > build.log",
        "RUSTFLAGS=-Dwarnings cargo build --release",
        "(cargo build --release)",
        "echo \"$(cargo build --release 2>&1 | tail -n 5)\"",
        "echo \"`cargo build`\"",
        "for p in a b; do cargo build --release; done",
        "case \"$1\" in build) cargo build --release;; esac",
        "CARGO_TARGET_DIR=$(mktemp -d) cargo build --release",
        "cd crates/codex && TARGET=$(pwd)/target cargo build --release",
        "TARGET=$(dirname $(pwd))/target cargo build --release",
        "cd crates/codex && TARGET=`pwd`/target cargo build --release",
        "X=1 git push",
    ] {
        assert!(refused(wrapped), "{wrapped:?}");
    }
    for let_be in [
        "timeout 5 ls",
        "echo cargo build is refused",
        "case \"$1\" in list) ls;; esac",
        "CARGO_TARGET_DIR=$(mktemp -d) ls",
        "TARGET=`pwd`/target ls",
    ] {
        assert!(!refused(let_be), "{let_be:?}");
    }
}

// Text in quotes begins no command, so a search for a refused command's words is run. Fails where the separators are
// counted within quotes, as the earlier expression of the Codex hook did, which refused `rg -n 'a|cargo build|b' file`.
#[test]
fn words_in_quotes_begin_no_command() {
    for let_be in [
        "rg -n 'page-builds|Name the results|cargo build|runner' ci.yml | head -30",
        "echo \"a; git push b\"",
        "grep \"x\\\"; cargo build\" file",
        "echo $'it\\'s; cargo build'",
        "ls # ; cargo build",
        "grep x <<< 'a; cargo build'",
    ] {
        assert!(!refused(let_be), "{let_be:?}");
    }
    assert!(refused("echo 'a'; cargo build"));
}

// The body of a heredoc is data: a commit's message that names a refused command is committed, and only a substitution
// in the body of a heredoc whose delimiter is not quoted runs. A command after the heredoc is one, and a shell given a
// heredoc runs it. Fails where every line of a body is taken for a command (POSIX, "Here-Document").
#[test]
fn the_body_of_a_heredoc_begins_no_command_but_in_a_substitution_that_runs() {
    for let_be in [
        "git commit -F - <<'EOF'\nExplain why `git push` is refused\nEOF",
        "git commit -m \"$(cat <<'EOF'\nwhy (git push) is refused\n`cargo build`\nit's $(git push)\nEOF\n)\"",
        "cat > notes <<EOF\ncargo build\nit's (git push)\nEOF\nls",
        "cat <<-END\n\tgit push\n\tEND",
        "cat <<A <<\\B\ngit push\nA\ncargo build\nB",
        "git commit -F - <<'EOF'\nThe source of `git push` refusals in bash\nEOF",
    ] {
        assert!(!refused(let_be), "{let_be:?}");
    }
    for runs in [
        "cat <<EOF\n$(git push)\nEOF",
        "cat <<EOF\nsays `cargo build`\nEOF",
        "cat <<'EOF'\ntext\nEOF\ngit push",
        "cat <<EOF && git push\nx\nEOF",
        "bash <<'EOF'\ncargo build\nEOF",
        "cat <<'EOF' | sh\ngit push\nEOF",
    ] {
        assert!(refused(runs), "{runs:?}");
    }
}

// The text a tool that edits files is given is no command line, though it stands where a command does. Fails where a
// patch with a refused command in a line it does not change is refused to a line that writes.
#[test]
fn the_patch_of_an_edit_is_judged_as_no_command() {
    let patch = json!({ "tool_name": "apply_patch", "tool_input": {
        "command": "*** Begin Patch\n*** Update File: docs/x.md\n@@\n cargo build\n-old\n+new\n*** End Patch" } });
    assert_eq!(judge(&rules(false), &patch), None);
    assert_eq!(
        judge(&rules(true), &patch).as_deref(),
        Some("refused `apply_patch`: edits")
    );
}

// A line whose quoting cannot be read for certain is judged on every separator, so that nothing is hidden by it. Fails
// where an open quote lets the rest of the line through.
#[test]
fn a_line_whose_quoting_cannot_be_read_counts_every_separator() {
    for hidden in [
        "echo 'open; cargo build",
        "cat <<EOF\ncargo build",
        "echo $(case x in x) ls;; esac; cargo build)",
    ] {
        assert!(refused(hidden), "{hidden:?}");
    }
    assert!(!refused("echo 'open and nothing refused"));
}

// The refusal names the command or tool refused and the reason of its kind, and a tool refused whole is refused by its
// name; a use of another tool, or of no command, is let be. Fails where a refusal does not say what was refused.
#[test]
fn a_refusal_names_the_command_and_its_reason() {
    assert_eq!(
        why(false, "ls; git push origin").as_deref(),
        Some("refused `git push`: pushes")
    );
    assert_eq!(
        why(false, "cargo build").as_deref(),
        Some("refused `cargo build`: heavy")
    );
    let patch = json!({ "tool_name": "apply_patch", "tool_input": {} });
    assert_eq!(
        judge(&rules(true), &patch).as_deref(),
        Some("refused `apply_patch`: edits")
    );
    assert_eq!(judge(&rules(false), &patch), None);
    assert_eq!(
        judge(
            &rules(true),
            &json!({ "tool_name": "Read", "tool_input": { "path": "x" } })
        ),
        None
    );
}

// Where the program the hook runs cannot be run, the hook denies, saying the words it was given for that: nothing it
// could not check runs. Fails where a failed program lets the use through.
#[test]
fn a_hook_whose_program_cannot_be_run_denies() {
    let guard = Guard {
        program: "/nonexistent/wf-agents".to_string(),
        rules: rules(false),
        edits: "edits".to_string(),
        unchecked: "not checked, it's refused".to_string(),
    };
    let mut child = Command::new("sh")
        .args(["-c", &command(&guard, &guard.rules(&[]))])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("sh runs");
    let input = json!({ "tool_name": "Bash", "tool_input": { "command": "ls" } }).to_string();
    child
        .stdin
        .take()
        .expect("its input")
        .write_all(input.as_bytes())
        .expect("written");
    let out = child.wait_with_output().expect("it ends");
    assert!(out.status.success(), "{:?}", out.status);
    let printed: Value = serde_json::from_slice(&out.stdout).expect("it prints a denial");
    assert_eq!(
        printed,
        serde_json::from_str::<Value>(&denial(&guard.unchecked)).expect("JSON")
    );
    assert_eq!(printed["hookSpecificOutput"]["permissionDecision"], "deny");
}

// A `#` begins a comment only where it begins a word, and a space a backslash escapes is part of the word before it, so
// the `#` after it begins none, and the command after the `;` runs (POSIX, "Token Recognition" and "Escape Character";
// bash 3.2 prints both of `echo a\ #; echo ran`). Fails where what follows is left unjudged as a comment.
#[test]
fn a_hash_after_an_escaped_blank_begins_no_comment() {
    for runs in [r"echo a\ #; cargo build", r"ls my\ #1; git push"] {
        assert!(refused(runs), "{runs:?}");
    }
}

// A shell is given a heredoc by the command that holds it, which may go on over more than one line: by a backslash at a
// line's end, which the shell takes out before it reads the command (POSIX, "Escape Character"), or by a `|` there
// (POSIX, "Pipelines"). The shell runs the body in both. Fails where only the line that holds `<<` is looked at.
#[test]
fn a_heredoc_of_a_shell_named_on_another_line_of_its_command_is_judged() {
    for runs in [
        "bash -s -- \\\n  <<'EOF'\ncargo build\nEOF",
        "cat <<'EOF' |\ncargo build\nEOF\nbash",
    ] {
        assert!(refused(runs), "{runs:?}");
    }
}

// A backslash and the newline after it are taken out before the line is read into words (POSIX, "Escape Character"), so
// a `#` at the start of the next line, after a blank, begins a comment, whose quotes open nothing (POSIX, "Token
// Recognition"). Read as quotes, the apostrophes of two such comments hide the commands between them.
#[test]
fn a_comment_that_begins_a_continued_line_opens_no_quote() {
    for runs in [
        "ls \\\n# don't\ncargo build\n# won't",
        "ls \\\n\\\n# don't\ncargo build\n# won't",
        // The backslash that ends a comment continues nothing.
        "ls # a\\\n# don't\ncargo build\n# won't",
        // Continued within a word, the `#` is part of it.
        "echo a\\\n#; cargo build",
    ] {
        assert!(refused(runs), "{runs:?}");
    }
}

// `eval`, `source` and `.` run what they are given, a heredoc's body too (POSIX, "eval" and "dot"; Bash's `source`).
// A `.` that is an argument runs nothing.
#[test]
fn a_heredoc_given_to_eval_or_source_is_judged() {
    for runs in [
        "eval \"$(cat <<'EOF'\ncargo build\nEOF\n)\"",
        "source /dev/stdin <<'EOF'\ncargo build\nEOF",
        ". /dev/stdin <<'EOF'\ncargo build\nEOF",
        "cat <<'EOF' | command . /dev/stdin\ncargo build\nEOF",
    ] {
        assert!(refused(runs), "{runs:?}");
    }
    let be = "git add . && git commit -F - <<'EOF'\ncargo build\nEOF";
    assert!(!refused(be), "{be:?}");
}
