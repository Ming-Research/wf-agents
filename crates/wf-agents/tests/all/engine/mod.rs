//! `wf-agents run` and the commands that talk to it, each run as the command: the engine runs the trial flow (the
//! service crate's `tests/trial/flow`), or the flows the repository defines, with a script whose rounds take no time,
//! over a data directory of its own. The tests are kept in modules by subject, so that a new test goes into the module
//! of what it tests.

mod actors;
mod changing;
mod delivering;
mod failing;
mod forking;
mod items;
mod observing;
mod pulling;
mod remarking;
mod running;
mod signals;
mod stamped;
mod starting;
mod studying;
mod talking;
mod waiting;

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStderr, Command, Output, Stdio};
use std::time::{Duration, Instant};

/// Whether this is a time as the engine's log writes it: `2026-12-03T08:15:43Z`.
pub fn is_time(text: &str) -> bool {
    let shape = "dddd-dd-ddTdd:dd:ddZ";
    text.len() == shape.len()
        && (text.chars().zip(shape.chars())).all(|(got, want)| match want {
            'd' => got.is_ascii_digit(),
            _ => got == want,
        })
}

/// What the engine's log says, with the time each line begins with taken off: lines that begin with none are as they are.
pub fn unstamped(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes)
        .split_inclusive('\n')
        .map(|line| match line.split_once(' ') {
            Some((time, rest)) if is_time(time) => rest,
            _ => line,
        })
        .collect()
}

/// How long to wait before the next look at what the engine does, after `looks` looks: a millisecond at first, as most
/// of what a test waits for comes within milliseconds of the command before, doubled at each look up to 20 ms, so that
/// the looks, each a start of the command, leave the processor to the engine when it takes longer.
fn pause(looks: u32) -> Duration {
    Duration::from_millis((1u64 << looks.min(5)).min(20))
}

/// The trial flow.
pub fn trial() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../service/tests/trial/flow")
}

/// The flow the homes of the items run on, which the engine runs beside the trial flow, so that an item has a home to
/// stand under: an item that only delivers, a root of the tree, added with `--root`, as only an item of a flow that
/// says its items stand at a root (`root = true`) may be. It stands beside the trial flow (the service crate's
/// `tests/trial/home`): the repository's flow whose items stand at a root, the architect's, runs agents and never ends.
pub fn home_flow() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../service/tests/trial/home")
}

/// The flow of the homes under the root of a project, which the engine runs beside the others: the repository's flow of
/// a deliverable item, whose items stand under an item, as a project has one root.
pub fn deliver_flow() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../flow/deliver")
}

/// What `list` says first of an engine that has no item open in the running scope, as an engine just started has none.
pub const STOPPED: &str =
    "Stopped: no item is open, so nothing runs until `wf-agents open` opens one; slots held: script 0 of 2.";

/// What `list` says first of an engine whose running scope has #3 open alone, the item a test adds first, with no slot
/// held.
pub const RUNNING_3: &str = "Running in part: open are #3 and what they depend on; slots held: script 0 of 2.";

/// What `list` says of the root of the project when `homes` homes stand under it, each the home of an item a test added
/// ([`Engine::home`]): the homes are #2, #4 and so on. The homes stay out of the running scope, as a test opens only
/// the items it runs, so the root waits for them as long as it stands. No line break ends it.
pub fn root_waits(homes: u64) -> String {
    let numbers: Vec<String> = (1..=homes).map(|n| format!("#{}", 2 * n)).collect();
    let after = numbers.join(", ");
    let waits = match numbers.as_slice() {
        [rest @ .., last] if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => after.clone(),
    };
    format!(
        "#1 (project script) \"Home\" at level 1, W1 on home, after {after}: waits at V1 for the items it depends on to \
         end: {waits}"
    )
}

