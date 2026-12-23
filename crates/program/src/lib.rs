//! The agents' program as the carrier reaches it (principle `outside-behind-interfaces`): one interface, which each
//! program the agents may run their rounds with implements in a crate of its own, and which the carrier depends on alone,
//! so that no program's own arguments, variables or stream reach the carrier's code (principle
//! `dependencies-one-way`).
//!
//! A program gives what is its own: the arguments and the message of each start of it (a round, a fork, a keep-warm
//! ping, a short request that checks the outside), the variables it reads itself, how it takes the form of a return and
//! what the agents may do, and its stream read into facts: the calls to the model with their tokens, what its results
//! report, the return or why there is none, the session it says it runs in, and what it says of a failure and of the
//! account's usage. What the engine makes of those facts is the carrier's, the same for every program: the environment
//! of every start, what a round cost and whether that is known, the counts of its calls, and the kind of a failure.
//!
//! The programs an installation may run its agents with are those its binary registers ([`Registry`]); the
//! installation's settings name the one in use.

pub mod refuse;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub use decide::run::Failure;
use flow::agents::{Ability, ProgramWords};
use serde_json::Value;

/// Whether a start of the program begins its line's session or goes on in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Begin {
    /// The session is begun.
    New,
    /// The session is gone on in.
    Resume,
}

impl Begin {
    /// The other way, to try once where the program said this one cannot be.
    pub fn other(self) -> Begin {
        match self {
            Begin::New => Begin::Resume,
            Begin::Resume => Begin::New,
        }
    }
}

/// Who gives a session its id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Naming {
    /// The engine: a session is begun under the id the engine works out for it, and gone on in under that id.
    Engine,
    /// The program: it says the id of a session it begins, which the engine records, and a session is gone on in under
    /// the id its tries recorded.
    Program,
}

/// What the agents of a line may do and run, in the words beside the flows, which name no program: the program turns
/// them into its own arguments ([`Program::round`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Permissions {
    /// The line's agents only read.
    pub reads_only: bool,
    /// What the words of `allowed.toml` let the agents do.
    pub may: Vec<Ability>,
    /// The work's worktree, without trailing separators.
    pub worktree: String,
    /// The temporary directory the engine hands the program, without trailing separators.
    pub temp_dir: String,
    /// The commands a round is refused, each a command with the start of its arguments, each refused whole whatever a
    /// word allows: what every agent is refused, with the program's own commands, then the project's heavy commands.
    pub commands: Vec<String>,
    /// The commands a line that only reads is refused besides, each a command with the start of its arguments: those
    /// that change the repository. Refused only where the line only reads.
    pub changes: Vec<String>,
}

/// The git commands that change the repository, which a line that only reads is refused.
pub const GIT_CHANGES: [&str; 19] = [
    "add",
    "commit",
    "reset",
    "checkout",
    "switch",
    "restore",
    "stash",
    "merge",
    "rebase",
    "rm",
    "mv",
    "cherry-pick",
    "revert",
    "tag",
    "branch",
    "worktree",
    "apply",
    "am",
    "clean",
];

impl Permissions {
    /// The permissions of a line that only reads or that writes: what the words of `allowed.toml`, `may`, let it do,
    /// with `worktree` the work's worktree, `temp_dir` the temporary directory the engine hands the program, and the
    /// commands a round of its project is refused, `commands`, each refused whole, whatever a word allows; a line that
    /// only reads is refused the git commands that change the repository besides ([`GIT_CHANGES`]). A directory is
    /// taken without its trailing separators, so that the same directory is written the same however it was given.
    pub fn of(reads_only: bool, may: &[Ability], worktree: &Path, temp_dir: &Path, commands: &[String]) -> Permissions {
        let bare = |dir: &Path| dir.to_string_lossy().trim_end_matches('/').to_string();
        Permissions {
            reads_only,
            may: may.to_vec(),
            worktree: bare(worktree),
            temp_dir: bare(temp_dir),
            commands: commands.to_vec(),
            changes: GIT_CHANGES.iter().map(|g| format!("git {g}")).collect(),
        }
    }
}

/// The files a round's hooks read and write, which the carrier keeps beside the round: the program is given hooks of its
/// own that use them, where it has hooks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hooks<'a> {
    /// The file a compaction of the session within the round is marked in, by a byte added to it.
    pub marks: &'a Path,
    /// A single line from the tool definitions. Empty for a ping, a fork, or a round with no such tools.
    pub after_compaction: &'a str,
    /// The file the owner's words to the round wait in, as the hook after a use of a tool gives them
    /// ([`Program::words`]).
    pub waiting: &'a Path,
    /// Where the hook moves the words it gives, without the number and the extension: as the first `<given>.<n>.json`
    /// there is none of.
    pub given: &'a Path,
    /// The file a hook of a program whose stream tells no call of the model appends a line to for each call, which the
    /// carrier reads into the round's stream as the lines come, in the order they come ([`Reader::line`]).
    pub calls: &'a Path,
}

