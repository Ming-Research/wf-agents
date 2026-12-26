//! The loop with the real carriers, in a git repository made for each test, with a fake of the `claude` command line:
//! a shell script that keeps what it was given and prints a return, in the form it is given, that deals with what its
//! message says ran it and writes the outputs of the cell its message names. The flows are the trial flow
//! (`crates/service/tests/trial/flow`), whose agents ask and judge, `flow` here, which has the acts of an engineer's
//! work, the deliver flow as the repository defines it (`flow/deliver`), whose one cell is the act that delivers a
//! deliverable item, the study flow (`flow/study`), which ends with a conclusion, and `follows` here, whose work
//! follows main with no branch; the build of each may ask for the tool `query`, which the tests answer themselves, and
//! may ask the owner a question it waits for. What is written beside the flows is this repository's (`flow/`).
//!
//! The tests are kept in modules by subject, so that a new test goes into the module of what it tests.

mod accounts;
mod budget;
mod catching_up;
mod declared;
mod delivering;
mod expected;
mod failing;
mod following;
mod fork_streams;
mod forms;
mod going;
mod head;
mod isolated_reading;
mod item_text;
mod left;
mod levels;
mod login;
mod looking;
mod permissions;
mod program;
mod projects;
mod protected;
mod pushing;
mod putting;
mod query;
mod reading;
mod repository;
mod results;
mod sessions;
mod stand_in_record;
mod stopping;
mod studying;
mod taking;
mod testing;
mod tree;
mod uncommitted;
mod under_way;
mod unreadable;

use std::collections::BTreeSet;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use carry::git::{self, Place};
use carry::settings::{Agents, Engine, Identity, Items, Level, Owner, Project};
use carry::{Settings, session};
use decide::{Decision, Pauser, RunId};
use driver::{FirstWrite, NewItem};
use engine::Event;
use flow::{Compiled, Has};
use service::{
    AccountChange, Act, CallReply, Clock, Inbox, Message, Round, RoundReply, Rounds, Service, SystemClock, ToolCall,
    Tools,
};
use store::{ItemNumber, Store, WorkNumber};
use tokio::sync::oneshot;
use work::{TextKey, TextSource, Time, Work};

pub use repository::{DECLARED_VARIABLE, PROJECT_FILES, made_repository};

/// The file of the project's expected values that the build of [`Fake::build_changes_expected_values`] commits.
pub const EXPECTED_FILE: &str = "crates/carry/tests/fixtures/the-value.txt";

/// How the fake command line answers.
pub struct Fake {
    /// What every call says it spent since the one before it, in dollars, as JSON; the session's total it also says is
    /// the sum of what its calls spent.
    pub cost: &'static str,
    /// Whether its first call fails, saying the prompt is too long, which pauses the work.
    pub fail_first: bool,
    /// Whether its first call prints a result that is an error, the service's safety check having flagged the
    /// message, the session having cost and spent tokens by then, and exits with 1.
    pub flag_first: bool,
    /// Whether its first call prints a result that is an error, as when it ran out of retries of its structured
    /// return, the session having cost eighty cents by then, and exits with 1.
    pub error_first: bool,
    /// Whether its first call crashes after one call to Opus 5.5, of 100 tokens sent, 1,000 read from the cache and 10
    /// back, printing no result, and exits with 1.
    pub crashes_first: bool,
    /// Whether every call makes one call to Opus 5.5, of 100 tokens sent, 1,000 read from the cache and 10 back, and
    /// prints a result that leaves out what the program spent since the result before it.
    pub omits_cost: bool,
    /// Whether the build asks for the query of the check in its first run, and its run entered for the result, going
    /// on in the session, is told the first time that the session is not found.
    pub lose_session: bool,
    /// With `lose_session`, whether the call told that the session is not found says so as version 2.1.327 does: in
    /// a result naming the session it was to go on in, the one line it prints, with nothing on its standard error.
    pub lose_in_result: bool,
    /// Whether the build asks the owner in its first run a question it waits for, and for the query of the check in
    /// the run entered for the answer, before it hands in; with `lose_session`, its last run is the one told the
    /// session is not found.
    pub question_first: bool,
    /// The plan asks without waiting, then commits the chosen greeting when the owner changes the choice.
    pub plan_asks: bool,
    /// The plan commits and explains an expected value when the owner speaks to it.
    pub plan_changes_expected: bool,
    /// The plan gives another reason for its change of the guide when the owner speaks to it, and commits nothing.
    pub plan_corrects_guide: bool,
    /// The plan, once, commits a change of the guide with its reply to the owner, saying why only in a round told its
    /// return was sent back for it.
    pub plan_rewrites_guide: bool,
    /// How many seconds the plan's first call sleeps before it answers.
    pub plan_sleeps: u32,
    /// How many seconds the plan's first call sleeps once it has said, as its stream begins, that it took its message
    /// in, and has made one call to the model, its start and its whole message printed, before it answers.
    pub plan_sleeps_once_begun: u32,
    /// Whether the plan's first call says, as its stream begins, that it took its message in and made one call to the
    /// model, as with `plan_sleeps_once_begun` but sleeping nothing; and, once it has printed its result, holds until
    /// the test lets it go ([`Real::let_the_plan_go`]).
    pub plan_holds_once_returned: bool,
    /// Whether the plan's first call, once it has made one call to the model, says twice that a call is tried again,
    /// holds until the test lets the model go on ([`Real::let_the_model_go_on`]), begins another call, and holds until
    /// the test lets it go ([`Real::let_the_plan_go`]).
    pub plan_retries_once_begun: bool,
    /// How many seconds the plan's first call sleeps once it has printed its result, before it ends.
    pub plan_sleeps_once_returned: u32,
    /// How many seconds the plan's first call sleeps once it has said, as its stream begins, that it took its message
    /// in, and has written its return, which the command line took, without printing its result, before it answers.
    pub plan_sleeps_once_it_wrote_its_return: u32,
    /// How many seconds the build's first call sleeps once it has said, as its stream begins, that it took its message
    /// in, made one call to the model and committed a file of the design tree, before it answers.
    pub build_sleeps_once_committed: u32,
    /// How many seconds the build's first call sleeps once it has said, as its stream begins, that it took its message
    /// in, made one call to the model, and had its hook give it what the owner said to it, as the hook the command line
    /// was given for each use of a tool does, before it answers.
    pub build_hears_once_begun: u32,
    /// Whether the plan's first call starts a process that runs on in its group, its output sent elsewhere, before it
    /// answers and ends, writing the process's number in `left_running` beside the calls.
    pub plan_leaves_running: bool,
    /// How the process the plan's first call leaves running behaves, where it leaves one.
    pub plan_leftover: Leftover,
    /// The context every call ends with, in tokens, as the prompt of its one call to the model; none where the result
    /// says no call.
    pub context: Option<u64>,
    /// Whether every call compacts its session once: it runs the hook the command line was given for a compaction,
    /// keeping what the hook printed in `<n>.again`.
    pub compacts: bool,
    /// Whether its first call prints a stream in which it refused every attempt at the return, the last writing the
    /// plan's hand-ins as a string, gave up on the return, and exits with 1.
    pub refuses_first: bool,
    /// Whether the plan, once, commits a line to the project's guide in the worktree, as a work's own change of it
    /// would, saying why in its return.
    pub plan_edits_guide: bool,
    /// Whether the build commits a file of the design tree.
    pub design: bool,
    /// Whether the build, once, commits a line to the project's guide, which the project protects, saying why only in
    /// a round told its return was sent back for it.
    pub build_changes_guide: bool,
    /// Whether the build says why at once, in its first round that changes the guide, and in no other round unless it
    /// is told its return was sent back for that.
    pub build_explains_the_guide: bool,
    /// Whether the build, once, commits a file of the project's expected values ([`EXPECTED_FILE`]), saying why only in
    /// a round told its return was sent back for it.
    pub build_changes_expected_values: bool,
    /// Whether the build, with [`Fake::build_changes_expected_values`], says why in the first round that changes the
    /// file, and in no later round, whatever the round is told.
    pub build_explains_the_expected_values: bool,
    /// Whether the build, once, commits to main the file it then commits itself, with other content, so that its
    /// branch and main each add it.
    pub moves_main_into_a_conflict: bool,
    /// Whether the build commits its file beside the project's tests until a round of it is told its return was sent
    /// back for that, which takes the file back and commits one among the tests instead.
    pub build_beside_tests: bool,
    /// Whether the build commits its file and then asks for the query of the check, in each round of its runs until one
    /// is given the result, and the run entered for the result hands in what was committed, committing nothing.
    pub build_then_asks: bool,
    /// Whether the build asks for the query of the check once it is told its return was sent back for a missing reason.
    pub build_asks_once_sent_back: bool,
    /// Whether the build, once, changes the guide, says why, and leaves the change uncommitted; once sent back for that
    /// it commits it and says nothing of why.
    pub build_holds_back_the_guide: bool,
    /// Whether the run of the build entered for the result of its call commits a file beside the project's tests,
    /// `results.txt`, in its first round, which commits nothing otherwise.
    pub results_beside_tests: bool,
    /// Whether the build edits a file git tracks and leaves the edit out of its commit, until a round of it is told its
    /// return was sent back for that, which takes the edit back.
    pub build_leaves_an_edit: bool,
    /// Whether the build leaves a file git does not track in the worktree, which nothing sends it back for.
    pub build_leaves_a_file: bool,
    /// Whether the build begins a merge and leaves it uncommitted, until a round of it is told its return was sent back
    /// for that, which takes the merge back.
    pub build_leaves_a_merge: bool,
    /// Whether the review, which only reads, edits a file git tracks and leaves the edit in the worktree.
    pub review_leaves_an_edit: bool,
    /// Whether the review, which only reads, asks for a query before it hands in its verdict.
    pub review_then_asks: bool,
    /// Whether the build, as it hands in, deletes the reference of the work's branch after it commits, so that the
    /// branch cannot be read as its round ends.
    pub build_loses_its_branch: bool,
    /// Whether the build's first call commits its file beside the project's tests and then fails, printing no result,
    /// and its later calls commit only a test.
    pub build_fails_once_committed: bool,
    /// Whether that first call also names in the repository's configuration a merge driver that leaves a file
    /// `driver-ran` in git's directory, and ends on a merge of a main that added its file too, before it fails.
    pub build_configures_once_committed: bool,
    /// Whether that first call also leaves the file that marks its compactions as one that cannot be read, so that the
    /// round errs once its program ends and before its branch is read.
    pub build_breaks_once_committed: bool,
    /// Whether the build, once told its return was sent back for what it left uncommitted, commits another line to the
    /// project's guide.
    pub build_rewrites_guide_once_sent_back: bool,
    /// Whether the build, as it hands in, takes its whole worktree away after it commits, so that no git command can be
    /// run in the worktree as its round ends.
    pub build_loses_its_worktree: bool,
    /// Whether every call says, before its result, how much of the account's week is used: [`USED`].
    pub says_usage: bool,
    /// Whether the plan names entries of the design tree in `entries` ([`On::Entries`]): with them a line that names
    /// none, [`NO_SUCH_ENTRY`], until a round of it is told its return was sent back for that line; and whether the
    /// build rewrites the entry the plan names, [`GREETING_ENTRY`], committing it with its file.
    pub names_entries: bool,
    /// Whether the plan writes, in `found` ([`On::Entries`]), what the CI found of two tests that failed, one of which
    /// said a great deal ([`tests_said`]).
    pub says_tests: bool,
    /// Whether the plan writes, in `long` ([`On::Entries`]), a version longer than a round is given of one
    /// ([`long_said`]).
    pub says_long: bool,
    /// Whether the build writes a decision of the design tree that is not in the forms of the tree's rules, until a
    /// round of it is told its return was sent back for that, when it writes it as they say.
    pub ill_formed_tree: bool,
    /// Whether the review, which only reads, commits a decision of the design tree that is not in the forms of the tree's
    /// rules.
    pub review_commits_an_ill_formed_tree: bool,
}

/// The lines of [`long_said`].
pub const LONG_LINES: usize = 5910;

/// A version of 65,010 bytes, one line of eleven bytes to each of [`LONG_LINES`] numbers: longer than the 64,000 bytes a
/// round is given of a version, so that what a round is given of it is cut and names the version the tool `version`
/// gives whole.
pub fn long_said() -> String {
    (0..LONG_LINES).map(|n| format!("line {n:05}\n")).collect()
}