/// What `list` says of the home of this item, which is the item before it, while the item has not merged: the home waits
/// for it. No line break ends it.
pub fn home_waits(item: u64) -> String {
    let home = item - 1;
    format!(
        "#{home} (project script) \"Home\" at level 1, W{home} on deliver, after #{item}: waits at V1 for the items it \
         depends on to end: #{item}"
    )
}

/// What `list` says of the home of this item, which is the item before it, once the item has ended:
/// nothing holds the home but that it is outside the running scope. No line break ends it.
pub fn home_left(item: u64) -> String {
    let home = item - 1;
    format!(
        "#{home} (project script) \"Home\" at level 1, W{home} on deliver, after #{item}: not started, out of scope \
         at V1"
    )
}

/// A script for the trial flow whose rounds and tools take no time: the plan's first three rounds are sent back, so
/// that its run reaches its limit of returns and waits for the owner, the build asks for the CI, and the review is
/// content at once. A test waits for what the engine does, never for a time (`docs/fast-checks.md`, principle 10).
pub const SCRIPT: &str = r#"
[took]
ms = 0

[tools.ci]
answer = "Every check passed."
ms = 0

[[flows.trial.rounds]]
cell = "plan"
dealt_with = []
hands_in = [{ block = "plan" }]

[[flows.trial.rounds]]
cell = "plan"
round = 2
dealt_with = []
hands_in = [{ block = "plan" }]

[[flows.trial.rounds]]
cell = "plan"
round = 3
dealt_with = []
hands_in = [{ block = "plan" }]

[[flows.trial.rounds]]
cell = "build"
asks = [{ tool = "ci", input = "the work's branch" }]

[[flows.trial.rounds]]
cell = "review"
hands_in = [{ block = "verdict", value = "yes" }]
"#;

/// A data directory and a script beside it.
pub struct Place {
    pub dir: tempfile::TempDir,
}

impl Place {
    pub fn new(script: &str) -> Place {
        let dir = tempfile::tempdir().expect("a directory");
        std::fs::create_dir(dir.path().join("data")).expect("the data directory is made");
        std::fs::write(dir.path().join("script.toml"), script).expect("the script is written");
        Place { dir }
    }

    pub fn data(&self) -> PathBuf {
        self.dir.path().join("data")
    }

    pub fn script(&self) -> PathBuf {
        self.dir.path().join("script.toml")
    }
}

/// `wf-agents run` on the trial flow, on any free port.
pub fn run(data: &Path, script: &Path) -> Command {
    run_on(data, &trial(), script, 0)
}

/// `wf-agents run` on this flow, the flows of the homes and this port, with no word of whether the data directory's
/// store is made.
pub fn run_plain_on(data: &Path, flow: &Path, script: &Path, port: u16) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_wf-agents"));
    command
        .arg("run")
        .arg("--data")
        .arg(data)
        .arg("--flow")
        .arg(flow)
        .arg("--flow")
        .arg(home_flow())
        .arg("--flow")
        .arg(deliver_flow())
        .arg("--script")
        .arg(script);
    command.args(["--port", &port.to_string()]);
    command
}

/// `wf-agents run` on this flow and port, making the data directory's store where it holds none.
pub fn run_on(data: &Path, flow: &Path, script: &Path, port: u16) -> Command {
    let mut command = run_plain_on(data, flow, script, port);
    if !data.join("store.sqlite").exists() {
        command.arg("--new");
    }
    command
}

/// A line of a list without what it ends with that changes from one run to the next: when something last happened to
/// the work, which the list says by how long ago.
pub fn plain_line(line: &str) -> &str {
    if let Some(cut) = line.strip_suffix(" (nothing has happened yet)") {
        return cut;
    }
    match line.rfind(" (last happened ") {
        Some(at) if line.ends_with(" ago)") => &line[..at],
        _ => line,
    }
}

/// Every line of a text, as [`plain_line`] gives it.
pub fn plain(text: &str) -> String {
    // The line that says which program the engine runs and since when changes with the build and the start.
    let lines: Vec<&str> = (text.lines())
        .filter(|line| !line.starts_with("Runs wf-agents "))
        .map(plain_line)
        .collect();
    let end = if text.ends_with('\n') { "\n" } else { "" };
    format!("{}{end}", lines.join("\n"))
}