impl Hooks<'_> {
    /// What a shell hook does after marking a compaction. Print the reminder literally, with a fixed format,
    /// so even a tool description that includes a quote or a percent sign remains plain text.
    pub fn reminder(&self) -> String {
        match self.after_compaction {
            "" => String::new(),
            text => format!(" && printf '%s' '{}'", text.replace('\'', "'\\''")),
        }
    }
}

/// The reasoning efforts a round may run at, as the programs' command lines name them. One name is not one amount of
/// thinking on two models, so an effort is set beside the model it is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Effort {
    Low,
    Medium,
    High,
    Xhigh,
    Max,
}

impl Effort {
    /// Every effort, the least first.
    pub const ALL: [Effort; 5] = [Effort::Low, Effort::Medium, Effort::High, Effort::Xhigh, Effort::Max];

    /// The effort's name, as it is written and as the command line takes it.
    pub fn name(self) -> &'static str {
        match self {
            Effort::Low => "low",
            Effort::Medium => "medium",
            Effort::High => "high",
            Effort::Xhigh => "xhigh",
            Effort::Max => "max",
        }
    }
}

/// A model the program says it runs: the name its command line takes, and the efforts of [`Effort`] it runs at.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Model {
    pub name: String,
    pub efforts: Vec<Effort>,
}

impl Model {
    /// The model of this name, at those of the efforts named that a level may be set to: a program may name others,
    /// such as one that hands the work out to agents of its own, which the engine could neither count nor stop.
    pub fn at<'a>(name: &str, efforts: impl Iterator<Item = &'a str>) -> Model {
        let named: Vec<&str> = efforts.collect();
        Model {
            name: name.to_string(),
            efforts: (Effort::ALL.into_iter())
                .filter(|effort| named.contains(&effort.name()))
                .collect(),
        }
    }
}

/// What a round's start of the program is made of.
#[derive(Clone, Debug)]
pub struct RoundStart<'a> {
    /// The model, as the installation's settings name it for the program.
    pub model: &'a str,
    /// The reasoning effort, where the try recorded one.
    pub effort: Option<&'a str>,
    /// The line's system prompt, the same for every round of a session.
    pub system: &'a str,
    /// The form of return of the round's flow, as JSON schema: the same for every round of every cell of it.
    pub form: &'a str,
    pub permissions: &'a Permissions,
    /// What the hook before a use of a tool refuses, and says.
    pub guard: &'a refuse::Guard,
    pub hooks: &'a Hooks<'a>,
    /// A directory of this start's own, which no other start uses, for the files it names ([`Start::files`]): the
    /// carrier makes it as it writes them.
    pub dir: &'a Path,
    /// An explicit compaction request in tokens. None leaves compaction to the program's model.
    pub compact_at: Option<u64>,
    /// The session's id, where it has one: the one the engine works out for it where the engine names sessions, else
    /// the one its tries recorded; none of a session the program is to begin and name.
    pub session: Option<&'a str>,
    pub begin: Begin,
    /// The round's message.
    pub message: &'a str,
}

/// What the short request that checks the outside is made of: a single answer of the model, kept in no session.
#[derive(Clone, Debug)]
pub struct CheckStart<'a> {
    pub model: &'a str,
    /// What it asks.
    pub message: &'a str,
}

/// A start of the program, as the program makes it: its arguments, its standard input, the files its arguments name
/// that the carrier writes before it starts the program, each by its path and its bytes, and how many messages it gives
/// the program. The carrier builds its environment itself, the same way for every program and every start
/// ([`Program::variables`], [`Program::directory`], [`Program::token`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Start {
    pub args: Vec<String>,
    pub stdin: Vec<u8>,
    pub files: Vec<(PathBuf, Vec<u8>)>,
    /// How many messages the start gives the program, in its standard input or its arguments, each answered by a
    /// result of its own: a fork's question is answered once its stream holds this many results.
    pub messages: usize,
}