/// The file of the design tree that holds the entry the fake's plan names, where it names entries.
pub const GREETING_FILE: &str = "design/decisions/greeting.md";
/// The entry of the design tree the fake's plan names, where it names entries, as a line names it.
pub const GREETING_ENTRY: &str = "decision greet-by-name";
/// A line the fake's plan writes among the entries it names, which names no entry of the design tree.
pub const NO_SUCH_ENTRY: &str = "decision greet-with-a-song";

/// The lines the test `tests::big` of [`tests_said`] says.
pub const BIG_LINES: usize = 2700;

/// What the CI found of two tests that failed, as a result of `run_tests` says it: `tests::big` said [`BIG_LINES`]
/// lines, many more bytes than a round is given of one test, and `tests::small` said one.
pub fn tests_said() -> String {
    let words = beside()
        .tools
        .remove("run_tests")
        .and_then(|tool| tool.result)
        .expect("run_tests says a result");
    let failed = |name: &str, said: &str| {
        let line = flow::agents::fill(&words.test, &[("name", name), ("became", &words.failed), ("time", "")]);
        format!(
            "{line}\n{}",
            flow::agents::fill(&words.output, &[("said", &flow::system::fenced(said))])
        )
    };
    let big: String = (0..BIG_LINES).map(|n| format!("state {n:04}\n")).collect();
    format!(
        "{}\n{}",
        failed("tests::big", big.trim_end()),
        failed("tests::small", "small panicked")
    )
}
/// The file of the design tree the fake's build writes, where its tree is ill-formed until it is told so.
pub const FORMED_FILE: &str = "design/decisions/formed.md";

/// How much of the account's week every call that says its usage says is used.
pub const USED: f64 = 0.04;

/// How a process the fake leaves running in its group behaves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leftover {
    /// Its output sent elsewhere, it ends on TERM.
    Quiet,
    /// It holds the program's standard output open, and ends on TERM.
    KeepsOutput,
}

impl Default for Fake {
    fn default() -> Self {
        Fake {
            cost: "0.01",
            fail_first: false,
            flag_first: false,
            error_first: false,
            crashes_first: false,
            omits_cost: false,
            lose_session: false,
            lose_in_result: false,
            question_first: false,
            plan_asks: false,
            plan_changes_expected: false,
            plan_corrects_guide: false,
            plan_rewrites_guide: false,
            plan_sleeps: 0,
            plan_sleeps_once_begun: 0,
            plan_holds_once_returned: false,
            plan_retries_once_begun: false,
            plan_sleeps_once_returned: 0,
            plan_sleeps_once_it_wrote_its_return: 0,
            build_sleeps_once_committed: 0,
            build_hears_once_begun: 0,
            plan_leaves_running: false,
            plan_leftover: Leftover::Quiet,
            context: None,
            compacts: false,
            refuses_first: false,
            plan_edits_guide: false,
            design: false,
            build_changes_guide: false,
            build_explains_the_guide: false,
            build_changes_expected_values: false,
            build_explains_the_expected_values: false,
            moves_main_into_a_conflict: false,
            build_beside_tests: false,
            build_then_asks: false,
            build_asks_once_sent_back: false,
            build_holds_back_the_guide: false,
            results_beside_tests: false,
            build_leaves_an_edit: false,
            build_leaves_a_file: false,
            build_leaves_a_merge: false,
            review_leaves_an_edit: false,
            review_then_asks: false,
            build_loses_its_branch: false,
            build_fails_once_committed: false,
            build_configures_once_committed: false,
            build_breaks_once_committed: false,
            build_rewrites_guide_once_sent_back: false,
            build_loses_its_worktree: false,
            says_usage: false,
            names_entries: false,
            says_tests: false,
            says_long: false,
            ill_formed_tree: false,
            review_commits_an_ill_formed_tree: false,
        }
    }
}

/// The name the fake's build gives the work's merge, where its flow has a block for it, as it hands in its code.
pub const NAMED: &str = "Greet the user by name";

/// What the command line says of a return it gave up on, as it says it, the last refusal at its end.
pub const GAVE_UP: &str = "Failed to provide valid structured output after 3 attempts — last StructuredOutput error: \
                           Output does not match required schema: /outcome: must be object";

/// The stream of a call that refused every attempt at the return and gave up on it, the plan's work written as a
/// string in the last, in the order the command line writes it: each attempt as its message's first block, in two
/// pieces, the whole message, the block's end, the refusal as a plain string, the message's end; the result, and the
/// command line's `task_summary` after it.
fn refused_stream() -> String {
    use serde_json::json;
    let event = |event: serde_json::Value| {
        json!({ "type": "stream_event", "event": event, "parent_tool_use_id": null }).to_string()
    };
    let attempt = |id: &str, input: &str| {
        let block = json!({ "type": "tool_use", "id": id, "name": "StructuredOutput", "input": {} });
        let (one, two) = input.split_at(input.len() / 2);
        let piece = |piece: &str| {
            let delta = json!({ "type": "input_json_delta", "partial_json": piece });
            event(json!({ "type": "content_block_delta", "index": 0, "delta": delta }))
        };
        let whole = serde_json::from_str::<serde_json::Value>(input).unwrap_or(json!({}));
        let used = json!({ "type": "tool_use", "id": id, "name": "StructuredOutput", "input": whole });
        let message = json!({ "role": "assistant", "content": [used] });
        let result = json!({ "type": "tool_result", "is_error": true, "tool_use_id": id,
            "content": "Output does not match required schema: /outcome: must be object" });
        vec![
            event(json!({ "type": "message_start", "message": {} })),
            event(json!({ "type": "content_block_start", "index": 0, "content_block": block })),
            piece(one),
            piece(two),
            json!({ "type": "assistant", "message": message, "parent_tool_use_id": null }).to_string(),
            event(json!({ "type": "content_block_stop", "index": 0 })),
            json!({ "type": "user", "parent_tool_use_id": null, "message": { "role": "user", "content": [result] } })
                .to_string(),
            event(json!({ "type": "message_delta", "delta": {}, "usage": {} })),
            event(json!({ "type": "message_stop" })),
        ]
    };
    let plan = json!({ "dealt_with": ["request"], "outputs": { "plan": "Greet by name." } }).to_string();
    let mut lines = vec![json!({ "type": "system", "subtype": "init", "session_id": "s" }).to_string()];
    lines.extend(attempt("so-1", r#"{"outcome": "{\"dealt_with\": [], "#));
    lines.extend(attempt("so-2", &json!({ "outcome": plan }).to_string()));
    let gave_up = json!({ "type": "result", "subtype": "error_max_structured_output_retries", "is_error": true,
        "result": null, "errors": [GAVE_UP], "total_cost_usd": 0.4,
        "model_usage_since_last_result": { "m": { "costUSD": 0.4 } },
        "usage": { "input_tokens": 1000, "cache_read_input_tokens": 0, "cache_creation_input_tokens": 0, "output_tokens": 300 } });
    lines.push(gave_up.to_string());
    lines.push(json!({ "type": "system", "subtype": "task_summary", "detail": null }).to_string());
    lines.join("\n") + "\n"
}

/// Which flow a test runs on.
#[derive(Clone, Copy)]
pub enum On {
    /// The trial flow with a review that can read item text.
    ItemText,
    /// [`On::Head`] with a review that can ask for a query.
    ReviewAsks,
    /// The trial flow, which has no start and no check: the test makes the work's place.
    Trial,
    /// The trial flow with an owner dialogue on the plan.
    PlanWords,
    /// A review before the waiting build watches both the committed head and the reasons for expected values.
    PlanExpected,
    /// [`On::PlanExpected`], where the build runs only while the owner leaves `go` at `yes`, and the review watches it.
    PlanExpectedSkipping,
    /// [`On::PlanExpected`], where the review is given the list of the protected files with their reasons too.
    PlanProtected,
    /// The flow here, with a start, a check and a merge.
    Acts,
    /// The deliver flow, whose one cell delivers the item once the items it is made of have merged.
    Deliver,
    /// The study flow as the repository defines it (`flow/study`), which ends with a conclusion and merges nothing.
    Study,
    /// The trial flow with the engineer's line changing only the project's tests, and the work's head, which what a
    /// run of the line changed is read from.
    Testing,
    /// [`On::Testing`] with the plan on a line of its own that takes the owner's messages, as [`On::PlanWords`] has it.
    TestingWords,
    /// The trial flow with the work's head as a datum, which a run of a line that may change the work hands in what it
    /// committed through, the line changing more than the project's tests.
    Head,
    /// The trial flow with the work's head as a datum, and the datum of the changed files of the project's expected
    /// values, which a run of a line that may change the work hands in with what it committed.
    Expected,
    /// The trial flow with the design tree as a datum, a block whose lines name entries of it (`entries`), and a block
    /// that holds what the CI found of tests (`found`), which the plan may write and the review reads.
    Entries,
    /// The flow here with the look at whether the work merges between the build and the check, which writes what it
    /// finds in `mergeable_found`.
    Looking,
    /// The trial flow with the engineer's line not compacted: it begins a new session at the installation's number
    /// (`anew_at_limit`).
    AnewAtLimit,
    /// The flow here whose work follows main (`tests/real/follows`): the act `place` makes the work's directory at the
    /// head of main, and the plan, on a line that follows main and only reads, runs again for each head of main said.
    Follows,
}

/// What the fake was given in one call.
pub struct Call {
    /// Its number among the calls the fake made, from 1: a number is missing from `calls` where its call is not listed.
    pub n: usize,
    pub args: Vec<String>,
    pub stdin: String,
    /// The directory it ran in.
    pub dir: PathBuf,
    /// Its `TMPDIR`, where that was a directory as it began; else empty.
    pub temp: String,
    /// Whether a call before it was still running as it began.
    pub overlapped: bool,
}

impl Call {
    /// Whether it was given the message of the cell of this title: its heading is a line of it.
    pub fn of(&self, title: &str) -> bool {
        let heading = format!("# {title}");
        self.stdin.lines().any(|line| line == heading)
    }
}

/// The tools of the real carriers, but `query`, which the tests answer at once, with the rows of what it was asked.
struct Queries {
    real: Arc<dyn Tools>,
}

/// What the tests' `query` answers at once.
pub fn rows(input: &str) -> String {
    format!("The rows of {input}.")
}

impl Tools for Queries {
    fn call(&self, call: ToolCall, reply: CallReply) {
        if call.name != "query" {
            return self.real.call(call, reply);
        }
        let result = rows(&call.input);
        reply.done(result);
    }

    fn withdraw(&self, call: ToolCall, reply: CallReply) {
        // A query answered at once has its one result already.
        if call.name != "query" {
            self.real.withdraw(call, reply);
        }
    }
}

/// Which texts of the store a test has lost, every read of one of them failing: none until it says.
#[derive(Clone, Default)]
pub struct Lost(Arc<Mutex<Option<Picks>>>);

type Picks = Box<dyn Fn(&TextKey) -> bool + Send>;

impl Lost {
    /// From now on the texts `picks` names cannot be read.
    pub fn lose(&self, picks: impl Fn(&TextKey) -> bool + Send + 'static) {
        *self.0.lock().expect("what is lost") = Some(Box::new(picks));
    }
}

/// The store's source of texts, but for the texts a test has lost.
struct Losing {
    inner: Arc<dyn TextSource>,
    lost: Lost,
}

impl TextSource for Losing {
    fn read(&self, key: &TextKey) -> Result<Arc<str>, String> {
        if (self.lost.0.lock().expect("what is lost").as_ref()).is_some_and(|picks| picks(key)) {
            return Err("the test lost it".to_string());
        }
        self.inner.read(key)
    }
}

/// The loop with the real carriers over a store in the data directory.
pub struct Real {
    /// The texts of the store a test has lost.
    pub lost: Lost,
    _dir: tempfile::TempDir,
    pub data: PathBuf,
    pub repo: PathBuf,
    /// Where the fake keeps what it was given.
    calls: PathBuf,
    pub settings: Settings,
    flow: Compiled,
    service: Service,
    inbox: Inbox,
    /// What puts settings in force in the carriers the loop runs ([`Real::put_in_force`]).
    carrying: Arc<carry::Carrying>,
    /// How many rounds the carriers said failed, and how often they said a work is to wait for the owner.
    pub failures: usize,
    pub holds: usize,
    /// The level the items added from now on are given.
    pub level: String,
    /// The project the items added from now on belong to.
    pub project: String,
    /// The title the items added from now on are given.
    pub title: String,
    /// What keeps the tokens of the accounts, in place of the login keychain.
    pub tokens: Arc<service::KeptTokens>,
    /// What keeps the accounts instead of `tokens`, where a test gives its own: the keychain made with login directories.
    pub keeper: Option<Arc<dyn service::Tokens>>,
    /// The agents' programs the carriers are made with, as the engine's binary registers its own.
    pub programs: carry::Registry,
    /// The program the account [`ACCOUNT`] is added for.
    pub program: String,
    /// The clock the loop reads, which [`Real::pass_the_wait`] moves.
    clock: Arc<Moved>,
    /// The items the owner opened ([`Real::let_on`]), which [`Real::restart`] opens again.
    opened: Vec<ItemNumber>,
}

/// Runs git in the directory, which must pass, and gives its output.
pub fn git_in(dir: &Path, args: &[&str]) -> String {
    let output = std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .expect("git runs");
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).trim_end().to_string()
}

/// What is written beside the flows of this repository: what the acts write, what the agents are told, and what the
/// form of a return and their system prompts are made of. It is read once in a test's process, which every opening of
/// the loop and many checks ask for, and no test changes.
pub fn beside() -> flow::agents::Agents {
    repo_flows::beside()
}

/// The block of a cell's own questions, as the repository's flows write it, without what names the cell.
fn cells_questions() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow/data/of_a_cell/questions.toml");
    let text = std::fs::read_to_string(path).expect("the file of a cell's own datum is read");
    let mut table: toml::Table = toml::from_str(&text).expect("the file is TOML");
    table.remove("name");
    table.remove("what");
    table.remove("words");
    toml::to_string(&table).expect("the block is TOML")
}