/// The launches the data directory's store holds, each with how it ended and why: none where it has no end. Read from the
/// store's file once the engine has ended.
pub fn launches(data: &Path) -> Vec<(i64, Option<String>, Option<String>)> {
    let db = rusqlite::Connection::open(data.join("store.sqlite")).expect("the store opens");
    let mut query = db
        .prepare("SELECT l.n, e.how, e.why FROM launches l LEFT JOIN launch_ends e ON e.launch = l.n ORDER BY l.n")
        .expect("the query is made");
    query
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .expect("the rows are read")
        .collect::<Result<_, _>>()
        .expect("the rows are read")
}

/// A running engine, stopped when it is dropped.
pub struct Engine {
    child: Child,
    pub port: u16,
    /// What the engine's log said from its first line to the one that says where it serves, as it was written.
    pub said_as_it_started: String,
    /// The rest of the engine's log, kept open so that a line it writes later reaches a reader.
    _output: BufReader<ChildStderr>,
    /// The number of the root of the project `script`, once a test has added it or found it ([`Engine::home`]).
    root: std::cell::RefCell<Option<String>>,
}

impl Engine {
    /// Starts the engine on the place's data directory and script, and waits until it serves.
    pub fn start(place: &Place) -> Engine {
        Engine::start_with(run(&place.data(), &place.script()))
    }

    /// Starts the engine with this command, and waits until it serves.
    pub fn start_with(mut command: Command) -> Engine {
        let mut child = command
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the engine starts");
        let mut log = BufReader::new(child.stderr.take().expect("the engine's log"));
        // The engine says where it serves in its log, after what it says as it starts.
        let mut said = String::new();
        let port = loop {
            let mut line = String::new();
            let read = log.read_line(&mut line).expect("a line of the engine's log");
            said.push_str(&line);
            let port = (unstamped(line.as_bytes())
                .trim()
                .strip_prefix("The owner's pages are at http://127.0.0.1:"))
            .and_then(|rest| rest.strip_suffix("/#/works"))
            .and_then(|port| port.parse().ok());
            if let Some(port) = port {
                break port;
            }
            if read == 0 {
                let _ = child.kill();
                panic!("the engine did not say where it serves; it said {said:?}");
            }
        };
        Engine {
            child,
            port,
            said_as_it_started: said,
            _output: log,
            root: std::cell::RefCell::new(None),
        }
    }

    /// Sends the engine's process this signal.
    pub fn signal(&self, signal: rustix::process::Signal) {
        let id = i32::try_from(self.child.id()).expect("a process number fits");
        let pid = rustix::process::Pid::from_raw(id).expect("the engine's process has a number");
        rustix::process::kill_process(pid, signal).expect("the signal is sent");
    }

    /// The next line the engine's log gives, as it was written; empty where the log ended.
    pub fn log_line(&mut self) -> String {
        let mut line = String::new();
        self._output.read_line(&mut line).expect("a line of the engine's log");
        line
    }

    /// Waits for the engine to end by itself, as a stop ends it, and gives how it ended; fails after ten seconds.
    pub fn ended(&mut self) -> std::process::ExitStatus {
        let start = Instant::now();
        let mut looks = 0;
        loop {
            if let Some(status) = self.child.try_wait().expect("the engine is waited for") {
                return status;
            }
            assert!(start.elapsed() < Duration::from_secs(10), "the engine did not end");
            std::thread::sleep(pause(looks));
            looks += 1;
        }
    }

    /// The number of the root of the project `script`: the one this engine added, or the item of the project on the flow
    /// `home` that a list of the engine's works gives, where an earlier run of the engine on the same data added it;
    /// none where the project has none.
    fn root(&self) -> Option<String> {
        if let Some(root) = self.root.borrow().clone() {
            return Some(root);
        }
        let listed = self.says(&["list"]);
        let root = (listed.lines())
            .find(|line| line.contains("(project script)") && line.contains(" on home"))
            .and_then(|line| line.strip_prefix('#'))
            .and_then(|line| line.split_once(' '))
            .map(|(number, _)| number.to_string());
        *self.root.borrow_mut() = root.clone();
        root
    }