/// Information an isolated fork's program reports separately from its ordinary usage stream.
#[derive(Debug, PartialEq, Eq)]
pub enum ForkExchange {
    /// The program reported how it starts, under this version of itself.
    Ready(String),
    Unsafe(ForkIsolation),
    Receipt(String),
    ModelCall,
    Return(Option<String>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ForkIsolation {
    Version,
    /// The program's start report listed a tool besides the return.
    Tools,
    /// The model called a tool besides the return.
    ToolCalled,
    Connectors,
    Protocol,
}

/// What a rehearsal of an isolated fork is made of: the program run first against a local stand-in for the model's
/// service, on a copy of the session, to see what it would send.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rehearsal {
    /// The variables that point the program at the stand-in and at the rehearsal's own directory of settings, with a
    /// made-up credential.
    pub environment: Vec<(String, String)>,
    /// The program's directory of settings and sessions, empty but for what the rehearsal puts in it.
    pub directory: PathBuf,
    /// The directory the program starts in.
    pub work: PathBuf,
    /// Files no request may hold: the carrier writes in each a marker of its own.
    pub plants: Vec<PathBuf>,
    /// The message after the opening, which asks for planted files the way the program would attach them.
    pub message: String,
}

/// A recorded session cut where a fork begins.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CutSession {
    /// The session up to the message the fork begins at, byte for byte, then one message of the carrier's own.
    pub session: Vec<u8>,
    /// Text of the history at the cut, which a request of the resumed session holds.
    pub history: String,
}

/// What a stand-in for the model's service answers a request with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StandInAnswer {
    pub status: u16,
    pub content_type: &'static str,
    pub body: Vec<u8>,
    /// Whether the request is a call of the model, whose content the carrier judges.
    pub model_call: bool,
}

/// What a call of the model sent, as the carrier judges it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SentRequest {
    pub tools: Vec<String>,
    /// Every text of each message, in order.
    pub messages: Vec<String>,
}

/// The tokens of one call to the model, as its program reports them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tokens {
    /// Sent fresh: neither read from the cache nor written to it.
    pub input: u64,
    /// Written to the cache to be kept a short while (five minutes).
    pub written_short: u64,
    /// Written to the cache to be kept long (an hour).
    pub written_long: u64,
    /// Whether the program wrote to the cache and did not say how long what it wrote is kept: it is then all counted in
    /// `written_short`, as it is priced, and how much of it is kept long is not known.
    pub split_unsaid: bool,
    /// Read from the cache.
    pub read: u64,
    /// That came back.
    pub output: u64,
}

impl Tokens {
    /// The whole prompt: what was sent fresh, written to the cache and read from it.
    pub fn prompt(&self) -> u64 {
        self.input + self.written_short + self.written_long + self.read
    }
}

/// A call to the model, as the program's stream tells it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Call {
    /// The model, as the program names it; empty where no line named it yet.
    pub model: String,
    pub tokens: Tokens,
    /// How many results the stream held when the call began: the call is spent in the span the result of this number
    /// ends, counting from none, and a call after the last result belongs to none.
    pub span: usize,
    /// Whether the line that gave the call's tokens did not give each of its counts, or a subagent made the call,
    /// whose lines do not count what came back: what `tokens` holds is then not what the call took, and what the call
    /// cost at its model's price is not known.
    pub unreadable: bool,
    /// Whether the counts of the call's prompt were not given: `tokens` then does not say how long the prompt was.
    pub prompt_unknown: bool,
    /// Whether a subagent made the call: its prompt is not the context of the session.
    pub subagent: bool,
}

/// The prompt of a call to the model, in tokens: what was sent fresh, read from the cache and written to it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Prompt {
    pub fresh: u64,
    pub read: u64,
    pub written: u64,
}

/// What a result the program printed reports.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reported {
    /// What the program spent since the result before it, in millionths of a dollar; none where it says none.
    pub since: Option<u64>,
    /// What the whole session had cost by it, in millionths of a dollar; none where it says none.
    pub total: Option<u64>,
    /// The tokens of the calls it answered since the result before it, as it says them, nothing where it says nothing.
    pub usage: Usage,
    /// Why it cannot be read as a result where it cannot.
    pub unreadable: Option<String>,
    /// Whether some count of what the calls it answered took is not known: `usage` then holds at least what they took
    /// as far as it is known.
    pub uncounted: bool,
}

/// The tokens a result says its calls came to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Usage {
    /// Sent fresh.
    pub input: u64,
    /// Written to the cache.
    pub written: u64,
    /// Of `written`, what is kept long (an hour), where the program says.
    pub written_long: u64,
    /// Whether some of `written` is of no said lifetime ([`Tokens::split_unsaid`]).
    pub split_unsaid: bool,
    /// Read from the cache.
    pub read: u64,
    /// That came back.
    pub output: u64,
    /// Thought in, where it says.
    pub thinking: Option<u64>,
    /// The turns.
    pub turns: u64,
    /// The prompt of its last call, read from the cache or not, where it says.
    pub context: Option<u64>,
}

