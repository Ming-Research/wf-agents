//! The agents' program's command line, as a round is run with it, the same for every program: the environment of every
//! start of it, which session a round begins or goes on in, the files its hooks read and write, and its stream read,
//! by the program's own reader ([`program::Reader`]), into what came back and what it took. What a start's arguments
//! and message are, and how its stream's lines read, are the program's ([`program::Program`]); what the engine makes of
//! them, the cost of a round and whether it is known, the counts of its calls and what is taken as the return, is here,
//! once for every program.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use decide::{BlockId, RunId, Seq};
use driver::{Said, Window};
use flow::Compiled;
use flow::agents::{ProgramWords, fill};
use program::{Begin, Fields, NoReturnKind, Program, Reader, Reported};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use work::{Spent, Time, Took, Work, sessions};

use crate::account::{self, Credential};
use crate::cost;
use crate::settings::Agents;

/// What the owner says to a round while it runs, given to its session right after the next use of one of the
/// program's own tools: the runner puts it in one file ([`Words::put`]), as the program's hook prints it, and the hook
/// the program runs after each use of a tool moves that file aside, as the first `<given>.<n>.json` there is none of,
/// and prints it, which the program adds to the session. The hook needs nothing but the shell and these files, so that
/// what runs the agents may be apart from the engine. Which versions of the owner's words each file holds is kept beside
/// them, in a file the program never reads, by the digest of what the file says ([`Words::given`]): whoever reads what
/// the hook gave, the process of the engine that put the words or one after it, reads it there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Words {
    /// The file the words wait in, as the hook prints them.
    pub waiting: PathBuf,
    /// Where the words the hook gave are moved, without the number and the extension.
    pub given: PathBuf,
}

/// The files a round's hooks read and write, as the program is given them: `calls` the one a hook of a program whose
/// stream tells no call appends a line to for each call ([`program::Hooks::calls`]). A hook marks each compaction
/// with one byte in `marks`. Only a round with tools can have a reminder of how to request missing details.
pub fn hooks<'a>(marks: &'a Path, words: &'a Words, calls: &'a Path, after_compaction: &'a str) -> program::Hooks<'a> {
    program::Hooks {
        marks,
        after_compaction,
        waiting: &words.waiting,
        given: &words.given,
        calls,
    }
}

/// Something put for the hook to give and not taken back, as the versions file keeps it: the digest of what the hook is
/// to print ([`work::digest`]), and the versions of the owner's words it says.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Put {
    digest: String,
    versions: Vec<(BlockId, Seq)>,
}

impl Words {
    /// Where what was put is kept with its versions, in the order it was put: beside what the hook gave.
    fn versions(&self) -> PathBuf {
        self.given.with_extension("said.json")
    }

    /// Where the hook moved what it gave the `n`th time, the first being one.
    fn given_at(&self, n: usize) -> PathBuf {
        let mut at = self.given.clone().into_os_string();
        at.push(format!(".{n}.json"));
        PathBuf::from(at)
    }

    /// What was put and not taken back, in the order it was put; nothing where nothing was.
    async fn puts(&self) -> std::result::Result<Vec<Put>, String> {
        let at = self.versions();
        match tokio::fs::read(&at).await {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", at.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(e) => Err(format!("{}: {e}", at.display())),
        }
    }

    /// Keeps what was put, whole or not at all.
    async fn keep(&self, puts: &[Put]) -> std::result::Result<(), String> {
        let at = self.versions();
        let named = |path: &Path, e: std::io::Error| format!("{}: {e}", path.display());
        let bytes = serde_json::to_vec(puts).map_err(|e| format!("{}: {e}", at.display()))?;
        let part = at.with_extension("json.part");
        tokio::fs::write(&part, bytes).await.map_err(|e| named(&part, e))?;
        tokio::fs::rename(&part, &at).await.map_err(|e| named(&at, e))
    }

    /// Takes what waits for the hook from where it waits, the hook not having moved it, and gives what it says; none
    /// where nothing waits. A rename either takes it whole or finds that the hook has moved it.
    async fn take(&self) -> std::result::Result<Option<String>, String> {
        let taking = self.waiting.with_extension("json.taking");
        match tokio::fs::rename(&self.waiting, &taking).await {
            Ok(()) => {
                let text =
                    (tokio::fs::read_to_string(&taking).await).map_err(|e| format!("{}: {e}", taking.display()))?;
                (tokio::fs::remove_file(&taking).await).map_err(|e| format!("{}: {e}", taking.display()))?;
                Ok(Some(text))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("{}: {e}", self.waiting.display())),
        }
    }

    /// Puts what is said, which says these versions of the owner's words, where the hook reads it, as the program's
    /// hook is to print it: what the program adds to the session after a use of a tool. What waits there still is
    /// taken back first and given before it, with its versions, so that one file holds everything said. The versions
    /// are kept before the file is put, so that whatever the hook gives has them. One writer puts at a time.
    pub async fn put(
        &self,
        said: &str,
        versions: &[(BlockId, Seq)],
        program: &dyn Program,
    ) -> std::result::Result<(), String> {
        let named = |path: &Path, e: std::io::Error| format!("{}: {e}", path.display());
        let mut puts = self.puts().await?;
        let mut context = String::new();
        let mut with = Vec::new();
        if let Some(waited) = self.take().await? {
            if let Some(text) = program.words_of(&waited) {
                context.push_str(&text);
                context.push_str("\n\n");
            }
            let digest = work::digest(&waited);
            if let Some(at) = puts.iter().rposition(|put| put.digest == digest) {
                with = puts.remove(at).versions;
            }
        }
        context.push_str(said);
        let output = program.words_given(&context);
        with.extend_from_slice(versions);
        puts.push(Put {
            digest: work::digest(&output),
            versions: with,
        });
        self.keep(&puts).await?;
        // Written whole beside it and renamed into place, so that the hook never moves a file half written.
        let part = self.waiting.with_extension("json.part");
        tokio::fs::write(&part, output).await.map_err(|e| named(&part, e))?;
        tokio::fs::rename(&part, &self.waiting)
            .await
            .map_err(|e| named(&self.waiting, e))
    }

    /// Takes back what waits for the hook, once the program has ended and its hook runs no more, as a process of the
    /// engine that ended may have left it: gives whether something waited there, which the hook never gave, and whose
    /// versions stay new.
    pub async fn take_back(&self) -> std::result::Result<bool, String> {
        let Some(waited) = self.take().await? else {
            return Ok(false);
        };
        let mut puts = self.puts().await?;
        let digest = work::digest(&waited);
        if let Some(at) = puts.iter().rposition(|put| put.digest == digest) {
            puts.remove(at);
            self.keep(&puts).await?;
        }
        Ok(true)
    }

    /// What the hook gave, in the order it gave it: the versions each file it moved says, as they were put. A file
    /// whose versions were not kept, as one given before they were, is given apart, its words not known to be given.
    pub async fn given(&self) -> std::result::Result<(Vec<(BlockId, Seq)>, Vec<PathBuf>), String> {
        let mut puts = self.puts().await?;
        let (mut versions, mut unknown) = (Vec::new(), Vec::new());
        for n in 1.. {
            let at = self.given_at(n);
            let text = match tokio::fs::read_to_string(&at).await {
                Ok(text) => text,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => break,
                Err(e) => return Err(format!("{}: {e}", at.display())),
            };
            let digest = work::digest(&text);
            match puts.iter().position(|put| put.digest == digest) {
                Some(put) => versions.extend(puts.remove(put).versions),
                None => unknown.push(at),
            }
        }
        Ok((versions, unknown))
    }
}

/// The variables of the engine's environment the programs the engine starts are always given: what a program needs to
/// find its tools, its home and its language. Nothing else of the engine's environment reaches them, unless the
/// settings name it. The agents' program is the exception for `HOME`: [`environment`] gives it the engine's own home,
/// never this one (decision agents-have-a-home-of-their-own); and for `TMPDIR`: a start for a work is given the work's
/// own temporary directory in place of the engine's.
pub const KEPT: [&str; 7] = ["PATH", "HOME", "USER", "LANG", "TMPDIR", "TERM", "SHELL"];

/// The variable that holds a program's home directory.
pub const HOME: &str = "HOME";

/// The variables git takes a commit's author and its committer from, above every configuration and every `-c`: the
/// engine gives every round's git the installation's `[commits]` in them (decision
/// every-commit-is-by-the-installations-identity), so the settings may not keep them of the engine's environment for
/// the agents' program, nor a project's declaration set them.
pub const COMMIT_IDENTITY: [&str; 4] = [
    "GIT_AUTHOR_NAME",
    "GIT_AUTHOR_EMAIL",
    "GIT_COMMITTER_NAME",
    "GIT_COMMITTER_EMAIL",
];

/// The variables `gh` takes a login from, or the place it looks for one: the settings may not keep them of the engine's
/// environment for the agents' program, which would hand it the owner's GitHub login again (decision
/// agents-have-a-home-of-their-own).
pub const GITHUB_LOGIN: [&str; 6] = [
    "GH_TOKEN",
    "GITHUB_TOKEN",
    "GH_ENTERPRISE_TOKEN",
    "GITHUB_ENTERPRISE_TOKEN",
    "GH_CONFIG_DIR",
    "XDG_CONFIG_HOME",
];

/// The environment a start of the program is given, in place of the engine's own: of the engine's variables, those
/// [`KEPT`] but `HOME`, every `LC_*`, and those the settings name; then `HOME` as the engine's own empty home in the
/// data directory, `data` ([`account::home`]), never the owner's, so that what lies under it, such as the login of
/// `gh`, is not there; then the program's own ([`Program::variables`]); the variables the project's declaration names,
/// `declared`; the program's directory of settings and sessions, where the program reads one: the engine's, in `data`
/// ([`account::profile`]), or, for an account of a login directory, that directory, in which the program reads its
/// sign-in itself; the token of the account the start runs under, where its credential is one, which is given nowhere
/// else; and last, the variables every agent's program has beside the flows, `refused` (`agents/refused.toml`), which
/// nothing before it can change. Every start of every program is given its environment here, so that each has them.
pub fn environment(
    agents: &Agents,
    program: &dyn Program,
    data: &Path,
    engine: impl IntoIterator<Item = (String, String)>,
    declared: &BTreeMap<String, String>,
    refused: &BTreeMap<String, String>,
    credential: &Credential,
) -> Vec<(String, String)> {
    let kept = |name: &str| {
        name != HOME
            && (KEPT.contains(&name) || name.starts_with("LC_") || agents.env.iter().any(|named| named == name))
    };
    let mut env: Vec<(String, String)> = engine.into_iter().filter(|(name, _)| kept(name)).collect();
    env.sort();
    env.push((HOME.to_string(), account::home(data).to_string_lossy().into_owned()));
    env.extend(program.variables());
    env.extend(declared.iter().map(|(name, value)| (name.clone(), value.clone())));
    if let Some(variable) = program.directory() {
        let profile = account::profile(data);
        env.push((
            variable.to_string(),
            credential.directory(&profile).to_string_lossy().into_owned(),
        ));
    }
    if let Some(token) = credential.token() {
        env.push((program.token().to_string(), token.secret().to_string()));
    }
    env.extend(refused.iter().map(|(name, value)| (name.clone(), value.clone())));
    env
}

/// What is wrong with the variables a project's declaration names for every round's command line, each said with where
/// it is written: a name that is no name of a variable; one the engine owns, which it keeps of its environment, sets
/// itself or gives the program, among them what every agent's program has beside the flows (`refused`); one the
/// installation's settings name to keep (`agents.env`: `named`), which a declared value would silently override; one
/// an agents' program reads itself ([`Program::owns`]); and a value that holds a NUL, which ends a string of a process's
/// environment, so that no program can be started with it. Any other value is none. Each is held to every program the
/// installation names, `programs`, so that taking another into use leaves the declaration right.
pub fn environment_faults(
    declared: &BTreeMap<String, String>,
    named: &[String],
    refused: &BTreeMap<String, String>,
    programs: &[Arc<dyn Program>],
) -> Vec<String> {
    let at = format!("{} [environment]", flow::agents::DECLARATION);
    // The variables the engine gives every start of a program: its own, the one that names its directory and the one
    // that gives it a token, which `owns` of the program may forget.
    let own: Vec<(String, String)> = (programs.iter())
        .flat_map(|program| {
            let mut given = program.variables();
            given.extend(program.directory().map(|name| (name.to_string(), String::new())));
            given.push((program.token().to_string(), String::new()));
            given
        })
        .collect();
    let mut faults = Vec::new();
    for (name, value) in declared {
        if value.contains('\0') {
            faults.push(format!(
                "{at}: {name} holds a NUL in its value, with which no program can be started"
            ));
        }
        let shell = name.starts_with(|c: char| c == '_' || c.is_ascii_alphabetic())
            && name.chars().all(|c| c == '_' || c.is_ascii_alphanumeric());
        if !shell {
            faults.push(format!("{at}: {name:?} is no name of a variable"));
        } else if KEPT.contains(&name.as_str())
            || name.starts_with("LC_")
            || COMMIT_IDENTITY.contains(&name.as_str())
            || own.iter().any(|(own, _)| own == name)
            || refused.contains_key(name)
        {
            faults.push(format!(
                "{at}: {name} is the engine's own, which it gives every round itself"
            ));
        } else if named.contains(name) {
            faults.push(format!(
                "{at}: {name} is one the installation's agents.env keeps of the engine's environment, which a declared value would override"
            ));
        } else if programs.iter().any(|program| program.owns(name)) {
            faults.push(format!(
                "{at}: {name} is read by the agents' program itself, which it would change in a round beside what the records name"
            ));
        }
    }
    faults
}

/// What is wrong with the variables the installation's settings keep of the engine's environment for the agents'
/// program (`agents.env`: `named`) where one is a variable every agent's program has beside the flows (`refused`): the
/// program would be given the flow's value, not the engine's, so the setting would say what is not so. Each is said
/// with where it is written.
pub fn kept_faults(named: &[String], refused: &BTreeMap<String, String>) -> Vec<String> {
    (named.iter())
        .filter(|name| refused.contains_key(*name))
        .map(|name| {
            format!(
                "agents.env: {name} is one the flows give every agent's program (agents/refused.toml), which a kept \
                 value would not be"
            )
        })
        .collect()
}

/// The session a round runs in, as the records say: which of its line's sessions, and whether the round begins it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InSession {
    pub number: u32,
    pub begin: Begin,
}

/// The session the round of this number of the run of a cell on the line runs in: it goes on in it where an earlier
/// round of the line in the same session put its message into it, having reached the model or its program having said
/// it took the message in (`work::sessions::wrote_into`).
pub fn in_session(flow: &Compiled, work: &Work, line: &str, run: RunId, number: usize) -> InSession {
    let (session, begins) = sessions::of_round(work, line, on_line(flow, work, line), run, number);
    InSession {
        number: session,
        begin: if begins { Begin::New } else { Begin::Resume },
    }
}

/// Whether a round of the work is of the line, as the flow places the cell of its run.
pub fn on_line<'a>(flow: &'a Compiled, work: &'a Work, line: &'a str) -> impl Fn(RunId, usize) -> bool + 'a {
    move |run: RunId, _: usize| {
        let cell = work.records.started.iter().find(|s| s.run == run).map(|s| &s.cell);
        let spec = cell.and_then(|cell| flow.cells.iter().find(|spec| spec.id == *cell));
        spec.and_then(|spec| spec.line.as_deref()) == Some(line)
    }
}

/// What a round's program printed, read: the structured return, and what the round took.
#[derive(Clone, Debug, PartialEq)]
pub struct Read {
    pub structured: Value,
    pub spent: Spent,
}

/// Why what the program printed is no result to take, with what the round took where the result could be read: an
/// error, or a result with no structured return, still says what the call cost, and the call is paid for all the
/// same. Where the stream holds no result to be read, what the round took is what its calls' tokens cost at their
/// model's prices; none where it made none. What the stream said of the service's errors in its own fields comes with
/// it, whatever was read.
#[derive(Debug)]
pub struct NoResult {
    pub kind: NoReturnKind,
    /// Why there is no return, as a sentence in the words beside the flows.
    pub why: String,
    /// What the program itself reported of it, in no word of the engine's: what the kind of the failure is told by, so
    /// that changing the words beside the flows changes no kind.
    pub report: String,
    pub spent: Option<Spent>,
    pub said: Fields,
}

/// The calls of the session's own agent to the model, as the program's stream tells their prompts: a call made by a
/// subagent is left out, its context not being the session's.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Calls {
    /// How many.
    pub count: u32,
    /// The first's prompt: what it read from the cache, and its whole, in tokens; none where there is no call or the
    /// first did not tell its prompt.
    pub first: Option<(u64, u64)>,
    /// The latest's whole prompt.
    pub last: Option<u64>,
    /// The tokens the prompt rose by from each call to the next, each rise counted, a fall taking none back.
    pub added: u64,
    /// The tokens of the prompts sent fresh, read from the cache and written to it, over the calls.
    pub fresh: u64,
    pub read: u64,
    pub written: u64,
    /// Whether the program compacted the session before the first call: the first call goes on in a summary, and what
    /// it read from the cache is only what no compaction changes.
    pub compacted_first: bool,
}