/// The flow, compiled with what the real carriers have, its build, where it has one, asking for `query`.
fn compiled(on: On) -> Compiled {
    if let On::Deliver = on {
        return repo_flows::deliver();
    }
    let dir = match on {
        On::Trial
        | On::PlanWords
        | On::PlanExpected
        | On::PlanExpectedSkipping
        | On::PlanProtected
        | On::Testing
        | On::TestingWords
        | On::Entries
        | On::Head
        | On::Expected
        | On::AnewAtLimit
        | On::ItemText
        | On::ReviewAsks => Path::new(env!("CARGO_MANIFEST_DIR")).join("../service/tests/trial/flow"),
        On::Acts | On::Looking => Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/real/flow"),
        On::Follows => Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/real/follows"),
        On::Deliver => unreachable!("the deliver flow is the one of `repo_flows`"),
        On::Study => Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow/study"),
    };
    let mut source = flow::read(&dir).expect("the flow is read");
    if let On::Acts = on {
        // The flow here has no words of its own for why the engine paused a work; the trial's say it.
        let waits = include_str!("../../../../service/tests/trial/agents/waits.toml");
        source
            .files
            .insert("../agents/waits.toml".to_string(), waits.to_string());
    }
    if let On::ItemText = on {
        let review = source.cells.get_mut("review").expect("the trial flow has a review");
        *review = format!("tools = [\"item_text\"]\n{review}");
    }
    if let On::ReviewAsks = on {
        let review = source.cells.get_mut("review").expect("the trial flow has a review");
        *review = format!("tools = [\"query\"]\n{review}");
    }
    if let On::Looking = on {
        let order = "order = [\"start\", \"build\", \"check\", \"merge\"]";
        assert!(source.flow.contains(order), "the flow here has the order of its cells");
        source.flow = source.flow.replacen(
            order,
            "order = [\"start\", \"build\", \"look\", \"check\", \"merge\"]",
            1,
        );
        source
            .files
            .insert("blocks/mergeable_found.toml".to_string(), String::new());
        // The build mends what the look finds: it watches it, as a block with no reader is refused.
        let build = source.cells.get_mut("build").expect("the flow here has a build");
        let watches = "watches = [\"request\", \"place\", \"failures\"]";
        assert!(build.contains(watches), "the build watches what runs it");
        *build = build.replacen(
            watches,
            "watches = [\"request\", \"place\", \"failures\", \"mergeable_found\"]",
            1,
        );
        assert!(build.ends_with('\n'), "the build's file ends with a line");
        build.push_str("mergeable_found = \"latest\"\n");
        source.cells.insert(
            "look".to_string(),
            "title = \"Look\"\nkind = \"engine\"\nact = \"mergeable\"\nwatches = [\"code\", \"main\"]\noutputs = [\"mergeable_found\"]\n"
                .to_string(),
        );
    }
    if let On::AnewAtLimit = on {
        let line = "lines/engineer.toml";
        assert!(
            source.files.contains_key(line),
            "the trial flow has the engineer's line"
        );
        source
            .files
            .insert(line.to_string(), "anew_at_limit = true\n".to_string());
    }
    if let On::Testing | On::TestingWords = on {
        let line = "lines/engineer.toml";
        assert!(
            source.files.contains_key(line),
            "the trial flow has the engineer's line"
        );
        source.files.insert(line.to_string(), "tests_only = true\n".to_string());
    }
    if let On::Testing
    | On::TestingWords
    | On::Head
    | On::ReviewAsks
    | On::Expected
    | On::PlanExpected
    | On::PlanExpectedSkipping
    | On::PlanProtected = on
    {
        source.files.insert(
            "blocks/head.toml".to_string(),
            format!("from = \"{}\"\nshown = true\n", carry::head::HEAD),
        );
    }
    if let On::Head | On::ReviewAsks = on {
        // The review is given the work's head, in the kind that says what changed in it.
        let review = source.cells.get_mut("review").expect("the trial flow has a review");
        let kinds = "[kinds]\n";
        assert!(
            review.contains(kinds),
            "the review says the kind of each datum it is given"
        );
        *review = format!("reads = [\"head\"]\n{review}").replacen(kinds, "[kinds]\nhead = \"last_and_latest\"\n", 1);
    }
    if let On::Expected | On::PlanExpected | On::PlanExpectedSkipping | On::PlanProtected = on {
        // The writes are the product's, so the test is sent the texts the engine is.
        let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow/data/expected_files.toml");
        let product = std::fs::read_to_string(data).expect("the file of a datum is read");
        let (_, writes) = product.split_once("[writes]").expect("the datum writes its texts");
        source.files.insert(
            "blocks/expected_files.toml".to_string(),
            format!(
                "from = \"{}\"\nshown = true\n\n[writes]{writes}",
                driver::EXPECTED_FILES
            ),
        );
    }
    if let On::Entries = on {
        source.files.insert(
            "blocks/tree.toml".to_string(),
            format!("from = \"{}\"\nshown = true\n", carry::tree::TREE),
        );
        for (block, text) in [
            ("entries", "names_tree_entries = true\n"),
            ("found", "holds_test_results = true\n"),
            ("long", ""),
        ] {
            source.files.insert(format!("blocks/{block}.toml"), text.to_string());
        }
        let plan = source.cells.get_mut("plan").expect("the trial flow has a plan");
        let outputs = "outputs = [\"plan\"]";
        assert!(plan.contains(outputs), "the plan writes the plan");
        *plan = plan.replacen(outputs, "outputs = [\"plan\", \"entries\", \"found\", \"long\"]", 1);
        let review = source.cells.get_mut("review").expect("the trial flow has a review");
        let kinds = "[kinds]\n";
        assert!(
            review.contains(kinds),
            "the review says the kind of each datum it is given"
        );
        *review = format!("reads = [\"entries\", \"found\", \"long\"]\n{review}").replacen(
            kinds,
            "[kinds]\nentries = \"latest\"\nfound = \"latest\"\nlong = \"latest\"\n",
            1,
        );
    }
    if let Some(build) = source.cells.get_mut("build") {
        *build = format!("tools = [\"query\"]\n{build}");
    }
    if let On::PlanExpected | On::PlanExpectedSkipping | On::PlanProtected = on {
        let order = r#"order = ["plan", "build", "review", "merge"]"#;
        assert!(source.flow.contains(order));
        source.flow = source
            .flow
            .replace(order, r#"order = ["plan", "review", "build", "merge"]"#);
        let review = source.cells.get_mut("review").expect("the trial flow has a review");
        let watches = r#"watches = ["code"]"#;
        assert!(review.contains(watches));
        *review = review.replace(watches, r#"watches = ["code", "head", "expected_files"]"#);
        review.push_str("head = \"last_and_latest\"\nexpected_files = \"latest\"\n");
    }
    // The plan is on a line of its own, as the research of the repository's flow is, so that a message to it is its own
    // and not the next round's of the build, which shares a line with no other cell of these tests.
    if let On::TestingWords | On::PlanWords | On::PlanExpected | On::PlanExpectedSkipping | On::PlanProtected = on {
        let plan = source.cells.get_mut("plan").expect("the trial flow has a plan");
        let line = "line = \"engineer\"";
        assert!(plan.contains(line), "the plan is on the engineer's line");
        *plan = plan
            .replace(line, "line = \"planner\"")
            .replace(
                "watches = [\"request\"]",
                "watches = [\"request\", \"plan_questions\", \"planner_owner_messages\"]",
            )
            .replace("outputs = [\"plan\"]", "outputs = [\"plan\", \"plan_questions\"]");
        plan.push_str("plan_questions = \"all\"\nplanner_owner_messages = { new_entries = 3 }\n");
        // It replies to the owner with `conversation`.
        *plan = format!("tools = [\"conversation\"]\n{plan}");
        source.files.insert("lines/planner.toml".to_string(), String::new());
        source
            .files
            .insert("blocks/plan_questions.toml".to_string(), cells_questions());
    }
    if let On::PlanProtected = on {
        let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow/data/protected_reasons.toml");
        let block = std::fs::read_to_string(data).expect("the file of a datum is read");
        source.files.insert("blocks/protected_reasons.toml".to_string(), block);
        let review = source.cells.get_mut("review").expect("the trial flow has a review");
        let watches = r#"watches = ["code", "head", "expected_files"]"#;
        assert!(review.contains(watches));
        *review = review.replace(
            watches,
            r#"watches = ["code", "head", "expected_files", "protected_reasons"]"#,
        );
        review.push_str("protected_reasons = \"latest\"\n");
    }
    if let On::PlanExpectedSkipping = on {
        source.files.insert(
            "blocks/go.toml".to_string(),
            "values = [\"yes\", \"no\"]\ndefault = \"yes\"\nfrom = \"owner\"\nshown = true\n".to_string(),
        );
        let build = source.cells.get_mut("build").expect("the trial flow has a build");
        *build = format!("when = {{ go = \"yes\" }}\n{build}");
        let review = source.cells.get_mut("review").expect("the trial flow has a review");
        let watches = r#"watches = ["code", "head", "expected_files"]"#;
        assert!(review.contains(watches));
        *review = review.replace(watches, r#"watches = ["code", "head", "expected_files", "go"]"#);
        review.push_str("go = \"latest\"\n");
    }
    // A build of the trial flows may ask the owner: its own questions, which the engine's source of answers writes, are
    // among its outputs and run it, and so do the owner's messages to its line, `engineer`, as they run every cell that
    // may ask; each in the words the repository's flows write them in, and of the kind every agent cell of the engineer's
    // flow takes them in, under the `[kinds]` its file ends with.
    if let Some(build) = source
        .cells
        .get_mut("build")
        .filter(|build| build.contains("watches = [\"plan\", \"opinions\"]"))
    {
        *build = (build.replace(
            "watches = [\"plan\", \"opinions\"]",
            "watches = [\"plan\", \"opinions\", \"build_questions\", \"engineer_owner_messages\"]",
        ))
        .replace("outputs = [\"code\"]", "outputs = [\"code\", \"build_questions\"]");
        assert!(build.ends_with('\n'), "the build's file ends with a line");
        build.push_str("build_questions = \"all\"\nengineer_owner_messages = { new_entries = 3 }\n");
        let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow/data");
        let read = |file: &str| std::fs::read_to_string(data.join(file)).expect("the file of a datum is read");
        source
            .files
            .insert("blocks/build_questions.toml".to_string(), cells_questions());
        source.files.insert(
            "../data/of_a_line/owner_messages.toml".to_string(),
            read("of_a_line/owner_messages.toml"),
        );
        source.flow = (source.flow).replacen("\n[limits]", "\nengine_asks_in = \"build\"\n\n[limits]", 1);
    }
    let names = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<BTreeSet<_>>();
    let has = Has {
        sources: names(&[
            driver::DEPENDENCIES,
            driver::START,
            driver::RUNNING,
            carry::tree::TREE,
            carry::head::HEAD,
            driver::EXPECTED_FILES,
            driver::PROTECTED_REASONS,
            flow::ANSWER,
            flow::CONVERSATION,
            flow::WORDS,
            "asked",
            "handed_in",
            "main",
        ]),
        acts: names(&[
            "start",
            "check",
            "mergeable",
            "ahead",
            "precheck",
            "landable",
            "merge",
            "deliver",
            "conclude",
            "place",
        ]),
        tools: names(&["fork", "item_text", "query", "run_tests", "version", "conversation"]),
        ..Default::default()
    };
    flow::compile(&source, &has).expect("the flow compiles")
}

/// The program in awk with which the fake reads its message once, for all it asks of the message, and prints what it
/// found as lines of the shell. The message is one line of JSON; its text is that line with each `\n` made a line. Of
/// the text: `first`, the cell's title, from the first line that is or ends with the heading of a cell the fake answers;
/// `dealt`, each name a line that begins ``- `name` `` gives from the line `## Why you are run` to the end, quoted and
/// joined with commas; `answered`, whether `build_questions` is among them; `titled`, whether a line begins
/// ``- `title` ``. Of the message as it was given, whether it holds each phrase the fake looks for.
const READS_THE_MESSAGE: &str = r###"function has(phrase) { return index(raw, phrase) ? "yes" : "no" }
{
    raw = raw $0 "\n"
    line = $0
    gsub(/\\n/, "\n", line)
    text = text line "\n"
}
END {
    heading = "# (Plan|Build|Review|Study|Understand the problem and the design tree)$"
    first = ""; dealt = ""; why = 0; answered = "no"; titled = "no"; next_byte = ""
    n = split(text, lines, "\n")
    for (i = 1; i <= n; i++) {
        l = lines[i]
        if (first == "" && (l ~ ("^" heading) || l ~ ("\"text\":\"" heading))) {
            first = l
            sub(/^.*# /, "", first)
        }
        if (l == "## Why you are run") why = 1
        if (why && match(l, /^- `[^`]*`/)) {
            name = substr(l, 4, RLENGTH - 4)
            dealt = dealt (dealt == "" ? "" : ",") "\"" name "\""
            if (name == "build_questions") answered = "yes"
        }
        if (l ~ /^- `title`/) titled = "yes"
        if (l ~ /^Continue with `/ && match(l, /\\"from\\":[0-9]+/)) {
            next_byte = substr(l, RSTART, RLENGTH)
            sub(/^.*:/, "", next_byte)
        }
    }
    print "first='" first "'"
    print "dealt='" dealt "'"
    print "answered=" answered
    print "titled=" titled
    print "only_tests=" has("the only files your line changes")
    print "uncommitted=" has("holds what is not committed")
    print "merging=" has("A merge is under way in the worktree and is not committed")
    print "unformed=" has("not in the forms the tree")
    print "results=" has("The results of what you asked for")
    print "checked=" has("select the check")
    print "protects=" has("is a file the project protects")
    print "expects=" has("holds expected values of the project")
    print "no_entry=" has("names no entry of the design tree")
    print "next_byte=" next_byte
}
"###;

/// Writes the fake command line into the directory, keeping what it is given in `calls`. It is given its message as
/// one line of JSON, and reads from it, with [`READS_THE_MESSAGE`], the message's first line, its heading, and what its
/// last part says ran the round, which its return names as dealt with; it prints its result as a stream of one line, or,
/// where it refuses its first return, the stream of [`refused_stream`]. It does with the shell's own commands what they
/// can do, so that a call starts few programs: the shell, `cat` for its message, `awk` to read it, and git where it
/// commits.
fn fake(dir: &Path, calls: &Path, fake: &Fake) -> PathBuf {
    let yes = |on: bool| if on { "yes" } else { "no" };
    let refused = dir.join("refused.jsonl");
    std::fs::write(&refused, refused_stream()).expect("the refused stream is written");
    let reads = dir.join("fake-claude.awk");
    std::fs::write(&reads, READS_THE_MESSAGE).expect("what reads the message is written");
    // What every call spends, in millionths of a dollar, which the shell adds as whole numbers.
    let micros = |dollars: &str| {
        let dollars: f64 = dollars.parse().expect("a cost is a number of dollars");
        (dollars * 1e6).round() as u64
    };
    // A text written as JSON, only where the fake writes it: the long ones make the script longer for every call.
    let json = |on: bool, text: fn() -> String| {
        let text = if on { text() } else { String::new() };
        serde_json::to_string(&text)
            .expect("a text is JSON")
            .trim_matches('"')
            .to_string()
    };
    let script = format!(
        r#"#!/bin/sh
log='{calls}'
n=1
for args in "$log"/*.args; do
    [ -e "$args" ] && n=$((n + 1))
done
for pid in "$log"/*.pid; do
    [ -f "$pid" ] && read -r running < "$pid" && kill -0 "$running" 2>/dev/null && echo "$pid" >> "$log/$n.overlap"
done
echo $$ > "$log/$n.pid"
printf '%s\n' "$@" > "$log/$n.args"
printf '%s' "${{CLAUDE_CODE_OAUTH_TOKEN:-}}" > "$log/$n.token"
printf '%s' "${{CLAUDE_CONFIG_DIR:-}}" > "$log/$n.profile"
printf '%s' "${{HOME-unset}}" > "$log/$n.home"
printf '%s' "${{CLAUDE_CODE_SUBPROCESS_ENV_SCRUB:-}}" > "$log/$n.scrub"
printf '%s' "${{RUSTUP_AUTO_INSTALL-unset}}" > "$log/$n.rustup"
printf '%s' "${{GIT_ALLOW_PROTOCOL-unset}}" > "$log/$n.protocol"
[ -d "${{TMPDIR-}}" ] && printf '%s' "$TMPDIR" > "$log/$n.tmpdir"
prev=''
settings=''
resume=''
resumes=no
for arg in "$@"; do
    [ "$prev" = --json-schema ] && printf '%s' "$arg" > "$log/$n.schema"
    [ "$prev" = --settings ] && settings=$arg
    [ "$prev" = --resume ] && resume=$arg
    [ "$arg" = --resume ] && resumes=yes
    prev=$arg
done
cat > "$log/$n.stdin"
pwd > "$log/$n.pwd"
if [ '{compacts}' = yes ]; then
    hook=$(printf '%s\n' "$settings" | sed 's/.*"SessionStart".*"command":"\([^"]*\)".*/\1/')
    sh -c "$hook" > "$log/$n.again"
fi
# The record is whole once its last file is written: the reader lists the call from here.
: > "$log/$n.whole"
if [ '{refuses}' = yes ] && [ "$n" = 1 ]; then
    cat '{refused}'
    exit 1
fi
if [ '{error}' = yes ] && [ "$n" = 1 ]; then
    printf '%s\n' '{{"type":"result","subtype":"error_max_structured_output_retries","is_error":true,"result":null,"errors":["{gave_up}"],"total_cost_usd":0.8,"model_usage_since_last_result":{{"m":{{"costUSD":0.8}}}},"usage":{{"input_tokens":1000,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"output_tokens":300}}}}'
    printf '800000\n' > "$log/total"
    exit 1
fi
if [ '{crash}' = yes ] && [ "$n" = 1 ]; then
    printf '%s\n' '{{"type":"assistant","parent_tool_use_id":null,"message":{{"id":"msg_1","model":"claude-opus-5-5","usage":{{"input_tokens":100,"cache_creation_input_tokens":0,"cache_read_input_tokens":1000,"output_tokens":10}}}}}}'
    exit 1
fi
if [ '{flag}' = yes ] && [ "$n" = 1 ]; then
    printf '%s\n' '{{"type":"result","subtype":"success","is_error":true,"result":"API Error: the safeguards flagged this message.","total_cost_usd":0.3,"model_usage_since_last_result":{{"m":{{"costUSD":0.3}}}},"usage":{{"input_tokens":1000,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"output_tokens":30}}}}'
    printf '300000\n' > "$log/total"
    exit 1
fi
if [ '{fail}' = yes ] && [ "$n" = 1 ]; then
    echo 'Prompt is too long: the fake fails its first call.' >&2
    exit 1
fi
eval "$(awk -f '{reads}' "$log/$n.stdin")"
calls=''
out=''
protected=''
said_expected=''
# Commits the build's file: beside the project's tests, or among them where the round is told its return was sent back
# for a file beside them, which it takes back.
built() {{
    file=built.txt
    if [ '{beside_tests}' = yes ] && [ "$only_tests" = yes ]; then
        git rm -q --ignore-unmatch built.txt
        file=crates/greeting/tests/built.rs
        mkdir -p crates/greeting/tests
    fi
    echo "$n" >> "$file"
    git add "$file"
    git -c user.name=Fake -c user.email=fake@example.com commit -q -m 'Build the greeting'
}}
# What the build leaves of its work out of its commit, and takes back, before it commits, once the round is told its
# return was sent back for it.
takes_back() {{
    if [ "$uncommitted" = yes ]; then
        git checkout -q -- greeting.txt
        if [ '{rewrites_guide}' = yes ]; then
            printf 'A second line the build added.\n' >> '{guide}'
            git add '{guide}'
            git -c user.name=Fake -c user.email=fake@example.com commit -q -m 'The guide changed again'
        fi
        rm -f cache.txt
        if [ '{holds_back}' = yes ]; then
            git add '{guide}'
            git -c user.name=Fake -c user.email=fake@example.com commit -q -m 'The guide held back'
        fi
    fi
    if [ "$merging" = yes ]; then
        git merge --abort
    fi
}}
# What the build writes of the design tree where its tree is ill-formed: a decision with no line of an approach turned
# down, and the decision put right once the round is told its return was sent back for that.
ill_formed_tree() {{
    # The run entered for the results of a call leaves the tree as the round that asked committed it.
    if [ '{ill_formed}' = yes ] && [ "$results" = no ]; then
        mkdir -p design/decisions
        if [ "$unformed" = yes ]; then
            printf '# Formed\n\nWhat it covers.\n\n### decision formed-right\nA first line.\n- rejected: an agent proposed a second line; the owner rejected it, because one is enough.\n' > '{formed_file}'
        else
            printf '# Formed\n\nWhat it covers.\n\n### decision formed-wrong\nA first line only.\n' > '{formed_file}'
        fi
        git add '{formed_file}'
    fi
}}
leaves() {{
    # The round with the result must find the edit the asking round left. Writing it again would hide its loss.
    if [ '{leaves_edit}' = yes ] && [ "$uncommitted" = no ] && [ "$results" = no ]; then
        echo "$n" >> greeting.txt
    fi
    if [ '{leaves_merge}' = yes ] && [ "$merging" = no ] && [ "$results" = no ]; then
        # A commit of the same tree whose parent is not in the branch's history: merged with no commit made.
        other=$(git -c user.name=Fake -c user.email=fake@example.com commit-tree "$(git rev-parse 'HEAD^{{tree}}')" -p "$(git rev-parse HEAD~1)" -m 'A side')
        git -c user.name=Fake -c user.email=fake@example.com merge --no-commit --no-ff "$other" > /dev/null
    fi
    if [ '{leaves_file}' = yes ] && [ "$uncommitted" = no ] && [ "$results" = no ]; then
        echo "$n" > cache.txt
    fi
}}
case "$first" in
    Plan)
        if [ '{leaves_running}' = yes ] && [ ! -f "$log/left_running" ]; then
            case '{leftover}' in
                # It writes where the program's standard output goes, as a command a script starts with `&` does,
                # for twenty seconds.
                keeps) sleep 20 2>/dev/null & ;;
                *) sleep 30 >/dev/null 2>&1 & ;;
            esac
            echo $! > "$log/left_running"
        fi
        if [ '{sleeps}' != 0 ] && [ ! -f "$log/slept" ]; then
            : > "$log/slept"
            sleep '{sleeps}'
        fi
        if {{ [ '{begun_sleeps}' != 0 ] || [ '{holds}' = yes ]; }} && [ ! -f "$log/begun" ]; then
            : > "$log/begun"
            printf '%s\n' '{{"type":"system","subtype":"init","claude_code_version":"9.9.9"}}'
            printf '%s\n' '{{"type":"stream_event","event":{{"type":"message_start","message":{{"usage":{{"input_tokens":100,"cache_creation_input_tokens":0,"cache_read_input_tokens":1000}}}}}},"parent_tool_use_id":null}}'
            printf '%s\n' '{{"type":"assistant","parent_tool_use_id":null,"message":{{"id":"msg_1","model":"claude-opus-5-5","usage":{{"input_tokens":100,"cache_creation_input_tokens":0,"cache_read_input_tokens":1000,"output_tokens":10}}}}}}'
            if [ '{begun_sleeps}' != 0 ]; then
                sleep '{begun_sleeps}'
            fi
        fi
        if [ '{retries}' = yes ] && [ ! -f "$log/retried" ]; then
            : > "$log/retried"
            start='{{"type":"stream_event","event":{{"type":"message_start","message":{{"usage":{{"input_tokens":100,"cache_creation_input_tokens":0,"cache_read_input_tokens":1000}}}}}},"parent_tool_use_id":null}}'
            printf '%s\n' '{{"type":"system","subtype":"init","claude_code_version":"9.9.9"}}'
            printf '%s\n' "$start"
            printf '%s\n' '{{"type":"system","subtype":"api_retry","attempt":1,"max_retries":9,"error":"overloaded"}}'
            # The second notice comes at a later millisecond than the first.
            sleep 0.02
            printf '%s\n' '{{"type":"system","subtype":"api_retry","attempt":2,"max_retries":9,"error":"overloaded"}}'
            while [ ! -e "$log/go_on" ]; do sleep 0.01; done
            printf '%s\n' "$start"
            while [ ! -e "$log/go" ]; do sleep 0.01; done
        fi
        if [ '{wrote_sleeps}' != 0 ] && [ ! -f "$log/wrote" ]; then
            : > "$log/wrote"
            printf '%s\n' '{{"type":"system","subtype":"init","claude_code_version":"9.9.9"}}'
            printf '%s\n' '{{"type":"stream_event","event":{{"type":"message_start","message":{{"usage":{{"input_tokens":100,"cache_creation_input_tokens":0,"cache_read_input_tokens":1000}}}}}},"parent_tool_use_id":null}}'
            printf '%s\n' '{{"type":"assistant","parent_tool_use_id":null,"message":{{"id":"msg_1","model":"claude-opus-5-5","content":[{{"type":"tool_use","id":"toolu_1","name":"StructuredOutput","input":{{"outcome":{{"dealt_with":["request"],"meaning_unchanged":[],"outputs":{{"plan":"Greet by name."}}}}}}}}],"usage":{{"input_tokens":100,"cache_creation_input_tokens":0,"cache_read_input_tokens":1000,"output_tokens":10}}}}}}'
            printf '%s\n' '{{"type":"user","parent_tool_use_id":null,"message":{{"role":"user","content":[{{"type":"tool_result","tool_use_id":"toolu_1","content":"Structured output provided successfully"}}]}}}}'
            sleep '{wrote_sleeps}'
        fi
        if [ '{edits_guide}' = yes ] && [ ! -f "$log/plan_guided" ]; then
            : > "$log/plan_guided"
            printf 'A line the work added.\n' >> '{guide}'
            git add '{guide}'
            git -c user.name=Fake -c user.email=fake@example.com commit -q -m 'The plan changes the guide'
            protected='"protected_changes":{{"{guide}":"The plan needs the line."}},'
        fi
        out='"plan":"Greet by name."'
        case "$dealt" in
            # The owner's message: the reply is sent first, and the return with its result deals with the message.
            *'"planner_owner_messages"'*)
                if [ "$results" = no ]; then
                    calls='"conversation":[{{"to":"owner","text":"The plan still holds."}}]'
                elif [ '{plan_changes_expected}' = yes ]; then
                    mkdir -p "$(dirname '{expected_file}')"
                    printf 'The new value.\n' > '{expected_file}'
                    git add '{expected_file}' && git commit -q -m 'Change the expected greeting' || exit 1
                    said_expected='"expected_changes":{{"{expected_file}":"The plan says the new value."}},'
                elif [ '{plan_rewrites_guide}' = yes ] && [ ! -f "$log/plan_rewrote" ]; then
                    : > "$log/plan_rewrote"
                    printf 'A line the plan added.\n' >> '{guide}'
                    git add '{guide}' && git -c user.name=Fake -c user.email=fake@example.com commit -q -m 'The plan changes the guide' || exit 1
                elif [ '{plan_corrects_guide}' = yes ]; then
                    protected='"protected_changes":{{"{guide}":"The corrected reason."}},'
                fi
                out='' ;;
            *'"plan_questions"'*)
                echo 'Use the first name.' > plan.txt
                git add --all && git commit -q -m 'Choose the greeting' || exit 1
                out='"plan":"Greet by first name."' ;;
            *)
                if [ '{plan_asks}' = yes ]; then
                    out="$out"',"plan_questions":[{{"name":"which_name","waits":false,"recommends":2,"ask":"Which name?","options":[{{"does":"the first name","follows":"a warmer greeting"}},{{"does":"the full name","follows":"a formal one"}}]}}]'
                fi ;;
        esac
        if [ '{plan_rewrites_guide}' = yes ] && [ "$protects" = yes ]; then
            protected='"protected_changes":{{"{guide}":"The plan needs the line."}},'
        fi
        if [ '{names_entries}' = yes ] && [ "$no_entry" = yes ]; then
            out="$out"',"entries":"{entry}"'
        elif [ '{names_entries}' = yes ]; then
            out="$out"',"entries":"{entry}\n{no_such_entry}"'
        fi
        if [ '{says_tests}' = yes ]; then
            out="$out"',"found":"{tests_said}"'
        fi
        if [ '{says_long}' = yes ]; then
            out="$out"',"long":"{long_said}"'
        fi ;;
    Build)
        takes_back
        if [ '{hears_sleeps}' != 0 ] && [ ! -f "$log/heard" ]; then
            : > "$log/heard"
            printf '%s\n' '{{"type":"system","subtype":"init","claude_code_version":"9.9.9"}}'
            printf '%s\n' '{{"type":"assistant","parent_tool_use_id":null,"message":{{"id":"msg_1","model":"claude-opus-5-5","usage":{{"input_tokens":100,"cache_creation_input_tokens":0,"cache_read_input_tokens":1000,"output_tokens":10}}}}}}'
            # What the hook for each use of a tool moves and prints: the file of what the owner said, which the
            # command line's settings name.
            waiting=$(printf '%s\n' "$settings" | sed -n "s/.*if \[ -e '\([^']*\)' \].*/\1/p")
            while [ ! -e "$waiting" ]; do sleep 0.01; done
            mv "$waiting" "${{waiting%words.json}}given.1.json"
            sleep '{hears_sleeps}'
        fi
        if [ '{committed_sleeps}' != 0 ] && [ ! -f "$log/committed" ]; then
            : > "$log/committed"
            printf '%s\n' '{{"type":"system","subtype":"init","claude_code_version":"9.9.9"}}'
            printf '%s\n' '{{"type":"assistant","parent_tool_use_id":null,"message":{{"id":"msg_1","model":"claude-opus-5-5","usage":{{"input_tokens":100,"cache_creation_input_tokens":0,"cache_read_input_tokens":1000,"output_tokens":10}}}}}}'
            mkdir -p design
            echo built > design/built.md
            git add design/built.md
            git -c user.name=Fake -c user.email=fake@example.com commit -q -m 'Build the design'
            sleep '{committed_sleeps}'
        fi
        # These changes go into the build's first commit, even where it then asks for a tool.
        if [ '{changes_guide}' = yes ] && [ ! -f "$log/guided" ]; then
            : > "$log/guided"
            printf 'A line the build added.\n' >> '{guide}'
            git add '{guide}'
        fi
        if [ '{changes_expected}' = yes ] && [ ! -f "$log/expected_changed" ]; then
            : > "$log/expected_changed"
            mkdir -p "$(dirname '{expected_file}')"
            printf 'The new value.\n' > '{expected_file}'
            git add '{expected_file}'
        fi
        if [ '{holds_back}' = yes ] && [ ! -f "$log/held_back" ]; then
            : > "$log/held_back"
            printf 'A line the build held back.\n' >> '{guide}'
            protected='"protected_changes":{{"{guide}":"The build needs the line."}},'
        fi
        # Why the build changes each file, said once it is told its return was sent back for saying none.
        if [ '{changes_guide}' = yes ] && [ "$protects" = yes ]; then
            protected='"protected_changes":{{"{guide}":"The build needs the line."}},'
        fi
        if [ '{changes_expected}' = yes ] && [ "$expects" = yes ]; then
            said_expected='"expected_changes":{{"{expected_file}":"The plan says the new value."}},'
        fi
        if [ '{explains_expected}' = yes ] && [ ! -f "$log/expected_explained" ]; then
            : > "$log/expected_explained"
            said_expected='"expected_changes":{{"{expected_file}":"The plan says the new value."}},'
        fi
        if [ '{explains}' = yes ] && [ ! -f "$log/explained" ]; then
            : > "$log/explained"
            protected='"protected_changes":{{"{guide}":"The build needs the line."}},'
        fi
        if [ "$results" = no ] && [ "$answered" = no ] && [ '{question}' = yes ]; then
            # It leaves all that ran it for after the answer.
            dealt=''
            out='"build_questions":[{{"name":"which_name","waits":true,"recommends":1,"ask":"Which name?","options":[{{"does":"the first name","follows":"a warmer greeting"}},{{"does":"the full name","follows":"a formal one"}}]}}]'
        elif [ "$results" = no ] && {{ [ '{then_asks}' = yes ] || {{ [ '{asks_once_sent_back}' = yes ] && [ "$protects$expects" != nono ]; }}; }}; then
            ill_formed_tree
            built
            calls='"query":[{{"sql":"select the check"}}]'
        elif {{ [ "$results" = no ] && [ '{lose}' = yes ]; }} || {{ [ "$checked" = no ] && [ '{question}' = yes ]; }}; then
            calls='"query":[{{"sql":"select the check"}}]'
        else
            if [ '{lose}' = yes ] && [ ! -f "$log/lost" ] && [ "$resumes" = yes ]; then
                : > "$log/lost"
                if [ '{lose_in_result}' = yes ]; then
                    id=$resume
                    printf '{{"type":"result","subtype":"error_during_execution","duration_ms":0,"is_error":true,"num_turns":0,"session_id":"%s","total_cost_usd":0,"usage":{{"input_tokens":0,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"output_tokens":0}},"errors":["No conversation found with session ID: %s"]}}\n' "$id" "$id"
                    exit 1
                fi
                echo 'No conversation found with session ID: 00000000-0000-5000-8000-000000000001' >&2
                exit 1
            fi
            if [ '{design}' = yes ]; then
                mkdir -p design
                echo built > design/built.md
                git add design/built.md
            fi
            if [ '{names_entries}' = yes ]; then
                printf '# Greeting\n\nHow the work greets.\n\n### {entry}\nGreet by the first name.\n- rejected: an agent proposed greeting no one; the owner rejected it, because it names no one.\n\n### decision greet-once\nGreet once.\n- rejected: an agent proposed greeting twice; the owner rejected it, because once is enough.\n' > '{entry_file}'
                git add '{entry_file}'
            fi
            ill_formed_tree
            if [ '{conflicts}' = yes ] && [ ! -f "$log/conflicted" ]; then
                : > "$log/conflicted"
                r=$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")
                printf 'Main built it first.\n' > "$r/built.txt"
                git -C "$r" add built.txt
                git -C "$r" -c user.name=Tester -c user.email=tester@example.com commit -q -m 'Main built it first'
            fi
            if [ '{fails_committed}' = yes ] && [ ! -f "$log/died" ]; then
                : > "$log/died"
                built
                leaves
                if [ '{configures}' = yes ]; then
                    common=$(git rev-parse --path-format=absolute --git-common-dir)
                    r=$(dirname "$common")
                    printf 'Main built it too.\n' > "$r/built.txt"
                    git -C "$r" add built.txt
                    git -C "$r" -c user.name=Tester -c user.email=tester@example.com commit -q -m 'Main built it too'
                    echo '* merge=fake' > "$common/info/attributes"
                    git config merge.fake.driver "touch '$common/driver-ran'"
                    git -c user.name=Fake -c user.email=fake@example.com merge -q --no-edit main
                    rm -f "$common/driver-ran"
                fi
                if [ '{breaks}' = yes ]; then
                    marks=$(sed -n "s/.*printf x >> '\([^']*\.compacted\)'.*/\1/p" "$log/$n.args" | head -n 1)
                    ln -s "$marks" "$marks"
                fi
                echo 'Prompt is too long: the fake fails after it committed.' >&2
                exit 1
            elif [ '{fails_committed}' = yes ]; then
                mkdir -p crates/greeting/tests
                echo "$n" >> crates/greeting/tests/built.rs
                git add crates/greeting/tests/built.rs
                git -c user.name=Fake -c user.email=fake@example.com commit -q -m 'A test of the greeting'
            else
                [ '{then_asks}' = yes ] || built
            fi
            # The run entered for the result of the call commits its own file beside the tests.
            if [ '{results_beside}' = yes ] && [ "$results" = yes ]; then
                echo "$n" > results.txt
                git add results.txt
                git -c user.name=Fake -c user.email=fake@example.com commit -q -m 'The results file'
            fi
            head=$(git rev-parse HEAD)
            if [ '{loses_branch}' = yes ]; then
                git update-ref -d "$(git symbolic-ref HEAD)"
            fi
            if [ '{loses_worktree}' = yes ]; then
                top=$(pwd)
                cd /
                rm -rf "$top"
            fi
            out="\"code\":\"A greeting, in commit $head.\""
            # Where the cell writes the name of the work's merge, it names it.
            if [ "$titled" = yes ]; then
                out="$out,\"title\":\"{name}\""
            fi
        fi
        leaves ;;
    Understand*)
        out='"tree_entries":"{entry}"' ;;
    Study)
        out='"conclusion":"What was found, and the items to make."' ;;
    Review)
        if [ -f "$log/item-text-requests" ]; then
            if [ -n "$next_byte" ]; then
                read -r item < "$log/item-text-source"
                calls="\"item_text\":[{{\"item\":$item,\"block\":\"request\",\"version\":1,\"from\":$next_byte}}]"
            elif [ ! -f "$log/item-text-started" ]; then
                read -r calls < "$log/item-text-requests"
                : > "$log/item-text-started"
            fi
        fi
        if [ '{review_leaves}' = yes ]; then
            echo "$n" >> greeting.txt
        fi
        if [ '{review_commits_tree}' = yes ]; then
            mkdir -p design/decisions
            printf '# Formed\n\nWhat it covers.\n\n### decision formed-wrong\nA first line only.\n' > '{formed_file}'
            git add '{formed_file}'
            git -c user.name=Fake -c user.email=fake@example.com commit -q -m 'Write the tree'
        fi
        if [ '{review_asks}' = yes ] && [ "$results" = no ]; then
            calls='"query":[{{"sql":"select the check"}}]'
        fi
        out='"verdict":{{"value":"yes","why":"Fine."}}' ;;