/// What the program says, in its first line, of itself: its version, and the names of the tools and the agents it gave
/// the model, in the order it gave them, where it says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Begun {
    pub version: Option<String>,
    pub tools: Option<Vec<String>>,
    pub agents: Option<Vec<String>>,
}

/// How an account signs the agents' program in: with a token or key the owner pastes, or in a login directory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    Token,
    Login,
}

/// A window of an account's usage, as the service names it.
#[derive(Clone, Debug, PartialEq)]
pub struct Window {
    pub name: String,
    /// How much of it is used, from 0 to 1, where said.
    pub utilization: Option<f64>,
    /// When it resets, in milliseconds since the start of 1970, where said.
    pub resets: Option<u64>,
    /// Whether the account's calls are let through without a warning.
    pub allowed: bool,
    /// Whether the service refuses the account's calls in it: a window that is neither allowed nor refused lets them
    /// through with a warning.
    pub refused: bool,
    /// Whether it is the window an unused quota is lost at, which resets last of the account's windows: the one the
    /// engine compares the accounts by. The program says it, by what it knows of its service's windows.
    pub lapses: bool,
    /// How long one cycle of the window is, in milliseconds, where the program knows it: its reset names when the cycle
    /// ends, and this when it began.
    pub length: Option<u64>,
}

/// What a line of the program's stream says of the usage of the account it runs under.
#[derive(Clone, Debug, PartialEq)]
pub enum UsageSaid {
    /// The windows it names, in the order of their names.
    Windows(Vec<Window>),
    /// That the account is at its limit, naming no window, with when it resets where said.
    Limit { resets: Option<u64> },
    /// A whole-account limit and the windows the provider reported alongside it.
    WindowsAndLimit { windows: Vec<Window>, resets: Option<u64> },
}

/// What one line of the stream said that the carrier tells as it comes.
#[derive(Clone, Debug, PartialEq)]
pub enum Said {
    /// A call of the session's own agent began, with its prompt where the program gave each of its counts: a
    /// subagent's is not the session's, and is not said.
    Own(Option<Prompt>),
    /// The usage of the account the program runs under.
    Usage(UsageSaid),
    /// The program compacted the session of the session's own agent: what the calls after it go on in is a summary,
    /// which the prompt cache holds none of.
    Compacted,
    /// The round is to be stopped, as failed for this kind of cause: the program will not end by itself, as one that
    /// waits for the network without end does not.
    Stop(Failure),
    /// The program reported an error it has not ended the round for, as it retries a call, with what it said; none once
    /// it goes on.
    Error(Option<String>),
}

/// What a line of the stream was, as the program's reader took it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    /// Whether it is kept with the round: one that is not changes nothing of what the stream holds, calls and cost
    /// included, and kept lines alone read again as all of them did.
    pub kept: bool,
    pub said: Vec<Said>,
    /// The place in [`Reader::calls`] of the first call the line added or changed, where it did either: the calls
    /// before it are as they were before the line, so that whoever works something out of each call needs to work out
    /// only the calls from it on. None where the line changed no call.
    pub calls_from: Option<usize>,
}

/// What the stream says of a round's failure in fields of its own rather than words, as the program's reader reads
/// them: what the carrier tells the kind of the failure by, the same for every program, before the words of what the
/// program reported ([`Program::words`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Fields {
    /// The kind the program's own kind of the error tells, where it tells one.
    pub error: Option<Failure>,
    /// Whether the program's own kind of the error is a rate limit: the account's usage limit or a throttle, as a rate
    /// limit's status is.
    pub limited: bool,
    /// The kind the service's typed kind of the error tells, where it tells one.
    pub api_error: Option<Failure>,
    /// Whether the account's requests were refused: its usage limit is reached.
    pub refused: bool,
    /// When the usage limit resets, in milliseconds since the start of 1970, where the stream said.
    pub resets: Option<u64>,
    /// The kind why the round ended tells, where it tells one.
    pub ending: Option<Failure>,
    /// The status the service answered the call that failed with, where it answered.
    pub status: Option<u16>,
    /// Whether the program printed its result. One that printed none crashed, or was stopped.
    pub printed: bool,
    /// Whether the program said it began, having read its input.
    pub began: bool,
}

impl Fields {
    /// The kind of cause the fields tell; none where they tell none, and the status and the words decide. The round's
    /// own error comes before a refusal of the account's requests, and that before why the round ended.
    pub fn kind(&self) -> Option<Failure> {
        (self.api_error)
            .or(self.error)
            .or_else(|| self.refused.then_some(Failure::UsageLimit))
            .or(self.ending)
    }
}

