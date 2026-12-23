//! Each start of `claude`: its arguments, the variables it is given of its own, the hooks it is given, and the message
//! on its standard input. Each is a function of what it is given, with no I/O.
//!
//! As runs of version 2.1.323 show: `-p --input-format stream-json` reads the message from the standard input as one
//! user message of the stream-json format, a line of JSON ([`stdin`]); `--output-format stream-json --verbose` prints
//! a line of JSON for each thing that happens ([`crate::read`]).

use std::path::Path;

use program::refuse::{self, Guard};
use program::{Begin, CheckStart, Hooks, RoundStart, Start};
use serde_json::{Value, json};

use crate::account;
use crate::permissions::Permissions;
use crate::read::STRUCTURED_OUTPUT;

/// The variable that has the command line strip every credential from the environment of the commands, hooks and
/// servers it starts, keeping it for its own calls.
pub const SCRUB: &str = "CLAUDE_CODE_SUBPROCESS_ENV_SCRUB";

/// What a refusal of a permission mode says to write instead: the program starts in default permission mode under
/// [`SCRUB`], so what an agent may do is given as rules.
pub const PERMISSION_ADVICE: &str = "what agents may do is said in allowed.toml beside the flows";

/// The variables every start of the command line is given of its own: a round waits for whatever it starts, since a
/// subagent left in the background has the command line ask for the return before it is back; the service checks each
/// tool's input as JSON before it streams it, since inputs it did not check came cut off; the command line asks the
/// model again three times, not five, for a return that does not fit its form, each try writing the whole return again;
/// no command an agent runs is given the token of the account the round runs under ([`SCRUB`]); the program adds
/// to no session the git status at its start or its own words on commits and pull requests, among them a line that asks
/// the agent to end each commit with the program's attribution (principle agents-get-only-what-the-flow-gives;
/// research/program-additions.md); and the program never goes on with another model than the round's: by default it
/// runs a request that the service's safety check flagged again on an older model, and stays on it, and it picks another
/// model where the account is refused the round's. Under these variables the request ends as an error, which pauses the
/// work with why (principle nothing-passes-for-normal).
pub const ENVIRONMENT: [(&str, &str); 7] = [
    ("CLAUDE_CODE_DISABLE_BACKGROUND_TASKS", "1"),
    ("CLAUDE_CODE_ENABLE_FINE_GRAINED_TOOL_STREAMING", "0"),
    ("MAX_STRUCTURED_OUTPUT_RETRIES", "3"),
    (SCRUB, "1"),
    ("CLAUDE_CODE_DISABLE_GIT_INSTRUCTIONS", "1"),
    ("CLAUDE_CODE_DISABLE_REFUSAL_FALLBACK", "1"),
    ("CLAUDE_CODE_DISABLE_MODEL_ACCESS_FALLBACK", "1"),
];

/// The prefixes of the variables the program reads itself, such as the account's token and the program's directory of
/// settings, its endpoint and its model: prefixes, not names, since the program's variables are never all listed.
pub const PROGRAM: [&str; 2] = ["CLAUDE_", "ANTHROPIC_"];

/// The settings files the program reads, as `--setting-sources`: the user's alone, since a settings file the worktree
/// holds is one an agent may write.
pub const SETTING_SOURCES: &str = "user";

/// The arguments of the program that isolate it from what the owner's own tools and settings give, the same for every
/// round: it reads only the settings files of [`SETTING_SOURCES`], and no MCP server's and no slash command's but
/// those the engine gives. They are not what an agent may do, which is the flow's ([`Permissions`]).
pub fn fixed_arguments() -> Vec<String> {
    [
        "--setting-sources",
        SETTING_SOURCES,
        "--strict-mcp-config",
        "--disable-slash-commands",
    ]
    .iter()
    .map(|a| a.to_string())
    .collect()
}