impl Calls {
    /// Takes a call, with its prompt where it told it: one that did not is counted and adds nothing else.
    fn take(&mut self, prompt: Option<program::Prompt>) {
        self.count += 1;
        let Some(program::Prompt { fresh, read, written }) = prompt else {
            return;
        };
        let whole = fresh + read + written;
        (self.fresh, self.read, self.written) = (self.fresh + fresh, self.read + read, self.written + written);
        if self.count == 1 {
            self.first = Some((read, whole));
        }
        if let Some(last) = self.last {
            self.added += whole.saturating_sub(last);
        }
        self.last = Some(whole);
    }
}

/// What the stream says of the usage of the account, as the engine knows usage.
pub fn usage(said: program::UsageSaid) -> Said {
    let windows = |windows: Vec<program::Window>| {
        windows
            .into_iter()
            .map(|window| Window {
                name: window.name,
                utilization: window.utilization,
                resets: window.resets.map(Time),
                allowed: window.allowed,
                refused: window.refused,
                lapses: window.lapses,
                length: window.length,
            })
            .collect()
    };
    match said {
        program::UsageSaid::Windows(read) => Said::Windows(windows(read)),
        program::UsageSaid::Limit { resets } => Said::Limit {
            resets: resets.map(Time),
        },
        program::UsageSaid::WindowsAndLimit { windows: read, resets } => Said::WindowsAndLimit {
            windows: windows(read),
            resets: resets.map(Time),
        },
    }
}

/// The program's stream as it comes, line by line, read by the program's reader: and from what it reads, the calls of
/// the session's own agent to the model, each as it tells its prompt, the usage of the account, and what the stream
/// cost.
pub struct Stream {
    /// The program the stream is of, which reads it.
    program: Arc<dyn Program>,
    reader: Box<dyn Reader>,
    /// The calls of the session's own agent.
    pub own: Calls,
    /// What the latest line that said anything of the usage of the account the program runs under said.
    usage: Option<Said>,
    /// How many lines said anything of the usage.
    usages: usize,
    /// What the tokens of each model cost, by the program's name and the model's name as prices know it
    /// ([`Program::model_of`]): as the
    /// program's earlier reports of the work's calls on it tell them ([`driver::prices::learned_all`]), or, for a
    /// program that reports no cost, as the installation's settings give them. A call of one of them that the program
    /// reports no cost of is priced at them ([`Stream::cost`]). A call of a model not here has a cost that is not known
    /// ([`Stream::unpriced`]).
    pub learned: BTreeMap<driver::prices::Priced, driver::prices::Prices>,
    /// Why the program is to be stopped, as a line of its stream said, with what the line said: the round is failed as
    /// of that kind of cause ([`program::Said::Stop`]).
    stopped: Option<(decide::run::Failure, String)>,
    /// The error the program reported and has not gone on from ([`program::Said::Error`]).
    error: Option<String>,
    /// What the calls the reader holds cost, kept as the lines come: only the calls a line added or changed are priced
    /// again ([`program::Line::calls_from`]).
    priced: Priced,
}

/// What the calls of a stream cost at their models' prices, by the span each is spent in, as of the prices it was worked
/// out with. The stream keeps one, and works the same out afresh where its prices are not those it was worked out with.
#[derive(Clone, Debug, Default)]
struct Priced {
    /// The prices it was worked out with.
    with: BTreeMap<driver::prices::Priced, driver::prices::Prices>,
    /// Each call, in order, as it was priced.
    calls: Vec<PricedCall>,
    /// By span: what its calls cost, how many there are, and how many of them cost what is not known.
    spans: Vec<Span>,
}

/// One call as it was priced.
#[derive(Clone, Copy, Debug)]
struct PricedCall {
    span: usize,
    price: Option<u64>,
    /// Whether what the call cost is not known: its tokens were not read, or its model has no prices.
    unknown: bool,
}

/// What the calls of one span cost.
#[derive(Clone, Copy, Debug, Default)]
struct Span {
    usd: u64,
    calls: usize,
    unknown: usize,
}

impl Priced {
    /// Prices again the calls of `calls` from `from` on, at these prices, keeping the pricing of those before it. A
    /// pricing made at other prices is made again from the first call.
    fn update(
        &mut self,
        program: &Arc<dyn Program>,
        learned: &BTreeMap<driver::prices::Priced, driver::prices::Prices>,
        calls: &[program::Call],
        from: usize,
    ) {
        let from = if self.with == *learned {
            from.min(self.calls.len())
        } else {
            0
        };
        if from == 0 {
            self.with = learned.clone();
        }
        for gone in self.calls.drain(from..) {
            let span = &mut self.spans[gone.span];
            // default: a call with no price added nothing to the span's sum, so taking it away takes nothing away.
            span.usd -= gone.price.unwrap_or(0);
            span.calls -= 1;
            span.unknown -= usize::from(gone.unknown);
        }
        for call in &calls[from..] {
            let price = price_of(program, learned, call);
            let unknown = call.unreadable || price.is_none();
            if self.spans.len() <= call.span {
                self.spans.resize(call.span + 1, Span::default());
            }
            let span = &mut self.spans[call.span];
            // default: a call with no price adds nothing to the sum; `unknown` above says it has none.
            span.usd += price.unwrap_or(0);
            span.calls += 1;
            span.unknown += usize::from(unknown);
            self.calls.push(PricedCall {
                span: call.span,
                price,
                unknown,
            });
        }
    }

    /// What the calls of the span cost; nothing where it has none.
    fn span(&self, span: usize) -> Span {
        // default: a span none of whose calls were read costs nothing and holds no call of unknown price.
        self.spans.get(span).copied().unwrap_or_default()
    }
}

/// What the call cost at the prices of its model as the program's earlier reports tell them, or the settings give them;
/// none where they do not price its model, or it has none.
fn price_of(
    program: &Arc<dyn Program>,
    learned: &BTreeMap<driver::prices::Priced, driver::prices::Prices>,
    call: &program::Call,
) -> Option<u64> {
    let priced = (program.name().to_string(), program.model_of(&call.model).to_string());
    let prices = learned.get(&priced)?;
    cost::at(prices, &cost::Tokens::from(call.tokens), program.price_shape())
}

impl std::fmt::Debug for Stream {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Stream")
            .field("program", &self.program.name())
            .field("own", &self.own)
            .finish_non_exhaustive()
    }
}

impl Stream {
    /// The stream of the program, read from its first line.
    pub fn of(program: &Arc<dyn Program>) -> Stream {
        Stream {
            program: program.clone(),
            reader: program.reader(),
            own: Calls::default(),
            usage: None,
            usages: 0,
            learned: BTreeMap::new(),
            stopped: None,
            error: None,
            priced: Priced::default(),
        }
    }

    /// Takes one line of the stream, without its newline, and says whether the line is kept with the round, as the
    /// program's reader says: a line that is not changes nothing of what the stream holds, calls and cost included.
    pub fn line(&mut self, line: &[u8]) -> bool {
        self.line_with_usage(line, |_| {})
    }

    /// Takes a line and gives each usage report to its reader as it comes. An empty line is no line of the program's: it
    /// is not kept and changes nothing. The one place that says so, for every way a stream is fed.
    pub fn line_with_usage(&mut self, line: &[u8], mut observed: impl FnMut(&Said)) -> bool {
        if line.is_empty() {
            return false;
        }
        let read = self.reader.line(line);
        if let Some(from) = read.calls_from {
            self.priced
                .update(&self.program, &self.learned, self.reader.calls(), from);
        }
        for said in read.said {
            match said {
                program::Said::Own(prompt) => self.own.take(prompt),
                program::Said::Compacted => self.own.compacted_first |= self.own.count == 0,
                program::Said::Usage(said) => {
                    let said = usage(said);
                    observed(&said);
                    self.usage = Some(said);
                    self.usages += 1;
                }
                program::Said::Error(message) => self.error = message,
                program::Said::Stop(kind) => {
                    if self.stopped.is_none() {
                        self.stopped = Some((kind, String::from_utf8_lossy(line).into_owned()));
                    }
                }
            }
        }
        read.kept
    }

    /// The error the program reported and has not gone on from; none where it reported none or went on.
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// Why the program is to be stopped, as the first line of its stream that said so said, with what that line said;
    /// none where none did.
    pub fn stopped(&self) -> Option<&(decide::run::Failure, String)> {
        self.stopped.as_ref()
    }

    /// The program the stream is of.
    pub fn program(&self) -> &Arc<dyn Program> {
        &self.program
    }

    /// What the program said of itself as it began: its version, the tools and the agents it gave the model.
    pub fn begun(&self) -> Option<&program::Begun> {
        self.reader.begun()
    }

    /// How many messages the program ended with a result.
    pub fn results(&self) -> usize {
        self.reader.results().len()
    }

    /// Whether the stream reports a model call in this input message, counting the first as one. An incomplete span
    /// or an unreadable stream cannot establish the absence of a report.
    pub fn message_calls(&self, message: usize) -> Option<bool> {
        let span = message.checked_sub(1)?;
        let result = self.reader.results().get(span);
        if self
            .reader
            .calls()
            .iter()
            .rev()
            .take_while(|call| call.span >= span)
            .any(|call| call.span == span)
            || result.is_some_and(|result| has_tokens(result.usage))
        {
            Some(true)
        } else {
            result
                .filter(|result| !result.uncounted && result.unreadable.is_none() && self.reader.unreadable() == 0)
                .map(|_| false)
        }
    }

    /// Whether the program said, as its stream began, that it had taken its message in and opened its session.
    pub fn began(&self) -> bool {
        self.reader.begun().is_some()
    }

    /// Whether the stream gave any line.
    pub fn is_empty(&self) -> bool {
        self.reader.is_empty()
    }

    /// Whether the program refused to begin the session, or to go on in it, the way the round tried, which is then
    /// tried the other way: it said so on its standard error and printed nothing, or printed only a result that says so
    /// ([`Stream::refusal`]).
    pub fn refused(&self, begin: Begin, stderr: &str) -> bool {
        (self.is_empty() && self.program.refuses(begin, stderr)) || self.refusal() == Some(begin)
    }

    /// The way the program refused to begin the session or to go on in it, where all the stream holds says so; none
    /// where it holds anything else, as where the program reached the model.
    pub fn refusal(&self) -> Option<Begin> {
        self.reader.refusal()
    }

    /// Whether the stream gave a result of the message being answered.
    pub fn has_result(&self) -> bool {
        self.reader.has_result()
    }

    /// What the program said of the unfinished message, for the carrier to classify.
    pub fn unfinished_failure(&self) -> Option<(&str, program::Fields)> {
        // default: an unfinished message whose program printed no error text of its own has an empty text, which says
        // none, and the failure is classified from the fields the stream gave.
        (!self.has_result()).then(|| (self.reader.unfinished_error().unwrap_or_default(), self.reader.fields()))
    }

    /// What the program reported on the completed message before the one being answered.
    pub fn previous_message_failure(&self) -> Option<(String, program::Fields)> {
        self.reader.previous_message_failure()
    }

    /// What the latest line that said anything of the usage of the account the program runs under said; none where
    /// none did.
    pub fn usage(&self) -> Option<&Said> {
        self.usage.as_ref()
    }

    /// How many lines said anything of the usage: a count that grows as each comes, by which each is told once while
    /// the stream comes.
    pub fn usages(&self) -> usize {
        self.usages
    }

    /// How many calls to the model the stream holds, those of a subagent among them: a count that grows as each call
    /// comes, by which each is told once while the stream comes. [`Calls`] counts the session's own agent's alone.
    pub fn calls_made(&self) -> usize {
        self.reader.calls().len()
    }

    /// Whether the service has answered a call of the round's main loop with a message that is no error: it serves
    /// the round, whatever comes of it.
    pub fn answered(&self) -> bool {
        self.reader.answered()
    }

    /// What the stream took as the round's spend where no result says it: what its calls came to ([`Stream::took`]),
    /// nothing where it made none, and not known where it made none but holds lines that could not be read, which may
    /// have held calls.
    pub fn spent(&self) -> Spent {
        // default: `NOTHING` stands only for a stream every line of which was read, and a stream with a line that
        // cannot be read is not known.
        self.took_or_not_known().unwrap_or(Spent::NOTHING)
    }

    /// What the stream's calls came to ([`Stream::took`]), not all of it known where it holds lines that could not be
    /// read, which may have held calls too, so that what is counted is at least what was spent; not known where it made
    /// none but holds such lines; none where it made none and every line was read.
    pub fn took_or_not_known(&self) -> Option<Spent> {
        let unreadable = self.reader.unreadable() > 0;
        match self.took() {
            Some(took) => Some(Spent {
                took: Took {
                    unpriced: took.took.unpriced || unreadable,
                    uncounted: took.took.uncounted || unreadable,
                    ..took.took
                },
                ..took
            }),
            None => unreadable.then(Spent::not_known),
        }
    }

    /// What a fork took, using each message's reported usage where counted and otherwise its known calls.
    /// Cost is counted per span by `cost`, whether the program ended that message or stopped before its result.
    pub fn fork_took(&self) -> Option<Took> {
        let results = self.reader.results();
        let calls = self.reader.calls();
        let unreadable = self.reader.unreadable() > 0;
        if results.is_empty() && calls.is_empty() {
            return unreadable.then(Took::not_known);
        }
        let mut took = Took {
            usd_micros: self.cost().0,
            unpriced: self.unpriced() || unreadable,
            uncounted: unreadable,
            ..Took::NOTHING
        };
        let mut written = 0;
        let mut long = Some(0);
        let mut add = |usage: program::Usage| {
            took.uncached_tokens += usage.input + usage.written;
            written += usage.written;
            long = long_of(long, &usage);
            took.cached_tokens += usage.read;
            took.output_tokens += usage.output;
        };
        let mut by_span = calls.chunk_by(|a, b| a.span == b.span).peekable();
        for (span, result) in results.iter().enumerate() {
            let calls = by_span.next_if(|calls| calls[0].span == span);
            took.uncounted |= result.uncounted;
            let mut usage = result.usage;
            if result.uncounted
                && let Some(calls) = calls
            {
                let calls = call_usage(calls);
                usage.input = usage.input.max(calls.input);
                if calls.written > usage.written {
                    (usage.written_long, usage.split_unsaid) = (calls.written_long, calls.split_unsaid);
                }
                usage.written = usage.written.max(calls.written);
                usage.read = usage.read.max(calls.read);
                usage.output = usage.output.max(calls.output);
            }
            add(usage);
        }
        for calls in by_span {
            took.uncounted |= calls.iter().any(|call| call.unreadable);
            add(call_usage(calls));
        }
        took.cache_written_tokens = Some(written);
        took.cache_written_long_tokens = long;
        Some(took)
    }

    /// What the stream's calls came to: their tokens, the context of the last, and what they cost as [`Stream::cost`]
    /// says; none where it made none.
    pub fn took(&self) -> Option<Spent> {
        let calls = self.reader.calls();
        if calls.is_empty() {
            return None;
        }
        // The session's context is the prompt of the latest call of its own agent, where that call told it.
        let context = (calls.iter().rev())
            .find(|call| !call.subagent)
            .filter(|call| !call.prompt_unknown)
            .map(|call| cost::Tokens::from(call.tokens).prompt());
        let mut spent = Spent {
            took: Took {
                usd_micros: self.cost().0,
                unpriced: self.unpriced(),
                uncounted: calls.iter().any(|call| call.unreadable),
                cache_written_tokens: Some(0),
                cache_written_long_tokens: Some(0),
                ..Took::NOTHING
            },
            context_tokens: context,
            ..Spent::NOTHING
        };
        for call in calls {
            if call.tokens.split_unsaid {
                spent.took.cache_written_long_tokens = None;
            }
            let tokens = cost::Tokens::from(call.tokens);
            spent.took.uncached_tokens += tokens.input;
            spent.took.cache_written_tokens = spent
                .took
                .cache_written_tokens
                .map(|w| w + tokens.written_1h + tokens.written_5m);
            spent.took.cache_written_long_tokens = spent.took.cache_written_long_tokens.map(|w| w + tokens.written_1h);
            spent.took.cached_tokens += tokens.read;
            spent.took.output_tokens += tokens.output;
        }
        Some(spent)
    }

    /// What the stream cost, in millionths of a dollar, and whether any of it is priced from its calls and not told by
    /// the program: each result the program printed gives what it spent since the one before it, and where a result
    /// gives none, or the calls after the last result have none yet, those calls cost what their tokens do at their
    /// models' prices as the program's earlier reports tell them ([`Stream::learned`]). A call of a model they do not
    /// price adds nothing, and its cost is not known ([`Stream::unpriced`]). The one place a stream's cost is worked
    /// out.
    pub fn cost(&self) -> (u64, bool) {
        let priced = self.priced();
        let results = self.reader.results();
        let (mut usd, mut estimated) = (0, false);
        for (span, result) in results.iter().enumerate() {
            match result.since {
                Some(told) => usd += told,
                None => {
                    // A result that says nothing of cost and had no call has nothing priced, and is no estimate.
                    let spent = priced.span(span);
                    (usd, estimated) = (usd + spent.usd, estimated || spent.calls > 0);
                }
            }
        }
        for later in priced.spans.iter().skip(results.len()) {
            (usd, estimated) = (usd + later.usd, estimated || later.calls > 0);
        }
        (usd, estimated)
    }

