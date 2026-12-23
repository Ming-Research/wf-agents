//! A second agents' program, registered with the carriers as the engine's binary registers Claude's command line, and
//! unlike it in every way the interface lets a program be (crate `program`): a script that takes its message as plain
//! text, its form of return wrapped as the one field `reply` of an object, what its agents may do as `--allow` and
//! `--deny`, and the account's token in a variable of its own; that names the sessions it begins itself, forks one only
//! at its end and given only its question, answered by one result, reports no cost,
//! and prints a line of JSON for each thing it says. The rounds it runs, through the real
//! carriers and the loop, show that the carriers reach a program through the interface alone: a path that went around
//! it to Claude's command line would fail here.
//!
//! The script keeps, for each start, its arguments, its environment, its standard input and the form it was given
//! beside the calls of the test, numbered as the fake of Claude's command line numbers its own.

use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use decide::{BlockId, RunId};
use program::{
    Begin, Begun, Call, CheckStart, Done, Ending, Failure, Fields, Line, Naming, NoReturn, PriceShape, Prompt, Reader,
    Reported, RoundStart, Said, Shown, Start, Tokens, Usage,
};
use serde_json::{Value, json};
use service::{AccountChange, Message};
use store::WorkNumber;
use tokio::sync::oneshot;
use work::Back;

use crate::real::{ACCOUNT, Before, DECLARED_VARIABLE, Fake, On, Real, beside, ended};

/// The name the settings and the records give the program.
pub const NAME: &str = "stand-in";

/// The variable the program takes the account's token in.
const TOKEN: &str = "WF_TEST_PROGRAM_TOKEN";

/// The variable the program takes the directory of an account's own sign-in in, where it has accounts of a login.
const HOME: &str = "WF_TEST_PROGRAM_HOME";

/// The one field of the object the program's form of return is: the line's form, wrapped.
const REPLY: &str = "reply";

/// The program: one that reports its cost, though its rounds report none, and its calls are priced from the work's
/// reports; or, where `reports` is false, one that reports no cost, its calls priced at what the settings give; and,
/// where `login` is true, one whose accounts are login directories, each the program's directory in [`HOME`], signed in
/// by a file `auth.json` that the program writes.
#[derive(Clone, Copy)]
struct StandIn {
    reports: bool,
    login: bool,
    /// Whether it says nothing of an account's usage in its stream and has a start of its own that reads it, as Codex's
    /// program does.
    usage: bool,
}

/// The program that says it reports its cost.
const STAND_IN: StandIn = StandIn {
    reports: true,
    login: false,
    usage: false,
};

/// The program that reports no cost, priced from the settings.
const PRICED: StandIn = StandIn {
    reports: false,
    login: false,
    usage: false,
};

/// The program whose accounts are login directories, and that reports no cost, priced from the settings.
const SIGNED: StandIn = StandIn {
    reports: false,
    login: true,
    usage: false,
};

/// The program that reports its cost and has a start of its own that reads an account's usage, which the script answers
/// with the one line `{"usage":0.4}`.
const READING: StandIn = StandIn {
    reports: true,
    login: false,
    usage: true,
};

/// The share of its week the script says an account has used.
const USED_OF_WEEK: f64 = 0.4;

/// A week, in milliseconds.
const WEEK_MS: u64 = 7 * 24 * 3_600_000;

impl program::Program for StandIn {
    fn name(&self) -> &str {
        NAME
    }

    fn naming(&self) -> Naming {
        Naming::Program
    }

    fn forks_at_earlier_round(&self) -> bool {
        false
    }

    fn fork_messages(&self) -> usize {
        1
    }

    fn round(&self, round: &RoundStart) -> Start {
        Start {
            args: arguments(round),
            stdin: round.message.as_bytes().to_vec(),
            files: files(round),
            messages: 1,
        }
    }

    fn fork(&self, round: &RoundStart, _: Option<&str>, _first: Option<&str>, question: &str) -> Start {
        let resumed = RoundStart {
            begin: Begin::Resume,
            ..round.clone()
        };
        let mut args = arguments(&resumed);
        args.push("--fork".to_string());
        Start {
            args,
            stdin: question.as_bytes().to_vec(),
            files: files(round),
            messages: 1,
        }
    }

    fn ping(&self, round: &RoundStart) -> Start {
        let mut args = arguments(round);
        args.push("--refuse-tools".to_string());
        Start {
            args,
            stdin: round.message.as_bytes().to_vec(),
            files: files(round),
            messages: 1,
        }
    }

    fn usage_start(&self) -> Option<Start> {
        self.usage.then(|| Start {
            args: vec!["--usage".to_string()],
            stdin: Vec::new(),
            files: Vec::new(),
            messages: 0,
        })
    }

    fn usage_answered(&self, line: &[u8]) -> bool {
        self.usage && line.starts_with(br#"{"usage""#)
    }

    fn usage_read(&self, output: &[u8], now: u64) -> Result<program::UsageSaid, String> {
        let line = (output.split(|byte| *byte == b'\n'))
            .find(|line| !line.is_empty())
            .ok_or_else(|| "the program printed no usage".to_string())?;
        let value: Value = serde_json::from_slice(line).map_err(|e| e.to_string())?;
        let used = value["usage"]
            .as_f64()
            .ok_or_else(|| "the line says no usage".to_string())?;
        Ok(program::UsageSaid::Windows(vec![program::Window {
            name: "week".to_string(),
            utilization: Some(used),
            resets: Some(now + WEEK_MS / 2),
            allowed: true,
            refused: false,
            lapses: true,
            length: Some(WEEK_MS),
        }]))
    }

    fn check(&self, check: &CheckStart) -> Start {
        Start {
            args: vec!["--check".to_string(), "--model".to_string(), check.model.to_string()],
            stdin: check.message.as_bytes().to_vec(),
            files: Vec::new(),
            messages: 1,
        }
    }

    fn reader(&self) -> Box<dyn Reader> {
        Box::new(Read::default())
    }

    fn last_message(&self, _: &[u8]) -> Result<Option<String>, String> {
        Ok(None)
    }

    fn ending(&self, line: &[u8]) -> Ending {
        match serde_json::from_slice::<Value>(line) {
            Ok(value) if value.get("return").is_some() || value.get("error").is_some() => Ending::Result,
            _ => Ending::Other,
        }
    }

    fn shown(&self, result: &[u8]) -> Result<Shown, String> {
        let value: Value = serde_json::from_slice(result).map_err(|e| e.to_string())?;
        if let Some(error) = value.get("error") {
            return Ok(Shown::Failed(error.as_str().map(str::to_string)));
        }
        Ok(Shown::Returned {
            text: None,
            structured: value["return"].get(REPLY).cloned(),
            printed: Vec::new(),
        })
    }

    fn done(&self, _: &[u8]) -> Vec<Done> {
        Vec::new()
    }

    fn refuses(&self, _: Begin, said: &str) -> bool {
        said.contains("no such session")
    }

    fn words(&self, report: &str) -> Option<Failure> {
        report.contains("at its usage limit").then_some(Failure::UsageLimit)
    }

    fn gave_up(&self, _: &str, _: &Fields) -> bool {
        false
    }

    fn resets_at(&self, _: &str, _: u64, _: &dyn Fn(Option<&str>) -> Option<i64>) -> Option<u64> {
        None
    }

    fn words_given(&self, context: &str) -> String {
        context.to_string()
    }

    fn words_of(&self, given: &str) -> Option<String> {
        Some(given.to_string())
    }

    fn variables(&self) -> Vec<(String, String)> {
        Vec::new()
    }

    fn directory(&self) -> Option<&str> {
        self.login.then_some(HOME)
    }

    fn token(&self) -> &str {
        TOKEN
    }

    fn logins(&self, command: &str) -> Option<program::LoginWay> {
        self.login.then(|| program::LoginWay {
            command: format!("{command} login"),
            file: "auth.json",
        })
    }

    fn owns(&self, variable: &str) -> bool {
        // The variable the program takes its token in is left out, as a program's list may leave one out: the engine
        // holds a declaration off it all the same.
        variable.starts_with("WF_TEST_PROGRAM_") && variable != TOKEN
    }

    fn credential(&self, variable: &str) -> bool {
        variable == "WF_TEST_PROGRAM_KEY"
    }

    fn directory_faults(&self, _: &Path) -> Vec<String> {
        Vec::new()
    }

    fn adding(&self, command: &str) -> String {
        format!("Run `{command} make-token`, and paste the token it prints.")
    }

    fn token_life_ms(&self) -> Option<u64> {
        Some(30 * 24 * 60 * 60 * 1000)
    }

    fn service(&self, _: &dyn Fn(&str) -> Option<String>) -> String {
        "stand-in.invalid:443".to_string()
    }

    fn models_start(&self) -> Start {
        claude::Claude.models_start()
    }
    fn models_answered(&self, line: &[u8]) -> bool {
        claude::Claude.models_answered(line)
    }
    fn models_read(&self, output: &[u8]) -> Result<Vec<program::Model>, String> {
        claude::Claude.models_read(output)
    }
    fn knows_model(&self, model: &str) -> bool {
        !model.is_empty()
    }

    fn model_of<'a>(&self, name: &'a str) -> &'a str {
        name
    }

    fn cache_ms(&self) -> Option<u64> {
        Some(10 * 60 * 1000)
    }

    fn compact_range(&self) -> (u64, u64) {
        (1_000, 100_000)
    }

    fn price_shape(&self) -> PriceShape {
        PriceShape {
            written_short: 1.0,
            written_long: 1.0,
            output: self.reports.then_some(4.0),
            read_most: 0.5,
            long: None,
        }
    }

    fn reports_cost(&self) -> bool {
        self.reports
    }
}