/// Why the stream holds no return to take: a sentence in the words beside the flows, and what the program itself
/// reported of it, in no word of the engine's, which the kind of the failure is told by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoReturn {
    pub kind: NoReturnKind,
    pub why: String,
    pub report: String,
}

/// What the reader established when it could not take a structured return.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoReturnKind {
    MissingResult,
    ProgramError,
    MissingReturn,
    Unreadable,
}

/// What a line at the end of a kept stream is, as the page reads a try's result back from the stream's end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    /// The program's result.
    Result,
    /// A line of the program's own that may follow its result, which is passed over.
    After,
    /// Anything else that is a line of the program's: the stream has no result yet, as of a try under way or stopped.
    Other,
    /// A line that is no text or no JSON, which the program's lines are: the end of the stream cannot be told, so that
    /// it is not taken for one that has no result yet.
    Unreadable,
}

/// What the page shows of a try's result, as the program printed it.
#[derive(Clone, Debug, PartialEq)]
pub enum Shown {
    /// The program said the try failed: why, where it said; none where it gave no reason.
    Failed(Option<String>),
    /// What the try returned.
    Returned {
        /// The agent's closing words, where they are not the structured return itself.
        text: Option<String>,
        /// The structured return, where there is one.
        structured: Option<Value>,
        /// What the program printed of how the try went, each by the key it printed it under, with its value, a number or
        /// a text, in the order the program's reader gives them (Claude's in the order its result is read, Codex's by
        /// key): what the result does not say is not here.
        printed: Vec<(String, Value)>,
    },
}

/// What a line of the stream says the agent did, as the page follows a round.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Done {
    /// It used a tool, on what the tool's input names, where it names anything.
    Tool { name: String, on: Option<String> },
    /// It said this.
    Said(String),
    /// The program compacted its session.
    Compacting,
}

/// A program's stream, read line by line into facts.
pub trait Reader: Send {
    /// Takes one line of the stream, without its newline.
    fn line(&mut self, line: &[u8]) -> Line;
    /// Whether the stream gave any line.
    fn is_empty(&self) -> bool;
    /// How many lines of the stream the reader could not read as the program's output: lines that are no text or no
    /// JSON. Each may have held a call to the model, so what the stream took is not known where there is any.
    fn unreadable(&self) -> usize;
    /// Each call to the model, in the order they came. The carrier asks for them on every line that changes what the
    /// stream holds, so a reader keeps them as it gives them rather than making them again.
    fn calls(&self) -> &[Call];
    /// What each result the program printed reports, in order: the latest message's last, where it has one
    /// ([`Reader::has_result`]). Asked for as often as the calls, and kept in the same way.
    fn results(&self) -> &[Reported];
    /// The return the program took, or, where it gave up on it, its last attempt; or why there is none, in these words.
    /// Asked only where the stream holds a result that can be read.
    fn returned(&self, words: &ProgramWords) -> Result<Value, NoReturn>;
    /// Whether the message being answered has its result: the program may be given more than one message, each
    /// answered by a result of its own, and the latest message's is the one a return is read from.
    fn has_result(&self) -> bool;
    /// What the latest result says as its text, as a fork's answer is read where the program gives it no return.
    fn answer(&self) -> Option<String>;
    /// What the stream said of the round's failure in its own fields.
    fn fields(&self) -> Fields;
    /// The program's error report for a message that has no result yet, where the stream gave one.
    fn unfinished_error(&self) -> Option<&str> {
        None
    }
    /// The error reported by the completed message before the current one, where that message failed.
    fn previous_message_failure(&self) -> Option<(String, Fields)> {
        None
    }
    /// Whether the service has answered a call of the round's main loop with a message that is no error.
    fn answered(&self) -> bool;
    /// What the program said of itself as it began, once it has read its input; none before.
    fn begun(&self) -> Option<&Begun>;
    /// The session the program says it runs in, where a line named it.
    fn session(&self) -> Option<&str>;
    /// The way the program refused to begin the session or to go on in it, where all the stream holds says so.
    fn refusal(&self) -> Option<Begin>;
}

/// An agents' program: what each start of it is made of, how its stream reads, and what it is.
pub trait Program: Send + Sync {
    /// The name the installation's settings and the records give it.
    fn name(&self) -> &str;

    /// Who gives a session its id.
    fn naming(&self) -> Naming;
    /// Whether a fork may begin at an earlier round's last message of its session, and not only at its end: it is
    /// given the session as it stood at that message, even where the program compacted the session after the round
    /// (`research/fork-before-compaction.md`).
    fn forks_at_earlier_round(&self) -> bool;