    /// Whether some of what the stream cost is not known: a call the program reported no cost of whose tokens are not
    /// all known or whose model the program's earlier reports do not price ([`Stream::cost`]); or a message it reported
    /// no cost of whose tokens are not all counted, so that the calls read may not be all of them, or which told no
    /// call and says it took tokens.
    pub fn unpriced(&self) -> bool {
        let priced = self.priced();
        let results = self.reader.results();
        // A call whose span has no result before it was not priced by a result, so it is not told, and the unreadable or
        // unpriced call is then flagged.
        (priced.spans.iter().enumerate()).any(|(span, spent)| {
            let told = results.get(span).is_some_and(|result| result.since.is_some());
            !told && spent.unknown > 0
        }) || (results.iter().enumerate()).any(|(span, result)| {
            result.since.is_none() && (result.uncounted || (priced.span(span).calls == 0 && has_tokens(result.usage)))
        })
    }

    /// The models of calls for which a completed stream still needs prices.
    pub fn models_without_reported_cost(&self) -> BTreeSet<&str> {
        let results = self.reader.results();
        self.reader
            .calls()
            .iter()
            .filter(|call| !results.get(call.span).is_some_and(|result| result.since.is_some()))
            .map(|call| self.program.model_of(&call.model))
            .collect()
    }

    /// What the calls cost, as of the prices the stream has now: as kept where they are those it was kept with, and
    /// else worked out afresh, as an assignment to `learned` after lines were read changes them.
    fn priced(&self) -> std::borrow::Cow<'_, Priced> {
        if self.priced.with == self.learned {
            return std::borrow::Cow::Borrowed(&self.priced);
        }
        let mut now = Priced::default();
        now.update(&self.program, &self.learned, self.reader.calls(), 0);
        std::borrow::Cow::Owned(now)
    }

    /// The session the program says it runs in, where a line of the stream names it.
    pub fn session(&self) -> Option<&str> {
        self.reader.session()
    }

    /// Whether any of what the stream cost is priced from its calls ([`Stream::cost`]).
    pub fn estimated(&self) -> bool {
        self.cost().1
    }

    /// The results of the message being answered and of those before it: its result, where it has one, and the
    /// earlier ones.
    fn last_and_earlier(&self) -> (Option<&Reported>, &[Reported]) {
        let results = self.reader.results();
        match results.split_last() {
            Some((last, earlier)) if self.has_result() => (Some(last), earlier),
            _ => (None, results),
        }
    }

    /// What the try's prompts came to as the program's result says: the tokens sent fresh, read from the cache and
    /// written to it, those thought in, where it says, and the turns; none where it printed no result.
    pub fn printed(&self) -> Option<(u64, u64, u64, Option<u64>, u64)> {
        let (last, _) = self.last_and_earlier();
        let usage = last?.usage;
        Some((usage.input, usage.read, usage.written, usage.thinking, usage.turns))
    }

    /// What the round took, as the stream says: what its last result says where it printed one that can be read, else
    /// what its calls came to ([`Stream::spent`]). For where the words of why there is no return are of no use.
    pub fn what_it_took(&self) -> Spent {
        match self.last_and_earlier() {
            (Some(last), earlier) if last.unreadable.is_none() => {
                spent_of_result(last, earlier, self.cost().0, self.unpriced())
            }
            _ => self.spent(),
        }
    }

    /// Reads the stream: the return the program took, or, where it gave up on the return, its last attempt at it, as
    /// its reader says; or says why there is no return to take, with what the round took where the result could be
    /// read. What it cost is what [`Stream::cost`] says, whatever the session cost before: a result is counted from the
    /// result before it. What it says of why there is none is in these words.
    pub fn read(&self, words: &ProgramWords) -> std::result::Result<Read, Box<NoResult>> {
        let fields = self.reader.fields();
        let (last, earlier) = self.last_and_earlier();
        let Some(last) = last else {
            return Err(Box::new(NoResult {
                kind: NoReturnKind::MissingResult,
                why: words.no_stream_result.clone(),
                report: String::new(),
                spent: self.took_or_not_known(),
                said: fields,
            }));
        };
        if let Some(report) = last.unreadable.clone() {
            return Err(Box::new(NoResult {
                kind: NoReturnKind::Unreadable,
                why: fill(&words.unreadable_result, &[("why", &report)]),
                report,
                spent: self.took_or_not_known(),
                said: fields,
            }));
        }
        let spent = spent_of_result(last, earlier, self.cost().0, self.unpriced());
        match self.reader.returned(words) {
            Ok(structured) => Ok(Read { structured, spent }),
            Err(no) => Err(Box::new(NoResult {
                kind: no.kind,
                why: no.why,
                report: no.report,
                spent: Some(spent),
                said: fields,
            })),
        }
    }

    /// What the latest result says as its text, as a fork's answer is read where the program gives it no return.
    pub fn answer(&self) -> Option<String> {
        self.reader.answer()
    }
}

fn has_tokens(usage: program::Usage) -> bool {
    usage.input > 0
        || usage.written > 0
        || usage.read > 0
        || usage.output > 0
        || usage.thinking.is_some_and(|tokens| tokens > 0)
}

fn call_usage(calls: &[program::Call]) -> program::Usage {
    let mut usage = program::Usage::default();
    for call in calls {
        let tokens = call.tokens;
        usage.input += tokens.input;
        usage.written += tokens.written_short + tokens.written_long;
        usage.written_long += tokens.written_long;
        usage.split_unsaid |= tokens.split_unsaid;
        usage.read += tokens.read;
        usage.output += tokens.output;
    }
    usage
}

/// What a whole stream says the round took, as [`Stream::what_it_took`] does, a call the program reported no cost of
/// priced at what the program's earlier reports tell of its model ([`Stream::learned`]).
pub fn took(
    program: &Arc<dyn Program>,
    stream: &[u8],
    learned: BTreeMap<driver::prices::Priced, driver::prices::Prices>,
) -> Spent {
    let mut read = Stream {
        learned,
        ..Stream::of(program)
    };
    for line in stream.split(|b| *b == b'\n') {
        read.line(line);
    }
    read.what_it_took()
}

/// Reads a whole stream, line by line, as [`Stream::read`] does.
pub fn read(
    program: &Arc<dyn Program>,
    stream: &[u8],
    words: &ProgramWords,
) -> std::result::Result<Read, Box<NoResult>> {
    whole(program, stream).read(words)
}

/// A whole stream, read line by line.
pub fn whole(program: &Arc<dyn Program>, stream: &[u8]) -> Stream {
    let mut read = Stream::of(program);
    for line in stream.split(|b| *b == b'\n') {
        read.line(line);
    }
    read
}

/// What is kept long of the written tokens of a sum, `sum` so far, with those of `usage` added: not known where any
/// part's is not.
fn long_of(sum: Option<u64>, usage: &program::Usage) -> Option<u64> {
    sum.filter(|_| !usage.split_unsaid)
        .map(|long| long + usage.written_long)
}