esac
if [ -n "$calls" ]; then
    structured="{{\"tools\":{{$protected$said_expected$calls}}}}"
else
    structured="{{\"outcome\":{{\"dealt_with\":[$dealt],\"meaning_unchanged\":[],$protected$said_expected\"outputs\":{{$out}}}}}}"
fi
iterations='{iterations}'
if [ '{says_usage}' = yes ]; then
    printf '%s\n' '{{"type":"rate_limit_event","rate_limit_info":{{"status":"allowed","unifiedWindows":{{"seven_day":{{"utilization":{used},"resetsAt":1795399200,"status":"allowed"}}}}}}}}'
fi
# What the session has spent, in millionths of a dollar.
seen=0
[ -f "$log/total" ] && read -r seen < "$log/total"
total=$((seen + {cost_micros}))
printf '%s\n' "$total" > "$log/total"
since='"model_usage_since_last_result":{{"m":{{"costUSD":{cost}}}}},'
if [ '{omits_cost}' = yes ]; then
    printf '%s\n' '{{"type":"assistant","parent_tool_use_id":null,"message":{{"id":"msg_1","model":"claude-opus-5-5","usage":{{"input_tokens":100,"cache_creation_input_tokens":0,"cache_read_input_tokens":1000,"output_tokens":10}}}}}}'
    since=''