/// The settings every command of the program's the engine runs is given, as `--settings`: that its cleanup keeps a
/// session for [`account::KEEP_DAYS`] days (`cleanupPeriodDays`, which any settings file and the command line's
/// `--settings` may set, as the program's documentation says), so that a session the engine goes on in, however long
/// its work waited, is never deleted from the program's directory, which is the engine's (decision
/// the-programs-directory-is-the-engines). Given with every command, it holds whatever the directory's own files say.
pub fn keeping() -> Value {
    json!({ "cleanupPeriodDays": account::KEEP_DAYS })
}

/// A path as a shell reads it back as it is: in single quotes.
fn quote(path: &Path) -> String {
    format!("'{}'", path.display().to_string().replace('\'', "'\\''"))
}

/// The SessionStart hook matches only compaction. It counts it and prints only the tools' reminder, if any.
pub fn compacted_command(hooks: &Hooks) -> String {
    format!(
        "printf x >> {marks}{hint}",
        marks = quote(hooks.marks),
        hint = hooks.reminder()
    )
}

/// The hook's shell command after each use of a tool: it moves the file the owner's words wait in aside, as the first
/// `<given>.<n>.json` there is none of, and prints it, which the program adds to the session. It reads what the program
/// says of the tool on its standard input, whole, so that the program never writes to a pipe nobody reads, and gives
/// nothing after the tool for the return: the round has made its return, and words given then would be taken as
/// delivered and never read.
pub fn words_command(hooks: &Hooks) -> String {
    let (waiting, given) = (quote(hooks.waiting), quote(hooks.given));
    format!(
        "input=$(cat); case \"$input\" in \
         *'\"tool_name\":\"{STRUCTURED_OUTPUT}\"'* | *'\"tool_name\": \"{STRUCTURED_OUTPUT}\"'*) ;; \
         *) if [ -e {waiting} ]; then n=1; while [ -e {given}.$n.json ]; do n=$((n+1)); done; \
         {{ mv {waiting} {given}.$n.json 2>/dev/null && cat {given}.$n.json; }} || :; fi ;; esac"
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

/// The settings the engine gives the program, as JSON. Its hooks mark a compaction and give the owner's words
/// after each use of a tool. And its own memory off
/// (`autoMemoryEnabled`, which its settings' schema says keeps it from reading or writing its auto-memory directory):
/// a session holds what the engine gives it and what its agent reads, and the program's own memory, which its own
/// system prompt would tell the agent to write, would hold what the engine never sees, against the rule the agents are
/// given that they keep nothing there. And what every command of the program's is given ([`keeping`]).
fn settings(hooks: &Hooks, guard: &Guard) -> String {
    let hook = |command: String| json!([{ "type": "command", "command": command }]);
    let hooks = json!({
        "SessionStart": [{ "matcher": "compact", "hooks": hook(compacted_command(hooks)) }],
        "PostToolUse": [{ "matcher": "*", "hooks": hook(words_command(hooks)) }],
        // Says which command is refused and why; the rules of `--disallowedTools` refuse it besides.
        "PreToolUse": [{ "matcher": "Bash", "hooks": hook(refuse::command(guard, &guard.rules(&[]))) }],
    });
    let mut settings = keeping();
    settings["autoMemoryEnabled"] = json!(false);
    settings["hooks"] = hooks;
    settings.to_string()
}

/// The arguments of a round's command line, after the program: the engine's own, then the line's permissions, then
/// the session, with the context at which the program compacts it. The message goes in, and the stream comes out, as
/// stream-json; the stream carries each message in pieces as it is written, which rebuild an attempt at a return the
/// command line refused. The schema is the form of return of the round's flow, the same for every round of every cell
/// of it, and the system prompt is the same for every round of a line, so that they open every request of a session
/// alike and the prompt cache keeps them. The round runs on the model and at the effort it was given.
pub fn arguments(round: &RoundStart) -> Vec<String> {
    let mut args: Vec<String> = [
        "-p",
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
        "--verbose",
        "--include-partial-messages",
        "--model",
        round.model,
    ]
    .iter()
    .map(|a| a.to_string())
    .collect();
    if let Some(effort) = round.effort {
        args.extend(["--effort".to_string(), effort.to_string()]);
    }
    args.extend(["--append-system-prompt".to_string(), round.system.to_string()]);
    args.extend(["--json-schema".to_string(), round.form.to_string()]);
    args.extend(["--settings".to_string(), settings(round.hooks, round.guard)]);
    args.extend(fixed_arguments());
    args.extend(Permissions::from(round.permissions).arguments());
    if let Some(limit) = round.compact_at {
        args.extend(["--autocompact".to_string(), limit.to_string()]);
    }
    let flag = match round.begin {
        Begin::New => "--session-id",
        Begin::Resume => "--resume",
    };
    // default: the program names no session for itself (`Naming::Engine`), so the engine always gives the id and `None`
    // is only for a program that names its own.
    args.extend([flag.to_string(), round.session.unwrap_or_default().to_string()]);
    args
}

/// The arguments of a fork of a session: those of the session's round, as [`arguments`] makes them with `--resume`, so
/// that the fork's first request begins as the session's did and is read from the prompt cache (the same system prompt,
/// form of return, tools, model and effort); but for its settings' hooks, which gain one that refuses every use of a
/// tool before it runs ([`refusal`]), and the session, forked after it rather than gone on with in place. The tools stay
/// in the request: one given none, its front changed, read nothing of the session from the cache. Where the session went
/// on past the round asked of, the fork begins at that round's last message, `begins`, and holds nothing of what came
/// after.
pub fn forked(args: Vec<String>, begins: Option<&str>) -> Vec<String> {
    let mut args = refusing(args);
    args.push("--fork-session".to_string());
    if let Some(begins) = begins {
        args.extend(["--resume-session-at".to_string(), begins.to_string()]);
    }
    args
}

pub fn isolated(round: &RoundStart, message: &str) -> Vec<String> {
    // Refuse tools also at the hook, before an unexpected tool could run.
    let permissions = program::Permissions::of(false, &[], round.dir, round.dir, &[]);
    let mut args = forked(
        arguments(&RoundStart {
            permissions: &permissions,
            ..round.clone()
        }),
        Some(message),
    );
    if let Some(sources) = args.iter().position(|arg| arg == "--setting-sources") {
        args[sources + 1].clear();
    }
    args.extend(
        [
            "--disallowedTools",
            "mcp__*",
            "--permission-mode",
            "dontAsk",
            "--no-session-persistence",
            "--replay-user-messages",
        ]
        .map(str::to_owned),
    );
    args
}

/// The arguments of a call that only reads its session, as a keep-warm ping makes: those of the session's round, but
/// for its settings' hooks, which gain one that refuses every use of a tool before it runs ([`refusal`]), so that
/// the call changes nothing in the worktree the work's other lines run in. The tools stay in the request, as for a
/// fork ([`forked`]); the session is gone on with in place.
pub fn refusing(mut args: Vec<String>) -> Vec<String> {
    let at = args.iter().position(|a| a == "--settings").map(|i| i + 1);
    if let Some(value) = at.and_then(|i| args.get_mut(i)) {
        // default: the settings string was made by `arguments` as JSON just before (both its callers pass `arguments`'
        // output straight in), so the parse cannot fail and the `{}` is never used.
        let mut settings: Value = serde_json::from_str(value).unwrap_or_else(|_| json!({}));
        let refuse = json!([{ "type": "command", "command": refusal() }]);
        settings["hooks"]["PreToolUse"] = json!([{ "matcher": "*", "hooks": refuse }]);
        *value = settings.to_string();
    }
    args
}

/// The hook's shell command that refuses the use of a tool, as the command line takes a hook's exit with 2, saying
/// nothing; but the program's own tool for the return, which it lets through, so that the answer comes in the return's
/// form. It reads what the program says of the tool on its standard input, whole, as the words' hook does.
pub fn refusal() -> String {
    format!(
        "input=$(cat); case \"$input\" in \
         *'\"tool_name\":\"{STRUCTURED_OUTPUT}\"'* | *'\"tool_name\": \"{STRUCTURED_OUTPUT}\"'*) exit 0 ;; \
         *) exit 2 ;; esac"
    )
}

/// What a round's command line is given on its standard input: the message as one user message of the stream-json
/// input format, a line of JSON.
pub fn stdin(message: &str) -> Vec<u8> {
    let content = json!([{ "type": "text", "text": message }]);
    let line = json!({ "type": "user", "message": { "role": "user", "content": content } });
    let mut bytes = line.to_string().into_bytes();
    bytes.push(b'\n');
    bytes
}

/// What a fork's command line is given on its standard input: a first message, whose answer is not read, then the
/// question, each as [`stdin`] says. The first is the same for every fork of a round, so that the session's history
/// and the first message are written to the prompt cache once, by the first fork, and the forks after it read them.
pub fn fork_stdin(first: &str, question: &str) -> Vec<u8> {
    let mut bytes = stdin(first);
    bytes.extend(stdin(question));
    bytes
}

/// The variables every start of the program is given of its own ([`ENVIRONMENT`]).
pub fn environment() -> Vec<(String, String)> {
    ENVIRONMENT
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .to_vec()
}

/// The arguments of the short request that checks the outside: one answer, kept in no session, on the model given,
/// read as a round's stream is, with only the user's settings read and the settings every command is given.
pub fn check(check: &CheckStart) -> Start {
    let settings = keeping().to_string();
    let args = [
        "-p",
        "--model",
        check.model,
        "--no-session-persistence",
        "--output-format",
        "stream-json",
        "--verbose",
        "--max-turns",
        "1",
        "--setting-sources",
        SETTING_SOURCES,
        "--settings",
        &settings,
        check.message,
    ];
    Start {
        args: args.iter().map(|a| a.to_string()).collect(),
        stdin: Vec::new(),
        files: Vec::new(),
        messages: 1,
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::*;

    /// The files a round's hooks read and write, as the carrier keeps them beside the round.
    struct Files {
        marks: PathBuf,
        waiting: PathBuf,
        given: PathBuf,
        calls: PathBuf,
    }

    impl Files {
        fn of(marks: &str) -> Files {
            Files {
                marks: PathBuf::from(marks),
                waiting: PathBuf::from("rounds/1/2-3.words.json"),
                given: PathBuf::from("rounds/1/2-3.given"),
                calls: PathBuf::from("rounds/1/2-3.calls"),
            }
        }

        fn hooks(&self) -> Hooks<'_> {
            Hooks {
                marks: &self.marks,
                after_compaction: "",
                waiting: &self.waiting,
                given: &self.given,
                calls: &self.calls,
            }
        }
    }

    /// What the engine's hook is made of, short.
    fn guard() -> Guard {
        Guard {
            program: "/engine/wf-agents".to_string(),
            rules: program::refuse::Rules {
                said: "refused `{command}`: {why}".to_string(),
                commands: vec![program::refuse::Kind {
                    why: "pushes".to_string(),
                    refused: vec!["git push".to_string()],
                }],
                tools: Default::default(),
            },
            edits: "edits".to_string(),
            unchecked: "not checked".to_string(),
        }
    }

    /// The arguments of a round on the model and at the effort given, with the system prompt `SYSTEM`, the form
    /// `SCHEMA` and the context at which the session is compacted 500,000 tokens.
    fn round(
        model: &str,
        effort: Option<&str>,
        permissions: &program::Permissions,
        hooks: &Hooks,
        session: &str,
        begin: Begin,
    ) -> Vec<String> {
        arguments(&RoundStart {
            model,
            effort,
            system: "SYSTEM",
            form: "SCHEMA",
            permissions,
            guard: &guard(),
            hooks,
            dir: Path::new("rounds/1"),
            compact_at: Some(500_000),
            session: Some(session),
            begin,
            message: "",
        })
    }

    // The program adds the git status at its start and a line asking for attribution in commits to every request of a
    // session unless this variable is set (research/program-additions.md). Fails where a start is not given it.
    #[test]
    fn every_start_keeps_the_programs_git_status_and_attribution_out_of_the_session() {
        let given = ("CLAUDE_CODE_DISABLE_GIT_INSTRUCTIONS".to_string(), "1".to_string());
        assert!(environment().contains(&given), "{:?}", environment());
    }

    // The program goes on with another model by itself, for a flagged request or a model the account is refused, unless
    // these variables are set. Fails where a start is not given one of them.
    #[test]
    fn every_start_keeps_the_program_on_the_rounds_model() {
        for name in [
            "CLAUDE_CODE_DISABLE_REFUSAL_FALLBACK",
            "CLAUDE_CODE_DISABLE_MODEL_ACCESS_FALLBACK",
        ] {
            let given = (name.to_string(), "1".to_string());
            assert!(environment().contains(&given), "{name}: {:?}", environment());
        }
    }

    #[test]
    fn the_message_goes_in_as_one_user_message_of_the_stream() {
        let bytes = stdin("# Plan\n\nSay \"hello\".");
        assert_eq!(bytes.iter().filter(|b| **b == b'\n').count(), 1, "one line");
        let line: Value = serde_json::from_slice(&bytes).expect("JSON");
        assert_eq!(line["type"], "user");
        assert_eq!(line["message"]["role"], "user");
        assert_eq!(
            line["message"]["content"],
            json!([{ "type": "text", "text": "# Plan\n\nSay \"hello\"." }])
        );
    }

    #[test]
    fn a_forks_input_is_its_first_message_and_then_its_question() {
        let bytes = fork_stdin("# A question follows", "Which words can be read two ways?");
        let lines: Vec<Value> = (bytes.split(|b| *b == b'\n'))
            .filter(|line| !line.is_empty())
            .map(|line| serde_json::from_slice(line).expect("JSON"))
            .collect();
        assert_eq!(lines.len(), 2, "two user messages");
        let said = |line: &Value| line["message"]["content"][0]["text"].as_str().map(str::to_string);
        assert_eq!(said(&lines[0]).as_deref(), Some("# A question follows"));
        assert_eq!(said(&lines[1]).as_deref(), Some("Which words can be read two ways?"));
        assert!(
            lines
                .iter()
                .all(|line| line["type"] == "user" && line["message"]["role"] == "user")
        );
    }

    #[test]
    fn the_command_line_begins_a_session_and_goes_on_in_it() {
        let session = "6a1f3c2e-8d4b-4e7a-9c5f-2b8e1d0a7f43";
        let permissions = program::Permissions::of(true, &[], Path::new("/x/W"), Path::new("/x/T"), &[]);
        let files = Files::of("rounds/1/2-3.compacted");
        let head = |begin| round("claude-haiku-5-5", None, &permissions, &files.hooks(), session, begin);
        let before = refuse::command(&guard(), &guard().rules(&[]));
        let hooks = json!({ "autoMemoryEnabled": false, "cleanupPeriodDays": 365_000, "hooks": {
            "PreToolUse": [{ "matcher": "Bash", "hooks": [{ "type": "command", "command": before }] }],
            "SessionStart": [{ "matcher": "compact", "hooks": [{ "type": "command",
                "command": "printf x >> 'rounds/1/2-3.compacted'" }] }],
            "PostToolUse": [{ "matcher": "*", "hooks": [{ "type": "command",
                "command": words_command(&files.hooks()) }] }],
        } });
        let hooks = hooks.to_string();
        let common = [
            "-p",
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
            "--verbose",
            "--include-partial-messages",
            "--model",
            "claude-haiku-5-5",
            "--append-system-prompt",
            "SYSTEM",
            "--json-schema",
            "SCHEMA",
            "--settings",
            &hooks,
        ];
        let mut new: Vec<String> = common.iter().map(|a| a.to_string()).collect();
        // The arguments that isolate the program, then the line's permissions, and the session's own arguments last: the
        // context the program compacts it at, which the installation gives, then its id.
        new.extend(
            [
                "--setting-sources",
                "user",
                "--strict-mcp-config",
                "--disable-slash-commands",
            ]
            .map(String::from),
        );
        new.extend(Permissions::from(&permissions).arguments());
        new.extend(["--autocompact".to_string(), "500000".to_string()]);
        let mut resumed = new.clone();
        new.extend(["--session-id".to_string(), session.to_string()]);
        resumed.extend(["--resume".to_string(), session.to_string()]);
        assert_eq!(head(Begin::New), new);
        assert_eq!(head(Begin::Resume), resumed);
        assert!(!new.iter().any(|a| a == "--fork-session"), "no session is forked");
    }

    #[test]
    fn a_round_runs_on_the_model_it_was_given_and_at_its_effort_where_it_has_one() {
        let session = "6a1f3c2e-8d4b-4e7a-9c5f-2b8e1d0a7f43";
        let files = Files::of("compacted");
        let permissions = program::Permissions::of(false, &[], Path::new("/x/W"), Path::new("/x/T"), &[]);
        let args = round(
            "claude-opus-5-5",
            Some("xhigh"),
            &permissions,
            &files.hooks(),
            session,
            Begin::New,
        );
        let at = args.iter().position(|a| a == "--model").expect("a model");
        assert_eq!(args[at..at + 4], ["--model", "claude-opus-5-5", "--effort", "xhigh"]);
    }

    /// How the refusing hook a fork is given ends where the command line asks it of a use of the tool of this name.
    fn refused(tool: &str) -> Option<i32> {
        use std::io::Write;
        let mut child = std::process::Command::new("sh")
            .args(["-c", &refusal()])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .expect("sh runs");
        let input = json!({ "tool_name": tool, "tool_input": { "text": "x".repeat(200_000) } }).to_string();
        let _ = child.stdin.take().expect("its input").write_all(input.as_bytes());
        child.wait().expect("it ends").code()
    }

    #[test]
    fn a_fork_is_given_every_argument_of_its_sessions_round_but_a_hook_that_refuses_each_tool_and_the_fork() {
        let files = Files::of("compacted");
        let permissions =
            program::Permissions::of(false, &[], Path::new("/x/W"), Path::new("/x/T"), &["cargo".to_string()]);
        let session = "00000000-0000-0000-0000-000000000000";
        let round = round(
            "claude-sonnet-5-5",
            Some("high"),
            &permissions,
            &files.hooks(),
            session,
            Begin::Resume,
        );
        // `forked` leaves the compaction point as the round's; the engine gives a fork its own in the `RoundStart`.
        let at = round
            .iter()
            .position(|a| a == "--autocompact")
            .expect("a compaction point");
        assert_eq!(round[at + 1], "500000");
        let fork = forked(round.clone(), None);
        assert_eq!(fork.len(), round.len() + 1);
        assert_eq!(fork.last().map(String::as_str), Some("--fork-session"));
        // Where the session went on past the round, the fork begins at the round's last message.
        let cut = forked(round.clone(), Some("m-9"));
        assert_eq!(cut[round.len()..], ["--fork-session", "--resume-session-at", "m-9"]);
        let at = round.iter().position(|a| a == "--settings").expect("its settings") + 1;
        for (i, (was, is)) in round.iter().zip(&fork).enumerate().filter(|(i, _)| *i != at) {
            assert_eq!(was, is, "argument {i}");
        }
        let was: Value = serde_json::from_str(&round[at]).expect("the round's settings");
        let is: Value = serde_json::from_str(&fork[at]).expect("the fork's settings");
        // The round's own hooks stay, the fork's files theirs; one that refuses each use of a tool is added.
        assert_eq!(is["hooks"]["SessionStart"], was["hooks"]["SessionStart"]);
        assert_eq!(is["hooks"]["PostToolUse"], was["hooks"]["PostToolUse"]);
        assert_eq!(is["autoMemoryEnabled"], false);
        assert_eq!(is["hooks"]["PreToolUse"][0]["matcher"], "*");
        assert_eq!(is["hooks"]["PreToolUse"][0]["hooks"][0]["command"], refusal());
    }

    #[test]
    fn an_isolated_fork_keeps_its_source_and_disables_cli_tools_and_persistence() {
        let dir = Path::new("isolated");
        let files = Files::of("isolated/compacted");
        let permissions =
            program::Permissions::of(false, &[flow::agents::Ability::Files], Path::new("worktree"), dir, &[]);
        let args = isolated(
            &RoundStart {
                model: "claude-sonnet-5-5",
                effort: Some("high"),
                system: "SYSTEM",
                form: "SCHEMA",
                permissions: &permissions,
                guard: &guard(),
                hooks: &files.hooks(),
                dir,
                compact_at: None,
                session: Some("session"),
                begin: Begin::Resume,
                message: "",
            },
            "original-message",
        );
        let value = |flag| args.iter().position(|arg| arg == flag).map(|i| args[i + 1].as_str());
        assert_eq!(value("--resume"), Some("session"));
        assert_eq!(value("--resume-session-at"), Some("original-message"));
        assert_eq!(value("--model"), Some("claude-sonnet-5-5"));
        assert_eq!(value("--effort"), Some("high"));
        assert_eq!(value("--setting-sources"), Some(""));
        assert_eq!(value("--tools"), Some(""));
        assert_eq!(value("--disallowedTools"), Some("mcp__*"));
        assert_eq!(args.iter().filter(|arg| *arg == "--tools").count(), 1);
        assert_eq!(value("--add-dir"), None);
        for flag in [
            "--fork-session",
            "--strict-mcp-config",
            "--disable-slash-commands",
            "--no-session-persistence",
            "--replay-user-messages",
        ] {
            assert!(args.iter().any(|arg| arg == flag), "{flag}");
        }
    }

    // A call that only reads its session, as a keep-warm ping is, gains the hook that refuses every tool and nothing
    // else: the same arguments, the session gone on with in place, the round's own hooks kept.
    #[test]
    fn a_call_that_refuses_every_tool_adds_the_hook_and_does_not_fork_the_session() {
        let round: Vec<String> = ["--settings", r#"{"hooks":{"PostToolUse":[1]}}"#, "--resume", "s-1"]
            .iter()
            .map(|a| a.to_string())
            .collect();
        let refusing = refusing(round.clone());
        assert_eq!(refusing.len(), round.len());
        assert_eq!((refusing[0].as_str(), &refusing[2..]), ("--settings", &round[2..]));
        assert!(!refusing.iter().any(|a| a == "--fork-session"));
        let is: Value = serde_json::from_str(&refusing[1]).expect("the settings");
        assert_eq!(is["hooks"]["PostToolUse"], json!([1]));
        assert_eq!(is["hooks"]["PreToolUse"][0]["matcher"], "*");
        assert_eq!(is["hooks"]["PreToolUse"][0]["hooks"][0]["command"], refusal());
    }

    #[test]
    fn the_refusing_hook_refuses_every_tool_but_the_programs_own_for_the_return() {
        assert_eq!(refused("Bash"), Some(2));
        assert_eq!(refused("Read"), Some(2));
        assert_eq!(refused("Task"), Some(2));
        assert_eq!(refused(STRUCTURED_OUTPUT), Some(0));
    }
}
