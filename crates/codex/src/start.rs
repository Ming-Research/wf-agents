//! Each start of `codex`: its arguments, the files they name, the hooks it is given, and the message on its standard
//! input. Each is a function of what it is given, with no I/O: the carrier writes the files before the program starts.
//!
//! As runs of version 0.172.0 show (#530, t1 to t8): `codex exec` reads its message from the standard input as plain
//! text (`-`); `--json` prints a line of JSON for each thing that happens ([`crate::read`]); a value given by `-c` is
//! read as TOML; hooks given so run where `--dangerously-bypass-hook-trust` is given; `exec resume` and `exec fork`
//! take no `-s`, so the sandbox is given by `-c` to every start alike.

use std::path::{Path, PathBuf};

use program::refuse::{self, Guard, Rules};
use program::{Begin, CheckStart, Hooks, Permissions, RoundStart, Start};
use serde_json::{Value, json};

use crate::{account, strict};

/// The name of the file of a start's own that holds the form of return made strict, as `--output-schema` takes it.
pub const FORM: &str = "form.json";

/// The name of the file of a start's own that holds the line's system prompt.
pub const SYSTEM: &str = "system.md";

/// How long a hook may run, in seconds.
const HOOK_SECONDS: u32 = 30;

/// The most characters of what a hook prints that the program adds to the session, such as the owner's words.
pub const CONTEXT_CAP: u32 = 1_000_000;

/// The arguments every start of the program is given, after `exec` and the start's own command: its stream as JSON,
/// none of its directory's settings file or rules, no guide of the worktree's read by itself, nothing the program adds to
/// a session by itself, nothing of the program's own variables, its API key among them, in what its model runs, and the
/// sandbox of the line. What it would add (research/program-additions.md): its list of the skills it finds
/// (`skills.include_instructions`), the skills it ships with (`skills.bundled.enabled`), the installed plugins with
/// their skills and hooks (`features.plugins`), and the account's connectors (`features.apps`).
pub fn every(permissions: &Permissions) -> Vec<String> {
    let mut args = fixed();
    args.extend(sandbox(permissions));
    args
}

/// The arguments of [`every`] but the sandbox.
fn fixed() -> Vec<String> {
    let exclude = account::OWN.map(|own| toml_string(&format!("{own}*"))).join(",");
    let mut args = [
        "--json",
        "--ignore-user-config",
        "--ignore-rules",
        "--skip-git-repo-check",
        "-c",
        "project_doc_max_bytes=0",
    ]
    .map(str::to_string)
    .to_vec();
    args.extend([
        "-c".to_string(),
        format!("shell_environment_policy.exclude=[{exclude}]"),
    ]);
    args.extend(
        [
            "skills.include_instructions=false",
            "skills.bundled.enabled=false",
            "features.plugins=false",
            "features.apps=false",
        ]
        .into_iter()
        .flat_map(|setting| ["-c".to_string(), setting.to_string()]),
    );
    args
}

/// The arguments that give the program the service's address where the variables a start is given, `env`, name one
/// ([`crate::ADDRESS`]): its setting `openai_base_url`, before the command, where `exec` and `app-server` both take it.
pub fn address_arguments(env: &[(String, String)]) -> Vec<String> {
    (env.iter().find(|(name, _)| name == crate::ADDRESS))
        .map(|(_, address)| vec!["-c".to_string(), format!("openai_base_url={}", toml_string(address))])
        // default: a start given no address has no argument of it, and the program calls its own service.
        .unwrap_or_default()
}

/// The sandbox of a line: none for a line that writes, whose commits write the main repository's `.git`, which no
/// sandbox of the program's lets it reach but the whole disk (#530, t4); for a line that only reads, the program's
/// sandbox read only but for the temporary directory the engine hands it.
pub fn sandbox(permissions: &Permissions) -> Vec<String> {
    if !permissions.reads_only {
        return vec!["-c".to_string(), "sandbox_mode=\"danger-full-access\"".to_string()];
    }
    let temp = toml_string(&permissions.temp_dir);
    [
        "default_permissions=\"reads\"".to_string(),
        "permissions.reads.extends=\":read-only\"".to_string(),
        format!("permissions.reads.filesystem={{{temp}=\"write\"}}"),
    ]
    .into_iter()
    .flat_map(|value| ["-c".to_string(), value])
    .collect()
}