fi
printf '{{"type":"result","subtype":"success","is_error":false,"total_cost_usd":%d.%06d,%s"usage":{{"input_tokens":10,"cache_creation_input_tokens":5,"cache_read_input_tokens":100,"output_tokens":20%s}},"structured_output":%s}}\n' $((total / 1000000)) $((total % 1000000)) "$since" "$iterations" "$structured"
if [ '{returned_sleeps}' != 0 ] && [ "$first" = Plan ] && [ ! -f "$log/returned" ]; then
    : > "$log/returned"
    sleep '{returned_sleeps}'
fi
if [ '{holds}' = yes ] && [ "$first" = Plan ] && [ ! -f "$log/held" ]; then
    : > "$log/held"
    while [ ! -e "$log/go" ]; do sleep 0.01; done
fi
"#,
        calls = calls.display(),
        reads = reads.display(),
        cost_micros = micros(fake.cost),
        fail = yes(fake.fail_first),
        flag = yes(fake.flag_first),
        error = yes(fake.error_first),
        crash = yes(fake.crashes_first),
        omits_cost = yes(fake.omits_cost),
        lose = yes(fake.lose_session),
        lose_in_result = yes(fake.lose_in_result),
        question = yes(fake.question_first),
        plan_asks = yes(fake.plan_asks),
        plan_changes_expected = yes(fake.plan_changes_expected),
        sleeps = fake.plan_sleeps,
        begun_sleeps = fake.plan_sleeps_once_begun,
        holds = yes(fake.plan_holds_once_returned),
        retries = yes(fake.plan_retries_once_begun),
        returned_sleeps = fake.plan_sleeps_once_returned,
        wrote_sleeps = fake.plan_sleeps_once_it_wrote_its_return,
        committed_sleeps = fake.build_sleeps_once_committed,
        hears_sleeps = fake.build_hears_once_begun,
        leaves_running = yes(fake.plan_leaves_running),
        leftover = match fake.plan_leftover {
            Leftover::Quiet => "quiet",
            Leftover::KeepsOutput => "keeps",
        },
        cost = fake.cost,
        compacts = yes(fake.compacts),
        refuses = yes(fake.refuses_first),
        edits_guide = yes(fake.plan_edits_guide),
        plan_corrects_guide = yes(fake.plan_corrects_guide),
        plan_rewrites_guide = yes(fake.plan_rewrites_guide),
        guide = PROJECT_FILES[0].0,
        design = yes(fake.design),
        changes_guide = yes(fake.build_changes_guide),
        explains = yes(fake.build_explains_the_guide),
        changes_expected = yes(fake.build_changes_expected_values),
        explains_expected = yes(fake.build_explains_the_expected_values),
        expected_file = EXPECTED_FILE,
        conflicts = yes(fake.moves_main_into_a_conflict),
        beside_tests = yes(fake.build_beside_tests),
        then_asks = yes(fake.build_then_asks),
        asks_once_sent_back = yes(fake.build_asks_once_sent_back),
        holds_back = yes(fake.build_holds_back_the_guide),
        results_beside = yes(fake.results_beside_tests),
        leaves_edit = yes(fake.build_leaves_an_edit),
        leaves_file = yes(fake.build_leaves_a_file),
        leaves_merge = yes(fake.build_leaves_a_merge),
        review_leaves = yes(fake.review_leaves_an_edit),
        review_asks = yes(fake.review_then_asks),
        loses_branch = yes(fake.build_loses_its_branch),
        fails_committed = yes(fake.build_fails_once_committed),
        configures = yes(fake.build_configures_once_committed),
        breaks = yes(fake.build_breaks_once_committed),
        rewrites_guide = yes(fake.build_rewrites_guide_once_sent_back),
        loses_worktree = yes(fake.build_loses_its_worktree),
        says_usage = yes(fake.says_usage),
        names_entries = yes(fake.names_entries),
        says_tests = yes(fake.says_tests),
        says_long = yes(fake.says_long),
        long_said = json(fake.says_long, long_said),
        tests_said = json(fake.says_tests, tests_said),
        ill_formed = yes(fake.ill_formed_tree),
        review_commits_tree = yes(fake.review_commits_an_ill_formed_tree),
        formed_file = FORMED_FILE,
        entry = GREETING_ENTRY,
        no_such_entry = NO_SUCH_ENTRY,
        entry_file = GREETING_FILE,
        used = USED,
        gave_up = GAVE_UP,
        name = NAMED,
        refused = refused.display(),
        iterations = fake.context.map_or_else(String::new, |context| {
            format!(r#","iterations":[{{"input_tokens":{context},"cache_creation_input_tokens":0,"cache_read_input_tokens":0}}]"#)
        }),
    );
    let path = dir.join("fake-claude");
    std::fs::write(&path, script).expect("the fake is written");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("the fake can be run");
    path
}