/// The file every start of the program names, written before it starts: its message's first line, in the start's own
/// directory.
fn files(round: &RoundStart) -> Vec<(PathBuf, Vec<u8>)> {
    let first = round.message.lines().next().unwrap_or_default();
    vec![(round.dir.join("first.txt"), first.as_bytes().to_vec())]
}

/// The arguments of a start of the program in the session `round` says: its model, effort and system prompt, the line's
/// form wrapped as the one field [`REPLY`] of an object, where it compacts, what the agents may do and are refused,
/// and the session gone on in, where it is gone on in.
fn arguments(round: &RoundStart) -> Vec<String> {
    let form: Value = serde_json::from_str(round.form).unwrap_or(Value::Null);
    let wrapped = json!({ "type": "object", "properties": { REPLY: form }, "required": [REPLY] });
    let mut args = vec![
        "--model".to_string(),
        round.model.to_string(),
        "--system".to_string(),
        round.system.to_string(),
        "--form".to_string(),
        wrapped.to_string(),
        "--compact-at".to_string(),
        round
            .compact_at
            .expect("the stand-in has an explicit limit")
            .to_string(),
        "--calls".to_string(),
        round.hooks.calls.display().to_string(),
        "--first".to_string(),
        round.dir.join("first.txt").display().to_string(),
    ];
    if let Some(effort) = round.effort {
        args.extend(["--effort".to_string(), effort.to_string()]);
    }
    let permissions = round.permissions;
    if permissions.reads_only {
        args.push("--reads-only".to_string());
    }
    for ability in &permissions.may {
        args.extend(["--allow".to_string(), ability.word().to_string()]);
    }
    let changes = permissions.changes.iter().filter(|_| permissions.reads_only);
    for command in permissions.commands.iter().chain(changes) {
        args.extend(["--deny".to_string(), command.clone()]);
    }
    if let (Begin::Resume, Some(session)) = (round.begin, round.session) {
        args.extend(["--resume".to_string(), session.to_string()]);
    }
    args
}

/// The program's stream as it is read: a line `{"session":…}` names the session it began, `{"call":…}` is a call to
/// the model with its tokens, which its hook appends to the calls file, `{"return":…}` is its result holding its
/// return, `{"error":…}` its result as an error, in words, and `{"stop":…}` says it will not end by itself, the prompt
/// being too long.
#[derive(Default)]
struct Read {
    lines: usize,
    session: Option<String>,
    calls: Vec<Call>,
    results: Vec<Reported>,
    returned: Option<Value>,
    error: Option<String>,
    begun: Option<Begun>,
}

impl Reader for Read {
    fn line(&mut self, line: &[u8]) -> Line {
        let Ok(value) = serde_json::from_slice::<Value>(line) else {
            return Line::default();
        };
        self.lines += 1;
        self.begun.get_or_insert_with(Begun::default);
        let mut said = Vec::new();
        let mut calls_from = None;
        if let Some(session) = value["session"].as_str() {
            self.session = Some(session.to_string());
        }
        if value.get("stop").is_some() {
            said.push(Said::Stop(Failure::PromptTooLong));
        }
        if let Some(call) = value.get("call") {
            let count = |key: &str| call[key].as_u64().unwrap_or_default();
            let tokens = Tokens {
                input: count("input"),
                written_long: count("written"),
                read: count("read"),
                output: count("output"),
                ..Tokens::default()
            };
            said.push(Said::Own(Some(Prompt {
                fresh: tokens.input,
                read: tokens.read,
                written: tokens.written_long,
            })));
            calls_from = Some(self.calls.len());
            self.calls.push(Call {
                model: call["model"].as_str().unwrap_or_default().to_string(),
                tokens,
                span: self.results.len(),
                unreadable: false,
                prompt_unknown: false,
                subagent: false,
            });
        }
        let result = value
            .get("return")
            .cloned()
            .map(Ok)
            .or_else(|| value.get("error").cloned().map(Err));
        if let Some(result) = result {
            let spent = self.calls.iter().filter(|call| call.span == self.results.len());
            let mut usage = Usage {
                turns: 1,
                ..Usage::default()
            };
            for call in spent {
                usage.input += call.tokens.input;
                usage.written += call.tokens.written_long;
                usage.written_long += call.tokens.written_long;
                usage.read += call.tokens.read;
                usage.output += call.tokens.output;
                usage.context = Some(call.tokens.prompt());
            }
            self.results.push(Reported {
                since: None,
                total: None,
                usage,
                unreadable: None,
                uncounted: false,
            });
            match result {
                Ok(returned) => self.returned = Some(returned),
                Err(error) => self.error = Some(error.as_str().unwrap_or_default().to_string()),
            }
        }
        Line {
            kept: true,
            said,
            calls_from,
        }
    }

    fn is_empty(&self) -> bool {
        self.lines == 0
    }

    fn unreadable(&self) -> usize {
        0
    }

    fn calls(&self) -> &[Call] {
        &self.calls
    }

    fn results(&self) -> &[Reported] {
        &self.results
    }

    fn returned(&self, words: &flow::agents::ProgramWords) -> Result<Value, NoReturn> {
        if let Some(error) = &self.error {
            return Err(NoReturn {
                kind: program::NoReturnKind::ProgramError,
                why: flow::agents::fill(&words.error, &[("said", error.as_str())]),
                report: error.clone(),
            });
        }
        (self.returned.as_ref())
            .and_then(|returned| returned.get(REPLY).cloned())
            .ok_or_else(|| NoReturn {
                kind: program::NoReturnKind::MissingReturn,
                why: words.no_return.clone(),
                report: String::new(),
            })
    }

    fn has_result(&self) -> bool {
        !self.results.is_empty()
    }

    fn answer(&self) -> Option<String> {
        None
    }

    fn fields(&self) -> Fields {
        Fields {
            printed: self.has_result(),
            began: self.begun.is_some(),
            ..Fields::default()
        }
    }

    fn answered(&self) -> bool {
        !self.calls.is_empty()
    }

    fn begun(&self) -> Option<&Begun> {
        self.begun.as_ref()
    }

    fn session(&self) -> Option<&str> {
        self.session.as_deref()
    }

    fn refusal(&self) -> Option<Begin> {
        None
    }
}