    /// How many messages a fork is sent, each of which reads the session.
    fn fork_messages(&self) -> usize;

    /// A round's start, in the session as `round` says.
    fn round(&self, round: &RoundStart) -> Start;
    /// A fork of the session of `round`, which changes nothing of the session: begun at the message `begins` names, or
    /// at the session's end for none. A program that can send two messages sends the shared opening `first` before
    /// `question`. A program that takes one message sends `question` alone.
    /// The program's own return is the fork's answer, and every other tool is refused.
    fn fork(&self, round: &RoundStart, begins: Option<&str>, first: Option<&str>, question: &str) -> Start;

    /// Start a fork at a proved message and accept later messages over its input stream. Unsupported by default.
    fn isolated_fork(&self, _round: &RoundStart, _message: &str, _opening: &str) -> Option<Start> {
        None
    }

    /// Variables required to disable implicit access in the isolated fork.
    fn isolated_environment(&self) -> Vec<(String, String)> {
        Vec::new()
    }

    fn fork_message(&self, _text: &str) -> Option<Vec<u8>> {
        None
    }

    fn fork_exchange(&self, _line: &[u8]) -> Option<ForkExchange> {
        None
    }

    /// A rehearsal of an isolated fork under `root`, against the stand-in at `url`. Unsupported by default.
    fn rehearsal(&self, _root: &Path, _url: &str) -> Option<Rehearsal> {
        None
    }

    /// Whether a variable of the environment a round is given is kept from a rehearsal: a credential, or a way past the
    /// stand-in.
    fn kept_from_rehearsal(&self, _variable: &str) -> bool {
        false
    }

    /// The file of this session in the program's directory `directory`, as a path under it.
    fn session_file(&self, _directory: &Path, _session: &str) -> Result<PathBuf, String> {
        Err("The program's sessions cannot be read.".into())
    }

    /// The session file's text cut at the message `message`, then holding a message of the text `after`.
    fn cut_session(&self, _session: &[u8], _message: &str, _after: &str) -> Result<CutSession, String> {
        Err("The program's sessions cannot be cut.".into())
    }

    /// The stand-in's answer to a request of this path.
    fn stand_in(&self, _path: &str) -> StandInAnswer {
        StandInAnswer {
            status: 404,
            content_type: "application/json",
            body: b"{}".to_vec(),
            model_call: false,
        }
    }