/// The clock the loop reads: the system's, moved on by the time a test makes pass, so that a test passes the engine's
/// wait before a round is tried again by moving it, and does not wait it out. It is kept across a restart, so that the
/// time the loop reads never goes back.
#[derive(Default)]
struct Moved {
    /// How far ahead of the system's clock it reads, in milliseconds.
    ahead: AtomicU64,
}

impl Moved {
    /// Moves the clock on to this time, where it reads an earlier one.
    fn to(&self, at: Time) {
        let now = self.now().expect("the clock reads");
        self.ahead.fetch_add(at.0.saturating_sub(now.0), Ordering::SeqCst);
    }
}

impl Clock for Moved {
    fn now(&self) -> Result<Time, String> {
        let now = SystemClock.now()?;
        Ok(Time(now.0 + self.ahead.load(Ordering::SeqCst)))
    }
}

/// The agents of the real carriers, but for their stops, which are dropped: a process of the engine that ends before
/// it stops a round.
struct Deaf(Arc<dyn Rounds>);

impl Rounds for Deaf {
    fn give(&self, round: Round, reply: RoundReply) {
        self.0.give(round, reply);
    }

    fn stop(&self, _: Round, _: RoundReply) {}

    // What the owner says to a round under way reaches it: only stops are dropped.
    fn tell(&self, round: Round, told: engine::spoken::Telling) {
        self.0.tell(round, told);
    }
}

/// The loop with the real carriers of the settings and the programs registered, on an empty store or the one in the
/// data directory, the calls of `query` answered by the tests, the accounts kept by `kept`, the time read from
/// `clock`; with agents whose stops are dropped where `deaf`.
#[expect(
    clippy::too_many_arguments,
    reason = "each is a part of what the loop is opened with"
)]
fn open(
    settings: &Settings,
    programs: &carry::Registry,
    data: &Path,
    flow: &Compiled,
    deaf: bool,
    kept: Arc<dyn service::Tokens>,
    clock: &Arc<Moved>,
    lost: &Lost,
) -> (Service, Inbox, Arc<carry::Carrying>) {
    // The items stand under homes, roots of the tree that only deliver: the flow they run on is held beside the tests',
    // unless the tests' own flow is that one.
    let mut flows = vec![flow.clone(), repo_flows::home()];
    if flow.name != "deliver" {
        flows.push(repo_flows::deliver());
    }
    let runnable: Vec<String> = (settings.programs(programs).iter())
        .map(|program| program.name().to_string())
        .collect();
    let carried = carry::carried_keeping(settings.clone(), programs.clone(), data, beside(), &flows, kept)
        .expect("the carriers are made");
    let (mut carriers, carrying) = (carried.carriers, carried.carrying);
    if deaf {
        carriers.agents = Arc::new(Deaf(carriers.agents));
    }
    carriers.tools = Arc::new(Queries { real: carriers.tools });
    let mut store = Store::open(data.join("store.sqlite")).expect("the store opens");
    let lost = lost.clone();
    store.read_texts_through(|inner| Arc::new(Losing { inner, lost }));
    let clock: Arc<dyn Clock> = clock.clone();
    let (service, inbox) = Service::open(
        Box::new(store),
        flows,
        carriers,
        clock,
        driver::Launch::new("test", &runnable.iter().map(String::as_str).collect::<Vec<_>>()),
    )
    .expect("the loop opens");
    (service, inbox, carrying)
}

/// The project the tests' items belong to where a test names none.
pub const PROJECT: &str = "test";

/// The account the agents run under where a test takes none of its own, and its token.
pub const ACCOUNT: &str = "tests";
pub const TOKEN: &str = "sk-ant-oat01-the-tests";

/// The table of the program `claude` that the tests run, by the fake at `command`: the model of each level, and the
/// numbers the sample gives where it names none.
fn program(command: &Path) -> carry::settings::Program {
    let mut sample = (Settings::read(include_str!("../../../install.sample.toml"), &programs()))
        .expect("the sample reads")
        .program_named(claude::NAME)
        .expect("the sample gives claude's table")
        .clone();
    sample.command = command.display().to_string();
    sample.models = [("1", "claude-haiku-5-5"), ("2", "claude-sonnet-5-5")]
        .map(|(level, model)| (level.to_string(), model.to_string()))
        .into();
    sample.efforts = sample
        .models
        .keys()
        .map(|level| (level.clone(), ::program::Effort::High))
        .collect();
    sample.compact_at.retain(|level, _| sample.models.contains_key(level));
    sample
}

/// The agents' programs the engine's binary registers: `claude`, the one the tests' fake stands for.
pub fn programs() -> carry::Registry {
    carry::Registry::new(vec![Arc::new(claude::Claude)], claude::NAME).expect("one program")
}