    /// Adds an item of the project `script` that no item is to wait for, as the command says, and gives its number: the
    /// owner follows what the command line adds, which a home is no item of to follow.
    fn add_home(&self, args: &[&str]) -> String {
        let said = self.says(args);
        let number = said
            .strip_prefix("Added item #")
            .and_then(|rest| rest.split_once(' '))
            .map(|(number, _)| number.to_string());
        let number = number.unwrap_or_else(|| panic!("the home is added: {said}"));
        self.says(&["unfollow", &number, "--why", "A home is no item to follow."]);
        number
    }

    /// Adds the home an item is to stand under, which waits for the item, and gives its number: the item is added next,
    /// `--under` this, so that its number is the home's and one, and so is its work's. The home is an item of its own
    /// under the root of the project, which is added first, with `--root`, where the project has none, as a project has
    /// one root.
    pub fn home(&self) -> String {
        let root = match self.root() {
            Some(root) => root,
            None => {
                let root = self.add_home(&[
                    "add",
                    "--title",
                    "Home",
                    "--flow",
                    "home",
                    "--project",
                    "script",
                    "--root",
                ]);
                *self.root.borrow_mut() = Some(root.clone());
                root
            }
        };
        self.add_home(&[
            "add",
            "--title",
            "Home",
            "--flow",
            "deliver",
            "--project",
            "script",
            "--under",
            &root,
        ])
    }

    /// Adds an item under a home of its own, as the command says, and what the command says of the item.
    pub fn add(&self, args: &[&str]) -> String {
        let home = self.home();
        let mut args = args.to_vec();
        args.extend(["--under", &home]);
        self.says(&args)
    }

    /// Runs a command against the engine, in the session named `session`, which the engine keeps of what the command
    /// does to an item or a work; none, a command run with no session named.
    pub fn command_in(&self, session: Option<&str>, args: &[&str]) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_wf-agents"));
        command.args(args).args(["--port", &self.port.to_string()]);
        // Tests run by an agent's program would otherwise hand on what refuses it these commands.
        command.env_remove("WF_AGENTS_AGENT");
        match session {
            Some(name) => command.env("WF_AGENTS_SESSION", name),
            // The environment of the test may name a session of its own, which a command run with none must not have.
            None => command.env_remove("WF_AGENTS_SESSION"),
        };
        command.output().expect("the command runs")
    }

    /// Runs a command against the engine, in the session the tests name `architect`.
    pub fn command(&self, args: &[&str]) -> Output {
        self.command_in(Some("architect"), args)
    }

    /// What a command that succeeds prints.
    pub fn says(&self, args: &[&str]) -> String {
        let out = self.command(args);
        assert!(
            out.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).expect("the output is text")
    }

    /// What a command that fails says on its error stream.
    pub fn refuses(&self, args: &[&str]) -> String {
        let out = self.command(args);
        assert!(
            !out.status.success(),
            "{args:?} succeeded: {}",
            String::from_utf8_lossy(&out.stdout)
        );
        String::from_utf8(out.stderr).expect("the output is text")
    }

    /// Runs the command until what it prints has a line that `wanted` takes, and gives that line.
    pub fn until(&self, args: &[&str], wanted: impl Fn(&str) -> bool) -> String {
        let start = Instant::now();
        let mut looks = 0;
        loop {
            let said = self.says(args);
            if let Some(line) = said.lines().find(|line| wanted(line)) {
                return line.to_string();
            }
            assert!(
                start.elapsed() < Duration::from_secs(30),
                "{args:?} never said it: {said}"
            );
            std::thread::sleep(pause(looks));
            looks += 1;
        }
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