    /// The tools a call of an isolated fork offers the model: the program's own for its return.
    fn rehearsed_tools(&self) -> &'static [&'static str] {
        &[]
    }

    /// What a call of the model sent; none where the request cannot be read.
    fn sent_request(&self, _body: &[u8]) -> Option<SentRequest> {
        None
    }

    /// The message boundary for isolated reading, where the whole stream proves it.
    fn last_isolated_message(&self, _stream: &[u8]) -> Result<Option<String>, String> {
        Err("The program cannot prove the isolated fork's message boundary.".into())
    }
    /// A keep-warm ping of the session of `round`, gone on in in place with every tool but the return refused, so that
    /// it changes nothing in the worktree, its message `round.message`.
    fn ping(&self, round: &RoundStart) -> Start;
    /// The short request that checks the outside under an account.
    fn check(&self, check: &CheckStart) -> Start;

    /// A reader of its stream.
    fn reader(&self) -> Box<dyn Reader>;
    /// The last message of a round in its session, as the round's whole stream names it: where a fork of the session
    /// begins that holds nothing of what came after. None where the stream names none; why, where a line after the last
    /// that names one cannot be read, as it may name a later message.
    fn last_message(&self, stream: &[u8]) -> Result<Option<String>, String>;
    /// What a line at the end of a kept stream is ([`Ending`]).
    fn ending(&self, line: &[u8]) -> Ending;
    /// What the page shows of a result the program printed; or why it is no result.
    fn shown(&self, result: &[u8]) -> Result<Shown, String>;
    /// What a line of the stream says the agent did; nothing of a line that says nothing of it.
    fn done(&self, line: &[u8]) -> Vec<Done>;
    /// Whether what the program said on its standard error, printing nothing on its standard output, means the session
    /// cannot be begun or gone on in the way `begin` says, and is to be tried the other way.
    fn refuses(&self, begin: Begin, said: &str) -> bool;
    /// The kind of a failure that the words of what the program reported tell, where they tell one.
    fn words(&self, report: &str) -> Option<Failure>;
    /// Whether the program gave up on the round's return, having refused every attempt at it, as its fields say or, for
    /// a version of it that does not say, its words do.
    fn gave_up(&self, report: &str, fields: &Fields) -> bool;
    /// When a usage limit the program reported resets, in milliseconds since the start of 1970, as the words of its
    /// report give it, read by the clock `now` and the time zones `offset` gives the distance from UTC of, the local one
    /// for none; none where they give none.
    fn resets_at(&self, report: &str, now: u64, offset: &dyn Fn(Option<&str>) -> Option<i64>) -> Option<u64>;

    /// What the hook gives a round's session of the owner's words, as the program takes what a hook prints after a use
    /// of a tool.
    fn words_given(&self, context: &str) -> String;
    /// The words a hook's output of [`Program::words_given`] gives, where it gives any.
    fn words_of(&self, given: &str) -> Option<String>;

    /// The variables every start of the program is given of its own, set by the engine: they come after the engine's
    /// own and before the project's.
    fn variables(&self) -> Vec<(String, String)>;
    /// The variable that names the program's directory of settings and sessions to it, where it reads one.
    fn directory(&self) -> Option<&str>;
    /// The variable that gives the program the token of the account it runs under.
    fn token(&self) -> &str;
    /// Whether the program reads a variable of this name itself, as its token, its directory, its endpoint or its
    /// model: neither the settings nor a project's declaration may give it one.
    fn owns(&self, variable: &str) -> bool;
    /// Whether a variable of this name gives the program a credential it takes above the account's token, which would
    /// run every round under that credential: the program runs under no credential but the owner's accounts.
    fn credential(&self, variable: &str) -> bool;
    /// Every reason the program's own settings in its directory are wrong, each a sentence; none where they are right.
    fn directory_faults(&self, directory: &Path) -> Vec<String>;
    /// Takes out of the program's own directory, `directory`, what it must be rid of before any start runs in it; why
    /// where it cannot, the directory then left as it was. The engine calls it as it starts, before any program runs.
    /// What the program writes there while the engine runs stays until its next start: emptying it before each start
    /// would rewrite a file that another round's program may be writing.
    fn prepare_directory(&self, _directory: &Path) -> Result<(), String> {
        Ok(())
    }
    /// The arguments, put before all of a start's own, that name the service's address to the program, from `env`, the
    /// variables the start is given; none for a program that reads the address from those variables itself.
    fn address_arguments(&self, _env: &[(String, String)]) -> Vec<String> {
        Vec::new()
    }
    /// The sentence the page shows under the form that adds an account: how the owner gets the token to paste, given
    /// the command the program is started by.
    fn adding(&self, command: &str) -> String;
    /// How long a token lasts from when it is added, in milliseconds; none where it has no end.
    fn token_life_ms(&self) -> Option<u64>;
    /// The host and port of the agents' service, as the variables the program is given, `env`, name it or else the
    /// program's own, which a look at the network connects to.
    fn service(&self, env: &dyn Fn(&str) -> Option<String>) -> String;

    /// How the owner signs the program in in a directory of an account's own, `command` being the command the program
    /// is started by; none where its accounts are tokens alone.
    fn logins(&self, _command: &str) -> Option<LoginWay> {
        None
    }
    /// Every reason a login directory of an account is wrong, each a sentence: what in it would run a round under
    /// something other than the flow's rules, as a guide the program reads into every session itself. The sign-in
    /// ([`LoginWay::file`]) is no fault there.
    fn login_faults(&self, _directory: &Path) -> Vec<String> {
        Vec::new()
    }
    /// Whether the program says the usage of an account that signs it in this way, in windows: in its stream
    /// ([`Said::Usage`]) or by the short start of [`Program::usage_start`].
    fn reports_usage(&self, _sign: Sign) -> bool {
        true
    }
    /// The short start that asks the service for the usage of the account the program runs under, for a program whose
    /// stream does not say it; none where the stream does, or where the program has none to ask. It is made beside the
    /// check's short request, and alone once a call has been made under the account.
    fn usage_start(&self) -> Option<Start> {
        None
    }
    /// Whether this line of what [`Program::usage_start`] prints is the answer it waits for, which the carrier reads
    /// before it ends the program: the program may take its input to be done with only once it has answered.
    fn usage_answered(&self, _line: &[u8]) -> bool {
        false
    }
    /// What all that [`Program::usage_start`] printed says of the account's usage, `now` being the time of the read in
    /// milliseconds since 1970, which what it says of a time is held to; or why it says none, in a sentence.
    fn usage_read(&self, _output: &[u8], _now: u64) -> Result<UsageSaid, String> {
        Err(format!(
            "the program {} has no way to read an account's usage",
            self.name()
        ))
    }

    /// The short start that asks the program which models it runs. It asks no model anything and needs no account.
    fn models_start(&self) -> Start;
    /// Whether this line of what [`Program::models_start`] prints is the answer it waits for, at which the program is
    /// ended.
    fn models_answered(&self, line: &[u8]) -> bool;
    /// The models that what [`Program::models_start`] printed names, in the program's own order, each once; or why it
    /// names none, in a sentence.
    fn models_read(&self, output: &[u8]) -> Result<Vec<Model>, String>;
    /// Whether the program takes a model by this name.
    fn knows_model(&self, model: &str) -> bool;
    /// The model a name is of, as prices and the prompt cache know it: the program may name one model more than one
    /// way.
    fn model_of<'a>(&self, name: &'a str) -> &'a str;
    /// How long the program keeps a session in its prompt cache after its last call, in milliseconds; none where it
    /// keeps none.
    fn cache_ms(&self) -> Option<u64>;
    /// The contexts, in tokens, the program takes as where it compacts a session: the least and the most.
    fn compact_range(&self) -> (u64, u64);
    /// For a fork or a line that starts fresh, defer compaction as far as the program permits.
    /// A program whose models already do so needs no override.
    fn deferred_compaction(&self) -> Option<u64> {
        Some(self.compact_range().1)
    }
    /// How the service prices a model's tokens in the program's calls, from what a token sent fresh costs.
    fn price_shape(&self) -> PriceShape;
    /// Whether the program reports what its rounds cost. One that does not is priced from the installation's settings,
    /// which give each of its models' prices.
    fn reports_cost(&self) -> bool;
}