/// What a round took as its last result says, with the tokens of the messages answered before it, which its own result
/// leaves out: the cost counts them, each result giving what it spent since the one before.
fn spent_of_result(result: &Reported, earlier: &[Reported], usd_micros: u64, unpriced: bool) -> Spent {
    let usage = &result.usage;
    let mut spent = Spent {
        took: Took {
            usd_micros,
            unpriced,
            // A result that does not say the tokens it took leaves them not all known, not nothing.
            uncounted: result.uncounted || earlier.iter().any(|earlier| earlier.uncounted),
            uncached_tokens: usage.input + usage.written,
            cache_written_tokens: Some(usage.written),
            cache_written_long_tokens: long_of(Some(0), usage),
            cached_tokens: usage.read,
            output_tokens: usage.output,
        },
        // The context the round ended with is the prompt of its last call, read from the cache or not.
        context_tokens: usage.context,
        compactions: 0,
    };
    for earlier in earlier {
        let usage = &earlier.usage;
        spent.took.uncached_tokens += usage.input + usage.written;
        spent.took.cache_written_tokens = spent.took.cache_written_tokens.map(|w| w + usage.written);
        spent.took.cache_written_long_tokens = long_of(spent.took.cache_written_long_tokens, usage);
        spent.took.cached_tokens += usage.read;
        spent.took.output_tokens += usage.output;
    }
    spent
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use claude::Claude;
    use claude::read::{PARTIAL, STRUCTURED_OUTPUT};
    use decide::run::Failure;
    use serde_json::json;
    use service::Token;

    use super::*;

    /// Claude's command line, whose real streams these tests read.
    fn claude() -> Arc<dyn Program> {
        Arc::new(Claude)
    }

    impl Default for Stream {
        /// A stream of Claude's command line, read from its first line.
        fn default() -> Stream {
            Stream::of(&claude())
        }
    }

    /// Reads a whole stream of Claude's command line, as [`super::read`] does.
    fn read(stream: &[u8], words: &ProgramWords) -> std::result::Result<Read, Box<NoResult>> {
        super::read(&claude(), stream, words)
    }

    /// The kind of a failure of a round of Claude's command line, as the carrier tells it.
    mod failure {
        pub fn of(report: &str, said: &program::Fields, spent: Option<&work::Spent>) -> decide::run::Failure {
            crate::failure::of(report, said, spent, &claude::Claude)
        }
    }

    /// The environment of a start of Claude's command line, as [`super::environment`] builds it.
    fn environment(
        agents: &Agents,
        data: &Path,
        engine: impl IntoIterator<Item = (String, String)>,
        declared: &BTreeMap<String, String>,
        refused: &BTreeMap<String, String>,
        token: &Token,
    ) -> Vec<(String, String)> {
        let credential = Credential::Token(token.clone());
        super::environment(agents, &Claude, data, engine, declared, refused, &credential)
    }

    /// What is wrong with a declaration's variables for Claude's command line, as [`super::environment_faults`] says.
    fn environment_faults(
        declared: &BTreeMap<String, String>,
        named: &[String],
        refused: &BTreeMap<String, String>,
    ) -> Vec<String> {
        super::environment_faults(declared, named, refused, &[claude()])
    }

    impl Words {
        /// The shell command of Claude's hook after each use of a tool, which gives what waits in these files.
        fn command(&self) -> String {
            claude::start::words_command(&hooks(Path::new(""), self, Path::new(""), ""))
        }
    }

    /// A stream the command line printed for a session's first round, what named the machine and the account replaced:
    /// a tool used, then the return written in pieces and taken, the result, and a `task_summary` after it.
    const STREAM: &str = include_str!("../../carry/tests/fixtures/stream.jsonl");

    fn agents() -> Agents {
        let program = crate::settings::Program {
            command: "claude".to_string(),
            models: Default::default(),
            efforts: Default::default(),
            compact_at: Default::default(),
            warm_minutes: 55,
            prices: Default::default(),
        };
        Agents {
            programs: [("claude".to_string(), program)].into(),
            levels: Default::default(),
            highest_level: None,
            env: Vec::new(),
            subagents: Default::default(),
            work_budget_usd: None,
            let_on_allowance_usd: 20.0,
        }
    }

    /// The words beside the flows of this repository, which the sentences of a result are in.
    fn program() -> ProgramWords {
        crate::cost().program
    }

    /// A partial message of the agent's own.
    fn event(event: Value) -> String {
        json!({ "type": "stream_event", "event": event, "parent_tool_use_id": null }).to_string()
    }

    /// The lines of a message that is an attempt at a return, in the order the command line writes them: its input
    /// written in these pieces as the message's first block, the whole message, the block's end, what the command line
    /// answered where it refused the attempt, as a plain string, and the message's end.
    fn attempt(id: &str, pieces: &[&str], refused: Option<&str>) -> Vec<String> {
        let block = json!({ "type": "tool_use", "id": id, "name": STRUCTURED_OUTPUT, "input": {} });
        let mut lines = vec![
            event(json!({ "type": "message_start", "message": {} })),
            event(json!({ "type": "content_block_start", "index": 0, "content_block": block })),
        ];
        for piece in pieces {
            let delta = json!({ "type": "input_json_delta", "partial_json": piece });
            lines.push(event(
                json!({ "type": "content_block_delta", "index": 0, "delta": delta }),
            ));
        }
        let input = serde_json::from_str::<Value>(&pieces.concat()).unwrap_or(json!({}));
        let used = json!({ "type": "tool_use", "id": id, "name": STRUCTURED_OUTPUT, "input": input });
        let message = json!({ "role": "assistant", "content": [used] });
        lines.push(json!({ "type": "assistant", "message": message, "parent_tool_use_id": null }).to_string());
        lines.push(event(json!({ "type": "content_block_stop", "index": 0 })));
        if let Some(said) = refused {
            let result = json!({ "type": "tool_result", "content": said, "is_error": true, "tool_use_id": id });
            let answer = json!({ "role": "user", "content": [result] });
            lines.push(json!({ "type": "user", "message": answer, "parent_tool_use_id": null }).to_string());
        }
        lines.push(event(json!({ "type": "message_delta", "delta": {}, "usage": {} })));
        lines.push(event(json!({ "type": "message_stop" })));
        lines
    }

    /// The result of a call that gave up on the return, in the command line's words, which end with the last refusal.
    fn gave_up(last: &str) -> String {
        let gave_up = "Failed to provide valid structured output after 3 attempts";
        let said = format!("{gave_up} — last StructuredOutput error: {last}");
        json!({ "type": "result", "subtype": "error_max_structured_output_retries", "is_error": true, "result": null,
            "errors": [said], "total_cost_usd": 0.4, "model_usage_since_last_result": { "m": { "costUSD": 0.4 } },
            "usage": { "input_tokens": 10, "output_tokens": 300, "cache_read_input_tokens": 0,
                "cache_creation_input_tokens": 0 } })
        .to_string()
    }

    /// A stream the command line printed for a call that gave up on the return, what named the machine and the account
    /// replaced: twice the model wrote the list of asks as a string, which its schema refuses.
    const GAVE_UP: &str = include_str!("../../carry/tests/fixtures/gave-up.jsonl");

    // A cache count that is no number spoils the count of what was taken, not the return the program took nor the cost
    // it told: the return is read, the cost is kept and known, and the tokens are said not to be all known. A null, which
    // the service's protocol allows, is no count of the cache and spoils nothing.
    #[test]
    fn a_result_with_a_cache_count_that_is_no_number_keeps_its_return_and_cost_and_says_the_usage_is_not_all_known() {
        for (read_from_cache, uncounted) in [(json!("0"), true), (Value::Null, false)] {
            let result = json!({ "type": "result", "subtype": "success", "is_error": false,
                "model_usage_since_last_result": { "m": { "costUSD": 0.4 } },
                "usage": { "input_tokens": 10, "output_tokens": 3,
                    "cache_read_input_tokens": read_from_cache, "cache_creation_input_tokens": 0 },
                "structured_output": {} });
            let Ok(read) = read(result.to_string().as_bytes(), &program()) else {
                panic!("the return is not read");
            };
            let took = read.spent.took;
            assert_eq!(
                (took.usd_micros, took.unpriced, took.uncounted),
                (400_000, false, uncounted)
            );
        }
    }

    /// A line of a call of the model, of this id and agent, whose cache read is this.
    fn called(id: &str, parent: Value, read_from_cache: Value, output: Option<u64>) -> String {
        let mut usage = json!({ "input_tokens": 100, "cache_creation_input_tokens": 0,
            "cache_read_input_tokens": read_from_cache });
        if let Some(output) = output {
            usage["output_tokens"] = json!(output);
        }
        json!({ "type": "assistant", "parent_tool_use_id": parent,
            "message": { "id": id, "model": "claude-opus-5-5", "usage": usage } })
        .to_string()
    }

    fn fed(lines: &[String]) -> Stream {
        let mut stream = Stream {
            learned: learned("claude-opus-5-5", 4.0, 0.2),
            ..Stream::default()
        };
        for line in lines {
            stream.line(line.as_bytes());
        }
        stream
    }

    // A round cut off is priced from its calls: a call whose cache count is no number leaves its cost and its tokens not
    // known and tells no context, where the same call that read nothing is priced, counted and tells one. The context is
    // that of the session's own agent's last call, not a subagent's.
    #[test]
    fn a_cut_off_stream_with_a_cache_count_that_is_no_number_is_not_priced_counted_or_given_a_context() {
        for (read_from_cache, known) in [(json!(0), true), (json!("0"), false)] {
            let stream = fed(&[called("msg_1", Value::Null, read_from_cache, Some(10))]);
            let spent = stream.what_it_took();
            assert_eq!(
                (
                    spent.took.unpriced,
                    spent.took.uncounted,
                    spent.context_tokens.is_some()
                ),
                (!known, !known, known)
            );
        }
        let stream = fed(&[
            called("msg_1", Value::Null, json!(1000), Some(10)),
            called("msg_2", json!("toolu_1"), json!(7), Some(10)),
        ]);
        assert_eq!(stream.what_it_took().context_tokens, Some(1100));
    }

    // The first call's prompt is kept only where it was told: a bad count leaves it unset rather than taking the second
    // call's, and a call with no count of what came back still tells its prompt.
    #[test]
    fn the_first_call_tells_its_prompt_only_where_the_program_gave_it() {
        let start = |id: &str, read_from_cache: Value| {
            // The reader takes a line for a partial message by how it begins.
            let event = json!({ "type": "message_start", "message": { "id": id, "model": "claude-opus-5-5",
                "usage": { "input_tokens": 100, "cache_creation_input_tokens": 0,
                    "cache_read_input_tokens": read_from_cache } } });
            format!(r#"{{"type":"stream_event","parent_tool_use_id":null,"event":{event}}}"#)
        };
        let stream = fed(&[start("msg_1", json!("0")), start("msg_2", json!(50))]);
        assert_eq!((stream.own.count, stream.own.first), (2, None));
        let stream = fed(&[start("msg_1", json!(50))]);
        assert_eq!(stream.own.first, Some((50, 150)));
    }

    // A result's bad count is taken from its calls where they make it known, and only there: each count the result does
    // give is what they add up to, and each is counted. A result that leaves a call out, as one given up on does, is not
    // counted, its told cost kept. One with no cost told and no call tells nothing of its cost.
    #[test]
    fn a_results_bad_count_is_its_calls_only_where_they_add_up_to_the_counts_it_gives() {
        let result = |input: u64, output: u64, told: bool| {
            let mut result = json!({ "type": "result", "subtype": "success", "is_error": false,
                "usage": { "input_tokens": input, "output_tokens": output, "cache_read_input_tokens": "1000",
                    "cache_creation_input_tokens": 0 }, "structured_output": {} });
            if told {
                result["model_usage_since_last_result"] = json!({ "m": { "costUSD": 0.4 } });
            }
            result.to_string()
        };
        let took = |lines: &[String]| fed(lines).what_it_took().took;
        let call = called("msg_1", Value::Null, json!(1000), Some(10));
        let known = took(&[call.clone(), result(100, 10, true)]);
        assert_eq!(
            (known.unpriced, known.uncounted, known.cached_tokens),
            (false, false, 1000)
        );
        let none_given = json!({ "type": "result", "subtype": "success", "is_error": false,
            "model_usage_since_last_result": { "m": { "costUSD": 0.4 } },
            "usage": { "input_tokens": "100", "output_tokens": "10", "cache_read_input_tokens": "1000",
                "cache_creation_input_tokens": "0" }, "structured_output": {} })
        .to_string();
        // The call's end, which gives what came back.
        let end = r#"{"type":"stream_event","parent_tool_use_id":null,"api_message_id":"msg_1","event":{"type":"message_delta","usage":{"output_tokens":10}}}"#;
        for left in [
            vec![call.clone(), result(50, 10, true)],
            // The calls add up to what the result gives, and one of them, a subagent's, is not counted.
            vec![
                call.clone(),
                called("msg_2", json!("toolu_1"), json!(1), Some(1)),
                result(200, 11, true),
            ],
            // A line that cannot be read may have held a call.
            vec![call.clone(), "not json".to_string(), result(100, 10, true)],
            // No count the result gives is there to compare the calls with.
            vec![call.clone(), end.to_string(), none_given],
        ] {
            let took = took(&left);
            assert!(took.uncounted, "{left:?}");
            assert_eq!(took.usd_micros, 400_000, "{left:?}");
        }
        // A bad count of what came back needs each call to have ended.
        let no_output = json!({ "type": "result", "subtype": "success", "is_error": false,
            "model_usage_since_last_result": { "m": { "costUSD": 0.4 } },
            "usage": { "input_tokens": 100, "cache_read_input_tokens": 1000, "cache_creation_input_tokens": 0 },
            "structured_output": {} })
        .to_string();
        assert!(took(&[call, no_output]).uncounted);
        assert!(took(&[result(100, 10, false)]).unpriced);
        // The real stream of a round given up on, whose result counts its first call alone.
        let lines: Vec<String> = (GAVE_UP.lines())
            .map(|line| {
                let mut line: Value = serde_json::from_str(line).expect("JSON");
                if line["type"] == "result" {
                    line["usage"]["cache_read_input_tokens"] = json!("27199");
                }
                line.to_string()
            })
            .collect();
        let gave_up = fed(&lines).what_it_took().took;
        assert_eq!(
            (gave_up.unpriced, gave_up.uncounted, gave_up.usd_micros),
            (false, true, 2108)
        );
    }

    #[test]
    fn the_stream_reads_to_its_return_and_what_it_took() {
        let read = read(STREAM.as_bytes(), &program()).expect("the fixture reads");
        assert_eq!(
            read.spent,
            Spent {
                took: Took {
                    usd_micros: 2614,
                    unpriced: false,
                    uncounted: false,
                    uncached_tokens: 9094,
                    cache_written_tokens: Some(9090),
                    cache_written_long_tokens: Some(9090),
                    cached_tokens: 63348,
                    output_tokens: 325
                },
                context_tokens: Some(36291),
                compactions: 0
            }
        );
        assert_eq!(read.structured["hands_in"][0]["content"], "BANANA");
    }

    // A round of Codex's command line whose every request the service refused fails for its kind having taken nothing,
    // known: t6's round whose key was refused, with a line of the hook before each notice of a refused request, as
    // Codex 0.172.0 gives the hook a request that failed with no usage, and a round whose API key's quota was spent. A
    // cause all works share then holds them in one wait and pauses none. Fails where such a round's cost is not known,
    // which pauses each work on its own. Microseconds.
    #[test]
    fn a_round_of_codex_whose_every_request_the_service_refused_took_nothing_known() {
        let codex: Arc<dyn Program> = Arc::new(codex::Codex);
        let refused = |message: &Value| {
            json!({ "hook_event_name": "PostModelRequest", "thread_id": "t", "model": "gpt-6.2-sol",
                "status": "failed", "error": message, "token_usage": null, "response_id": null })
        };
        let record: Value = serde_json::from_str(include_str!(
            "../../../research/codex-trials/results/t6/bad_api_key.json"
        ))
        .expect("t6's record of the refused key");
        let mut bad_key = Vec::new();
        for event in record["events"].as_array().expect("its events") {
            if event["type"] == "error" {
                bad_key.push(refused(&event["message"]));
            }
            bad_key.push(event.clone());
        }
        let quota = json!("Quota exceeded. Check your plan and billing details.");
        let spent_quota = vec![
            json!({ "thread_id": "t", "type": "thread.started" }),
            json!({ "type": "turn.started" }),
            refused(&quota),
            json!({ "type": "error", "message": quota }),
            json!({ "type": "turn.failed", "error": { "message": quota } }),
        ];
        for (events, kind) in [(bad_key, Failure::CannotRun), (spent_quota, Failure::UsageLimit)] {
            let stream: Vec<String> = events.iter().map(Value::to_string).collect();
            let no = super::read(&codex, stream.join("\n").as_bytes(), &program()).expect_err("no return");
            let spent = no.spent.expect("what it took");
            assert_eq!(
                (spent.took.usd_micros, spent.took.unpriced),
                (0, false),
                "{kind:?}: nothing, known"
            );
            assert_eq!(
                spent.took.uncached_tokens + spent.took.cached_tokens + spent.took.output_tokens,
                0
            );
            assert_eq!(
                crate::failure::classified(&no.report, &no.said, Some(&spent), codex.as_ref()),
                (Some(kind), kind)
            );
        }
    }

    // Each call of a Codex round is priced by its own prompt: one of 272,000 input tokens at gpt-6.2-sol's short rates,
    // 41,000 millionths of a dollar, and one of 272,001 at its long ones, 77,000, both worked out by hand from OpenAI's
    // price page. Fails where the round's tokens are priced at one rate, or both calls by one prompt. Microseconds.
    #[test]
    fn each_call_of_a_codex_round_is_priced_by_its_own_prompt() {
        let codex: Arc<dyn Program> = Arc::new(codex::Codex);
        let sol = driver::prices::Prices {
            input: 2.0,
            read: 0.1,
            output: Some(10.0),
        };
        let mut stream = Stream {
            learned: [(("codex".to_string(), "gpt-6.2-sol".to_string()), sol)].into(),
            ..Stream::of(&codex)
        };
        let call = |prompt: u64, cached: u64| {
            json!({ "hook_event_name": "PostModelRequest", "thread_id": "t", "model": "gpt-6.2-sol",
                "status": "completed", "error": null, "token_usage": { "input_tokens": prompt,
                "cached_input_tokens": cached, "cache_write_input_tokens": 0, "output_tokens": 1000 } })
        };
        for line in [
            json!({ "thread_id": "t", "type": "thread.started" }),
            json!({ "type": "turn.started" }),
            call(272_000, 270_000),
            call(272_001, 270_001),
            json!({ "type": "turn.completed" }),
        ] {
            stream.line(line.to_string().as_bytes());
        }
        let took = stream.what_it_took().took;
        assert_eq!((took.usd_micros, took.unpriced), (118_000, false));
    }

    #[test]
    fn a_reported_codex_safety_refusal_is_kept_even_with_a_forbidden_status() {
        let codex: Arc<dyn Program> = Arc::new(codex::Codex);
        for (message, expected) in [
            (
                "unexpected status 403 Forbidden: This content was flagged for possible cybersecurity risk.",
                Failure::Flagged,
            ),
            (
                "unexpected status 403 Forbidden: account has no access",
                Failure::CannotRun,
            ),
        ] {
            let events = [
                json!({ "thread_id": "t", "type": "thread.started" }),
                json!({ "type": "turn.started" }),
                json!({ "type": "error", "message": message }),
                json!({ "type": "turn.failed", "error": { "message": message } }),
            ];
            let lines: Vec<_> = events.iter().map(Value::to_string).collect();
            let no = super::read(&codex, lines.join("\n").as_bytes(), &program()).expect_err("no return");
            assert_eq!(no.said.status, Some(403));
            assert_eq!(
                crate::failure::of(&no.report, &no.said, no.spent.as_ref(), codex.as_ref()),
                expected
            );
        }
    }

    #[test]
    fn an_unfinished_codex_message_reports_its_last_error_for_fork_diagnosis() {
        let codex: Arc<dyn Program> = Arc::new(codex::Codex);
        let stream = whole(
            &codex,
            br#"{"type":"thread.started","thread_id":"t"}
{"type":"turn.started"}
{"type":"error","message":"Input exceeds the maximum length"}"#,
        );
        assert_eq!(stream.results(), 0);
        let (report, said) = stream.unfinished_failure().expect("an unfinished message");
        assert_eq!(
            crate::failure::classified(report, &said, None, codex.as_ref()).0,
            Some(Failure::PromptTooLong)
        );
    }

    // The carrier prices a stream's calls again only for a line the stream keeps ([`Stream::line`]), since pricing each
    // time grows with the square of the calls. Fails where a line that changes what the calls or the cost come to is
    // not kept: the carrier would then tell the owner a figure that lags.
    #[test]
    fn a_line_the_stream_does_not_keep_changes_neither_its_calls_nor_its_cost() {
        let mut stream = Stream::default();
        let mut not_kept = 0;
        for line in STREAM.lines() {
            let (cost, own) = (stream.cost(), stream.own.clone());
            if !stream.line(line.as_bytes()) {
                not_kept += 1;
                assert_eq!((stream.cost(), &stream.own), (cost, &own), "{line}");
            }
        }
        assert!(not_kept > 0, "the stream holds partial messages no call depends on");
        assert_eq!(stream.own.count, 2, "and its calls are still told");
    }

    /// The fixture's stream with the line the program prints as it compacts the session (the shape of work 672 run 522's
    /// line, its metadata left out) put before the line at this place.
    fn stream_compacted_before(place: usize) -> Stream {
        let compacted = r#"{"type":"system","subtype":"compact_boundary","uuid":"d364ad84","session_id":"00000000-0000-5000-8000-000000000001"}"#;
        let mut stream = Stream::default();
        for (n, line) in STREAM.lines().enumerate() {
            if n == place {
                stream.line(compacted.as_bytes());
            }
            stream.line(line.as_bytes());
        }
        stream
    }

    // A compaction the stream tells before the session's own agent made a call is the one a round's first call goes on
    // in a summary after; one it tells after a call is not, and a stream that tells none has none. The fixture's first
    // call begins at its third line and its second at its twenty-first. Fails where either order is taken for the other,
    // and where a subagent's compaction is counted.
    #[test]
    fn the_stream_tells_whether_the_program_compacted_the_session_before_the_first_call() {
        let before = stream_compacted_before(2);
        assert!(before.own.compacted_first);
        assert_eq!(before.own.count, 2, "the calls are told as they were");
        let after = stream_compacted_before(20);
        assert!(!after.own.compacted_first, "a compaction after the first call");
        assert_eq!(after.own.count, 2);
        let mut none = Stream::default();
        for line in STREAM.lines() {
            none.line(line.as_bytes());
        }
        assert!(!none.own.compacted_first);
        let mut sub = Stream::default();
        let boundary = r#"{"type":"system","subtype":"compact_boundary","parent_tool_use_id":"toolu_9"}"#;
        sub.line(boundary.as_bytes());
        assert!(!sub.own.compacted_first, "a subagent's compaction is not the session's");
    }

    #[test]
    fn the_stream_tells_each_call_of_the_agents_own_and_the_programs_version_and_the_result_what_it_took() {
        let mut stream = Stream::default();
        for line in STREAM.lines() {
            stream.line(line.as_bytes());
        }
        // Two calls, each as its first partial message tells its prompt: fresh, read from the cache, written to it.
        let calls = &stream.own;
        assert_eq!(calls.count, 2);
        assert_eq!(calls.first, Some((27_199, 2 + 27_199 + 8_950)));
        assert_eq!(calls.last, Some(2 + 36_149 + 140));
        assert_eq!(calls.added, (2 + 36_149 + 140) - (2 + 27_199 + 8_950));
        assert_eq!(
            (calls.fresh, calls.read, calls.written),
            (4, 27_199 + 36_149, 8_950 + 140)
        );
        assert_eq!(
            stream.begun().and_then(|begun| begun.version.as_deref()),
            Some("2.1.323")
        );
        // Its first line names the tools it gave the model, in order, and no agents.
        let given: Vec<&str> = (stream
            .begun()
            .and_then(|begun| begun.tools.as_ref())
            .into_iter()
            .flatten())
        .map(String::as_str)
        .collect();
        assert_eq!(given, ["Bash", "Read", STRUCTURED_OUTPUT]);
        assert_eq!(stream.begun().and_then(|begun| begun.agents.clone()), None);
        // The result says the cache writes apart from the fresh tokens and the reads, the thinking and the turns.
        assert_eq!(stream.printed(), Some((4, 63_348, 9_090, Some(153), 3)));
    }

    #[test]
    fn a_partial_message_is_kept_only_where_it_rebuilds_an_attempt_at_a_return_or_starts_an_agents_call() {
        let mut stream = Stream::default();
        let kept: Vec<&str> = (STREAM.lines()).filter(|line| stream.line(line.as_bytes())).collect();
        let partial = kept.iter().filter(|line| line.starts_with(PARTIAL)).count();
        // The pieces of the thinking and of the other tool's input are passed over; the messages' starts, which say each
        // call's prompt, their ends, which say what each call wrote, the return's start, its eleven pieces and its stop
        // are kept, and every other line.
        assert_eq!(partial, 17, "{kept:#?}");
        assert_eq!(kept.len() - partial, 14);
        // What is kept rebuilds the same calls of the session's own agent, and the same attempts (crate `claude`,
        // module `read`): a try its engine did not see end is read from it.
        let mut again = Stream::default();
        for line in &kept {
            assert!(again.line(line.as_bytes()), "{line}");
        }
        assert_eq!(again.own, stream.own);
        assert_eq!(again.took(), stream.took());
        assert_eq!(again.cost(), stream.cost());
        assert_eq!((again.began(), again.has_result()), (true, true));
    }

    // An empty line fed in between the program's lines, as a live stream or a hook's file may give one, changes nothing
    // the stream says it took, and its cost stays known. Fails where it is taken as a line that cannot be read.
    #[test]
    fn an_empty_line_changes_nothing_a_stream_says() {
        let (mut plain, mut spaced) = (Stream::default(), Stream::default());
        for line in STREAM.lines() {
            plain.line(line.as_bytes());
            assert!(!spaced.line(b""), "an empty line is not kept");
            spaced.line(line.as_bytes());
        }
        assert_eq!(spaced.fork_took(), plain.fork_took());
        assert_eq!(spaced.took_or_not_known(), plain.took_or_not_known());
        assert!(!spaced.fork_took().expect("the stream says what it took").unpriced);
    }

    #[test]
    fn the_last_attempt_of_a_return_the_command_line_gave_up_on_is_read() {
        let read = read(GAVE_UP.as_bytes(), &program()).expect("the last attempt is taken");
        assert_eq!(read.structured, json!({ "hands_in": [], "asks": "\"[]\"" }));
        assert_eq!(read.spent.took.usd_micros, 2108, "what the call cost");
        // An attempt that is JSON is whole in its message too, as the pieces rebuild it.
        let message = (GAVE_UP.lines().rev())
            .map(|line| serde_json::from_str::<Value>(line).unwrap())
            .find(|line| line["type"] == "assistant")
            .expect("the last attempt's message");
        assert_eq!(message["message"]["content"][0]["input"], read.structured);
    }

    #[test]
    fn a_return_the_command_line_gave_up_on_is_its_last_attempt_rebuilt_from_the_stream() {
        // Lists written as strings, which the command line's schema refuses and the engine reads; the first inside text
        // of characters of several bytes, cut into pieces anywhere.
        let list = json!([{ "block": "plan", "content": "Greet \u{1f600}\u{2192}\"", "matters": true }]);
        let first = json!({ "hands_in": list.to_string(), "asks": [] }).to_string();
        let last = r#"{"hands_in": [{"block": "plan", "content": "Greet by name.", "matters": true}], "asks": "[]"}"#;
        let cut: Vec<usize> = (first.char_indices().map(|(i, _)| i))
            .filter(|i| i % 7 == 0)
            .chain([first.len()])
            .collect();
        let pieces: Vec<&str> = cut.windows(2).map(|w| &first[w[0]..w[1]]).collect();
        let init = json!({ "type": "system", "subtype": "init", "session_id": "s" }).to_string();
        let first_refused = "Output does not match required schema: /hands_in: must be array";
        let last_refused = "Output does not match required schema: /asks: must be array";
        let mut lines = vec![init.clone()];
        lines.extend(attempt("so-1", &pieces, Some(first_refused)));
        lines.extend(attempt("so-2", &[&last[..20], &last[20..]], Some(last_refused)));
        lines.push(gave_up(last_refused));
        let read = read(lines.join("\n").as_bytes(), &program()).expect("the last attempt is taken");
        assert_eq!(read.structured, serde_json::from_str::<Value>(last).unwrap());
        assert_eq!(read.spent.took.usd_micros, 400_000, "what the call cost");
        assert_eq!(read.spent.took.output_tokens, 300);

        // The first attempt alone, rebuilt whole across the pieces that cut its characters.
        let mut only = vec![init];
        only.extend(attempt("so-1", &pieces, Some(first_refused)));
        only.push(gave_up(first_refused));
        let read = self::read(only.join("\n").as_bytes(), &program()).expect("it is taken");
        assert_eq!(read.structured, serde_json::from_str::<Value>(&first).unwrap());
    }

    #[test]
    fn the_last_attempt_is_read_where_the_agent_stopped_trying_and_the_result_holds_no_return() {
        // Work 21's run 35: the outcome sent as a string, refused each time, then the agent ended its turn in prose.
        let attempted = json!({ "outcome": json!({ "verdict": "pass" }).to_string() }).to_string();
        let refused = "Output does not match required schema: /outcome: must be object";
        let init = json!({ "type": "system", "subtype": "init", "session_id": "s" }).to_string();
        let ended = json!({ "type": "result", "subtype": "success", "is_error": false, "result": "My review.",
            "total_cost_usd": 0.4, "model_usage_since_last_result": { "m": { "costUSD": 0.4 } },
            "usage": { "input_tokens": 10, "output_tokens": 300, "cache_read_input_tokens": 0,
                "cache_creation_input_tokens": 0 } })
        .to_string();
        let mut lines = vec![init];
        for id in ["so-1", "so-2", "so-3"] {
            lines.extend(attempt(id, &[&attempted], Some(refused)));
        }
        lines.push(ended.clone());
        let read = read(lines.join("\n").as_bytes(), &program()).expect("the last attempt is taken");
        assert_eq!(read.structured, serde_json::from_str::<Value>(&attempted).unwrap());
        assert_eq!(read.spent.took.usd_micros, 400_000, "what the call cost");

        // No attempt in the stream: no return, as before; an attempt that is no JSON is none either, said as where the
        // command line gave up, and is no kind of failure the words tell, so the work still pauses.
        let none = program().no_return;
        let no = self::read(ended.as_bytes(), &program()).expect_err("no return");
        assert_eq!(no.why, none);
        let mut cut = attempt("so-1", &[r#"{"outcome": "#], Some(refused));
        cut.push(ended);
        let no = self::read(cut.join("\n").as_bytes(), &program()).expect_err("no return");
        assert_eq!(no.kind, NoReturnKind::Unreadable);
        assert!(
            no.why
                .starts_with(&format!("{none} Its last attempt at the return is no JSON (")),
            "{}",
            no.why
        );
        assert!(
            no.why.ends_with(&format!(" The command line said: {refused}")),
            "{}",
            no.why
        );
        assert_eq!(failure::of(&no.report, &no.said, no.spent.as_ref()), Failure::Other);
    }

    #[test]
    fn a_last_attempt_that_is_no_json_is_no_return_and_says_why_without_quoting_it() {
        let broken = r#"{"hands_in": [{"block": "plan", "content": "a "quoted" word", "matters": true}], "asks": []}"#;
        let said = format!(
            "InputValidationError: StructuredOutput was called with input that could not be parsed as JSON.\nYou \
             sent (first 200 of {} bytes): {broken}",
            broken.chars().count()
        );
        let mut lines = attempt(
            "so-1",
            &[broken],
            Some(&format!("<tool_use_error>{said}</tool_use_error>")),
        );
        lines.push(gave_up(&said));
        let no = read(lines.join("\n").as_bytes(), &program()).expect_err("no JSON is no return");
        assert!(
            no.why.contains("Its last attempt at the return is no JSON"),
            "{}",
            no.why
        );
        assert_eq!(
            no.why.matches("could not be parsed as JSON.").count(),
            1,
            "said once: {}",
            no.why
        );
        assert!(
            !no.why.contains("quoted"),
            "the attempt itself is not quoted: {}",
            no.why
        );
        assert_eq!(
            failure::of(&no.report, &no.said, no.spent.as_ref()),
            Failure::Unreadable,
            "it is sent back"
        );
        assert_eq!(no.spent.map(|s| s.took.usd_micros), Some(400_000));
        // Given up on with no attempt in the stream, the result's own words say why, without the quote.
        let no = read(gave_up(&said).as_bytes(), &program()).expect_err("nothing to take");
        assert!(
            no.why.contains("Failed to provide valid structured output"),
            "{}",
            no.why
        );
        assert!(no.why.ends_with("(first 200 of 92 bytes)"), "{}", no.why);
        // Where the result does not say what was refused, what the command line answered the attempt is added.
        let mut lines = attempt("so-1", &[broken], Some(&said));
        lines.push(
            json!({ "type": "result", "subtype": "error_max_structured_output_retries", "is_error": true,
            "errors": ["Failed to provide valid structured output after 3 attempts"] })
            .to_string(),
        );
        let no = read(lines.join("\n").as_bytes(), &program()).expect_err("no JSON is no return");
        assert!(
            no.why.ends_with(
                "The command line said: InputValidationError: StructuredOutput was called with \
                              input that could not be parsed as JSON.\nYou sent (first 200 of 92 bytes)"
            ),
            "{}",
            no.why
        );
    }

    // What the command line reported tells the kind of a failure, and the words the engine says it in tell none: the
    // sentences changed to hold the words of other kinds change no kind, as the files' words may be changed.
    #[test]
    fn the_kind_of_a_failure_is_told_by_what_the_command_line_reported_and_not_by_the_words_that_say_it() {
        let loud = |text: &str| format!("You have hit your usage limit and are not logged in. {text}");
        let ordinary = program();
        let changed = ProgramWords {
            no_stream_result: loud(&ordinary.no_stream_result),
            unreadable_result: loud(&ordinary.unreadable_result),
            no_return: loud(&ordinary.no_return),
            error_kind: loud(&ordinary.error_kind),
            error: loud(&ordinary.error),
            last_attempt: loud(&ordinary.last_attempt),
            ..ordinary.clone()
        };
        let ended =
            r#"{"type":"result","subtype":"success","is_error":false,"result":"My review.","total_cost_usd":0.4}"#;
        let error = r#"{"type":"result","is_error":true,"result":"There's an issue with the selected model."}"#;
        let giving_up = r#"{"type":"result","subtype":"error_max_structured_output_retries","is_error":true,"errors":["Failed to provide valid structured output after 3 attempts"]}"#;
        let streams = [
            (ended, Failure::Other),
            (error, Failure::Other),
            (giving_up, Failure::Unreadable),
        ];
        for (stream, kind) in streams {
            for words in [&ordinary, &changed] {
                let no = self::read(stream.as_bytes(), words).expect_err("no return");
                assert_eq!(
                    failure::of(&no.report, &no.said, no.spent.as_ref()),
                    kind,
                    "{stream}: {}",
                    no.why
                );
            }
        }
        // The sentence is the words', and is the only place they come in.
        let no = self::read(ended.as_bytes(), &changed).expect_err("no return");
        assert!(no.why.starts_with("You have hit your usage limit"), "{}", no.why);
        assert_eq!(no.report, "");
    }

    #[test]
    fn an_attempt_of_a_subagent_or_of_another_failure_is_not_taken() {
        let mut lines = attempt("so-1", &[r#"{"hands_in": [], "asks": []}"#], None);
        let error = r#"{"type":"result","subtype":"success","is_error":true,"result":"API Error: 529 Overloaded"}"#;
        lines.push(error.to_string());
        assert!(
            read(lines.join("\n").as_bytes(), &program()).is_err(),
            "a failure of another kind"
        );
    }

    // A round that crashed before its result spent what its calls' tokens cost: each call once, at its latest usage,
    // a subagent's among them; and the service answered it, with a message that is no error.
    #[test]
    fn a_stream_cut_off_before_its_result_says_what_its_calls_cost() {
        let call = |id: &str, parent: Value, output: u64| {
            json!({ "type": "assistant", "parent_tool_use_id": parent, "message": { "id": id,
                "model": "claude-opus-5-5", "usage": { "input_tokens": 100, "cache_creation_input_tokens": 0,
                "cache_read_input_tokens": 1000, "output_tokens": output } } })
            .to_string()
        };
        let mut stream = Stream {
            learned: learned("claude-opus-5-5", 4.0, 0.2),
            ..Stream::default()
        };
        assert!(!stream.answered());
        for line in [
            call("msg_1", Value::Null, 10),
            call("msg_1", Value::Null, 50),
            call("msg_2", json!("toolu_1"), 20),
        ] {
            stream.line(line.as_bytes());
        }
        assert!(stream.answered());
        let no = stream.read(&program()).expect_err("no result");
        let spent = no.spent.expect("its calls are priced");
        assert_eq!(
            (
                spent.took.uncached_tokens,
                spent.took.cache_written_tokens,
                spent.took.cached_tokens,
                spent.took.output_tokens
            ),
            (200, Some(0), 2000, 70)
        );
        // At the prices the work's reports tell of the model: 200 × 4 + 2000 × 0.2 + 70 × 20 millionths.
        assert_eq!(spent.took.usd_micros, 800 + 400 + 1400);
        // An error the service gave is no answer.
        let mut refused = Stream::default();
        let error = json!({ "type": "assistant", "parent_tool_use_id": null, "error": "overloaded", "message": {} });
        refused.line(error.to_string().as_bytes());
        assert!(!refused.answered());
    }

    // The tokens a round's calls wrote to the cache are told from those sent fresh, as a result's are: the calls are
    // priced in the cost of a round that crashed before its result.
    #[test]
    fn a_stream_cut_off_before_its_result_says_how_many_tokens_its_calls_wrote_to_the_cache() {
        let call = |id: &str, written: u64| {
            json!({ "type": "assistant", "parent_tool_use_id": Value::Null, "message": { "id": id,
                "model": "claude-opus-5-5", "usage": { "input_tokens": 100, "cache_creation_input_tokens": written,
                "cache_creation": { "ephemeral_1h_input_tokens": written, "ephemeral_5m_input_tokens": 0 },
                "cache_read_input_tokens": 1000, "output_tokens": 10 } } })
            .to_string()
        };
        let mut stream = Stream::default();
        for line in [call("msg_1", 300), call("msg_2", 40)] {
            stream.line(line.as_bytes());
        }
        let no = stream.read(&program()).expect_err("no result");
        let spent = no.spent.expect("its calls are priced");
        assert_eq!(
            (spent.took.uncached_tokens, spent.took.cache_written_tokens),
            ((100 + 300) + (100 + 40), Some(300 + 40))
        );
    }

    // A weekly limit as version 2.1.323 reports it: the result's words and fields as a real round kept them, and the
    // refusal's message as the command line's schema gives it, resetting at 11pm in Los Angeles. The stream's fields
    // say the kind and the day of the reset, which the words alone give as a time of day.
    #[test]
    fn what_the_stream_says_of_a_refusal_comes_with_the_failure() {
        let refused = json!({ "type": "assistant", "parent_tool_use_id": null, "error": "rate_limit",
            "api_error": "usage_limit_reached", "api_error_status": 429,
            "api_error_params": { "rate_limit_info": { "status": "rejected", "resetsAt": 1_794_380_400_u64,
                "rateLimitType": "seven_day", "isUsingOverage": false } },
            "message": { "content": [{ "type": "text",
                "text": "You've hit your weekly limit · resets 11pm (America/Los_Angeles)" }] } });
        let result = json!({ "type": "result", "subtype": "success", "is_error": true, "api_error_status": 429,
            "api_error": "usage_limit_reached", "terminal_reason": "api_error", "total_cost_usd": 9.62,
            "result": "You've hit your weekly limit · resets 11pm (America/Los_Angeles)" });
        let stream = [refused.to_string(), result.to_string()].join("\n");
        let no = read(stream.as_bytes(), &program()).expect_err("a refusal is not taken");
        assert_eq!(no.said.kind(), Some(Failure::UsageLimit));
        assert_eq!(no.said.resets, Some(1_794_380_400_000));
        assert_eq!(
            failure::of(&no.report, &no.said, no.spent.as_ref()),
            Failure::UsageLimit
        );
        // A stream cut off before its result says what it said all the same.
        let cut = read(refused.to_string().as_bytes(), &program()).expect_err("no result");
        assert_eq!((cut.spent, cut.said.kind()), (None, Some(Failure::UsageLimit)));
    }

    #[test]
    fn a_round_ended_with_the_context_of_its_last_call() {
        let two = r#"{"type":"result","is_error":false,"total_cost_usd":0.1,"structured_output":{},"usage":{"input_tokens":3,"output_tokens":9,"iterations":[{"input_tokens":1,"cache_read_input_tokens":100,"cache_creation_input_tokens":20},{"input_tokens":2,"cache_read_input_tokens":120,"cache_creation_input_tokens":30}]}}"#;
        let read = self::read(two.as_bytes(), &program()).expect("it reads");
        assert_eq!(read.spent.context_tokens, Some(152), "the last call's prompt");
        let none = r#"{"type":"result","is_error":false,"total_cost_usd":0.1,"structured_output":{}}"#;
        assert_eq!(
            self::read(none.as_bytes(), &program()).unwrap().spent.context_tokens,
            None
        );
    }

    #[test]
    fn an_error_and_what_is_no_result_are_not_taken() {
        let error = r#"{"type":"result","is_error":true,"result":"There's an issue with the selected model."}"#;
        let refused = read(error.as_bytes(), &program()).expect_err("an error is not taken");
        assert_eq!(refused.kind, NoReturnKind::ProgramError);
        assert!(refused.why.contains("issue with the selected model"), "{}", refused.why);
        let nothing = read(b"Error: something", &program()).expect_err("what is no JSON is not taken");
        // A line that is no JSON may hold a call, so what the round took is not known, and is said so, not nothing.
        assert_eq!(
            nothing.spent,
            Some(Spent::not_known()),
            "what the round took is not known"
        );
        // Before its first call the round took nothing known; once a call began it took that call's prompt and what it had
        // written, priced (Haiku 5.5: 2 fresh, 27,199 read and 8,950 written for an hour, with 17 tokens out).
        let calls = |lines: usize| STREAM.lines().take(lines).collect::<Vec<_>>().join("\n");
        let cut = read(calls(2).as_bytes(), &program()).expect_err("a stream with no result is not taken");
        assert_eq!(cut.spent, None);
        let begun = read(calls(5).as_bytes(), &program()).expect_err("a stream with no result is not taken");
        // Read with no earlier report of the work, what its calls cost is not known, and said so.
        assert_eq!(
            begun.spent.map(|s| (s.took.usd_micros, s.took.unpriced)),
            Some((0, true))
        );
        let bare = r#"{"type":"result","is_error":false,"result":"hello","total_cost_usd":0.1}"#;
        let no = read(bare.as_bytes(), &program()).expect_err("a plain reply");
        assert_eq!(no.kind, NoReturnKind::MissingReturn);
    }

    // How long the cache keeps what a result says was written is recorded where the result says it, and is not known,
    // never taken as five minutes, where it does not.
    #[test]
    fn what_is_kept_an_hour_is_known_only_where_the_result_says_it() {
        let result = |cache: &str| {
            format!(
                r#"{{"type":"result","is_error":false,"result":"x","total_cost_usd":0.1,"usage":{{"input_tokens":1,"cache_creation_input_tokens":10,{cache}"cache_read_input_tokens":0,"output_tokens":1}}}}"#
            )
        };
        let long = |line: String| {
            let no = read(line.as_bytes(), &program()).expect_err("no structured return");
            no.spent.expect("what it took").took.cache_written_long_tokens
        };
        let said = r#""cache_creation":{"ephemeral_1h_input_tokens":4,"ephemeral_5m_input_tokens":6},"#;
        assert_eq!(long(result(said)), Some(4));
        assert_eq!(long(result("")), None);
    }

    #[test]
    fn a_result_that_is_no_return_still_says_what_its_call_took() {
        let error = r#"{"type":"result","is_error":true,"result":"Out of structured output retries.","total_cost_usd":0.8,"model_usage_since_last_result":{"m":{"costUSD":0.3}},"usage":{"input_tokens":10,"cache_creation_input_tokens":5,"cache_read_input_tokens":100,"output_tokens":20}}"#;
        let spent = Spent {
            took: Took {
                usd_micros: 300_000,
                uncached_tokens: 15,
                cache_written_tokens: Some(5),
                cached_tokens: 100,
                output_tokens: 20,
                ..Took::NOTHING
            },
            ..Spent::NOTHING
        };
        let refused = read(error.as_bytes(), &program()).expect_err("an error is not taken");
        assert_eq!(refused.spent, Some(spent));
        let bare = r#"{"type":"result","is_error":false,"total_cost_usd":0.8,"model_usage_since_last_result":{"m":{"costUSD":0.8}}}"#;
        let refused = read(bare.as_bytes(), &program()).expect_err("no structured return is not taken");
        assert_eq!(refused.spent.map(|s| s.took.usd_micros), Some(800_000));
    }

    /// The lines of a call given two messages: the program's first line, each message's call and its result. The first
    /// message's return is an attempt at a return, and the second's is `second`'s: a message of the agent's own that
    /// makes none, or an attempt.
    fn two_messages(second: Option<&str>) -> Vec<String> {
        let first = json!({ "type": "result", "subtype": "success", "is_error": false, "structured_output": { "ok": true },
            "total_cost_usd": 0.01, "model_usage_since_last_result": { "m": { "costUSD": 0.01 } },
            "usage": { "input_tokens": 2, "cache_creation_input_tokens": 100, "cache_read_input_tokens": 50, "output_tokens": 5 } })
        .to_string();
        let mut asked = json!({ "type": "result", "subtype": "success", "is_error": false, "total_cost_usd": 0.03,
            "model_usage_since_last_result": { "m": { "costUSD": 0.02 } },
            "usage": { "input_tokens": 4, "cache_creation_input_tokens": 10, "cache_read_input_tokens": 200, "output_tokens": 8 } });
        let mut lines = vec![json!({ "type": "system", "subtype": "init", "session_id": "s" }).to_string()];
        lines.extend(attempt("so-1", &[r#"{"ok": true}"#], None));
        lines.push(first);
        // The program begins the next message with a partial message, as it prints one, its type first.
        lines.push(
            r#"{"type":"stream_event","event":{"type":"message_start","message":{}},"parent_tool_use_id":null}"#
                .to_string(),
        );
        if let Some(piece) = second {
            lines.extend(attempt("so-2", &[piece], None));
            asked["structured_output"] = serde_json::from_str(piece).unwrap();
        }
        lines.push(asked.to_string());
        lines
    }

    #[test]
    fn the_spend_of_a_call_with_two_results_is_the_sum_of_their_tokens_and_their_costs() {
        let lines = two_messages(Some(r#"{"answer": "yes"}"#));
        let mut stream = Stream::default();
        for line in &lines {
            stream.line(line.as_bytes());
        }
        assert_eq!(stream.results(), 2);
        let read = stream.read(&program()).expect("the question's return is read");
        assert_eq!(read.structured, json!({ "answer": "yes" }));
        assert_eq!(
            read.spent,
            Spent {
                took: Took {
                    usd_micros: 30_000,
                    unpriced: false,
                    uncounted: false,
                    uncached_tokens: (2 + 100) + (4 + 10),
                    cache_written_tokens: Some(100 + 10),
                    cache_written_long_tokens: None,
                    cached_tokens: 50 + 200,
                    output_tokens: 5 + 8
                },
                context_tokens: None,
                compactions: 0
            }
        );
    }

    #[test]
    fn the_results_of_a_stream_are_counted_by_the_messages_the_program_ended() {
        let mut stream = Stream::default();
        assert_eq!(stream.results(), 0);
        let lines = two_messages(Some(r#"{"answer": "yes"}"#));
        let first_result = lines
            .iter()
            .position(|line| line.contains(r#""type":"result""#))
            .expect("a result");
        for line in &lines[..=first_result] {
            stream.line(line.as_bytes());
        }
        assert_eq!(
            stream.results(),
            1,
            "a fork whose program ended one message has no answer"
        );
        for line in &lines[first_result + 1..] {
            stream.line(line.as_bytes());
        }
        assert_eq!(stream.results(), 2);
    }

    #[test]
    fn a_fork_whose_question_made_no_attempt_is_not_read_as_the_opening_messages_return() {
        let lines = two_messages(None);
        let no = read(lines.join("\n").as_bytes(), &program()).expect_err("no return to the question");
        assert_eq!(no.why, program().no_return);
        // The tokens of both messages are what it took.
        assert_eq!(no.spent.map(|s| s.took.output_tokens), Some(5 + 8));
    }

    #[test]
    fn the_question_call_is_read_from_its_own_span_even_when_the_opening_cost_money() {
        let opening = r#"{"type":"result","is_error":false,"total_cost_usd":0.03,"structured_output":{"opening":true},"usage":{"input_tokens":4,"cache_creation_input_tokens":0,"cache_read_input_tokens":30,"output_tokens":2}}"#;
        let question = r#"{"type":"user","message":{"content":"Why?"},"parent_tool_use_id":null}"#;
        let failed = r#"{"type":"result","is_error":true,"result":"Service error","total_cost_usd":0.03,"usage":{"input_tokens":0,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"output_tokens":0}}"#;
        let mut live = Stream::default();
        live.line(opening.as_bytes());
        assert_eq!(live.message_calls(1), Some(true));
        assert_eq!(
            live.message_calls(2),
            None,
            "the opening alone leaves the question unknown"
        );
        live.line(question.as_bytes());
        live.line(failed.as_bytes());
        let reader = claude();
        let bytes = [opening, "", question, failed].join("\n");
        for stream in [live, whole(&reader, bytes.as_bytes())] {
            assert_eq!(stream.results(), 2);
            assert_eq!(stream.message_calls(2), Some(false));
            let no = stream.read(&program()).expect_err("the program reported a failure");
            assert_eq!(no.kind, NoReturnKind::ProgramError);
            let took = no.spent.expect("the opening spent tokens").took;
            assert_eq!(
                (took.uncached_tokens, took.cached_tokens, took.output_tokens),
                (4, 30, 2)
            );
        }
        let torn = [opening, question, "unreadable line", failed].join("\n");
        let torn = whole(&reader, torn.as_bytes());
        assert_eq!(torn.results(), 2);
        assert_eq!(
            torn.message_calls(2),
            None,
            "a missing report could be in the unreadable line"
        );
    }

    #[test]
    fn a_fork_counts_a_paid_opening_and_an_unfinished_call_once_each() {
        let opening_call = r#"{"type":"assistant","message":{"id":"open","model":"test-model","usage":{"input_tokens":4,"cache_creation_input_tokens":0,"cache_read_input_tokens":30,"output_tokens":2}},"parent_tool_use_id":null}"#;
        let opening_result = r#"{"type":"result","is_error":false,"model_usage_since_last_result":{"test-model":{"costUSD":0.03}},"usage":{"input_tokens":4,"cache_creation_input_tokens":0,"cache_read_input_tokens":30,"output_tokens":2}}"#;
        let question_call = r#"{"type":"assistant","message":{"id":"question","model":"test-model","usage":{"input_tokens":7,"cache_creation_input_tokens":0,"cache_read_input_tokens":11,"output_tokens":3}},"parent_tool_use_id":null}"#;
        for opening_call in [Some(opening_call), None] {
            let mut stream = Stream {
                learned: [(
                    ("claude".to_string(), "test-model".to_string()),
                    driver::prices::Prices {
                        input: 2.0,
                        read: 1.0,
                        output: Some(4.0),
                    },
                )]
                .into(),
                ..Stream::default()
            };
            for line in opening_call.into_iter().chain([opening_result, question_call]) {
                stream.line(line.as_bytes());
            }
            let took = stream.fork_took().expect("known spend");
            assert_eq!(
                (took.uncached_tokens, took.cached_tokens, took.output_tokens),
                (11, 41, 5)
            );
            assert_eq!((took.usd_micros, took.unpriced), (30_037, false));
        }
    }

    // A fork's tokens are not all known where a result of its stream says so, or where a call after its last result is
    // not counted; a stream of whole counts says they are. Fails where a fork drops either mark.
    #[test]
    fn a_fork_says_its_tokens_are_not_all_known_where_a_result_or_a_later_call_is_not_counted() {
        let result = |read_from_cache: Value| {
            json!({ "type": "result", "subtype": "success", "is_error": false,
                "model_usage_since_last_result": { "m": { "costUSD": 0.4 } },
                "usage": { "input_tokens": 100, "output_tokens": 10, "cache_read_input_tokens": read_from_cache,
                    "cache_creation_input_tokens": 0 } })
            .to_string()
        };
        let uncounted = |lines: &[String]| fed(lines).fork_took().expect("spend").uncounted;
        let later = |read_from_cache| called("msg_2", Value::Null, read_from_cache, Some(10));
        assert!(!uncounted(&[result(json!(1000)), later(json!(1000))]));
        assert!(uncounted(&[result(json!("1000"))]));
        assert!(uncounted(&[result(json!(1000)), later(json!("1000"))]));
    }

    #[test]
    fn a_fork_with_reported_tokens_but_no_price_marks_its_cost_unknown() {
        let opening = r#"{"type":"result","model_usage_since_last_result":{"test-model":{"costUSD":0.03}},"usage":{"input_tokens":4,"output_tokens":2}}"#;
        let question = r#"{"type":"result","total_cost_usd":0.08,"usage":{"input_tokens":7,"output_tokens":3}}"#;
        let line =
            br#"{"type":"stream_event","event":{"type":"message_start","message":{}},"parent_tool_use_id":null}"#;
        let mut stream = Stream::default();
        stream.line(opening.as_bytes());
        stream.line(line);
        stream.line(question.as_bytes());
        let took = stream.fork_took().expect("both results reported tokens");
        assert_eq!((took.uncached_tokens, took.output_tokens), (11, 5));
        assert_eq!(took.usd_micros, 30_000);
        assert!(took.unpriced, "only the opening has an attributable cost");

        let mut stream = Stream::default();
        stream.line(
            br#"{"type":"result","usage":{"input_tokens":0,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"output_tokens":0}}"#,
        );
        let took = stream.fork_took().expect("zero usage was reported");
        assert_eq!((took.usd_micros, took.unpriced), (0, false));
    }

    /// The lines of the real one-message stream (`../tests/fixtures/stream.jsonl`), the command line's own output.
    fn real_message() -> Vec<String> {
        STREAM.lines().filter(|l| !l.is_empty()).map(str::to_string).collect()
    }

    /// The lines the command line prints for a second message of the same session, as the real stream's but its first
    /// line: it prints no first line again, and the calls and the tools' uses are its own.
    fn second_message() -> Vec<String> {
        (real_message().into_iter().skip(1))
            .map(|line| line.replace("msg_011", "msg_022").replace("toolu_01", "toolu_02"))
            .collect()
    }

    fn feed(lines: &[String]) -> Stream {
        let mut stream = Stream::default();
        for line in lines {
            stream.line(line.as_bytes());
        }
        stream
    }

    /// What the program's earlier reports of a work's calls on the model tell of its prices: a token sent fresh and one
    /// read from the cache, in millionths of a dollar.
    fn learned(model: &str, input: f64, read: f64) -> BTreeMap<driver::prices::Priced, driver::prices::Prices> {
        [(
            ("claude".to_string(), model.to_string()),
            driver::prices::Prices {
                input,
                read,
                output: None,
            },
        )]
        .into()
    }

    /// What the reports tell of Haiku 5.5, whose calls the real stream holds: what its program's own count makes them.
    fn haiku() -> BTreeMap<driver::prices::Priced, driver::prices::Prices> {
        learned("claude-haiku-5-5", 0.1, 0.01)
    }

    /// The index of the line of the real stream's result.
    fn result_at(lines: &[String]) -> usize {
        (lines.iter())
            .position(|line| line.contains(r#""type":"result""#))
            .expect("the fixture holds a result")
    }

    // Two messages of the real stream read as two results, and the return is the last message's, the tokens and the cost
    // of both counted. The one-message stream is the oracle: a stream of two messages is that stream twice, as the
    // command line prints one result for each message it is given (research/fork-cache-shared-history.md). A few
    // milliseconds, in memory; a stream of the test's own making could not show that the real lines are read so.
    #[test]
    fn two_messages_of_the_real_stream_read_as_two_results_and_the_return_of_the_second() {
        let single = read(real_message().join("\n").as_bytes(), &program()).expect("one message reads");
        let mut lines = real_message();
        lines.extend(second_message());
        let stream = feed(&lines);
        assert_eq!(stream.results(), 2);
        let got = stream.read(&program()).expect("the question's return is read");
        assert_eq!(got.structured, single.structured, "the return of the last message");
        // The tokens and the cost of both messages: each result says what the program spent since the one before.
        assert_eq!(got.spent.took.uncached_tokens, 2 * single.spent.took.uncached_tokens);
        assert_eq!(
            got.spent.took.cache_written_tokens,
            single.spent.took.cache_written_tokens.map(|written| 2 * written)
        );
        assert_eq!(got.spent.took.cached_tokens, 2 * single.spent.took.cached_tokens);
        assert_eq!(got.spent.took.output_tokens, 2 * single.spent.took.output_tokens);
        assert_eq!(got.spent.took.usd_micros, 2 * single.spent.took.usd_micros);
        assert_eq!(got.spent.context_tokens, single.spent.context_tokens);
    }

    // A first message that ended in an error with no return, as when its request is stopped, does not stop the question
    // being read: it went on, and its return is the one read. A few milliseconds.
    #[test]
    fn a_first_message_the_command_line_ended_in_error_does_not_stop_the_question_being_read() {
        let mut first = real_message();
        let at = result_at(&first);
        let mut result: Value = serde_json::from_str(&first[at]).expect("JSON");
        result["is_error"] = json!(true);
        result["subtype"] = json!("error_during_execution");
        result.as_object_mut().expect("an object").remove("structured_output");
        first[at] = result.to_string();
        first.truncate(at + 1);
        let single = read(real_message().join("\n").as_bytes(), &program()).expect("one message reads");
        first.extend(second_message());
        let stream = feed(&first);
        assert_eq!(stream.results(), 2);
        let got = stream.read(&program()).expect("the question's return is read");
        assert_eq!(got.structured, single.structured);
        assert_eq!(got.spent.took.output_tokens, 2 * single.spent.took.output_tokens);
    }

    // A first message the program answers itself, with no call to the model, as a command it knows (measured on the
    // program 2.1.327 with `/cost` and then a question: a `system` line, a message of its own and a result with no
    // tokens and no cost, then the question's own lines and its result, each message ending in a result). The question
    // is still the second result, and the one read. A few milliseconds.
    #[test]
    fn a_first_message_the_program_answered_itself_does_not_stop_the_question_being_read() {
        let single = read(real_message().join("\n").as_bytes(), &program()).expect("one message reads");
        let own = [
            r#"{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"Nothing to show."}]},"parent_tool_use_id":null}"#,
            r#"{"type":"result","subtype":"success","is_error":false,"result":"Nothing to show.","total_cost_usd":0,"usage":{"input_tokens":0,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"output_tokens":0}}"#,
        ];
        let mut lines = vec![real_message()[0].clone()];
        lines.extend(own.iter().map(|line| line.to_string()));
        lines.extend(second_message());
        let stream = feed(&lines);
        assert_eq!(stream.results(), 2);
        let got = stream.read(&program()).expect("the question's return is read");
        assert_eq!(got.structured, single.structured);
        assert_eq!(
            (
                got.spent.took.uncached_tokens,
                got.spent.took.cached_tokens,
                got.spent.took.output_tokens
            ),
            (
                single.spent.took.uncached_tokens,
                single.spent.took.cached_tokens,
                single.spent.took.output_tokens
            )
        );
        assert_eq!(got.spent.took.usd_micros, single.spent.took.usd_micros);
    }

    // A program that ended while the question was answered has one result and no return, and says what its first
    // message's calls cost. A few milliseconds.
    #[test]
    fn a_program_that_ended_while_the_question_was_answered_has_one_result_and_no_return() {
        let mut lines = real_message();
        // The second message's lines up to its first call's message: it ends there.
        lines.extend(second_message().into_iter().take(2));
        let stream = feed(&lines);
        assert_eq!(stream.results(), 1, "only the first message ended");
        let no = stream.read(&program()).expect_err("the question has no result");
        assert_eq!(no.why, program().no_stream_result);
        assert!(no.spent.is_some(), "the first message's calls were paid for");
    }

    // The question is read by its own attempts and not by those of the first message, on the real stream's lines: a
    // question that makes no attempt at a return, its result holding none, has no return. A few milliseconds.
    #[test]
    fn the_question_is_read_by_its_own_attempts_and_not_by_those_of_the_first_message() {
        let mut lines = real_message();
        let second = second_message();
        let at = result_at(&second);
        let mut result: Value = serde_json::from_str(&second[at]).expect("JSON");
        result.as_object_mut().expect("an object").remove("structured_output");
        // A message of the question that is only a plain answer: its start, a call without a use of a tool, its result.
        let start = second
            .iter()
            .find(|l| l.starts_with(PARTIAL) && l.contains(r#""message_start""#))
            .expect("a start")
            .clone();
        lines.push(start);
        lines.push(result.to_string());
        let stream = feed(&lines);
        assert_eq!(stream.results(), 2);
        let no = stream.read(&program()).expect_err("no return to the question");
        assert_eq!(no.why, program().no_return);
    }

    #[test]
    fn a_stream_with_one_result_keeps_answered_and_has_result_true_and_reads_as_before() {
        let mut stream = Stream::default();
        for line in STREAM.lines() {
            stream.line(line.as_bytes());
        }
        assert!(stream.has_result());
        assert!(stream.answered());
        assert_eq!(stream.results(), 1);
        let read = stream.read(&program()).expect("the fixture reads");
        assert_eq!(read.structured["hands_in"][0]["content"], "BANANA");
    }

    /// The real stream's lines with what its result says it spent, and its session's total so far, as given: a
    /// session the program went on in, whose total is what it cost over all its rounds.
    fn with_cost(total: f64, since: f64) -> Vec<String> {
        let mut lines = real_message();
        let at = result_at(&lines);
        let mut result: Value = serde_json::from_str(&lines[at]).expect("JSON");
        result["total_cost_usd"] = json!(total);
        result["model_usage_since_last_result"]["claude-haiku-5-5"]["costUSD"] = json!(since);
        lines[at] = result.to_string();
        lines
    }

    /// The real stream's lines without the field of its result that says what it spent.
    fn without_cost() -> Vec<String> {
        let mut lines = real_message();
        let at = result_at(&lines);
        let mut result: Value = serde_json::from_str(&lines[at]).expect("JSON");
        result
            .as_object_mut()
            .expect("an object")
            .remove("model_usage_since_last_result");
        lines[at] = result.to_string();
        lines
    }

    // Work 46's run 10: the round before was cut off by a restart and printed no result, so the program's total, $72.8774,
    // holds it, and this round's own result says it spent $0.1832. The cost is the $0.1832, whatever the session cost
    // before. A few milliseconds, in memory.
    #[test]
    fn a_round_after_an_interrupted_one_costs_only_itself() {
        let got = read(with_cost(72.8774, 0.1832).join("\n").as_bytes(), &program()).expect("it reads");
        assert_eq!(got.spent.took.usd_micros, 183_200);
        let stream = feed(&with_cost(72.8774, 0.1832));
        assert_eq!(stream.cost(), (183_200, false), "told by the program, none priced");
    }

    // A result that does not say what it spent is priced from its calls at their model's prices as the work's earlier
    // reports tell them, and says so, with the program's own count as the oracle: the real stream's two calls come to
    // $0.002614 by it too. Where no report prices the model, what the calls cost is not known, and said so: never
    // nothing. Fails where a call is priced from a table of models by their names.
    #[test]
    fn a_result_without_the_field_is_priced_from_its_calls_and_says_so() {
        let mut stream = feed(&without_cost());
        stream.learned = haiku();
        assert_eq!(stream.cost(), (2614, true));
        assert!(stream.estimated());
        assert!(!stream.unpriced());
        assert_eq!(
            stream.took().map(|s| (s.took.usd_micros, s.took.unpriced)),
            Some((2614, false))
        );
        let unknown = feed(&without_cost());
        assert!(unknown.unpriced(), "no report prices the model");
        assert_eq!(unknown.took().map(|s| s.took.unpriced), Some(true));
        let read = unknown.read(&program()).expect("the stream reads");
        assert!(read.spent.took.unpriced, "a round whose cost is not known says so");
        let told = feed(&real_message());
        assert_eq!(told.cost(), (2614, false));
        assert!(!told.estimated());
        assert!(!told.unpriced(), "the program told what it cost");
    }

    // A line of the stream that cannot be read may have held a call: what the round took is then not known, and is not
    // said to be nothing. A stream that made no call and has every line read took nothing. Fails where a stream of
    // lines nobody can read costs nothing.
    #[test]
    fn a_stream_with_a_line_that_cannot_be_read_took_what_is_not_known() {
        let torn = feed(&["not json at all".to_string()]);
        assert_eq!(torn.took(), None, "no call was read");
        assert_eq!(torn.took_or_not_known(), Some(Spent::not_known()));
        assert!(torn.spent().took.unpriced);
        let mut bytes = Stream::default();
        bytes.line(&[0xff, 0xfe]);
        assert!(
            bytes.spent().took.unpriced,
            "a line that is no text is not read as nothing"
        );
        let silent = feed(&[]);
        assert_eq!(silent.took_or_not_known(), None);
        assert_eq!(
            silent.spent(),
            Spent::NOTHING,
            "nothing was run, and nothing is said not known"
        );
        let whole = feed(&real_message());
        assert!(
            !whole.spent().took.unpriced,
            "a stream read whole, whose result says what it cost"
        );
    }

    // A line that cannot be read in a stream whose calls were read may have held a call too: what the calls came to is then
    // at least what was spent, and is said not all known, where no result says it. Fails where the unreadable line is
    // dropped and the calls' sum is taken as the whole.
    #[test]
    fn a_stream_with_calls_read_and_a_line_that_cannot_be_read_took_what_is_not_all_known() {
        let mut cut: Vec<String> = real_message().into_iter().take(result_at(&real_message())).collect();
        let mut whole = feed(&cut);
        whole.learned = haiku();
        let known = whole.took_or_not_known().expect("calls were read");
        assert!(
            !known.took.unpriced,
            "every call is priced by what the model's reports say"
        );
        cut.push("a line torn in two {\"type\":".to_string());
        let mut torn = feed(&cut);
        torn.learned = haiku();
        let took = torn.took_or_not_known().expect("calls were read");
        assert!(took.took.unpriced, "a call may be in the line nobody can read");
        assert_eq!(
            (
                took.took.uncached_tokens,
                took.took.cached_tokens,
                took.took.output_tokens
            ),
            (
                known.took.uncached_tokens,
                known.took.cached_tokens,
                known.took.output_tokens
            ),
            "what was read is still counted"
        );
        assert!(torn.spent().took.unpriced);
    }

    // A result that does not give the tokens that came back takes them from its calls, each of which ended: they are
    // counted, not read as zero. With no call to take them from, the tokens are said not to be all known, and the cost
    // the result tells stays known. Fails where the count is read as zero, or a told cost is dropped with it.
    #[test]
    fn a_result_that_gives_no_count_of_what_came_back_takes_it_from_its_calls() {
        let mut lines = real_message();
        let at = result_at(&lines);
        let mut result: Value = serde_json::from_str(&lines[at]).expect("JSON");
        result["usage"].as_object_mut().expect("usage").remove("output_tokens");
        lines[at] = result.to_string();
        let got = read(lines.join("\n").as_bytes(), &program()).expect("it reads");
        let whole = read(real_message().join("\n").as_bytes(), &program()).expect("it reads");
        assert_eq!(got.spent.took, whole.spent.took);
        assert!(!got.spent.took.uncounted && !got.spent.took.unpriced);
        let alone = read(lines[at].as_bytes(), &program()).expect("it reads");
        let took = alone.spent.took;
        assert_eq!(
            (took.uncounted, took.unpriced, took.usd_micros),
            (true, false, whole.spent.took.usd_micros)
        );
    }

    // A stream cut off before its result prices each call by the tokens its `message_delta` says it wrote: the messages the
    // program prints as a call goes hold the few it began with (17 and 5 here, against 74 and 251).
    #[test]
    fn a_stream_cut_off_prices_each_call_by_its_message_delta() {
        let cut: Vec<String> = real_message().into_iter().take(result_at(&real_message())).collect();
        let mut stream = feed(&cut);
        stream.learned = haiku();
        assert_eq!(stream.cost(), (2614, true));
        let without: Vec<String> = cut
            .iter()
            .filter(|l| !l.contains(r#""message_delta""#))
            .cloned()
            .collect();
        // Haiku 5.5: 2 fresh, 27,199 read and 8,950 written for an hour, then 2, 36,149 and 140, with 17 and 5 tokens out.
        let mut without = feed(&without);
        without.learned = haiku();
        assert_eq!(without.cost(), (2071 + 392, true));
    }

    // The end of a call is final whichever comes first, its message or its `message_delta`: the program prints the message
    // first today, and the end is moved before it.
    #[test]
    fn a_message_delta_is_final_whatever_comes_after() {
        let mut moved: Vec<String> = real_message().into_iter().take(result_at(&real_message())).collect();
        for id in ["msg_011Cgzr4nakbPgB7hCYJ8N5x", "msg_011Cgzr4rZNvF7n4GhWLpvRV"] {
            let at = |moved: &[String], kind: &str| {
                (moved.iter())
                    .position(|l| l.contains(kind) && l.contains(id))
                    .expect("a line of the call")
            };
            let end = moved.remove(at(&moved, r#""message_delta""#));
            let message = at(&moved, r#"{"type":"assistant""#);
            moved.insert(message, end);
            assert!(at(&moved, r#""message_delta""#) < at(&moved, r#"{"type":"assistant""#));
        }
        let mut moved = feed(&moved);
        moved.learned = haiku();
        assert_eq!(moved.cost(), (2614, true));
    }

    // The lines of a call a subagent made are kept like the agent's own, so that a try the engine did not see end is
    // priced from them again, and the call is priced with the rest: 100 fresh, 1,000 read, 50 out, at the prices the
    // work's reports tell of its model.
    #[test]
    fn the_start_and_the_end_of_every_call_are_kept_and_priced_again_as_they_were() {
        // As the program prints them, the type first.
        let start = r#"{"type":"stream_event","parent_tool_use_id":"toolu_1","event":{"type":"message_start","message":{"id":"msg_sub","model":"claude-opus-5-5","usage":{"input_tokens":100,"cache_creation_input_tokens":0,"cache_read_input_tokens":1000,"output_tokens":1}}}}"#;
        let end = r#"{"type":"stream_event","parent_tool_use_id":"toolu_1","api_message_id":"msg_sub","event":{"type":"message_delta","usage":{"input_tokens":100,"output_tokens":50}}}"#;
        let piece = r#"{"type":"stream_event","parent_tool_use_id":"toolu_1","event":{"type":"content_block_delta","delta":{"type":"text_delta","text":"x"}}}"#;
        let mut stream = Stream {
            learned: learned("claude-opus-5-5", 4.0, 0.2),
            ..Stream::default()
        };
        assert!(stream.line(start.as_bytes()), "a subagent's start is kept");
        assert!(!stream.line(piece.as_bytes()), "a piece of its text is not");
        assert!(stream.line(end.as_bytes()), "its end is kept");
        // 100 × 4 + 1,000 × 0.2 + 50 × 20 millionths.
        assert_eq!(stream.cost(), (1600, true));
        let mut again = Stream {
            learned: learned("claude-opus-5-5", 4.0, 0.2),
            ..Stream::default()
        };
        for line in [start, end] {
            again.line(line.as_bytes());
        }
        assert_eq!(again.cost(), stream.cost());
    }

    // A fork whose program ended after its first message's result: that message costs what its result says, here $0.50
    // where its calls would be priced at $0.002614, and only the calls after it are priced. The second message's first
    // call, as the real stream's, comes to $0.002099.
    #[test]
    fn a_fork_cut_off_after_its_first_message_uses_the_exact_first_part_and_prices_the_rest() {
        let mut lines = with_cost(0.5, 0.5);
        let second = second_message();
        let end = second
            .iter()
            .position(|l| l.contains(r#""message_delta""#))
            .expect("a call's end");
        lines.extend(second.into_iter().take(end + 1));
        let mut stream = feed(&lines);
        stream.learned = haiku();
        assert_eq!(stream.results(), 1);
        assert_eq!(stream.cost(), (500_000 + 2099, true));
        let no = stream.read(&program()).expect_err("no result for the question");
        assert_eq!(no.spent.map(|s| s.took.usd_micros), Some(500_000 + 2099));
    }

    /// Runs the hook's command as the command line does after a use of the tool of this name, in the directory, and
    /// gives what it printed. The tool's name comes first, and its input after it is large, as a return can be: the
    /// hook reads it all, and writing it meets no pipe the hook has closed.
    fn after(words: &Words, tool: &str, dir: &Path) -> String {
        use std::io::Write;
        let mut hook = std::process::Command::new("sh")
            .args(["-c", &words.command()])
            .current_dir(dir)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .expect("sh runs");
        let large = "x".repeat(1 << 20);
        let input =
            format!(r#"{{"tool_name":"{tool}","hook_event_name":"PostToolUse","tool_input":{{"text":"{large}"}}}}"#);
        (hook.stdin.take().expect("its input"))
            .write_all(input.as_bytes())
            .expect("the hook's input is written");
        let output = hook.wait_with_output().expect("the hook ends");
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout).expect("text")
    }

    #[tokio::test]
    async fn the_owners_words_are_given_once_after_a_tool_and_moved_aside_as_given() {
        let dir = tempfile::tempdir().unwrap();
        // A data directory whose path a shell would split, or end a quote at.
        let rounds = dir.path().join("it's data").join("rounds");
        std::fs::create_dir_all(&rounds).unwrap();
        let words = Words {
            waiting: rounds.join("2-3.words.json"),
            given: rounds.join("2-3.given"),
        };
        assert_eq!(after(&words, "Bash", dir.path()), "", "nothing waits");

        words.put("Use the name \"Ann\".", &[], &Claude).await.expect("put");
        // Not after the tool for the return: the round has made it.
        assert_eq!(after(&words, STRUCTURED_OUTPUT, dir.path()), "");
        assert!(words.waiting.exists());
        let given: Value = serde_json::from_str(&after(&words, "Bash", dir.path())).expect("the hook's JSON");
        assert_eq!(given["hookSpecificOutput"]["hookEventName"], "PostToolUse");
        assert_eq!(
            given["hookSpecificOutput"]["additionalContext"],
            "Use the name \"Ann\"."
        );
        assert!(!words.waiting.exists(), "moved aside");
        let first = rounds.join("2-3.given.1.json");
        assert_eq!(
            serde_json::from_slice::<Value>(&std::fs::read(&first).unwrap()).unwrap(),
            given
        );
        assert_eq!(after(&words, "Read", dir.path()), "", "given once");

        // Said twice before a tool, given once, together; the next delivery is kept beside the first.
        words.put("First.", &[], &Claude).await.expect("put");
        words.put("Second.", &[], &Claude).await.expect("put");
        let given: Value = serde_json::from_str(&after(&words, "Edit", dir.path())).expect("the hook's JSON");
        assert_eq!(given["hookSpecificOutput"]["additionalContext"], "First.\n\nSecond.");
        assert!(rounds.join("2-3.given.2.json").is_file());
        assert!(first.is_file());
        let mut left: Vec<_> = std::fs::read_dir(&rounds)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        left.sort();
        let kept = ["2-3.given.1.json", "2-3.given.2.json", "2-3.said.json"];
        assert_eq!(left, kept, "nothing else is left");
    }

    // The versions of what the hook gave are read back from the files alone, as a process of the engine after the one
    // that put the words reads them: words taken back as more are put keep their versions with the new, what was taken
    // back once the program ended stays new, and a file the hook gave with no versions kept is told apart. Well under a
    // second alone; no other test reads the versions back.
    #[tokio::test]
    async fn words_taken_back_and_put_again_keep_both_versions() {
        let dir = tempfile::tempdir().unwrap();
        let words = Words {
            waiting: dir.path().join("1-1.words.json"),
            given: dir.path().join("1-1.given"),
        };
        let version = |n: u64| (BlockId("build_words".to_string()), Seq(n));
        assert_eq!(words.given().await, Ok((Vec::new(), Vec::new())), "nothing was given");
        words.put("First.", &[version(3)], &Claude).await.expect("put");
        words.put("Second.", &[version(5)], &Claude).await.expect("put");
        assert_ne!(after(&words, "Bash", dir.path()), "");
        words.put("Third.", &[version(7)], &Claude).await.expect("put");
        assert_eq!(words.take_back().await, Ok(true), "the third waited");
        assert!(!words.waiting.exists(), "taken back, for no hook to give");
        assert_eq!(words.take_back().await, Ok(false), "nothing waits");
        let read_again = Words {
            waiting: words.waiting.clone(),
            given: words.given.clone(),
        };
        assert_eq!(
            read_again.given().await,
            Ok((vec![version(3), version(5)], Vec::new())),
            "the first two, given together"
        );

        std::fs::write(dir.path().join("1-1.given.2.json"), "{}").unwrap();
        let (given, unknown) = read_again.given().await.expect("read");
        assert_eq!(given, [version(3), version(5)]);
        assert_eq!(
            unknown,
            [dir.path().join("1-1.given.2.json")],
            "given with no versions kept"
        );
    }

    // The command line refuses a session on its standard error with nothing on its standard output, or, as version
    // 2.1.327 does, in a result like the one a real round kept, which is the one line it prints. A stream that holds
    // anything besides that result is no refusal. Well under a second alone; no other test reads a refusal from a
    // stream.
    #[test]
    fn a_session_refused_on_the_standard_error_or_in_a_result_alone_is_tried_the_other_way() {
        let id = "6a1f3c2e-8d4b-4e7a-9c5f-2b8e1d0a7f43";
        let not_found = format!("No conversation found with session ID: {id}");
        let in_use = format!("Error: Session ID {id} is already in use.");
        let stream = |lines: &[String]| {
            let mut stream = Stream::default();
            for line in lines {
                stream.line(line.as_bytes());
            }
            stream
        };
        let failed = |is_error: bool, said: &str| {
            let usage = json!({ "input_tokens": 0, "cache_creation_input_tokens": 0, "cache_read_input_tokens": 0,
                "output_tokens": 0 });
            json!({ "type": "result", "subtype": "error_during_execution", "duration_ms": 0, "is_error": is_error,
                "num_turns": 0, "session_id": id, "total_cost_usd": 0, "usage": usage, "errors": [said] })
            .to_string()
        };

        let empty = stream(&[]);
        assert!(empty.refused(Begin::Resume, &not_found));
        assert!(empty.refused(Begin::New, &in_use));
        assert!(!empty.refused(Begin::New, &not_found));
        assert!(!empty.refused(Begin::Resume, "Prompt is too long"));

        let lost = stream(&[failed(true, &not_found)]);
        assert_eq!(lost.refusal(), Some(Begin::Resume));
        assert!(lost.refused(Begin::Resume, ""));
        assert!(!lost.refused(Begin::New, ""));
        let taken = stream(&[failed(true, &in_use)]);
        assert_eq!(taken.refusal(), Some(Begin::New));
        assert!(taken.refused(Begin::New, ""));
        assert!(!taken.refused(Begin::Resume, ""));

        let init = json!({ "type": "system", "subtype": "init", "claude_code_version": "2.1.327" }).to_string();
        for not in [
            stream(&[failed(true, "Prompt is too long")]),
            stream(&[failed(false, &not_found)]),
            stream(&[init.clone(), failed(true, &not_found)]),
            stream(&[failed(true, &not_found), init]),
        ] {
            assert_eq!(not.refusal(), None);
            assert!(!not.refused(Begin::Resume, &not_found));
        }
    }

    #[test]
    fn the_environment_is_built_from_what_is_kept_and_named_and_the_carriers_own() {
        let engine = [
            ("PATH", "/bin"),
            ("HOME", "/home/someone"),
            ("LC_ALL", "C"),
            ("SECRET_TOKEN", "x"),
            ("CLAUDE_CONFIG_DIR", "/elsewhere"),
        ]
        .map(|(n, v)| (n.to_string(), v.to_string()));
        let token = Token::new("sk-ant-oat01-secret".to_string());
        let data = Path::new("/data");
        let none = BTreeMap::new();
        assert_eq!(
            environment(&agents(), data, engine, &none, &none, &token),
            [
                ("LC_ALL", "C"),
                ("PATH", "/bin"),
                ("HOME", "/data/home"),
                ("CLAUDE_CODE_DISABLE_BACKGROUND_TASKS", "1"),
                ("CLAUDE_CODE_ENABLE_FINE_GRAINED_TOOL_STREAMING", "0"),
                ("MAX_STRUCTURED_OUTPUT_RETRIES", "3"),
                ("CLAUDE_CODE_SUBPROCESS_ENV_SCRUB", "1"),
                ("CLAUDE_CODE_DISABLE_GIT_INSTRUCTIONS", "1"),
                ("CLAUDE_CODE_DISABLE_REFUSAL_FALLBACK", "1"),
                ("CLAUDE_CODE_DISABLE_MODEL_ACCESS_FALLBACK", "1"),
                ("CLAUDE_CONFIG_DIR", "/data/profile"),
                ("CLAUDE_CODE_OAUTH_TOKEN", "sk-ant-oat01-secret"),
            ]
            .map(|(n, v)| (n.to_string(), v.to_string())),
            "the engine's own directory and home, never the engine's environment's"
        );
        let mut configured = agents();
        configured.env = vec!["LANGUAGE".to_string(), "HOME".to_string()];
        let engine = [("LANGUAGE", "en"), ("OTHER", "x"), ("HOME", "/home/someone")]
            .map(|(n, v)| (n.to_string(), v.to_string()));
        let given = environment(&configured, data, engine, &none, &none, &token);
        assert!(given.contains(&("LANGUAGE".to_string(), "en".to_string())), "named");
        assert!(!given.iter().any(|(n, _)| n == "OTHER"));
        let homes: Vec<&str> = given
            .iter()
            .filter(|(n, _)| n == "HOME")
            .map(|(_, v)| v.as_str())
            .collect();
        assert_eq!(
            homes,
            ["/data/home"],
            "the engine's own home, once, even where the settings name HOME"
        );
        assert_eq!(
            given.iter().filter(|(_, v)| v.contains("sk-ant")).count(),
            1,
            "the token given once"
        );
    }

    // A start under an account of a login runs in the account's own directory and is given no token variable, whose
    // sign-in the program reads there itself; one under a token runs in the engine's directory, given the token. Fails
    // where a login's start is given the engine's directory or a token variable. Microseconds.
    #[test]
    fn a_start_under_a_login_is_given_the_accounts_directory_and_no_token_and_one_under_a_token_both() {
        let engine = || [("PATH", "/bin")].map(|(n, v)| (n.to_string(), v.to_string()));
        let none = BTreeMap::new();
        let signed_in = Credential::Login(service::Login::new(PathBuf::from("/data/logins/plan"), Box::new(())));
        let login = super::environment(
            &agents(),
            &codex::Codex,
            Path::new("/data"),
            engine(),
            &none,
            &none,
            &signed_in,
        );
        assert!(
            login.contains(&("CODEX_HOME".to_string(), "/data/logins/plan".to_string())),
            "{login:?}"
        );
        assert!(!login.iter().any(|(n, _)| n == "CODEX_API_KEY"), "{login:?}");
        let token = Token::new("sk-proj-secret".to_string());
        let key = super::environment(
            &agents(),
            &codex::Codex,
            Path::new("/data"),
            engine(),
            &none,
            &none,
            &Credential::Token(token),
        );
        assert!(
            key.contains(&("CODEX_HOME".to_string(), "/data/profile".to_string())),
            "{key:?}"
        );
        assert!(
            key.contains(&("CODEX_API_KEY".to_string(), "sk-proj-secret".to_string())),
            "{key:?}"
        );
    }

    // What the project's declaration names comes after the carrier's own, and before the program's directory and the
    // token, which stay last and are given once. Well under a millisecond alone; no other test holds the order of the
    // environment a declaration adds to.
    #[test]
    fn the_variables_a_declaration_names_come_after_the_carriers_own_and_before_the_token() {
        let token = Token::new("sk-ant-oat01-secret".to_string());
        let declared = BTreeMap::from([("RUSTUP_AUTO_INSTALL".to_string(), "0".to_string())]);
        let given = environment(&agents(), Path::new("/data"), [], &declared, &BTreeMap::new(), &token);
        let names: Vec<&str> = given.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(
            names,
            [
                "HOME",
                "CLAUDE_CODE_DISABLE_BACKGROUND_TASKS",
                "CLAUDE_CODE_ENABLE_FINE_GRAINED_TOOL_STREAMING",
                "MAX_STRUCTURED_OUTPUT_RETRIES",
                "CLAUDE_CODE_SUBPROCESS_ENV_SCRUB",
                "CLAUDE_CODE_DISABLE_GIT_INSTRUCTIONS",
                "CLAUDE_CODE_DISABLE_REFUSAL_FALLBACK",
                "CLAUDE_CODE_DISABLE_MODEL_ACCESS_FALLBACK",
                "RUSTUP_AUTO_INSTALL",
                "CLAUDE_CONFIG_DIR",
                "CLAUDE_CODE_OAUTH_TOKEN",
            ]
        );
        assert!(given.contains(&("RUSTUP_AUTO_INSTALL".to_string(), "0".to_string())));
    }

    // What every agent's program has beside the flows comes last of all, whatever the engine's environment, the
    // installation's `agents.env` and the declaration hold, so that nothing before it changes it; and the same names
    // are refused where a declaration or `agents.env` writes one. Well under a millisecond alone; no other test holds
    // the environment's last place or the faults of these names, which the real git test of the work (tests/real) takes
    // as given.
    #[test]
    fn the_variables_every_agents_program_has_come_last_and_no_declaration_or_setting_names_one() {
        let token = Token::new("sk-ant-oat01-secret".to_string());
        let refused = BTreeMap::from([("GIT_ALLOW_PROTOCOL".to_string(), "none".to_string())]);
        let engine = [("GIT_ALLOW_PROTOCOL", "always")].map(|(n, v)| (n.to_string(), v.to_string()));
        let mut configured = agents();
        configured.env = vec!["GIT_ALLOW_PROTOCOL".to_string()];
        let given = environment(
            &configured,
            Path::new("/data"),
            engine,
            &BTreeMap::new(),
            &refused,
            &token,
        );
        assert_eq!(
            given.last(),
            Some(&("GIT_ALLOW_PROTOCOL".to_string(), "none".to_string()))
        );
        // A command takes the last value of a name it is given twice, so what is kept or declared cannot change it.
        let last = |name: &str| given.iter().rev().find(|(n, _)| n == name).map(|(_, v)| v.as_str());
        assert_eq!(last("GIT_ALLOW_PROTOCOL"), Some("none"));
        let mut command = std::process::Command::new("sh");
        command
            .args(["-c", "printf %s \"$GIT_ALLOW_PROTOCOL\""])
            .env_clear()
            .envs(given);
        assert_eq!(command.output().unwrap().stdout, b"none");
        let declared = BTreeMap::from([("GIT_ALLOW_PROTOCOL".to_string(), "always".to_string())]);
        let said = environment_faults(&declared, &[], &refused);
        assert_eq!(
            said,
            ["wf-agents.toml [environment]: GIT_ALLOW_PROTOCOL is the engine's own, which it gives every round itself"]
        );
        let said = kept_faults(&["LANGUAGE".to_string(), "GIT_ALLOW_PROTOCOL".to_string()], &refused);
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0].starts_with("agents.env: GIT_ALLOW_PROTOCOL"), "{said:?}");
        assert!(kept_faults(&["LANGUAGE".to_string()], &refused).is_empty());
    }

    // A declaration may name no variable the engine owns, none the installation keeps by name, none the agents' program
    // reads itself, and none that is no name of a variable. Well under a millisecond alone; no other test holds what a
    // declaration may name for the command line, one case for each rule.
    #[test]
    fn a_declaration_names_no_variable_of_the_engines_own() {
        let faults = |name: &str, named: &[&str]| {
            let declared = BTreeMap::from([(name.to_string(), "1".to_string())]);
            let named: Vec<String> = named.iter().map(|n| n.to_string()).collect();
            environment_faults(&declared, &named, &BTreeMap::new())
        };
        assert_eq!(faults("RUSTUP_AUTO_INSTALL", &[]), Vec::<String>::new());
        assert_eq!(faults("RUSTUP_AUTO_INSTALL", &["LANGUAGE"]), Vec::<String>::new());
        // `HOME` is the engine's own empty home, put before what a declaration names: a declared one would give the
        // owner's path back. The variable that names the program's directory and the one that gives it a token are the
        // engine's own too: it gives them at every start, whether or not the program's `owns` lists them, so the
        // sentence is the engine's own and not the program's.
        for own in [
            "PATH",
            "HOME",
            "LC_ALL",
            "MAX_STRUCTURED_OUTPUT_RETRIES",
            "CLAUDE_CODE_SUBPROCESS_ENV_SCRUB",
            "CLAUDE_CONFIG_DIR",
            "CLAUDE_CODE_OAUTH_TOKEN",
            // Who a commit is by is the installation's, which the engine gives every round's git.
            "GIT_AUTHOR_NAME",
            "GIT_AUTHOR_EMAIL",
            "GIT_COMMITTER_NAME",
            "GIT_COMMITTER_EMAIL",
        ] {
            assert_eq!(
                faults(own, &[]),
                [format!(
                    "wf-agents.toml [environment]: {own} is the engine's own, which it gives every round itself"
                )],
                "{own}"
            );
        }
        let kept = faults("LANGUAGE", &["LANGUAGE"]);
        assert_eq!(kept.len(), 1);
        assert!(
            kept[0].contains("LANGUAGE") && kept[0].contains("agents.env"),
            "{kept:?}"
        );
        // What the program reads and the engine does not give is the program's.
        let said = faults("ANTHROPIC_BASE_URL", &[]);
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(
            said[0].contains("ANTHROPIC_BASE_URL") && said[0].contains("agents' program"),
            "{said:?}"
        );
        for wrong in ["1BAD", "A-B", ""] {
            let said = faults(wrong, &[]);
            assert_eq!(said.len(), 1, "{wrong:?}");
            assert!(said[0].contains("no name of a variable"), "{said:?}");
        }
    }
    // A declaration that names a variable Codex's command line takes a credential by, or one it reads itself, is refused
    // where Codex is a program the installation names; one that names none is not. Well under a millisecond alone; the
    // reference is decision no-default-credential, which the rule of the Claude variables above also keeps for Codex.
    // Fails where a Codex credential is let through a declaration.
    #[test]
    fn a_declaration_names_no_variable_codex_takes_a_credential_by_or_reads_itself() {
        let codex: Vec<Arc<dyn Program>> = vec![Arc::new(codex::Codex)];
        let faults = |name: &str| {
            let declared = BTreeMap::from([(name.to_string(), "1".to_string())]);
            super::environment_faults(&declared, &[], &BTreeMap::new(), &codex)
        };
        for name in ["OPENAI_API_KEY", "CODEX_ACCESS_TOKEN", "CODEX_HOME", "OPENAI_BASE_URL"] {
            let said = faults(name);
            assert_eq!(said.len(), 1, "{name}: {said:?}");
            assert!(said[0].contains(name), "{said:?}");
        }
        assert_eq!(faults("RUSTUP_AUTO_INSTALL"), Vec::<String>::new());
    }

    /// What `Stream::cost` and `Stream::unpriced` came to before the stream kept its calls priced: every call priced
    /// again on each ask. The reference the kept pricing is held to.
    fn priced_each_time(stream: &Stream) -> ((u64, bool), bool) {
        let calls = stream.reader.calls();
        let price = |call: &program::Call| price_of(&stream.program, &stream.learned, call);
        let priced = |wanted: &dyn Fn(usize) -> bool| {
            let calls = calls.iter().filter(|call| wanted(call.span));
            (calls.clone().filter_map(price).sum::<u64>(), calls.count() > 0)
        };
        let (mut usd, mut estimated, mut results) = (0, false, 0);
        for (span, result) in stream.reader.results().iter().enumerate() {
            results = span + 1;
            match result.since {
                Some(told) => usd += told,
                None => {
                    let (spent, any) = priced(&|of| of == span);
                    (usd, estimated) = (usd + spent, estimated || any);
                }
            }
        }
        let (spent, any) = priced(&|of| of >= results);
        let told: Vec<bool> = (stream.reader.results().iter())
            .map(|result| result.since.is_some())
            .collect();
        let unpriced = (calls.iter())
            .filter(|call| !told.get(call.span).copied().unwrap_or(false))
            .any(|call| call.unreadable || price(call).is_none());
        ((usd + spent, estimated || any), unpriced)
    }

    /// The lines of the real stream with its first call repeated `calls - 1` times, each with a message and a tool of
    /// its own, then its second call and its result.
    fn repeated(calls: usize) -> Vec<String> {
        let all: Vec<&str> = include_str!("../../carry/tests/fixtures/stream.jsonl")
            .lines()
            .collect();
        let starts: Vec<usize> = (0..all.len())
            .filter(|n| all[*n].contains("\"message_start\""))
            .collect();
        let (first, second) = (starts[0] - 1, starts[1] - 1);
        let mut out: Vec<String> = all[..first].iter().map(|line| line.to_string()).collect();
        for n in 0..calls - 1 {
            for line in &all[first..second] {
                let line = line.replace("msg_011Cgzr4nakbPgB7hCYJ8N5x", &format!("msg_{n:024}"));
                out.push(line.replace("toolu_01QgHSC1RdcVuJsFkeSw3KJT", &format!("toolu_{n:024}")));
            }
        }
        out.extend(all[second..].iter().map(|line| line.to_string()));
        out
    }

    // The cost and the unpriced flag the stream keeps as its lines come are, after every line, what pricing every call
    // again gives: over a real stream of many calls, over calls whose ends and messages come in the orders that change an
    // earlier call after a later one began, and where the prices are given after some lines were read (the kept pricing
    // is then made again). Fails where a call a line changed is not priced again, or one it did not change is priced
    // twice. A few hundred milliseconds, in memory.
    #[test]
    fn the_cost_kept_as_the_lines_come_is_what_pricing_every_call_again_gives() {
        let check = |stream: &mut Stream, line: &str, what: &str| {
            stream.line(line.as_bytes());
            let kept = (stream.cost(), stream.unpriced());
            assert_eq!(kept, priced_each_time(stream), "{what}: after {line}");
        };
        let mut stream = Stream {
            learned: haiku(),
            ..Stream::default()
        };
        for line in repeated(30) {
            check(&mut stream, &line, "a real stream");
        }
        assert!(stream.cost().0 > 0, "the stream was priced");
        let start = |id: &str, model: &str| {
            format!(
                r#"{{"type":"stream_event","parent_tool_use_id":null,"event":{{"type":"message_start","message":{{"id":"{id}","model":"{model}","usage":{{"input_tokens":2,"cache_creation_input_tokens":0,"cache_read_input_tokens":1000,"output_tokens":5}}}}}}}}"#
            )
        };
        let end = |id: &str, output: u64| {
            format!(
                r#"{{"type":"stream_event","parent_tool_use_id":null,"api_message_id":"{id}","event":{{"type":"message_delta","usage":{{"input_tokens":2,"output_tokens":{output}}}}}}}"#
            )
        };
        let message = |id: &str, model: &str| {
            format!(
                r#"{{"type":"assistant","parent_tool_use_id":null,"message":{{"id":"{id}","model":"{model}","usage":{{"input_tokens":2,"cache_creation_input_tokens":0,"cache_read_input_tokens":1000,"output_tokens":7}}}}}}"#
            )
        };
        let haiku_model = "claude-haiku-5-5";
        // The first call ends and is named after the second began, and a call of a model nothing prices comes between.
        let lines = [
            start("msg_a", ""),
            start("msg_b", haiku_model),
            end("msg_a", 100),
            message("msg_c", "claude-never-seen-9"),
            message("msg_a", haiku_model),
            end("msg_b", 50),
            end("msg_c", 9),
            message("msg_b", haiku_model),
        ];
        let mut stream = Stream {
            learned: haiku(),
            ..Stream::default()
        };
        for line in &lines {
            check(&mut stream, line, "calls changed after later ones began");
        }
        // The prices come after some lines.
        let mut late = Stream::default();
        for (n, line) in lines.iter().enumerate() {
            if n == 3 {
                late.learned = haiku();
            }
            check(&mut late, line, "prices given late");
        }
        assert_eq!(late.cost(), stream.cost());
    }
}