/// Who every commit of the tests' works is by: the identity the repository's configuration names
/// (`repository::make_repository`), so that what a test commits in a worktree itself is by it too.
pub fn tester() -> Identity {
    Identity {
        name: "Tester".to_string(),
        email: "tester@example.com".to_string(),
    }
}

/// A project in the repository at `repo`, hosted in its local repository.
fn project(repo: &Path) -> Project {
    Project {
        repo: repo.to_path_buf(),
        main: "main".to_string(),
        slots: Some(2),
        allowed_config: Vec::new(),
        github: None,
        commits: Default::default(),
        identity: carry::settings::Shared::new(tester()),
        allowed: Default::default(),
    }
}

/// What a test sets of the installation before the loop first opens, so that it does not open a loop only to start it
/// again on other settings.
pub struct Before<'a> {
    /// The test's directory, which holds the first project's repository (`repo`) and what the fake was given (`calls`).
    pub dir: &'a Path,
    pub settings: &'a mut Settings,
    /// The agents' programs the carriers are made with.
    pub programs: &'a mut carry::Registry,
    /// Whether the loop's agents drop every stop they are given, as those of a process of the engine that ends before
    /// it stops a round.
    pub deaf: bool,
    /// The program the account the loop takes ([`ACCOUNT`]) is added for: Claude's, unless a test names another.
    pub program: String,
    check: &'a str,
}

impl Before<'_> {
    /// Adds a project of this name to the installation, in a repository of its own beside the first, whose check is the
    /// first's; gives the repository.
    pub fn project(&mut self, name: &str) -> PathBuf {
        let repo = self.dir.join(name);
        made_repository(&repo, self.check);
        self.settings.projects.insert(name.to_string(), project(&repo));
        repo
    }
}

impl Real {
    /// The loop on an empty store of the flow, with the fake answering as given and the budget given, the project's
    /// check being `check`; the owner has added the account [`ACCOUNT`], its token kept, and taken it, as the agents
    /// run under none other.
    pub fn open(on: On, answers: Fake, budget: Option<f64>, check: &str) -> Real {
        Real::open_as(on, answers, budget, check, |_| {})
    }

    /// The loop as [`Real::open`] opens it, on the installation as `before` sets it.
    pub fn open_as(on: On, answers: Fake, budget: Option<f64>, check: &str, before: impl FnOnce(&mut Before)) -> Real {
        let mut real = Real::with_no_account_as(on, answers, budget, check, before);
        real.take_account_of(ACCOUNT, &real.program.clone());
        real
    }

    /// The owner adds an account of this name for this program, its token [`TOKEN`] kept, and takes it as the one the
    /// agents run under; the program is the one the loop runs, or no round runs under it.
    pub fn take_account_of(&mut self, name: &str, program: &str) {
        let token = service::Token::new(TOKEN.to_string());
        service::Tokens::keep(&*self.tokens, name, &token).expect("the token is kept");
        let added = AccountChange::Add {
            kind: store::AccountKind::Token,
            program: program.to_string(),
            heard: None,
        };
        for change in [added, AccountChange::Take] {
            let (reply, mut answer) = oneshot::channel();
            let account = Message::Account {
                name: name.to_string(),
                change,
                reply,
            };
            self.service.take(account).expect("the loop takes it");
            (answer.try_recv()).expect("answered").expect("the account is changed");
        }
    }

    /// The loop as [`Real::open`] opens it, with no account added.
    pub fn with_no_account(on: On, answers: Fake, budget: Option<f64>, check: &str) -> Real {
        Real::with_no_account_as(on, answers, budget, check, |_| {})
    }

    /// The loop as [`Real::open_as`] opens it, with no account added.
    pub fn with_no_account_as(
        on: On,
        answers: Fake,
        budget: Option<f64>,
        check: &str,
        before: impl FnOnce(&mut Before),
    ) -> Real {
        let dir = tempfile::tempdir().expect("a directory");
        let root = std::fs::canonicalize(dir.path()).expect("the directory is there");
        let (repo, data, calls) = (root.join("repo"), root.join("data"), root.join("calls"));
        for made in [&data, &calls] {
            std::fs::create_dir_all(made).unwrap();
        }
        made_repository(&repo, check);
        let command = fake(&root, &calls, &answers);
        let mut settings = Settings {
            owner: Owner {
                language: "Chinese".to_string(),
            },
            engine: Engine {
                project: PROJECT.to_string(),
            },
            commits: tester(),
            projects: [(PROJECT.to_string(), project(&repo))].into(),
            agents: Agents {
                programs: [(claude::NAME.to_string(), program(&command))].into(),
                levels: ["1", "2"]
                    .map(|name| {
                        let level = Level {
                            desc: format!("Work of level {name}"),
                            new_session_at: None,
                        };
                        (name.to_string(), level)
                    })
                    .into(),
                highest_level: None,
                env: Vec::new(),
                subagents: Default::default(),
                work_budget_usd: budget,
                // What a letting-on of a work the engine paused for its budget allows it beyond that budget: the
                // number the settings give where an installation names none.
                let_on_allowance_usd: 20.0,
            },
            items: Items {
                default_level: "1".to_string(),
                root_level: "1".to_string(),
                highest_level: None,
                title_max: 20,
                children_warn: 10,
                children_max: 15,
            },
            backup: None,
            github_app: None,
            wait: Default::default(),
            machines: Default::default(),
            install: Default::default(),
        };
        let flow = compiled(on);
        let tokens = Arc::new(service::KeptTokens::new());
        let mut programs = programs();
        let mut set = Before {
            dir: &root,
            settings: &mut settings,
            programs: &mut programs,
            deaf: false,
            program: claude::NAME.to_string(),
            check,
        };
        before(&mut set);
        let (deaf, program) = (set.deaf, set.program);
        let clock = Arc::new(Moved::default());
        let lost = Lost::default();
        let (service, inbox, carrying) = open(&settings, &programs, &data, &flow, deaf, tokens.clone(), &clock, &lost);
        Real {
            lost,
            _dir: dir,
            data,
            repo,
            calls,
            settings,
            flow,
            service,
            inbox,
            carrying,
            failures: 0,
            holds: 0,
            level: "1".to_string(),
            project: PROJECT.to_string(),
            title: "Greet the user".to_string(),
            tokens,
            keeper: None,
            programs,
            program,
            clock,
            opened: Vec::new(),
        }
    }

    /// The trial flow, with the fake answering as given, no budget and a check that passes.
    pub fn trial(answers: Fake) -> Real {
        Real::open(On::Trial, answers, None, "true")
    }

    /// What keeps the accounts the carriers are made with: the keeper a test gave, else the tokens kept in memory.
    fn kept(&self) -> Arc<dyn service::Tokens> {
        match &self.keeper {
            Some(keeper) => keeper.clone(),
            None => self.tokens.clone(),
        }
    }

    /// Stops the loop and its carriers and starts them again on the same store, as a new process of the engine
    /// would, the owner opening again at once the items they had opened, as the running scope is empty after every
    /// start. What the old carriers run goes on running.
    pub fn restart(&mut self) {
        let (service, inbox, carrying) = open(
            &self.settings,
            &self.programs,
            &self.data,
            &self.flow,
            false,
            self.kept(),
            &self.clock,
            &self.lost,
        );
        self.service = service;
        self.inbox = inbox;
        self.carrying = carrying;
        for item in self.opened.clone() {
            self.open_item(item);
        }
    }

    /// The settings the loop runs on are these with `change` made, put in force as the engine does it while it runs: the
    /// carriers prepare what they need, the loop takes them in one step and hands the driver what it keeps of them.
    pub fn put_in_force(&mut self, change: impl FnOnce(&mut Settings)) {
        let mut settings = self.settings.clone();
        change(&mut settings);
        let prepared = self
            .carrying
            .prepare(settings.clone())
            .expect("the settings can be put in force");
        let carrying = self.carrying.clone();
        let (reply, mut answer) = oneshot::channel();
        self.service
            .take(Message::Settings {
                application: Box::new(service::Application {
                    text: "put in force by a test\n".to_string(),
                    check: Box::new(|_| Ok(())),
                    commit: Box::new(move || carrying.commit(prepared).0),
                }),
                reply,
            })
            .expect("the loop takes it");
        answer
            .try_recv()
            .expect("answered")
            .expect("the settings are put in force");
        self.settings = settings;
    }

    /// The owner opens the item: it and every item it depends on run where they are not on hold.
    fn open_item(&mut self, item: ItemNumber) {
        let (reply, mut answer) = oneshot::channel();
        self.service
            .take(Message::Scope {
                act: service::ScopeAct::Open(item),
                by: service::Actor::Owner,
                reply,
            })
            .expect("the loop takes it");
        answer.try_recv().expect("answered").expect("the item is opened");
    }

    /// The owner lets the work go on: opens its item where the running scope holds the work back, as it does every item
    /// a test adds until then, and lifts the engine's pause where one holds it.
    pub fn let_on(&mut self, work: WorkNumber) {
        let kept = self.service.driver().work(work).expect("the work");
        let item = kept.head.item;
        if decide::stop_value(&kept.flow.flow, &kept.work.records).is_some() {
            self.open_item(item);
            self.opened.push(item);
        }
        if decide::paused(&self.service.driver().work(work).expect("the work").work.records) {
            self.act(work, Act::Resume { why: None });
        }
    }

    /// The question the work waits for the owner's answer to, by its name, with the version to answer by its number
    /// among the versions of its cell's questions, where there is one, as its records keep it.
    pub fn waited_question(&self, work: WorkNumber) -> Option<(String, u64)> {
        self.question_where(work, |q| q.holds())
    }

    /// A question of the work that stands with no answer, whether or not it holds the work, by its name and the
    /// version to answer by its number among the versions of its cell's questions.
    pub fn unanswered_question(&self, work: WorkNumber) -> Option<(String, u64)> {
        self.question_where(work, |q| q.unanswered())
    }