/// How the owner signs a program in, for a program whose sign-in has no long-lived token to paste: in a directory of its
/// own for the account, in which the program keeps the sign-in as a file, and renews it itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoginWay {
    /// What the owner runs in a terminal, with the program's directory variable ([`Program::directory`]) set to the
    /// account's directory, to sign in: the program's command and its argument, as `codex login`.
    pub command: String,
    /// The file in the directory that holds the sign-in, which is there once the owner has signed in.
    pub file: &'static str,
}

/// How the service prices a model's tokens, each as a number of tokens sent fresh: a write to the cache kept a short
/// while, one kept as long as the program keeps a session there ([`Program::cache_ms`]), a token that comes back,
/// where it is the same share on every model, and none where it differs from model to model, which the model's prices
/// in the settings then give. A read from the cache costs a share of a token sent fresh that differs from model to
/// model, which the work's own reports tell, and is at most `read_most`, on any of the service's models. A call whose
/// prompt is long may cost more, as `long` says.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PriceShape {
    pub written_short: f64,
    pub written_long: f64,
    pub output: Option<f64>,
    pub read_most: f64,
    pub long: Option<LongContext>,
}

/// The dearer rates of a call whose prompt, tokens read from the cache included, is more than `above` tokens: every
/// token sent in it, fresh, written or read, costs `input_times` its price, and every one that comes back
/// `output_times`. It is the program's and not a model's, so it is true only of models priced so: a model with one rate
/// for every prompt is priced too high above the line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LongContext {
    pub above: u64,
    pub input_times: f64,
    pub output_times: f64,
}

/// The programs a binary registers, by their names, with the one that ran the tries recorded before tries recorded
/// their program.
#[derive(Clone)]
pub struct Registry {
    programs: BTreeMap<String, Arc<dyn Program>>,
    earlier: String,
}

impl Registry {
    /// The registry of these programs, `earlier` naming the one that ran what was recorded before tries recorded their
    /// program, which is one of them.
    pub fn new(programs: Vec<Arc<dyn Program>>, earlier: &str) -> Result<Registry, String> {
        let mut by_name = BTreeMap::new();
        for program in programs {
            let name = program.name().to_string();
            if by_name.insert(name.clone(), program).is_some() {
                return Err(format!("two programs are registered as {name}"));
            }
        }
        if !by_name.contains_key(earlier) {
            return Err(format!("no program is registered as {earlier}"));
        }
        Ok(Registry {
            programs: by_name,
            earlier: earlier.to_string(),
        })
    }

    /// The program of this name, where one is registered.
    pub fn get(&self, name: &str) -> Option<&Arc<dyn Program>> {
        self.programs.get(name)
    }

    /// The program that ran what was recorded before tries recorded their program.
    pub fn earlier(&self) -> &Arc<dyn Program> {
        &self.programs[&self.earlier]
    }

    /// The names of the programs, in order.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.programs.keys().map(String::as_str)
    }

    /// Each program, in the order of its name.
    pub fn programs(&self) -> impl Iterator<Item = &Arc<dyn Program>> {
        self.programs.values()
    }
}