/// A text as TOML writes it in a basic string: in double quotes, a quote, a backslash and every control character
/// escaped.
pub fn toml_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            c if (c as u32) < 0x20 || c as u32 == 0x7f => out.push_str(&format!("\\u{:04X}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A path as a shell reads it back as it is: in single quotes.
fn quote(path: &Path) -> String {
    format!("'{}'", path.display().to_string().replace('\'', "'\\''"))
}

/// A text as a shell's single quotes hold it.
fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

/// The file of a start's own of this name.
fn own(round: &RoundStart, name: &str) -> PathBuf {
    round.dir.join(name)
}

/// The hook's command after each call to the model: it appends what it was given, the call's usage among it, to the
/// file of the calls as one line ([`Hooks::calls`]), the line and its end in one write, so that the hooks of calls
/// that end together, a subagent's beside the session's, each append a whole line.
pub fn calls_command(hooks: &Hooks) -> String {
    format!(
        "line=$(tr -d '\\n'); printf '%s\\n' \"$line\" >> {}",
        quote(hooks.calls)
    )
}

/// On compaction alone, count it and print only the tools' reminder, if any.
pub fn compacted_command(hooks: &Hooks) -> String {
    format!(
        "input=$(cat); case \"$input\" in *'\"source\":\"compact\"'* | *'\"source\": \"compact\"'*) \
         printf x >> {marks}{hint} ;; esac",
        marks = quote(hooks.marks),
        hint = hooks.reminder(),
    )
}

/// The hook's command after each use of a tool: what the owner said to the round, where it waits, is moved aside as
/// the first `<given>.<n>.json` there is none of, and printed, which the program adds to the session.
pub fn words_command(hooks: &Hooks) -> String {
    let (waiting, given) = (quote(hooks.waiting), quote(hooks.given));
    format!(
        "cat > /dev/null; if [ -e {waiting} ]; then n=1; while [ -e {given}.$n.json ]; do n=$((n+1)); done; \
         {{ mv {waiting} {given}.$n.json 2>/dev/null && cat {given}.$n.json; }} || :; fi"
    )
}

/// What the hook after a use of a tool prints to give the session these words: what the program adds to the session.
pub fn words_given(context: &str) -> String {
    json!({ "hookSpecificOutput": { "hookEventName": "PostToolUse", "additionalContext": context } }).to_string()
}

/// The words what a hook printed gives, where it gives any.
pub fn words_of(given: &str) -> Option<String> {
    // default: a hook that printed nothing or no JSON gives no words (`None`), which the doc says for a hook that gives
    // none.
    let value: Value = serde_json::from_str(given).ok()?;
    value["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .map(str::to_string)
}

/// The tools that edit files, which a line that only reads is refused, as the hook before a use of a tool names them.
pub const EDIT_TOOLS: [&str; 3] = ["apply_patch", "Edit", "Write"];

/// What the hook before a use of a tool refuses a round of these permissions: what the line is refused, and, of a line
/// that only reads, the tools that edit files.
pub fn refusals(permissions: &Permissions, guard: &Guard) -> Rules {
    let tools: &[&str] = if permissions.reads_only { &EDIT_TOOLS } else { &[] };
    guard.rules(tools)
}

/// The hook's command before each use of a tool: it refuses what the round is refused ([`program::refuse`]), and lets
/// the rest be.
pub fn refusing_command(permissions: &Permissions, guard: &Guard) -> String {
    refuse::command(guard, &refusals(permissions, guard))
}

/// The hook's command before each use of a tool that refuses every one, as a keep-warm ping and a fork are refused
/// every tool: the return is no tool of the program's, and comes whole.
pub fn refusing_all() -> String {
    let why = quoted(&refuse::denial(
        "A keep-warm ping or a fork of the session uses no tool.",
    ));
    format!("cat > /dev/null; printf '%s\\n' {why}")
}

/// A hook as `-c hooks.<event>=` takes it: the command, a matcher where it is given one, how long it may run, and, of
/// a hook whose output the session is given, how much of it. The hook after a call gives the session nothing, and the
/// program warns at every start that it ignores a limit given it (t9).
fn hook(event: &str, matcher: Option<&str>, command: &str) -> Vec<String> {
    let matcher = matcher
        .map(|m| format!("matcher={},", toml_string(m)))
        // default: a hook given no matcher is written with none, and the program runs it for every use.
        .unwrap_or_default();
    let cap = if event == "PostModelRequest" {
        String::new()
    } else {
        format!(",additionalContextLimit={CONTEXT_CAP}")
    };
    let handler = format!(
        "{{type=\"command\",command={},timeout={HOOK_SECONDS}{cap}}}",
        toml_string(command)
    );
    vec![
        "-c".to_string(),
        format!("hooks.{event}=[{{{matcher}hooks=[{handler}]}}]"),
    ]
}

/// The hooks of a start, the one before each use of a tool given as `before`.
fn hooks(round: &RoundStart, before: &str) -> Vec<String> {
    [
        hook("PostModelRequest", None, &calls_command(round.hooks)),
        hook("SessionStart", Some("compact"), &compacted_command(round.hooks)),
        hook("PostToolUse", None, &words_command(round.hooks)),
        hook("PreToolUse", None, before),
    ]
    .concat()
}

/// The arguments of a session's start, after those of every start: its model and effort, where its session is
/// compacted, its form of return, its hooks, the one before each use of a tool as `before`, and that they run.
fn session(round: &RoundStart, before: &str) -> Vec<String> {
    let mut args = vec!["-m".to_string(), round.model.to_string()];
    if let Some(effort) = round.effort {
        args.extend([
            "-c".to_string(),
            format!("model_reasoning_effort={}", toml_string(effort)),
        ]);
    }
    if let Some(limit) = round.compact_at {
        args.extend(["-c".to_string(), format!("model_auto_compact_token_limit={limit}")]);
    }
    args.extend(["--output-schema".to_string(), own(round, FORM).display().to_string()]);
    args.extend(hooks(round, before));
    args.push("--dangerously-bypass-hook-trust".to_string());
    args
}

/// The arguments of a round's start: a session begun is given the line's system prompt, after the program's own, and
/// is named by the program; one gone on in is named by the id its tries recorded, and is not given the system prompt
/// again, which the program would add to the session again at every round (#530, t3).
pub fn arguments(round: &RoundStart, before: &str) -> Vec<String> {
    let mut args = vec!["exec".to_string()];
    if round.begin == Begin::Resume {
        args.push("resume".to_string());
    }
    args.extend(every(round.permissions));
    args.extend(session(round, before));
    match round.begin {
        Begin::New => args.extend([
            "-c".to_string(),
            format!("developer_instructions={}", toml_string(round.system)),
        ]),
        // default: the program names its sessions (`Naming::Program`), and one is gone on in only under the id its stream
        // named, so `None` is only for a session begun.
        Begin::Resume => args.push(round.session.unwrap_or_default().to_string()),
    }
    args.push("-".to_string());
    args
}

/// The files a session's start names, written before it starts: the form of return made strict, or, where it cannot
/// be, as it is, which the service refuses in its own words, and the line's system prompt.
pub fn files(round: &RoundStart) -> Vec<(PathBuf, Vec<u8>)> {
    // default: a form that is no JSON, or cannot be made strict, is written as it is, which the service refuses in its
    // own words, as the doc says.
    let form = (serde_json::from_str::<Value>(round.form).ok())
        // default: as above, a form that cannot be made strict is written as it is.
        .and_then(|form| strict::to_strict(&form).ok())
        // default: as above, a form that cannot be made strict is written as it is.
        .map_or_else(
            || round.form.as_bytes().to_vec(),
            |strict| strict.to_string().into_bytes(),
        );
    vec![
        (own(round, FORM), form),
        (own(round, SYSTEM), round.system.as_bytes().to_vec()),
    ]
}

/// A round's start.
pub fn round(round: &RoundStart) -> Start {
    Start {
        args: arguments(round, &refusing_command(round.permissions, round.guard)),
        stdin: round.message.as_bytes().to_vec(),
        files: files(round),
        messages: 1,
    }
}

/// A keep-warm ping of the session: gone on in in place, every tool refused, its message the round's.
pub fn ping(round: &RoundStart) -> Start {
    let resumed = RoundStart {
        begin: Begin::Resume,
        ..round.clone()
    };
    Start {
        args: arguments(&resumed, &refusing_all()),
        stdin: round.message.as_bytes().to_vec(),
        files: files(round),
        messages: 1,
    }
}

/// A fork of the session at its end, which the program makes a session of its own and leaves the session as it was.
/// Every tool is refused. The program takes one message a start, so it gets the question alone.
pub fn fork(round: &RoundStart, question: &str) -> Start {
    let mut args = vec!["exec".to_string(), "fork".to_string()];
    args.extend(every(round.permissions));
    args.extend(session(round, &refusing_all()));
    // default: a fork is of a session that ran, under the id its stream named, so `None` is never given here.
    args.push(round.session.unwrap_or_default().to_string());
    args.push("-".to_string());
    Start {
        args,
        stdin: question.as_bytes().to_vec(),
        files: files(round),
        messages: 1,
    }
}

/// The short request that checks the outside: one answer, kept in no session, in the program's sandbox read only, on
/// the model given.
pub fn check(check: &CheckStart) -> Start {
    let mut args = vec!["exec".to_string()];
    args.extend(fixed());
    args.extend(["-c".to_string(), "sandbox_mode=\"read-only\"".to_string()]);
    args.extend([
        "--ephemeral".to_string(),
        "-m".to_string(),
        check.model.to_string(),
        "-".to_string(),
    ]);
    Start {
        args,
        stdin: check.message.as_bytes().to_vec(),
        files: Vec::new(),
        messages: 1,
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    /// The files a round's hooks read and write, by the names the fixture lists give them.
    fn hooks() -> (PathBuf, PathBuf, PathBuf, PathBuf) {
        let [marks, waiting, given, calls] = ["<MARKS>", "<WAITING>", "<GIVEN>", "<CALLS>"].map(PathBuf::from);
        (marks, waiting, given, calls)
    }

    /// The permissions of a line, as the fixture lists give them.
    fn permissions(reads_only: bool) -> Permissions {
        Permissions::of(
            reads_only,
            &[],
            Path::new("<WORKTREE>"),
            Path::new("<TEMP>"),
            &["git push".to_string(), "cargo build".to_string()],
        )
    }

    /// What the engine's hook is made of, short, as the fixture lists give it.
    fn guard() -> Guard {
        let kind = |why: &str, refused: &[&str]| program::refuse::Kind {
            why: why.to_string(),
            refused: refused.iter().map(|c| c.to_string()).collect(),
        };
        Guard {
            program: "<ENGINE>".to_string(),
            rules: Rules {
                said: "refused `{command}`: {why}".to_string(),
                commands: vec![kind("pushes", &["git push"]), kind("heavy", &["cargo build"])],
                tools: Default::default(),
            },
            edits: "edits".to_string(),
            unchecked: "not checked".to_string(),
        }
    }

    const FORK_QUESTION: &str = "Which words can be read two ways?\n\nWrite your answer in `outputs.notes`.";

    /// What each fixture list is of: its name, and the start it is.
    fn starts() -> Vec<(&'static str, Start)> {
        let (marks, waiting, given, calls) = hooks();
        let files = Hooks {
            marks: &marks,
            after_compaction: "",
            waiting: &waiting,
            given: &given,
            calls: &calls,
        };
        let (writes, reads) = (permissions(false), permissions(true));
        let guard = guard();
        let start = |permissions, begin, session| RoundStart {
            model: "gpt-6.2-sol",
            effort: Some("high"),
            system: "<SYSTEM>",
            form: r#"{"type":"object","properties":{"said":{"type":"string"}},"required":["said"],"additionalProperties":false}"#,
            permissions,
            guard: &guard,
            hooks: &files,
            dir: Path::new("<DIR>"),
            compact_at: Some(230_000),
            session,
            begin,
            message: "<MESSAGE>",
        };
        let new = start(&writes, Begin::New, None);
        let resume = start(&writes, Begin::Resume, Some("<SESSION>"));
        assert_eq!(program::Program::deferred_compaction(&crate::Codex), None);
        for mut native in [
            start(&writes, Begin::New, None),
            start(&writes, Begin::Resume, Some("<SESSION>")),
        ] {
            native.compact_at = None;
            assert!(
                !arguments(&native, "before")
                    .iter()
                    .any(|arg| arg.starts_with("model_auto_compact_token_limit="))
            );
        }
        let reading = start(&reads, Begin::New, None);
        vec![
            ("new", round(&new)),
            ("resume", round(&resume)),
            ("reads", round(&reading)),
            ("ping", ping(&resume)),
            (
                "fork",
                program::Program::fork(&crate::Codex, &resume, None, Some("<FIRST>"), FORK_QUESTION),
            ),
            (
                "check",
                check(&CheckStart {
                    model: "gpt-6.2-sol",
                    message: "<MESSAGE>",
                }),
            ),
        ]
    }

    // The program's setting is given where the start's variables name an address, as a TOML string that reads back as it,
    // and no argument where they name none. Fails where a quote in the address ends the string, or an address is given
    // with none named. Microseconds.
    #[test]
    fn the_address_is_given_as_the_programs_setting_only_where_the_start_is_given_one() {
        let env = |name: &str, value: &str| vec![("PATH".into(), "/bin".into()), (name.to_string(), value.to_string())];
        assert_eq!(address_arguments(&env("OTHER", "x")), Vec::<String>::new());
        let address = "http://127.0.0.1:1/\"v1\"";
        let given = address_arguments(&env("OPENAI_BASE_URL", address));
        assert_eq!(given[0], "-c");
        let read: toml::Table = toml::from_str(&given[1]).expect("TOML reads it");
        assert_eq!(read["openai_base_url"].as_str(), Some(address));
    }

    // Each start uses its fixture list, based on t9 with a count alone for a compaction with no reminder.
    // Each gives the program one message. A fork sends just its prepared question, including the answer location.
    // Fails where a start changes the arguments the program was seen to take, or a fork sends the opening as well.
    #[test]
    fn each_starts_arguments_are_those_of_its_fixture_list() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/args");
        for (name, start) in starts() {
            let text = std::fs::read_to_string(dir.join(format!("{name}.json"))).expect("the fixture list is there");
            let fixture: Vec<String> = serde_json::from_str(&text).expect("a list of arguments");
            assert_eq!(start.args, fixture, "{name}");
            assert_eq!(start.messages, 1, "{name}");
            if name == "fork" {
                assert_eq!(String::from_utf8(start.stdin).expect("UTF-8 input"), FORK_QUESTION);
            }
        }
    }

    // A session begun is given the line's system prompt and one gone on in is not, which would add it to the session
    // again at every round; every start excludes from what its model runs exactly the program's own variables, its API
    // key among them; and a session's start names its form made strict and its system prompt in files of its own.
    // Fails where a resume is given the system prompt, or the key reaches the model's commands.
    #[test]
    fn a_session_begun_is_given_the_system_prompt_and_every_start_keeps_the_programs_variables_from_its_commands() {
        let starts = starts();
        let of = |name: &str| &starts.iter().find(|(n, _)| *n == name).expect("a start").1;
        let given = |start: &Start| start.args.iter().any(|a| a.starts_with("developer_instructions="));
        assert!(given(of("new")) && given(of("reads")));
        assert!(!given(of("resume")) && !given(of("ping")) && !given(of("fork")));
        for (name, start) in &starts {
            let excluded: Vec<&String> = (start.args.iter())
                .filter(|a| a.starts_with("shell_environment_policy.exclude="))
                .collect();
            assert_eq!(
                excluded,
                ["shell_environment_policy.exclude=[\"CODEX_*\",\"OPENAI_*\"]"],
                "{name}"
            );
            assert!(account::TOKEN.starts_with("CODEX_"));
            for flag in ["--ignore-user-config", "--ignore-rules"] {
                assert!(start.args.iter().any(|a| a == flag), "{name}: {flag}");
            }
        }
        let files: Vec<&PathBuf> = of("new").files.iter().map(|(path, _)| path).collect();
        assert_eq!(
            files,
            [&PathBuf::from("<DIR>/form.json"), &PathBuf::from("<DIR>/system.md")]
        );
        let form: Value = serde_json::from_slice(&of("new").files[0].1).expect("the form is JSON");
        assert_eq!(form["additionalProperties"], json!(false));
        assert_eq!(of("new").files[1].1, b"<SYSTEM>");
    }

    /// What a hook of a run of t9 was given, as the program wrote it but for its paths, which the trial replaced
    /// (`research/codex-trials/results/t9/hooks/`).
    fn given(run: &str, hook: &str) -> Vec<u8> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../research/codex-trials/results/t9/hooks")
            .join(run)
            .join(format!("{hook}.stdin"));
        std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    }

    /// What a hook's command prints, run by `sh` on this input.
    fn ran(command: &str, input: &[u8]) -> String {
        use std::io::Write;
        use std::process::{Command, Stdio};
        let mut child = (Command::new("sh").arg("-c").arg(command))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("sh runs");
        (child.stdin.take().expect("its input"))
            .write_all(input)
            .expect("the input is written");
        let out = child.wait_with_output().expect("it ends");
        assert!(out.status.success(), "{command}: {:?}", out.status);
        String::from_utf8(out.stdout).expect("it prints text")
    }

    // The hook before a use of a tool, judging what the program gave it in t9, refuses a heavy command to every line,
    // and a commit and an edit of a file to a line that only reads; it lets be a command neither line is refused. Fails
    // where the tool's name or the command is not read as the program writes them.
    #[test]
    fn the_hook_before_a_tool_refuses_what_the_line_is_refused_as_the_program_gives_it() {
        let inputs = [
            ("r1", "PreToolUse.3", "\"command\":\"cargo build\""),
            ("n1", "PreToolUse.3", "\"command\":\"git commit --allow-empty"),
            ("r1", "PreToolUse.1", "\"tool_name\":\"apply_patch\""),
            ("n1", "PreToolUse.1", "\"command\":\"env | grep"),
        ]
        .map(|(run, hook, holds)| {
            let input = given(run, hook);
            assert!(String::from_utf8_lossy(&input).contains(holds), "{run} {hook}");
            serde_json::from_slice::<Value>(&input).expect("the input is JSON")
        });
        let [heavy, commit, edit, other] = &inputs;
        let mut guard = guard();
        let (writes, reads) = (permissions(false), permissions(true));
        let writes = refusals(&writes, &guard);
        guard.rules.commands.push(program::refuse::Kind {
            why: "reads".to_string(),
            refused: vec!["git commit".to_string()],
        });
        let reads = refusals(&reads, &guard);
        let denies = |rules: &Rules, input: &Value| refuse::judge(rules, input).is_some();
        assert!(denies(&writes, heavy) && denies(&reads, heavy));
        assert!(!denies(&writes, commit) && denies(&reads, commit));
        assert!(!denies(&writes, edit) && denies(&reads, edit));
        assert!(!denies(&writes, other) && !denies(&reads, other));
    }

    // Run the hook with t9's inputs. A startup or resume must not count. On compaction the reminder, including
    // quotes and shell punctuation, must reach the program literally with nothing else.
    #[test]
    fn the_hook_marks_only_compactions_and_prints_only_the_tools_reminder() {
        let dir = tempfile::tempdir().expect("a directory");
        let [marks, waiting, given_, calls] =
            ["marks", "waiting.json", "given", "calls.jsonl"].map(|n| dir.path().join(n));
        let files = Hooks {
            marks: &marks,
            after_compaction: "If a detail's missing, use `query`. 100% $name \"quoted\"",
            waiting: &waiting,
            given: &given_,
            calls: &calls,
        };
        let command = compacted_command(&files);
        for (run, source) in [("n1", "startup"), ("r1", "resume")] {
            let input = given(run, "SessionStart-all.1");
            assert!(String::from_utf8_lossy(&input).contains(&format!("\"source\":\"{source}\"")));
            assert_eq!(ran(&command, &input), "", "{source}");
            assert!(!marks.exists(), "{source}");
        }
        let input = given("a_with", "SessionStart.1");
        assert!(String::from_utf8_lossy(&input).contains("\"source\":\"compact\""));
        assert_eq!(ran(&command, &input), files.after_compaction);
        let silent = Hooks {
            after_compaction: "",
            ..files
        };
        assert_eq!(ran(&compacted_command(&silent), &input), "");
        assert_eq!(std::fs::read(&marks).expect("marked"), b"xx");
    }

    // A text a `-c` value gives is a TOML string that reads back as the text, whatever it holds.
    #[test]
    fn a_text_is_given_as_a_toml_string_that_reads_back_as_it() {
        let text = "a \"quote\", a \\ backslash,\nlines,\ta tab, a bell \u{7} and a delete \u{7f}: 中文";
        let written = toml_string(text);
        assert!(!written.contains('\n'), "{written}");
        let read: toml::Table = toml::from_str(&format!("v = {written}")).expect("TOML reads it");
        assert_eq!(read["v"].as_str(), Some(text));
    }

    // Each hook a start of a line that only reads is given reads, as the program reads a `-c` value as TOML, as the
    // command the start made. Fails where a command's quotes or
    // backslashes, as the hook before a tool writes them in its rules, are not written so that TOML reads them
    // back. Microseconds.
    #[test]
    fn each_hook_reads_as_toml_back_to_its_command() {
        let (marks, waiting, given, calls) = hooks();
        let files = Hooks {
            marks: &marks,
            after_compaction: "A tool's `name` with \"quotes\".",
            waiting: &waiting,
            given: &given,
            calls: &calls,
        };
        let reads = permissions(true);
        let guard = guard();
        let start = RoundStart {
            model: "gpt-6.2-sol",
            effort: None,
            system: "<SYSTEM>",
            form: "{}",
            permissions: &reads,
            guard: &guard,
            hooks: &files,
            dir: Path::new("<DIR>"),
            compact_at: Some(230_000),
            session: None,
            begin: Begin::New,
            message: "<MESSAGE>",
        };
        let commands = [
            ("PostModelRequest", calls_command(&files)),
            ("SessionStart", compacted_command(&files)),
            ("PostToolUse", words_command(&files)),
            ("PreToolUse", refusing_command(&reads, &guard)),
        ];
        let args = round(&start).args;
        for (event, command) in commands {
            let value = (args.iter())
                .find_map(|arg| arg.strip_prefix(&format!("hooks.{event}=")))
                .unwrap_or_else(|| panic!("the start is given its {event} hook"));
            let read: toml::Table = toml::from_str(&format!("v = {value}")).expect("TOML reads it");
            let handler = &read["v"][0]["hooks"][0];
            assert_eq!(handler["command"].as_str(), Some(command.as_str()), "{event}");
        }
    }
}