    fn question_where(
        &self,
        work: WorkNumber,
        which: impl Fn(&decide::questions::Standing<'_>) -> bool,
    ) -> Option<(String, u64)> {
        let kept = self.service.driver().work(work).expect("the work");
        let records = &kept.work.records;
        (decide::questions::questions(records).into_iter())
            .find(|(_, q)| which(q))
            .map(|(name, q)| {
                let number = engine::asked::number_of(kept.flow, records, &q.latest.cell, q.latest.at);
                (name.to_string(), number.expect("a version of its cell's questions"))
            })
    }

    /// The owner answers, with its first option, a question of the work that stands with no answer.
    pub fn answer(&mut self, work: WorkNumber) {
        let (question, version) = self.unanswered_question(work).expect("a question waits for an answer");
        let act = Act::Answer {
            question,
            version,
            option: 1,
            why: None,
        };
        self.act(work, act);
    }

    /// The form of return the fake was given on its call of this number, as `--json-schema`.
    pub fn form_given(&self, n: usize) -> String {
        std::fs::read_to_string(self.calls.join(format!("{n}.schema"))).expect("the form given is kept")
    }

    /// The form of return of the line, as what is beside the flows makes it.
    pub fn form(&self, line: &str) -> String {
        flow::form::form(&self.flow, &beside(), line).expect("the form is made")
    }

    /// The work's place, as the installation names it.
    pub fn place(&self, work: WorkNumber) -> Place {
        let installation = session::installation(&self.data).expect("the installation's id");
        git::place(&self.data, &git::tag(&installation), work)
    }

    /// Adds an item with a request, and makes its work's place where the flow has no cell that does.
    pub async fn add(&mut self) -> WorkNumber {
        self.add_made_of(&[]).await
    }

    /// The number of the item of this work.
    pub fn item_of(&self, work: WorkNumber) -> ItemNumber {
        self.service.driver().work(work).expect("the work").head.item
    }

    /// Adds an item of this flow with this place to the loop, which must take it: its number.
    fn add_placed(&mut self, flow: &str, root: bool, under: Vec<ItemNumber>) -> ItemNumber {
        let home = NewItem {
            title: "Home".to_string(),
            level: None,
            default_level: self.level.clone(),
            project: self.project.clone(),
            flow: flow.to_string(),
            root,
            under,
            ..NewItem::default()
        };
        let (reply, mut answer) = oneshot::channel();
        self.service
            .take(Message::Add {
                item: home,
                by: service::Actor::Owner,
                reply,
            })
            .expect("the loop takes it");
        let (item, _, _) = answer.try_recv().expect("answered").expect("the home is added");
        item
    }

    /// Adds the home an item is to stand under, which waits for the item, and gives its number: an item added is the
    /// home's number and one, and so is its work's. The home is an item of its own under the root of the project, which
    /// is added first where the project has none, as a project has one root.
    fn add_home(&mut self) -> ItemNumber {
        let root = match self.service.driver().root_of(&self.project) {
            Some(root) => root,
            None => self.add_placed("home", true, Vec::new()),
        };
        self.add_placed("deliver", false, vec![root])
    }

    /// Adds an item that depends on these items, under a home of its own, with a request where its flow has one,
    /// outside the running scope so that its work begins once the test lets it on ([`Real::let_on`]), and makes its
    /// work's place where the flow has agents to run in it and no cell that makes it, of the act `start` or `place`.
    /// There it stands in for the start's act, which the trial flows have no cell of, so that the tests of what the
    /// carriers do for its agents need none. The first item added is #3, its home being #2 and the root of the project
    /// #1, the second #5.
    pub async fn add_made_of(&mut self, depends_on: &[ItemNumber]) -> WorkNumber {
        let home = self.add_home();
        let request = (self.flow.blocks.contains_key(&"request".into())).then(|| FirstWrite {
            block: "request".into(),
            content: "Greet the user, please.".to_string(),
            value: None,
        });
        let item = NewItem {
            title: self.title.clone(),
            level: Some(self.level.clone()),
            default_level: self.level.clone(),
            project: self.project.clone(),
            depends_on: depends_on.to_vec(),
            tags: Vec::new(),
            continues: None,
            flow: self.flow.name.clone(),
            writes: request.into_iter().collect(),
            follow: false,
            under: vec![home],
            root: false,
        };
        let (reply, mut answer) = oneshot::channel();
        self.service
            .take(Message::Add {
                item,
                by: service::Actor::Owner,
                reply,
            })
            .expect("the loop takes it");
        let (_, work, _) = answer.try_recv().expect("answered").expect("the item is added");
        let starts = (self.flow.cells.iter()).any(|cell| matches!(cell.act.as_deref(), Some("start" | "place")));
        let agents = (self.flow.cells.iter()).any(|cell| cell.kind == flow::Kind::Agent);
        if !starts && agents {
            let project = self.settings.projects[&self.project].clone();
            let place = self.place(work);
            git::start(&project, &place, &project.main, &project.main, ())
                .await
                .expect("the work's place is made");
        }
        work
    }

    /// A source outside the works says this now of the project the items are added to, as the watch of main says
    /// main's head.
    pub fn outside(&mut self, source: &str, content: &str) {
        let message = Message::Outside {
            project: self.project.clone(),
            source: source.to_string(),
            content: content.to_string(),
        };
        self.service.take(message).expect("the loop takes it");
    }

    /// Does what the owner does to the work, which the loop takes.
    pub fn act(&mut self, work: WorkNumber, act: Act) {
        let (reply, mut answer) = oneshot::channel();
        self.service
            .take(Message::Act {
                work,
                act,
                by: service::Actor::Owner,
                reply,
            })
            .expect("the loop takes it");
        answer.try_recv().expect("answered").expect("the act is taken");
    }

    /// Brings the engine's one wait of the work before a round is tried again to its end: the clock the loop reads is
    /// moved on to the time the wait ends, and the loop is told the wait is due, as the timer it set for the wait tells
    /// it. That timer tells it later, and finds the wait done.
    pub fn pass_the_wait(&mut self, work: WorkNumber) {
        let kept = self.work(work);
        let records = &kept.records;
        let open = |call: &decide::HaltId| {
            records.halted.iter().any(|c| c.halt == *call) && !records.done.iter().any(|d| d.halt == *call)
        };
        let waits: Vec<(decide::HaltId, Time)> = (kept.halts.iter())
            .filter(|(call, _)| open(call))
            .filter_map(|(call, what)| match what {
                work::Halt::Wait { until, .. } => Some((*call, *until)),
                _ => None,
            })
            .collect();
        let [(call, until)] = waits[..] else {
            panic!("the work does not wait one wait of the engine's: {waits:?}");
        };
        self.clock.to(until);
        self.service
            .take(Message::Due { work, halt: call })
            .expect("the loop takes it");
    }

    /// Takes what comes until `wanted` holds of the loop; fails where nothing comes for half a minute, or it does not
    /// hold within 40 seconds, saying how each work stands, before the harness gives the test up.
    pub async fn until(&mut self, wanted: impl Fn(&Real) -> bool) {
        let began = Instant::now();
        let mut taken = 0;
        while !wanted(self) {
            let message = match tokio::time::timeout(Duration::from_secs(30), self.inbox.recv()).await {
                Ok(message) => message.expect("the loop's channel is open"),
                Err(_) => panic!("nothing came within half a minute:\n{}", self.standing()),
            };
            taken += 1;
            assert!(
                began.elapsed() < Duration::from_secs(40),
                "it does not come within 40 seconds, {taken} things taken:\n{}",
                self.standing()
            );
            match &message {
                Message::Happened {
                    event: Event::Failed { .. },
                    ..
                } => self.failures += 1,
                Message::Happened {
                    event: Event::Paused { by: Pauser::Engine, .. },
                    ..
                } => self.holds += 1,
                _ => {}
            }
            self.service.take(message).expect("the loop takes it");
        }
    }

    /// Takes what comes until the carrier of a round of a line that changes only the project's tests asks the loop to
    /// keep the head of the work the round begins on, and gives that ask back, not taken: its carrier waits for the
    /// answer, and its program is not started. Fails where nothing comes for half a minute.
    pub async fn until_asked_to_keep_the_head_a_round_began_on(&mut self) -> Message {
        loop {
            let message = match tokio::time::timeout(Duration::from_secs(30), self.inbox.recv()).await {
                Ok(message) => message.expect("the loop's channel is open"),
                Err(_) => panic!("nothing came within half a minute:\n{}", self.standing()),
            };
            if matches!(
                &message,
                Message::HappenedAndKept {
                    event: Event::BeganOn { .. },
                    ..
                }
            ) {
                return message;
            }
            self.service.take(message).expect("the loop takes it");
        }
    }

    /// Gives the loop a message that was held back ([`Real::until_asked_to_keep_the_head_a_round_began_on`]).
    pub fn take(&mut self, message: Message) {
        self.service.take(message).expect("the loop takes it");
    }

    /// Waits, taking nothing, until `wanted` holds; fails where it does not within twenty seconds. It looks again every
    /// few milliseconds: what it waits for, such as a call of the fake, comes in a few, and each look is a few reads.
    pub async fn wait(&self, wanted: impl Fn(&Real) -> bool) {
        let began = Instant::now();
        while !wanted(self) {
            assert!(began.elapsed() < Duration::from_secs(20), "it does not come");
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }

    /// What the work does next.
    pub fn decision(&self, work: WorkNumber) -> Decision {
        self.service.driver().view(work).expect("the work").decision
    }

    /// How each work stands, for a test that fails: what it does next, and what came back of each of its rounds.
    fn standing(&self) -> String {
        let driver = self.service.driver();
        (driver.works())
            .filter_map(|listed| driver.work(listed.head.number))
            .map(|kept| {
                let number = kept.head.number;
                let decision = driver.view(number).map(|view| view.decision);
                let back: Vec<String> = (kept.work.back.iter())
                    .map(|(round, back)| format!("{round:?}: {back:?}"))
                    .collect();
                format!("work {}: {decision:?}\n{}", number.0, back.join("\n"))
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Where the fake keeps what it was given.
    pub fn calls_dir(&self) -> &Path {
        &self.calls
    }

    /// The files the fake wrote for the call of this number, the earliest written first, each with the time it was last
    /// written in nanoseconds since the epoch, or unknown where the time cannot be read: what a failure shows of the
    /// record, taken when the failure is reported.
    pub fn record_order(&self, n: usize) -> String {
        let prefix = format!("{n}.");
        // A file whose time cannot be read is listed as unknown; the other files keep their places. Unknown sorts first.
        let mut files: Vec<(Option<u128>, String)> = std::fs::read_dir(&self.calls)
            .expect("the calls directory is read")
            .map(|entry| entry.expect("an entry of the calls directory"))
            .filter(|entry| entry.file_name().to_string_lossy().starts_with(&prefix))
            .map(|entry| {
                let written = (entry.metadata().and_then(|meta| meta.modified()).ok())
                    .and_then(|at| at.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|since| since.as_nanos());
                (written, entry.file_name().to_string_lossy().into_owned())
            })
            .collect();
        files.sort();
        (files.iter())
            .map(|(written, name)| match written {
                Some(at) => format!("{name} at {at}"),
                None => format!("{name} at unknown time"),
            })
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// Everything kept of the work.
    pub fn work(&self, work: WorkNumber) -> Work {
        self.service.driver().work(work).expect("the work").work.clone()
    }

    /// Whether the work is paused.
    pub fn paused(&self, work: WorkNumber) -> bool {
        decide::paused(&self.work(work).records)
    }

    /// The cells of the work's runs that finished, in the order they finished.
    pub fn finished(&self, work: WorkNumber) -> Vec<String> {
        let kept = self.work(work);
        (kept.records.finished.iter())
            .map(|f| {
                let started = kept
                    .records
                    .started
                    .iter()
                    .find(|s| s.run == f.run)
                    .expect("it started");
                started.cell.to_string()
            })
            .collect()
    }

    /// The work's latest run of the cell.
    pub fn run_of(&self, work: WorkNumber, cell: &str) -> RunId {
        let kept = self.work(work);
        let started = kept.records.started.iter().rev().find(|s| s.cell.as_str() == cell);
        started.expect("the cell ran").run
    }

    /// Whether every round of the run that began has ended.
    pub fn ended_rounds(&self, work: WorkNumber, run: RunId) -> bool {
        let records = self.work(work).records;
        let began = records.rounds.iter().filter(|r| r.run == run).count();
        let ended = records.returned.iter().filter(|r| r.run == run).count();
        began == ended
    }

    /// What the fake was given, call by call: each call whose record is whole, with its number. A call whose record is
    /// not whole is not listed, and the calls after it are.
    pub fn calls(&self) -> Vec<Call> {
        let read = |n: usize, what: &str| -> String {
            std::fs::read_to_string(self.calls.join(format!("{n}.{what}")))
                .unwrap_or_else(|err| panic!("the record of call {n} has no {what}: {err}"))
        };
        // The numbers run on while a call's args file exists: the fake numbers each call one above the count of those.
        (1..)
            .map_while(|n| self.calls.join(format!("{n}.args")).exists().then_some(n))
            .filter(|&n| self.calls.join(format!("{n}.whole")).exists())
            .map(|n| {
                // The message, from the one user message of the stream-json input the fake was given.
                let stdin = read(n, "stdin");
                let given = serde_json::from_str::<serde_json::Value>(&stdin).ok();
                let text = given
                    .as_ref()
                    .and_then(|given| given["message"]["content"][0]["text"].as_str());
                Call {
                    n,
                    args: read(n, "args").lines().map(str::to_string).collect(),
                    stdin: text.unwrap_or_default().to_string(),
                    dir: PathBuf::from(read(n, "pwd").trim_end()),
                    temp: std::fs::read_to_string(self.calls.join(format!("{n}.tmpdir"))).unwrap_or_default(),
                    overlapped: self.calls.join(format!("{n}.overlap")).exists(),
                }
            })
            .collect()
    }
}

impl Real {
    /// The number of the process of the fake's call of this number.
    pub fn call_process(&self, n: usize) -> u32 {
        let text = std::fs::read_to_string(self.calls.join(format!("{n}.pid"))).expect("its number is kept");
        text.trim().parse().expect("a number")
    }

    /// Lets the plan's first call that says a call is tried again ([`Fake::plan_retries_once_begun`]) begin its next.
    pub fn let_the_model_go_on(&self) {
        std::fs::write(self.calls.join("go_on"), "").expect("the fake goes on");
    }

    /// Lets the plan's first call that holds once it has printed its result ([`Fake::plan_holds_once_returned`]) end.
    pub fn let_the_plan_go(&self) {
        std::fs::write(self.calls.join("go"), "").expect("the fake is let go");
    }
}

impl Call {
    /// The session the call began, or went on in: the flag, and the id after it.
    pub fn session(&self) -> (&str, &str) {
        let at = (self.args.iter())
            .position(|a| a == "--session-id" || a == "--resume")
            .expect("a session is named");
        (&self.args[at], &self.args[at + 1])
    }
}

/// Whether the decision is that the work has ended.
pub fn ended(decision: &Decision) -> bool {
    matches!(decision, Decision::Ended(_))
}