/// The program's script, which keeps what it is given in `calls` and answers the trial flow's cells: it names a
/// session `stand-in-<n>` where it begins one, makes one call to the model for each message, which it appends to the
/// file of the calls its start names as a hook would, and prints its return wrapped as its form is, dealing with what
/// its message says ran it; a fork and a ping return which they are and the session they went on in. It keeps the file
/// its start had written before it, and where a file `stop` is beside what it keeps, it says it will not end by itself
/// and waits to be stopped, having made the file of its calls a directory, which cannot be read, where a file
/// `unreadable` is there too. Where a file `hold` is beside what it keeps, it makes the file `<n>.held` as it begins and
/// waits, once its call is made and a line of its stream printed after it, until a file `go` is. Where a file `silent` is
/// there, it makes no call before its last line; where a file `late` is, it makes one more after its last line, as
/// `late_call` in the script says.
fn script(dir: &Path, calls: &Path) -> PathBuf {
    let script = format!(
        r#"#!/bin/sh
# The short start that reads the account's usage prints the share used, apart from the starts.
if [ "$1" = --usage ]; then
    printf '{{"usage":{used}}}\n'
    exit 0
fi
# The short request that checks the outside, which no test here is about, is answered and kept apart from the starts.
if [ "$1" = --check ]; then
    cat > /dev/null
    printf '{{"call":{{"model":"%s","input":10,"read":0,"written":0,"output":1}}}}\n{{"return":{{"reply":{{}}}}}}\n' "$3"
    exit 0
fi
log='{calls}'
# Each start takes the first number no start has taken, by making a file of it that only one start can make (a create
# that fails where the file is there: the coreutils' `mkdir` of the CI machines does not): starts that run at once, as
# a round of another line beside a fork, keep what they are given apart.
n=1
while ! (set -C; : > "$log/$n.start") 2>/dev/null; do
    n=$((n + 1))
done
printf '%s\n' "$@" > "$log/$n.args"
env > "$log/$n.env"
prev=''
resume=''
model=''
calls=''
kind=round
for arg in "$@"; do
    [ "$prev" = --form ] && printf '%s' "$arg" > "$log/$n.schema"
    [ "$prev" = --resume ] && resume=$arg
    [ "$prev" = --model ] && model=$arg
    [ "$prev" = --calls ] && calls=$arg
    [ "$prev" = --first ] && cp "$arg" "$log/$n.first"
    [ "$arg" = --fork ] && kind=fork
    [ "$arg" = --refuse-tools ] && kind=ping
    prev=$arg
done
cat > "$log/$n.stdin"
# The record of the start is whole once its input is read: `$n.whole` is made last, and a reader counts a start only once
# that file is there, so it never reads a record that is still being written.
: > "$log/$n.whole"
if [ -z "$resume" ]; then
    printf '{{"session":"stand-in-%s"}}\n' "$n"
fi
call() {{
    printf '{{"call":{{"model":"%s","input":100,"read":1000,"written":0,"output":10}}}}\n' "$model" >> "$calls"
}}
# Where a file `late` is beside what it keeps, a call is made after the program's last line, as a hook appends the line of
# the last call of a program that ends at once: the start makes the file `<n>.printed` once its last line is printed, waits
# until the file `<n>.released` or the file `released` is, and makes its call as it ends.
late_call() {{
    if [ -e "$log/late" ]; then
        : > "$log/$n.printed"
        while [ ! -e "$log/$n.released" ] && [ ! -e "$log/released" ]; do sleep 0.01; done
        call
    fi
}}
if [ -e "$log/hold" ]; then
    : > "$log/$n.held"
fi
[ -e "$log/silent" ] || call
if [ -e "$log/hold" ]; then
    # A line after the call, as the stream of a program that makes more than one call has: the carrier takes the call
    # its hook appended as the next line of the stream comes.
    printf '{{"note":"called"}}\n'
    while [ ! -e "$log/go" ]; do sleep 0.01; done
fi
if [ -e "$log/stop" ]; then
    if [ -e "$log/unreadable" ]; then
        rm -f "$calls"
        mkdir "$calls"
    fi
    printf '{{"stop":true}}\n'
    sleep 1000
fi
if [ "$kind" != round ]; then
    printf '{{"return":{{"reply":{{"%s":"of %s"}}}}}}\n' "$kind" "$resume"
    late_call
    exit 0
fi
# Read with one program: the title of the first line that is a cell's heading, and each name that a line beginning
# with a dash and the name in backticks gives, from the line that heads why it is run to the end, quoted and joined
# with commas.
eval "$(awk '
first == "" && /^# (Plan|Build|Review)$/ {{ first = substr($0, 3) }}
/^## Why you are run$/ {{ why = 1 }}
why && match($0, /^- `[^`]*`/) {{ dealt = dealt (dealt == "" ? "" : ",") "\"" substr($0, 4, RLENGTH - 4) "\"" }}
END {{ printf "first=%c%s%c\ndealt=%c%s%c\n", 39, first, 39, 39, dealt, 39 }}
' "$log/$n.stdin")"
case "$first" in
    Plan) out='"plan":"Greet by name."' ;;
    Build)
        echo "$n" >> built.txt
        git add built.txt
        git -c user.name=Fake -c user.email=fake@example.com commit -q -m 'Build the greeting'
        out="\"code\":\"A greeting, in commit $(git rev-parse HEAD).\"" ;;
    Review) out='"verdict":{{"value":"yes","why":"Fine."}}' ;;
esac
printf '{{"return":{{"reply":{{"outcome":{{"dealt_with":[%s],"meaning_unchanged":[],"outputs":{{%s}}}}}}}}}}\n' "$dealt" "$out"
late_call
"#,
        calls = calls.display(),
        used = USED_OF_WEEK,
    );
    let path = dir.join("stand-in");
    std::fs::write(&path, script).expect("the script is written");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("the script can be run");
    path
}

// Starts of the script that run at once each take a number of their own, and keep what they are given under it: a
// round of one line beside a fork of another starts as they do. Eight starts are held at a gate and let go together,
// a hundred times. Fails where two starts take one number, as the script's `mkdir` let them on the CI machines, whose
// `mkdir` is the Rust coreutils', which may succeed for a name another `mkdir` made at the same moment: with the old
// script the first round failed, and four unheld shells taking one name failed in 15 rounds of 300, so a hundred
// rounds of eight miss it with a chance under 1% even at that lower rate (`research/fork-test-flake.md`). About
// 0.7 seconds on the CI machine (1.4 for two hundred rounds).
#[test]
fn starts_that_run_at_once_each_take_a_number_of_their_own() {
    const STARTS: usize = 8;
    for round in 0..100 {
        let dir = tempfile::tempdir().expect("a directory");
        let calls = dir.path().join(CALLS);
        std::fs::create_dir_all(&calls).expect("the directory of the calls is made");
        let program = script(dir.path(), &calls);
        let (gate, hook) = (dir.path().join("gate"), dir.path().join("hook"));
        let starts: Vec<_> = (0..STARTS)
            .map(|_| {
                std::process::Command::new("sh")
                    .args(["-c", "while [ ! -e \"$1\" ]; do :; done; shift; exec \"$@\""])
                    .arg("sh")
                    .arg(&gate)
                    .arg(&program)
                    .args(["--model", "m", "--calls"])
                    .arg(&hook)
                    .current_dir(dir.path())
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .spawn()
                    .expect("the script starts")
            })
            .collect();
        std::fs::write(&gate, "").expect("the gate is opened");
        for mut start in starts {
            start.wait().expect("the script ends");
        }
        let taken = (1..).take_while(|n| calls.join(format!("{n}.args")).exists()).count();
        assert_eq!(taken, STARTS, "round {round}: {STARTS} starts took {taken} numbers");
    }
}

// A start whose record is still being written is not counted, and it hides no start after it. The first start takes
// number 1 and holds its standard input open, as a round's input is while the engine writes it, so its record is not
// whole yet; the second start runs to its end and is counted alone, until the first's input is closed.
#[test]
fn a_start_still_being_written_is_not_counted_and_hides_none_after_it() {
    let dir = tempfile::tempdir().expect("a directory");
    let calls = dir.path().join(CALLS);
    std::fs::create_dir_all(&calls).expect("the directory of the calls is made");
    let program = script(dir.path(), &calls);
    let start = |input: std::process::Stdio| {
        std::process::Command::new(&program)
            .args(["--model", "m", "--calls"])
            .arg(dir.path().join("hook"))
            .current_dir(dir.path())
            .stdin(input)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .expect("the script starts")
    };
    let mut first = start(std::process::Stdio::piped());
    let input = first.stdin.take().expect("the input is piped");
    let until = std::time::Instant::now() + Duration::from_secs(20);
    while !calls.join("1.env").exists() {
        assert!(std::time::Instant::now() < until, "the first start kept no environment");
        std::thread::sleep(Duration::from_millis(5));
    }
    start(std::process::Stdio::null())
        .wait()
        .expect("the second start ends");
    assert_eq!(
        whole_starts(&calls),
        vec![2],
        "the start still being written is counted"
    );
    assert_eq!(
        unfinished_starts(&calls),
        vec![1],
        "the start still being written is not said"
    );
    drop(input);
    first.wait().expect("the first start ends");
    assert_eq!(
        whole_starts(&calls),
        vec![1, 2],
        "a start is counted once its record is whole"
    );
}

/// The trial flow's loop, the account [`ACCOUNT`] in use, its rounds run with the stand-in, registered beside Claude's
/// command line as the binary registers its own, its table naming the script, a model of each level, and where it
/// compacts and keeps a session warm.
fn stand_in() -> Real {
    Real::open_as(On::Trial, Fake::default(), None, "true", |before| {
        beside_claude(before);
        before.program = NAME.to_string();
    })
}

/// The trial flow's loop as [`stand_in`] opens it, its rounds run with the stand-in that has a start of its own to read
/// an account's usage ([`READING`]).
fn reading() -> Real {
    Real::open_as(On::Trial, Fake::default(), None, "true", |before| {
        beside_claude(before);
        *before.programs = carry::Registry::new(vec![Arc::new(claude::Claude), Arc::new(READING)], claude::NAME)
            .expect("two programs");
        before.program = NAME.to_string();
    })
}

/// The trial flow's loop as [`stand_in`] opens it, its rounds run with the stand-in that reports no cost, its table
/// giving each level's model the prices [`PRICES`].
fn priced() -> Real {
    Real::open_as(On::Trial, Fake::default(), None, "true", |before| {
        beside_claude(before);
        *before.programs =
            carry::Registry::new(vec![Arc::new(claude::Claude), Arc::new(PRICED)], claude::NAME).expect("two programs");
        let table = (before.settings.agents.programs.get_mut(NAME)).expect("the stand-in's table");
        table.prices = ["small", "large"].map(|model| (model.to_string(), PRICES)).into();
        before.program = NAME.to_string();
    })
}

/// What each model of [`priced`] costs, in dollars a million tokens: a token that comes back six times one sent fresh.
const PRICES: carry::settings::ModelPrices = carry::settings::ModelPrices {
    input: 2.5,
    cached: 0.25,
    output: 15.0,
};

/// Registers the stand-in beside Claude's command line, as the binary registers its own, and gives it a table in the
/// settings naming the script, a model of each level, and where it compacts and keeps a session warm; the program in
/// use is left as it is. Gives the script's command.
fn beside_claude(before: &mut Before) -> String {
    // Where [`calls`] finds what the script keeps.
    let calls = before.dir.join(CALLS);
    std::fs::create_dir_all(&calls).expect("the directory of the calls is made");
    let command = script(before.dir, &calls);
    let command = command.display().to_string();
    let table = carry::settings::Program {
        command: command.clone(),
        models: [("1", "small"), ("2", "large")]
            .map(|(level, model)| (level.to_string(), model.to_string()))
            .into(),
        efforts: [("1", program::Effort::Low), ("2", program::Effort::High)]
            .map(|(level, effort)| (level.to_string(), effort))
            .into(),
        compact_at: [("1", 50_000), ("2", 60_000)]
            .map(|(level, at)| (level.to_string(), at))
            .into(),
        warm_minutes: 5,
        prices: BTreeMap::new(),
    };
    before.settings.agents.programs.insert(NAME.to_string(), table);
    *before.programs =
        carry::Registry::new(vec![Arc::new(claude::Claude), Arc::new(STAND_IN)], claude::NAME).expect("two programs");
    command
}

// A round of a program that reports no cost and whose stream tells no call is counted from the lines its hook appends
// for the calls, kept in its stream before the line the program printed after the call, and priced at the settings'
// prices of its model: its one call of 100 tokens sent fresh, 1,000 read from the cache and 10 that came back costs
// 100 × 2.5 + 1,000 × 0.25 + 10 × 15 millionths of a dollar, by hand, is not unpriced, and pauses nothing. The file its
// start names is written before it starts, in a directory of the start's own. Fails where the calls file is not read
// into the stream or is read only as the program ends, where a program that reports no cost is priced from reports,
// or where a start's files are written after it starts. The session's line, printed just before the call was
// appended, may be read after it, the two coming from two sources. A plan's round: a second or so.
#[tokio::test]
async fn a_round_is_counted_from_its_hooks_calls_and_priced_at_the_settings_prices_of_a_program_that_reports_none() {
    let mut real = priced();
    let work = real.add().await;
    real.let_on(work);
    real.until(|real| real.paused(work) || real.finished(work).iter().any(|c| c == "plan"))
        .await;
    assert!(
        !real.paused(work),
        "a round priced at the settings' prices pauses nothing"
    );
    let plan_run = real.run_of(work, "plan");
    let kept = real.work(work);
    let spent = kept.spent[&(plan_run, 1)];
    assert_eq!(
        (
            spent.took.uncached_tokens,
            spent.took.cached_tokens,
            spent.took.output_tokens
        ),
        (100, 1000, 10)
    );
    assert_eq!((spent.took.usd_micros, spent.took.unpriced), (250 + 250 + 150, false));
    let stream = real
        .data
        .join(format!("rounds/{}/{}-1.stream.jsonl", work.0, plan_run.0));
    let stream = std::fs::read_to_string(&stream).expect("the try's stream is kept");
    let kinds: Vec<&str> = (stream.lines())
        .map(|line| {
            let value: Value = serde_json::from_str(line).expect("a line of JSON");
            ["session", "call", "return"]
                .into_iter()
                .find(|kind| value.get(kind).is_some())
                .unwrap_or("other")
        })
        .collect();
    let mut each = kinds.clone();
    each.sort_unstable();
    assert_eq!(each, ["call", "return", "session"], "{stream}");
    assert_eq!(
        kinds.last(),
        Some(&"return"),
        "the call is kept before the line after it: {stream}"
    );
    let n = start_of(&real, |given| given.stdin.lines().any(|line| line == "# Plan"));
    let first = std::fs::read_to_string(calls(&real).join(format!("{n}.first"))).expect("the start's file was there");
    assert_eq!(Some(first.as_str()), Given::of(&real, n).stdin.lines().next());
}

// Each round is given the context at which the session is compacted of the level it runs at: a plan of an item at
// level 1 is given level 1's, one at level 2 level 2's. Fails where one number stands for every level. Two plans'
// rounds: a few seconds.
#[tokio::test]
async fn each_round_is_given_the_context_to_compact_at_of_the_level_it_runs_at() {
    let mut real = priced();
    let mut plans = Vec::new();
    for level in ["1", "2"] {
        real.level = level.to_string();
        let work = real.add().await;
        real.let_on(work);
        real.until(|real| real.finished(work).iter().any(|c| c == "plan")).await;
        plans.push(work);
    }
    let compact = |n: usize| Given::of(&real, n).after("--compact-at").map(str::to_string);
    let plans: Vec<Option<String>> = starts(&real)
        .into_iter()
        .filter(|n| Given::of(&real, *n).stdin.lines().any(|line| line == "# Plan"))
        .map(compact)
        .collect();
    assert_eq!(plans, [Some("50000".to_string()), Some("60000".to_string())]);
}

// A program whose stream says it will not end by itself is stopped, and its round fails for the cause the stream says,
// in the words beside the flows with the line that said it, having taken what its calls came to: here a prompt too
// long, which pauses the work. Fails where the carrier waits for such a program to end, or fails its round of another
// kind. A plan's round stopped: a second or so.
#[tokio::test]
async fn a_program_whose_stream_says_it_will_not_end_is_stopped_and_its_round_fails_for_the_cause_said() {
    let mut real = priced();
    std::fs::write(calls(&real).join("stop"), "").expect("the script is told to say it");
    let work = real.add().await;
    real.let_on(work);
    real.until(|real| real.paused(work)).await;
    let kept = real.work(work);
    let plan_run = real.run_of(work, "plan");
    let Some(work::Back::Failed { why, failure, .. }) = kept.back.get(&(plan_run, 1)).map(|b| &**b) else {
        panic!("the plan's round did not fail: {:?}", kept.back);
    };
    assert_eq!(*failure, Failure::PromptTooLong);
    assert_eq!(
        why,
        "The engine stopped the command line, whose stream said it would not end by itself: {\"stop\":true}"
    );
    assert_eq!(
        kept.spent[&(plan_run, 1)].took.uncached_tokens,
        100,
        "its call is counted"
    );
}

// A fork of a session of a program that reports no cost is priced at the settings' prices, as its rounds are: its one
// call, of 100 tokens sent fresh, 1,000 read from the cache and 10 that came back, costs 100 × 2.5 + 1,000 × 0.25 + 10
// × 15 millionths of a dollar, by hand, none of it not known. And a fork whose stream says it will not end
// by itself is stopped, and fails for the cause it says, in the words a round's failure has, with what its call cost;
// stopped where the file of its calls could not be read, what it cost is not known. Fails where a fork's calls are
// priced from reports such a program never gives, a fork waits for a program that will not end, or a stopped fork whose
// calls could not be read is said to have cost nothing. A work to its build, and three forks: a few seconds.
#[tokio::test]
async fn a_fork_is_priced_at_the_settings_prices_and_one_its_stream_says_will_not_end_is_stopped() {
    let mut real = priced();
    let work = real.add().await;
    real.let_on(work);
    let_on_until_finished(&mut real, work, "build").await;
    let carriers = handing(&real);
    let build = real.run_of(work, "build");
    let forked = (carriers
        .agents
        .fork(fork_request(&real, work, build, "Why the build?"))
        .await)
        .expect("the fork at the session's end runs");
    assert_eq!((forked.took.usd_micros, forked.took.unpriced), (250 + 250 + 150, false));
    std::fs::write(calls(&real).join("stop"), "").expect("the script is told to say it");
    let stopped = tokio::time::timeout(
        Duration::from_secs(20),
        carriers.agents.fork(fork_request(&real, work, build, "Why again?")),
    )
    .await
    .expect("the fork ends")
    .expect_err("the fork fails");
    assert_eq!(
        stopped.why,
        "The engine stopped the command line, whose stream said it would not end by itself: {\"stop\":true}"
    );
    let cost = |failed: &service::ForkFailed| failed.took.map(|took| (took.usd_micros, took.unpriced));
    assert!(matches!(
        stopped.diagnostic.attempt,
        service::ForkAttempt::Started(service::ForkProgress {
            end: service::ForkEnd::Stopped,
            problem: Some(service::ForkProblem::Reported(Failure::PromptTooLong)),
            ..
        })
    ));
    assert_eq!(cost(&stopped), Some((250 + 250 + 150, false)));
    std::fs::write(calls(&real).join("unreadable"), "").expect("the script is told to make it");
    let unreadable = tokio::time::timeout(
        Duration::from_secs(20),
        carriers.agents.fork(fork_request(&real, work, build, "Why once more?")),
    )
    .await
    .expect("the fork ends")
    .expect_err("the fork fails");
    assert!(
        unreadable.why.starts_with("The engine stopped the command line"),
        "{}",
        unreadable.why
    );
    assert_eq!(cost(&unreadable), Some((0, true)), "what its calls cost is not known");
    assert_eq!(
        unreadable.took.map(|took| took.uncounted),
        Some(true),
        "nor what tokens they took"
    );
}

/// What the program was given at its start of this number, the first being one.
struct Given {
    args: Vec<String>,
    env: BTreeMap<String, String>,
    stdin: String,
}

/// The name of the directory the script keeps what it is given in, in the test's directory.
const CALLS: &str = "stand-in-calls";

/// Where the script keeps what it is given, beside the calls of the fake of Claude's command line.
fn calls(real: &Real) -> PathBuf {
    real.calls_dir().with_file_name(CALLS)
}

impl Given {
    fn of(real: &Real, n: usize) -> Given {
        let read = |what: &str| std::fs::read_to_string(calls(real).join(format!("{n}.{what}")));
        let env = read("env").expect("the environment is kept");
        Given {
            args: read("args")
                .expect("the arguments are kept")
                .lines()
                .map(str::to_string)
                .collect(),
            env: (env.lines())
                .filter_map(|line| line.split_once('='))
                .map(|(name, value)| (name.to_string(), value.to_string()))
                .collect(),
            stdin: read("stdin").unwrap_or_default(),
        }
    }

    /// The value after the flag, where the arguments name it.
    fn after(&self, flag: &str) -> Option<&str> {
        let at = self.args.iter().position(|a| a == flag)?;
        self.args.get(at + 1).map(String::as_str)
    }

    /// Each value given after the flag, in order.
    fn all(&self, flag: &str) -> Vec<&str> {
        (self.args.windows(2))
            .filter(|pair| pair[0] == flag)
            .map(|pair| pair[1].as_str())
            .collect()
    }
}

/// The numbers of the starts whose record is whole in the calls directory, in order: a start counts once its script has
/// made its `<n>.whole` file.
fn whole_starts(calls: &Path) -> Vec<usize> {
    let mut whole: Vec<usize> = std::fs::read_dir(calls)
        .expect("the directory of the calls")
        .filter_map(|entry| {
            let name = entry.expect("an entry").file_name().into_string().ok()?;
            name.strip_suffix(".whole")?.parse().ok()
        })
        .collect();
    whole.sort_unstable();
    whole
}

/// The numbers of the starts that have taken their number and not yet made their `<n>.whole` file, in order.
fn unfinished_starts(calls: &Path) -> Vec<usize> {
    (1..)
        .take_while(|n| calls.join(format!("{n}.start")).exists())
        .filter(|n| !calls.join(format!("{n}.whole")).exists())
        .collect()
}

/// The numbers of the starts of the program whose record its script kept whole, in order.
fn starts(real: &Real) -> Vec<usize> {
    whole_starts(&calls(real))
}

/// The number of the one start of the program the script kept of which `which` holds.
fn start_of(real: &Real, which: impl Fn(&Given) -> bool) -> usize {
    let found: Vec<usize> = starts(real)
        .into_iter()
        .filter(|n| which(&Given::of(real, *n)))
        .collect();
    let [one] = found[..] else {
        panic!(
            "{} starts of the kind, not one; started and not whole: {:?}",
            found.len(),
            unfinished_starts(&calls(real))
        )
    };
    one
}

/// The numbers of the starts of the program the script kept whose arguments name the flag.
fn starts_with(real: &Real, flag: &str) -> Vec<usize> {
    starts(real)
        .into_iter()
        .filter(|n| Given::of(real, *n).args.iter().any(|a| a == flag))
        .collect()
}

/// The carriers as the loop hands them a fork and a ping: the loop's own way to a fork reads the works through the
/// loop, which a test runs itself.
fn handing(real: &Real) -> service::Carriers {
    carry::carriers_keeping(
        real.settings.clone(),
        real.programs.clone(),
        &real.data,
        beside(),
        std::slice::from_ref(&real.flow),
        real.tokens.clone(),
    )
    .expect("the carriers are made")
}

/// A fork of the work's session at the first round of the run, asking the question, as the loop hands it to the
/// carriers.
fn fork_request(real: &Real, work: WorkNumber, run: RunId, question: &str) -> service::Fork {
    service::fork_of(
        real.service.driver(),
        (work, run, Some(1)),
        (question.to_string(), "code".to_string()),
        (
            service::ForkTeller::to_none(work, real.service.driver().fork_prices(work, run, 1)),
            tokio::sync::watch::channel(false).1,
        ),
    )
    .expect("the work")
    .expect("the fork request")
}

/// Lets the work on once its round's cost, not known, has made it wait for the owner, until its run of the cell has
/// finished.
async fn let_on_until_finished(real: &mut Real, work: WorkNumber, cell: &str) {
    while !real.finished(work).iter().any(|c| c == cell) {
        real.until(|real| real.paused(work) || real.finished(work).iter().any(|c| c == cell))
            .await;
        if real.paused(work) {
            real.let_on(work);
        }
    }
}

// A round under a program that is not Claude's command line runs through the carriers as that program says: given its
// message as it takes it, the line's form wrapped as its own form, what its agents may do in its own flags and the
// account's token in its own variable, none of Claude's; its return read back unwrapped and handed in. Its try records
// the program and the session the program named; and a cost it reports none of, on a work with no report of its
// model, is not known, by the carriers' rule, not the program's. Fails where the carriers start, read or price a
// round in Claude's way. A plan's round: a second or so.
#[tokio::test]
async fn a_round_runs_with_the_programs_own_arguments_token_and_form_and_its_return_is_read_back_unwrapped() {
    let mut real = stand_in();
    let work = real.add().await;
    real.let_on(work);
    let_on_until_finished(&mut real, work, "plan").await;
    let n = start_of(&real, |given| given.stdin.lines().any(|line| line == "# Plan"));
    let given = Given::of(&real, n);
    // The form it was given is the line's, as the one field of its own.
    let form: Value = serde_json::from_str(&real.form("engineer")).expect("the line's form");
    let schema = std::fs::read_to_string(calls(&real).join(format!("{n}.schema"))).expect("the form given is kept");
    let schema: Value = serde_json::from_str(&schema).expect("the form given is JSON");
    assert_eq!(schema["properties"][REPLY], form);
    assert_eq!(schema["required"], json!([REPLY]));
    // Its return, unwrapped, handed in as the plan.
    let kept = real.work(work);
    let plan = BlockId::from("plan");
    let at = (kept.records.finished.iter())
        .filter(|f| f.writes.iter().any(|w| w.block == plan))
        .map(|f| f.at)
        .max()
        .expect("the plan was written");
    assert_eq!(
        &*kept.contents[&(plan, at)].read().expect("the text is held"),
        "Greet by name."
    );
    // What its agents may do, in its flags, and none of Claude's.
    assert!(given.all("--allow").contains(&"shell"), "{:?}", given.args);
    assert!(given.all("--deny").contains(&"git push"), "{:?}", given.args);
    for claude in [
        "--allowedTools",
        "--disallowedTools",
        "--json-schema",
        "--session-id",
        "--input-format",
    ] {
        assert!(!given.args.iter().any(|a| a == claude), "{claude}: {:?}", given.args);
    }
    // The account's token, in its own variable, and none in Claude's.
    assert_eq!(given.env.get(TOKEN).map(String::as_str), Some(crate::real::TOKEN));
    assert!(!given.env.contains_key("CLAUDE_CODE_OAUTH_TOKEN"), "{:?}", given.env);
    assert!(!given.env.contains_key("CLAUDE_CONFIG_DIR"), "{:?}", given.env);
    // The try records the program and the session it named.
    let plan_run = real.run_of(work, "plan");
    let tries: Vec<&str> = (kept.ran.iter())
        .filter(|ran| ran.run == plan_run)
        .map(|ran| ran.on.program.as_str())
        .collect();
    assert_eq!(tries, [NAME]);
    let said: Vec<&str> = (kept.said_sessions.iter())
        .filter(|said| said.run == plan_run)
        .map(|said| said.id.as_str())
        .collect();
    assert_eq!(said, ["stand-in-1"]);
    // Its cost, which it reports none of, not known.
    let spent = kept.spent[&(plan_run, 1)];
    assert_eq!((spent.took.usd_micros, spent.took.unpriced), (0, true));
}

// A line's next round under a program that names its sessions goes on in the session the program named in the line's
// round before, as the records keep it, and so does every start that goes on in it: a fork at the session's end and a
// keep-warm ping, which refuses every tool. The fork gets its question with the answer location appended and is
// answered by the one result its stream holds. A fork that would begin at an earlier round, which the program cannot,
// is refused, saying so, and runs nothing. Every start has GIT_ALLOW_PROTOCOL=none and the variable the project's
// declaration names. Fails where a session is gone on in under the engine's id, a fork of one message is taken as not
// answered, a fork is run that the program cannot begin there, or a start is given its environment otherwise than
// every other. Two rounds, a fork and a ping: a few seconds.
#[tokio::test]
async fn a_lines_next_round_its_fork_and_its_ping_go_on_in_the_session_the_program_named() {
    let mut real = stand_in();
    let work = real.add().await;
    real.let_on(work);
    let_on_until_finished(&mut real, work, "build").await;
    let plan = start_of(&real, |given| given.stdin.lines().any(|line| line == "# Plan"));
    let build = start_of(&real, |given| given.stdin.lines().any(|line| line == "# Build"));
    assert_eq!(Given::of(&real, plan).after("--resume"), None);
    assert_eq!(Given::of(&real, build).after("--resume"), Some("stand-in-1"));
    let kept = real.work(work);
    let said: Vec<&str> = kept.said_sessions.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(said, ["stand-in-1"], "a session gone on in is named by none");
    let carriers = handing(&real);
    let fork_of = |run: RunId, question: &str| fork_request(&real, work, run, question);
    // The plan's round is an earlier one of the session, which the build went on past.
    let plan_run = real.run_of(work, "plan");
    let earlier = fork_of(plan_run, "Why the plan?");
    let refused = carriers.agents.fork(earlier).await.expect_err("refused");
    assert_eq!(
        refused.why,
        format!(
            "The engine recorded a later attempt for the same session after run {} round 1. \
             The agents' program {NAME} can fork only at the session's end, which is round 1 of run {}.",
            plan_run.0,
            real.run_of(work, "build").0,
        )
    );
    assert!(starts_with(&real, "--fork").is_empty(), "a refused fork runs nothing");
    let at_end = fork_of(real.run_of(work, "build"), "Why the build?");
    let forked = carriers
        .agents
        .fork(at_end)
        .await
        .expect("the fork at the session's end runs");
    assert_eq!(forked.answer.as_deref(), Some(r#"{"fork":"of stand-in-1"}"#));
    // The script records a model call, but neither it nor the work's earlier rounds report its model's price.
    assert_eq!(forked.took.cached_tokens, 1_000);
    assert_eq!((forked.took.usd_micros, forked.took.unpriced), (0, true));
    let [fork] = starts_with(&real, "--fork")[..] else {
        panic!(
            "one fork ran; started and not whole: {:?}",
            unfinished_starts(&calls(&real))
        )
    };
    let forked = Given::of(&real, fork);
    assert_eq!(forked.after("--resume"), Some("stand-in-1"), "{:?}", forked.args);
    assert_eq!(
        forked.stdin,
        "Why the build?\n\nWrite your answer in `outputs.code`. Where you have nothing to point out, say why there. Nothing you ask for under `tools` is run: answer from what you already hold."
    );
    // A keep-warm ping of the line's session.
    let ping = {
        let kept = real.service.driver().work(work).expect("the work");
        service::Ping {
            work,
            flow: Arc::new(real.flow.clone()),
            line: "engineer".to_string(),
            session: 0,
            item: kept.item.clone(),
            kept: Arc::new(kept.work.clone()),
            account: Some(service::Account {
                addition: None,
                name: ACCOUNT.to_string(),
                kind: store::AccountKind::Token,
                program: "claude".to_string(),
            }),
        }
    };
    let (to, mut pinged) = tokio::sync::mpsc::unbounded_channel();
    carriers
        .agents
        .ping(ping, service::PingReply::new(work, "engineer".to_string(), 0, to));
    tokio::time::timeout(Duration::from_secs(20), pinged.recv())
        .await
        .expect("the ping ends")
        .expect("it says how it ended");
    let [ping] = starts_with(&real, "--refuse-tools")[..] else {
        panic!(
            "one ping ran; started and not whole: {:?}",
            unfinished_starts(&calls(&real))
        )
    };
    assert_eq!(Given::of(&real, ping).after("--resume"), Some("stand-in-1"));
    for (n, start) in [(plan, "plan"), (build, "build"), (fork, "fork"), (ping, "ping")] {
        let given = Given::of(&real, n);
        assert_eq!(
            given.env.get("GIT_ALLOW_PROTOCOL").map(String::as_str),
            Some("none"),
            "{start}"
        );
        assert_eq!(
            given.env.get("RUSTUP_AUTO_INSTALL").map(String::as_str),
            Some(DECLARED_VARIABLE),
            "{start}"
        );
        assert_eq!(
            given.env.get(TOKEN).map(String::as_str),
            Some(crate::real::TOKEN),
            "{start}"
        );
    }
}

// The variable a program takes the account's token in is the engine's own, which it gives every start itself, even
// where the program's list of the variables it reads leaves it out: a declaration that names it is refused as one that
// names any of the engine's own, and one that names a variable of no such kind is not. Fails where the list alone
// decides. Microseconds.
#[test]
fn a_declaration_naming_the_variable_of_the_programs_token_is_refused_whether_or_not_the_program_lists_it() {
    let programs: [Arc<dyn program::Program>; 1] = [Arc::new(STAND_IN)];
    let faults = |name: &str| {
        let declared = BTreeMap::from([(name.to_string(), "x".to_string())]);
        carry::cli::environment_faults(&declared, &[], &BTreeMap::new(), &programs)
    };
    let own = faults(TOKEN);
    assert_eq!(own.len(), 1, "{own:?}");
    assert!(
        own[0].contains(&format!(
            "{TOKEN} is the engine's own, which it gives every round itself"
        )),
        "{own:?}"
    );
    assert_eq!(faults("RUSTUP_AUTO_INSTALL"), Vec::<String>::new());
}

// The environment of a start of the program, as the carriers build it for every program alike: the engine's own
// variables, the program's, the project's declared ones, the token in the program's own variable, and last what every
// agent's program has beside the flows, which a declared value cannot change. Fails where the program's environment
// is built in another order than Claude's. Microseconds.
#[test]
fn a_declared_git_protocol_does_not_change_what_every_program_has_beside_the_flows() {
    let settings = carry::Settings::read(include_str!("../../../install.sample.toml"), &crate::real::programs())
        .expect("the sample reads");
    let declared = BTreeMap::from([
        ("GIT_ALLOW_PROTOCOL".to_string(), "file".to_string()),
        ("RUSTUP_AUTO_INSTALL".to_string(), DECLARED_VARIABLE.to_string()),
    ]);
    let refused = beside().refused.environment;
    let env = carry::cli::environment(
        &settings.agents,
        &STAND_IN,
        Path::new("/the"),
        [("PATH".to_string(), "/bin".to_string())],
        &declared,
        &refused,
        &carry::account::Credential::Token(service::Token::new("a token".to_string())),
    );
    let last = |name: &str| env.iter().rev().find(|(n, _)| n == name).map(|(_, v)| v.as_str());
    assert_eq!(last("GIT_ALLOW_PROTOCOL"), Some("none"));
    assert_eq!(last("RUSTUP_AUTO_INSTALL"), Some(DECLARED_VARIABLE));
    assert_eq!(last(TOKEN), Some("a token"));
    assert_eq!(last("CLAUDE_CODE_OAUTH_TOKEN"), None);
    assert_eq!(last("CLAUDE_CONFIG_DIR"), None, "the program reads no directory");
}

// How the owner gets an account's token, as the Settings view says it under the form that adds one, is the sentence of
// the program the account is for, made from its command, and not Claude's. Fails where the carriers make the tokens'
// sentence Claude's whatever the program. Milliseconds.
#[tokio::test]
async fn the_sentence_that_says_how_to_get_an_accounts_token_is_the_program_in_uses() {
    let dir = tempfile::tempdir().expect("a directory");
    let mut settings = carry::Settings::read(include_str!("../../../install.sample.toml"), &crate::real::programs())
        .expect("the sample reads");
    settings.projects.clear();
    let mut table = settings.program_named(claude::NAME).expect("claude's table").clone();
    table.command = "/the/stand-in".to_string();
    table.compact_at = table.compact_at.keys().map(|level| (level.clone(), 50_000)).collect();
    table.warm_minutes = 5;
    settings.agents.programs.insert(NAME.to_string(), table);
    let programs =
        carry::Registry::new(vec![Arc::new(claude::Claude), Arc::new(STAND_IN)], claude::NAME).expect("two programs");
    let carriers = carry::carriers(settings, programs, dir.path(), beside(), &[]).expect("the carriers are made");
    let offered = carriers.account_programs.get();
    let said = (offered.iter())
        .find(|program| program.name == NAME)
        .map(|program| program.adding.as_str());
    assert_eq!(
        said,
        Some("Run `/the/stand-in make-token`, and paste the token it prints.")
    );
    assert_eq!(
        (offered.iter())
            .map(|program| program.name.as_str())
            .collect::<Vec<_>>(),
        ["claude", NAME],
        "an account may be added for every program the settings give a table of"
    );
}

// The owner takes an account added for another program as the one in use while a work goes on: the line's next round
// runs with that program, the engine not starting again. A session holds what its own program kept of it, under that program's id, which no
// other program can go on in: the stand-in knows only the sessions it named itself, as a second program such as Codex
// knows nothing of a session of Claude's command line (#447, section 5). So the line's next round, under the stand-in,
// begins a new session, recorded as begun for the change of program (`Why::Program`), and is not handed the id of the
// session Claude's command line ran; a fork of that session, which could run under no account but the stand-in's, is
// refused, saying which program made it. And every agent
// is refused the command of each agents' program the installation names, not only the one in use, so that no round
// starts a program where nothing counts it (`flow/agents/refused.toml`): the plan's round under Claude's command line
// is refused the stand-in, and the build's round under the stand-in is refused Claude's command line. Fails where a
// line goes on under the new program in the old program's session, or a round is refused only the program in use. Three
// rounds and a fork: a few seconds.
#[tokio::test]
async fn a_line_whose_session_claude_made_begins_a_new_one_under_the_program_taken_into_use_and_each_is_refused_both() {
    let fake = Fake {
        question_first: true,
        ..Fake::default()
    };
    let mut stand_in = String::new();
    let mut real = Real::open_as(On::Trial, fake, None, "true", |before| stand_in = beside_claude(before));
    let claude_command = real.settings.agents.programs[claude::NAME].command.clone();
    let work = real.add().await;
    real.let_on(work);
    // The plan, and the build's first run, which asks the owner, run under Claude's command line.
    real.until(|real| real.waited_question(work).is_some()).await;
    let plan_call = (real.calls().into_iter())
        .find(|call| call.of("Plan"))
        .expect("the plan ran under Claude's command line");
    let refused = format!("Bash({stand_in} *)");
    assert!(
        plan_call.args.iter().any(|arg| arg.contains(&refused)),
        "the round is not refused the stand-in: {:?}",
        plan_call.args
    );
    // The owner adds an account for the stand-in and takes it: the rounds run with the stand-in from now on.
    real.take_account_of("stand-in-tests", NAME);
    real.answer(work);
    // The answer runs the build again, under the stand-in, until that run has finished: its cost, which the stand-in
    // reports none of, has the work wait for the owner, who lets it on.
    let builds = |real: &Real| -> Vec<RunId> {
        (real.work(work).records.started.iter())
            .filter(|s| s.cell.as_str() == "build")
            .map(|s| s.run)
            .collect()
    };
    let again = |real: &Real| {
        let runs = builds(real);
        runs.len() == 2 && real.work(work).records.finished.iter().any(|f| f.run == runs[1])
    };
    while !again(&real) {
        real.until(|real| real.paused(work) || again(real)).await;
        if real.paused(work) {
            real.let_on(work);
        }
    }
    let kept = real.work(work);
    // Each try records the program it ran with: the build's first run Claude's, its second the stand-in's, which said
    // the session it began.
    let runs = builds(&real);
    let programs: Vec<(RunId, usize, &str)> = (kept.ran.iter())
        .filter(|ran| runs.contains(&ran.run))
        .map(|ran| (ran.run, ran.round, ran.on.program.as_str()))
        .collect();
    assert_eq!(programs, [(runs[0], 1, claude::NAME), (runs[1], 1, NAME)]);
    let build_run = runs[1];
    let anew: Vec<&work::Why> = (kept.sessions.iter())
        .filter(|s| s.line == "engineer")
        .map(|s| &s.why)
        .collect();
    assert!(
        anew.contains(&&work::Why::Program {
            was: claude::NAME.to_string()
        }),
        "{anew:?}"
    );
    // The build's second run is the stand-in's one start of the engineer's line: the review is another line's.
    let builds: Vec<usize> = starts(&real)
        .into_iter()
        .filter(|n| !Given::of(&real, *n).stdin.lines().any(|line| line == "# Review"))
        .collect();
    let [build] = builds[..] else {
        let heads: Vec<String> = starts(&real)
            .into_iter()
            .map(|n| {
                Given::of(&real, n)
                    .stdin
                    .lines()
                    .take(3)
                    .collect::<Vec<_>>()
                    .join(" | ")
            })
            .collect();
        panic!(
            "{} starts of the build, not one: {heads:?}; started and not whole: {:?}",
            builds.len(),
            unfinished_starts(&calls(&real))
        )
    };
    let given = Given::of(&real, build);
    assert_eq!(given.after("--resume"), None, "{:?}", given.args);
    let denied = given.all("--deny");
    assert!(denied.contains(&claude_command.as_str()), "{denied:?}");
    assert!(denied.contains(&stand_in.as_str()), "{denied:?}");
    let said = (kept.said_sessions.iter().rev())
        .find(|said| said.run == build_run)
        .map(|said| said.id.clone());
    assert_eq!(said, Some(format!("stand-in-{build}")));
    // The account the plan's round ran under is removed: a fork of the plan's round, in the session Claude's command line
    // made, would run under the account in use, which is the stand-in's, and is refused, saying so.
    let (reply, mut answer) = oneshot::channel();
    real.service
        .take(Message::Account {
            name: ACCOUNT.to_string(),
            change: AccountChange::Remove,
            reply,
        })
        .expect("the loop takes it");
    answer.try_recv().expect("answered").expect("the account is removed");
    let carriers = carry::carriers_keeping(
        real.settings.clone(),
        real.programs.clone(),
        &real.data,
        beside(),
        std::slice::from_ref(&real.flow),
        real.tokens.clone(),
    )
    .expect("the carriers are made");
    let fork = fork_request(&real, work, real.run_of(work, "plan"), "Why the plan?");
    let refused = carriers.agents.fork(fork).await.expect_err("refused");
    assert!(
        refused.why.contains("made by the agents' program claude"),
        "{}",
        refused.why
    );
    assert!(starts_with(&real, "--fork").is_empty(), "a refused fork runs nothing");
}

/// The loop with the program that signs in by a login directory, `plan` the account of one the owner has signed in in,
/// added and taken, the keychain made with the program's login directories; the fake answering as given.
fn signed_in_as_plan(fake: Fake) -> (Real, Arc<carry::account::Logins>) {
    let mut command = String::new();
    let mut real = Real::with_no_account_as(On::Trial, fake, None, "true", |before| {
        command = beside_claude(before);
        *before.programs =
            carry::Registry::new(vec![Arc::new(claude::Claude), Arc::new(SIGNED)], claude::NAME).expect("two programs");
        let table = (before.settings.agents.programs.get_mut(NAME)).expect("the stand-in's table");
        table.prices = ["small", "large"].map(|model| (model.to_string(), PRICES)).into();
    });
    let program: Arc<dyn program::Program> = Arc::new(SIGNED);
    let logins = carry::account::Logins::new(&real.data, &program, &command).expect("the program has logins");
    let keychain = carry::keychain::Keychain::new(Path::new("/bin/sh"), &uuid::Uuid::nil())
        .with_logins_of(NAME, Some(logins.clone()));
    real.keeper = Some(Arc::new(keychain));
    real.restart();
    // The owner has signed in in the directory the page's command makes, and adds the account and takes it.
    logins.prepare("plan").expect("its directory is made");
    std::fs::write(logins.dir("plan").join("auth.json"), "{}").expect("the sign-in is written");
    let added = AccountChange::Add {
        kind: store::AccountKind::Login,
        program: NAME.to_string(),
        heard: None,
    };
    for change in [added, AccountChange::Take] {
        let (reply, mut answer) = oneshot::channel();
        let account = Message::Account {
            name: "plan".to_string(),
            change,
            reply,
        };
        real.service.take(account).expect("the loop takes it");
        answer.try_recv().expect("answered").expect("the account is changed");
    }
    (real, logins)
}

// A round under an account of a login directory, through the loop and the carriers, with the keychain made with the
// program's login directories: every start of the work is given the account's own directory as the program's directory
// and none of the token's variable, each try records the directory it ran in, the directory is held while a start runs
// in it, so that the account cannot be removed under the round (the program is held at its first call until the test
// lets it go), and let go of once the work has ended, so that the account can be removed. The program's `sessions` are
// linked to the engine's. Fails where a login account is run in the engine's directory or under a token, the try
// records the engine's directory, the directory is not held while a start runs in it, or it is held after its rounds.
// Three rounds of the stand-in, with git: about 180 ms in the CI's own times.
#[tokio::test]
async fn a_round_under_an_account_of_a_login_runs_in_its_directory_records_it_holds_it_and_lets_it_go_as_it_ends() {
    let (mut real, logins) = signed_in_as_plan(Fake::default());
    std::fs::write(calls(&real).join("hold"), "").expect("the script is told to hold");
    let work = real.add().await;
    real.let_on(work);
    // The held program says nothing more to the loop, so the loop is taken from for a few milliseconds at a time until
    // the program has begun (taking only the messages the loop is sent would wait for one that never comes).
    let held = calls(&real).join("1.held");
    for _ in 0..500 {
        if held.exists() {
            break;
        }
        let _ = tokio::time::timeout(Duration::from_millis(20), real.until(|_| held.exists())).await;
    }
    assert!(held.exists(), "the program did not begin");
    let removed = logins.remove("plan");
    let stays = logins.dir("plan").join("auth.json").exists();
    // The round is let go before the answers are judged, so that a wrong one does not leave it held.
    std::fs::write(calls(&real).join("go"), "").expect("the script is let go");
    assert_eq!(
        removed,
        Err("the login directory of plan is in use by a round".to_string())
    );
    assert!(stays, "the directory stays");
    real.until(|real| ended(&real.decision(work))).await;
    // Each of the flow's three rounds starts the program at least once.
    let starts = starts(&real);
    assert!(
        starts.len() >= 3,
        "{starts:?} starts of the program; started and not whole: {:?}",
        unfinished_starts(&calls(&real))
    );
    let login = logins.dir("plan").display().to_string();
    for n in starts {
        let env = Given::of(&real, n).env;
        assert_eq!(
            env.get(HOME),
            Some(&login),
            "start {n} runs in the account's directory: {env:?}"
        );
        assert!(!env.contains_key(TOKEN), "start {n} is given no token: {env:?}");
    }
    let kept = real.work(work);
    assert!(!kept.ran.is_empty());
    for ran in &kept.ran {
        assert_eq!(
            (ran.on.account.as_deref(), ran.on.directory.as_deref()),
            (Some("plan"), Some(login.as_str())),
            "the try records the account by its name and its own directory"
        );
    }
    assert_eq!(
        std::fs::read_link(logins.dir("plan").join("sessions")).expect("the sessions are linked"),
        real.data.join("profile").join("sessions"),
        "its sessions are the engine's"
    );
    assert_eq!(
        logins.remove("plan"),
        Ok(()),
        "no start of the work holds the directory once it has ended"
    );
}

// The directory of an account of a login is gone, as when it was taken away by hand: the round does not run the
// program, and fails as a command line that cannot run, saying to sign in again. Fails where the program is run
// without its directory, or the failure says a token could not be read. About 80 ms in the CI's own times: git and the
// loop, no start of the program.
#[tokio::test]
async fn a_round_under_a_login_whose_directory_is_gone_fails_saying_to_sign_in_again_and_runs_nothing() {
    let (mut real, logins) = signed_in_as_plan(Fake::default());
    logins.remove("plan").expect("no round runs in it");
    let work = real.add().await;
    real.let_on(work);
    real.until(|real| (real.work(work).back.values()).any(|back| matches!(&**back, Back::Failed { .. })))
        .await;
    let kept = real.work(work);
    let failed = (kept.back.values()).find_map(|back| match &**back {
        Back::Failed { why, failure, .. } => Some((why.clone(), *failure)),
        _ => None,
    });
    let (why, failure) = failed.expect("the round failed");
    assert_eq!(failure, decide::run::Failure::CannotRun);
    assert!(
        why.contains("the login directory of plan is gone: sign the program in again"),
        "{why}"
    );
    assert!(!calls(&real).join("1.start").exists(), "the program was run");
}

// A call made under an account of a program that says nothing of its usage in its stream and has a start of its own to
// read it makes the loop read the usage by that start while the try is still running, and keeps what it said under the
// account: the program is held after its first call and a line printed after it, and the usage is read and kept before
// it is let go. Fails where the carrier asks for the read only once the try has ended (nothing is read while the program
// is held), or where what the start printed is not kept under the account. About a second, with git; no other test holds
// that the read follows a call and not the end of the try, the loop's test of the spacing being given the ask by hand.
#[tokio::test]
async fn a_call_made_under_an_account_of_a_program_with_a_start_to_read_its_usage_has_it_read_while_the_try_runs() {
    let mut real = reading();
    std::fs::write(calls(&real).join("hold"), "").expect("the script is told to hold");
    let work = real.add().await;
    real.let_on(work);
    let kept = |real: &Real| (real.service.driver().usage().of(ACCOUNT)).and_then(|usage| usage.seen.clone());
    // The held program says nothing more to the loop but what its call makes the carrier ask, so the loop is taken from
    // for a few milliseconds at a time until the usage is kept (taking only the messages the loop is sent would wait for
    // one that never comes).
    for _ in 0..500 {
        if kept(&real).is_some() {
            break;
        }
        let _ = tokio::time::timeout(Duration::from_millis(20), real.until(|real| kept(real).is_some())).await;
    }
    let seen = kept(&real);
    let plan_ended = real.finished(work).iter().any(|c| c == "plan");
    // The round is let go before the answers are judged, so that a wrong one does not leave it held.
    std::fs::write(calls(&real).join("go"), "").expect("the script is let go");
    let Some((_, driver::Said::Windows(windows))) = seen else {
        panic!("the usage was not read while the try was held: {seen:?}");
    };
    assert!(
        !plan_ended,
        "the plan's round was still under way as the usage was read"
    );
    let shares: Vec<(&str, Option<f64>)> = windows.iter().map(|w| (w.name.as_str(), w.utilization)).collect();
    assert_eq!(shares, [("week", Some(USED_OF_WEEK))]);
    let_on_until_finished(&mut real, work, "plan").await;
}

/// Whether a stream the carrier keeps of a start of the program holds its return already: of a try where `fork` is not
/// set, of a fork where it is. The carrier writes each line of the stream as it takes it, after the lines the hook
/// appended before it, so a call appended once this holds is taken only where the start has ended.
fn stream_has_returned(real: &Real, fork: bool) -> bool {
    let Ok(works) = std::fs::read_dir(real.data.join(carry::ROUNDS)) else {
        return false;
    };
    (works.filter_map(Result::ok))
        .flat_map(|work| {
            std::fs::read_dir(work.path())
                .into_iter()
                .flatten()
                .filter_map(Result::ok)
        })
        .filter(|file| {
            let name = file.file_name().to_string_lossy().to_string();
            name.ends_with(".stream.jsonl") && name.contains(".fork.") == fork
        })
        .any(|file| {
            std::fs::read_to_string(file.path()).is_ok_and(|text| text.lines().any(|l| l.starts_with(r#"{"return""#)))
        })
}

// The call a try's program makes after its last line, whose line the hook appends once the carrier has taken that line, is
// taken as the program ends, and has the account's usage read too: no line of the program comes after it to ask for it. The
// first start prints its last line and waits, the carrier takes it, and the call is made as the start is let go; no other
// start makes a call before then, so only the asking as the try ends can read the usage. Fails where the try asks for the
// read only as lines come (the usage is never read), or where the call is made before the last line. About a second, with
// git; no other test holds the asking after the program's last line.
#[tokio::test]
async fn a_call_the_hook_appended_after_the_programs_last_line_has_its_usage_read_as_the_try_ends() {
    let mut real = reading();
    for flag in ["silent", "late"] {
        std::fs::write(calls(&real).join(flag), "").expect("the script is told to call after its last line only");
    }
    let work = real.add().await;
    real.let_on(work);
    let kept = |real: &Real| (real.service.driver().usage().of(ACCOUNT)).and_then(|usage| usage.seen.clone());
    let printed = calls(&real).join("1.printed");
    let ready = |real: &Real| printed.exists() && stream_has_returned(real, false);
    for _ in 0..500 {
        if ready(&real) {
            break;
        }
        let _ = tokio::time::timeout(Duration::from_millis(20), real.until(|real| ready(real))).await;
    }
    let before = (ready(&real), kept(&real));
    // Only the first start is let go: the rounds after it wait with no call made.
    std::fs::write(calls(&real).join("1.released"), "").expect("the first start is let go");
    for _ in 0..500 {
        if kept(&real).is_some() {
            break;
        }
        let _ = tokio::time::timeout(Duration::from_millis(20), real.until(|real| kept(real).is_some())).await;
    }
    let seen = kept(&real);
    // The rounds are let go before the answers are judged, so that a wrong one does not leave them held.
    std::fs::write(calls(&real).join("released"), "").expect("the script is let go");
    assert_eq!(
        before,
        (true, None),
        "the last line was taken, and no call had come with it"
    );
    let Some((_, driver::Said::Windows(windows))) = seen else {
        panic!("the usage was not read as the try ended: {seen:?}");
    };
    let shares: Vec<(&str, Option<f64>)> = windows.iter().map(|w| (w.name.as_str(), w.utilization)).collect();
    assert_eq!(shares, [("week", Some(USED_OF_WEEK))]);
    let_on_until_finished(&mut real, work, "plan").await;
}

/// Gives the loop what a fork says to it as it comes (that it began, which it waits to have recorded) and keeps, in order, the
/// accounts whose usage it says is due, until `done` says so or ten seconds have passed.
async fn hear_fork(
    real: &mut Real,
    told: &mut tokio::sync::mpsc::UnboundedReceiver<Message>,
    due: &mut Vec<String>,
    done: impl Fn(&Real, &[String]) -> bool,
) {
    for _ in 0..500 {
        while let Ok(message) = told.try_recv() {
            match message {
                Message::UsageDue { account } => due.push(account),
                other => real.take(other),
            }
        }
        if done(real, due) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

// A fork under an account of a program that says nothing of its usage in its stream and has a start of its own to read it
// has the account's usage asked for as each call comes, while the fork is still running, and again for a call made after
// its last line, which no line follows: the loop is told, by the way a fork says things to it, that the usage is due, once
// for each. The fork's program is held after its first call and a line printed after it; let go, it prints its last line and
// waits, the carrier takes that line, and its second call is made as it is let go again. Fails where a fork asks for no
// read, asks under another account than the one it runs under, asks only once it has ended (the first never comes while it
// is held), or asks for the call after its last line not at all (the second never comes). A work to its build and one fork
// of its session: a few seconds.
#[tokio::test]
async fn a_fork_under_an_account_of_a_program_with_a_start_to_read_its_usage_has_it_asked_for_as_each_call_comes_and_as_it_ends()
 {
    let mut real = reading();
    let work = real.add().await;
    real.let_on(work);
    let_on_until_finished(&mut real, work, "build").await;
    for flag in ["hold", "late"] {
        std::fs::write(calls(&real).join(flag), "").expect("the script is told to hold and to call late");
    }
    let (to, mut told) = tokio::sync::mpsc::unbounded_channel();
    let build = real.run_of(work, "build");
    let request = service::Fork {
        teller: service::ForkTeller::new(work, to),
        ..fork_request(&real, work, build, "Why the build?")
    };
    let carriers = handing(&real);
    let fork = tokio::spawn(async move { carriers.agents.fork(request).await });
    let mut due = Vec::new();
    // The first call, while the fork is held.
    hear_fork(&mut real, &mut told, &mut due, |_, due| !due.is_empty()).await;
    let held = (due.len(), fork.is_finished());
    // Let go, the fork prints its last line and waits with its second call not made: nothing more is asked for.
    std::fs::write(calls(&real).join("go"), "").expect("the fork is let go");
    hear_fork(&mut real, &mut told, &mut due, |real, _| {
        stream_has_returned(real, true)
    })
    .await;
    let printed = (due.len(), fork.is_finished(), stream_has_returned(&real, true));
    // The second call is made as it ends.
    std::fs::write(calls(&real).join("released"), "").expect("the fork is let go again");
    hear_fork(&mut real, &mut told, &mut due, |_, due| due.len() >= 2).await;
    // What the fork answers is not this test's: its second call came after its result, which belongs to no message.
    let ended = fork.await.expect("the fork's task ends");
    assert_eq!(held, (1, false), "the first call was asked for while the fork was held");
    assert_eq!(
        printed,
        (1, false, true),
        "the last line was taken, and nothing was asked for with it"
    );
    assert_eq!(
        due,
        [ACCOUNT, ACCOUNT],
        "the usage of the account the fork ran under was asked for twice"
    );
    drop(ended);
}
